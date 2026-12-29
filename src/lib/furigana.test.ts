import { describe, expect, it } from 'vitest';
import { parseRuns, plain } from './furigana';

describe('parseRuns', () => {
  it('splits readings, blanks and plain text', () => {
    expect(parseRuns('{水|みず}を＿＿。')).toEqual([
      { text: '水', ruby: 'みず' },
      { text: 'を' },
      { text: '', blank: true },
      { text: '。' },
    ]);
  });
  it('marks a target word', () => {
    expect(parseRuns('これは[[ほん]]です')).toEqual([{ text: 'これは' }, { text: 'ほん', mark: true }, { text: 'です' }]);
  });
  it('keeps the readings inside a marked word', () => {
    expect(parseRuns('パンを[[{食|た}べます]]。')).toEqual([
      { text: 'パンを' },
      { text: '食', ruby: 'た', mark: true },
      { text: 'べます', mark: true },
      { text: '。' },
    ]);
  });
});

describe('plain', () => {
  it('removes every mark', () => {
    expect(plain('パンを[[{食|た}べます]]。')).toBe('パンを食べます。');
  });
});
