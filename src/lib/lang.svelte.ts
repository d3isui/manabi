// What changes with the language being studied: the lang attribute on its
// text, the small heading words in that language, and how lists are joined.
import { app } from './state.svelte';

/** BCP 47 code of the course's language, for lang attributes. */
export function lang(): string {
  return app.overview?.pack.language ?? 'ja';
}

/** True for Japanese, which has kana, kanji and furigana. */
export function isJapanese(): boolean {
  return lang() === 'ja';
}

/** True for languages in the Latin alphabet, whose heading words are set in italics. */
export function isLatin(): boolean {
  return !['ja', 'ko'].includes(lang());
}

const DECO: Record<string, Record<string, string>> = {
  ja: { logo: '学', today: '今日', lessons: '学ぶ', review: '復習', exam: '模試', reference: '辞典', progress: '記録', settings: '設定' },
  es: { logo: 'ñ', today: 'Hoy', lessons: 'Aprender', review: 'Repasar', exam: 'Examen', reference: 'Consulta', progress: 'Progreso', settings: 'Ajustes' },
  ko: { logo: '한', today: '오늘', lessons: '배우기', review: '복습', exam: '모의고사', reference: '사전', progress: '기록', settings: '설정' },
};

/** The word for a screen in the language being studied. */
export function deco(key: string): string {
  return (DECO[lang()] ?? DECO.ja)[key] ?? '';
}

/** Joins a list of words the way the language does. */
export function joinWords(words: string[]): string {
  return words.join(isJapanese() ? '、' : ', ');
}

/** Speaker labels in listening scripts. */
export function who(code: string): string {
  const names: Record<string, Record<string, string>> = {
    ja: { M: '男', F: '女', N: '' },
    es: { M: 'Hombre', F: 'Mujer', N: '' },
    ko: { M: '남자', F: '여자', N: '' },
  };
  return (names[lang()] ?? names.ja)[code] ?? '';
}
