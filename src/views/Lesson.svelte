<script lang="ts">
  import { joinWords, lang } from '../lib/lang.svelte';
  import { onMount } from 'svelte';
  import ItemView from '../components/ItemView.svelte';
  import Quiz from '../components/Quiz.svelte';
  import Stamp from '../components/Stamp.svelte';
  import { call } from '../lib/api';
  import { play } from '../lib/audio.svelte';
  import { app, countNoun, go, refresh } from '../lib/state.svelte';

  let { id }: { id: string } = $props();

  let data = $state<any>(null);
  let error = $state('');
  let step = $state<'study' | 'quiz' | 'done'>('study');
  let index = $state(0);
  let added = $state(0);
  let missed = $state<any[]>([]);
  let stopped = $state(false);

  const item = $derived(data?.items[index]);
  const last = $derived(data ? index === data.items.length - 1 : false);
  const next = $derived(app.overview?.next_lesson);
  // Listening lessons go straight to the questions: reading them first would give them away.
  const listening = $derived(data?.lesson.track === 'listening');
  // So do reading lessons: the text is the question.
  const reading = $derived(data?.lesson.track === 'reading');

  $effect(() => {
    // Say each new kana or word as it comes up.
    const clip = step === 'study' && !listening ? item?.audio : undefined;
    if (clip && app.settings.autoplay) play(clip);
  });

  onMount(async () => {
    try {
      data = await call('lesson', { pack: app.pack, lesson: id });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  });

  async function finish(summary: { missed: any[] }, complete: boolean) {
    missed = summary.missed;
    stopped = !complete;
    try {
      if (complete) {
        added = (await call('complete_lesson', { pack: app.pack, lesson: id })).cards_added;
        await refresh();
      }
      step = 'done';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function quizDone(summary: { missed: any[]; completed: boolean }) {
    finish(summary, summary.completed);
  }

  function onkey(e: KeyboardEvent) {
    if (step !== 'study' || !data || listening || reading || (e.target as HTMLElement)?.tagName === 'INPUT') return;
    if (e.key === 'ArrowRight' && !last) index += 1;
    else if (e.key === 'ArrowLeft' && index > 0) index -= 1;
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  {#if error}
    <p role="alert">This lesson could not be opened: {error}</p>
    <button class="btn quiet" onclick={() => go({ name: 'lessons' })}>Back to lessons</button>
  {:else if data}
    <header class="head">
      <button class="btn plain small" onclick={() => go({ name: 'lessons', track: data.lesson.track })}>All lessons</button>
      <h1>{data.lesson.title}</h1>
      {#if data.lesson.summary}<p class="soft">{data.lesson.summary}</p>{/if}
    </header>

    {#if step === 'study' && data.lesson.new_items}
      <p class="note">
        {data.lesson.new_items === 1 ? 'One item was' : `${data.lesson.new_items} items were`} added to this lesson after you
        finished it. Only the new {data.lesson.new_items === 1 ? 'one is' : 'ones are'} shown.
      </p>
    {/if}
    {#if step === 'study' && listening}
      <p class="note">{data.lesson.note}</p>
      <p class="soft">{data.items.length} questions. Each recording can be replayed here; in the mock exam it plays once.</p>
      <div class="actions">
        <button class="btn" onclick={() => (step = 'quiz')}>Start listening</button>
      </div>
    {:else if step === 'study' && reading}
      {#if data.lesson.note}<p class="note">{data.lesson.note}</p>{/if}
      <p class="soft">
        {countNoun('reading', data.items.length)}, {data.questions.length} questions. Read each text at your own pace; a
        translation appears once you have answered.
      </p>
      <div class="actions">
        <button class="btn" onclick={() => (step = 'quiz')}>Start reading</button>
      </div>
    {:else if step === 'study'}
      {#if data.lesson.note && index === 0}
        <p class="note">{data.lesson.note}</p>
      {/if}
      {#if data.items.length > 1}
        <ol class="pager" aria-label="Items in this lesson">
          {#each data.items as it, i}
            <li>
              <button class={{ current: i === index }} aria-current={i === index ? 'step' : undefined} lang={lang()} onclick={() => (index = i)}>
                {it.text}
              </button>
            </li>
          {/each}
        </ol>
      {/if}

      {#key item.id}
        <section class="item"><ItemView {item} big /></section>
      {/key}

      <div class="actions">
        {#if data.items.length > 1}
          <button class="btn quiet" disabled={index === 0} onclick={() => (index -= 1)}>Back</button>
        {/if}
        {#if last}
          <button
            class="btn"
            onclick={() => (step = 'quiz')}
          >
            Start the quiz
          </button>
        {:else}
          <button class="btn" onclick={() => (index += 1)}>Next</button>
          <button
            class="btn plain"
            onclick={() => (step = 'quiz')}
          >
            Skip to the quiz
          </button>
        {/if}
      </div>
    {:else if step === 'quiz'}
      <Quiz questions={data.questions} mode="lesson" ondone={quizDone} />
    {:else}
      <section class="done">
        {#if stopped}
          <h2>Quiz stopped</h2>
          <p>Nothing was added to your reviews. Finish the quiz to file this lesson.</p>
        {:else}
          <Stamp size={96} />
          <h2>Lesson finished</h2>
          {#if added > 0}
            <p>{added} {added === 1 ? 'card' : 'cards'} joined your reviews. The first round is ready in ten minutes.</p>
          {:else}
            <p>You had finished this lesson before, so no new cards were added.</p>
          {/if}
        {/if}
        {#if missed.length}
          <p class="soft">
            Worth another look:
            <span lang={lang()}>{joinWords(missed.map((m) => m.text))}</span>
          </p>
        {/if}
        <div class="actions">
          {#if stopped}
            <button
              class="btn"
              onclick={() => {
                index = 0;
                step = 'study';
              }}
            >
              Go through it again
            </button>
          {:else if next}
            <button class="btn" onclick={() => go({ name: 'lesson', id: next.id })}>Next lesson: {next.title}</button>
          {/if}
          <button class="btn quiet" onclick={() => go({ name: 'today' })}>Back to Today</button>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .head {
    margin-bottom: 1.75rem;
  }
  .head .btn {
    margin: 0 0 0.5rem -0.5rem;
  }
  .note {
    padding: 0.7rem 1rem;
    margin-bottom: 1.5rem;
    border-left: 4px solid var(--rule);
    background: var(--sheet);
  }
  .pager {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    list-style: none;
    margin: 0 0 2rem;
    padding: 0;
  }
  .pager button {
    min-width: 2.4rem;
    padding: 0.25rem 0.55rem;
    border: 1.5px solid var(--rule-soft);
    border-radius: 0;
    background: var(--sheet);
    color: var(--ink-soft);
    font-family: var(--font-ja);
    font-weight: 600;
  }
  .pager button:hover {
    border-color: var(--rule);
    color: var(--ink);
  }
  .pager button.current {
    border-color: var(--indigo);
    color: var(--ink);
    box-shadow: inset 0 -3px 0 var(--indigo);
  }
  .item {
    min-height: 17rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-top: 2rem;
  }
  .done {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    padding-top: 1rem;
  }
</style>
