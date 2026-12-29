// App-wide state: which screen is showing, the user's settings and the latest
// overview of their progress.
import { call } from './api';

export type Route =
  | { name: 'today' }
  | { name: 'lessons'; track?: string }
  | { name: 'lesson'; id: string }
  | { name: 'review' }
  | { name: 'exam' }
  | { name: 'reference'; tab?: string; item?: string }
  | { name: 'progress' }
  | { name: 'settings' };

export interface Settings {
  theme: 'system' | 'light' | 'dark';
  review_limit: number;
  meaning_mode: 'choice' | 'recall';
  furigana: boolean;
  /** Say words aloud once they have been answered. */
  autoplay: boolean;
}

const DEFAULTS: Settings = {
  theme: 'system',
  review_limit: 40,
  meaning_mode: 'choice',
  furigana: true,
  autoplay: true,
};

export const app = $state({
  ready: false,
  error: '',
  pack: 'ja-n5',
  packs: [] as any[],
  route: { name: 'today' } as Route,
  settings: { ...DEFAULTS } as Settings,
  overview: null as any,
  /** True while a mock exam is being sat: the rest of the app steps aside. */
  sitting: false,
});

export function go(route: Route) {
  app.route = route;
  document.querySelector('main')?.scrollTo(0, 0);
}

export async function refresh() {
  app.overview = await call('overview', { pack: app.pack });
}

export async function init() {
  try {
    app.packs = await call('packs');
    if (!app.packs.length) throw new Error('No course packs could be loaded.');
    const saved = await call<Record<string, unknown>>('settings');
    Object.assign(app.settings, saved);
    if (typeof saved.pack === 'string' && app.packs.some((p) => p.id === saved.pack)) app.pack = saved.pack;
    // Start with a course that stands on its own, not one that builds on another.
    else app.pack = (app.packs.find((p) => !p.requires?.length) ?? app.packs[0]).id;
    await refresh();
    app.ready = true;
  } catch (e) {
    app.error = e instanceof Error ? e.message : String(e);
  }
}

export async function setSetting<K extends keyof Settings>(key: K, value: Settings[K]) {
  app.settings[key] = value;
  await call('set_setting', { key, value });
}

export async function choosePack(id: string) {
  app.pack = id;
  await call('set_setting', { key: 'pack', value: id });
  await refresh();
  go({ name: 'today' });
}

/** "in 8 minutes", "in 3 hours", "tomorrow", "in 5 days" */
export function until(seconds: number): string {
  if (seconds < 90) return 'in a minute';
  if (seconds < 3600) return `in ${Math.round(seconds / 60)} minutes`;
  if (seconds < 86400 * 0.9) {
    const h = Math.round(seconds / 3600);
    return h === 1 ? 'in an hour' : `in ${h} hours`;
  }
  const d = Math.round(seconds / 86400);
  return d <= 1 ? 'tomorrow' : `in ${d} days`;
}

export const TRACK_NOUN: Record<string, [string, string]> = {
  kana: ['kana', 'kana'],
  hangul: ['syllable', 'syllables'],
  vocab: ['word', 'words'],
  kanji: ['kanji', 'kanji'],
  grammar: ['pattern', 'patterns'],
  listening: ['question', 'questions'],
  reading: ['text', 'texts'],
};

export function countNoun(track: string, n: number): string {
  const [one, many] = TRACK_NOUN[track] ?? ['item', 'items'];
  return `${n} ${n === 1 ? one : many}`;
}
