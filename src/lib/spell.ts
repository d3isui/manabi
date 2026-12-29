// Checking a word typed in an alphabetic language (Spanish so far). Case,
// punctuation and spacing never matter. A missing accent or ñ still counts,
// with a reminder, because accent keys are awkward on many keyboards. A noun
// without its article, or with the wrong one, does not count: the article is
// how the word's gender is learned.

export interface Check {
  ok: boolean;
  /** What to tell the learner beyond right or wrong. */
  note?: string;
}

const ARTICLES = new Set(['el', 'la', 'los', 'las', 'un', 'una']);

/** Lower case, no punctuation, single spaces. Accents are kept. */
export function normalize(s: string): string {
  return s
    .normalize('NFC')
    .toLowerCase()
    .replace(/[¿¡?!.,;:"'«»()]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Without accents, diaeresis or the tilde of ñ. */
export function bare(s: string): string {
  return s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').normalize('NFC');
}

/** A full stop after the word, unless it already ends in punctuation. */
function end(word: string): string {
  return /[?!.]$/.test(word) ? word : `${word}.`;
}

/** Which marks the typed word is missing: the ñ, the accents, or both. */
function missing(answer: string, typed: string): string {
  const count = (s: string) => (s.match(/ñ/g) ?? []).length;
  const n = count(answer) > count(typed);
  const accents = bare(answer.replace(/ñ/g, 'n')) !== answer.replace(/ñ/g, 'n') && typed.replace(/ñ/g, 'n') !== answer.replace(/ñ/g, 'n');
  return n && accents ? 'Watch the ñ and the accents' : n ? 'Watch the ñ' : 'Watch the accents';
}

function splitArticle(s: string): [string, string] {
  const [first, ...rest] = s.split(' ');
  return ARTICLES.has(first) && rest.length ? [first, rest.join(' ')] : ['', s];
}

export function checkSpelling(input: string, answers: string[], also: string[] = []): Check {
  const typed = normalize(input);
  const right = answers.map(normalize);
  if (right.includes(typed)) return { ok: true };
  const plain = right.findIndex((a) => bare(a) === bare(typed));
  if (plain >= 0) return { ok: true, note: `${missing(right[plain], typed)}: ${end(answers[plain])}` };
  const tight = (x: string) => bare(x).replace(/ /g, '');
  const spaced = right.findIndex((a) => tight(a) === tight(typed));
  if (spaced >= 0 && answers[spaced].includes(' ') !== typed.includes(' ')) {
    return { ok: true, note: `Mind the spacing: ${end(answers[spaced])}` };
  }
  const other = also.find((a) => bare(normalize(a)) === bare(typed));
  if (other) return { ok: true, note: `${other} works too. The word taught here is ${end(answers[0])}` };
  const [tArt, tWord] = splitArticle(typed);
  for (const [i, a] of right.entries()) {
    const [art, word] = splitArticle(a);
    if (!art || bare(word) !== bare(tWord)) continue;
    if (!tArt) return { ok: false, note: `Learn nouns with their article: ${end(answers[i])}` };
    return { ok: false, note: `The article shows the gender: ${end(answers[i])}` };
  }
  return { ok: false };
}
