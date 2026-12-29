#!/usr/bin/env bash
# Records a few Korean sentences with MeloTTS so you can judge the voice before
# Korean is built on it. Run from anywhere: tools/korean-voice-samples.sh
#
# It sets up its own Python 3.10 in ~/.cache/manabi-melo (MeloTTS needs older
# libraries than Arch's Python), downloads about 3 GB the first time (PyTorch,
# the Korean model and a Korean BERT model from Hugging Face), and writes WAV
# files to voice-samples/ko/ in this project. Nothing else on the system changes.
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
WORK="${XDG_CACHE_HOME:-$HOME/.cache}/manabi-melo"
OUT="$HERE/voice-samples/ko"

if ! command -v uv >/dev/null; then
    echo "This needs uv (a Python installer). On CachyOS: sudo pacman -S uv" >&2
    exit 1
fi

mkdir -p "$WORK" "$OUT"
cd "$WORK"
if [ ! -x .venv/bin/python ]; then
    echo "Setting up Python 3.10 and MeloTTS (first run only, a few minutes)…"
    uv python install 3.10
    uv venv -p 3.10 .venv
    uv pip install -p .venv/bin/python torch==2.3.1 torchaudio==2.3.1 --index-url https://download.pytorch.org/whl/cpu
    [ -d MeloTTS ] || git clone --depth 1 https://github.com/myshell-ai/MeloTTS.git
    grep -v -E '^(gradio|tensorboard.*|torch|torchaudio)$' MeloTTS/requirements.txt > req.txt
    uv pip install -p .venv/bin/python -r req.txt "setuptools<70" "numpy<2"
    uv pip install -p .venv/bin/python --no-deps -e MeloTTS
    # MeloTTS loads its Japanese module even for Korean; point it at the small
    # Japanese dictionary that came with it instead of a 500 MB download.
    SP=$(.venv/bin/python -c 'import site; print(site.getsitepackages()[0])')
    rm -rf "$SP/unidic/dicdir" && ln -s ../unidic_lite/dicdir "$SP/unidic/dicdir"
fi
# Korean pronunciation rules (g2pkk) need MeCab with its Korean dictionary.
# Checked on every run so an older setup gets it too.
.venv/bin/python -c 'import mecab' 2>/dev/null || uv pip install -p .venv/bin/python python-mecab-ko

echo "Recording samples…"
.venv/bin/python - "$OUT" <<'EOF'
import sys, warnings
warnings.filterwarnings("ignore")
from melo.api import TTS

out = sys.argv[1]
model = TTS(language="KR", device="cpu")
speaker = model.hps.data.spk2id["KR"]
print("Korean voices in this model:", list(model.hps.data.spk2id.keys()))

lines = {
    "01-greeting": "안녕하세요. 만나서 반갑습니다. 저는 제임스예요.",
    "02-words": "학교. 사과. 친구. 비빔밥. 지하철. 감사합니다.",
    "03-sound-changes": "한국어를 공부해요. 같이 먹어요. 국물이 맛있어요.",
    "04-question": "이거 얼마예요? 화장실이 어디에 있어요?",
    "05-numbers-time": "지금 세 시 삼십 분이에요. 커피 두 잔 주세요.",
    "06-longer": "어제는 친구하고 명동에 가서 쇼핑을 하고 떡볶이를 먹었어요. 정말 재미있었어요.",
    "07-polite-formal": "다음 역은 서울역입니다. 내리실 문은 오른쪽입니다.",
}
for name, text in lines.items():
    for speed in (0.9, 1.0):
        path = f"{out}/{name}-speed{speed}.wav"
        model.tts_to_file(text, speaker, path, speed=speed, quiet=True)
        print("wrote", path)
EOF

cat > "$OUT/README.txt" <<'EOF'
What each sample tests:
01 greeting        Everyday polite speech.
02 words           Single words, as on word cards.
03 sound changes   Spelling vs. sound: 공부해요, 같이 (gachi), 먹어요 (meogeoyo), 국물 (gungmul).
04 question        Rising intonation on questions.
05 numbers/time    Native and Sino-Korean numbers: 세 시 (3 o'clock), 삼십 분 (30 min), 두 잔 (two cups).
06 longer          A whole past-tense sentence, as in listening practice.
07 formal          The announcement style (-ㅂ니다) used in the subway and the exam.
Each line is recorded at speed 0.9 (what the app uses for learners) and 1.0.
EOF
echo
echo "Done. Listen in: $OUT"
