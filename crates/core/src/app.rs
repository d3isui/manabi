//! The application API. The desktop shell and the browser dev server both call
//! `App::dispatch`, so every front end runs exactly the same logic.

use crate::error::{Error, Result};
use crate::exam::{self, KeyEntry};
use crate::pack::{facets, gloss, kind, str_field, str_list, Item, Lesson, Pack};
use crate::srs::{self, CardState, Grade, Phase, DAY, MATURE_DAYS};
use crate::store::{CardRow, Store};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct App {
    packs: Vec<Pack>,
    store: Mutex<Store>,
    cfg: srs::Config,
    info: Value,
    /// Answer keys of mock exams that are being sat right now.
    sittings: Mutex<HashMap<String, (String, Vec<KeyEntry>)>>,
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A learning card stays in the running session if it is due again this soon.
const REQUEUE_WINDOW: i64 = 20 * 60;

pub fn card_id(pack: &str, item: &str, facet: &str) -> String {
    format!("{pack}|{item}|{facet}")
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Day number in the user's local time. `tz` is minutes east of UTC.
fn local_day(ts: i64, tz: i64) -> i64 {
    (ts + tz * 60).div_euclid(DAY)
}

/// ISO date for a day number (days since 1970-01-01).
fn date_string(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Invalid(format!("missing argument: {key}")))
}

fn status(cards: &[&CardRow]) -> &'static str {
    if cards.is_empty() {
        "new"
    } else if cards.iter().any(|c| c.state.phase != Phase::Review) {
        "learning"
    } else if cards.iter().any(|c| c.state.interval < MATURE_DAYS) {
        "young"
    } else {
        "mature"
    }
}

/// First meaning without bracketed notes, for spotting near-synonyms.
fn core_gloss(item: &Item) -> String {
    let first = str_list(item, "meanings").into_iter().next().unwrap_or_default();
    let mut out = String::new();
    let mut depth = 0;
    for ch in first.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_lowercase()
}

/// A learner's saved state for one pack, checked against the pack as it is now.
struct Progress {
    /// Cards whose item and card type still exist. A pack update can remove
    /// either; cards left behind are kept in the database but never shown.
    cards: Vec<CardRow>,
    /// Lessons that were finished and are still complete.
    done: HashSet<String>,
    /// Finished lessons that have gained items since: lesson id -> how many.
    grown: HashMap<String, usize>,
}

impl Progress {
    fn load(store: &Store, pack: &Pack) -> Result<Progress> {
        let cards: Vec<CardRow> = store
            .cards(&pack.id)?
            .into_iter()
            .filter(|c| pack.items.get(&c.item).is_some_and(|i| facets(i).contains(&c.facet.as_str())))
            .collect();
        let learned: HashSet<&str> = cards.iter().map(|c| c.item.as_str()).collect();
        let finished: HashSet<String> =
            store.completed_lessons(&pack.id)?.into_iter().map(|(l, _)| l).collect();
        let (mut done, mut grown) = (HashSet::new(), HashMap::new());
        for l in pack.lessons.iter().filter(|l| finished.contains(&l.id)) {
            match l.items.iter().filter(|i| !learned.contains(i.as_str())).count() {
                0 => {
                    done.insert(l.id.clone());
                }
                n => {
                    grown.insert(l.id.clone(), n);
                }
            }
        }
        Ok(Progress { cards, done, grown })
    }

    fn by_item(&self) -> HashMap<&str, Vec<&CardRow>> {
        let mut map: HashMap<&str, Vec<&CardRow>> = HashMap::new();
        for c in &self.cards {
            map.entry(c.item.as_str()).or_default().push(c);
        }
        map
    }
}

impl App {
    pub fn new(packs: Vec<Pack>, store: Store) -> App {
        // Follow item ids that a pack update renamed, so progress is not lost.
        for pack in packs.iter().filter(|p| !p.renamed.is_empty()) {
            let moved = store.items_with_cards(&pack.id).and_then(|have| {
                store.transaction(|s| {
                    for old in &have {
                        if let Some(new) = pack.renamed.get(old) {
                            s.rename_item(&pack.id, old, new)?;
                        }
                    }
                    Ok(())
                })
            });
            if let Err(e) = moved {
                eprintln!("could not carry progress over to renamed items in {}: {e}", pack.id);
            }
        }
        App {
            packs,
            store: Mutex::new(store),
            cfg: srs::Config::default(),
            info: json!({}),
            sittings: Mutex::new(HashMap::new()),
        }
    }

    /// A pack and every pack it builds on, itself first. Reviews are shared
    /// across the family: studying N4 keeps the N5 cards coming.
    fn family<'a>(&'a self, pack: &'a Pack) -> Vec<&'a Pack> {
        let mut out = vec![pack];
        let mut i = 0;
        while i < out.len() {
            for id in &out[i].requires {
                if let Some(p) = self.packs.iter().find(|p| &p.id == id) {
                    if !out.iter().any(|have| have.id == p.id) {
                        out.push(p);
                    }
                }
            }
            i += 1;
        }
        out
    }

    /// Extra facts for the About screen (app version, where the data lives).
    pub fn with_info(mut self, info: Value) -> App {
        self.info = info;
        self
    }

    fn pack(&self, id: &str) -> Result<&Pack> {
        self.packs
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::NotFound(format!("pack {id}")))
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn dispatch(&self, cmd: &str, args: &Value) -> Result<Value> {
        self.dispatch_at(cmd, args, now_secs())
    }

    /// `dispatch` with an explicit clock, so behaviour over time can be tested.
    pub fn dispatch_at(&self, cmd: &str, args: &Value, now: i64) -> Result<Value> {
        let tz = args.get("tz").and_then(Value::as_i64).unwrap_or(0);
        match cmd {
            "packs" => self.packs_list(),
            "overview" => self.overview(self.pack(arg_str(args, "pack")?)?, now, tz),
            "lessons" => self.lessons(self.pack(arg_str(args, "pack")?)?),
            "lesson" => self.lesson(self.pack(arg_str(args, "pack")?)?, arg_str(args, "lesson")?),
            "complete_lesson" => self.complete_lesson(
                self.pack(arg_str(args, "pack")?)?,
                arg_str(args, "lesson")?,
                now,
            ),
            "review_queue" => {
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50).clamp(1, 500);
                self.review_queue(self.pack(arg_str(args, "pack")?)?, limit as usize, now)
            }
            "answer" => {
                let grade = args
                    .get("grade")
                    .and_then(Value::as_i64)
                    .and_then(Grade::from_i64)
                    .ok_or_else(|| Error::Invalid("grade must be 1 to 4".into()))?;
                self.answer(arg_str(args, "card")?, grade, now)
            }
            "items" => self.items(self.pack(arg_str(args, "pack")?)?, arg_str(args, "kind")?),
            "item" => self.item(self.pack(arg_str(args, "pack")?)?, arg_str(args, "item")?),
            "stats" => self.stats(self.pack(arg_str(args, "pack")?)?, now, tz),
            "settings" => self.settings(),
            "set_setting" => {
                let value = args.get("value").cloned().unwrap_or(Value::Null);
                self.store().set_setting(arg_str(args, "key")?, &value.to_string())?;
                Ok(Value::Null)
            }
            "reset_progress" => {
                self.store().reset_pack(&self.pack(arg_str(args, "pack")?)?.id)?;
                Ok(Value::Null)
            }
            "audio" => self.audio(self.pack(arg_str(args, "pack")?)?, arg_str(args, "clip")?),
            "exam_info" => self.exam_info(self.pack(arg_str(args, "pack")?)?),
            "exam_start" => self.exam_start(self.pack(arg_str(args, "pack")?)?, now),
            "exam_submit" => {
                let empty = Map::new();
                let given = args.get("answers").and_then(Value::as_object).unwrap_or(&empty);
                self.exam_submit(arg_str(args, "exam")?, given, now)
            }
            "about" => Ok(json!({
                "info": self.info,
                "packs": self.packs.iter().map(|p| json!({
                    "id": p.id, "title": p.title, "version": p.version, "credits": p.credits,
                })).collect::<Vec<_>>(),
            })),
            other => Err(Error::Invalid(format!("unknown command: {other}"))),
        }
    }

    fn packs_list(&self) -> Result<Value> {
        Ok(Value::Array(
            self.packs
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id, "title": p.title, "language": p.language,
                        "language_name": p.language_name, "level": p.level,
                        "description": p.description, "version": p.version,
                        "items": p.items.len(), "lessons": p.lessons.len(),
                        "requires": p.requires,
                    })
                })
                .collect(),
        ))
    }

    fn lesson_summary(pack: &Pack, l: &Lesson, progress: &Progress) -> Value {
        // A few of the lesson's items, so lists can show what is inside.
        let preview: Vec<&str> = l
            .items
            .iter()
            .filter_map(|i| pack.items.get(i))
            .filter(|i| !matches!(kind(i), "grammar" | "listening" | "reading"))
            .map(|i| str_field(i, "text"))
            .take(8)
            .collect();
        json!({
            "id": l.id, "track": l.track, "unit": l.unit, "title": l.title,
            "summary": l.summary, "count": l.items.len(),
            "completed": progress.done.contains(&l.id),
            // Finished before, but the course has added items to it since.
            "new_items": progress.grown.get(&l.id).copied().unwrap_or(0),
            "preview": preview,
        })
    }

    fn overview(&self, pack: &Pack, now: i64, tz: i64) -> Result<Value> {
        let store = self.store();
        let progress = Progress::load(&store, pack)?;
        let today = local_day(now, tz);
        let by_item = progress.by_item();
        let item_tracks = pack.item_tracks();

        let mut tracks = vec![];
        let (mut total, mut learned_all, mut mature_all) = (0, 0, 0);
        for t in &pack.tracks {
            let lessons: Vec<&Lesson> = pack.lessons.iter().filter(|l| l.track == t.id).collect();
            let (mut items, mut learned, mut mature) = (0, 0, 0);
            for (item, track) in &item_tracks {
                if *track != t.id {
                    continue;
                }
                items += 1;
                match status(by_item.get(item).map(Vec::as_slice).unwrap_or(&[])) {
                    "new" => {}
                    "mature" => {
                        learned += 1;
                        mature += 1;
                    }
                    _ => learned += 1,
                }
            }
            total += items;
            learned_all += learned;
            mature_all += mature;
            tracks.push(json!({
                "id": t.id, "title": t.title, "description": t.description,
                "lessons_total": lessons.len(),
                "lessons_done": lessons.iter().filter(|l| progress.done.contains(&l.id)).count(),
                "items_total": items, "items_learned": learned, "items_mature": mature,
                "next_lesson": lessons.iter().find(|l| !progress.done.contains(&l.id))
                    .map(|l| Self::lesson_summary(pack, l, &progress)),
            }));
        }

        // Reviews and activity count across the pack and everything it builds on.
        let family = self.family(pack);
        let (mut due_now, mut next_due) = (0, None::<i64>);
        let mut forecast = [0u32; 7];
        let (mut reviewed, mut correct) = (0, 0);
        let mut days: HashSet<i64> = HashSet::new();
        let day_start = today * DAY - tz * 60;
        for member in &family {
            let cards = if member.id == pack.id { None } else { Some(Progress::load(&store, member)?.cards) };
            for c in cards.as_ref().unwrap_or(&progress.cards) {
                if c.state.due <= now {
                    due_now += 1;
                } else {
                    next_due = Some(next_due.map_or(c.state.due, |d| d.min(c.state.due)));
                }
                let d = (local_day(c.state.due, tz) - today).max(0);
                if d < 7 {
                    forecast[d as usize] += 1;
                }
            }
            let todays = store.reviews_since(&member.id, day_start)?;
            reviewed += todays.len();
            correct += todays.iter().filter(|(_, g)| *g > 1).count();
            days.extend(store.activity_times(&member.id)?.into_iter().map(|ts| local_day(ts, tz)));
        }
        let mut streak = 0;
        let mut d = if days.contains(&today) { today } else { today - 1 };
        while days.contains(&d) {
            streak += 1;
            d -= 1;
        }

        let next_lesson = pack
            .path
            .iter()
            .find(|id| !progress.done.contains(*id))
            .and_then(|id| pack.lesson(id).ok())
            .map(|l| Self::lesson_summary(pack, l, &progress));
        let missing: Vec<&String> = pack
            .requires
            .iter()
            .filter(|id| !self.packs.iter().any(|p| &p.id == *id))
            .collect();

        Ok(json!({
            "pack": {
                "id": pack.id, "title": pack.title, "language": pack.language,
                "language_name": pack.language_name, "level": pack.level,
            },
            "builds_on": family[1..].iter().map(|p| json!({ "id": p.id, "title": p.title })).collect::<Vec<_>>(),
            "missing_requires": missing,
            "due_now": due_now,
            "next_due": next_due,
            "now": now,
            "reviewed_today": reviewed,
            "correct_today": correct,
            "studied_today": days.contains(&today),
            "streak": streak,
            "recent_days": (0..7).map(|i| days.contains(&(today - 6 + i))).collect::<Vec<_>>(),
            "forecast": forecast,
            "items_total": total, "items_learned": learned_all, "items_mature": mature_all,
            "lessons_total": pack.lessons.len(), "lessons_done": progress.done.len(),
            "has_exam": pack.exam.is_some(),
            "tracks": tracks,
            "next_lesson": next_lesson,
        }))
    }

    fn lessons(&self, pack: &Pack) -> Result<Value> {
        let progress = Progress::load(&self.store(), pack)?;
        let tracks: Vec<Value> = pack
            .tracks
            .iter()
            .map(|t| {
                json!({
                    "id": t.id, "title": t.title, "description": t.description,
                    "lessons": pack.lessons.iter().filter(|l| l.track == t.id)
                        .map(|l| Self::lesson_summary(pack, l, &progress)).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(json!({ "tracks": tracks, "path": pack.path }))
    }

    /// An item as the UI wants it: the pack data plus things worth resolving here.
    fn item_view(pack: &Pack, id: &str) -> Result<Value> {
        let item = pack.item(id)?;
        let mut v: Map<String, Value> = item.clone();
        v.insert("id".into(), json!(id));
        let text = str_field(item, "text");
        if let Some(strokes) = pack.strokes_for(text) {
            v.insert("strokes".into(), json!(strokes));
        }
        match kind(item) {
            "glyph" => {
                let words: Vec<Value> = str_list(item, "words")
                    .iter()
                    .filter_map(|wid| pack.items.get(wid).map(|w| (wid, w)))
                    .map(|(wid, w)| {
                        json!({
                            "id": wid, "text": str_field(w, "text"),
                            "reading": str_field(w, "reading"), "meanings": w.get("meanings"),
                        })
                    })
                    .collect();
                v.insert("word_list".into(), json!(words));
            }
            "word" => {
                let mut seen = HashSet::new();
                let glyphs: Vec<Value> = text
                    .chars()
                    .filter(|ch| seen.insert(*ch))
                    .filter_map(|ch| {
                        let gid = format!("j:{ch}");
                        pack.items.get(&gid).map(|g| {
                            json!({ "id": gid, "text": ch.to_string(), "meanings": g.get("meanings") })
                        })
                    })
                    .collect();
                if !glyphs.is_empty() {
                    v.insert("glyphs".into(), json!(glyphs));
                }
            }
            _ => {}
        }
        let mut view = Value::Object(v);
        Self::drop_missing_audio(pack, &mut view);
        Ok(view)
    }

    /// The item view for lessons and the reference shelves: a kanji's example
    /// words may come from a course this one builds on, so look there too.
    fn full_item_view(&self, pack: &Pack, id: &str) -> Result<Value> {
        let mut v = Self::item_view(pack, id)?;
        let item = pack.item(id)?;
        if kind(item) == "glyph" {
            let family = self.family(pack);
            let words: Vec<Value> = str_list(item, "words")
                .iter()
                .filter_map(|wid| family.iter().find_map(|p| p.items.get(wid)).map(|w| (wid, w)))
                .take(6)
                .map(|(wid, w)| {
                    json!({
                        "id": wid, "text": str_field(w, "text"),
                        "reading": str_field(w, "reading"), "meanings": w.get("meanings"),
                    })
                })
                .collect();
            v["word_list"] = json!(words);
        }
        Ok(v)
    }

    /// Remove references to recordings the pack does not have (a course whose
    /// audio has not been recorded yet), so the UI shows no dead play buttons.
    fn drop_missing_audio(pack: &Pack, v: &mut Value) {
        match v {
            Value::Object(o) => {
                let missing = o.get("audio").and_then(Value::as_str).is_some_and(|clip| {
                    pack.audio.as_ref().and_then(|b| b.get(clip)).is_none()
                });
                if missing {
                    o.remove("audio");
                }
                o.values_mut().for_each(|x| Self::drop_missing_audio(pack, x));
            }
            Value::Array(a) => a.iter_mut().for_each(|x| Self::drop_missing_audio(pack, x)),
            _ => {}
        }
    }

    fn meaning_choices(pack: &Pack, id: &str, item: &Item) -> (String, Vec<String>) {
        let answer = gloss(item);
        let core = core_gloss(item);
        let (k, pos, text) = (kind(item), str_field(item, "pos"), str_field(item, "text"));
        // Near-synonyms the course has listed: never a fair wrong answer.
        let synonyms = str_list(item, "not_with");
        let (mut close, mut other) = (vec![], vec![]);
        for (oid, o) in &pack.items {
            if oid == id || kind(o) != k || str_field(o, "text") == text || core_gloss(o) == core {
                continue;
            }
            if synonyms.contains(oid) {
                continue;
            }
            if k == "word" && str_field(o, "pos") == pos {
                close.push(gloss(o));
            } else {
                other.push(gloss(o));
            }
        }
        fastrand::shuffle(&mut close);
        fastrand::shuffle(&mut other);
        let mut choices = vec![answer.clone()];
        for g in close.into_iter().chain(other) {
            if choices.len() == 4 {
                break;
            }
            if !choices.contains(&g) {
                choices.push(g);
            }
        }
        fastrand::shuffle(&mut choices);
        (answer, choices)
    }

    /// Build the question for one card. `drill` picks a specific grammar drill;
    /// reviews leave it as None and get a random one each time.
    fn question(pack: &Pack, id: &str, facet: &str, drill: Option<usize>) -> Result<Value> {
        let item = pack.item(id)?;
        let mut q = json!({
            "pack": pack.id,
            "card": card_id(&pack.id, id, facet),
            "item_id": id,
            "facet": facet,
            "kind": kind(item),
            "item": Self::item_view(pack, id)?,
        });
        let extra = match facet {
            "read" => json!({ "mode": "type", "answers": str_list(item, "roman") }),
            "reading" => {
                let mut answers = vec![str_field(item, "reading").to_string()];
                answers.extend(str_list(item, "alt_readings"));
                json!({ "mode": "type", "answers": answers })
            }
            "write" => {
                // `answers` holds every spelling that counts; `also` holds the words
                // of its synonym group, which are right too but not the one asked for.
                let mut answers = str_list(item, "answers");
                if answers.is_empty() {
                    answers.push(str_field(item, "text").to_string());
                }
                let also: Vec<String> = str_list(item, "not_with")
                    .iter()
                    .filter_map(|o| pack.items.get(o.as_str()))
                    .flat_map(|o| {
                        let a = str_list(o, "answers");
                        if a.is_empty() { vec![str_field(o, "text").to_string()] } else { a }
                    })
                    .collect();
                json!({ "mode": "type", "answers": answers, "also": also })
            }
            "meaning" => {
                let (answer, choices) = Self::meaning_choices(pack, id, item);
                json!({ "mode": "choice", "answers": [answer], "choices": choices })
            }
            "drill" => {
                let drills = item.get("drills").and_then(Value::as_array).cloned().unwrap_or_default();
                if drills.is_empty() {
                    return Err(Error::Invalid(format!("{id} has no drills")));
                }
                let i = drill.unwrap_or_else(|| fastrand::usize(..drills.len())) % drills.len();
                let d = &drills[i];
                let answer = d.get("a").and_then(Value::as_str).unwrap_or("").to_string();
                let mut choices = vec![answer.clone()];
                choices.extend(
                    d.get("wrong")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|w| w.as_str().map(String::from)),
                );
                fastrand::shuffle(&mut choices);
                json!({ "mode": "choice", "answers": [answer], "choices": choices, "drill": d })
            }
            "comprehend" => {
                // A passage is reviewed with one of its questions, like a grammar point.
                let all = item.get("questions").and_then(Value::as_array).cloned().unwrap_or_default();
                if all.is_empty() {
                    return Err(Error::Invalid(format!("{id} has no questions")));
                }
                let ask = &all[drill.unwrap_or_else(|| fastrand::usize(..all.len())) % all.len()];
                let answer = ask.get("a").and_then(Value::as_str).unwrap_or("").to_string();
                let mut choices = vec![answer.clone()];
                choices.extend(
                    ask.get("wrong")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|w| w.as_str().map(String::from)),
                );
                fastrand::shuffle(&mut choices);
                json!({ "mode": "choice", "answers": [answer], "choices": choices, "ask": ask })
            }
            "listen" => {
                let mut choices = str_list(item, "choices");
                if !item.get("fixed").and_then(Value::as_bool).unwrap_or(false) {
                    fastrand::shuffle(&mut choices);
                }
                json!({ "mode": "choice", "answers": [str_field(item, "answer")], "choices": choices })
            }
            other => return Err(Error::Invalid(format!("unknown facet {other}"))),
        };
        if let (Some(q), Value::Object(extra)) = (q.as_object_mut(), extra) {
            q.extend(extra);
        }
        Ok(q)
    }

    fn lesson(&self, pack: &Pack, id: &str) -> Result<Value> {
        let lesson = pack.lesson(id)?;
        let progress = Progress::load(&self.store(), pack)?;
        // A finished lesson that has gained items teaches only the new ones.
        let learned: HashSet<&str> = progress.cards.iter().map(|c| c.item.as_str()).collect();
        let grown = progress.grown.contains_key(id);
        let teach: Vec<&String> = lesson
            .items
            .iter()
            .filter(|i| !grown || !learned.contains(i.as_str()))
            .collect();
        let items: Vec<Value> = teach.iter().map(|i| self.full_item_view(pack, i)).collect::<Result<_>>()?;

        // Quiz in rounds: every item's first facet, then every item's second one.
        let mut questions = vec![];
        for round in 0.. {
            let mut batch = vec![];
            for iid in &teach {
                let item = pack.item(iid)?;
                let fs = facets(item);
                // Grammar points and reading passages ask every question they have.
                let many = match kind(item) {
                    "grammar" => Some(("drills", "drill")),
                    "reading" => Some(("questions", "comprehend")),
                    _ => None,
                };
                if let Some((field, facet)) = many {
                    if round == 0 {
                        let n = item.get(field).and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                        for d in 0..n {
                            batch.push(Self::question(pack, iid, facet, Some(d))?);
                        }
                    }
                } else if let Some(f) = fs.get(round) {
                    batch.push(Self::question(pack, iid, f, None)?);
                }
            }
            if batch.is_empty() {
                break;
            }
            fastrand::shuffle(&mut batch);
            questions.extend(batch);
        }

        let mut summary = Self::lesson_summary(pack, lesson, &progress);
        if let Some(o) = summary.as_object_mut() {
            o.insert("note".into(), json!(lesson.note));
        }
        Ok(json!({ "lesson": summary, "items": items, "questions": questions }))
    }

    fn complete_lesson(&self, pack: &Pack, id: &str, now: i64) -> Result<Value> {
        let lesson = pack.lesson(id)?;
        let store = self.store();
        let added = store.transaction(|s| {
            let mut added = 0;
            for iid in &lesson.items {
                for f in facets(pack.item(iid)?) {
                    let state = srs::new_card(now, &self.cfg);
                    if s.add_card(&card_id(&pack.id, iid, f), &pack.id, iid, f, &state, now)? {
                        added += 1;
                    }
                }
            }
            s.complete_lesson(&pack.id, id, now)?;
            Ok(added)
        })?;
        Ok(json!({ "cards_added": added }))
    }

    fn review_queue(&self, pack: &Pack, limit: usize, now: i64) -> Result<Value> {
        // Due cards from this pack and the packs it builds on, short-step cards
        // first, then the most overdue.
        let mut due: Vec<(&Pack, CardRow)> = vec![];
        {
            let store = self.store();
            for member in self.family(pack) {
                let cards = Progress::load(&store, member)?.cards;
                due.extend(cards.into_iter().filter(|c| c.state.due <= now).map(|c| (member, c)));
            }
        }
        due.sort_by_key(|(_, c)| (c.state.phase == Phase::Review, c.state.due));
        due.truncate(limit);
        let mut out: Vec<Value> = vec![];
        for (member, c) in &due {
            let mut q = Self::question(member, &c.item, &c.facet, None)?;
            if let Some(o) = q.as_object_mut() {
                o.insert("phase".into(), json!(c.state.phase));
            }
            out.push(q);
        }
        // Keep two cards of the same item from landing back to back.
        for i in 1..out.len() {
            if out[i]["item_id"] == out[i - 1]["item_id"] && i + 1 < out.len() {
                out.swap(i, i + 1);
            }
        }
        Ok(Value::Array(out))
    }

    fn answer(&self, card: &str, grade: Grade, now: i64) -> Result<Value> {
        let pack_id = card.split('|').next().unwrap_or("");
        let store = self.store();
        let row = store
            .card(card)?
            .ok_or_else(|| Error::NotFound(format!("card {card}")))?;
        let fuzz = 0.95 + fastrand::f64() * 0.1;
        let next: CardState = srs::review(&row.state, grade, now, &self.cfg, fuzz);
        store.transaction(|s| {
            s.save_review(pack_id, card, row.state.phase, &next, grade as i64, now)
        })?;
        Ok(json!({
            "phase": next.phase,
            "interval": next.interval,
            "due": next.due,
            "due_in": next.due - now,
            "requeue": next.phase != Phase::Review && next.due - now <= REQUEUE_WINDOW,
        }))
    }

    fn items(&self, pack: &Pack, want: &str) -> Result<Value> {
        let progress = Progress::load(&self.store(), pack)?;
        let by_item = progress.by_item();
        let mut seen = HashSet::new();
        let mut out = vec![];
        for l in &pack.lessons {
            for iid in &l.items {
                let item = pack.item(iid)?;
                if kind(item) != want || !seen.insert(iid.as_str()) {
                    continue;
                }
                let mut v = item.clone();
                for heavy in ["drills", "examples", "explanation", "words"] {
                    v.remove(heavy);
                }
                v.insert("id".into(), json!(iid));
                v.insert("lesson".into(), json!(l.id));
                v.insert("lesson_unit".into(), json!(l.unit));
                v.insert(
                    "status".into(),
                    json!(status(by_item.get(iid.as_str()).map(Vec::as_slice).unwrap_or(&[]))),
                );
                out.push(Value::Object(v));
            }
        }
        Ok(Value::Array(out))
    }

    fn item(&self, pack: &Pack, id: &str) -> Result<Value> {
        // A kanji page can link to a word taught by a course this one builds on.
        let pack = match pack.items.get(id) {
            Some(_) => pack,
            None => self.family(pack).into_iter().find(|p| p.items.contains_key(id)).unwrap_or(pack),
        };
        let mut v = self.full_item_view(pack, id)?;
        let cards = Progress::load(&self.store(), pack)?.cards;
        let mine: Vec<&CardRow> = cards.iter().filter(|c| c.item == id).collect();
        let lesson = pack.lessons.iter().find(|l| l.items.iter().any(|i| i == id));
        if let Some(o) = v.as_object_mut() {
            o.insert("status".into(), json!(status(&mine)));
            o.insert(
                "cards".into(),
                json!(mine.iter().map(|c| json!({
                    "facet": c.facet, "phase": c.state.phase, "interval": c.state.interval,
                    "due": c.state.due, "reps": c.state.reps, "lapses": c.state.lapses,
                })).collect::<Vec<_>>()),
            );
            o.insert(
                "lesson".into(),
                json!(lesson.map(|l| json!({ "id": l.id, "title": l.title, "track": l.track }))),
            );
        }
        Ok(v)
    }

    fn stats(&self, pack: &Pack, now: i64, tz: i64) -> Result<Value> {
        const DAYS: i64 = 30;
        let store = self.store();
        let today = local_day(now, tz);
        let first = today - (DAYS - 1);
        let reviews = store.reviews_since(&pack.id, first * DAY - tz * 60)?;
        let mut per_day = vec![(0u32, 0u32); DAYS as usize];
        for (ts, grade) in &reviews {
            let i = local_day(*ts, tz) - first;
            if (0..DAYS).contains(&i) {
                per_day[i as usize].0 += 1;
                if *grade > 1 {
                    per_day[i as usize].1 += 1;
                }
            }
        }
        let cards = Progress::load(&store, pack)?.cards;
        let (mut learning, mut young, mut mature) = (0, 0, 0);
        for c in &cards {
            match c.state.phase {
                Phase::Review if c.state.interval >= MATURE_DAYS => mature += 1,
                Phase::Review => young += 1,
                _ => learning += 1,
            }
        }
        let correct: u32 = per_day.iter().map(|d| d.1).sum();
        Ok(json!({
            "days": per_day.iter().enumerate().map(|(i, (n, ok))| json!({
                "date": date_string(first + i as i64), "reviews": n, "correct": ok,
            })).collect::<Vec<_>>(),
            "reviews": reviews.len(),
            "correct": correct,
            "cards": { "total": cards.len(), "learning": learning, "young": young, "mature": mature },
            "lapses": cards.iter().map(|c| c.state.lapses as u64).sum::<u64>(),
        }))
    }

    fn audio(&self, pack: &Pack, clip: &str) -> Result<Value> {
        let bundle = pack
            .audio
            .as_ref()
            .ok_or_else(|| Error::NotFound(format!("audio for {}", pack.id)))?;
        let bytes = bundle.get(clip).ok_or_else(|| Error::NotFound(format!("audio clip {clip}")))?;
        Ok(json!({ "mime": bundle.mime, "data": base64(bytes) }))
    }

    fn pack_exam<'a>(&self, pack: &'a Pack) -> Result<&'a Value> {
        pack.exam
            .as_ref()
            .ok_or_else(|| Error::NotFound(format!("a mock exam in {}", pack.id)))
    }

    fn exam_info(&self, pack: &Pack) -> Result<Value> {
        let mut info = exam::info(self.pack_exam(pack)?);
        let history: Vec<Value> = self
            .store()
            .exams(&pack.id)?
            .iter()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect();
        if let Some(o) = info.as_object_mut() {
            o.insert("history".into(), json!(history));
            o.insert("has_audio".into(), json!(pack.audio.is_some()));
        }
        Ok(info)
    }

    fn exam_start(&self, pack: &Pack, now: i64) -> Result<Value> {
        let (mut paper, key) = exam::generate(self.pack_exam(pack)?);
        let id = format!("{now}-{:08x}", fastrand::u32(..));
        let mut sittings = self.sittings.lock().unwrap_or_else(|e| e.into_inner());
        sittings.clear(); // one sitting at a time; an abandoned one is dropped
        sittings.insert(id.clone(), (pack.id.clone(), key));
        if let Some(o) = paper.as_object_mut() {
            o.insert("id".into(), json!(id));
        }
        Ok(paper)
    }

    fn exam_submit(&self, id: &str, given: &Map<String, Value>, now: i64) -> Result<Value> {
        let (pack_id, key) = self
            .sittings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
            .ok_or_else(|| Error::NotFound("that exam sitting (it was already handed in)".into()))?;
        let pack = self.pack(&pack_id)?;
        let mut result = exam::score(self.pack_exam(pack)?, &key, given);
        if let Some(o) = result.as_object_mut() {
            o.insert("ts".into(), json!(now));
            // The stored summary leaves out the per-question detail.
            let mut summary = o.clone();
            summary.remove("answers");
            self.store().add_exam(&pack_id, now, &Value::Object(summary).to_string())?;
        }
        Ok(result)
    }

    fn settings(&self) -> Result<Value> {
        let mut out = Map::new();
        for (k, v) in self.store().settings()? {
            out.insert(k, serde_json::from_str(&v).unwrap_or(Value::Null));
        }
        Ok(Value::Object(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_800_000_000;

    fn app() -> App {
        let builtin: crate::pack::Builtin = (
            include_str!("../../../packs/ja-n5.json"),
            Some(include_bytes!("../../../packs/ja-n5.audio")),
        );
        let (packs, problems) = crate::pack::load_packs(&[builtin], None);
        assert!(problems.is_empty(), "{problems:?}");
        App::new(packs, Store::open_in_memory().unwrap())
    }

    fn call(app: &App, cmd: &str, args: Value, now: i64) -> Value {
        app.dispatch_at(cmd, &args, now).unwrap_or_else(|e| panic!("{cmd}: {e}"))
    }

    #[test]
    fn dates() {
        assert_eq!(date_string(0), "1970-01-01");
        assert_eq!(date_string(19_782), "2024-02-29");
        assert_eq!(date_string(local_day(1_800_000_000, 0)), "2027-01-15");
        // 23:30 UTC is already the next day in Tokyo.
        assert_eq!(local_day(23 * 3600 + 1800, 540), 1);
    }

    #[test]
    fn every_item_is_taught_and_yields_a_valid_question() {
        let app = app();
        let pack = &app.packs[0];
        let taught = pack.item_tracks();
        for (id, item) in &pack.items {
            assert!(taught.contains_key(id.as_str()), "{id} is not in any lesson");
            let fs = facets(item);
            assert!(!fs.is_empty(), "{id} has no cards");
            for f in fs {
                let q = App::question(pack, id, f, None).unwrap();
                let answers = q["answers"].as_array().unwrap();
                assert!(!answers.is_empty() && answers.iter().all(|a| !a.as_str().unwrap().is_empty()));
                if q["mode"] == "choice" {
                    let choices: Vec<&str> =
                        q["choices"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
                    let unique: HashSet<&&str> = choices.iter().collect();
                    // Spoken listening options come in threes, everything else in fours.
                    let want = if q["item"]["fixed"] == true { 3 } else { 4 };
                    assert_eq!(choices.len(), want, "{id} {f}: {choices:?}");
                    assert_eq!(unique.len(), want, "{id} {f}: {choices:?}");
                    assert!(choices.contains(&answers[0].as_str().unwrap()));
                }
            }
        }
    }

    #[test]
    fn the_path_covers_every_lesson_once() {
        let app = app();
        let pack = &app.packs[0];
        let unique: HashSet<&String> = pack.path.iter().collect();
        assert_eq!(unique.len(), pack.path.len());
        assert_eq!(pack.path.len(), pack.lessons.len());
    }

    #[test]
    fn a_lesson_feeds_the_review_queue() {
        let app = app();
        let p = json!({ "pack": "ja-n5" });
        let o = call(&app, "overview", p.clone(), T0);
        assert_eq!(o["due_now"], 0);
        assert_eq!(o["next_lesson"]["id"], "kana-h-a");
        assert_eq!(o["streak"], 0);

        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "kana-h-a" }), T0);
        assert_eq!(l["items"].as_array().unwrap().len(), 5);
        assert_eq!(l["questions"].as_array().unwrap().len(), 5);
        assert!(l["items"][0]["strokes"].as_array().unwrap().len() >= 2);

        let done = json!({ "pack": "ja-n5", "lesson": "kana-h-a" });
        assert_eq!(call(&app, "complete_lesson", done.clone(), T0)["cards_added"], 5);
        // Completing it twice adds nothing.
        assert_eq!(call(&app, "complete_lesson", done, T0)["cards_added"], 0);

        // Nothing is due straight away, everything is ten minutes later.
        assert_eq!(call(&app, "review_queue", p.clone(), T0).as_array().unwrap().len(), 0);
        let queue = call(&app, "review_queue", p.clone(), T0 + 600);
        let queue = queue.as_array().unwrap();
        assert_eq!(queue.len(), 5);

        let card = queue[0]["card"].as_str().unwrap();
        let wrong = call(&app, "answer", json!({ "card": card, "grade": 1 }), T0 + 600);
        assert_eq!(wrong["requeue"], true);
        assert_eq!(wrong["due_in"], 60);
        for q in &queue[1..] {
            let r = call(&app, "answer", json!({ "card": q["card"], "grade": 3 }), T0 + 600);
            assert_eq!(r["phase"], "review");
            assert_eq!(r["requeue"], false);
        }

        let o = call(&app, "overview", p.clone(), T0 + 700);
        assert_eq!(o["due_now"], 1);
        assert_eq!(o["reviewed_today"], 5);
        assert_eq!(o["correct_today"], 4);
        assert_eq!(o["streak"], 1);
        assert_eq!(o["next_lesson"]["id"], "kana-h-ka");
        assert_eq!(o["tracks"][0]["items_learned"], 5);
        assert_eq!(o["tracks"][0]["lessons_done"], 1);

        // The next day the four graduated cards are due again.
        let o = call(&app, "overview", p.clone(), T0 + DAY + 700);
        assert_eq!(o["due_now"], 5);
        assert_eq!(o["streak"], 1);
        let stats = call(&app, "stats", p.clone(), T0 + 700);
        assert_eq!(stats["reviews"], 5);
        assert_eq!(stats["cards"]["learning"], 1);
        assert_eq!(stats["cards"]["young"], 4);

        call(&app, "reset_progress", p.clone(), T0);
        assert_eq!(call(&app, "overview", p, T0)["items_learned"], 0);
    }

    #[test]
    fn words_get_meaning_and_reading_cards() {
        let app = app();
        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "vocab-family-1" }), T0);
        let qs = l["questions"].as_array().unwrap();
        let n = l["items"].as_array().unwrap().len();
        assert!(qs.len() > n, "kanji words should add reading questions");
        assert!(qs[..n].iter().all(|q| q["facet"] == "meaning"));
        assert!(qs[n..].iter().all(|q| q["facet"] == "reading"));

        let item = call(&app, "item", json!({ "pack": "ja-n5", "item": "j:日" }), T0);
        assert_eq!(item["status"], "new");
        assert!(!item["word_list"].as_array().unwrap().is_empty());
        assert_eq!(item["strokes"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn grammar_lessons_quiz_every_drill() {
        let app = app();
        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "grammar-desu" }), T0);
        assert_eq!(l["questions"].as_array().unwrap().len(), 4);
        assert!(l["questions"][0]["drill"]["q"].as_str().unwrap().contains("＿＿"));
    }

    #[test]
    fn every_clip_the_pack_names_is_in_the_audio_bundle() {
        fn collect(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    for (k, x) in o {
                        match x.as_str() {
                            Some(s) if k == "audio" => out.push(s.to_string()),
                            _ => collect(x, out),
                        }
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
                _ => {}
            }
        }
        let app = app();
        let pack = &app.packs[0];
        let mut ids = vec![];
        for item in pack.items.values() {
            collect(&Value::Object(item.clone()), &mut ids);
        }
        collect(pack.exam.as_ref().unwrap(), &mut ids);
        let bundle = pack.audio.as_ref().expect("audio bundle loads");
        assert!(ids.len() > 900, "only {} clips referenced", ids.len());
        for id in &ids {
            let clip = bundle.get(id).unwrap_or_else(|| panic!("clip {id} missing"));
            assert_eq!(&clip[..4], b"OggS", "clip {id} is not Ogg");
        }
        let got = call(&app, "audio", json!({ "pack": "ja-n5", "clip": ids[0] }), T0);
        assert_eq!(got["mime"], "audio/ogg");
        assert!(got["data"].as_str().unwrap().starts_with("T2dnUw"));
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
    }

    #[test]
    fn listening_lessons_ask_from_audio() {
        let app = app();
        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "listen-reply" }), T0);
        let qs = l["questions"].as_array().unwrap();
        assert_eq!(qs.len(), 6);
        for q in qs {
            assert_eq!(q["facet"], "listen");
            // Spoken options keep their order, because the recording numbers them.
            assert_eq!(q["choices"], json!(["1", "2", "3"]));
            assert!(q["item"]["audio"].is_string());
        }
        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "listen-task" }), T0);
        assert_eq!(l["questions"][0]["choices"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn a_mock_exam_has_the_n5_shape_and_scores_like_it() {
        let app = app();
        let p = json!({ "pack": "ja-n5" });
        let info = call(&app, "exam_info", p.clone(), T0);
        let shape: Vec<(i64, i64)> = info["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (s["minutes"].as_i64().unwrap(), s["questions"].as_i64().unwrap()))
            .collect();
        assert_eq!(shape, vec![(20, 21), (40, 22), (30, 24)]);
        assert_eq!(info["history"], json!([]));

        // Sit it twice: once knowing everything, once knowing nothing.
        let exam_json = app.packs[0].exam.as_ref().unwrap();
        for perfect in [true, false] {
            let paper = call(&app, "exam_start", p.clone(), T0);
            let mut answers = Map::new();
            let mut ids = HashSet::new();
            for s in paper["sections"].as_array().unwrap() {
                for part in s["parts"].as_array().unwrap() {
                    for q in part["questions"].as_array().unwrap() {
                        let id = q["id"].as_str().unwrap();
                        assert!(ids.insert(id.to_string()), "question {id} appears twice");
                        assert!(q.get("answer").is_none(), "the paper must not carry answers");
                        // Look the answer up in the pack, the way no test-taker can.
                        let answer = exam_json["sections"].as_array().unwrap().iter()
                            .flat_map(|s| s["parts"].as_array().unwrap())
                            .flat_map(|p| p["sets"].as_array().unwrap())
                            .flat_map(|s| s["questions"].as_array().unwrap())
                            .find(|x| x["id"] == q["id"]).unwrap()["answer"].clone();
                        assert!(q["choices"].as_array().unwrap().contains(&answer), "{id}");
                        if perfect {
                            answers.insert(id.to_string(), answer);
                        }
                    }
                }
            }
            assert_eq!(ids.len(), 67);
            let args = json!({ "exam": paper["id"], "answers": answers });
            let r = call(&app, "exam_submit", args.clone(), T0 + 100);
            if perfect {
                assert_eq!((r["total"].as_i64(), r["passed"].as_bool()), (Some(180), Some(true)));
                assert_eq!(r["scores"][0]["score"], 120);
                assert_eq!(r["scores"][1]["score"], 60);
            } else {
                assert_eq!((r["total"].as_i64(), r["passed"].as_bool()), (Some(0), Some(false)));
            }
            assert_eq!(r["answers"].as_object().unwrap().len(), 67);
            // A sitting can be handed in once.
            assert!(app.dispatch_at("exam_submit", &args, T0 + 101).is_err());
        }
        let history = call(&app, "exam_info", p, T0 + 200)["history"].clone();
        assert_eq!(history.as_array().unwrap().len(), 2);
        assert!(history[0].get("answers").is_none());
    }

    #[test]
    fn exam_pass_marks_apply_per_section() {
        let exam_json = json!({
            "sections": [
                { "id": "a", "parts": [{ "id": "p", "title": "P", "take": 4, "sets": [] }] },
                { "id": "b", "parts": [{ "id": "q", "title": "Q", "take": 4, "sets": [] }] },
            ],
            "scoring": { "pass_total": 80, "sections": [
                { "id": "language", "from": ["a"], "max": 120, "pass": 38 },
                { "id": "listening", "from": ["b"], "max": 60, "pass": 19 },
            ]},
        });
        let key: Vec<KeyEntry> = (0..8)
            .map(|i| KeyEntry {
                id: format!("q{i}"),
                section: if i < 4 { "a" } else { "b" }.into(),
                part: if i < 4 { "p" } else { "q" }.into(),
                answer: "yes".into(),
                review: Value::Null,
            })
            .collect();
        let sit = |right: &[usize]| {
            let given: Map<String, Value> = right.iter().map(|i| (format!("q{i}"), json!("yes"))).collect();
            exam::score(&exam_json, &key, &given)
        };
        // Full marks on language alone clears 80 in total but fails listening.
        let r = sit(&[0, 1, 2, 3]);
        assert_eq!((r["total"].as_i64(), r["passed"].as_bool()), (Some(120), Some(false)));
        // 90 + 30 passes both sections and the total.
        let r = sit(&[0, 1, 2, 4, 5]);
        assert_eq!((r["total"].as_i64(), r["passed"].as_bool()), (Some(120), Some(true)));
        // 60 + 15: listening is under its own pass mark.
        let r = sit(&[0, 1, 4]);
        assert_eq!((r["total"].as_i64(), r["passed"].as_bool()), (Some(75), Some(false)));
    }

    #[test]
    fn a_scoring_section_can_take_single_parts_of_a_timed_section() {
        // N3 to N1: grammar and reading share a timed section but score apart.
        let exam_json = json!({
            "sections": [
                { "id": "vocab", "parts": [{ "id": "v", "title": "V", "take": 2, "sets": [] }] },
                { "id": "mixed", "parts": [
                    { "id": "grammar", "title": "G", "take": 2, "sets": [] },
                    { "id": "reading", "title": "R", "take": 2, "sets": [] },
                ] },
            ],
            "scoring": { "pass_total": 95, "sections": [
                { "id": "language", "from": ["vocab", "grammar"], "max": 60, "pass": 19 },
                { "id": "reading", "from": ["reading"], "max": 60, "pass": 19 },
            ]},
        });
        let parts = [("vocab", "v"), ("vocab", "v"), ("mixed", "grammar"), ("mixed", "grammar"), ("mixed", "reading"), ("mixed", "reading")];
        let key: Vec<KeyEntry> = parts
            .iter()
            .enumerate()
            .map(|(i, (sec, part))| KeyEntry {
                id: format!("q{i}"),
                section: (*sec).into(),
                part: (*part).into(),
                answer: "yes".into(),
                review: Value::Null,
            })
            .collect();
        let given: Map<String, Value> = [0, 1, 2, 4].iter().map(|i| (format!("q{i}"), json!("yes"))).collect();
        let r = exam::score(&exam_json, &key, &given);
        // Language: 3 of 4 → 45; reading: 1 of 2 → 30.
        assert_eq!(r["scores"][0]["score"].as_i64(), Some(45));
        assert_eq!(r["scores"][1]["score"].as_i64(), Some(30));
    }

    /// A tiny pack: one vocabulary lesson, `l1`, holding the given words.
    fn mini(id: &str, requires: &[&str], words: &[&str], renamed: Value) -> Pack {
        let items: Map<String, Value> = words
            .iter()
            .map(|w| {
                let item = json!({ "kind": "word", "text": w, "reading": w, "meanings": [format!("meaning of {w}")] });
                (format!("v:{w}"), item)
            })
            .collect();
        let ids: Vec<&String> = items.keys().collect();
        Pack::from_json(
            &json!({
                "format": 1, "id": id, "language": "xx", "title": id, "requires": requires,
                "tracks": [{ "id": "vocab", "title": "Vocabulary" }],
                "lessons": [{ "id": "l1", "track": "vocab", "title": "One", "items": ids }],
                "items": items, "renamed": renamed,
            })
            .to_string(),
        )
        .expect("mini pack is valid")
    }

    /// A database file that outlives one `App`, to test what happens across restarts.
    fn scratch_db(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("manabi-test-{}-{name}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn progress_follows_a_renamed_item() {
        let db = scratch_db("rename");
        let p = json!({ "pack": "m" });
        let lesson = json!({ "pack": "m", "lesson": "l1" });
        {
            let app = App::new(vec![mini("m", &[], &["old", "b", "c", "d"], json!({}))], Store::open(&db).unwrap());
            call(&app, "complete_lesson", lesson.clone(), T0);
            call(&app, "answer", json!({ "card": "m|v:old|meaning", "grade": 3 }), T0 + 600);
        }
        // The course renames v:old to v:new. The card and its history move with it.
        let pack = mini("m", &[], &["new", "b", "c", "d"], json!({ "v:old": "v:new" }));
        let app = App::new(vec![pack], Store::open(&db).unwrap());
        let item = call(&app, "item", json!({ "pack": "m", "item": "v:new" }), T0 + 700);
        assert_eq!(item["cards"][0]["phase"], "review");
        assert_eq!(item["cards"][0]["reps"], 1);
        let o = call(&app, "overview", p, T0 + 700);
        assert_eq!((o["items_learned"].as_i64(), o["lessons_done"].as_i64()), (Some(4), Some(1)));
        assert_eq!(call(&app, "lesson", lesson, T0 + 700)["lesson"]["new_items"], 0);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn cards_for_removed_items_are_ignored() {
        let db = scratch_db("orphan");
        {
            let app = App::new(vec![mini("m", &[], &["a", "b", "gone"], json!({}))], Store::open(&db).unwrap());
            call(&app, "complete_lesson", json!({ "pack": "m", "lesson": "l1" }), T0);
        }
        let app = App::new(vec![mini("m", &[], &["a", "b"], json!({}))], Store::open(&db).unwrap());
        let p = json!({ "pack": "m" });
        let o = call(&app, "overview", p.clone(), T0 + 600);
        assert_eq!(o["due_now"], 2, "the card of the removed item must not count as due");
        assert_eq!(call(&app, "review_queue", p.clone(), T0 + 600).as_array().unwrap().len(), 2);
        assert_eq!(call(&app, "stats", p, T0 + 600)["cards"]["total"], 2);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn a_finished_lesson_that_gains_items_comes_back_with_only_the_new_ones() {
        let db = scratch_db("grown");
        let p = json!({ "pack": "m" });
        let lesson = json!({ "pack": "m", "lesson": "l1" });
        {
            let app = App::new(vec![mini("m", &[], &["a", "b", "c"], json!({}))], Store::open(&db).unwrap());
            call(&app, "complete_lesson", lesson.clone(), T0);
            let o = call(&app, "overview", p.clone(), T0);
            assert_eq!(o["lessons_done"], 1);
            assert!(o["next_lesson"].is_null());
        }
        let app = App::new(vec![mini("m", &[], &["a", "b", "c", "added"], json!({}))], Store::open(&db).unwrap());
        let o = call(&app, "overview", p.clone(), T0 + 10);
        assert_eq!(o["lessons_done"], 0);
        assert_eq!(o["next_lesson"]["new_items"], 1);
        let l = call(&app, "lesson", lesson.clone(), T0 + 10);
        assert_eq!(l["items"].as_array().unwrap().len(), 1);
        assert_eq!(l["items"][0]["id"], "v:added");
        assert_eq!(l["questions"].as_array().unwrap().len(), 1);
        assert_eq!(call(&app, "complete_lesson", lesson, T0 + 10)["cards_added"], 1);
        let o = call(&app, "overview", p, T0 + 10);
        assert_eq!((o["lessons_done"].as_i64(), o["items_learned"].as_i64()), (Some(1), Some(4)));
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn a_course_shares_reviews_with_the_courses_it_builds_on() {
        let base = mini("base", &[], &["a", "b", "c", "d"], json!({}));
        let next = mini("next", &["base"], &["w", "x", "y", "z"], json!({}));
        let other = mini("other", &[], &["q", "r", "s", "t"], json!({}));
        let app = App::new(vec![base, next, other], Store::open_in_memory().unwrap());
        for pack in ["base", "next", "other"] {
            call(&app, "complete_lesson", json!({ "pack": pack, "lesson": "l1" }), T0);
        }
        let later = T0 + 600;
        // Studying "next" brings the "base" cards along; "other" stays separate.
        let o = call(&app, "overview", json!({ "pack": "next" }), later);
        assert_eq!(o["due_now"], 8);
        assert_eq!(o["builds_on"][0]["id"], "base");
        assert_eq!(o["items_total"], 4, "progress figures stay per course");
        let queue = call(&app, "review_queue", json!({ "pack": "next" }), later);
        let packs: HashSet<&str> = queue.as_array().unwrap().iter().map(|q| q["pack"].as_str().unwrap()).collect();
        assert_eq!(queue.as_array().unwrap().len(), 8);
        assert_eq!(packs, HashSet::from(["base", "next"]));
        // Answering a card from the older course is saved against that course.
        let card = queue.as_array().unwrap().iter().find(|q| q["pack"] == "base").unwrap()["card"].clone();
        call(&app, "answer", json!({ "card": card, "grade": 3 }), later);
        assert_eq!(call(&app, "overview", json!({ "pack": "base" }), later)["due_now"], 3);
        assert_eq!(call(&app, "overview", json!({ "pack": "next" }), later)["due_now"], 7);
        assert_eq!(call(&app, "overview", json!({ "pack": "other" }), later)["due_now"], 4);
        // A pack that names a course which is not installed still works, and says so.
        let lone = App::new(vec![mini("next", &["base"], &["w", "x", "y", "z"], json!({}))], Store::open_in_memory().unwrap());
        assert_eq!(call(&lone, "overview", json!({ "pack": "next" }), T0)["missing_requires"], json!(["base"]));
    }

    #[test]
    fn a_course_without_recordings_offers_no_play_buttons() {
        let silent = Pack::from_json(include_str!("../../../packs/ja-n5.json")).unwrap();
        let app = App::new(vec![silent], Store::open_in_memory().unwrap());
        let l = call(&app, "lesson", json!({ "pack": "ja-n5", "lesson": "grammar-desu" }), T0);
        assert!(l["items"][0].get("audio").is_none());
        assert!(l["items"][0]["examples"][0].get("audio").is_none());
        assert!(l["items"][0]["examples"][0]["ja"].is_string());
        // With the bundle loaded the same lesson does have them.
        let l = call(&super::tests::app(), "lesson", json!({ "pack": "ja-n5", "lesson": "grammar-desu" }), T0);
        assert!(l["items"][0]["examples"][0]["audio"].is_string());
    }

    #[test]
    fn the_n5_rename_list_covers_every_old_word_id() {
        let app = app();
        let pack = &app.packs[0];
        let words = pack.items.values().filter(|i| kind(i) == "word").count();
        // Every word's first id, plus the four greetings whose id changed again.
        assert_eq!(pack.renamed.len(), words + 4);
        assert_eq!(pack.renamed["v:食べる:たべる"], "v:taberu");
        assert_eq!(pack.renamed["v:deha"], "v:dewa");
    }

    #[test]
    fn a_kanji_page_can_show_and_open_words_from_a_required_course() {
        let base = Pack::from_json(&json!({
            "format": 1, "id": "b", "language": "xx", "title": "base", "tracks": [{ "id": "vocab", "title": "V" }],
            "lessons": [{ "id": "w", "track": "vocab", "title": "w", "items": ["v:yama"] }],
            "items": { "v:yama": { "kind": "word", "text": "山", "reading": "やま", "meanings": ["mountain"] } },
        }).to_string()).unwrap();
        let next = Pack::from_json(&json!({
            "format": 1, "id": "n", "language": "xx", "title": "next", "requires": ["b"], "tracks": [{ "id": "kanji", "title": "K" }],
            "lessons": [{ "id": "k", "track": "kanji", "title": "k", "items": ["j:山"] }],
            "items": { "j:山": { "kind": "glyph", "text": "山", "meanings": ["mountain"], "words": ["v:yama"] } },
        }).to_string()).unwrap();
        let app = App::new(vec![base, next], Store::open_in_memory().unwrap());
        let kanji = call(&app, "item", json!({ "pack": "n", "item": "j:山" }), T0);
        assert_eq!(kanji["word_list"][0]["text"], "山");
        let lesson = call(&app, "lesson", json!({ "pack": "n", "lesson": "k" }), T0);
        assert_eq!(lesson["items"][0]["word_list"][0]["reading"], "やま");
        let word = call(&app, "item", json!({ "pack": "n", "item": "v:yama" }), T0);
        assert_eq!(word["meanings"][0], "mountain");
    }

    #[test]
    fn a_spanish_word_is_learned_both_ways_and_its_synonyms_count_when_typed() {
        let pack = Pack::from_json(&json!({
            "format": 1, "id": "es", "language": "es", "title": "es", "tracks": [{ "id": "vocab", "title": "V" }],
            "lessons": [{ "id": "w", "track": "vocab", "title": "w", "items": ["v:carro", "v:coche"] }],
            "items": {
                "v:carro": { "kind": "word", "text": "el carro", "reading": "el carro", "meanings": ["car"],
                             "write": true, "answers": ["el carro"], "not_with": ["v:coche"] },
                "v:coche": { "kind": "word", "text": "el coche", "reading": "el coche", "meanings": ["car (in Spain)"],
                             "write": true, "answers": ["el coche"], "not_with": ["v:carro"] },
            },
        }).to_string()).unwrap();
        let app = App::new(vec![pack], Store::open_in_memory().unwrap());
        let lesson = call(&app, "lesson", json!({ "pack": "es", "lesson": "w" }), T0);
        let qs = lesson["questions"].as_array().unwrap();
        let facets: Vec<&str> = qs.iter().map(|q| q["facet"].as_str().unwrap()).collect();
        assert_eq!(facets, ["meaning", "meaning", "write", "write"]);
        // Items are shuffled within a round, so find the card for el carro.
        let write = qs.iter().find(|q| q["facet"] == "write" && q["item_id"] == "v:carro").unwrap();
        assert_eq!(write["mode"], "type");
        assert_eq!(write["answers"][0], "el carro");
        assert_eq!(write["also"][0], "el coche");
    }

    #[test]
    fn listed_synonyms_are_never_wrong_answers_for_each_other() {
        let app = app();
        let pack = &app.packs[0];
        let why = pack.item("v:doushite").unwrap();
        assert_eq!(str_list(why, "not_with"), vec!["v:naze"]);
        let formal = gloss(pack.item("v:naze").unwrap());
        for _ in 0..300 {
            let (_, choices) = App::meaning_choices(pack, "v:doushite", why);
            assert!(!choices.contains(&formal), "{choices:?}");
        }
    }

    #[test]
    fn a_reading_passage_asks_all_its_questions_in_a_lesson_and_one_in_review() {
        let pack = Pack::from_json(
            &json!({
                "format": 1, "id": "r", "language": "xx", "title": "r",
                "tracks": [{ "id": "reading", "title": "Reading" }],
                "lessons": [{ "id": "l1", "track": "reading", "title": "One", "items": ["r:a"] }],
                "items": { "r:a": {
                    "kind": "reading", "text": "A note", "passage": ["line one", "line two"],
                    "questions": [
                        { "q": "first?", "a": "yes", "wrong": ["no", "maybe", "never"], "why": "because" },
                        { "q": "second?", "a": "two", "wrong": ["one", "three", "four"] },
                    ],
                }},
            })
            .to_string(),
        )
        .unwrap();
        let app = App::new(vec![pack], Store::open_in_memory().unwrap());
        let l = call(&app, "lesson", json!({ "pack": "r", "lesson": "l1" }), T0);
        let qs = l["questions"].as_array().unwrap();
        assert_eq!(qs.len(), 2);
        let asked: HashSet<&str> = qs.iter().map(|q| q["ask"]["q"].as_str().unwrap()).collect();
        assert_eq!(asked, HashSet::from(["first?", "second?"]));
        assert_eq!(qs[0]["item"]["passage"], json!(["line one", "line two"]));
        assert_eq!(qs[0]["choices"].as_array().unwrap().len(), 4);
        // One card per passage; its review picks one of the questions.
        assert_eq!(call(&app, "complete_lesson", json!({ "pack": "r", "lesson": "l1" }), T0)["cards_added"], 1);
        let queue = call(&app, "review_queue", json!({ "pack": "r" }), T0 + 600);
        assert_eq!(queue.as_array().unwrap().len(), 1);
        assert_eq!(queue[0]["facet"], "comprehend");
        assert!(queue[0]["answers"][0] == "yes" || queue[0]["answers"][0] == "two");
    }

    #[test]
    fn settings_round_trip_and_bad_input_is_an_error() {
        let app = app();
        call(&app, "set_setting", json!({ "key": "review_limit", "value": 30 }), T0);
        call(&app, "set_setting", json!({ "key": "theme", "value": "dark" }), T0);
        let s = call(&app, "settings", json!({}), T0);
        assert_eq!(s, json!({ "review_limit": 30, "theme": "dark" }));
        assert!(app.dispatch_at("overview", &json!({ "pack": "nope" }), T0).is_err());
        assert!(app.dispatch_at("answer", &json!({ "card": "x", "grade": 9 }), T0).is_err());
        assert!(app.dispatch_at("launch", &json!({}), T0).is_err());
    }
}
