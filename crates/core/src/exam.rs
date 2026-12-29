//! Mock exams. A pack describes its exam as sections of parts, each part a pool
//! of question sets; a sitting draws `take` questions from every pool. The
//! answer key stays on this side until the sitting is handed in.

use serde_json::{json, Map, Value};

pub struct KeyEntry {
    pub id: String,
    pub section: String,
    pub part: String,
    pub answer: String,
    pub review: Value,
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn take(part: &Value) -> usize {
    part.get("take").and_then(Value::as_u64).unwrap_or(0) as usize
}

/// What a learner sees before starting: sections, times and question counts.
pub fn info(exam: &Value) -> Value {
    let sections: Vec<Value> = list(exam, "sections")
        .iter()
        .map(|s| {
            let parts: Vec<Value> = list(s, "parts")
                .iter()
                .map(|p| json!({ "title": text(p, "title"), "questions": take(p) }))
                .collect();
            json!({
                "id": text(s, "id"), "title": text(s, "title"), "minutes": s.get("minutes"),
                "questions": list(s, "parts").iter().map(take).sum::<usize>(), "parts": parts,
            })
        })
        .collect();
    json!({ "title": text(exam, "title"), "intro": exam.get("intro"), "real": exam.get("real"), "sections": sections, "scoring": exam.get("scoring") })
}

/// Draw one sitting. Returns the paper (no answers in it) and the key.
pub fn generate(exam: &Value) -> (Value, Vec<KeyEntry>) {
    let mut key = vec![];
    let mut sections = vec![];
    for s in list(exam, "sections") {
        let mut parts = vec![];
        for p in list(s, "parts") {
            let mut sets: Vec<&Value> = list(p, "sets").iter().collect();
            fastrand::shuffle(&mut sets);
            let mut questions = vec![];
            for set in sets {
                if questions.len() >= take(p) {
                    break;
                }
                for q in list(set, "questions") {
                    let mut choices: Vec<Value> = list(q, "choices").to_vec();
                    if !q.get("fixed").and_then(Value::as_bool).unwrap_or(false) {
                        fastrand::shuffle(&mut choices);
                    }
                    key.push(KeyEntry {
                        id: text(q, "id").to_string(),
                        section: text(s, "id").to_string(),
                        part: text(p, "id").to_string(),
                        answer: text(q, "answer").to_string(),
                        review: q.get("review").cloned().unwrap_or(Value::Null),
                    });
                    questions.push(json!({
                        "id": text(q, "id"), "prompt": text(q, "prompt"), "choices": choices,
                        "situation": q.get("situation"), "audio": q.get("audio"),
                        "context": set.get("context"),
                    }));
                }
            }
            parts.push(json!({
                "id": text(p, "id"), "title": text(p, "title"),
                "instructions": text(p, "instructions"), "notice": p.get("notice"),
                "questions": questions,
            }));
        }
        sections.push(json!({
            "id": text(s, "id"), "title": text(s, "title"), "minutes": s.get("minutes"), "parts": parts,
        }));
    }
    (json!({ "title": text(exam, "title"), "sections": sections }), key)
}

/// Mark a sitting. Scores are scaled linearly to the real test's ranges, which
/// is an estimate: the real test weights questions by difficulty.
pub fn score(exam: &Value, key: &[KeyEntry], given: &Map<String, Value>) -> Value {
    let mut answers = Map::new();
    let mut parts: Vec<(String, String, u32, u32)> = vec![];
    for k in key {
        let yours = given.get(&k.id).and_then(Value::as_str);
        let right = yours == Some(k.answer.as_str());
        match parts.iter_mut().find(|p| p.0 == k.section && p.1 == k.part) {
            Some(p) => {
                p.2 += right as u32;
                p.3 += 1;
            }
            None => parts.push((k.section.clone(), k.part.clone(), right as u32, 1)),
        }
        answers.insert(
            k.id.clone(),
            json!({ "correct": k.answer, "given": yours, "right": right, "review": k.review }),
        );
    }
    let title_of = |section: &str, part: &str| {
        list(exam, "sections")
            .iter()
            .filter(|s| text(s, "id") == section)
            .flat_map(|s| list(s, "parts"))
            .find(|p| text(p, "id") == part)
            .map(|p| text(p, "title").to_string())
            .unwrap_or_default()
    };
    let scoring = exam.get("scoring").cloned().unwrap_or(Value::Null);
    let mut scores = vec![];
    let (mut total, mut max_total, mut all_ok) = (0i64, 0i64, true);
    for sc in list(&scoring, "sections") {
        let from: Vec<&str> = list(sc, "from").iter().filter_map(Value::as_str).collect();
        let (correct, count) = parts
            .iter()
            // `from` names timed sections, or single parts: the N3 to N1 score
            // grammar and reading apart although they share one timed section.
            .filter(|p| from.contains(&p.0.as_str()) || from.contains(&p.1.as_str()))
            .fold((0u32, 0u32), |a, p| (a.0 + p.2, a.1 + p.3));
        let max = sc.get("max").and_then(Value::as_i64).unwrap_or(0);
        let pass = sc.get("pass").and_then(Value::as_i64).unwrap_or(0);
        let scaled = if count == 0 { 0 } else { (max as f64 * correct as f64 / count as f64).round() as i64 };
        total += scaled;
        max_total += max;
        all_ok &= scaled >= pass;
        scores.push(json!({
            "id": text(sc, "id"), "title": text(sc, "title"), "score": scaled, "max": max,
            "pass": pass, "ok": scaled >= pass, "correct": correct, "total": count,
        }));
    }
    let pass_total = scoring.get("pass_total").and_then(Value::as_i64).unwrap_or(0);
    json!({
        "total": total, "max": max_total, "pass_total": pass_total,
        "passed": all_ok && total >= pass_total,
        "scores": scores,
        "parts": parts.iter().map(|(s, p, c, n)| json!({
            "section": s, "id": p, "title": title_of(s, p), "correct": c, "total": n,
        })).collect::<Vec<_>>(),
        "answers": answers,
    })
}
