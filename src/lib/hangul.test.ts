import { describe, expect, it } from 'vitest';
import { toHangul } from './hangul';

describe('toHangul', () => {
  it('builds syllables from layout keys', () => {
    expect(toHangul('gksrnrdj')).toBe('한국어');
    expect(toHangul('dkssudgktpdy')).toBe('안녕하세요');
    expect(toHangul('rkatkgkqslek')).toBe('감사합니다');
  });
  it('moves a final consonant on to the next vowel, as an input method does', () => {
    expect(toHangul('gks')).toBe('한');
    expect(toHangul('gksk')).toBe('하나');
  });
  it('makes compound vowels and finals', () => {
    expect(toHangul('ghk')).toBe('화');
    expect(toHangul('dnjs')).toBe('원');
    expect(toHangul('dlfr')).toBe('읽');
    expect(toHangul('dlfrdj')).toBe('읽어');
    expect(toHangul('djqtek')).toBe('없다');
  });
  it('uses shift for the tense consonants', () => {
    expect(toHangul('Qkd')).toBe('빵');
    expect(toHangul('Tkf')).toBe('쌀');
    expect(toHangul('RkTk')).toBe('까싸');
  });
  it('keeps spaces, punctuation and existing Hangul', () => {
    expect(toHangul('rkxdl ajrdjdy?')).toBe('같이 먹어요?');
    expect(toHangul('한국어')).toBe('한국어');
    expect(toHangul('한국dj')).toBe('한국어');
    expect(toHangul('한국j')).toBe('한구거');
  });
});
