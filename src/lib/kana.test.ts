import { describe, expect, it } from 'vitest';
import { checkReading, checkRomaji, matchReading, normalizeKana, toKana } from './kana';

describe('toKana', () => {
  it('converts plain syllables', () => {
    expect(toKana('taberu')).toBe('たべる');
    expect(toKana('shinbun', true)).toBe('しんぶん');
    expect(toKana('tsukue')).toBe('つくえ');
    expect(toKana('fuyu')).toBe('ふゆ');
  });
  it('handles combined sounds', () => {
    expect(toKana('kyou')).toBe('きょう');
    expect(toKana('shashin', true)).toBe('しゃしん');
    expect(toKana('gyuunyuu')).toBe('ぎゅうにゅう');
    expect(toKana('ocha')).toBe('おちゃ');
    expect(toKana('jisho')).toBe('じしょ');
  });
  it('doubles consonants with a small tsu', () => {
    expect(toKana('kitte')).toBe('きって');
    expect(toKana('gakkou')).toBe('がっこう');
    expect(toKana('zasshi')).toBe('ざっし');
    expect(toKana('matcha')).toBe('まっちゃ');
  });
  it('treats n the way a learner types it', () => {
    expect(toKana('konnichiha')).toBe('こんにちは');
    expect(toKana('onna')).toBe('おんな');
    expect(toKana('minna')).toBe('みんな');
    expect(toKana('sannen', true)).toBe('さんねん');
    expect(toKana('hon', true)).toBe('ほん');
    expect(toKana('honn', true)).toBe('ほん');
    expect(toKana("hon'ya")).toBe('ほんや');
    expect(toKana("sen'en", true)).toBe('せんえん');
    expect(toKana('kanji')).toBe('かんじ');
  });
  it('leaves an unfinished syllable alone while typing', () => {
    expect(toKana('k')).toBe('k');
    expect(toKana('hon')).toBe('ほn');
    expect(toKana('たべr')).toBe('たべr');
    expect(toKana('ky')).toBe('ky');
  });
  it('passes kana through and converts incrementally', () => {
    let v = '';
    for (const ch of 'toshokan') v = toKana(v + ch);
    expect(toKana(v, true)).toBe('としょかん');
  });
});

describe('answer checks', () => {
  it('compares readings regardless of script or counter marks', () => {
    expect(normalizeKana('～カイ')).toBe('かい');
    expect(checkReading('nichiyoubi', ['にちようび'])).toBe(true);
    expect(checkReading('yon', ['よん', 'し'])).toBe(true);
    expect(checkReading('shi', ['よん', 'し'])).toBe(true);
    expect(checkReading('', ['よん'])).toBe(false);
    expect(checkReading('nichiyobi', ['にちようび'])).toBe(false);
    // Without the apostrophe "nyo" is one syllable; that slip is forgiven.
    expect(matchReading('kinyoubi', ['きんようび'])).toBe('きんようび');
    expect(matchReading("kin'youbi", ['きんようび'])).toBe('きんようび');
    expect(matchReading('kiyoubi', ['きんようび'])).toBeNull();
  });
  it('accepts any listed romanisation', () => {
    expect(checkRomaji(' SHI ', ['shi', 'si'])).toBe(true);
    expect(checkRomaji('si', ['shi', 'si'])).toBe(true);
    expect(checkRomaji('su', ['shi', 'si'])).toBe(false);
  });
});
