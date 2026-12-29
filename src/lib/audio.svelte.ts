// Plays clips from the course's audio bundle. One audio element is reused for
// everything: web views only allow sound to start from a user's click, and an
// element that has been started that way stays allowed for later clips.
import { call } from './api';
import { app } from './state.svelte';

export const sound = $state({ playing: '', error: '' });

export type Played = 'ended' | 'interrupted' | 'blocked' | 'failed';

const urls = new Map<string, string>();
let el: HTMLAudioElement | null = null;
let token = 0;
let settle: ((how: Played) => void) | null = null;

async function load(clip: string, pack: string): Promise<string> {
  const key = `${pack}/${clip}`;
  let url = urls.get(key);
  if (!url) {
    const a = await call<{ mime: string; data: string }>('audio', { pack, clip });
    const bytes = Uint8Array.from(atob(a.data), (c) => c.charCodeAt(0));
    url = URL.createObjectURL(new Blob([bytes], { type: a.mime }));
    urls.set(key, url);
    if (urls.size > 300) {
      const [oldest, oldUrl] = urls.entries().next().value!;
      URL.revokeObjectURL(oldUrl);
      urls.delete(oldest);
    }
  }
  return url;
}

function finish(how: Played) {
  const done = settle;
  settle = null;
  done?.(how);
}

/**
 * Play a clip. Resolves when it ends, is cut off by another clip, or cannot start.
 * `pack` matters in reviews, where a card may come from a course this one builds on.
 */
export async function play(clip: string, pack: string = app.pack): Promise<Played> {
  const mine = ++token;
  finish('interrupted');
  sound.error = '';
  try {
    const url = await load(clip, pack);
    if (mine !== token) return 'interrupted';
    el ??= new Audio();
    el.pause();
    el.src = url;
    sound.playing = clip;
    const ended = new Promise<Played>((resolve) => (settle = resolve));
    el.onended = () => mine === token && finish('ended');
    el.onerror = () => mine === token && finish('failed');
    await el.play();
    const how = await ended;
    if (mine === token) sound.playing = '';
    if (how === 'failed') sound.error = 'This recording could not be played.';
    return how;
  } catch (e) {
    if (mine !== token) return 'interrupted';
    sound.playing = '';
    settle = null;
    // The web view refused to start sound without a click: not an error, the
    // play button is still there.
    if (e instanceof DOMException && e.name === 'NotAllowedError') return 'blocked';
    sound.error = e instanceof Error && /not found/i.test(e.message)
      ? 'This course has no recording for that.'
      : 'This recording could not be played.';
    return 'failed';
  }
}

export function stop() {
  token += 1;
  el?.pause();
  sound.playing = '';
  finish('interrupted');
}
