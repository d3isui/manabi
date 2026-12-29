# Pack format (version 1)

A pack is one UTF-8 JSON file holding a whole course: one language at one level.
Packs are built from `courses/` by `tools/build.py`; see `AUTHORING.md` for how
to write a course. This file describes the output, for anyone working on the
app or writing a different builder.

```jsonc
{
  "format": 1,
  "id": "ja-n5",                 // unique; used as the key for saved progress
  "language": "ja",              // BCP 47 code
  "language_name": "Japanese",
  "level": "N5",
  "title": "Japanese JLPT N5",
  "description": "…",
  "version": "0.1.0",
  "credits": ["…"],
  "requires": ["ja-n4"],         // packs this one builds on; their cards join its reviews
  "renamed": { "v:old": "v:new" },   // item ids that changed; saved progress follows

  "tracks":  [ { "id": "vocab", "title": "Vocabulary", "description": "…" } ],
  "lessons": [ { "id": "vocab-family-1", "track": "vocab", "unit": "Family",
                 "title": "Family 1", "items": ["v:家族:かぞく", "…"],
                 "summary": "optional one-liner", "note": "optional tip shown first" } ],
  "path":    [ "lesson ids in the suggested order across all tracks" ],
  "items":   { "v:家族:かぞく": { "kind": "word", "…": "…" } },
  "strokes": { "家": ["M…", "…"] },  // optional SVG paths, 109×109 viewBox, in stroke order
  "exam":    { "…": "optional mock exam, see below" }
}
```

Ids must not contain `|`. Changing an item id orphans its saved cards, so keep
ids stable between versions of a pack.

## Item kinds

Every item needs `kind` and `text`. Other fields the core reads:

| kind      | required                         | optional                                   | cards              |
|-----------|----------------------------------|--------------------------------------------|--------------------|
| `char`    | `roman` (accepted spellings, first is shown) | `script`, `row`                | `read`             |
| `glyph`   | `meanings`                       | `on`, `kun`, `stroke_count`, `words` (item ids) | `meaning`     |
| `word`    | `meanings`, `reading`            | `alt_readings`, `pos`, `pos_label`, `has_kanji`, `homograph`, `examples`, `not_with` (item ids) | `meaning`, plus `reading` when `has_kanji` is true |
| `grammar` | `drills`                         | `summary`, `pattern`, `explanation`, `examples` | `drill`       |
| `listening` | `choices`, `answer`, `audio`   | `ltype`, `fixed`, `situation`, `lines`, `options`, `gist` | `listen` |
| `reading` | `passage` (lines), `questions`   | `translation`                              | `comprehend`       |

A reading item is a text and its questions, each
`{ "q": "question", "a": "answer", "wrong": ["x", "y", "z"], "why": "optional" }`.
A lesson asks every question; a review asks one, picked at random.

`not_with` lists items whose meaning is too close to this one's: they are
never offered as wrong answers on its meaning card.

A listening item is answered from its recording. `fixed: true` means the options
are spoken and numbered in the recording, so `choices` is `["1", "2", "3"]` and
must not be shuffled; `options` then holds their text for the transcript.

A drill is `{ "q": "sentence with ＿＿", "a": "answer", "wrong": ["x", "y", "z"], "en": "translation" }`.
An example is `{ "ja": "…", "en": "…", "audio": "clip id" }`, on a grammar
point or a word. A word's example wraps the word in `[[ ]]`.

Japanese text in grammar fields may mark readings as `{漢字|かんじ}`; the UI
turns that into furigana.

Japanese text may also contain `＿＿` (a blank) and `[[word]]` (underlined, the
word a question or example is about; it may hold reading marks of its own, as
in `[[{食|た}べます]]`).

Fields the core does not know are passed through to the UI untouched.

## Audio

Any item or example may carry `"audio": "<clip id>"`. Clips live in a second
file beside the pack, `name.audio` next to `name.json`:

```
8 bytes   "MNBAUD1\n"
u32 LE    length of the index
JSON      {"mime": "audio/ogg", "clips": {"<clip id>": [offset, length]}}
bytes     the clips, back to back; offsets count from here
```

## Mock exam

```jsonc
"exam": {
  "title": "JLPT N5 mock exam",
  "sections": [{
    "id": "vocab", "title": "…", "minutes": 20,
    "parts": [{
      "id": "context", "title": "Words in context", "instructions": "…",
      "take": 6,                      // questions drawn per sitting
      "notice": false,                // show the shared text as a boxed notice
      "sets": [{                      // a set is drawn whole
        "context": ["shared text, one string per line"],   // optional
        "questions": [{ "id": "…", "prompt": "…", "choices": ["…"], "answer": "…",
                        "fixed": false, "audio": "…", "situation": "…",
                        "review": { "gist": "…", "lines": [], "options": [] } }]
      }]
    }]
  }],
  "scoring": {
    "pass_total": 80,
    "sections": [{ "id": "language", "title": "…", "from": ["vocab", "grammar"], "max": 120, "pass": 38 }]
  }
}
```

Every set in a part must hold the same number of questions, and `take` must be
a multiple of it. A scoring section's score is `max` times the share of correct
answers in the sections it is `from`.

## For languages without a second script

Leave `has_kanji` out and a word gets only its meaning card. `char` items suit
any alphabet a learner has to learn to read (Cyrillic, Hangul, Greek). New card
types belong in `facets()` (`crates/core/src/pack.rs`), `question()`
(`crates/core/src/app.rs`) and
`src/components/Quiz.svelte`.
