// Typing Hangul on an ordinary keyboard: letters are read as the keys of the
// standard Korean layout (두벌식, "two-set") and built into syllable blocks the
// way a Korean input method does. Text that is already Hangul passes through,
// so a real Korean keyboard works too.

const KEYS: Record<string, string> = {
  q: 'ㅂ', w: 'ㅈ', e: 'ㄷ', r: 'ㄱ', t: 'ㅅ', y: 'ㅛ', u: 'ㅕ', i: 'ㅑ', o: 'ㅐ', p: 'ㅔ',
  a: 'ㅁ', s: 'ㄴ', d: 'ㅇ', f: 'ㄹ', g: 'ㅎ', h: 'ㅗ', j: 'ㅓ', k: 'ㅏ', l: 'ㅣ',
  z: 'ㅋ', x: 'ㅌ', c: 'ㅊ', v: 'ㅍ', b: 'ㅠ', n: 'ㅜ', m: 'ㅡ',
  Q: 'ㅃ', W: 'ㅉ', E: 'ㄸ', R: 'ㄲ', T: 'ㅆ', O: 'ㅒ', P: 'ㅖ',
};

/** The layout, row by row, for showing on screen. */
export const LAYOUT: [string, string][][] = [
  'qwertyuiop', 'asdfghjkl', 'zxcvbnm',
].map((row) => [...row].map((k) => [k, KEYS[k]]));

const INITIAL = [...'ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ'];
const MEDIAL = [...'ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ'];
const FINAL = ['', ...'ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ'];
const VOWEL_PAIRS: Record<string, string> = { ㅗㅏ: 'ㅘ', ㅗㅐ: 'ㅙ', ㅗㅣ: 'ㅚ', ㅜㅓ: 'ㅝ', ㅜㅔ: 'ㅞ', ㅜㅣ: 'ㅟ', ㅡㅣ: 'ㅢ' };
const FINAL_PAIRS: Record<string, string> = {
  ㄱㅅ: 'ㄳ', ㄴㅈ: 'ㄵ', ㄴㅎ: 'ㄶ', ㄹㄱ: 'ㄺ', ㄹㅁ: 'ㄻ', ㄹㅂ: 'ㄼ',
  ㄹㅅ: 'ㄽ', ㄹㅌ: 'ㄾ', ㄹㅍ: 'ㄿ', ㄹㅎ: 'ㅀ', ㅂㅅ: 'ㅄ',
};
const SPLIT: Record<string, string> = Object.fromEntries(
  [...Object.entries(VOWEL_PAIRS), ...Object.entries(FINAL_PAIRS)].map(([pair, one]) => [one, pair]),
);

const isVowel = (j: string) => MEDIAL.includes(j);
const isConsonant = (j: string) => INITIAL.includes(j) || FINAL.includes(j);

/** Keystroke-sized jamo for one character, or null if it isn't Korean or a layout key. */
function keystrokes(ch: string): string[] | null {
  if (KEYS[ch]) return [KEYS[ch]];
  if (KEYS[ch.toLowerCase()]) return [KEYS[ch.toLowerCase()]];
  const code = ch.charCodeAt(0) - 0xac00;
  if (code >= 0 && code < 11172) {
    const l = INITIAL[Math.floor(code / 588)];
    const v = MEDIAL[Math.floor((code % 588) / 28)];
    const t = FINAL[code % 28];
    return [l, ...[...(SPLIT[v] ?? v)], ...(t ? [...(SPLIT[t] ?? t)] : [])];
  }
  if (isVowel(ch) || isConsonant(ch)) return [...(SPLIT[ch] ?? ch)];
  return null;
}

function syllable(l: string, v: string, t: string): string {
  return String.fromCharCode(0xac00 + INITIAL.indexOf(l) * 588 + MEDIAL.indexOf(v) * 28 + FINAL.indexOf(t));
}

/** Build syllable blocks from a run of jamo, as a Korean input method would. */
function compose(jamo: string[]): string {
  let out = '';
  let l = '', v = '', t = '';
  const flush = () => {
    if (l && v) out += syllable(l, v, t);
    else out += l + v + t;
    l = v = t = '';
  };
  for (const j of jamo) {
    if (isVowel(j)) {
      if (l && v && t) {
        // The final consonant moves over to start the next syllable: 한 + ㅏ → 하나.
        const pair = SPLIT[t];
        const moving = pair ? pair[1] : t;
        t = pair ? pair[0] : '';
        flush();
        l = moving;
        v = j;
      } else if (v && VOWEL_PAIRS[v + j]) {
        v = VOWEL_PAIRS[v + j];
      } else if (l && !v) {
        v = j;
      } else {
        flush();
        v = j;
      }
    } else {
      if (l && v && !t && FINAL.includes(j)) {
        t = j;
      } else if (l && v && t && FINAL_PAIRS[t + j]) {
        t = FINAL_PAIRS[t + j];
      } else {
        flush();
        l = j;
      }
    }
  }
  flush();
  return out;
}

/** Turn what was typed into Hangul. Anything that isn't a layout key or Korean is kept. */
export function toHangul(input: string): string {
  let out = '';
  let run: string[] = [];
  for (const ch of input) {
    const k = keystrokes(ch);
    if (k) {
      run.push(...k);
    } else {
      out += compose(run) + ch;
      run = [];
    }
  }
  return out + compose(run);
}
