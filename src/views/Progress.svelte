<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app } from '../lib/state.svelte';

  let stats = $state<any>(null);
  let error = $state('');
  let hover = $state<number | null>(null);

  onMount(async () => {
    try {
      stats = await call('stats', { pack: app.pack });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  });

  const o = $derived(app.overview);
  const max = $derived(stats ? Math.max(1, ...stats.days.map((d: any) => d.reviews)) : 1);
  const accuracy = $derived(stats && stats.reviews ? Math.round((stats.correct / stats.reviews) * 100) : null);
  const shown = $derived(stats ? stats.days[hover ?? stats.days.length - 1] : null);
  const day = (iso: string) =>
    new Date(iso + 'T12:00:00').toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric' });
  // Stages are an ordered scale, so they share one hue from light to dark.
  const stages = $derived(
    stats
      ? [
          { key: 'learning', label: 'Learning', note: 'still on same-day steps', n: stats.cards.learning },
          { key: 'young', label: 'Learned', note: 'reviewed every few days', n: stats.cards.young },
          { key: 'mature', label: 'Known well', note: 'three weeks or more apart', n: stats.cards.mature },
        ]
      : [],
  );
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1><Deco key="progress" /> Progress</h1>
      <p class="soft">{o.lessons_done} of {o.lessons_total} lessons finished, {o.items_learned} of {o.items_total} items learned.</p>
    </div>
  </header>

  {#if error}
    <p role="alert">Your study record could not be loaded: {error}</p>
  {:else if stats}
    <h2 class="ruled">Reviews, last 30 days</h2>
    {#if stats.reviews === 0}
      <p class="soft">No reviews yet. Finish a lesson, then come back when its cards are due.</p>
    {:else}
      <p class="readout">
        <strong>{shown.reviews}</strong>
        {shown.reviews === 1 ? 'review' : 'reviews'}, {shown.correct} correct
        <span class="soft">on {day(shown.date)}</span>
      </p>
      <div class="chart" role="img" aria-label="Reviews per day for the last 30 days">
        {#each stats.days as d, i}
          <div
            class="slot"
            role="presentation"
            onmouseenter={() => (hover = i)}
            onmouseleave={() => (hover = null)}
          >
            <span class={['col', { on: hover === i }]} style="height:{(d.reviews / max) * 100}%"></span>
          </div>
        {/each}
      </div>
      <div class="axis small soft">
        <span>{day(stats.days[0].date)}</span>
        <span>Today</span>
      </div>
      <p class="soft">
        {stats.reviews} reviews in all{#if accuracy !== null}, {accuracy}% answered correctly{/if}.
        {#if stats.lapses > 0}Cards slipped out of memory {stats.lapses} {stats.lapses === 1 ? 'time' : 'times'}, which is normal.{/if}
      </p>
    {/if}

    <h2 class="ruled">Cards by stage</h2>
    {#if stats.cards.total === 0}
      <p class="soft">Cards are made when you finish a lesson.</p>
    {:else}
      <div class="stages" role="img" aria-label="Cards by stage">
        {#each stages as s}
          {#if s.n > 0}<span class={s.key} style="flex:{s.n}" title="{s.label}: {s.n}"></span>{/if}
        {/each}
      </div>
      <table class="legend">
        <tbody>
          {#each stages as s}
            <tr>
              <td><span class="swatch {s.key}"></span></td>
              <th scope="row">{s.label}</th>
              <td class="num">{s.n}</td>
              <td class="soft">{s.note}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    <h2 class="ruled">By area</h2>
    <table class="areas">
      <thead>
        <tr><th scope="col">Area</th><th scope="col">Lessons</th><th scope="col">Learned</th><th scope="col">Known well</th></tr>
      </thead>
      <tbody>
        {#each o.tracks as t}
          <tr>
            <th scope="row">{t.title}</th>
            <td>{t.lessons_done} <span class="soft">of {t.lessons_total}</span></td>
            <td>{t.items_learned} <span class="soft">of {t.items_total}</span></td>
            <td>{t.items_mature}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>

<style>
  .readout {
    margin-bottom: 0.5rem;
  }
  .readout strong {
    font-size: var(--step-2);
  }
  .chart {
    display: grid;
    grid-template-columns: repeat(30, 1fr);
    height: 9rem;
    border-bottom: 1.5px solid var(--rule);
  }
  .slot {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    padding: 0 1px;
  }
  .slot:hover {
    background: var(--wash);
  }
  .col {
    width: 100%;
    max-width: 14px;
    background: var(--indigo);
    border-radius: 3px 3px 0 0;
  }
  .col.on {
    background: var(--indigo-deep);
  }
  .axis {
    display: flex;
    justify-content: space-between;
    margin: 0.3rem 0 0.9rem;
  }
  .stages {
    display: flex;
    gap: 2px;
    height: 14px;
    margin-bottom: 0.9rem;
  }
  .learning {
    background: color-mix(in oklab, var(--indigo) 28%, var(--paper));
  }
  .young {
    background: color-mix(in oklab, var(--indigo) 60%, var(--paper));
  }
  .mature {
    background: var(--indigo);
  }
  .swatch {
    display: inline-block;
    width: 0.9rem;
    height: 0.7rem;
  }
  table {
    border-collapse: collapse;
  }
  .legend th {
    text-align: left;
    padding: 0.15rem 1rem 0.15rem 0.5rem;
  }
  .legend .num {
    text-align: right;
    padding-right: 1rem;
    font-variant-numeric: tabular-nums;
  }
  .areas {
    width: 100%;
  }
  .areas th,
  .areas td {
    text-align: left;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--rule-soft);
    font-variant-numeric: tabular-nums;
  }
  .areas thead th {
    color: var(--ink-soft);
    font-weight: 500;
  }
</style>
