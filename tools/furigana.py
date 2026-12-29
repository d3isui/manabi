#!/usr/bin/env python3
"""Add furigana to example sentences written without it.

    python3 tools/furigana.py ja-n3            every text file of the course, in place

An author can write a sentence plainly:

    = 会議で新しい[[計画]]を説明した。 | I explained the new plan at the meeting.

and this fills in every reading with Open JTalk, keeping any {漢字|かな} already
written. Then it reports what to check by hand:

  - the marked word's reading differs from the word's own reading column
    (Open JTalk guessed a different word, or the sentence uses another form);
  - readings Open JTalk often gets wrong (何, 方, 後, 上手, 一日 …).

Fix those lines by writing the reading yourself; the tool never touches a
reading that is already marked.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import jtts  # noqa: E402

KANJI = re.compile(r"[\u4e00-\u9fff々]")
MARK = re.compile(r"\[\[(.+?)\]\]")
# Readings worth a second look whatever Open JTalk says.
DOUBTFUL = {"開", "空", "何", "方", "後", "上", "下", "中", "一日", "今日", "明日", "大事", "生", "人気", "色紙", "行", "辛"}


DIGITS = {"一": 1, "二": 2, "三": 3, "四": 4, "五": 5, "六": 6, "七": 7, "八": 8, "九": 9}
UNITS = {"十": 10, "百": 100, "千": 1000}
SMALL = ["", "いち", "に", "さん", "よん", "ご", "ろく", "なな", "はち", "きゅう"]
# Counters whose first sound changes after a number, by how they change.
COUNTERS = {
    "本": ("ほん", "p", "b"), "杯": ("はい", "p", "b"), "匹": ("ひき", "p", "b"), "分": ("ふん", "p", "p"),
    "泊": ("はく", "p", "p"), "発": ("はつ", "p", "p"), "歩": ("ほ", "p", "p"),
    "階": ("かい", "k", "g"), "軒": ("けん", "k", "g"), "回": ("かい", "k", ""), "個": ("こ", "k", ""),
    "か月": ("かげつ", "k", ""), "ヶ月": ("かげつ", "k", ""), "曲": ("きょく", "k", ""), "課": ("か", "k", ""),
    "歳": ("さい", "s", ""), "才": ("さい", "s", ""), "冊": ("さつ", "s", ""), "週間": ("しゅうかん", "s", ""),
    "世紀": ("せいき", "s", ""), "点": ("てん", "t", ""), "頭": ("とう", "t", ""), "通": ("つう", "t", ""),
    "人": ("にん", "", ""), "円": ("えん", "", ""), "時": ("じ", "", ""), "月": ("がつ", "", ""),
    "時間": ("じかん", "", ""), "年": ("ねん", "", ""), "度": ("ど", "", ""), "枚": ("まい", "", ""),
    "番": ("ばん", "", ""), "台": ("だい", "", ""), "階建て": ("かいだて", "k", "g"),
}
HANDAKU = str.maketrans("はひふへほ", "ぱぴぷぺぽ")
DAKU = str.maketrans("はひふへほかきくけこ", "ばびぶべぼがぎぐげご")


def number_words(text):
    """Kana for a number written in kanji, below 100,000,000."""
    total, run, last = [], 0, 0
    def part(n):
        out = ""
        for unit, word in ((1000, "せん"), (100, "ひゃく"), (10, "じゅう")):
            d, n = divmod(n, unit)
            if d:
                special = {(3, 100): "さんびゃく", (6, 100): "ろっぴゃく", (8, 100): "はっぴゃく",
                           (3, 1000): "さんぜん", (8, 1000): "はっせん"}
                out += special.get((d, unit), ("" if d == 1 else SMALL[d]) + word)
        return out + SMALL[n]
    for ch in text:
        if ch in DIGITS:
            last = DIGITS[ch]
        elif ch in UNITS:
            run += (last or 1) * UNITS[ch]
            last = 0
        elif ch == "万":
            total.append(part(run + last) + "まん")
            run = last = 0
        else:
            return None
    return "".join(total) + part(run + last) if (run + last or total) else None


def count_reading(num, counter):
    """Reading of a number and counter, with the usual sound changes."""
    words = number_words(num)
    if words is None:
        return None
    if counter == "":
        return words
    if counter == "人" and num in ("一", "二"):
        return {"一": "ひとり", "二": "ふたり"}[num]
    if counter in ("人", "円", "時") and words.endswith("よん"):
        words = words[:-2] + ("よ" if counter != "円" else "よ")
    if counter == "時" and words.endswith(("なな", "きゅう")):
        words = words[:-2] + "しち" if words.endswith("なな") else words[:-3] + "く"
    if counter == "月" and words.endswith(("よん", "なな", "きゅう")):
        words = words[:-2] + "し" if words.endswith("よん") else (words[:-2] + "しち" if words.endswith("なな") else words[:-3] + "く")
    if counter == "日":
        days = {"二": "ふつか", "三": "みっか", "四": "よっか", "五": "いつか", "六": "むいか", "七": "なのか",
                "八": "ようか", "九": "ここのか", "十": "とおか", "十四": "じゅうよっか", "二十": "はつか",
                "二十四": "にじゅうよっか"}
        return days.get(num, None if num == "一" else words + "にち")
    if counter == "歳" and num == "二十":
        return "はたち"
    base, kind, after_san = COUNTERS[counter]
    tail = words[-3:] if words.endswith("ひゃく") else words[-2:]
    sokuon = {"いち": "いっ", "ろく": "ろっ", "はち": "はっ", "ゅう": "ゅっ", "ゃく": "ゃっ"}
    end = words[-2:]
    if kind and end in sokuon and not (kind in "st" and end == "ろく") and not (kind == "p" and False):
        head = words[:-2] + sokuon[end]
        rest = base[0].translate(HANDAKU) + base[1:] if kind == "p" else base
        return head + rest
    if after_san and words.endswith(("さん", "なん")) or (counter in ("分", "歩") and words.endswith("ん")):
        return words + (base[0].translate(HANDAKU) if after_san == "p" else base[0].translate(DAKU)) + base[1:]
    return words + base


NUMRUN = re.compile(r"((?:\{[一二三四五六七八九十百千万]+\|[^}]*\})+)(\{([^|}]+)\|[^}]*\})?")


def fix_numbers(markup):
    """Join a number's separate readings, and its counter's, into one correct reading."""
    def sub(m):
        parts = jtts.FURI_RE.findall(m.group(1))
        num = "".join(k for k, _ in parts)
        counter = m.group(3) or ""
        if len(parts) == 1 and (counter not in COUNTERS and counter != "日"):
            return m.group(0)  # a lone numeral keeps its reading (二つ, 一緒)
        reading = count_reading(num, counter) if (counter in COUNTERS or counter in ("", "日")) else None
        if reading is None:
            reading = count_reading(num, "") if len(parts) > 1 else None
            return f"{{{num}|{reading}}}{m.group(2) or ''}" if reading else m.group(0)
        return f"{{{num}{counter}|{reading}}}"
    return NUMRUN.sub(sub, markup)



COMPOUND_KA = re.compile(r"\{([\u4e00-\u9fff]{2,})\|([^{}|]+)\}\{家\|いえ\}")
NAN = re.compile(r"\{何\|なに\}(?=(ですか|だと|でも|とか|となく|だか|であれ|と\{言|と[いこ]))")


def fix_common(text):
    """Readings Open JTalk gets wrong word by word: 専門家 is not 専門 + 家 (いえ),
    and 何ですか, 何でも, 何とか start with なん."""
    text = COMPOUND_KA.sub(lambda m: "{" + m.group(1) + "家|" + m.group(2) + "か}", text)
    return NAN.sub("{何|なん}", text)


def fix_all(text):
    return fix_common(fix_numbers(text))

def plain_reading(markup):
    """The kana a marked-up phrase is read as."""
    return jtts.FURI_RE.sub(r"\2", markup)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    src = Path(__file__).resolve().parent.parent / "courses" / sys.argv[1]
    ann = jtts.Annotator(src / "furigana-cache.json")
    report = []
    for name in ("reading.txt", "listening.txt", "exam.txt"):
        # Texts the build would annotate anyway; doing it here also joins number readings.
        path = src / name
        if not path.exists():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        for i, line in enumerate(lines):
            m = re.match(r"^(@ [a-z0-9-]+ \| |@ |\? |! |[MFNin]: |q: |[1-4]: )(.*)$", line)
            if not m or not KANJI.search(jtts.FURI_RE.sub("", m.group(2))) and m.group(2) == fix_all(m.group(2)):
                continue
            lines[i] = m.group(1) + fix_all(ann(m.group(2)))
        path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    for name in ("vocab.txt", "grammar.txt"):
        path = src / name
        if not path.exists():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        word = None
        for i, line in enumerate(lines):
            if name == "vocab.txt" and line and not line.startswith(("#", "=")) and "|" in line:
                parts = line.split("|")
                word = (parts[1], (parts[2] or parts[1]).split("/")[0]) if len(parts) >= 4 else None
                continue
            if name == "grammar.txt" and re.match(r"^(p:|>)", line):
                head, _, rest = line.partition(" ")
                if KANJI.search(jtts.FURI_RE.sub("", rest)):
                    lines[i] = f"{head} {fix_all(ann(rest))}"
                continue
            m = re.match(r"^(=|\?)\s*(.*)$", line)
            if not m:
                continue
            head, rest = m.groups()
            if name == "grammar.txt" and head == "?":
                # question | answer | wrong;wrong;wrong | English: all but the English get readings.
                fields = rest.split(" | ")
                fields[:3] = [fix_all(ann(f)) for f in fields[:3]]
                lines[i] = f"? {' | '.join(fields)}"
                continue
            text, sep, tail = rest.partition(" | ")
            # Only the Japanese text before the first " | " gets furigana.
            bare = jtts.FURI_RE.sub("", text)
            if not KANJI.search(bare):
                # Already annotated: only join split number readings.
                fixed = fix_all(text)
                if fixed != text:
                    lines[i] = f"{head} {fixed}{sep}{tail}"
                continue
            new = fix_all(ann(text))
            lines[i] = f"{head} {new}{sep}{tail}"
            where = f"{name}:{i + 1}"
            if name == "vocab.txt" and word and head == "=":
                mk = MARK.search(new)
                if mk:
                    said = plain_reading(mk.group(1))
                    stem = word[1].rstrip("るうくすつぬむぶぐいだ")[:max(1, len(word[1]) - 2)]
                    if KANJI.search(word[0]) and not jtts.to_hira(said).startswith(jtts.to_hira(stem)):
                        report.append(f"{where}: {word[0]} is {word[1]}, but the sentence reads {said}")
            for kanji, kana in jtts.FURI_RE.findall(new):
                if kanji in DOUBTFUL and f"{{{kanji}|" not in text:
                    report.append(f"{where}: check {kanji} read {kana}")
        path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(report) if report else "Nothing to check.")


if __name__ == "__main__":
    main()
