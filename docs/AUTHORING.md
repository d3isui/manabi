# Writing a course

This is the guide for whoever writes course content, human or model. A course
is a folder of plain-text files. A build script checks them and turns them into
the pack the app loads. Nothing here needs you to touch the app's code.

Read this whole file before writing. The rules in "What makes a good question"
exist because each one was broken at least once in the first course.

## Layout

```
courses/
  ja-n5/                 the reference course: copy its shapes
    course.json          what the course is, its tracks and its mock exam
    vocab.txt            words, grouped into lessons, each with an example sentence
    synonyms.txt         words that mean nearly the same
    kanji.txt            kanji, grouped into lessons
    grammar.txt          one lesson per grammar pattern
    reading.txt          short texts with questions (N4 and up)
    listening.txt        listening questions, for lessons and for the exam
    exam.txt             hand-written mock exam questions
    renames.txt          ids that had to change (rare)
    strokes.json         generated: stroke order
    furigana-cache.json  generated: readings the build added
  ja-n4/                 a small starter that builds on ja-n5
  shared/ja/lookalike.txt   kanji that look alike, shared by all Japanese courses
packs/                   build output: ja-n5.json, ja-n5.audio
```

Only `course.json` is required. Leave out any other file the course does not
need yet; a course with only `vocab.txt` builds and runs.

## Commands

```sh
python3 tools/build.py ja-n4             # check the sources and build packs/ja-n4.json
python3 tools/build.py ja-n4 --review    # also write tools/cache/review/ja-n4.md
python3 tools/build.py ja-n4 strokes     # fetch stroke order for new kanji first
python3 tools/build.py ja-n4 audio       # build, then record packs/ja-n4.audio
python3 tools/build.py all               # every course, in dependency order
cargo test -p manabi-core                # the app's own checks on the built N5 pack
npm run dev:web                          # try every built course in a browser
```

The build stops and lists every problem it finds; it never writes a pack with
known errors. Plain builds need only Python 3. `strokes` needs network access to
GitHub. New furigana needs Open JTalk and `audio` needs the speech model;
`tools/setup.sh` installs both.

A course that `requires` another reads that course's built pack, so build the
required course first (or use `all`).

The dev server shows every pack in `packs/`. The desktop app only ships the
packs listed in `BUILTIN_PACKS` in `src-tauri/src/main.rs`; add a course there
when it is ready for learners.

## The order to work in

1. `course.json`: id, title, level, `requires`, tracks.
2. `kanji.txt`, then `python3 tools/build.py <course> strokes`.
3. `vocab.txt`, with one example sentence per word, then `synonyms.txt`.
4. `grammar.txt`.
5. `reading.txt` (N4 and up).
6. `listening.txt` and `exam.txt`, then the `exam` block in `course.json`.
7. `--review`, proofread the sheet, fix the sources, repeat until clean and
   until the build prints no "Still to write" list.
8. `audio`, then read `tools/cache/audio-notes.txt` (see "Audio").

## What a finished course contains

These were decided for every course, N5 included:

- **Every word has one example sentence.** See "vocab.txt".
- **Near-synonyms are listed** in `synonyms.txt`, so one is never offered as a
  wrong answer for the other.
- **Reading lessons from N4 up.** N5 has none; its reading practice is the
  mock exam.
- **Two papers of mock exam.** Each hand-written part of the mock exam, in
  `exam.txt` and the `exam` questions of `listening.txt`, needs at least twice
  as many questions as one sitting takes, so a second sitting is not a repeat
  of the first. Generated parts take care of themselves.

The build does not stop for a gap in these. It builds the pack and prints what
is missing under "Still to write"; the review sheet lists the words that still
need a sentence.

## Ids: the one rule that cannot be broken later

Every word, lesson, grammar point and listening question has an id you choose.
A learner's progress is stored against these ids.

- Use lowercase letters, digits and hyphens.
- **Never change an id once a course has been given to learners.** Fix the
  word, reading or meaning as much as you like; leave the id alone.
- A word id must be unique across the course and every course it requires. The
  build checks this. Romanised readings work well: `taberu`, `gakkou`. When two
  words share a reading, add a hint: `hashi-bridge`, `hashi-chopsticks`.
- If an id really must change, add a line to `renames.txt`
  (`v:old-id -> v:new-id`) and the app moves the learner's cards across. Item
  ids carry a prefix: `v:` word, `j:` kanji, `g:` grammar, `l:` listening,
  `r:` reading text.
- Kanji are identified by the character itself, so they need no id.
- Lesson ids work the same way: a finished lesson is remembered by its id.

Adding things is always safe. If you add a word to a lesson a learner has
already finished, the lesson comes back marked with what is new and teaches
only that.

## course.json

```jsonc
{
  "id": "ja-n4",                 // must equal the folder name
  "language": "ja",
  "language_name": "Japanese",
  "level": "N4",
  "title": "Japanese JLPT N4",
  "description": "One sentence shown in Settings.",
  "version": "0.1.0",
  "requires": ["ja-n5"],         // courses a learner should have done first
  "kana": false,                 // true only for the first Japanese course
  "tracks": [                    // shown in this order; unused ones are dropped
    { "id": "vocab", "title": "Vocabulary", "description": "…" },
    { "id": "kanji", "title": "Kanji", "description": "…" },
    { "id": "grammar", "title": "Grammar", "description": "…" },
    { "id": "reading", "title": "Reading", "description": "…" },
    { "id": "listening", "title": "Listening", "description": "…" }
  ],
  "credits": ["…"],
  "exam": { }                    // optional, see "The mock exam"
}
```

The track ids `vocab`, `kanji`, `grammar`, `reading` and `listening` are the
ones the source files feed. What `requires` does: the required course's kanji count as
known (for exam questions), its ids cannot be reused, its kanji cannot be
taught again, and in the app its review cards keep coming while the learner
studies this course.

## vocab.txt

```
# feelings | Feelings and opinions          a unit: a group of related lessons
## vocab-feelings-1 | Feelings and opinions 1   a lesson: its id and title
iken|意見|いけん|opinion|n
= {私|わたし}の[[{意見|いけん}]]を{聞|き}いてください。 | Please listen to my opinion.
ureshii|嬉しい|うれしい|glad; happy|ai
= {友達|ともだち}に{会|あ}えて、とても[[{嬉|うれ}しい]]です。 | I am very glad I could meet my friend.
hai-yes|はい||yes|exp
yon|四|よん/し|four|num
en|～円|えん|yen|ctr
```

`id|word|reading|meaning|pos`

- **word**: as a learner will meet it at this level. Use kana for words that
  are normally written in kana. `～` marks where a counter or suffix attaches.
- **reading**: in kana. Leave it empty when the word is already kana.
  `a/b` lists alternatives a learner may type; the first is the one shown.
- **meaning**: short. Separate distinct senses with `;`. Put usage notes in
  brackets: `to wear (on the head)`. Two words in the course must not have the
  same first sense unless they really are interchangeable, because meanings
  are tested by picking one of four.
- **pos**: `n` noun, `ns` noun that takes する, `pn` pronoun, `q` question word,
  `v1` る-verb, `v5` う-verb, `vk` 来る, `vi` する, `ai` い-adjective,
  `ana` な-adjective, `adv`, `exp` expression, `conj`, `ctr` counter, `suf`,
  `pre`, `num`, `pren` (comes before a noun: この, 大きな).

Lessons: about eight to ten words each, grouped by topic, not alphabetically.
A word written with kanji gets two cards (meaning, reading); a kana word gets one.

### Example sentences

A line starting with `=` under a word is its example: `= Japanese | English`.
The learner sees it when the word is taught and again after answering a card
for it, with a recording.

- One per word. A second `=` line is allowed where a word has two senses worth
  showing; more than two is noise.
- Every kanji needs its reading: `{漢字|かんじ}`. The build rejects an example
  with an unmarked kanji. Either write the readings yourself or write the
  sentence plainly and run `python3 tools/furigana.py <course>`, which fills
  them in with Open JTalk (keeping any you wrote) and lists what to check by
  hand: the marked word read differently from its reading column, and kanji
  such as 何 and 方 whose reading depends on the sentence.
- Wrap the word once in `[[ ]]`, in the form it takes in the sentence:
  `[[{食|た}べました]]` for 食べる. The app underlines it.
- Keep it short (under about 20 characters, not counting reading marks) and
  inside the level: the course's own words and grammar, plus required
  courses. For N5 that means polite です/ます sentences built from N5 words;
  do not reach for a later course's grammar to make a sentence work. The sentence should make the
  meaning clearer, so `これは[[ペン]]です` is weaker than a sentence where a pen
  is being used.
- A word with a hint in its id (`atsui-weather`, `hashi-bridge`) needs a
  sentence that could only mean that sense.
- Counters, suffixes and expressions get a sentence too:
  `りんごを[[{三|みっ}つ]]ください。`
- The English is a natural translation of the whole sentence, not a gloss.
- For kanji words, these sentences also feed the mock exam's kanji-reading and
  writing questions, so more sentences means more varied papers.

### Alphabetic languages (Spanish)

A course whose `language` is not `ja` uses a shorter line: no reading column,
and an optional note at the end. docs/SPANISH.md has the plan for Spanish,
docs/KOREAN.md the plan for Korean. Korean words go in the dictionary form
(먹다) and their examples in the polite 해요 style; the builder looks up each
word's pronunciation and keeps it in the course's `pronunciation-cache.json`,
so a build needs MeloTTS's Python only when it meets a new word. A course with
`"hangul": true` gets the Hangul lessons, which live in `tools/build.py`.

```
# casa | Home                                  a unit
## casa-1 | Rooms                              a lesson
recamara | la recámara | bedroom | n | Mexican. Also el cuarto; Spain says el dormitorio.
= Mi casa tiene tres [[recámaras]]. | My house has three bedrooms.
```

- **id**: ASCII, no accents: `recamara`, `manana-n`.
- **word**: nouns with their article (`el libro`, `la casa`). Pairs are written
  `el hermano / la hermana`; words with one form for both, `el/la estudiante`.
  Either form alone is accepted when typing. Adjectives in the masculine
  singular (`alto`); the feminine in -a is accepted too.
- **meaning**: what the English-to-Spanish card shows, so make it point to
  this word: "you (formal)", not just "you".
- **pos**: n (the article gives the gender), nm, nf (for el agua and the
  like), v, virr, vrefl, adj, adv, pron, prep, conj, art, det, num, q, exp,
  int, prop (a place name).
- **note**: shown on the word's page. Use it for Mexican versus other usage,
  irregular forms and traps.
- Example sentences: the word marked once in whatever form it takes
  (`[[recámaras]]`, `[[como]]`), numbers written as words so the audio says
  what the text says, and only grammar the learner has met at this level.

Every word gets two cards: pick the meaning, and type the word from its
meaning. Typing ignores case and punctuation, accepts a missing accent or ñ
with a reminder, accepts a synonym-group word with a note, and does not
accept a noun without its article or with the wrong one.

## synonyms.txt

```
doushite naze
jaa dewa soredewa
toire otearai
```

One group per line: the ids of words a learner could fairly give the same
English for. A meaning card picks its three wrong answers from other words in
the course; words in the same group are never picked for each other. Without
this, a card for どうして could offer なぜ's "why (formal)" as a wrong answer.

List a group when the meanings overlap, not merely when the topic does: 大きい
and 大きな yes, 犬 and 猫 no. A required course's words cannot be listed here;
if an N4 word is a synonym of an N5 word, make the difference visible in the
N4 word's meaning instead.

## kanji.txt

```
# mind | Mind and heart                      one lesson per header
心|heart, mind|シン|こころ
思|think|シ|おも.う
意|idea, intention|イ|
```

`kanji|meanings|on readings|kun readings`

Meanings are separated by commas, the first being the one tested. Readings are
separated by spaces; a dot marks where okurigana starts. List the readings a
learner at this level needs, not every reading in the dictionary. Five to ten
kanji per lesson. Do not repeat a kanji that a required course teaches.

Example words under each kanji are picked automatically: this course's words
first, then words from the courses it requires. Every kanji needs at least one
word somewhere in that family; if none exists, add one to `vocab.txt`.

## grammar.txt

```
## to-omou | と思います | Giving your opinion
p: Plain form + と{思|おも}います
> と{思|おも}います after a plain-form sentence means "I think that…".
> A second paragraph if needed.
= {明日|あした}は{雨|あめ}が{降|ふ}ると{思|おも}います。 | I think it will rain tomorrow.
? {山田|やまだ}さんは{来|く}る＿＿{思|おも}います。 | と | を;に;が | I think Ms. Yamada will come.
```

- `## id | title | one-line summary` starts a lesson.
- `p:` the pattern, `>` an explanation paragraph (two or three, in plain English).
- `=` an example: Japanese ` | ` English. At least three.
- `?` a drill: sentence with one `＿＿` ` | ` answer ` | ` three wrong options
  separated by `;` ` | ` English. At least four.
- Mark **every** kanji with its reading: `{漢字|かんじ}`. Split okurigana out:
  `{食|た}べる`, not `{食べる|たべる}`.
- A drill whose question contains `→` (form drills such as `{書|か}く → ＿＿`)
  is kept out of the mock exam.

Each review of a grammar point shows one of its drills at random, so more
drills means more variety.

## reading.txt

For N4 and up. A lesson is a handful of short texts, each with one to three
questions. There is nothing to study first: the lesson goes straight to the
texts, and each text then joins the reviews as one card that asks one of its
questions at random.

```
## read-messages-1 | Messages and notes 1 | Short messages about plans
@ note-meeting | 田中さんへ / 会議の予定が変わりました。金曜日ではなくて、木曜日の十時からです。 / 鈴木
t: To Mr. Tanaka. The meeting schedule has changed. It is not on Friday; it starts at ten on Thursday. Suzuki
? 会議はいつですか。 | 木曜日の十時 | 金曜日の十時;木曜日の二時;金曜日の二時
! 金曜日ではなくて means "not Friday": the meeting moved to Thursday.
```

- `## lesson-id | title | summary` starts a lesson. Three to five texts each.
- `@ id | text` is a text. ` / ` (with spaces) starts a new line, for letters,
  notes and notices. Keep to the level's real lengths: for N4 about 100 to 200
  characters for short texts and up to 450 for a longer one.
- `t:` is an English translation of the whole text, shown after each answer.
- `? question | answer | wrong;wrong;wrong` — the answer first, then exactly
  three wrong options. The build shuffles them.
- `!` after a question is one line of English on why the answer is right.
  Quote the phrase that decides it.
- Write plain Japanese with kanji; the build adds furigana as it does for
  listening (see "Furigana"), and you check its readings in the review sheet.
- Ask what the text says, not what a word means: who, when, where, why, what
  will happen next, what the writer wants. Every wrong option should be
  something the text mentions or a reader could plausibly assume, and the text
  must rule each one out.
- Grade the lessons: early ones use messages and notes, later ones opinions
  and explanations, following the question types of the real paper.

The mock exam's reading questions are separate and stay in `exam.txt`; never
reuse a text between the two.

## listening.txt

Four question types. Write natural Japanese with kanji and **no** reading
marks; the build adds furigana (see "Furigana").

```
# lesson | listen-reply | Quick replies | Note shown before the lesson starts.

## r01 | reply | listen-reply      a line, then three spoken replies
F: すみません、今、なんじですか。
1: 三時です。                       the first option is the correct one
2: 三時間です。
3: はい、時計です。
e: なんじ asks the clock time. 三時間 would be a length of time.

## s01 | say | exam                a situation, then three things you could say
s: You are leaving the office before your coworkers.
n: 会社から帰ります。会社の人に、なんと言いますか。
v: F
1: お先に失礼します。
2: いってきます。
3: おかえりなさい。
e: …

## p01 | point | listen-point      question first, then listen for one fact
i: 男の人と女の人が話しています。
q: 女の人は、昨日の午後、なにをしましたか。
M: 昨日はなにをしましたか。
F: 午前はうちで掃除をして、午後は友達と映画を見ました。
1: 映画を見ました
2: 掃除をしました
3: 買い物をしました
4: 勉強をしました
e: …
```

`task` has the same shape as `point`; the question is what someone will do.

`overview` (N3 and up, 概要理解) is a talk with no question in advance: `i:`
sets the scene, then the talk, then `q:` asks the question at the end, and the
four choices are spoken, not printed. Write `q:` after the talk.

`integrated` (N2 and up, 統合理解) is like `point` with a longer audio: an
explanation of several options, then two people discuss them. `N:` lines are
the announcer (only this type allows them), `M:`/`F:` the discussion; the
question and the four choices are printed.

```
## n2-i01 | integrated | listen2-integrated
i: 市民センターで、職員が料理教室について説明しています。このあと、夫婦が話します。
q: 二人は、どの教室に申し込みますか。
N: 来月の料理教室は四つあります。…
F: どれにする？…
M: …
1: (the right option)
2: …
e: …
```

```
## n3-o01 | overview | exam
i: テレビでアナウンサーが話しています。
F: 最近、…
q: アナウンサーは、何について話していますか。
1: (the right summary)
2: …
e: …
```

- The third header field is where the question goes: a lesson id declared with
  `# lesson | id | title | note`, or `exam`. **Exam questions are never used in
  lessons**, so the exam stays unseen.
- `exam:<pool>` (for example `## b1-xn01 | point | exam:news`) puts an exam
  question in a pool of its own, so one type can feed several exam parts: the
  part's source is then `listening:point:news`. The Spanish B1 exam uses this
  for its five listening tasks.
- `M:` and `F:` are a man and a woman; `i:`, `q:` and `n:` are the narrator.
- `s:` is English and stands in for the picture the real test shows.
- `e:` is one line of English explaining why the answer is right.
- Options are written correct-first. The build shuffles them and, for spoken
  options, records them in the shuffled order.
- `p: 3` (optional, spoken options only) puts the right answer at that number
  instead of where the shuffle left it. Use it when a paper's answers bunch up
  on one number; the clip has to be recorded again afterwards.
- The mock exam needs at least as many `exam` questions of each type as its
  plan takes to build at all, and **twice as many to be finished**: two full
  papers, so a second sitting hears new recordings. The build lists any type
  that is short under "Still to write".

## Recording audio on your own computer

Recording is the slow part, so it can be split: Claude writes a job, you record
it, Claude bundles it.

1. Claude: `MANABI_AUDIO_JOB=tools/cache/audio-job.json python3 tools/build.py <course> audio`
   adds every clip the course still lacks to the job, with the phonemes already
   worked out (repeat for each course).
2. You: `scripts/record-audio.sh`. It sets up `tools/.venv` and the Kokoro model
   the first time (needs ffmpeg), records the job and packs the new clips into
   `tools/cache/audio-job-recorded.tar`. Stop and rerun at will.
3. Claude unpacks the tar into `tools/cache/audio-kokoro/` and runs
   `tools/build.py <course> audio`, which now finds every clip and writes
   `packs/<course>.audio`.

`MANABI_AUDIO_CHECK=1` with the same command only counts what is left.

## exam.txt

Hand-written exam questions, by part. Kanji-reading, writing and grammar
questions are generated from the course's own sentences; do not write those.

```
# part: context
? わたしは毎朝＿＿を浴びます。 | シャワー | テーブル;ニュース;スポーツ

# part: paraphrase
? この本はつまらないです。 | この本はおもしろくないです。 | wrong;wrong;wrong

# part: usage                       N4 and up: the word, then the sentence that uses it right
? 片付ける | 遊んだ後は、おもちゃを片付けてください。 | wrong;wrong;wrong

# part: word-formation              N2 and up: a prefix, suffix or word part
? 彼の発言は＿＿常識だと批判された。 | 非 | 不;無;未

# part: composition
? きのう | 友達/と/デパート/で | 3 | 買い物をしました。
#   before | four chunks in the right order | which slot gets the ★ | after

# part: text-grammar
@ 父と母と姉【1】います。父は銀行で働いて【2】。
? 【1】 | が | を;に;で
? 【2】 | います | あります;ください;ましょう

# part: reading-short
@ First line of the text. / A second line.
? Question | answer | wrong;wrong;wrong
```

`context`, `paraphrase`, `usage`, `composition` and `word-formation` are one
question each. In the other parts `@` is a shared text; the `?` lines after it
belong to it. For `reading-integrated` (N2 and up) the text is two short
opinions: `@ Ａ / … / Ｂ / …`. ` / ` starts a new
line. Within one part every text must carry the same number of questions.
Plain Japanese, no reading marks. Write at least twice what the plan takes, so
two sittings never share a question; the build lists any part that is short.

## The mock exam

The `exam` block in `course.json` lays out the paper. Copy `ja-n5`'s and change
it to the level's real format. Each part names where its questions come from:

| `source`                  | Questions come from                                   |
|---------------------------|-------------------------------------------------------|
| `generated:kanji-reading` | the course's sentences; wrong answers are near-miss readings |
| `generated:writing`       | the same sentences; wrong answers use lookalike kanji |
| `generated:grammar`       | the grammar drills                                    |
| `file`                    | the part of the same id in `exam.txt`                 |
| `listening:<type>`        | the `exam` questions of that type in `listening.txt`  |

`pool` is how many generated questions to keep, `take` how many a sitting
draws. Two optional lines for the start screen: `real` names the real test
when it isn't the course level ("DELE A1"), and `intro` says anything else,
such as what the mock leaves out. `scoring` gives the scoring sections, their maximum and pass marks, and
the overall pass mark. Take section times, question counts and pass marks from
the official site (jlpt.jp, "Composition of Test Sections and Items") rather
than from memory. N1 to N3 have three scoring sections of 60 points; N4 and N5
have two (120 and 60).

`generated:writing` needs lookalikes for the level's kanji. Add them to
`courses/shared/ja/lookalike.txt` (`kanji lookalikes`, one kanji per line).
Lookalikes need not be kanji the learner knows.

## Furigana

- **Mark every kanji, at every level.** Do not leave readings off because a
  learner at that level "should know" the kanji. The app decides what to show:
  the learner can turn furigana off today, and hiding it kanji by kanji as
  they are learned can be added later without touching the courses. That only
  works if the reading is always in the pack.
- In `grammar.txt` and in `vocab.txt` examples you write every reading
  yourself.
- In `reading.txt`, `listening.txt` and `exam.txt` the build adds readings with a dictionary
  and saves them in `furigana-cache.json`. The dictionary is wrong about
  counters and a few common words. Run with `--review`, read the "Readings the
  build added" list at the end of the sheet, and wherever a reading is wrong
  write it yourself in the source: `{九時|くじ}`, `{三百円|さんびゃくえん}`,
  `{四人|よにん}`, `{十分|じゅっぷん}`.
- Known traps: number + counter (時, 分, 人, 百, 千, 匹, 杯, 階, 歳), 何 (なに or
  なん; write it in kana), 今日 after a comma, 降る, 日本.
- New lines need Open JTalk installed (`tools/setup.sh`). Lines already in the
  cache do not, and neither do lines where you marked every kanji yourself.
  You may always mark a reading by hand, in any file.

## Audio

`python3 tools/build.py <course> audio` records every word, kana, example
sentence and listening script. Before recording a line, it checks how the
speech engine would read it against the furigana and, where the engine would
be wrong, feeds it the exact sounds instead. Each correction is listed in
`tools/cache/audio-notes.txt`. If a line cannot be made to match, the build
stops and names it: fix that line's furigana or reword it.

Spanish is spoken as written, so there is nothing to check: espeak-ng's Latin
American setting (`es-419`) turns the text into sounds for Kokoro's Spanish
voices (ef_dora for F and N, em_alex for M). It reads digits, but write
numbers as words anyway, and avoid abbreviations like Sr. or Dra.

A course without a `.audio` file works; it just has no play buttons, and its
listening lessons and exam listening cannot be used.

## What makes a good question

1. **One answer only.** For every wrong option, ask: is this sentence also
   grammatical and sensible? If yes, it is not a wrong option. Real cases from
   the first course: offering `ます` where the answer was `ています` ("what will
   you do now" is fine Japanese); `て` where the answer was `に` (食べて帰ります
   is fine); `なければ` beside `なくては` (both mean "must"); `よ` where the
   answer was `か` (飲みませんよ is a sentence); `すき` where the answer was
   `ほしい`.
2. **Wrong for a reason the lesson teaches.** A wrong option should be
   ungrammatical in that slot or contradicted by the rest of the sentence, not
   merely odd.
3. **The sentence must not give the answer away.** Do not repeat the tested
   word elsewhere in the sentence.
4. **Stay inside the level.** Use the course's own vocabulary and kanji plus
   those of required courses. Anything beyond needs furigana and should be rare.
5. **Meanings must be distinguishable.** `to wear (on the head)` and
   `to wear (on the legs or feet)`, not two entries that both say `to wear`.
6. **Listening: the wrong options should be mentioned in the dialogue** when
   the type is `point` or `task`. A question nobody could get wrong without
   listening is not testing listening.
7. **Listening scripts are for the ear.** Short sentences, no brackets, no
   symbols, numbers written in kanji or kana.
8. **English is plain.** Explain in the words a beginner would use.

## What the build checks, and what it cannot

It checks: ids are well-formed and unique, including against required courses;
readings are kana; drills have exactly one blank and four distinct options;
reading marks are balanced; an example marks its word once and every kanji in
it; reading questions have four distinct options; synonym groups name real
words; every lesson has items; every kanji has stroke data; exam pools are
large enough; recordings read as written.

It reports without stopping ("Still to write"): words with no example
sentence, and hand-written exam parts with fewer than two papers of questions.

It cannot check: that a reading or meaning is right, that a wrong option is
really wrong, or that a sentence is natural. That is what the review sheet is
for. Every answer is printed next to its question so a proofreader can go
through it line by line.

## Not supported yet

Do not invent fields for these; the app would ignore them:

- more kinds of card: typing the Japanese for an English word, conjugation
  drills, hearing a word and picking its meaning, dictation, fill-the-gap from
  an example sentence. All of these can be generated later from what the
  courses already hold (words, readings, parts of speech, example sentences,
  recordings), so **write nothing extra for them now**.
- hiding furigana for kanji the learner already knows (see "Furigana": mark
  everything)
- languages other than Japanese (the builder's kana, kanji and speech steps
  are Japanese-specific)

## Before you call a course done

- [ ] `python3 tools/build.py <course> --review` finishes with no problems
      and no "Still to write" list
- [ ] the review sheet has been read end to end, including the added readings
- [ ] every drill and exam question passes rule 1 above
- [ ] no id was changed that learners already have (or it is in `renames.txt`)
- [ ] `audio` ran and `tools/cache/audio-notes.txt` looks right
- [ ] the course was tried in `npm run dev:web`: one lesson per track, a
      review session, and the mock exam if there is one
