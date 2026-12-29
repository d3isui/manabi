"""Text analysis and speech for the pack build (Japanese, and Spanish through espeak-ng).

Two jobs:
  Annotator    adds furigana markup ({漢字|かんじ}) to plain Japanese text
  speak()      says marked-up text, checking that every kanji is read as marked

Furigana comes from Open JTalk's dictionary: the `open_jtalk` command with
naist-jdic and any HTS voice (Debian/Ubuntu: open-jtalk open-jtalk-mecab-naist-jdic
hts-voice-nitech-jp-atr503-m001; Arch: open-jtalk from the AUR).

Speech comes from one of two engines, chosen with MANABI_TTS:
  kokoro     (default) the Kokoro-82M neural model, Apache-2.0. Needs
             `pip install kokoro-onnx "misaki[ja]"` and two files from
             https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.0
             (kokoro-v1.0.onnx, voices-v1.0.bin) in tools/cache/models/, or wherever
             KOKORO_MODEL and KOKORO_VOICES point.
  openjtalk  the classic HTS voice. Robotic, but needs nothing beyond the above.

Both need ffmpeg. Results are cached, so people who only edit other parts of
the course never need any of this.
"""
import io
import json
import os
import re
import shutil
import struct
import subprocess
import tempfile
import wave
from pathlib import Path

DIC_CANDIDATES = [
    os.environ.get("OPEN_JTALK_DIC", ""),
    "/var/lib/mecab/dic/open-jtalk/naist-jdic",
    "/usr/share/open-jtalk/dic",
    "/usr/share/open_jtalk/dic",
]
VOICE_CANDIDATES = [
    os.environ.get("OPEN_JTALK_VOICE", ""),
    "/usr/share/hts-voice/nitech-jp-atr503-m001/nitech_jp_atr503_m001.htsvoice",
    "/usr/share/open-jtalk/voices/nitech_jp_atr503_m001.htsvoice",
]
# Open JTalk has one recorded voice, shifted in pitch (half-tones) to tell speakers apart.
VOICES = {"M": ["-fm", "-1"], "F": ["-fm", "5"], "N": ["-fm", "2"]}
RATE = "0.9"

# Readings the dictionary gets wrong for this course's level.
OVERRIDE = {"日本": "にほん", "日本語": "にほんご", "日本人": "にほんじん", "私": "わたし", "家": "いえ"}

KANJI = r"一-龯々"
JA_RUN = re.compile(rf"[ぁ-ゖァ-ヺー{KANJI}、。？！]+")
HAS_KANJI = re.compile(rf"[{KANJI}]")
FURI_RE = re.compile(r"\{([^{}|]+)\|([^{}|]+)\}")


def available():
    return bool(shutil.which("open_jtalk") and _first(DIC_CANDIDATES) and _first(VOICE_CANDIDATES))


def _first(paths):
    return next((p for p in paths if p and Path(p).exists()), None)


def to_hira(s):
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in s)


def to_kata(s):
    return "".join(chr(ord(c) + 0x60) if "ぁ" <= c <= "ゖ" else c for c in s)


def kana_only(s):
    return "".join(c for c in to_hira(s) if "ぁ" <= c <= "ゖ" or c == "ー")


_VOWEL = {}
for _v, _row in zip("aiueo", ["あかさたなはまやらわがざだばぱぁゃ", "いきしちにひみりぎじぢびぴぃ",
                             "うくすつぬふむゆるぐずづぶぷぅゅ", "えけせてねへめれげぜでべぺぇ",
                             "おこそとのほもよろをごぞどぼぽぉょ"]):
    _VOWEL.update({c: _v for c in _row})
_AS_KANA = dict(zip("aiueo", "あいうえお"))


def sound_key(s):
    """Kana with long vowels written one way, so おう, おお and おー compare equal."""
    out, prev = "", ""
    for c in kana_only(s):
        if c == "ー" and prev:
            c = _AS_KANA[prev]
        elif c == "う" and prev == "o":
            c = "お"
        out += c
        prev = _VOWEL.get(c, prev if c in "っん" else "")
    return out


def run(text, voice="M", want_wav=False):
    """Run Open JTalk. Returns (morphemes, wav bytes or None).
    A morpheme is (surface, part of speech, reading in katakana, pronunciation)."""
    with tempfile.TemporaryDirectory() as tmp:
        wav, trace = Path(tmp, "o.wav"), Path(tmp, "o.txt")
        cmd = ["open_jtalk", "-x", _first(DIC_CANDIDATES), "-m", _first(VOICE_CANDIDATES),
               "-r", RATE, *VOICES[voice], "-ot", str(trace),
               "-ow", str(wav) if want_wav else os.devnull]
        subprocess.run(cmd, input=text.encode("utf-8"), check=True, capture_output=True)
        morphs = []
        lines = trace.read_text(encoding="utf-8", errors="replace").splitlines()
        if "[Text analysis result]" in lines:
            for line in lines[lines.index("[Text analysis result]") + 1:]:
                if line.startswith("[") or not line.strip():
                    break
                f = line.split(",")
                if len(f) < 13:
                    continue
                surface = ",".join(f[:len(f) - 12])
                morphs.append((surface, f[-12], f[-5], f[-4].replace("’", "")))
        return morphs, (wav.read_bytes() if want_wav else None)


def _furi(surface, reading):
    """Markup for one word: kana in the surface is matched off, kanji get the rest."""
    if not HAS_KANJI.search(surface):
        return surface
    reading = to_hira(reading)
    parts = re.findall(rf"[{KANJI}]+|[^{KANJI}]+", surface)
    pattern = "".join("(.+?)" if HAS_KANJI.match(p) else re.escape(to_hira(p)) for p in parts)
    m = re.fullmatch(pattern, reading)
    if not m:
        return "{%s|%s}" % (surface, reading)
    groups = iter(m.groups())
    return "".join("{%s|%s}" % (p, next(groups)) if HAS_KANJI.match(p) else p for p in parts)


class Annotator:
    """Adds furigana to plain text. Explicit {漢字|かな} in the input is kept."""

    def __init__(self, cache_path):
        self.path = Path(cache_path)
        self.cache = json.loads(self.path.read_text(encoding="utf-8")) if self.path.exists() else {}
        self.used = {}
        self.pairs = {}

    def _run(self, text):
        if text not in self.cache:
            if not available():
                raise SystemExit(
                    f"No cached reading for {text!r} and Open JTalk is not installed.\n"
                    "Install it (see tools/jtts.py) or write the reading yourself as {漢字|かな}.")
            out = ""
            for surface, pos, reading, _ in run(text)[0]:
                reading = OVERRIDE.get(surface, reading)
                out += surface if pos == "記号" else _furi(surface, reading)
            self.cache[text] = out
        self.used[text] = self.cache[text]
        for kanji, kana in FURI_RE.findall(self.cache[text]):
            self.pairs[(kanji, kana)] = self.pairs.get((kanji, kana), 0) + 1
        return self.cache[text]

    def __call__(self, text):
        # Leave explicit markup alone; annotate the Japanese runs in between.
        out, last = "", 0
        for m in FURI_RE.finditer(text):
            out += self._plain(text[last:m.start()]) + m.group(0)
            last = m.end()
        return out + self._plain(text[last:])

    def _plain(self, text):
        return JA_RUN.sub(lambda m: self._run(m.group(0)) if HAS_KANJI.search(m.group(0)) else m.group(0), text)

    def save(self):
        # Only keep what this build used, so the cache does not collect dead entries.
        self.path.write_text(
            json.dumps(dict(sorted(self.used.items())), ensure_ascii=False, indent=0), encoding="utf-8")


class OpenJTalk:
    """The HTS voice that ships with Open JTalk."""
    name, rate, question = "openjtalk", 48000, "。"

    def plan(self, spoken, respelled):
        """Decide what to send for this line when the runs in `respelled` are
        written out in kana. Returns (how it will be read, what to synthesise)."""
        i = -1

        def sub(m):
            nonlocal i
            i += 1
            return m.group(2) if i in respelled else m.group(1)
        text = FURI_RE.sub(sub, spoken)
        return "".join(r for _, pos, r, _ in run(text)[0] if pos != "記号"), text

    def synth(self, text, voice):
        return _frames(run(text, voice, want_wav=True)[1])

    def kana(self, char):
        text = to_kata(char)     # katakana stops は being read as the particle "wa"
        return text, "".join(p for _, _, _, p in run(text)[0]), text


class Kokoro:
    """Kokoro-82M through onnxruntime, with misaki's Japanese front end."""
    name, rate, question = "kokoro", 24000, "？"
    voices = {"M": "jm_kumo", "F": "jf_alpha", "N": "jf_gongitsune"}
    speed = 0.9

    def __init__(self):
        from kokoro_onnx import Kokoro as Model
        from misaki import ja
        root = Path(__file__).resolve().parent / "cache" / "models"
        model = os.environ.get("KOKORO_MODEL", str(root / "kokoro-v1.0.onnx"))
        voices = os.environ.get("KOKORO_VOICES", str(root / "voices-v1.0.bin"))
        for f in (model, voices):
            if not Path(f).exists():
                raise SystemExit(f"Kokoro model file missing: {f}\nSee the top of tools/jtts.py.")
        self.model = Model(model, voices)
        self.ja = ja
        self.g2p = ja.JAG2P()

    def _phonemes(self, kana):
        """Phonemes for a word given in kana, straight from the sound table.
        A long o is marked so that it stays long."""
        hira = re.sub(r"([おこそとのほもよろごぞどぼぽょ])う", r"\1ー", to_hira(kana))
        return self.g2p._romaji_word(self.ja.Word(to_kata(kana), hira, 6))

    def plan(self, spoken, respelled):
        # A respelled word goes in as a made-up Latin name. The front end keeps
        # such a name whole and looks it up in its exceptions, where we put the
        # exact sounds; the words around it are analysed as usual.
        names, i = {}, -1

        def sub(m):
            nonlocal i
            i += 1
            if i not in respelled:
                return m.group(1)
            name = "QX" + chr(65 + len(names) // 26) + chr(65 + len(names) % 26)
            names[name] = m.group(2)
            return f" {name} "      # spaces keep two names in a row from running together
        text = FURI_RE.sub(sub, spoken)
        self.g2p.exceptions = {n: self._phonemes(k) for n, k in names.items()}
        reading = ""
        for w in self.g2p.tagger(self.g2p._normalize_text(text)):
            reading += names.get(w.surface) or w.feature.kana or w.surface
        phonemes = self.g2p(text)
        if "QX" in phonemes:
            raise SystemExit(f"internal error: a respelled word was not resolved in {spoken!r}")
        return reading, phonemes

    def synth(self, phonemes, voice):
        # `voice` is a speaker code (F, M, N) or, for the Spanish narrator, a voice name.
        import numpy as np
        speed, fade = self.speed, False
        if phonemes.startswith("kana:"):          # a single kana take: "kana:<speed>:<phonemes>"
            _, speed, phonemes = phonemes.split(":", 2)
            speed, fade = float(speed), True
        samples, rate = self.model.create(phonemes, voice=self.voices.get(voice, voice),
                                          speed=speed, is_phonemes=True)
        assert rate == self.rate
        if fade:
            # A take with no closing stop can end mid-vowel; ease it out.
            n = min(len(samples), rate * 40 // 1000)
            samples = samples.copy()
            samples[-n:] *= np.linspace(1.0, 0.0, n)
        peak = float(np.abs(samples).max()) or 1.0
        return (samples / peak * 0.8 * 32767).astype("<i2").tobytes()   # even loudness across voices

    # Kokoro is trained on sentences, and a lone syllable is outside what it
    # knows: in the plain "ki." take it often says a vowel before the consonant
    # (き came out as "a-hi-e") or drops the puff of air that tells k from g.
    # Each kana below was checked for that, and these are the takes that came
    # out clean: the format of the input (with or without a closing stop or
    # "!") and the speed. Every other kana uses "{}." at the normal speed.
    KANA_TAKES = {
        "き": ("{}", 0.9), "く": ("{}", 0.9), "け": ("{}", 0.9), "た": ("{}", 0.9),
        "ち": ("{}", 0.8), "て": ("{}", 0.9), "と": ("{}", 0.9), "ひ": ("{}!", 0.9),
        "ふ": ("{}!", 0.9), "じ": ("{}!", 0.9), "ぜ": ("{}", 0.9), "ぞ": ("{}", 0.9),
        "だ": ("{}", 0.9), "ぢ": ("{}!", 0.9), "ど": ("{}", 0.9), "ぱ": ("{}", 0.9),
        "ぴ": ("{}", 0.9), "ぷ": ("{}", 0.9), "ぺ": ("{}", 0.9), "ぽ": ("{}", 0.9),
        "きゃ": ("{}", 0.9), "きょ": ("{}", 0.9), "ちゃ": ("{}", 0.9), "ちょ": ("{}", 0.9),
        "にゅ": ("{}", 0.9), "じょ": ("{}", 0.9), "ぴゃ": ("{}.", 1.0), "ぴゅ": ("{}.", 0.8),
        "ぴょ": ("{}", 0.9),
    }

    def kana(self, char):
        # One syllable never goes through the word analyser, which would try to
        # make a word of it. The full stop gives it the falling tone of a finished word.
        form, speed = self.KANA_TAKES.get(to_hira(char), ("{}.", self.speed))
        return char, char, f"kana:{speed}:" + form.format(self._phonemes(char))


class KokoroSpanish(Kokoro):
    """Kokoro-82M for Spanish. espeak-ng turns the text into phonemes; its
    Latin American voice (es-419) gives seseo (cielo = "sielo") and yeísmo
    (calle = "caye"), as spoken in Mexico."""
    voices = {"M": "em_alex", "F": "ef_dora", "N": "ef_dora"}
    # The narrator of listening questions is a third voice, so the woman in a
    # conversation never sounds like the person asking the question. It is kept
    # out of `voices` because that dict is part of every cached clip's name, and
    # changing it would re-record the whole course; steps name it directly.
    narrator = "em_santa"
    dialect = "es-419"
    question = "?"

    def __init__(self):
        from kokoro_onnx import Kokoro as Model
        root = Path(__file__).resolve().parent / "cache" / "models"
        model = os.environ.get("KOKORO_MODEL", str(root / "kokoro-v1.0.onnx"))
        voices = os.environ.get("KOKORO_VOICES", str(root / "voices-v1.0.bin"))
        for f in (model, voices):
            if not Path(f).exists():
                raise SystemExit(f"Kokoro model file missing: {f}\nSee the top of tools/jtts.py.")
        self.model = Model(model, voices)

    def phonemes(self, text):
        return self.model.tokenizer.phonemize(text, self.dialect)


class KoreanMelo:
    """MeloTTS for Korean, which Kokoro doesn't speak. It needs older Python
    libraries than the rest of the build, so it runs in its own environment
    (tools/korean-voice-samples.sh sets that up in ~/.cache/manabi-melo) and
    tools/melo_server.py answers over a pipe. One voice only, a woman's: all
    speaker codes map to it. It also gives Korean pronunciations (g2pkk)."""
    name, rate, question = "melo", 44100, "?"
    voices = {"F": "KR", "M": "KR", "N": "KR"}
    speed = 0.9

    def __init__(self):
        import subprocess
        python = os.environ.get("MELO_PYTHON",
                                str(Path.home() / ".cache" / "manabi-melo" / ".venv" / "bin" / "python"))
        if not Path(python).exists():
            raise SystemExit(f"MeloTTS's Python not found at {python}.\n"
                             "Run tools/korean-voice-samples.sh once to set it up, or set MELO_PYTHON.")
        server = Path(__file__).resolve().parent / "melo_server.py"
        self.proc = subprocess.Popen([python, str(server)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     text=True, encoding="utf-8")
        self._read()          # {"ready": true}

    def _read(self):
        line = self.proc.stdout.readline()
        if not line:
            raise SystemExit("MeloTTS stopped; its messages are above.")
        msg = json.loads(line)
        if "error" in msg:
            raise SystemExit(f"MeloTTS: {msg['error']}")
        return msg

    def _ask(self, msg):
        self.proc.stdin.write(json.dumps(msg, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()
        return self._read()

    def phonemes(self, text):
        return text          # MeloTTS reads Hangul itself

    def synth(self, text, voice):
        import numpy as np
        got = self._ask({"op": "say", "text": text, "speed": self.speed})
        if got["rate"] != self.rate:
            raise SystemExit(f"MeloTTS speaks at {got['rate']} Hz, expected {self.rate}")
        path = got["wav"]
        with wave.open(path) as w:
            assert w.getframerate() == self.rate and w.getnchannels() == 1
            samples = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype("float32")
        os.unlink(path)
        peak = float(np.abs(samples).max()) or 1.0
        return (samples / peak * 0.8 * 32767).astype("<i2").tobytes()

    def pronounce(self, words):
        return self._ask({"op": "g2p", "words": list(words)})["pron"]


# The language being built; set by build.py. Spanish always uses Kokoro.
LANG = "ja"
_engines = {}


def engine():
    if LANG not in _engines:
        if LANG == "es":
            _engines[LANG] = KokoroSpanish()
        elif LANG == "ko":
            _engines[LANG] = KoreanMelo()
        else:
            _engines[LANG] = OpenJTalk() if os.environ.get("MANABI_TTS", "kokoro") == "openjtalk" else Kokoro()
    return _engines[LANG]


def plan_plain(text):
    """For languages spelled as they are said: the phonemes, and no reading to check."""
    spoken = re.sub(r"\[\[|\]\]", "", text).strip()
    return engine().phonemes(spoken), ""


def plan(markup):
    """Work out how to say marked-up text so that it is read as marked.
    Returns (what to synthesise, note). Words the engine would misread are
    respelled, one at a time, until the reading matches the furigana."""
    eng = engine()
    spoken = re.sub(r"[「」（）\s]|\[\[|\]\]", "", markup).replace("？", eng.question)
    runs = FURI_RE.findall(spoken)
    expect = sound_key(FURI_RE.sub(lambda m: m.group(2), spoken))
    fixed = set()
    reading, out = eng.plan(spoken, fixed)
    while sound_key(reading) != expect:
        # Respell the one word that brings the reading closest to the furigana.
        # (Just "changes the reading" is not enough: respelling a correct word
        # can change how its neighbour is read.)
        best = None
        for i in range(len(runs)):
            if i not in fixed:
                r2, _ = eng.plan(spoken, fixed | {i})
                gap = _distance(sound_key(r2), expect)
                if best is None or gap < best[0]:
                    best = (gap, i)
        if best is None or best[0] >= _distance(sound_key(reading), expect):
            eng.plan(spoken, fixed)
            return out, f"reading mismatch: wanted {expect}, got {sound_key(reading)}"
        fixed.add(best[1])
        reading, out = eng.plan(spoken, fixed)
    note = "respelled: " + " ".join(f"{runs[i][0]}={runs[i][1]}" for i in sorted(fixed)) if fixed else ""
    return out, note


def _distance(a, b):
    """Edit distance between two short strings."""
    row = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, cb in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (ca != cb))
    return row[-1]


def plan_kana(char):
    """A single kana, by its name. Returns (what to synthesise, note)."""
    text, got, out = engine().kana(char)
    return out, ("" if sound_key(got) == sound_key(text) else f"kana {char} pronounced {got}")


def _frames(wav_bytes):
    with wave.open(io.BytesIO(wav_bytes)) as w:
        assert w.getframerate() == 48000 and w.getnchannels() == 1 and w.getsampwidth() == 2
        return w.readframes(w.getnframes())


def silence(ms):
    return b"\x00\x00" * (engine().rate * ms // 1000)


def trim(pcm, keep_ms=120):
    """Cut the engine's long lead-in and tail down to a short breath."""
    samples = struct.unpack(f"<{len(pcm) // 2}h", pcm)
    loud = [i for i, s in enumerate(samples) if abs(s) > 300]
    if not loud:
        return pcm
    pad = engine().rate * keep_ms // 1000
    a, b = max(0, loud[0] - pad), min(len(samples), loud[-1] + pad)
    return pcm[a * 2:b * 2]


def encode(pcm, out_path):
    """Raw mono PCM at the engine's rate to a small Ogg Opus file."""
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(engine().rate), "-ac", "1", "-i", "-",
         "-c:a", "libopus", "-b:a", "24k", "-ar", "24000", "-application", "voip", str(out_path)],
        input=pcm, check=True)


MAGIC = b"MNBAUD1\n"


def write_bundle(clips, out_path, mime="audio/ogg"):
    """Bundle layout: magic, u32 index length, JSON index {mime, clips: {id: [offset, length]}}, data."""
    index, blob = {}, bytearray()
    for cid, data in sorted(clips.items()):
        index[cid] = [len(blob), len(data)]
        blob += data
    head = json.dumps({"mime": mime, "clips": index}, separators=(",", ":")).encode("utf-8")
    Path(out_path).write_bytes(MAGIC + struct.pack("<I", len(head)) + head + bytes(blob))
