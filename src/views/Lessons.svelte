<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { isJapanese, lang } from '../lib/lang.svelte';
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app, countNoun, go } from '../lib/state.svelte';

  let tracks = $state<any[]>([]);
  let error = $state('');
  const active = $derived(
    (app.route.name === 'lessons' && app.route.track) || app.overview?.next_lesson?.track || tracks[0]?.id,
  );
  const track = $derived(tracks.find((t) => t.id === active));
  const nextId = $derived(app.overview?.next_lesson?.id);

  // Lessons arrive in teaching order; group neighbours that share a unit.
  const units = $derived.by(() => {
    const out: { unit: string; lessons: any[] }[] = [];
    for (const l of track?.lessons ?? []) {
      const last = out[out.length - 1];
      if (last && last.unit === l.unit) last.lessons.push(l);
      else out.push({ unit: l.unit, lessons: [l] });
    }
    return out;
  });

  onMount(async () => {
    try {
      tracks = (await call('lessons', { pack: app.pack })).tracks;
    } catch (e) {
      error = String(e);
    }
  });
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1><Deco key="lessons" /> Lessons</h1>
      <p class="soft">Take them in any order. The marked one is what the course suggests next.</p>
    </div>
  </header>

  {#if error}<p role="alert">Could not load the lessons: {error}</p>{/if}

  <div class="tabs" role="tablist">
    {#each tracks as t}
      <button role="tab" aria-selected={t.id === active} onclick={() => go({ name: 'lessons', track: t.id })}>
        {t.title} <span class="small soft">{t.lessons.filter((l: any) => l.completed).length}/{t.lessons.length}</span>
      </button>
    {/each}
  </div>

  {#if track}
    <p class="soft">{track.description}</p>
    {#each units as u}
      <h2 class="ruled">{u.unit}</h2>
      <ul class="list">
        {#each u.lessons as l}
          <li>
            <button class={['row', { next: l.id === nextId }]} onclick={() => go({ name: 'lesson', id: l.id })}>
              <span class={['state', { done: l.completed }]} aria-label={l.completed ? 'Finished' : 'Not started'}>
                {#if l.completed}済{/if}
              </span>
              <span class="title">
                {l.title}
                {#if l.id === nextId}<span class="tag">Next</span>{/if}
                {#if l.new_items}<span class="tag new">{l.new_items} new</span>{/if}
              </span>
              <span class="what soft" lang={l.preview.length ? lang() : undefined}>
                {l.preview.length ? l.preview.slice(0, 6).join(isJapanese() ? '　' : ', ') : (l.summary ?? '')}
              </span>
              <span class="small soft n">{countNoun(l.track, l.count)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/each}
  {/if}
</div>

<style>
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: grid;
    grid-template-columns: 2rem minmax(9rem, 14rem) 1fr auto;
    align-items: center;
    gap: 0.75rem;
    width: 100%;
    padding: 0.55rem 0.5rem;
    border: 0;
    border-bottom: 1px solid var(--rule-soft);
    background: none;
    text-align: left;
  }
  .row:hover {
    background: var(--sheet);
  }
  .row.next {
    background: var(--sheet);
    box-shadow: inset 3px 0 0 var(--indigo);
  }
  .state {
    display: grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border: 1.5px dashed var(--rule);
    border-radius: 50%;
    font-family: var(--font-ja);
    font-size: 0.8rem;
  }
  .state.done {
    border: 1.5px solid var(--shu);
    color: var(--shu);
    transform: rotate(-8deg);
  }
  .title {
    font-weight: 700;
  }
  .tag {
    margin-left: 0.4rem;
    padding: 0 0.4rem;
    border-radius: 2px;
    background: var(--indigo);
    color: var(--on-indigo);
    font-size: var(--step--1);
  }
  .tag.new {
    background: var(--shu);
    color: #fff;
  }
  .what {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .n {
    white-space: nowrap;
  }
</style>
