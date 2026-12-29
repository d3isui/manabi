<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { isJapanese, lang } from '../lib/lang.svelte';
  import { onMount } from 'svelte';
  import Square from '../components/Square.svelte';
  import Stamp from '../components/Stamp.svelte';
  import { app, countNoun, go, refresh, until } from '../lib/state.svelte';

  onMount(() => {
    refresh().catch(() => {});
  });

  const o = $derived(app.overview);
  const l = $derived(o.next_lesson);
  const today = new Date();
  const dateLine = today.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
  const weekdays = Array.from({ length: 7 }, (_, i) => {
    const d = new Date(today);
    d.setDate(today.getDate() - 6 + i);
    return d.toLocaleDateString(undefined, { weekday: 'short' });
  });
  const forecastMax = $derived(Math.max(1, ...o.forecast));
  const pct = (n: number, total: number) => (total ? (n / total) * 100 : 0);
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1><Deco key="today" /> Today</h1>
      <p class="soft">{dateLine}</p>
    </div>
    <div class="week" aria-label="Days studied this week">
      <ol>
        {#each o.recent_days as studied, i}
          <li>
            <Stamp size={34} faded={!studied} tilt={[-8, 5, -4, 9, -6, 3, -9][i]} />
            <span class="small soft">{weekdays[i]}</span>
          </li>
        {/each}
      </ol>
      <p class="small soft">
        {#if o.streak > 1}{o.streak} days in a row{:else if o.streak === 1}Day one of a new streak{:else}Study today to start a streak{/if}
      </p>
    </div>
  </header>

  <section class="now">
    <div class="block">
      <h2>Reviews</h2>
      {#if o.due_now > 0}
        <p class="count"><strong>{o.due_now}</strong> {o.due_now === 1 ? 'card is' : 'cards are'} ready</p>
        <button class="btn" onclick={() => go({ name: 'review' })}>Start reviewing</button>
      {:else if o.next_due}
        <p class="count">Nothing due right now</p>
        <p class="soft">The next card comes up {until(o.next_due - o.now)}.</p>
      {:else}
        <p class="count">No cards yet</p>
        <p class="soft">Finish a lesson and its cards will show up here.</p>
      {/if}
      {#if o.builds_on.length}
        <p class="small soft">Includes cards from {o.builds_on.map((p: any) => p.title).join(' and ')}.</p>
      {/if}
      {#if o.missing_requires.length}
        <p class="small" role="alert">This course builds on {o.missing_requires.join(', ')}, which is not installed.</p>
      {/if}
      {#if o.reviewed_today > 0}
        <p class="small soft done">{o.reviewed_today} reviewed today, {o.correct_today} correct</p>
      {/if}
    </div>

    <div class="block">
      <h2>Next lesson</h2>
      {#if l}
        <p class="count">{l.title}</p>
        {#if l.preview.length}
          <div class="preview" aria-hidden="true">
            {#each l.preview.slice(0, 5) as t}
              {#if isJapanese() && [...t].length <= 2}<Square text={t} size={52} />{:else}<span class="chip" lang={lang()}>{t}</span>{/if}
            {/each}
          </div>
        {:else if l.summary}
          <p class="soft">{l.summary}</p>
        {/if}
        <button class={['btn', { quiet: o.due_now > 0 }]} onclick={() => go({ name: 'lesson', id: l.id })}>
          Start lesson
        </button>
        <span class="small soft">{countNoun(l.track, l.count)}</span>
      {:else}
        <p class="count">Every lesson is finished</p>
        <p class="soft">Keep reviewing until the cards mature.</p>
      {/if}
    </div>
  </section>

  <h2 class="ruled">Progress toward {o.pack.level}</h2>
  <table class="tracks">
    <tbody>
      {#each o.tracks as t}
        <tr>
          <th scope="row">
            <button class="link" onclick={() => go({ name: 'lessons', track: t.id })}>{t.title}</button>
          </th>
          <td class="bar" title="{t.items_learned} learned, {t.items_mature} of them known well">
            <div class="track">
              <div class="learned" style="width:{pct(t.items_learned, t.items_total)}%"></div>
              <div class="mature" style="width:{pct(t.items_mature, t.items_total)}%"></div>
            </div>
          </td>
          <td class="num">{t.items_learned} <span class="soft">of {t.items_total}</span></td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="small soft key">
    <span class="swatch learned"></span> learned
    <span class="swatch mature"></span> known well (three weeks or more between reviews)
  </p>

  <h2 class="ruled">The week ahead</h2>
  <ol class="forecast">
    {#each o.forecast as n, i}
      <li title="{n} {n === 1 ? 'review' : 'reviews'}">
        <span class="n">{n}</span>
        <span class="col" style="height:{(n / forecastMax) * 100}%"></span>
        <span class="small soft">{i === 0 ? 'Today' : new Date(today.getTime() + i * 864e5).toLocaleDateString(undefined, { weekday: 'short' })}</span>
      </li>
    {/each}
  </ol>
  <p class="small soft">Reviews already scheduled for each day. New lessons add more.</p>
</div>

<style>
  .week ol {
    display: flex;
    gap: 0.5rem;
    list-style: none;
    margin: 0 0 0.25rem;
    padding: 0;
  }
  .week li {
    display: grid;
    justify-items: center;
    gap: 0.1rem;
  }
  .week p {
    text-align: right;
  }
  .now {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-top: 1.5px solid var(--rule);
    border-bottom: 1.5px solid var(--rule);
  }
  .block {
    padding: 1.5rem 1.5rem 1.5rem 0;
  }
  .block + .block {
    padding-left: 1.5rem;
    border-left: 1.5px dashed var(--rule);
  }
  .block h2 {
    color: var(--ink-soft);
    font-size: var(--step-0);
    font-weight: 500;
  }
  .count {
    font-size: var(--step-2);
    line-height: 1.25;
    margin: 0.25rem 0 0.9rem;
  }
  .block .soft {
    margin-bottom: 0.9rem;
  }
  .block .btn {
    margin-right: 0.6rem;
  }
  .done {
    margin-top: 0.9rem;
  }
  .preview {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 1rem;
  }
  .chip {
    padding: 0.2rem 0.6rem;
    border: 1.5px solid var(--rule);
    background: var(--sheet);
    font-size: var(--step-1);
  }
  .tracks {
    width: 100%;
    border-collapse: collapse;
  }
  .tracks th {
    text-align: left;
    font-weight: 500;
    width: 8rem;
    padding: 0.45rem 0;
  }
  .link {
    border: 0;
    background: none;
    padding: 0;
    color: var(--indigo);
    font-weight: 700;
  }
  .link:hover {
    text-decoration: underline;
  }
  .bar {
    padding: 0 1rem;
  }
  .track {
    position: relative;
    height: 10px;
    background: var(--rule-soft);
  }
  .track div {
    position: absolute;
    inset: 0 auto 0 0;
  }
  .learned {
    background: color-mix(in oklab, var(--indigo) 40%, var(--paper));
  }
  .mature {
    background: var(--indigo);
  }
  .num {
    text-align: right;
    white-space: nowrap;
    width: 7rem;
    font-variant-numeric: tabular-nums;
  }
  .key {
    margin-top: 0.6rem;
  }
  .swatch {
    display: inline-block;
    width: 0.8rem;
    height: 0.6rem;
    margin: 0 0.2rem 0 0.6rem;
  }
  .swatch:first-child {
    margin-left: 0;
  }
  .forecast {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
    list-style: none;
    margin: 0 0 0.5rem;
    padding: 0;
    height: 9rem;
  }
  .forecast li {
    display: grid;
    grid-template-rows: auto 1fr auto;
    justify-items: center;
    align-items: end;
    gap: 0.2rem;
  }
  .forecast .n {
    font-variant-numeric: tabular-nums;
    font-size: var(--step--1);
  }
  .col {
    width: 62%;
    min-height: 2px;
    background: var(--indigo);
    border-radius: 3px 3px 0 0;
  }
  .forecast li:hover .col {
    background: var(--indigo-deep);
  }
</style>
