#!/usr/bin/env python3
"""Build a course pack from the plain-text sources in courses/<course>/.

    python3 tools/build.py ja-n5             build packs/ja-n5.json
    python3 tools/build.py ja-n5 strokes     download stroke data from KanjiVG first
    python3 tools/build.py ja-n5 audio       build, then record packs/ja-n5.audio
    python3 tools/build.py ja-n5 --review    also write a proofreading sheet to tools/cache/review/
    python3 tools/build.py ja-n5 --readings  also list every reading the build added
    python3 tools/build.py all               every course, in the order they depend on each other

A course is a folder with a course.json and whichever of vocab.txt, kanji.txt,
grammar.txt, listening.txt and exam.txt it needs. docs/AUTHORING.md explains
how to write them; docs/PACK_FORMAT.md describes what comes out.

Courses a course `requires` must be built first: their kanji and ids are read
from packs/. The Python standard library is enough for everything except new
furigana and audio (see tools/jtts.py and tools/setup.sh).
"""
import hashlib
import json
import os
import random
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import jtts

ROOT = Path(__file__).resolve().parent.parent
COURSES = ROOT / "courses"
PACKS = ROOT / "packs"
CACHE = ROOT / "tools" / "cache"
KANA_AUDIO = COURSES / "shared" / "ja" / "kana-audio"   # one recorded file per kana

# Filled in by configure() for the course being built.
CFG = {}
SRC = OUT = STROKES = AUDIO_OUT = None
annotate = None
KNOWN_KANJI = set()     # kanji taught by the courses this one requires
KNOWN_IDS = set()       # item ids those courses already use
KNOWN_WORDS = []        # (id, item) for the words those courses teach
CLIPS = {}              # every clip the pack refers to: id -> what to say


def configure(course):
    global CFG, SRC, OUT, STROKES, AUDIO_OUT, annotate
    SRC = COURSES / course
    if not (SRC / "course.json").exists():
        have = sorted(p.parent.name for p in COURSES.glob("*/course.json"))
        sys.exit(f"No course called {course!r}. Courses here: {', '.join(have)}")
    CFG = json.loads((SRC / "course.json").read_text(encoding="utf-8"))
    if CFG.get("id") != course:
        sys.exit(f"courses/{course}/course.json says its id is {CFG.get('id')!r}; it must match the folder name.")
    OUT = PACKS / f"{course}.json"
    AUDIO_OUT = PACKS / f"{course}.audio"
    STROKES = SRC / "strokes.json"
    jtts.LANG = CFG.get("language", "ja")
    # Furigana is for Japanese only; other languages' text goes in as written.
    annotate = jtts.Annotator(SRC / "furigana-cache.json") if jtts.LANG == "ja" else AsWritten()
    # Everything below this course counts, not only the courses it names: N1 requires
    # N2, which requires N3, and so on down to N5.
    chain, todo_req = [], list(CFG.get("requires", []))
    while todo_req:
        req = todo_req.pop(0)
        if req in chain:
            continue
        built = PACKS / f"{req}.json"
        if not built.exists():
            sys.exit(f"{course} requires {req}. Build that first: python3 tools/build.py {req}")
        chain.append(req)
        pack = json.loads(built.read_text(encoding="utf-8"))
        todo_req += pack.get("requires", [])
        if req in CFG.get("requires", []):
            # Ids must not clash with the courses named directly (as before); words
            # and kanji from further down still count as known.
            KNOWN_IDS.update(pack["items"])
        KNOWN_KANJI.update(it["text"] for it in pack["items"].values() if it["kind"] == "glyph")
        KNOWN_WORDS.extend((iid, it) for iid, it in pack["items"].items() if it["kind"] == "word")


class AsWritten:
    """Stands in for the furigana annotator in languages that need none."""
    pairs = ()

    def __call__(self, text):
        return text

    def save(self):
        pass


def clip(spec):
    cid = hashlib.sha1(json.dumps(spec, ensure_ascii=False, sort_keys=True).encode()).hexdigest()[:12]
    CLIPS[cid] = spec
    return cid


def say(voice, text):
    return {"v": voice, "t": text}


def pause(ms):
    return {"pause": ms}
KVG_URL = "https://raw.githubusercontent.com/KanjiVG/kanjivg/master/kanji/{:05x}.svg"

errors = []
todo = []       # gaps that do not stop a build but mean the course is not finished


def err(msg):
    errors.append(msg)


# --------------------------------------------------------------------------- kana

ROWS = [
    ("a", "あいうえお", "a i u e o"),
    ("ka", "かきくけこ", "ka ki ku ke ko"),
    ("sa", "さしすせそ", "sa shi su se so"),
    ("ta", "たちつてと", "ta chi tsu te to"),
    ("na", "なにぬねの", "na ni nu ne no"),
    ("ha", "はひふへほ", "ha hi fu he ho"),
    ("ma", "まみむめも", "ma mi mu me mo"),
    ("ya", "やゆよ", "ya yu yo"),
    ("ra", "らりるれろ", "ra ri ru re ro"),
    ("wa", "わをん", "wa wo n"),
    ("ga", "がぎぐげご", "ga gi gu ge go"),
    ("za", "ざじずぜぞ", "za ji zu ze zo"),
    ("da", "だぢづでど", "da ji zu de do"),
    ("ba", "ばびぶべぼ", "ba bi bu be bo"),
    ("pa", "ぱぴぷぺぽ", "pa pi pu pe po"),
]
YOON = [
    ("kya", "きゃ きゅ きょ", "kya kyu kyo"),
    ("sha", "しゃ しゅ しょ", "sha shu sho"),
    ("cha", "ちゃ ちゅ ちょ", "cha chu cho"),
    ("nya", "にゃ にゅ にょ", "nya nyu nyo"),
    ("hya", "ひゃ ひゅ ひょ", "hya hyu hyo"),
    ("mya", "みゃ みゅ みょ", "mya myu myo"),
    ("rya", "りゃ りゅ りょ", "rya ryu ryo"),
    ("gya", "ぎゃ ぎゅ ぎょ", "gya gyu gyo"),
    ("ja", "じゃ じゅ じょ", "ja ju jo"),
    ("bya", "びゃ びゅ びょ", "bya byu byo"),
    ("pya", "ぴゃ ぴゅ ぴょ", "pya pyu pyo"),
]
# Other romanisations a learner might reasonably type.
ALT = {
    "shi": ["si"], "chi": ["ti"], "tsu": ["tu"], "fu": ["hu"], "wo": ["o"], "n": ["nn"],
    "sha": ["sya"], "shu": ["syu"], "sho": ["syo"],
    "cha": ["tya", "cya"], "chu": ["tyu", "cyu"], "cho": ["tyo", "cyo"],
    "ja": ["zya", "jya"], "ju": ["zyu", "jyu"], "jo": ["zyo", "jyo"],
}
ALT_BY_KANA = {"じ": ["zi"], "ぢ": ["di", "zi"], "づ": ["du", "dzu"]}

KANA_LESSONS = [
    ("a", ["a"], "The five vowels", None),
    ("ka", ["ka"], "K row", None),
    ("sa", ["sa"], "S row", "し is \"shi\", not \"si\"."),
    ("ta", ["ta"], "T row", "ち is \"chi\" and つ is \"tsu\"."),
    ("na", ["na"], "N row", None),
    ("ha", ["ha"], "H row", "ふ is \"fu\", said with both lips and no teeth."),
    ("ma", ["ma"], "M row", None),
    ("ya-ra", ["ya", "ra"], "Y and R rows", "The Japanese r is a light tap of the tongue, between an English r, l and d."),
    ("wa", ["wa"], "わ, を and ん",
     "を is only used as the object particle and sounds like \"o\". ん is the only consonant that stands alone."),
    ("ga-za", ["ga", "za"], "Voiced: G and Z rows", "Two small dots (dakuten) turn k into g and s into z. じ is \"ji\"."),
    ("da-ba", ["da", "ba"], "Voiced: D and B rows", "ぢ and づ sound the same as じ and ず and are rare."),
    ("pa", ["pa"], "P row", "A small circle (handakuten) turns h into p."),
]
YOON_LESSONS = [
    ("yoon-1", ["kya", "sha", "cha", "nya"], "Combined sounds 1",
     "An い-row kana followed by a small ゃ, ゅ or ょ is read as one syllable: き + ゃ = きゃ (kya)."),
    ("yoon-2", ["hya", "mya", "rya"], "Combined sounds 2", None),
    ("yoon-3", ["gya", "ja", "bya", "pya"], "Combined sounds 3", None),
]


def to_katakana(s):
    return "".join(chr(ord(c) + 0x60) if "ぁ" <= c <= "ゖ" else c for c in s)


def to_hiragana(s):
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in s)


def build_kana(items, lessons):
    rows = {}
    for rid, kana, roma in ROWS:
        rows[rid] = list(zip(list(kana), roma.split()))
    for rid, kana, roma in YOON:
        rows[rid] = list(zip(kana.split(), roma.split()))
    for script, conv, prefix, label in (
        ("hiragana", lambda s: s, "h", "Hiragana"),
        ("katakana", to_katakana, "k", "Katakana"),
    ):
        for lid, row_ids, title, note in KANA_LESSONS + YOON_LESSONS:
            ids = []
            for rid in row_ids:
                for kana, roma in rows[rid]:
                    text = conv(kana)
                    iid = f"k:{text}"
                    roman = [roma] + ALT.get(roma, []) + ALT_BY_KANA.get(kana, [])
                    items[iid] = {
                        "kind": "char", "text": text, "roman": roman,
                        "script": script, "row": rid, "audio": clip({"kana": kana}),
                    }
                    ids.append(iid)
            if note and script == "katakana":
                note = to_katakana_note(note)
            lessons.append({
                "id": f"kana-{prefix}-{lid}", "track": "kana", "unit": label,
                "title": title, "items": ids, **({"note": note} if note else {}),
            })


def to_katakana_note(note):
    # Notes quote hiragana; show the katakana equivalents in the katakana lessons.
    return to_katakana(note)


# --------------------------------------------------------------------------- vocab

KANA_RE = re.compile(r"^[ぁ-ゖァ-ヺー]+$")
POS = {"n", "ns", "pn", "q", "v1", "v5", "vk", "vi", "ai", "ana", "adv", "exp",
       "conj", "ctr", "suf", "pre", "num", "pren"}
POS_LABEL = {
    "n": "noun", "ns": "noun (takes する)", "pn": "pronoun", "q": "question word",
    "v1": "る-verb", "v5": "う-verb", "vk": "irregular verb", "vi": "irregular verb",
    "ai": "い-adjective", "ana": "な-adjective", "adv": "adverb", "exp": "expression",
    "conj": "conjunction", "ctr": "counter", "suf": "suffix", "pre": "prefix",
    "num": "number", "pren": "noun modifier",
}


def parse_units(path):
    """Return [(unit_id, unit_title, [(line_no, fields)...])] from a '# id | Title' sectioned file."""
    units = []
    unit = None
    for n, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        if line.startswith("#"):
            m = re.match(r"^#\s*([a-z0-9-]+)\s*\|\s*(.+)$", line)
            if m:
                unit = (m.group(1), m.group(2).strip(), [])
                units.append(unit)
            continue
        if unit is None:
            err(f"{path.name}:{n}: entry before first unit header")
            continue
        unit[2].append((n, [f.strip() for f in line.split("|")]))
    return units


ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]*$")


def build_vocab(items, lessons):
    """vocab.txt: '# unit | Title' groups lessons, '## lesson-id | Title' starts
    one, and each word is 'id|word|reading|meaning|pos'."""
    by_text, unit, lesson, last = {}, None, None, None
    for n, raw in enumerate((SRC / "vocab.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"vocab.txt:{n}"
        m = re.match(r"^(##?)\s*([a-z0-9-]+)\s*\|\s*(.+)$", line)
        if m and m.group(1) == "#":
            unit, lesson, last = m.group(3).strip(), None, None
            continue
        if m:
            if unit is None:
                err(f"{where}: lesson before the first '# unit | Title' line")
            lesson = {"id": m.group(2), "track": "vocab", "unit": unit or "", "title": m.group(3).strip(), "items": []}
            last = None
            lessons.append(lesson)
            continue
        if not line or line.startswith("#"):
            continue
        if line.startswith("="):
            # An example sentence for the word above: = Japanese | English
            ja, sep, en = line[1:].rpartition(" | ")
            ja = ja.strip()
            if not sep or last is None:
                err(f"{where}: an example is '= Japanese | English' on the line after its word")
                continue
            check_markup(where, ja)
            if len(re.findall(r"\[\[.+?\]\]", ja)) != 1:
                err(f"{where}: mark the word in its example once, like [[{{食|た}}べます]]")
            if jtts.HAS_KANJI.search(jtts.FURI_RE.sub("", ja)):
                err(f"{where}: every kanji in an example needs its reading, like {{漢字|かんじ}}")
            spoken = ja.replace("[[", "").replace("]]", "")
            last.setdefault("examples", []).append(
                {"ja": ja, "en": en.strip(), "audio": clip({"segments": [say("F", spoken)]})})
            continue
        if lesson is None:
            err(f"{where}: word before the first '## lesson-id | Title' line")
            continue
        f = [x.strip() for x in line.split("|")]
        if len(f) < 4:
            err(f"{where}: need id|word|reading|meaning[|pos]")
            continue
        wid, text, reading, meaning = f[:4]
        pos = f[4] if len(f) > 4 and f[4] else "n"
        iid = f"v:{wid}"
        if not ID_RE.match(wid):
            err(f"{where}: id {wid!r} may only use a-z, 0-9 and hyphens")
        if iid in items or iid in KNOWN_IDS:
            err(f"{where}: id {wid!r} is already used" + (" by a required course" if iid in KNOWN_IDS else ""))
        if pos not in POS:
            err(f"{where}: unknown pos {pos!r}")
        bare = text.replace("～", "")
        readings = [r for r in reading.split("/") if r] or [bare]
        for r in readings:
            if not KANA_RE.match(r):
                err(f"{where}: reading {r!r} is not kana")
        if not reading and not KANA_RE.match(bare):
            err(f"{where}: {text} has kanji but no reading")
        item = {
            "kind": "word", "text": text, "reading": readings[0],
            "meanings": [m.strip() for m in meaning.split(";") if m.strip()],
            "pos": pos, "pos_label": POS_LABEL.get(pos, pos),
        }
        if not item["meanings"]:
            err(f"{where}: {text} has no meaning")
        if len(readings) > 1:
            item["alt_readings"] = readings[1:]
        # A reading card only makes sense when the word is not already kana.
        item["has_kanji"] = not KANA_RE.match(bare)
        spoken = "{%s|%s}" % (bare, readings[0]) if item["has_kanji"] else bare
        item["audio"] = clip({"segments": [say("F", spoken)]})
        items[iid] = last = item
        by_text.setdefault(text, []).append(iid)
        lesson["items"].append(iid)
    for text, ids in by_text.items():
        if len(ids) > 1:
            for iid in ids:
                items[iid]["homograph"] = True
    bare = [iid[2:] for iid, it in items.items() if it["kind"] == "word" and not it.get("examples")]
    if bare:
        todo.append(f"{len(bare)} words have no example sentence (listed in the review sheet)")


# Alphabetic languages (Spanish so far): no reading column, and a card for
# typing the word from its meaning.
ALPHA_POS = {
    "n": "noun", "nm": "noun (masculine)", "nf": "noun (feminine)", "v": "verb", "virr": "irregular verb",
    "vrefl": "reflexive verb", "adj": "adjective", "adv": "adverb", "pron": "pronoun", "prep": "preposition",
    "conj": "conjunction", "art": "article", "det": "determiner", "num": "number", "q": "question word",
    "exp": "expression", "int": "interjection", "prop": "name",
    "counter": "counter", "part": "particle",
}
ARTICLE_GENDER = {"el": "masculine", "un": "masculine", "la": "feminine", "una": "feminine",
                  "los": "masculine, plural", "las": "feminine, plural", "el/la": "masculine or feminine"}


def spellings(text):
    """Every way of typing `text` that counts as right: 'el hermano / la hermana'
    accepts either form alone, and 'el/la estudiante' either article."""
    out = [text]
    for form in (f.strip() for f in text.split(" / ")):
        m = re.match(r"^(el|la|los|las|un|una)/(el|la|los|las|un|una) (.+)$", form)
        variants = [f"{m.group(1)} {m.group(3)}", f"{m.group(2)} {m.group(3)}"] if m else [form]
        out += [v for v in variants if v not in out]
    return out


def build_vocab_alpha(items, lessons):
    """vocab.txt for an alphabetic language: '# unit | Title', '## lesson-id | Title',
    then 'id | word | meaning; meaning | pos [| note]', each followed by an example
    line '= Sentence with the [[word]] marked. | English'."""
    by_text, unit, lesson, last = {}, None, None, None
    for n, raw in enumerate((SRC / "vocab.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"vocab.txt:{n}"
        m = re.match(r"^(##?)\s*([a-z0-9-]+)\s*\|\s*(.+)$", line)
        if m and m.group(1) == "#":
            unit, lesson, last = m.group(3).strip(), None, None
            continue
        if m:
            if unit is None:
                err(f"{where}: lesson before the first '# unit | Title' line")
            lesson = {"id": m.group(2), "track": "vocab", "unit": unit or "", "title": m.group(3).strip(), "items": []}
            last = None
            lessons.append(lesson)
            continue
        if not line or line.startswith("#"):
            continue
        if line.startswith("="):
            sent, sep, en = line[1:].rpartition(" | ")
            sent = sent.strip()
            if not sep or last is None:
                err(f"{where}: an example is '= sentence | English' on the line after its word")
                continue
            if len(re.findall(r"\[\[.+?\]\]", sent)) != 1:
                err(f"{where}: mark the word in its example once, like [[como]]")
            if "|" in sent or "{" in sent:
                err(f"{where}: stray | or {{ in the example")
            if re.search(r"\d", sent):
                err(f"{where}: write numbers in words, so the sentence is read the way it is written")
            spoken = sent.replace("[[", "").replace("]]", "")
            last.setdefault("examples", []).append(
                {"ja": sent, "en": en.strip(), "audio": clip({"segments": [say("F", spoken)]})})
            continue
        if lesson is None:
            err(f"{where}: word before the first '## lesson-id | Title' line")
            continue
        f = [x.strip() for x in line.split("|")]
        if len(f) < 4:
            err(f"{where}: need id | word | meaning | pos [| note]")
            continue
        wid, text, meaning, pos = f[:4]
        iid = f"v:{wid}"
        if not ID_RE.match(wid):
            err(f"{where}: id {wid!r} may only use a-z, 0-9 and hyphens")
        if iid in items or iid in KNOWN_IDS:
            err(f"{where}: id {wid!r} is already used" + (" by a required course" if iid in KNOWN_IDS else ""))
        if pos not in ALPHA_POS:
            err(f"{where}: unknown pos {pos!r} (use one of {', '.join(ALPHA_POS)})")
        label = ALPHA_POS.get(pos, pos)
        if CFG["language"] == "ko" and pos == "adj":
            label = "adjective (descriptive verb)"
        if pos == "n" and CFG["language"] == "es":
            first = text.split(" ")[0]
            if first not in ARTICLE_GENDER:
                err(f"{where}: write a noun with its article (el libro, la casa, el/la estudiante), or use nm/nf")
            label = f"noun ({ARTICLE_GENDER.get(first, '?')})"
            if " / " in text:
                label = "noun (masculine / feminine)"
        item = {
            "kind": "word", "text": text, "reading": text,
            "meanings": [x.strip() for x in meaning.split(";") if x.strip()],
            "pos": pos, "pos_label": label, "write": True,
            "answers": spellings(text) if CFG["language"] == "es" else [text],
        }
        if CFG["language"] == "es" and pos == "adj" and text.endswith("o"):
            item["answers"].append(text[:-1] + "a")     # alto: alta counts too
        if len(f) > 4 and f[4]:
            item["note"] = f[4]
        if not item["meanings"]:
            err(f"{where}: {text} has no meaning")
        item["audio"] = clip({"segments": [say("F", text.replace(" / ", ", ").replace("el/la ", "el, la ").replace("~", ""))]})
        items[iid] = last = item
        by_text.setdefault(text, []).append(iid)
        lesson["items"].append(iid)
    for text, ids in by_text.items():
        if len(ids) > 1:
            for iid in ids:
                items[iid]["homograph"] = True
    if CFG["language"] == "ko":
        add_korean_pronunciation(items)
    bare = [iid for iid, it in items.items() if it["kind"] == "word" and not it.get("examples")]
    if bare:
        todo.append(f"{len(bare)} words have no example sentence (listed in the review sheet)")


def add_korean_pronunciation(items):
    """Korean words are often said differently from how they are spelled
    (국물 is said 궁물). Where they are, the word shows its pronunciation in
    brackets, the way Korean dictionaries do. Pronunciations come from g2pkk in
    MeloTTS's environment and are kept in pronunciation-cache.json, so a build
    without that environment still works."""
    path = SRC / "pronunciation-cache.json"
    cache = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    words = sorted({it["text"] for it in items.values() if it["kind"] == "word"})
    missing = [w for w in words if w not in cache]
    if missing:
        jtts.LANG = "ko"
        for w, p in zip(missing, jtts.KoreanMelo().pronounce(missing)):
            cache[w] = p
        path.write_text(json.dumps(dict(sorted(cache.items())), ensure_ascii=False, indent=0) + "\n",
                        encoding="utf-8")
    for it in items.values():
        if it["kind"] == "word":
            said = cache[it["text"]]
            it["reading"] = f"[{said}]" if said.replace(" ", "") != it["text"].replace(" ", "") else it["text"]


# Hangul: each lesson is a set of syllable blocks, read in Revised Romanization.
HANGUL_LESSONS = [
    ("vowels-1", "Six basic vowels", "아 어 오 우 으 이", "a eo o u eu i",
     "Every syllable block needs a consonant first; ㅇ is silent at the start, so 아 is just \"a\". "
     "ㅓ (eo) is an open \"aw\" as in \"cot\" in British English; ㅡ (eu) is said with the lips spread, like a grimace."),
    ("vowels-2", "Y vowels", "야 여 요 유", "ya yeo yo yu",
     "An extra short stroke adds a y sound: ㅏ a → ㅑ ya."),
    ("vowels-3", "ㅐ, ㅔ and their y forms", "애 에 얘 예", "ae e yae ye",
     "ㅐ (ae) and ㅔ (e) sound almost the same in today's Seoul speech, like the e in \"bed\"."),
    ("consonants-1", "ㄱ ㄴ ㄷ ㄹ ㅁ", "가 나 다 라 마 고 누 디 로 무", "ga na da ra ma go nu di ro mu",
     "ㄱ, ㄷ and ㅂ are between English g/k, d/t and b/p: soft, with no puff of air. "
     "ㄹ is a light tap, between r and l."),
    ("consonants-2", "ㅂ ㅅ ㅈ ㅎ", "바 사 자 하 보 수 지 호", "ba sa ja ha bo su ji ho",
     "ㅅ before ㅣ sounds like \"sh\": 시 is said \"shi\" (written si)."),
    ("consonants-3", "Aspirated: ㅋ ㅌ ㅍ ㅊ", "카 타 파 차 코 투 피 추", "ka ta pa cha ko tu pi chu",
     "An extra stroke adds a strong puff of air: ㄱ ga → ㅋ ka."),
    ("consonants-4", "Tense: ㄲ ㄸ ㅃ ㅆ ㅉ", "까 따 빠 싸 짜 꼬 뚜 씨", "kka tta ppa ssa jja kko ttu ssi",
     "Doubled letters are tight and sharp, with no air, like the k in \"skate\"."),
    ("vowels-4", "Combined vowels", "와 워 외 위 의 왜 웨", "wa wo oe wi ui wae we",
     "Two vowels glide into one: ㅗ + ㅏ = ㅘ (wa). ㅚ, ㅙ and ㅞ all sound much like \"we\" today."),
    ("finals-1", "Final consonants: n, m, ng, l", "안 암 앙 알 산 몸 강 물", "an am ang al san mom gang mul",
     "A consonant under the vowel ends the syllable. ㅇ at the bottom is \"ng\", as in \"sing\"."),
    ("finals-2", "Final consonants: k, t, p", "악 앋 압 앗 낮 밖 옷 밥", "ak at ap at nat bak ot bap",
     "At the end of a syllable, sounds are cut short and unreleased: ㄱ ㄲ ㅋ → k; ㄷ ㅅ ㅆ ㅈ ㅊ ㅌ ㅎ → t; ㅂ ㅍ → p."),
]
# Other romanisations a learner might reasonably type.
HANGUL_ALT = {"ra": ["la"], "ro": ["lo"], "al": ["ar"], "mul": ["mur"], "si": ["shi"], "ssi": ["sshi"],
              "ui": ["eui"], "oe": ["we"], "eo": [], "eu": []}


def build_hangul(items, lessons):
    for lid, title, blocks, roman, note in HANGUL_LESSONS:
        ids = []
        for text, rom in zip(blocks.split(), roman.split()):
            iid = f"k:{text}"
            if iid in items:
                err(f"Hangul lesson {lid}: {text} is already in an earlier lesson")
            items[iid] = {"kind": "char", "text": text, "roman": [rom] + HANGUL_ALT.get(rom, []),
                          "script": "hangul", "row": lid, "audio": clip({"segments": [say("F", text)]})}
            ids.append(iid)
        lessons.append({"id": f"hangul-{lid}", "track": "hangul", "unit": "Hangul",
                        "title": title, "items": ids, "note": note})


def build_synonyms(items):
    """synonyms.txt: one group of near-synonyms per line, by word id. Words in a
    group are never offered as wrong answers for one another."""
    for n, raw in enumerate((SRC / "synonyms.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.split("#")[0].strip()
        if not line:
            continue
        ids = [f"v:{w}" for w in line.split()]
        for iid in ids:
            if iid not in items:
                err(f"synonyms.txt:{n}: there is no word with the id {iid[2:]!r} in this course")
        if len(ids) < 2:
            err(f"synonyms.txt:{n}: a group needs at least two words")
        for iid in ids:
            if iid in items:
                others = items[iid].setdefault("not_with", [])
                others.extend(o for o in ids if o != iid and o not in others)


# --------------------------------------------------------------------------- reading

def build_reading(items, lessons):
    """reading.txt: '## lesson-id | Title | summary' starts a lesson, '@ id | text'
    a passage (" / " starts a new line), '?' a question about it, '!' why the
    answer is right, 't:' an English translation of the passage."""
    lesson = item = None
    for n, raw in enumerate((SRC / "reading.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"reading.txt:{n}"
        if line.startswith("##"):
            f = [x.strip() for x in line[2:].split("|")]
            if len(f) != 3:
                err(f"{where}: need ## lesson-id | title | summary")
                continue
            lesson = {"id": f[0], "track": "reading", "unit": "Reading", "title": f[1], "summary": f[2], "items": []}
            lessons.append(lesson)
            item = None
        elif not line or line.startswith("#"):
            continue
        elif lesson is None:
            err(f"{where}: text before the first '## lesson-id | title | summary' line")
        elif line.startswith("@"):
            rid, sep, text = (x.strip() for x in line[1:].partition("|"))
            if not sep or not ID_RE.match(rid):
                err(f"{where}: need @ id | text")
                continue
            if f"r:{rid}" in items or f"r:{rid}" in KNOWN_IDS:
                err(f"{where}: id {rid!r} is already used")
            passage = [annotate(x.strip()) for x in text.split(" / ")]
            opening = jtts.FURI_RE.sub(r"\1", passage[0])
            room = 14 if CFG["language"] == "ja" else 34
            item = {"kind": "reading", "text": opening if len(opening) <= room else opening[:room - 1].rstrip() + "…",
                    "passage": passage, "questions": []}
            items[f"r:{rid}"] = item
            lesson["items"].append(f"r:{rid}")
        elif item is None:
            err(f"{where}: this line needs an '@ id | text' passage above it")
        elif line.startswith("?"):
            f = [x.strip() for x in line[1:].split(" | ")]
            if len(f) != 3 or len(f[2].split(";")) != 3:
                err(f"{where}: need ? question | answer | wrong;wrong;wrong")
                continue
            q = {"q": annotate(f[0]), "a": annotate(f[1]), "wrong": [annotate(w.strip()) for w in f[2].split(";")]}
            if len({q["a"], *q["wrong"]}) != 4:
                err(f"{where}: the four choices must differ")
            item["questions"].append(q)
        elif line.startswith("!"):
            if not item["questions"]:
                err(f"{where}: '!' explains the question above it")
            else:
                item["questions"][-1]["why"] = line[1:].strip()
        elif line.startswith("t:"):
            item["translation"] = line[2:].strip()
        else:
            err(f"{where}: unrecognised line")
    for iid, it in items.items():
        if it["kind"] == "reading" and not it["questions"]:
            err(f"reading.txt: passage {iid[2:]} has no question")


# --------------------------------------------------------------------------- kanji

def build_kanji(items, lessons, strokes):
    words = [(iid, it) for iid, it in items.items() if it["kind"] == "word"]
    for uid, utitle, rows in parse_units(SRC / "kanji.txt"):
        ids = []
        for n, f in rows:
            if len(f) != 4 or len(f[0]) != 1:
                err(f"kanji.txt:{n}: need kanji|meanings|on|kun")
                continue
            ch = f[0]
            iid = f"j:{ch}"
            if iid in items:
                err(f"kanji.txt:{n}: duplicate {ch}")
            if ch in KNOWN_KANJI:
                err(f"kanji.txt:{n}: {ch} is already taught by a required course")
            # This course's words first; then words learners already know from a
            # required course, which the app looks up in that course's pack.
            pool = dict(words)
            used = sorted((wid for wid, w in words if ch in w["text"]),
                          key=lambda wid: (len(pool[wid]["text"]), wid))
            known = dict(KNOWN_WORDS)
            used += sorted((wid for wid, w in KNOWN_WORDS if ch in w["text"]),
                           key=lambda wid: (len(known[wid]["text"]), wid))
            items[iid] = {
                "kind": "glyph", "text": ch,
                "meanings": [m.strip() for m in f[1].split(",")],
                "on": f[2].split(), "kun": f[3].split(),
                "stroke_count": len(strokes.get(ch, [])),
                "words": used[:8],
            }
            if ch not in strokes:
                err(f"kanji.txt:{n}: no stroke data for {ch} (run: build.py {CFG['id']} strokes)")
            ids.append(iid)
        lessons.append({
            "id": f"kanji-{uid}", "track": "kanji", "unit": "Kanji",
            "title": utitle, "items": ids,
        })


# --------------------------------------------------------------------------- grammar

FURI_RE = re.compile(r"\{([^{}|]+)\|([^{}|]+)\}")


def check_markup(where, s):
    stripped = FURI_RE.sub("", s)
    if "{" in stripped or "}" in stripped or "|" in stripped:
        err(f"{where}: bad furigana markup in {s!r}")


def build_grammar(items, lessons):
    cur = None
    path = SRC / "grammar.txt"

    def finish():
        if not cur:
            return
        g = cur
        if not (g["pattern"] and g["explanation"] and len(g["examples"]) >= 3 and len(g["drills"]) >= 4):
            err(f"grammar {g['id']}: needs a pattern, explanation, 3+ examples and 4+ drills")
        iid = f"g:{g['id']}"
        items[iid] = {
            "kind": "grammar", "text": g["title"], "summary": g["summary"],
            "pattern": g["pattern"], "explanation": g["explanation"],
            "examples": g["examples"], "drills": g["drills"],
        }
        lessons.append({
            "id": f"grammar-{g['id']}", "track": "grammar", "unit": "Grammar",
            "title": g["title"], "summary": g["summary"], "items": [iid],
        })

    for n, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"grammar.txt:{n}"
        if not line or (line.startswith("#") and not line.startswith("##")):
            continue
        if line.startswith("##"):
            finish()
            f = [x.strip() for x in line[2:].split("|")]
            if len(f) != 3:
                err(f"{where}: need ## id | title | summary")
                cur = None
                continue
            cur = {"id": f[0], "title": f[1], "summary": f[2], "pattern": "",
                   "explanation": [], "examples": [], "drills": []}
            continue
        if cur is None:
            err(f"{where}: content before first lesson")
            continue
        tag, body = line[0], line[1:].strip()
        if line.startswith("p:"):
            cur["pattern"] = line[2:].strip()
            check_markup(where, cur["pattern"])
        elif tag == ">":
            check_markup(where, body)
            cur["explanation"].append(body)
        elif tag == "=":
            # Split on the " | " that separates Japanese from English, not on furigana bars.
            ja, sep, en = body.rpartition(" | ")
            if not sep:
                err(f"{where}: example needs 'japanese | english'")
                continue
            check_markup(where, ja)
            spoken = ja.strip().replace(" → ", "、" if CFG["language"] == "ja" else ", ")
            cur["examples"].append({"ja": ja.strip(), "en": en.strip(),
                                    "audio": clip({"segments": [say("F", spoken)]})})
        elif tag == "?":
            f = [x.strip() for x in body.split(" | ")]
            if len(f) != 4:
                err(f"{where}: drill needs 'question | answer | wrong;wrong;wrong | english'")
                continue
            q, a, wrong, en = f
            wrongs = [w.strip() for w in wrong.split(";")]
            for s in [q, a] + wrongs:
                check_markup(where, s)
            if q.count("＿＿") != 1:
                err(f"{where}: drill must contain exactly one ＿＿")
            if len(wrongs) != 3 or len({a, *wrongs}) != 4:
                err(f"{where}: drill needs 3 distinct wrong options that differ from the answer")
            cur["drills"].append({"q": q, "a": a, "wrong": wrongs, "en": en})
        else:
            err(f"{where}: unrecognised line")
    finish()


# --------------------------------------------------------------------------- strokes

PATH_RE = re.compile(r'<path\b[^>]*?\bd="([^"]+)"')
SAFE_D = re.compile(r"^[MmLlCcSsQqTtAaHhVvZz0-9eE.,\s-]+$")


def stroke_chars():
    chars = []
    if CFG.get("kana"):
        for _, kana, _ in ROWS:
            chars += list(kana) + list(to_katakana(kana))
        chars += list("ゃゅょっャュョッー")
    if (SRC / "kanji.txt").exists():
        for _, _, rows in parse_units(SRC / "kanji.txt"):
            chars += [f[0] for _, f in rows]
    return chars


def fetch_strokes():
    """Download stroke-order paths from KanjiVG (CC BY-SA 3.0) into strokes.json."""
    out = {}
    for ch in stroke_chars():
        url = KVG_URL.format(ord(ch))
        r = subprocess.run(["curl", "-sS", "-f", "-m", "30", "--retry", "2", url],
                           capture_output=True)
        if r.returncode != 0:
            print(f"  ! {ch}: download failed ({r.stderr.decode().strip()})")
            continue
        # The SVG is third-party data: take only path geometry, and only if it is plain.
        paths = [d for d in PATH_RE.findall(r.stdout.decode("utf-8", "replace")) if SAFE_D.match(d)]
        if not paths:
            print(f"  ! {ch}: no stroke paths found")
            continue
        out[ch] = paths
        print(f"  {ch} {len(paths)}", end="", flush=True)
    print()
    STROKES.write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"wrote {STROKES.relative_to(ROOT)} ({len(out)} characters)")


# --------------------------------------------------------------------------- listening

NUMBER_WORDS = {"ja": ["いちばん。", "にばん。", "さんばん。", "よんばん。"], "es": ["Uno.", "Dos.", "Tres.", "Cuatro."],
                "ko": ["일 번.", "이 번.", "삼 번.", "사 번."]}
LISTEN_LABEL = {"reply": "Quick reply", "say": "What do you say?", "point": "One point", "task": "What to do",
                "overview": "Overall understanding", "integrated": "Integrated understanding"}


def parse_listening():
    """Return (lesson definitions, question blocks) from listening.txt."""
    lessons, blocks, cur = [], [], None
    for n, raw in enumerate((SRC / "listening.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"listening.txt:{n}"
        if line.startswith("# lesson |"):
            f = [x.strip() for x in line.split("|")]
            if len(f) != 4:
                err(f"{where}: need # lesson | id | title | note")
            else:
                lessons.append({"id": f[1], "title": f[2], "note": f[3]})
        elif line.startswith("##"):
            f = [x.strip() for x in line[2:].split("|")]
            if len(f) != 3 or f[1] not in LISTEN_LABEL:
                err(f"{where}: need ## id | {'/'.join(LISTEN_LABEL)} | lesson id or exam")
                cur = None
                continue
            cur = {"id": f[0], "type": f[1], "where": f[2], "dialogue": [], "options": [], "fields": {}}
            blocks.append(cur)
        elif not line or line.startswith("#"):
            continue
        elif cur is None:
            err(f"{where}: content before the first question")
        else:
            key, _, value = line.partition(":")
            key, value = key.strip(), value.strip()
            if key in ("M", "F") or (key == "N" and cur["type"] == "integrated"):
                cur["dialogue"].append((key, value))
            elif key.isdigit():
                cur["options"].append(value)
            elif key in ("s", "n", "v", "i", "q", "e", "p"):
                cur["fields"][key] = value
            else:
                err(f"{where}: unrecognised line")
    return lessons, blocks


def spoken_order(b, rng):
    """The order spoken choices are read in. It is a fixed shuffle per question id; an optional
    p: line puts the right answer at that number, which is how a paper's answers are spread out."""
    order = b["options"][:]
    rng.shuffle(order)
    want = b["fields"].get("p")
    if want is not None:
        if not want.isdigit() or not 1 <= int(want) <= len(order):
            err(f"listening {b['id']}: p: must be a choice number from 1 to {len(order)}")
        elif order:
            order.remove(b["options"][0])
            order.insert(int(want) - 1, b["options"][0])
    return order


def listening_question(b):
    """Turn one block into the data both lessons and the exam use."""
    f, kind = b["fields"], b["type"]
    rng = random.Random(b["id"])
    lines, segs = [], []

    def narr(text):
        lines.append({"who": "N", "ja": annotate(text)})
        segs.append(say("N", annotate(text)))

    if kind == "overview":
        # 概要理解: the question comes only after the talk, and the four choices are spoken.
        if len(b["options"]) != 4 or not b["dialogue"] or "i" not in f or "q" not in f:
            err(f"listening {b['id']}: needs i:, q:, a talk and four spoken choices")
        narr(f.get("i", ""))
        segs.append(pause(900))
        for who, text in b["dialogue"]:
            lines.append({"who": who, "ja": annotate(text)})
            segs += [say(who, annotate(text)), pause(450)]
        segs.append(pause(600))
        narr(f.get("q", ""))
        order = spoken_order(b, rng)
        segs.append(pause(800))
        for i, o in enumerate(order):
            segs += [say("N", NUMBER_WORDS[CFG["language"]][i]), pause(200), say("N", annotate(o)), pause(700)]
        q = {"choices": ["1", "2", "3", "4"], "answer": str(order.index(b["options"][0]) + 1), "fixed": True,
             "options": [annotate(o) for o in order],
             "label": jtts.FURI_RE.sub(r"\1", annotate(f.get("i", "")))}
    elif kind in ("point", "task", "integrated"):
        # integrated (統合理解): a longer talk, often an announcement (N:) and then two people
        # comparing what they heard; the question and the four choices are printed, as in point.
        if len(b["options"]) != 4 or not b["dialogue"] or "i" not in f or "q" not in f:
            err(f"listening {b['id']}: needs i:, q:, a dialogue and four choices")
        narr((f.get("i", "") + ("" if CFG["language"] == "ja" else " ") + f.get("q", "")).strip())
        segs.append(pause(900))
        for who, text in b["dialogue"]:
            lines.append({"who": who, "ja": annotate(text)})
            segs += [say(who, annotate(text)), pause(450)]
        segs.append(pause(600))
        segs.append(say("N", annotate(f.get("q", ""))))
        choices = [annotate(o) for o in b["options"]]
        q = {"choices": choices, "answer": choices[0] if choices else "", "fixed": False,
             "label": jtts.FURI_RE.sub(r"\1", annotate(f.get("q", "")))}
    else:
        if len(b["options"]) != 3:
            err(f"listening {b['id']}: needs three spoken options")
        if kind == "say":
            if not all(k in f for k in ("s", "n", "v")):
                err(f"listening {b['id']}: needs s:, n: and v:")
            narr(f.get("n", ""))
            speaker, label = f.get("v", "F"), f.get("s", "")
        else:
            if len(b["dialogue"]) != 1:
                err(f"listening {b['id']}: needs exactly one line to reply to")
            who, text = b["dialogue"][0] if b["dialogue"] else ("M", "")
            lines.append({"who": who, "ja": annotate(text)})
            segs.append(say(who, annotate(text)))
            speaker, label = ("M" if who == "F" else "F"), text
        order = spoken_order(b, rng)
        segs.append(pause(800))
        for i, o in enumerate(order):
            segs += [say("N", NUMBER_WORDS[CFG["language"]][i]), pause(200), say(speaker, annotate(o)), pause(700)]
        q = {"choices": ["1", "2", "3"], "answer": str(order.index(b["options"][0]) + 1), "fixed": True,
             "options": [annotate(o) for o in order], "label": label}
        if kind == "say":
            q["situation"] = f.get("s", "")
    if "e" not in f:
        err(f"listening {b['id']}: needs an e: line")
    q.update({"ltype": kind, "lines": lines, "gist": f.get("e", ""), "audio": clip({"segments": segs})})
    return q


def build_listening(items, lessons):
    defs, blocks = parse_listening()
    by_lesson, exam = {}, {}
    for b in blocks:
        q = listening_question(b)
        if b["where"] == "exam" or b["where"].startswith("exam:"):
            # "exam:news" puts the question in its own pool, "point:news", so one
            # listening type can feed several exam parts (source "listening:point:news").
            exam.setdefault(b["type"] + b["where"][4:], []).append({"id": f"listen-{b['id']}", **q})
        else:
            iid = f"l:{b['id']}"
            items[iid] = {"kind": "listening", "text": jtts.FURI_RE.sub(r"\1", q.pop("label")), **q}
            by_lesson.setdefault(b["where"], []).append(iid)
    for d in defs:
        if d["id"] not in by_lesson:
            err(f"listening lesson {d['id']} has no questions")
            continue
        lessons.append({"id": d["id"], "track": "listening", "unit": "Listening",
                        "title": d["title"], "note": d["note"], "items": by_lesson.pop(d["id"])})
    for stray in by_lesson:
        err(f"listening questions point at unknown lesson {stray}")
    return exam


# --------------------------------------------------------------------------- mock exam

def lookalikes():
    """Kanji that are easy to mistake for each other, from courses/shared/<language>/lookalike.txt."""
    path = COURSES / "shared" / CFG["language"] / "lookalike.txt"
    table = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            f = line.split()
            if len(f) == 2 and not line.startswith("#"):
                table[f[0]] = f[1]
    return table


O_COL, U_COL, E_COL = set("おこそとのほもよろごぞどぼぽょ"), set("うくすつぬふむゆるぐずづぶぷゅ"), set("えけせてねへめれげぜでべぺ")
VOICING = dict(zip("かきくけこさしすせそたちつてとはひふへほ", "がぎぐげござじずぜぞだぢづでどばびぶべぼ"))
VOICING.update({v: k for k, v in list(VOICING.items())})


def misreadings(r):
    """Near-miss readings of the kind the real test uses: long and short vowels,
    a small っ added or dropped, a voiced sound swapped for a plain one."""
    out = set()
    for i, c in enumerate(r):
        prev, nxt = (r[i - 1] if i else ""), (r[i + 1] if i + 1 < len(r) else "")
        if (c == "う" and prev in O_COL | U_COL) or (c == "い" and prev in E_COL) or c == "っ":
            out.add(r[:i] + r[i + 1:])
        if nxt != "う" and (c in "ょゅ" or (c in O_COL and not nxt)):
            out.add(r[:i + 1] + "う" + r[i + 1:])
        if i and c in "かきくけこさしすせそたちつてとぱぴぷぺぽ" and prev not in "っん":
            out.add(r[:i] + "っ" + r[i:])
        if c in VOICING:
            out.add(r[:i] + VOICING[c] + r[i + 1:])
        if c in "ゃゅょ":
            out.update(r[:i] + o + r[i + 1:] for o in "ゃゅょ" if o != c)
    out.discard(r)
    return sorted(out)


def miswritings(word, table):
    out = set()
    for i, ch in enumerate(word):
        for alt in table.get(ch, ""):
            out.add(word[:i] + alt + word[i + 1:])
    return sorted(out)


def generated_vocab_questions(items, n_reading, n_writing):
    """Kanji-reading and writing questions, cut from the course's own sentences.
    Only words written entirely in kanji the learner has been taught are used."""
    n5 = {it["text"] for it in items.values() if it["kind"] == "glyph"} | KNOWN_KANJI
    table = lookalikes()
    words, taken = {}, set()
    for it in items.values():
        if it["kind"] == "word" and it.get("has_kanji") and not it.get("homograph"):
            words[it["text"]] = it
    sentences = []
    for it in items.values():
        if it["kind"] == "grammar":
            sentences += [ex["ja"] for ex in it["examples"] if "→" not in ex["ja"]]
            sentences += [d["q"].replace("＿＿", d["a"]) for d in it["drills"] if "→" not in d["q"]]
        elif it["kind"] == "word":
            sentences += [ex["ja"].replace("[[", "").replace("]]", "") for ex in it.get("examples", [])]
    rng = random.Random("ja-n5-exam")
    rng.shuffle(sentences)
    reading, writing = [], []
    for s in sentences:
        for m in jtts.FURI_RE.finditer(s):
            kanji, kana = m.group(1), m.group(2)
            w = words.get(kanji)
            if not w or kanji in taken or w["reading"] != kana or not set(kanji) <= n5:
                continue
            if s.count(kanji) > 1:      # the sentence would give the answer away
                continue
            around = lambda mid: s[:m.start()] + "[[" + mid + "]]" + s[m.end():]
            wrong_r, wrong_w = misreadings(kana), miswritings(kanji, table)
            # Alternate so both pools fill from different words.
            if len(wrong_r) >= 3 and len(reading) <= len(writing):
                reading.append({"prompt": around(kanji), "choices": [kana] + rng.sample(wrong_r, 3)})
            elif len(wrong_w) >= 3:
                writing.append({"prompt": around(kana), "choices": [kanji] + rng.sample(wrong_w, 3)})
            else:
                continue
            taken.add(kanji)
            break
    return reading[:n_reading], writing[:n_writing]


def parse_exam_file():
    parts, part, cur_set = {}, None, None
    for n, raw in enumerate((SRC / "exam.txt").read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        where = f"exam.txt:{n}"
        if line.startswith("# part:"):
            part = line.split(":", 1)[1].strip()
            parts[part] = []
            cur_set = None
        elif not line or line.startswith("#"):
            continue
        elif part is None:
            err(f"{where}: question before the first part")
        elif line.startswith("@"):
            cur_set = {"context": [annotate(x.strip()) for x in line[1:].split(" / ")], "questions": []}
            parts[part].append(cur_set)
        elif line.startswith("?"):
            f = [x.strip() for x in line[1:].split(" | ")]
            if part == "composition":
                if len(f) != 4 or len(f[1].split("/")) != 4 or f[2] not in "1234":
                    err(f"{where}: need ? before | a/b/c/d | star 1-4 | after")
                    continue
                chunks = [annotate(c) for c in f[1].split("/")]
                star = int(f[2]) - 1
                slots = ["[[★]]" if i == star else "＿＿" for i in range(4)]
                q = {"prompt": f"{annotate(f[0])} {' '.join(slots)} {annotate(f[3])}",
                     "choices": [chunks[star]] + [c for i, c in enumerate(chunks) if i != star],
                     "review": {"gist": annotate(f[0] + "".join(f[1].split("/")) + f[3])}}
            else:
                if len(f) != 3 or len(f[2].split(";")) != 3:
                    err(f"{where}: need ? question | answer | wrong;wrong;wrong")
                    continue
                q = {"prompt": annotate(f[0]), "choices": [annotate(f[1])] + [annotate(w) for w in f[2].split(";")]}
            if len(set(q["choices"])) != 4:
                err(f"{where}: the four choices must differ")
            if part in ("context", "paraphrase", "usage", "composition", "word-formation"):
                parts[part].append({"questions": [q]})
            elif cur_set is None:
                err(f"{where}: this part needs an @ text before its questions")
            else:
                cur_set["questions"].append(q)
        else:
            err(f"{where}: unrecognised line")
    return parts


def build_exam(items, listening):
    """Assemble the mock exam the course's config describes. Each part names
    where its questions come from: the course's own sentences ("generated:..."),
    exam.txt ("file") or the exam-only listening questions ("listening:<type>")."""
    plan = CFG.get("exam")
    if not plan:
        return None
    pools = parse_exam_file() if (SRC / "exam.txt").exists() else {}
    wanted = {p["source"]: p for s in plan["sections"] for p in s["parts"]}
    reading, writing = generated_vocab_questions(
        items,
        wanted.get("generated:kanji-reading", {}).get("pool", 0),
        wanted.get("generated:writing", {}).get("pool", 0))
    drills = [d for it in items.values() if it["kind"] == "grammar" for d in it["drills"] if "→" not in d["q"]]

    def pool_for(part):
        source = part.get("source", "file")
        if source == "generated:kanji-reading":
            return [{"questions": [q]} for q in reading]
        if source == "generated:writing":
            return [{"questions": [q]} for q in writing]
        if source == "generated:grammar":
            rng = random.Random(f"{CFG['id']}-grammar")
            picked = rng.sample(drills, min(part.get("pool", 30), len(drills)))
            return [{"questions": [{"prompt": d["q"], "choices": [d["a"]] + d["wrong"],
                                    "review": {"gist": d["en"]}}]} for d in picked]
        if source.startswith("listening:"):
            return [{"questions": [{
                "id": q["id"], "prompt": "", "situation": q.get("situation"), "choices": q["choices"],
                "answer": q["answer"], "fixed": q["fixed"], "audio": q["audio"],
                "review": {"lines": q["lines"], "options": q.get("options"), "gist": q["gist"]},
            }]} for q in listening.get(source.split(":", 1)[1], [])]
        if source == "file":
            return pools.get(part["id"], [])
        err(f"exam part {part['id']}: unknown source {source!r}")
        return []

    sections = []
    for sec in plan["sections"]:
        out_parts = []
        for part in sec["parts"]:
            pid, take = part["id"], part["take"]
            sets = pool_for(part)
            for si, st in enumerate(sets):
                for qi, q in enumerate(st["questions"]):
                    q.setdefault("id", f"{pid}-{si + 1}-{qi + 1}")
                    q.setdefault("answer", q["choices"][0])
                    q.setdefault("fixed", False)
            sizes = {len(st["questions"]) for st in sets}
            have = sum(len(st["questions"]) for st in sets)
            if have < take or len(sizes) != 1 or take % next(iter(sizes)):
                err(f"exam part {pid}: wants {take} questions, pool has {have} in sets of {sorted(sizes)}")
            elif not part.get("source", "file").startswith("generated:") and have < 2 * take:
                kind = "listening" if part.get("source", "").startswith("listening:") else "part"
                todo.append(f"exam {kind} '{part['title']}': {have} questions, two papers need {2 * take}")
            out_parts.append({"id": pid, "title": part["title"], "instructions": part["instructions"],
                              "take": take, "notice": bool(part.get("notice")), "sets": sets})
        sections.append({"id": sec["id"], "title": sec["title"], "minutes": sec["minutes"], "parts": out_parts})
    out = {"title": plan["title"], "sections": sections, "scoring": plan["scoring"]}
    # For the start screen: `real` names the real test ("DELE A1"), `intro` adds
    # one line, such as what the mock leaves out.
    out.update({k: plan[k] for k in ("real", "intro") if plan.get(k)})
    return out


# --------------------------------------------------------------------------- audio

def clip_steps(spec):
    """What to synthesise for one clip: a list of ("say", voice, text or phonemes)
    and ("pause", ms) steps, plus notes about readings that had to be corrected."""
    if "kana" in spec:
        out, note = jtts.plan_kana(spec["kana"])
        return [("say", "F", out)], [note] if note else []
    steps, notes = [], []
    for seg in spec["segments"]:
        if "pause" in seg:
            steps.append(("pause", seg["pause"]))
        elif CFG["language"] != "ja":
            out, note = jtts.plan_plain(seg["t"])
            voice = seg["v"]
            if voice == "N" and getattr(jtts.engine(), "narrator", None):
                voice = jtts.engine().narrator
            steps.append(("say", voice, out))
        else:
            out, note = jtts.plan(seg["t"])
            steps.append(("say", seg["v"], out))
            if note:
                notes.append(f"{note}  [{seg['t']}]")
    return steps, notes


def clip_file(eng, cid, steps):
    """Cache file for a clip. The name covers exactly what is sent to the engine,
    so a clip is re-recorded when, and only when, that changes."""
    settings = [eng.name, getattr(eng, "speed", ""), getattr(eng, "voices", "")]
    sig = hashlib.sha1(json.dumps([settings, steps], ensure_ascii=False, sort_keys=True).encode()).hexdigest()[:10]
    return CACHE / f"audio-{eng.name}" / f"{cid}.{sig}.ogg"


def build_audio():
    """Synthesise every clip the pack refers to and bundle them into one file."""
    eng = jtts.engine()
    (CACHE / f"audio-{eng.name}").mkdir(parents=True, exist_ok=True)
    plans, notes = {}, []
    for cid, spec in CLIPS.items():
        if "kana" in spec and (KANA_AUDIO / f"{spec['kana']}.ogg").exists():
            # A kana recorded ahead of time (tools/record_kana.py) is used as it is.
            plans[cid] = (KANA_AUDIO / f"{spec['kana']}.ogg", [])
            continue
        steps, found = clip_steps(spec)
        plans[cid] = (clip_file(eng, cid, steps), steps)
        notes += found
    (CACHE / "audio-notes.txt").write_text("\n".join(notes) + "\n", encoding="utf-8")
    wrong = [n for n in notes if n.startswith("reading mismatch")]
    if wrong:
        # Never record a line that would not say what the text says.
        print("\n".join(wrong))
        sys.exit(f"{len(wrong)} line(s) cannot be read as written. Fix the furigana or reword them.")
    todo = [cid for cid, (path, _) in plans.items() if not path.exists()]
    print(f"audio ({eng.name}): {len(CLIPS)} clips, {len(todo)} to record, "
          f"{len(notes)} reading corrections listed in tools/cache/audio-notes.txt", flush=True)

    if os.environ.get("MANABI_AUDIO_JOB"):
        # Write what is left to record as a job for tools/record_job.py, which needs
        # only the speech model: the readings are already worked out here.
        job = Path(os.environ["MANABI_AUDIO_JOB"])
        old = json.loads(job.read_text(encoding="utf-8")) if job.exists() else {"clips": []}
        clips = {c["path"]: c for c in old["clips"]}
        for cid in todo:
            path, steps = plans[cid]
            clips[str(path.relative_to(ROOT))] = {"path": str(path.relative_to(ROOT)), "steps": steps}
        job.write_text(json.dumps({"engine": eng.name, "rate": eng.rate, "speed": getattr(eng, "speed", 1.0),
                                   "voices": getattr(eng, "voices", {}), "clips": list(clips.values())},
                                  ensure_ascii=False, indent=0), encoding="utf-8")
        print(f"added {len(todo)} clips to {job} ({len(clips)} in all)")
        return len(todo)

    if os.environ.get("MANABI_AUDIO_CHECK"):
        # Count only: say how much is left to record without recording it. Given a
        # file name instead of 1, also list the clips already recorded (to copy a cache).
        if os.environ["MANABI_AUDIO_CHECK"] != "1":
            have = sorted(str(path.relative_to(ROOT)) for path, _ in plans.values() if path.exists())
            Path(os.environ["MANABI_AUDIO_CHECK"]).write_text("\n".join(have) + "\n", encoding="utf-8")
        return len(todo)

    if os.environ.get("MANABI_AUDIO_REVERSE"):
        # A second recorder can work from the other end; each skips what the other has done.
        todo.reverse()

    def make(cid):
        path, steps = plans[cid]
        if path.exists():
            return
        pcm = b""
        for step in steps:
            pcm += jtts.silence(step[1]) if step[0] == "pause" else jtts.trim(eng.synth(step[2], step[1]))
        for stale in path.parent.glob(f"{cid}.*.ogg"):
            stale.unlink()
        jtts.encode(pcm, path)

    # The neural model already uses every core for one clip; Open JTalk is single-threaded.
    with ThreadPoolExecutor(1 if eng.name in ("kokoro", "melo") else 3) as pool:
        for i, _ in enumerate(pool.map(make, todo), 1):
            if i % 100 == 0:
                print(f"  {i}/{len(todo)}", flush=True)
    jtts.write_bundle({cid: path.read_bytes() for cid, (path, _) in plans.items()}, AUDIO_OUT)
    print(f"wrote {AUDIO_OUT.relative_to(ROOT)}: {AUDIO_OUT.stat().st_size // 1024} KB")


# --------------------------------------------------------------------------- path

def build_path(lessons):
    """Suggested order through all tracks: hiragana first, then everything interleaved."""
    by = {}
    for l in lessons:
        key = l["track"] if l["track"] != "kana" else ("hira" if "-h-" in l["id"] else "kata")
        by.setdefault(key, []).append(l["id"])
    path = by.pop("hira", []) + by.pop("hangul", [])
    listening = by.pop("listening", []) + by.pop("reading", [])
    cycle = ["vocab", "kata", "vocab", "grammar", "vocab", "kanji", "grammar"]
    queues = {k: list(v) for k, v in by.items()}
    while any(queues.values()):
        for k in cycle:
            if queues.get(k):
                path.append(queues[k].pop(0))
    # Listening needs some vocabulary and grammar first; spread it over the later half.
    start = len(path) // 3
    step = max(1, (len(path) - start) // (len(listening) + 1))
    for i, lid in enumerate(listening):
        path.insert(start + (i + 1) * step + i, lid)
    return path


def read_renames():
    """renames.txt: 'old id -> new id' per line. The app moves saved progress across."""
    path, out = SRC / "renames.txt", {}
    if path.exists():
        for n, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            old, sep, new = (x.strip() for x in line.partition("->"))
            if not sep or not old or not new:
                err(f"renames.txt:{n}: need 'old id -> new id'")
            else:
                out[old] = new
    return out


def show(markup):
    """Markup as plain text for the review sheet: 漢字(かんじ)."""
    return jtts.FURI_RE.sub(r"\1(\2)", markup).replace("[[", "__").replace("]]", "__")


def write_review(pack):
    """Everything a proofreader needs in one Markdown file: every answer is
    shown next to its question, and every reading the build guessed is listed."""
    items, out = pack["items"], [
        f"# Review sheet: {pack['title']} (`{pack['id']}`)", "",
        "Generated by `tools/build.py --review`. Fix mistakes in `courses/`, not here.", ""]
    add = out.append
    by_track = {}
    for l in pack["lessons"]:
        by_track.setdefault(l["track"], []).append(l)
    for l in by_track.get("vocab", []):
        middle = "note" if CFG["language"] != "ja" else "reading"
        add(f"### {l['title']} (`{l['id']}`)\n\n| id | word | {middle} | meaning | type |\n|---|---|---|---|---|")
        for iid in l["items"]:
            w = items[iid]
            if w.get("write"):
                # Alphabetic: no reading; the note column says what the learner is told.
                reading = w.get("note", "").replace("|", "/")
            else:
                reading = "、".join([w["reading"]] + w.get("alt_readings", [])) if w["has_kanji"] else ""
            add(f"| {iid[2:]} | {w['text']} | {reading} | {'; '.join(w['meanings'])} | {w['pos_label']} |")
        add("")
        for iid in l["items"]:
            out.extend(f"- {items[iid]['text']}: {show(ex['ja'])} / {ex['en']}" for ex in items[iid].get("examples", []))
        add("")
    for l in by_track.get("kanji", []):
        add(f"### Kanji: {l['title']} (`{l['id']}`)\n\n| kanji | meanings | on | kun | strokes | words |\n|---|---|---|---|---|---|")
        for iid in l["items"]:
            k = items[iid]
            add(f"| {k['text']} | {', '.join(k['meanings'])} | {' '.join(k['on'])} | {' '.join(k['kun'])} "
                f"| {k['stroke_count']} | {' '.join(items[w]['text'] for w in k['words'])} |")
        add("")
    for l in by_track.get("grammar", []):
        g = items[l["items"][0]]
        add(f"### Grammar: {g['text']} (`{l['id']}`)\n\n{g['summary']}\n\nPattern: {show(g['pattern'])}\n")
        out.extend(f"> {show(para)}\n" for para in g["explanation"])
        out.extend(f"- {show(ex['ja'])} / {ex['en']}" for ex in g["examples"])
        add("")
        for i, d in enumerate(g["drills"], 1):
            add(f"{i}. {show(d['q'])} → **{show(d['a'])}** (not: {', '.join(show(w) for w in d['wrong'])}) / {d['en']}")
        add("")

    def listening(q, title):
        add(f"### Listening: {title} ({q['ltype']})\n")
        if q.get("situation"):
            add(f"Situation: {q['situation']}\n")
        out.extend(f"- {line['who']}: {show(line['ja'])}" for line in q["lines"])
        if q.get("options"):
            out.extend(f"  {n}. {show(o)}" for n, o in enumerate(q["options"], 1))
        else:
            add("  Choices: " + " / ".join(show(c) for c in q["choices"]))
        add(f"\nAnswer: **{show(q['answer'])}**. {q['gist']}\n")

    for l in by_track.get("reading", []):
        add(f"### Reading: {l['title']} (`{l['id']}`)\n")
        for iid in l["items"]:
            r = items[iid]
            add(f"`{iid[2:]}`\n")
            out.extend(f"> {show(line)}" for line in r["passage"])
            add(f"\n{r.get('translation', '(no translation)')}\n")
            for q in r["questions"]:
                add(f"- {show(q['q'])} → **{show(q['a'])}** (not: {', '.join(show(w) for w in q['wrong'])})"
                    + (f" / {q['why']}" if q.get("why") else ""))
            add("")
    for l in by_track.get("listening", []):
        for iid in l["items"]:
            listening(items[iid], f"{l['title']} `{iid}`")
    for sec in (pack.get("exam") or {}).get("sections", []):
        for part in sec["parts"]:
            n = sum(len(st["questions"]) for st in part["sets"])
            add(f"### Exam: {part['title']} (`{part['id']}`, {part['take']} drawn from {n})\n")
            for st in part["sets"]:
                if st.get("context"):
                    out.extend(f"> {show(line)}" for line in st["context"])
                    add("")
                for q in st["questions"]:
                    if q.get("audio"):
                        listening({**q, **q["review"], "ltype": part["id"]}, f"`{q['id']}`")
                    else:
                        wrong = [show(c) for c in q["choices"] if c != q["answer"]]
                        add(f"- {show(q['prompt'])} → **{show(q['answer'])}** (not: {', '.join(wrong)})")
                add("")
    groups = sorted({" = ".join(sorted([items[i]["text"]] + [items[o]["text"] for o in it["not_with"]]))
                     for i, it in items.items() if it.get("not_with")})
    if groups:
        add("### Synonym groups\n\nNever offered as wrong answers for each other.\n")
        out.extend(f"- {g}" for g in groups)
        add("")
    bare = [it["text"] for it in items.values() if it["kind"] == "word" and not it.get("examples")]
    if todo:
        add("### Still to write\n")
        out.extend(f"- {t}" for t in todo)
        if bare:
            add("\nWords without an example sentence: " + "、".join(bare))
        add("")
    if annotate.pairs:
        add("### Readings the build added\n\nCheck each one. Where it is wrong, write the reading in the source as `{漢字|かな}`.\n")
        add("  ".join(f"{k}={v}" for k, v in sorted(annotate.pairs)))
    path = CACHE / "review" / f"{pack['id']}.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"wrote {path.relative_to(ROOT)}")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args:
        sys.exit(__doc__)
    if args[0] == "all":
        # Every course, each after the courses it requires.
        pending = {p.parent.name: json.loads(p.read_text(encoding="utf-8")).get("requires", [])
                for p in COURSES.glob("*/course.json")}
        done = []
        while pending:
            ready = sorted(c for c, req in pending.items() if all(r in done for r in req))
            if not ready:
                sys.exit(f"These courses require each other or something missing: {sorted(pending)}")
            for course in ready:
                subprocess.run([sys.executable, __file__, course, *sys.argv[2:]], check=True)
                done.append(course)
                del pending[course]
        return
    configure(args[0])
    steps = args[1:]
    if "strokes" in steps:
        fetch_strokes()
    strokes = json.loads(STROKES.read_text(encoding="utf-8")) if STROKES.exists() else {}
    items, lessons = {}, []
    if CFG.get("kana"):
        build_kana(items, lessons)
    if CFG.get("hangul"):
        build_hangul(items, lessons)
    if (SRC / "vocab.txt").exists():
        (build_vocab if CFG["language"] == "ja" else build_vocab_alpha)(items, lessons)
    if (SRC / "kanji.txt").exists():
        build_kanji(items, lessons, strokes)
    if (SRC / "grammar.txt").exists():
        build_grammar(items, lessons)
    if (SRC / "synonyms.txt").exists():
        build_synonyms(items)
    if (SRC / "reading.txt").exists():
        build_reading(items, lessons)
    listening = build_listening(items, lessons) if (SRC / "listening.txt").exists() else {}
    exam = build_exam(items, listening)
    renamed = read_renames()

    tracks = {t["id"] for t in CFG["tracks"]}
    seen = set()
    for l in lessons:
        if l["id"] in seen:
            err(f"lesson id {l['id']} is used twice")
        seen.add(l["id"])
        if l["track"] not in tracks:
            err(f"lesson {l['id']} belongs to track {l['track']!r}, which course.json does not list")
        if not l["items"]:
            err(f"lesson {l['id']} has no items")
    for iid, it in items.items():
        if iid in KNOWN_IDS:
            err(f"{iid} is already taught by a course this one requires")
        if it["kind"] == "char" and it.get("script") != "hangul" and len(it["text"]) == 1 and it["text"] not in strokes:
            err(f"no stroke data for kana {it['text']} (run: build.py {CFG['id']} strokes)")
    for old, new in renamed.items():
        if new not in items:
            err(f"renames.txt: {old} -> {new}, but there is no item {new}")
        if old in items:
            err(f"renames.txt: {old} is still an item; a renamed id must be gone")

    if errors:
        print("\n".join(errors))
        sys.exit(f"{len(errors)} problem(s); pack not written")
    annotate.save()
    if "--readings" in sys.argv:
        # Every reading the build added, for proofreading.
        print("  ".join(f"{k}={v}" for (k, v) in sorted(annotate.pairs)))

    pack = {
        "format": 1,
        **{k: CFG[k] for k in ("id", "language", "language_name", "level", "title", "description", "version")},
        "requires": CFG.get("requires", []),
        "credits": CFG.get("credits", []),
        "tracks": [t for t in CFG["tracks"] if any(l["track"] == t["id"] for l in lessons)],
        "lessons": lessons,
        "path": build_path(lessons),
        "items": items,
        "renamed": renamed,
        "exam": exam,
        "strokes": {ch: d for ch, d in strokes.items()
                    if any(ch in it["text"] for it in items.values() if it["kind"] in ("char", "glyph"))},
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(pack, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    kinds = {}
    for it in items.values():
        kinds[it["kind"]] = kinds.get(it["kind"], 0) + 1
    print(f"wrote {OUT.relative_to(ROOT)}: {len(lessons)} lessons, {kinds}, "
          f"{OUT.stat().st_size // 1024} KB")
    if todo:
        print("Still to write before this course is complete:")
        print("\n".join(f"  - {t}" for t in todo))
    CACHE.mkdir(parents=True, exist_ok=True)
    if "--review" in sys.argv:
        write_review(pack)
    if "audio" in steps:
        build_audio()


if __name__ == "__main__":
    main()
