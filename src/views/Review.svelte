<script lang="ts">
  import { joinWords, lang } from '../lib/lang.svelte';
  import Deco from '../components/Deco.svelte';
  import { onMount } from 'svelte';
  import Quiz from '../components/Quiz.svelte';
  import { call } from '../lib/api';
  import { app, go, refresh, until } from '../lib/state.svelte';

  let queue = $state<any[] | null>(null);
  let round = $state(0);
  let error = $state('');
  let summary = $state<{ answered: number; correct: number; missed: any[] } | null>(null);
  let totals = $state({ answered: 0, correct: 0 });

  async function load() {
    try {
      summary = null;
      queue = await call('review_queue', { pack: app.pack, limit: app.settings.review_limit });
      round += 1;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  onMount(load);

  const answer = (q: any, grade: number) => call<{ requeue: boolean }>('answer', { card: q.card, grade });

  async function done(s: { answered: number; correct: number; missed: any[] }) {
    summary = s;
    totals = { answered: totals.answered + s.answered, correct: totals.correct + s.correct };
    await refresh().catch(() => {});
  }

  const o = $derived(app.overview);
</script>

<div class="page">
  {#if error}
    <p role="alert">Reviews could not be loaded: {error}</p>
  {:else if summary}
    <section class="end">
      <h1><Deco key="review" /> Session finished</h1>
      <p class="big">
        {summary.answered}
        {summary.answered === 1 ? 'answer' : 'answers'}, {summary.correct} correct
      </p>
      {#if summary.missed.length}
        <p class="soft">These will come back soon: <span lang={lang()}>{joinWords(summary.missed.map((m) => m.text))}</span></p>
      {/if}
      <div class="actions">
        {#if o.due_now > 0}
          <button class="btn" onclick={load}>Keep going, {o.due_now} more ready</button>
        {/if}
        <button class={['btn', { quiet: o.due_now > 0 }]} onclick={() => go({ name: 'today' })}>Back to Today</button>
      </div>
    </section>
  {:else if queue && queue.length}
    {#key round}
      <Quiz questions={queue} mode="review" onanswer={answer} ondone={done} />
    {/key}
  {:else if queue}
    <section class="end">
      <h1><Deco key="review" /> Review</h1>
      <p class="big">Nothing is due right now.</p>
      {#if o.next_due}
        <p class="soft">The next card comes up {until(o.next_due - o.now)}.</p>
      {:else}
        <p class="soft">Cards appear here once you finish a lesson.</p>
      {/if}
      <div class="actions">
        {#if o.next_lesson}
          <button class="btn" onclick={() => go({ name: 'lesson', id: o.next_lesson.id })}>Start the next lesson</button>
        {/if}
        <button class="btn quiet" onclick={() => go({ name: 'today' })}>Back to Today</button>
      </div>
    </section>
  {/if}
</div>

<style>
  .end {
    display: grid;
    gap: 0.75rem;
    justify-items: start;
  }
  .big {
    font-size: var(--step-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-top: 1rem;
  }
</style>
