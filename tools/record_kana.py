#!/usr/bin/env python3
"""Record the kana with VOICEVOX and keep them in courses/shared/ja/kana-audio/.

Kokoro, which speaks the rest of the Japanese courses, is trained on sentences
and says a lone syllable badly. VOICEVOX takes a syllable as sounds, so each
kana comes out as exactly that sound, and how long the vowel is held is ours
to set. The recordings are kept in the project, one small file per kana, and
tools/build.py bundles them as they are. Nothing here is needed to build a
course: run it only to record the kana again.

Voice: 玄野武宏 (Kurono Takehiro), normal style. Sound made with it must carry
the credit "VOICEVOX:玄野武宏"; it is in courses/ja-n5/course.json.

What it needs (all from github.com/VOICEVOX, each with its own terms to read):
  - the voicevox_core Python wheel (0.17 or later) installed in the Python that runs this
  - VOICEVOX ONNX Runtime: the path of libvoicevox_onnxruntime.so in VOICEVOX_ORT
  - the voice model 4.vvm from the voicevox_vvm repository: its path in VOICEVOX_VVM
  - an Open JTalk dictionary folder in VOICEVOX_DICT
    (default /var/lib/mecab/dic/open-jtalk/naist-jdic)

    python3 tools/record_kana.py            record every kana
    python3 tools/record_kana.py か き      record only these
"""
import io
import json
import os
import struct
import subprocess
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "courses" / "shared" / "ja" / "kana-audio"
STYLE = 11            # 玄野武宏, ノーマル
SPEED = 0.9
VOWEL = 0.2           # seconds; a lone kana is held a little longer than inside a word
# Kana that share a sound with another: the notation only knows the usual spelling.
SAME_SOUND = {"を": "お", "ぢ": "じ", "づ": "ず"}


def to_kata(s):
    return "".join(chr(ord(c) + 0x60) if "ぁ" <= c <= "ゖ" else c for c in s)


def all_kana():
    pack = json.loads((ROOT / "packs" / "ja-n5.json").read_text(encoding="utf-8"))
    return [it["text"] for it in pack["items"].values()
            if it["kind"] == "char" and it["script"] == "hiragana"]


def synthesizer():
    from voicevox_core.blocking import Onnxruntime, OpenJtalk, Synthesizer, VoiceModelFile
    need = {k: os.environ.get(k) for k in ("VOICEVOX_ORT", "VOICEVOX_VVM")}
    if not all(need.values()):
        sys.exit("Set VOICEVOX_ORT and VOICEVOX_VVM. See the top of tools/record_kana.py.")
    dic = os.environ.get("VOICEVOX_DICT", "/var/lib/mecab/dic/open-jtalk/naist-jdic")
    synth = Synthesizer(Onnxruntime.load_once(filename=need["VOICEVOX_ORT"]), OpenJtalk(dic))
    with VoiceModelFile.open(need["VOICEVOX_VVM"]) as model:
        synth.load_voice_model(model)
    return synth


def record(synth, kana):
    """One kana as (samples, rate, sounds). The kana goes in as its sound, with the
    accent mark the notation asks for, so は is "ha" and never the particle "wa"."""
    query = synth.create_audio_query_from_kana(to_kata(SAME_SOUND.get(kana, kana)) + "'", STYLE)
    query.speed_scale = SPEED
    query.pre_phoneme_length, query.post_phoneme_length = 0.05, 0.1
    sounds = []
    for phrase in query.accent_phrases:
        for mora in phrase.moras:
            # A whispered i or u (written I, U) is right inside a word, not for a kana by itself.
            if mora.vowel in ("I", "U"):
                mora.vowel = mora.vowel.lower()
            mora.vowel_length = max(mora.vowel_length, VOWEL)
            sounds.append((mora.consonant or "") + mora.vowel)
    with wave.open(io.BytesIO(synth.synthesis(query, STYLE))) as w:
        assert w.getnchannels() == 1 and w.getsampwidth() == 2
        rate = w.getframerate()
        samples = list(struct.unpack(f"<{w.getnframes()}h", w.readframes(w.getnframes())))
    return samples, rate, "".join(sounds)


def finish(samples, rate):
    """Cut the silence, bring every kana to the same loudness, and leave a short
    quiet lead-in and tail so the start of the sound is never clipped in playback."""
    peak = max(abs(s) for s in samples)
    loud = [i for i, s in enumerate(samples) if abs(s) > peak * 0.01]
    margin = rate * 30 // 1000
    cut = samples[max(0, loud[0] - margin):loud[-1] + margin]
    gain = 0.8 * 32767 / peak
    fade = rate * 10 // 1000
    out = []
    for i, s in enumerate(cut):
        edge = min(1.0, i / fade, (len(cut) - 1 - i) / fade)
        out.append(int(s * gain * edge))
    out = [0] * (rate * 60 // 1000) + out + [0] * (rate * 120 // 1000)
    return struct.pack(f"<{len(out)}h", *out)


def encode(pcm, rate, path):
    # A kana is a fraction of a second, so it can afford a higher bitrate than speech in sentences.
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(rate), "-ac", "1", "-i", "-",
         "-c:a", "libopus", "-b:a", "64k", "-ar", "24000", "-application", "audio", str(path)],
        input=pcm, check=True)


def main():
    wanted = sys.argv[1:] or all_kana()
    synth = synthesizer()
    OUT.mkdir(parents=True, exist_ok=True)
    for kana in wanted:
        samples, rate, sounds = record(synth, kana)
        encode(finish(samples, rate), rate, OUT / f"{kana}.ogg")
        print(kana, sounds)
    print(f"recorded {len(wanted)} kana in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
