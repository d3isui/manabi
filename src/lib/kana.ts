// Romaji to kana, so readings can be typed without setting up a Japanese IME.

const TABLE: Record<string, string> = {};
const PAIRS =
  'a あ,i い,u う,e え,o お,ka か,ki き,ku く,ke け,ko こ,sa さ,shi し,si し,su す,se せ,so そ,' +
  'ta た,chi ち,ti ち,tsu つ,tu つ,te て,to と,na な,ni に,nu ぬ,ne ね,no の,ha は,hi ひ,fu ふ,hu ふ,' +
  'he へ,ho ほ,ma ま,mi み,mu む,me め,mo も,ya や,yu ゆ,yo よ,ra ら,ri り,ru る,re れ,ro ろ,wa わ,wo を,' +
  'ga が,gi ぎ,gu ぐ,ge げ,go ご,za ざ,ji じ,zi じ,zu ず,ze ぜ,zo ぞ,da だ,di ぢ,du づ,de で,do ど,' +
  'ba ば,bi び,bu ぶ,be べ,bo ぼ,pa ぱ,pi ぴ,pu ぷ,pe ぺ,po ぽ,' +
  'kya きゃ,kyu きゅ,kyo きょ,sha しゃ,shu しゅ,sho しょ,sya しゃ,syu しゅ,syo しょ,' +
  'cha ちゃ,chu ちゅ,cho ちょ,tya ちゃ,tyu ちゅ,tyo ちょ,nya にゃ,nyu にゅ,nyo にょ,' +
  'hya ひゃ,hyu ひゅ,hyo ひょ,mya みゃ,myu みゅ,myo みょ,rya りゃ,ryu りゅ,ryo りょ,' +
  'gya ぎゃ,gyu ぎゅ,gyo ぎょ,ja じゃ,ju じゅ,jo じょ,jya じゃ,jyu じゅ,jyo じょ,zya じゃ,zyu じゅ,zyo じょ,' +
  'bya びゃ,byu びゅ,byo びょ,pya ぴゃ,pyu ぴゅ,pyo ぴょ,dya ぢゃ,dyu ぢゅ,dyo ぢょ,' +
  '- ー,xtu っ,ltu っ,xya ゃ,xyu ゅ,xyo ょ';
for (const pair of PAIRS.split(',')) {
  const [r, k] = pair.split(' ');
  TABLE[r] = k;
}

const VOWEL = /[aiueo]/;
const DOUBLING = /[bcdfghjkmpqrstvwxyz]/;

/**
 * Convert romaji to hiragana. While the user is still typing (`final` false)
 * anything that could still grow into a syllable is left as typed; on submit
 * (`final` true) a trailing "n" becomes ん.
 *
 *   konnichiwa -> こんにちわ    kitte -> きって    hon'ya -> ほんや
 */
export function toKana(input: string, final = false): string {
  const s = input.toLowerCase();
  let out = '';
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    const next = s[i + 1];
    if (!/[a-z'-]/.test(c)) {
      out += c;
      i += 1;
      continue;
    }
    if (c === 'n') {
      if (next === undefined) {
        out += final ? 'ん' : 'n';
        i += 1;
        continue;
      }
      if (next === "'") {
        out += 'ん';
        i += 2;
        continue;
      }
      if (next === 'n') {
        // "nn": ん, unless a vowel follows ("onna" is おんな, not おんあ).
        const after = s[i + 2];
        if (after === undefined && !final) {
          out += 'nn';
          i += 2;
        } else if (after !== undefined && (VOWEL.test(after) || after === 'y')) {
          out += 'ん';
          i += 1;
        } else {
          out += 'ん';
          i += 2;
        }
        continue;
      }
      if (!VOWEL.test(next) && next !== 'y') {
        out += 'ん';
        i += 1;
        continue;
      }
    } else if (next !== undefined && DOUBLING.test(c) && (c === next || (c === 't' && s.startsWith('ch', i + 1)))) {
      out += 'っ';
      i += 1;
      continue;
    }
    let matched = false;
    for (const len of [3, 2, 1]) {
      const kana = TABLE[s.slice(i, i + len)];
      if (kana) {
        out += kana;
        i += len;
        matched = true;
        break;
      }
    }
    if (!matched) {
      out += c === "'" ? '' : c;
      i += 1;
    }
  }
  return out;
}

export function toHiragana(s: string): string {
  return s.replace(/[\u30a1-\u30f6]/g, (ch) => String.fromCharCode(ch.charCodeAt(0) - 0x60));
}

/** Make two kana strings comparable: no spaces or counter marks, hiragana only. */
export function normalizeKana(s: string): string {
  return toHiragana(s.replace(/[\s～〜]/g, ''));
}

// Typing "kinyoubi" for きんようび gives きにょうび, because "nyo" is a syllable of
// its own. Fold ん + vowel/y onto the な row so that slip is not marked wrong.
const N_FOLD: [RegExp, string][] = [
  [/んや/g, 'にゃ'], [/んゆ/g, 'にゅ'], [/んよ/g, 'にょ'],
  [/んあ/g, 'な'], [/んい/g, 'に'], [/んう/g, 'ぬ'], [/んえ/g, 'ね'], [/んお/g, 'の'],
];
const fold = (s: string) => N_FOLD.reduce((acc, [re, to]) => acc.replace(re, to), s);

/** The accepted answer the input matches, or null. */
export function matchReading(input: string, answers: string[]): string | null {
  const typed = normalizeKana(toKana(input.trim(), true));
  if (typed === '') return null;
  return (
    answers.find((a) => normalizeKana(a) === typed) ??
    answers.find((a) => fold(normalizeKana(a)) === fold(typed)) ??
    null
  );
}

export function checkReading(input: string, answers: string[]): boolean {
  return matchReading(input, answers) !== null;
}

export function checkRomaji(input: string, answers: string[]): boolean {
  const typed = input.trim().toLowerCase();
  return typed !== '' && answers.includes(typed);
}
