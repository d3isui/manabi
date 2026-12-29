#!/usr/bin/env python3
"""Record an audio job written by build.py (MANABI_AUDIO_JOB=...), then pack the
new clips into one tar file to hand back.

The job already holds the exact phonemes for every clip, so this needs only the
Kokoro model (kokoro-onnx, tools/cache/models) and ffmpeg: no Open JTalk, no
Japanese dictionary. Clips that already exist are skipped, so it can be stopped
and started again.

    tools/.venv/bin/python tools/record_job.py tools/cache/audio-job.json
"""
import json
import os
import struct
import subprocess
import sys
import tarfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main():
    job_file = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "tools/cache/audio-job.json")
    job = json.loads(job_file.read_text(encoding="utf-8"))
    if job["engine"] != "kokoro":
        sys.exit(f"this job is for the {job['engine']} engine; record it with tools/build.py instead")
    rate, speed, voices = job["rate"], job["speed"], job["voices"]
    todo = [c for c in job["clips"] if not (ROOT / c["path"]).exists()]
    print(f"{len(job['clips'])} clips in the job, {len(todo)} to record", flush=True)

    if todo:
        import numpy as np
        from kokoro_onnx import Kokoro
        models = ROOT / "tools/cache/models"
        model = Kokoro(os.environ.get("KOKORO_MODEL", str(models / "kokoro-v1.0.onnx")),
                       os.environ.get("KOKORO_VOICES", str(models / "voices-v1.0.bin")))

        def synth(phonemes, voice):
            samples, got = model.create(phonemes, voice=voices.get(voice, voice), speed=speed, is_phonemes=True)
            assert got == rate
            peak = float(np.abs(samples).max()) or 1.0
            return (samples / peak * 0.8 * 32767).astype("<i2").tobytes()

        def trim(pcm, keep_ms=120):
            samples = struct.unpack(f"<{len(pcm) // 2}h", pcm)
            loud = [i for i, s in enumerate(samples) if abs(s) > 300]
            if not loud:
                return pcm
            pad = rate * keep_ms // 1000
            a, b = max(0, loud[0] - pad), min(len(samples), loud[-1] + pad)
            return pcm[a * 2:b * 2]

        start = time.time()
        for i, clip in enumerate(todo, 1):
            pcm = b""
            for step in clip["steps"]:
                if step[0] == "pause":
                    pcm += b"\x00\x00" * (rate * step[1] // 1000)
                else:
                    pcm += trim(synth(step[2], step[1]))
            out = ROOT / clip["path"]
            out.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(rate), "-ac", "1", "-i", "-",
                            "-c:a", "libopus", "-b:a", "24k", "-ar", "24000", "-application", "voip", str(out)],
                           input=pcm, check=True)
            if i % 25 == 0 or i == len(todo):
                left = (time.time() - start) / i * (len(todo) - i)
                print(f"  {i}/{len(todo)}  about {left / 60:.0f} min left", flush=True)

    out = job_file.with_name(job_file.stem + "-recorded.tar")
    with tarfile.open(out, "w") as tar:
        for clip in job["clips"]:
            if (ROOT / clip["path"]).exists():
                tar.add(ROOT / clip["path"], arcname=clip["path"])
    print(f"wrote {out}: {out.stat().st_size // 1024} KB. Tell Claude it's done.")


if __name__ == "__main__":
    main()
