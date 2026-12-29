// Pack text marks readings as {漢字|かんじ}, a blank as ＿＿ and an underlined
// target as [[word]], which may hold readings of its own: [[{食|た}べます]].
// Split it into runs the UI can render.

export interface Run {
  text: string;
  ruby?: string;
  blank?: boolean;
  /** Underlined: the word a question is about. */
  mark?: boolean;
}

export const BLANK = '＿＿';

export function parseRuns(source: string): Run[] {
  const runs: Run[] = [];
  const re = /\[\[([^\]]+)\]\]|\{([^{}|]+)\|([^{}|]+)\}|＿＿/g;
  let last = 0;
  for (const m of source.matchAll(re)) {
    if (m.index > last) runs.push({ text: source.slice(last, m.index) });
    if (m[0] === BLANK) runs.push({ text: '', blank: true });
    else if (m[1] !== undefined) runs.push(...parseRuns(m[1]).map((r) => ({ ...r, mark: true })));
    else runs.push({ text: m[2], ruby: m[3] });
    last = m.index + m[0].length;
  }
  if (last < source.length) runs.push({ text: source.slice(last) });
  return runs;
}

/** The text with all reading and target marks removed. */
export function plain(source: string): string {
  return source.replace(/\{([^{}|]+)\|[^{}|]+\}/g, '$1').replace(/\[\[|\]\]/g, '');
}
