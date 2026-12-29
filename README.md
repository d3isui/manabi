# Manabi

**Learn Japanese, Spanish or Korean on Linux, from your first word to exam level.**

Manabi is a free desktop app that teaches you in short lessons, brings each
word back just before you'd forget it, and lets you sit a timed mock exam when
you think you're ready. Everything runs on your own computer: no account, no
ads, no subscription, no internet needed.

**[Download the latest release](https://github.com/d3isui/manabi/releases/latest)** (AppImage or .deb)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/today-dark.png">
  <img src="docs/images/today-light.png" alt="The Today screen, partway through Japanese N5: 42 cards ready to review, the next lesson, a 25-day streak and progress bars for kana, vocabulary, kanji, grammar and listening">
</picture>

## What you get

- **Three languages, start to finish.** Japanese from kana to JLPT N1, Mexican
  Spanish from A1 to C1, and Korean from Hangul to TOPIK 6.
- **16 full courses.** About 12,600 words and 1,900 lessons covering vocabulary,
  grammar, reading and listening.
- **Sound throughout.** More than 29,000 recordings of words, sentences and
  conversations.
- **A mock exam in every course.** Sit a timed paper in the shape of the JLPT,
  DELE or TOPIK and get your score when you hand it in. (Writing and speaking
  sections are left out, since the app can't mark them.)
- **Kanji, stroke by stroke.** All 1,560 kanji in the Japanese courses are drawn
  for you in the right order, with their readings.
- **Your data stays yours.** Progress is one file on your computer, and the code
  is open source.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/kanji-dark.png">
  <img src="docs/images/kanji-light.png" alt="A kanji lesson showing how to write 食 (eat, food), with its readings, stroke count and three words that use it">
</picture>

**Good to know:** the courses were written with Claude, and all speech is
synthetic. They have been checked by machine and proofread in part, not reviewed
by native speakers. If you spot a mistake, please
[open an issue](https://github.com/d3isui/manabi/issues). Manabi is not
affiliated with the organisations behind the JLPT, DELE or TOPIK.

## Install it

The [Releases page](https://github.com/d3isui/manabi/releases) has ready-built
downloads for 64-bit Intel and AMD PCs, with every course and recording inside:

- **AppImage** for most distros from 2024 on (glibc 2.38 or later):
  `chmod +x Manabi_*.AppImage`, then run it.
- **.deb** for Debian and Ubuntu: `sudo apt install ./Manabi_*.deb`.

## Build it

Manabi is built with Tauri 2 (Rust) and Svelte 5. You need Rust, Node 20+ and
the Tauri system libraries. On Arch / CachyOS:

```sh
sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl \
  appmenu-gtk-module libappindicator-gtk3 librsvg xdotool
```

(Other distros: https://tauri.app/start/prerequisites/)

```sh
npm install
npm run tauri dev        # run with live reload
./scripts/install.sh     # build a release binary and add it to your app launcher
./scripts/package.sh     # build the release downloads (on Ubuntu or Debian)
```

If the window opens blank on a Wayland + NVIDIA setup, start it with
`WEBKIT_DISABLE_DMABUF_RENDERER=1 manabi`.

Sound is played by the web view through GStreamer. If nothing plays, install
`gst-plugins-base` and `gst-plugins-good` (Ogg/Opus decoding and audio output).

## How studying works

1. **Lessons** teach a handful of items, then quiz you on them. Finishing the
   quiz files the items as cards.
2. **Reviews** bring each card back just before you would forget it: ten
   minutes later, then a day, then a few days, and so on. A miss sends the card
   back to short steps.
3. **Today** shows what is due, the next lesson on the suggested path, and how
   far you are toward the level.

Each item makes one or two cards:

| Item    | Cards                                                        |
|---------|--------------------------------------------------------------|
| Kana    | type the romaji                                              |
| Kanji   | pick the meaning                                             |
| Word    | pick the meaning; type the reading (words written in kanji)  |
| Grammar | fill the blank in a sentence (a different one each review)   |
| Listening | answer an exam-style question from the recording           |

Kana, words and example sentences have a speaker button, and words are said
aloud after you answer them (Settings turns that off).

## The mock exam

Three timed sections, as in the real N5: Vocabulary (20 min), Grammar and
Reading (40 min) and Listening (30 min), 67 questions in the real question
formats. Each sitting draws its questions from larger pools, so repeat sittings
differ, except Listening, which has one paper's worth of exam-only recordings.
In Listening each recording plays once. The result gives scaled scores against
the real pass marks (80 of 180 overall, 38 of 120 and 19 of 60 by section) and
a review of every answer. Scores are a linear estimate; the real test weights
questions by difficulty.

Readings are typed in romaji and turn into kana as you type, so no Japanese
keyboard setup is needed.

## Layout

```
courses/           course sources, one folder per course (plain text)
packs/             built courses (JSON + .audio); what the app loads
tools/             the course builder and its speech tooling
crates/core/       Rust library: packs, SQLite storage, scheduler, the app API
crates/devserver/  the same API over HTTP, for UI work in a browser
src-tauri/         the desktop shell (a thin wrapper around the core)
src/               the Svelte UI
docs/              AUTHORING.md (writing courses), PACK_FORMAT.md (built packs)
```

All logic lives in `crates/core` and is reached through one function,
`App::dispatch(command, args)`. The desktop shell and the dev server both call
it, so the UI behaves the same in the app and in a browser.

## Development

```sh
cargo test -p manabi-core    # scheduler, storage, exam and pack checks
npm test                     # romaji input tests
npm run check                # type-check the UI
npm run dev:web              # UI in a browser at http://localhost:1420
```

`npm run dev:web` keeps its own throwaway progress in `.dev-data/` and shows
every pack in `packs/`, including courses that are not shipped yet.

## Courses

A course is a folder in `courses/`: a `course.json` plus plain-text files for
vocabulary (with example sentences), kanji, grammar, reading, listening and the
mock exam. One builder handles every course:

```sh
python3 tools/build.py ja-n5             # check the sources, write packs/ja-n5.json
python3 tools/build.py ja-n5 --review    # also write a proofreading sheet
python3 tools/build.py ja-n5 audio       # also record packs/ja-n5.audio
python3 tools/build.py all               # every course, in dependency order
tools/setup.sh                           # one-off: speech model and tools for audio
```

**`docs/AUTHORING.md` is the full guide to writing a course.** The short version:

- `courses/ja-n5` is the reference course. `courses/ja-n4` is a small starter
  that builds on it (`"requires": ["ja-n5"]`) and shows the two newest
  formats: an example sentence under every word, and a reading lesson.
- A finished course has one example sentence per word, its near-synonyms
  listed, reading lessons from N4 up, and two papers of exam listening. The
  build prints what is still missing under "Still to write". For N5 that is
  currently the example sentences and the second listening paper.
- Every word and lesson has an id that must never change once learners have
  the course; their progress is stored against it. `renames.txt` covers the
  rare case where one must.
- A course that requires another shares its review queue: studying N4 keeps
  the N5 cards coming. Progress figures stay per course.
- Adding items to a lesson someone has finished brings that lesson back with
  only the new items.
- The build refuses to write a pack with problems it can detect. What it cannot
  detect (a wrong reading, a "wrong" option that is actually fine) is what the
  review sheet is for.

To ship a course in the desktop app, add it to `BUILTIN_PACKS` in
`src-tauri/src/main.rs`. A pack can also be dropped into the app's `packs/`
data folder (shown under Settings, About) without rebuilding.

### Audio

Speech comes from the [Kokoro-82M](https://github.com/hexgrad/kokoro) neural
model, with three of its Japanese voices playing the woman, the man and the
narrator. `tools/setup.sh` installs what recording needs; a full re-record of
N5 takes about half an hour on two CPU cores, and later runs only redo clips
whose text changed. Before speaking a line, the build compares how the engine
would read it with the furigana and corrects any word it would get wrong, so
the recording always matches the text. `MANABI_TTS=openjtalk` switches to Open
JTalk's small classic voice. To try another engine, add a class next to
`Kokoro` in `tools/jtts.py`.

The kana are the exception. A neural voice trained on sentences says a lone
syllable badly, so each kana is recorded once with VOICEVOX and kept in
`courses/shared/ja/kana-audio/`. The build bundles those files as they are and
needs no VOICEVOX; `tools/record_kana.py` explains how to record them again.

### Other languages

The pack format, scheduling, lessons and exam engine are language-neutral. A
course's `language` decides the rest: for anything but `ja` the builder reads
the shorter vocabulary line (no reading column), skips furigana, and gives each
word a second card for typing it from its meaning; the app swaps its Japanese
heading words, stamps and shelves for the course language's. Spanish speech is
Kokoro's Spanish voices through espeak-ng's Latin American setting. Korean
speech is MeloTTS, run in its own Python (docs/KOREAN.md says how to set it
up); its words show their pronunciation in brackets where it differs from the
spelling, and Korean answers can be typed on an ordinary keyboard. Another
language needs its words in `src/lib/lang.svelte.ts` and `Stamp.svelte`, and
a speech class in `tools/jtts.py`.

## Where your data lives

`~/.local/share/app.manabi.study/progress.sqlite3`. Copy the file to back it up.

## How the courses are planned

- [Japanese](docs/JAPANESE.md), [Spanish](docs/SPANISH.md) and [Korean](docs/KOREAN.md):
  what each level covers
- [Writing a course](docs/AUTHORING.md) and the [pack format](docs/PACK_FORMAT.md):
  how to add or change one

## Credits

- Stroke order data from [KanjiVG](https://kanjivg.tagaini.net) by Ulrich Apel,
  [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/), converted to
  the app's own format. It is embedded in `packs/ja-n1.json` to `ja-n5.json`, so
  those files carry the same licence.
- Word coverage was checked against the open N5 list in
  [open-anki-jlpt-decks](https://github.com/jamsinclair/open-anki-jlpt-decks) (MIT),
  which builds on Jonathan Waller's lists at tanos.co.uk.
- Speech synthesised with [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M)
  (Apache-2.0). Two of its Japanese voices, jf_gongitsune and jm_kumo, are built
  on readings by TNC from the [Koniwa](https://github.com/koniwa/koniwa) corpus
  ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)). Furigana for the
  listening and exam texts comes from Open JTalk's dictionary (Modified BSD).
- The kana sounds are recorded with [VOICEVOX](https://voicevox.hiroshiba.jp),
  voice 玄野武宏 (credit: VOICEVOX:玄野武宏). The recordings are kept in
  `courses/shared/ja/kana-audio/` and in `packs/ja-n5.audio`;
  `tools/record_kana.py` makes them again. If you reuse them you must keep that
  credit and follow the [VOICEVOX voice terms](https://github.com/VOICEVOX/voicevox_vvm/blob/main/TERMS.txt).
- Korean speech synthesised with [MeloTTS](https://github.com/myshell-ai/MeloTTS)
  (MIT); pronunciation from [g2pkk](https://github.com/harmlessman/g2pkk) (Apache-2.0).
- Typefaces: Klee One and Alegreya Sans, SIL Open Font License.

## Licence

The code is under the [MIT licence](LICENSE). The stroke order data and the
recordings are under the terms listed in Credits.
