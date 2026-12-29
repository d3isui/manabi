<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { isJapanese, lang, who } from '../lib/lang.svelte';
  // The mock exam: three timed sections in the shape of the real N5, then a
  // scored result and a question-by-question review.
  import { onDestroy, onMount, untrack } from 'svelte';
  import Ja from '../components/Ja.svelte';
  import Speak from '../components/Speak.svelte';
  import Stamp from '../components/Stamp.svelte';
  import { call } from '../lib/api';
  import { play, sound, stop } from '../lib/audio.svelte';
  import { app, go, refresh } from '../lib/state.svelte';

  let info = $state<any>(null);
  let paper = $state<any>(null);
  let result = $state<any>(null);
  // Some tests (the TOPIK) have no minimum per section; then the Needed column is left out.
  // Spoken options show only their numbers: 1, 2, 3 (and 4 for overall understanding).
  const spoken = (q: any) => q.choices.every((c: string) => /^[1-4]$/.test(c));
  const minimums = $derived(result?.scores?.some((s: any) => s.pass > 0) ?? false);
  let stage = $state<'intro' | 'ready' | 'running' | 'marking' | 'result'>('intro');
  let error = $state('');
  let si = $state(0);
  let qi = $state(0);
  let answers = $state<Record<string, string>>({});
  let played = $state<Record<string, boolean>>({});
  let left = $state(0);
  let confirmEnd = $state(false);
  let confirmQuit = $state(false);
  let deadline = 0;
  let timer: ReturnType<typeof setInterval> | undefined;

  const section = $derived(paper?.sections[si]);
  const questions = $derived<any[]>(
    section ? section.parts.flatMap((p: any) => p.questions.map((q: any) => ({ ...q, part: p }))) : [],
  );
  const q = $derived(questions[qi]);
  const listening = $derived(section?.id === 'listening');
  const unanswered = $derived(questions.filter((x) => !answers[x.id]).length);
  const clock = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`);

  onMount(() => {
    if (app.overview.has_exam) loadInfo();
  });
  onDestroy(() => {
    clearInterval(timer);
    stop();
    app.sitting = false;
  });

  async function loadInfo() {
    try {
      info = await call('exam_info', { pack: app.pack });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function start() {
    try {
      paper = await call('exam_start', { pack: app.pack });
      answers = {};
      played = {};
      result = null;
      si = 0;
      app.sitting = true;
      stage = 'ready';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function begin() {
    qi = 0;
    confirmEnd = false;
    deadline = Date.now() + section.minutes * 60_000;
    tick();
    timer = setInterval(tick, 500);
    stage = 'running';
  }

  function tick() {
    left = Math.max(0, Math.round((deadline - Date.now()) / 1000));
    if (left === 0) endSection();
  }

  function endSection() {
    clearInterval(timer);
    stop();
    confirmEnd = false;
    if (si + 1 < paper.sections.length) {
      si += 1;
      stage = 'ready';
    } else {
      submit();
    }
  }

  async function submit() {
    stage = 'marking';
    try {
      result = await call('exam_submit', { exam: paper.id, answers });
      stage = 'result';
      app.sitting = false;
      loadInfo();
      refresh().catch(() => {});
      document.querySelector('main')?.scrollTo(0, 0);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      app.sitting = false;
    }
  }

  function quit() {
    clearInterval(timer);
    stop();
    app.sitting = false;
    paper = null;
    confirmQuit = false;
    stage = 'intro';
  }

  // In the real test each recording is played once. The same holds here: it
  // starts by itself, and the button only works if the web view blocked that.
  async function hear(question: any) {
    if (played[question.id]) return;
    played[question.id] = true;
    const how = await play(question.audio);
    if (how === 'blocked' || how === 'failed') played[question.id] = false;
  }

  $effect(() => {
    const current = stage === 'running' ? q : undefined;
    if (current?.audio) untrack(() => hear(current));
  });

  function move(to: number) {
    if (to < 0 || to >= questions.length) return;
    stop();
    qi = to;
    confirmEnd = false;
  }

  function onkey(e: KeyboardEvent) {
    if (stage !== 'running' || !q || e.ctrlKey || e.metaKey || e.altKey) return;
    if (/^[1-4]$/.test(e.key)) {
      const c = q.choices[Number(e.key) - 1];
      if (c !== undefined) answers[q.id] = c;
    } else if (e.key === 'ArrowRight' || e.key === 'Enter') {
      e.preventDefault();
      move(qi + 1);
    } else if (e.key === 'ArrowLeft' && !listening) {
      move(qi - 1);
    }
  }

  const date = (ts: number) =>
    new Date(ts * 1000).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
  // The questions of the paper, in order, with what the marking said about each.
  const review = $derived(
    result && paper
      ? paper.sections.map((s: any) => ({
          title: s.title,
          questions: s.parts.flatMap((p: any) =>
            p.questions.map((x: any) => ({ ...x, part: p, mark: result.answers[x.id] })),
          ),
        }))
      : [],
  );
  // A full stop after a part title, unless it already ends in punctuation.
  const dot = (title: string) => (/[?!.]$/.test(title) ? '' : '.');
</script>

<svelte:window onkeydown={onkey} />

{#snippet body(x: any)}
  {#if x.context}
    <div class={['context', { notice: x.part.notice }]}>
      {#each x.context as line}<p><Ja text={line} furigana={true} /></p>{/each}
    </div>
  {/if}
  {#if x.situation}<p class="situation">{x.situation}</p>{/if}
  {#if x.prompt}<p class="prompt"><Ja text={x.prompt} furigana={true} /></p>{/if}
{/snippet}

<div class={['page', { wide: stage === 'running' }]}>
  {#if !app.overview.has_exam}
    <h1><Deco key="exam" /> Mock exam</h1>
    <p>{app.overview.pack.title} does not have a mock exam yet.</p>
  {:else if error}
    <p role="alert">The mock exam ran into a problem: {error}</p>
    <button class="btn quiet" onclick={() => go({ name: 'today' })}>Back to Today</button>
  {:else if stage === 'intro' && info}
    <header class="page-head">
      <div>
        <h1><Deco key="exam" /> Mock exam</h1>
        <p class="soft">A full practice paper in the shape of the real {info.real ?? app.overview.pack.level}: same sections, same time limits.</p>
      </div>
    </header>
    <table class="plan">
      <thead>
        <tr><th scope="col">Section</th><th scope="col">Time</th><th scope="col">Questions</th></tr>
      </thead>
      <tbody>
        {#each info.sections as s}
          <tr>
            <th scope="row">
              {s.title}
              <span class="small soft parts">{s.parts.map((p: any) => p.title).join(', ')}</span>
            </th>
            <td>{s.minutes} min</td>
            <td>{s.questions}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <ul class="rules">
      <li>Each section has its own clock. When it runs out, the section closes.</li>
      <li>You can move around inside a section, except in Listening, where each recording plays once and you only go forward.</li>
      <li>
        To pass you need {info.scoring.pass_total} of {info.scoring.sections.reduce((n: number, s: any) => n + s.max, 0)} points overall{#if info.scoring.sections.some((s: any) => s.pass > 0)}, and at least
        {info.scoring.sections.map((s: any) => `${s.pass} of ${s.max} in ${s.title}`).join(' and ')}{/if}.
      </li>
      {#if isJapanese()}<li>Scores here are an estimate. The real test weights questions by difficulty.</li>{/if}
      {#if info.intro}<li>{info.intro}</li>{/if}
    </ul>
    {#if !info.has_audio}
      <p role="alert">This course has no audio file, so the Listening section cannot be played.</p>
    {/if}
    <button class="btn" onclick={start}>Start the mock exam</button>

    {#if info.history.length}
      <h2 class="ruled">Earlier attempts</h2>
      <table class="plan">
        <thead>
          <tr><th scope="col">Date</th>{#each info.history[0].scores as s}<th scope="col">{s.id === 'listening' ? 'Listening' : s.id === 'reading' ? 'Reading' : 'Language and reading'}</th>{/each}<th scope="col">Total</th><th scope="col">Result</th></tr>
        </thead>
        <tbody>
          {#each info.history as h}
            <tr>
              <td>{date(h.ts)}</td>
              {#each h.scores as s}<td>{s.score} <span class="soft">of {s.max}</span></td>{/each}
              <td>{h.total} <span class="soft">of {h.max}</span></td>
              <td class={{ pass: h.passed }}>{h.passed ? 'Pass' : 'Not yet'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {:else if stage === 'ready' && section}
    <section class="between">
      <p class="soft">Section {si + 1} of {paper.sections.length}</p>
      <h1>{section.title}</h1>
      <p>{questions.length} questions in {section.minutes} minutes.</p>
      {#if listening}
        <p>Each recording starts by itself and plays once. Check your volume before you begin.</p>
      {/if}
      <div class="actions">
        <button class="btn" onclick={begin}>Begin this section</button>
        <button class="btn plain" onclick={quit}>Leave the exam</button>
      </div>
    </section>
  {:else if stage === 'running' && q}
    <header class="bar">
      <div>
        <strong>{section.title}</strong>
        <span class="soft">Question {qi + 1} of {questions.length}</span>
      </div>
      <div class={['clock', { low: left <= 120 }]} role="timer" aria-label="Time left">{clock}</div>
    </header>

    {#key q.id}
    <div class="sheet">
      <p class="part"><strong>{q.part.title}{dot(q.part.title)}</strong> {q.part.instructions}</p>
      {@render body(q)}
      {#if q.audio}
        <div class="audio">
          {#if sound.playing === q.audio}
            <span class="status">Playing…</span>
          {:else if played[q.id]}
            <span class="status soft">The recording has played.</span>
          {:else}
            <button class="btn quiet" onclick={() => hear(q)}>Play the recording</button>
          {/if}
          {#if sound.error}<span role="alert">{sound.error}</span>{/if}
        </div>
      {/if}
      <ol class={['choices', { row: q.audio && spoken(q), four: q.audio && spoken(q) && q.choices.length === 4 }]}>
        {#each q.choices as c, i}
          <li>
            <button class={['choice', { picked: answers[q.id] === c }]} aria-pressed={answers[q.id] === c} onclick={() => (answers[q.id] = c)}>
              <kbd>{i + 1}</kbd>
              {#if !(q.audio && q.choices.length === 3)}<Ja text={c} furigana={true} />{/if}
            </button>
          </li>
        {/each}
      </ol>
    </div>
    {/key}

    <footer class="nav">
      {#if !listening}
        <button class="btn quiet" disabled={qi === 0} onclick={() => move(qi - 1)}>Back</button>
      {/if}
      {#if qi + 1 < questions.length}
        <button class="btn" onclick={() => move(qi + 1)}>Next</button>
      {/if}
      <span class="spacer"></span>
      {#if confirmEnd}
        <span>
          {#if unanswered}{unanswered} unanswered. {/if}You cannot come back to this section.
        </span>
        <button class="btn" onclick={endSection}>{si + 1 < paper.sections.length ? 'Close the section' : 'Hand in the exam'}</button>
        <button class="btn plain" onclick={() => (confirmEnd = false)}>Keep working</button>
      {:else}
        <button class={['btn', { quiet: qi + 1 < questions.length }]} onclick={() => (confirmEnd = true)}>
          {si + 1 < paper.sections.length ? 'Finish this section' : 'Finish the exam'}
        </button>
      {/if}
    </footer>

    {#if !listening}
      <ol class="strip" aria-label="Questions in this section">
        {#each questions as x, i}
          <li>
            <button class={{ here: i === qi, done: !!answers[x.id] }} aria-label="Question {i + 1}{answers[x.id] ? ', answered' : ''}" onclick={() => move(i)}>
              {i + 1}
            </button>
          </li>
        {/each}
      </ol>
    {/if}
    <p class="leave">
      {#if confirmQuit}
        Leave now and this attempt is thrown away.
        <button class="btn plain small" onclick={quit}>Leave the exam</button>
        <button class="btn plain small" onclick={() => (confirmQuit = false)}>Stay</button>
      {:else}
        <button class="btn plain small" onclick={() => (confirmQuit = true)}>Leave the exam</button>
      {/if}
    </p>
  {:else if stage === 'marking'}
    <p>Marking your paper…</p>
  {:else if stage === 'result' && result}
    <header class="verdict">
      {#if result.passed}<Stamp kind="pass" size={112} />{/if}
      <div>
        <h1>{result.passed ? 'You passed this mock exam' : 'Not a pass yet'}</h1>
        <p class="total"><strong>{result.total}</strong> of {result.max} points. The pass mark is {result.pass_total}.</p>
      </div>
    </header>

    <table class="plan">
      <thead>
        <tr><th scope="col">Scoring section</th><th scope="col">Score</th>{#if minimums}<th scope="col">Needed</th>{/if}<th scope="col">Correct</th></tr>
      </thead>
      <tbody>
        {#each result.scores as s}
          <tr>
            <th scope="row">{s.title}</th>
            <td>{s.score} <span class="soft">of {s.max}</span></td>
            {#if minimums}<td class={{ pass: s.ok, short: !s.ok }}>{s.pass} {s.ok ? 'reached' : 'not reached'}</td>{/if}
            <td>{s.correct} <span class="soft">of {s.total}</span></td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if isJapanese()}<p class="small soft">An estimate from the share of correct answers. The real test scales scores by question difficulty.</p>{/if}

    <h2 class="ruled">By question type</h2>
    <table class="plan types">
      <tbody>
        {#each result.parts as p}
          <tr>
            <th scope="row">{p.title}</th>
            <td class="meter"><span style="width:{(p.correct / p.total) * 100}%"></span></td>
            <td>{p.correct} <span class="soft">of {p.total}</span></td>
          </tr>
        {/each}
      </tbody>
    </table>

    <div class="actions">
      <button class="btn" onclick={start}>Sit another mock exam</button>
      <button class="btn quiet" onclick={() => go({ name: 'today' })}>Back to Today</button>
    </div>

    <h2 class="ruled">Your answers</h2>
    {#each review as s}
      <h3>{s.title}</h3>
      <ol class="review">
        {#each s.questions as x, n}
          <li>
            <details>
              <summary>
                <span class="no soft">{n + 1}</span>
                <span class={['tick', { right: x.mark.right }]} aria-label={x.mark.right ? 'Correct' : 'Wrong'}>{x.mark.right ? '○' : '✕'}</span>
                <span class="soft">{x.part.title}</span>
                {#if x.prompt && !x.context}<span class="peek"><Ja text={x.prompt} furigana={false} /></span>{/if}
              </summary>
              <div class="detail">
                {@render body(x)}
                {#if x.audio}
                  <p><Speak clip={x.audio} label="Play the recording" /></p>
                  {#each x.mark.review.lines as l}
                    <p class="line"><span class="who" lang={lang()}>{who(l.who)}</span><Ja text={l.ja} furigana={true} /></p>
                  {/each}
                {/if}
                <ul class="answers">
                  {#each x.choices as c, i}
                    <li class={{ right: c === x.mark.correct, yours: c === x.mark.given }}>
                      {#if x.mark.review?.options}{i + 1}. <Ja text={x.mark.review.options[i]} furigana={true} />{:else}<Ja text={c} furigana={true} />{/if}
                      {#if c === x.mark.correct}<span class="tag">correct</span>{/if}
                      {#if c === x.mark.given && c !== x.mark.correct}<span class="tag">your answer</span>{/if}
                    </li>
                  {/each}
                </ul>
                {#if !x.mark.given}<p class="soft">You left this one blank.</p>{/if}
                {#if x.mark.review?.gist}<p class="soft"><Ja text={x.mark.review.gist} furigana={true} mixed /></p>{/if}
              </div>
            </details>
          </li>
        {/each}
      </ol>
    {/each}
  {/if}
</div>

<style>
  .plan {
    width: 100%;
    border-collapse: collapse;
    margin-bottom: 1.25rem;
  }
  .plan th,
  .plan td {
    text-align: left;
    padding: 0.5rem 1rem 0.5rem 0;
    border-bottom: 1px solid var(--rule-soft);
    vertical-align: top;
    font-variant-numeric: tabular-nums;
  }
  .plan thead th {
    color: var(--ink-soft);
    font-weight: 500;
  }
  .plan td {
    white-space: nowrap;
  }
  .parts {
    display: block;
    font-weight: 400;
  }
  .rules {
    margin: 0 0 1.5rem;
    padding-left: 1.2rem;
    max-width: 40rem;
  }
  .rules li {
    margin-bottom: 0.3rem;
  }
  .pass {
    color: var(--shu);
    font-weight: 700;
  }
  .short {
    font-weight: 700;
  }
  .between {
    display: grid;
    gap: 0.75rem;
    justify-items: start;
    padding-top: 12vh;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-top: 1rem;
  }
  .bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-bottom: 0.75rem;
    border-bottom: 1.5px solid var(--rule);
  }
  .bar .soft {
    margin-left: 0.75rem;
  }
  .clock {
    font-size: var(--step-2);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .clock.low {
    color: var(--shu);
  }
  .sheet {
    max-width: 46rem;
    margin: 1.5rem auto 0;
    min-height: 22rem;
  }
  .part {
    color: var(--ink-soft);
    margin-bottom: 1.25rem;
  }
  .part strong {
    color: var(--ink);
  }
  .context {
    padding: 0.9rem 1.2rem;
    margin-bottom: 1.25rem;
    background: var(--sheet);
    border-left: 4px solid var(--rule);
    font-size: var(--step-1);
    line-height: 2.2;
  }
  .context.notice {
    border: 1.5px solid var(--ink-soft);
    max-width: 26rem;
  }
  .context.notice p:first-child {
    font-weight: 700;
    text-align: center;
  }
  .situation {
    font-size: var(--step-1);
    margin-bottom: 1rem;
  }
  .prompt {
    font-size: var(--step-2);
    line-height: 2.2;
    margin-bottom: 1.25rem;
  }
  .audio {
    display: flex;
    align-items: center;
    gap: 1rem;
    min-height: 2.6rem;
    margin-bottom: 1.25rem;
  }
  .status {
    font-weight: 700;
  }
  .choices {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.5rem;
  }
  .choices.row {
    grid-template-columns: repeat(3, 6rem);
  }
  .choices.row.four {
    grid-template-columns: repeat(4, 6rem);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    width: 100%;
    padding: 0.6rem 1rem;
    border: 1.5px solid var(--rule);
    border-radius: 3px;
    background: var(--sheet);
    text-align: left;
    font-size: var(--step-1);
    line-height: 1.9;
  }
  .row .choice {
    justify-content: center;
    font-size: var(--step-2);
  }
  .choice:hover {
    border-color: var(--indigo);
  }
  .choice.picked {
    border-color: var(--indigo);
    box-shadow: inset 5px 0 0 var(--indigo);
    background: var(--wash);
  }
  .nav {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.75rem;
    max-width: 46rem;
    margin: 2rem auto 0;
  }
  .spacer {
    flex: 1;
  }
  .strip {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    list-style: none;
    max-width: 46rem;
    margin: 1.5rem auto 0;
    padding: 0;
  }
  .strip button {
    width: 2.1rem;
    height: 2.1rem;
    border: 1.5px solid var(--rule-soft);
    background: var(--sheet);
    color: var(--ink-soft);
    font-size: var(--step--1);
  }
  .strip button.done {
    background: var(--wash);
    border-color: var(--rule);
    color: var(--ink);
    font-weight: 700;
  }
  .strip button.here {
    border-color: var(--indigo);
    box-shadow: inset 0 -3px 0 var(--indigo);
  }
  .leave {
    max-width: 46rem;
    margin: 1.5rem auto 0;
    color: var(--ink-soft);
  }
  .verdict {
    display: flex;
    align-items: center;
    gap: 1.5rem;
    margin-bottom: 2rem;
  }
  .total {
    font-size: var(--step-1);
    margin-top: 0.4rem;
  }
  .total strong {
    font-size: var(--step-3);
  }
  .types th {
    width: 14rem;
    font-weight: 500;
  }
  .meter {
    width: 50%;
  }
  .meter span {
    display: block;
    height: 10px;
    margin-top: 0.45rem;
    min-width: 2px;
    background: var(--indigo);
    border-radius: 0 3px 3px 0;
  }
  h3 {
    margin: 1.5rem 0 0.5rem;
  }
  .review {
    margin: 0;
    padding: 0;
    list-style: none;
    counter-reset: q;
  }
  .review > li {
    border-bottom: 1px solid var(--rule-soft);
  }
  summary {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
    padding: 0.45rem 0.25rem;
    cursor: pointer;
  }
  summary:hover {
    background: var(--sheet);
  }
  .no {
    width: 1.4rem;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .tick {
    width: 1.2rem;
    text-align: center;
    color: var(--ink-soft);
    font-weight: 700;
  }
  .tick.right {
    color: var(--shu);
  }
  .peek {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .detail {
    padding: 0.5rem 0 1.25rem 4.3rem;
  }
  .detail .prompt {
    font-size: var(--step-1);
  }
  .line {
    line-height: 2.1;
  }
  .line:has(.who) {
    display: grid;
    grid-template-columns: auto 1fr;
  }
  .who {
    display: inline-block;
    width: 1.8em;
    color: var(--ink-soft);
    font-size: var(--step--1);
  }
  /* Speaker names longer than 男 and 女 (Hombre, Mujer) need a wider column. */
  .who:not(:lang(ja)) {
    width: 4.6em;
  }
  .answers {
    list-style: none;
    margin: 0.5rem 0;
    padding: 0;
    line-height: 2.1;
  }
  .answers li.right {
    color: var(--shu);
    font-weight: 700;
  }
  .answers li.yours:not(.right) {
    text-decoration: line-through;
    text-decoration-color: var(--ink-soft);
  }
  .tag {
    margin-left: 0.6rem;
    font-size: var(--step--1);
    font-weight: 500;
    text-decoration: none;
    display: inline-block;
  }
</style>
