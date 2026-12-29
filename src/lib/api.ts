// One door to the backend. Inside the desktop app requests go through Tauri;
// in a plain browser (npm run dev:web) they go to the dev server over HTTP.
import { invoke } from '@tauri-apps/api/core';

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** Minutes east of UTC, so the core can tell where the user's day starts. */
const tz = () => -new Date().getTimezoneOffset();

export async function call<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const full = { tz: tz(), ...args };
  if (inTauri) return invoke<T>('call', { cmd, args: full });
  const res = await fetch('/api/call', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ cmd, args: full }),
  });
  const body = await res.json().catch(() => ({ error: `The dev server did not answer (${res.status}).` }));
  if (!res.ok || body.error) throw new Error(body.error ?? `Request failed (${res.status}).`);
  return body.ok as T;
}
