#!/usr/bin/env bash
# Set up everything the course tools need beyond plain Python:
#   - a virtual environment in tools/.venv with the speech packages
#   - the Kokoro speech model in tools/cache/models (about 350 MB)
#   - a check for ffmpeg and Open JTalk, with install hints
# Plain builds (python3 tools/build.py <course>) need none of this.
set -euo pipefail
cd "$(dirname "$0")/.."

models=tools/cache/models
release=https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0

if [ ! -x tools/.venv/bin/python ]; then
  echo "Creating tools/.venv"
  python3 -m venv tools/.venv
fi
tools/.venv/bin/python -m pip install --quiet --upgrade pip
tools/.venv/bin/python -m pip install --quiet -r tools/requirements.txt

mkdir -p "$models"
for file in kokoro-v1.0.onnx voices-v1.0.bin; do
  if [ ! -s "$models/$file" ]; then
    echo "Downloading $file"
    curl --fail --location --progress-bar -o "$models/$file.part" "$release/$file"
    mv "$models/$file.part" "$models/$file"
  fi
done

missing=0
if ! command -v ffmpeg >/dev/null; then
  echo "Missing: ffmpeg            Arch: sudo pacman -S ffmpeg      Debian/Ubuntu: sudo apt install ffmpeg"
  missing=1
fi
if ! command -v open_jtalk >/dev/null; then
  echo "Missing: Open JTalk (adds furigana to new listening and exam lines)"
  echo "  Arch (AUR):     open-jtalk, plus a naist-jdic dictionary and any HTS voice"
  echo "  Debian/Ubuntu:  sudo apt install open-jtalk open-jtalk-mecab-naist-jdic hts-voice-nitech-jp-atr503-m001"
  echo "  If they are installed somewhere unusual, set OPEN_JTALK_DIC and OPEN_JTALK_VOICE."
  missing=1
fi

echo
echo "Record a course's audio with:"
echo "  tools/.venv/bin/python tools/build.py ja-n5 audio"
[ "$missing" = 0 ] || echo "Install what is listed as missing first."
