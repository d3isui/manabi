"""Korean speech and pronunciation for the pack build, run inside MeloTTS's own
Python (see tools/korean-voice-samples.sh, which sets it up in
~/.cache/manabi-melo). build.py starts this as a child process and talks to it
one JSON line at a time:

  {"op": "say", "text": "...", "speed": 0.9}  ->  {"wav": "/tmp/....wav"}
  {"op": "g2p", "words": ["국물", ...]}        ->  {"pron": ["궁물", ...]}

MeloTTS prints progress to stdout, so the replies go to the original stdout
and everything else is sent to stderr.
"""
import json
import os
import sys
import tempfile
import warnings

warnings.filterwarnings("ignore")
reply = os.fdopen(os.dup(1), "w", buffering=1)
os.dup2(2, 1)          # anything the libraries print goes to stderr
sys.stdout = sys.stderr

# Both are loaded on first use, so pronunciations work without the voice model.
model = g2p = None
out_dir = tempfile.mkdtemp(prefix="melo-")
reply.write(json.dumps({"ready": True}) + "\n")

for n, line in enumerate(sys.stdin):
    msg = json.loads(line)
    try:
        if msg["op"] == "say":
            if model is None:
                from melo.api import TTS
                model = TTS(language="KR", device="cpu")
            path = os.path.join(out_dir, f"{n}.wav")
            model.tts_to_file(msg["text"], model.hps.data.spk2id["KR"], path, speed=msg.get("speed", 1.0), quiet=True)
            reply.write(json.dumps({"wav": path, "rate": model.hps.data.sampling_rate}) + "\n")
        elif msg["op"] == "g2p":
            if g2p is None:
                from g2pkk import G2p
                g2p = G2p()
            reply.write(json.dumps({"pron": [g2p(w) for w in msg["words"]]}, ensure_ascii=False) + "\n")
    except Exception as e:  # report and keep serving
        reply.write(json.dumps({"error": f"{type(e).__name__}: {e}"}) + "\n")
