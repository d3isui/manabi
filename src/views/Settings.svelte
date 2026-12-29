<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { isJapanese } from '../lib/lang.svelte';
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app, choosePack, refresh, setSetting } from '../lib/state.svelte';

  let about = $state<any>(null);
  let confirming = $state(false);
  let message = $state('');

  onMount(async () => {
    about = await call('about').catch(() => null);
  });

  async function reset() {
    try {
      await call('reset_progress', { pack: app.pack });
      await refresh();
      message = 'Progress for this course was erased.';
    } catch (e) {
      message = `Progress could not be erased: ${e instanceof Error ? e.message : e}`;
    }
    confirming = false;
  }

  const current = $derived(app.packs.find((p) => p.id === app.pack));
  // Courses grouped by language, in the order the packs were loaded.
  const languages = $derived.by(() => {
    const by = new Map<string, any[]>();
    for (const p of app.packs) by.set(p.language_name ?? p.language, [...(by.get(p.language_name ?? p.language) ?? []), p]);
    return [...by];
  });
</script>

<div class="page">
  <header class="page-head">
    <h1><Deco key="settings" /> Settings</h1>
  </header>

  <h2 class="ruled">Course</h2>
  <div class="field">
    <label for="pack">Studying</label>
    <div>
      <select id="pack" value={app.pack} onchange={(e) => choosePack(e.currentTarget.value)}>
        {#each languages as [name, packs]}
          <optgroup label={name}>
            {#each packs as p}<option value={p.id}>{p.title}</option>{/each}
          </optgroup>
        {/each}
      </select>
      <p class="small soft">{current?.description} More levels and languages appear here as packs are added.</p>
    </div>
  </div>

  <h2 class="ruled">Study</h2>
  <div class="field">
    <label for="limit">Cards per review session</label>
    <select id="limit" value={app.settings.review_limit} onchange={(e) => setSetting('review_limit', Number(e.currentTarget.value))}>
      {#each [20, 40, 60, 100] as n}<option value={n}>{n}</option>{/each}
    </select>
  </div>
  <div class="field">
    <label for="mode">Meaning cards in reviews</label>
    <div>
      <select id="mode" value={app.settings.meaning_mode} onchange={(e) => setSetting('meaning_mode', e.currentTarget.value as 'choice' | 'recall')}>
        <option value="choice">Pick from four answers</option>
        <option value="recall">Recall it, then grade yourself</option>
      </select>
      <p class="small soft">Recalling without options is harder and sticks better. Lessons always use four answers.</p>
    </div>
  </div>
  {#if isJapanese()}<div class="field">
    <label for="furigana">Furigana on example sentences</label>
    <div>
      <input id="furigana" type="checkbox" checked={app.settings.furigana} onchange={(e) => setSetting('furigana', e.currentTarget.checked)} />
      <p class="small soft">The small kana above kanji. Turn it off when you want reading practice.</p>
    </div>
  </div>{/if}

  <div class="field">
    <label for="autoplay">Say words aloud</label>
    <div>
      <input id="autoplay" type="checkbox" checked={app.settings.autoplay} onchange={(e) => setSetting('autoplay', e.currentTarget.checked)} />
      <p class="small soft">Plays the word or kana after you answer it, and when a lesson introduces it.</p>
    </div>
  </div>

  <h2 class="ruled">Appearance</h2>
  <div class="field">
    <label for="theme">Theme</label>
    <select id="theme" value={app.settings.theme} onchange={(e) => setSetting('theme', e.currentTarget.value as 'system' | 'light' | 'dark')}>
      <option value="system">Match the system</option>
      <option value="light">Light</option>
      <option value="dark">Dark</option>
    </select>
  </div>

  <h2 class="ruled">Your data</h2>
  {#if about?.info?.database}
    <p>Progress is stored on this computer only, in <code>{about.info.database}</code>. Copy that file to back it up.</p>
  {/if}
  <div class="danger">
    {#if confirming}
      <p>Erase every card, review and finished lesson for {current?.title}? This cannot be undone.</p>
      <button class="btn warn" onclick={reset}>Erase progress</button>
      <button class="btn quiet" onclick={() => (confirming = false)}>Keep it</button>
    {:else}
      <button class="btn quiet" onclick={() => ((confirming = true), (message = ''))}>Erase progress for this course</button>
    {/if}
    {#if message}<p role="status">{message}</p>{/if}
  </div>

  <h2 class="ruled">About</h2>
  {#if about}
    <p>Manabi {about.info?.version ?? ''}</p>
    {#each about.packs as p}
      <p class="soft small">{p.title}, pack version {p.version}. {p.credits.join(' ')}</p>
    {/each}
    <p class="soft small">Typefaces: Klee One and Alegreya Sans, both under the SIL Open Font License.</p>
    {#if about.info?.pack_dir}
      <p class="soft small">Extra course packs can be dropped into <code>{about.info.pack_dir}</code>.</p>
    {/if}
    {#each about.info?.pack_problems ?? [] as problem}
      <p role="alert">A pack was skipped: {problem}</p>
    {/each}
  {/if}
</div>

<style>
  .field {
    display: grid;
    grid-template-columns: 15rem 1fr;
    gap: 1rem;
    align-items: start;
    padding: 0.6rem 0;
  }
  .field label {
    padding-top: 0.45rem;
    font-weight: 500;
  }
  .field p {
    margin-top: 0.35rem;
    max-width: 30rem;
  }
  input[type='checkbox'] {
    width: 1.2rem;
    height: 1.2rem;
    margin-top: 0.6rem;
    accent-color: var(--indigo);
  }
  code {
    font-size: 0.85em;
    word-break: break-all;
  }
  .danger {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
    margin-top: 1rem;
  }
  .danger p {
    flex-basis: 100%;
  }
  .warn {
    background: var(--shu);
    border-color: var(--shu);
    color: #fff;
  }
</style>
