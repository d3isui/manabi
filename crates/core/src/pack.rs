//! Content packs: one JSON file per course (language + level).
//!
//! The core only understands four item kinds and the fields it needs to build
//! questions. Everything else in an item is passed through to the UI untouched,
//! so a pack can carry language-specific extras without a core change.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const PACK_FORMAT: u32 = 1;

pub type Item = Map<String, Value>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub track: String,
    #[serde(default)]
    pub unit: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pack {
    pub format: u32,
    pub id: String,
    pub language: String,
    #[serde(default)]
    pub language_name: String,
    #[serde(default)]
    pub level: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub credits: Vec<String>,
    pub tracks: Vec<Track>,
    pub lessons: Vec<Lesson>,
    /// Suggested order through the lessons of all tracks.
    #[serde(default)]
    pub path: Vec<String>,
    pub items: BTreeMap<String, Item>,
    /// Stroke-order SVG paths (109x109 viewBox) keyed by character.
    #[serde(default)]
    pub strokes: HashMap<String, Vec<String>>,
    /// Packs this one builds on (N4 requires N5). Their cards join this pack's reviews.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Item ids that changed: old id -> new id. Saved progress follows.
    #[serde(default)]
    pub renamed: HashMap<String, String>,
    /// The mock exam, if the pack has one. See `exam.rs`.
    #[serde(default)]
    pub exam: Option<Value>,
    /// Recorded speech, loaded from the `.audio` file next to the pack.
    #[serde(skip)]
    pub audio: Option<AudioBundle>,
}

/// Audio clips for a pack: one file holding an index and every clip.
///
/// Layout: 8 bytes of magic, a little-endian u32 index length, a JSON index
/// `{"mime": "...", "clips": {"id": [offset, length]}}`, then the clip data.
#[derive(Debug, Clone)]
pub struct AudioBundle {
    data: std::borrow::Cow<'static, [u8]>,
    base: usize,
    pub mime: String,
    clips: HashMap<String, (usize, usize)>,
}

const AUDIO_MAGIC: &[u8] = b"MNBAUD1\n";

impl AudioBundle {
    pub fn parse(data: std::borrow::Cow<'static, [u8]>) -> Result<AudioBundle> {
        let bad = || Error::Invalid("audio bundle is damaged".into());
        if data.len() < 12 || &data[..8] != AUDIO_MAGIC {
            return Err(Error::Invalid("not an audio bundle".into()));
        }
        let head = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        let base = 12 + head;
        let index: Value = serde_json::from_slice(data.get(12..base).ok_or_else(bad)?)?;
        let mut clips = HashMap::new();
        for (id, span) in index.get("clips").and_then(Value::as_object).ok_or_else(bad)? {
            let at = |i: usize| span.get(i).and_then(Value::as_u64).map(|n| n as usize);
            let (offset, len) = (at(0).ok_or_else(bad)?, at(1).ok_or_else(bad)?);
            if base + offset + len > data.len() {
                return Err(bad());
            }
            clips.insert(id.clone(), (offset, len));
        }
        let mime = index.get("mime").and_then(Value::as_str).unwrap_or("audio/ogg").to_string();
        Ok(AudioBundle { data, base, mime, clips })
    }

    pub fn get(&self, id: &str) -> Option<&[u8]> {
        let (offset, len) = *self.clips.get(id)?;
        self.data.get(self.base + offset..self.base + offset + len)
    }

    pub fn len(&self) -> usize {
        self.clips.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }
}

/// The cards an item produces. Each facet is scheduled on its own.
pub fn facets(item: &Item) -> Vec<&'static str> {
    match kind(item) {
        "char" => vec!["read"],
        "glyph" => vec!["meaning"],
        "word" => {
            let mut f = vec!["meaning"];
            if item.get("has_kanji").and_then(Value::as_bool).unwrap_or(false) {
                f.push("reading");
            }
            // Alphabetic languages: given the meaning, type the word itself.
            if item.get("write").and_then(Value::as_bool).unwrap_or(false) {
                f.push("write");
            }
            f
        }
        "grammar" => vec!["drill"],
        "listening" => vec!["listen"],
        "reading" => vec!["comprehend"],
        _ => vec![],
    }
}

pub fn kind(item: &Item) -> &str {
    str_field(item, "kind")
}

pub fn str_field<'a>(item: &'a Item, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn str_list(item: &Item, key: &str) -> Vec<String> {
    item.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// The full English gloss shown as the answer to a meaning card.
pub fn gloss(item: &Item) -> String {
    str_list(item, "meanings").join("; ")
}

impl Pack {
    pub fn from_json(text: &str) -> Result<Pack> {
        let mut pack: Pack = serde_json::from_str(text)?;
        if pack.format != PACK_FORMAT {
            return Err(Error::Invalid(format!(
                "pack {} uses format {}, this build reads format {}",
                pack.id, pack.format, PACK_FORMAT
            )));
        }
        if pack.path.is_empty() {
            pack.path = pack.lessons.iter().map(|l| l.id.clone()).collect();
        }
        pack.validate()?;
        Ok(pack)
    }

    fn validate(&self) -> Result<()> {
        let bad = |msg: String| Err(Error::Invalid(format!("pack {}: {}", self.id, msg)));
        if self.id.is_empty() || self.id.contains('|') {
            return bad("id must be non-empty and must not contain '|'".into());
        }
        let tracks: HashSet<&str> = self.tracks.iter().map(|t| t.id.as_str()).collect();
        let mut seen = HashSet::new();
        for l in &self.lessons {
            if !seen.insert(l.id.as_str()) {
                return bad(format!("duplicate lesson {}", l.id));
            }
            if !tracks.contains(l.track.as_str()) {
                return bad(format!("lesson {} names unknown track {}", l.id, l.track));
            }
            if l.items.is_empty() {
                return bad(format!("lesson {} has no items", l.id));
            }
            for i in &l.items {
                if !self.items.contains_key(i) {
                    return bad(format!("lesson {} names unknown item {}", l.id, i));
                }
            }
        }
        for (old, new) in &self.renamed {
            if !self.items.contains_key(new) || self.items.contains_key(old) {
                return bad(format!("renamed {old} -> {new}: the new id must exist and the old one must be gone"));
            }
        }
        for id in &self.path {
            if !seen.contains(id.as_str()) {
                return bad(format!("path names unknown lesson {id}"));
            }
        }
        for (id, item) in &self.items {
            if id.contains('|') {
                return bad(format!("item id {id} must not contain '|'"));
            }
            if str_field(item, "text").is_empty() {
                return bad(format!("item {id} has no text"));
            }
            let ok = match kind(item) {
                "char" => !str_list(item, "roman").is_empty(),
                "glyph" => !str_list(item, "meanings").is_empty(),
                "word" => {
                    !str_list(item, "meanings").is_empty() && !str_field(item, "reading").is_empty()
                }
                "grammar" => item
                    .get("drills")
                    .and_then(Value::as_array)
                    .map(|d| {
                        !d.is_empty()
                            && d.iter().all(|x| {
                                x.get("q").and_then(Value::as_str).is_some()
                                    && x.get("a").and_then(Value::as_str).is_some()
                                    && x.get("wrong").and_then(Value::as_array).map(Vec::len)
                                        == Some(3)
                            })
                    })
                    .unwrap_or(false),
                "listening" => {
                    let choices = str_list(item, "choices");
                    choices.len() >= 3
                        && choices.iter().any(|c| c == str_field(item, "answer"))
                        && !str_field(item, "audio").is_empty()
                }
                "reading" => {
                    let lines = item.get("passage").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                    let questions = item.get("questions").and_then(Value::as_array);
                    lines > 0
                        && questions.is_some_and(|qs| {
                            !qs.is_empty()
                                && qs.iter().all(|q| {
                                    q.get("q").and_then(Value::as_str).is_some()
                                        && q.get("a").and_then(Value::as_str).is_some()
                                        && q.get("wrong").and_then(Value::as_array).map(Vec::len) == Some(3)
                                })
                        })
                }
                other => return bad(format!("item {id} has unknown kind {other:?}")),
            };
            if !ok {
                return bad(format!("item {id} is missing fields its kind requires"));
            }
        }
        Ok(())
    }

    pub fn lesson(&self, id: &str) -> Result<&Lesson> {
        self.lessons
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| Error::NotFound(format!("lesson {id}")))
    }

    pub fn item(&self, id: &str) -> Result<&Item> {
        self.items.get(id).ok_or_else(|| Error::NotFound(format!("item {id}")))
    }

    /// Which track each item belongs to (through the lesson that teaches it).
    pub fn item_tracks(&self) -> HashMap<&str, &str> {
        let mut map = HashMap::new();
        for l in &self.lessons {
            for i in &l.items {
                map.entry(i.as_str()).or_insert(l.track.as_str());
            }
        }
        map
    }

    /// Strokes for a single-character text, if the pack has them.
    pub fn strokes_for(&self, text: &str) -> Option<&Vec<String>> {
        if text.chars().count() == 1 {
            self.strokes.get(text)
        } else {
            None
        }
    }
}

/// A pack compiled into the app: its JSON and, optionally, its audio bundle.
pub type Builtin = (&'static str, Option<&'static [u8]>);

/// Load the packs compiled into the app plus any `*.json` packs found in `dir`
/// (with `name.audio` beside `name.json` for speech). A pack in `dir` replaces a
/// built-in one with the same id, so content can be updated without rebuilding.
/// Problems are returned, not fatal.
pub fn load_packs(builtin: &[Builtin], dir: Option<&std::path::Path>) -> (Vec<Pack>, Vec<String>) {
    use std::borrow::Cow;
    fn add(
        source: &str,
        text: &str,
        audio: Option<Cow<'static, [u8]>>,
        packs: &mut Vec<Pack>,
        problems: &mut Vec<String>,
    ) {
        match Pack::from_json(text) {
            Ok(mut p) => {
                if let Some(bytes) = audio {
                    match AudioBundle::parse(bytes) {
                        Ok(bundle) => p.audio = Some(bundle),
                        Err(e) => problems.push(format!("{source}: {e}")),
                    }
                }
                packs.retain(|old| old.id != p.id);
                packs.push(p);
            }
            Err(e) => problems.push(format!("{source}: {e}")),
        }
    }
    let mut packs: Vec<Pack> = vec![];
    let mut problems: Vec<String> = vec![];
    for (i, (text, audio)) in builtin.iter().enumerate() {
        let audio = audio.map(Cow::Borrowed);
        add(&format!("built-in pack {}", i + 1), text, audio, &mut packs, &mut problems);
    }
    if let Some(dir) = dir {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        for path in files {
            let name = path.display().to_string();
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let audio = std::fs::read(path.with_extension("audio")).ok().map(Cow::Owned);
                    add(&name, &text, audio, &mut packs, &mut problems)
                }
                Err(e) => problems.push(format!("{name}: {e}")),
            }
        }
    }
    (packs, problems)
}
