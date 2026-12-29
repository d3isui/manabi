import { describe, expect, it } from 'vitest';
import { checkSpelling } from './spell';

describe('checkSpelling', () => {
  it('ignores case, punctuation and spacing', () => {
    expect(checkSpelling('  ¿Cómo  te llamas? ', ['¿Cómo te llamas?'])).toEqual({ ok: true });
    expect(checkSpelling('El Libro', ['el libro']).ok).toBe(true);
  });
  it('accepts a missing accent or ñ with a reminder', () => {
    const c = checkSpelling('manana', ['mañana']);
    expect(c.ok).toBe(true);
    expect(c.note).toBe('Watch the ñ: mañana.');
    expect(checkSpelling('esta', ['está']).note).toBe('Watch the accents: está.');
    expect(checkSpelling('que tal', ['¿qué tal?']).note).toBe('Watch the accents: ¿qué tal?');
    expect(checkSpelling('ano nuevo', ['año nuevo']).note).toBe('Watch the ñ: año nuevo.');
    expect(checkSpelling('espanol', ['el español']).ok).toBe(false);
    expect(checkSpelling('el espanol', ['el español']).note).toBe('Watch the ñ: el español.');
    expect(checkSpelling('pequeno', ['pequeño']).note).toBe('Watch the ñ: pequeño.');
    expect(checkSpelling('ninos', ['niños']).note).toBe('Watch the ñ: niños.');
    expect(checkSpelling('cumpleanos', ['el cumpleaños']).ok).toBe(false);
  });
  it('accepts a listed synonym and names the taught word', () => {
    const c = checkSpelling('el coche', ['el carro'], ['el coche']);
    expect(c.ok).toBe(true);
    expect(c.note).toContain('el carro');
  });
  it('wants the article, and the right one', () => {
    expect(checkSpelling('libro', ['el libro'])).toEqual({ ok: false, note: 'Learn nouns with their article: el libro.' });
    expect(checkSpelling('la libro', ['el libro']).ok).toBe(false);
    expect(checkSpelling('la estudiante', ['el/la estudiante', 'el estudiante', 'la estudiante']).ok).toBe(true);
  });
  it('accepts Korean with different spacing, with a note', () => {
    expect(checkSpelling('만나서반갑습니다', ['만나서 반갑습니다'])).toEqual({ ok: true, note: 'Mind the spacing: 만나서 반갑습니다.' });
    expect(checkSpelling('학교', ['학교'])).toEqual({ ok: true });
    expect(checkSpelling('학고', ['학교']).ok).toBe(false);
  });
  it('rejects a different word', () => {
    expect(checkSpelling('perro', ['gato'])).toEqual({ ok: false });
  });
});
