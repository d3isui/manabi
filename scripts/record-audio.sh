#!/usr/bin/env bash
# Record the clips Claude has left in a job file on this computer.
#   scripts/record-audio.sh                                   (tools/cache/audio-job.json)
#   scripts/record-audio.sh tools/cache/audio-job-ja-n1.json  (another job)
# First run: makes tools/.venv with kokoro-onnx and downloads the Kokoro model
# (about 350 MB). Needs ffmpeg. Safe to stop and run again: finished clips are kept.
# When it says "done", tell Claude; the new clips are in <job>-recorded.tar next to the job.
set -euo pipefail
cd "$(dirname "$0")/.."

job=${1:-tools/cache/audio-job.json}
[ -f "$job" ] || { echo "No $job: nothing to record."; exit 0; }
command -v ffmpeg >/dev/null || { echo "Install ffmpeg first: sudo pacman -S ffmpeg"; exit 1; }

# onnxruntime has wheels for Python 3.10 to 3.13; use one of those if the system's is newer.
py=python3
if ! python3 -c 'import sys; sys.exit(sys.version_info >= (3, 14))'; then
  for v in 3.13 3.12 3.11; do
    if command -v "python$v" >/dev/null; then py="python$v"; break; fi
  done
fi

if ! tools/.venv/bin/python -c 'import kokoro_onnx' 2>/dev/null; then
  echo "Setting up tools/.venv with $py"
  "$py" -m venv tools/.venv
  tools/.venv/bin/python -m pip install --quiet --upgrade pip
  tools/.venv/bin/python -m pip install --quiet "kokoro-onnx>=0.4"
fi

models=tools/cache/models
release=https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0
mkdir -p "$models"
for file in kokoro-v1.0.onnx voices-v1.0.bin; do
  if [ ! -s "$models/$file" ]; then
    echo "Downloading $file"
    curl --fail --location --progress-bar -o "$models/$file.part" "$release/$file"
    mv "$models/$file.part" "$models/$file"
  fi
done

tools/.venv/bin/python tools/record_job.py "$job"
echo done
