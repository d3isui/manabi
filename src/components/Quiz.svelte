<script lang="ts">
  // Runs a list of questions. Lessons use it to check new material (a miss
  // comes round again); reviews use it with real scheduling behind `onanswer`.
  import { tick, untrack } from 'svelte';
  import { play, sound, stop } from '../lib/audio.svelte';
  import { LAYOUT, toHangul } from '../lib/hangul';
  import { checkRomaji, matchReading, toKana } from '../lib/kana';
  import { isJapanese, isLatin, lang, who } from '../lib/lang.svelte';
  import { checkSpelling } from '../lib/spell';
  import { app } from '../lib/state.svelte';
  import Ja from './Ja.svelte';
  import Mark from './Mark.svelte';
  import Speak from './Speak.svelte';
  import Square from './Square.svelte';

  interface Summary {
    answered: number;
    correct: number;
    missed: any[];
    /** False when the learner stopped before the last question. */
    completed: boolean;
  }

  let {
    questions,
    mode,
    onanswer = undefined,
    ondone,
  }: {
    questions: any[];
    mode: 'lesson' | 'review';
    onanswer?: (q: any, grade: number) => Promise<{ requeue: boolean } | void>;
    ondone: (summary: Summary) => void;
  } = $props();

  let queue = $state<any[]>(untrack(() => [...questions]));
  const total = untrack(() => questions.length);
  let finished = $state(0);
  let phase = $state<'ask' | 'reveal' | 'feedback'>('ask');
  let input = $state('');
  let picked = $state<string | null>(null);
  let ok = $state(false);
  let busy = $state(false);
  let error = $state('');
  let field = $state<HTMLInputElement | null>(null);
  let next = $state<HTMLButtonElement | null>(null);
  /** Extra word on a typed answer: a missing accent, article or a synonym. */
  let note = $state('');

  let answered = 0;
  let correct = 0;
  const missed = new Map<string, any>();

  const q = $derived(queue[0]);
  const typed = $derived(q?.mode === 'type');
  const recall = $derived(mode === 'review' && q?.facet === 'meaning' && app.settings.meaning_mode === 'recall');
  const gloss = $derived((q?.item.meanings ?? []).join('; '));
  const write = $derived(q?.facet === 'write');
  /** A full stop to close a sentence, unless the answer brings its own. */
  const fullStop = (s: string) => (/[.!?。？！]$/.test(s) ? '' : '.');
  const language = $derived(app.overview?.pack.language_name ?? '');
  const ACCENTS = ['á', 'é', 'í', 'ó', 'ú', 'ñ', 'ü', '¿', '¡'];
  const wordSize = $derived([...(q?.item.text ?? '')].length <= 4 ? '4rem' : [...q.item.text].length <= 7 ? '2.8rem' : '2rem');
  const listen = $derived(q?.facet === 'listen');
  const passage = $derived(q?.facet === 'comprehend');
  /** A sentence that uses the word, shown once it has been answered. */
  const example = $derived(q?.kind === 'word' ? q.item.examples?.[0] : undefined);
  const LISTEN_ASK: Record<string, string> = {
    reply: 'Listen to the line and the three replies. Which reply fits?',
    say: 'Listen to the three options. Which would you say?',
    point: 'Listen for the answer to the question.',
    task: 'Listen and choose what the person will do.',
    overview: 'Listen to the end. The question and the four choices come after the talk.',
    integrated: 'Listen to the whole talk and what the people say about it, then answer the question.',
  };

  $effect(() => {
    // A listening question starts by playing its recording.
    const clip = phase === 'ask' && listen ? q.item.audio : undefined;
    const pack = q?.pack;
    if (clip) untrack(() => play(clip, pack));
  });

  /** After an answer, let the learner hear the word they just worked on. */
  function sayItem() {
    if (listen) stop();
    else if (app.settings.autoplay && q.item.audio) play(q.item.audio, q.pack);
  }

  const needsApostrophe = $derived(q?.facet === 'reading' && /ん[あいうえおやゆよ]/.test(q.answers[0]));

  $effect(() => {
    // Put the cursor where the next action is.
    if (!q) return;
    if (phase === 'ask' && typed) tick().then(() => field?.focus());
    if (phase !== 'ask') tick().then(() => next?.focus());
  });

  function submitTyped(e: Event) {
    e.preventDefault();
    if (phase !== 'ask' || !input.trim()) return;
    note = '';
    if (q.facet === 'read') {
      ok = checkRomaji(input, q.answers);
    } else if (write) {
      const c = checkSpelling(input, q.answers, q.also ?? []);
      ok = c.ok;
      note = c.note ?? '';
    } else {
      const match = matchReading(input, q.answers);
      ok = match !== null;
      input = match ?? toKana(input, true);
    }
    phase = 'feedback';
    sayItem();
  }

  function pick(choice: string) {
    if (phase !== 'ask') return;
    picked = choice;
    ok = choice === q.answers[0];
    phase = 'feedback';
    sayItem();
  }

  async function finish(grade: number) {
    if (busy || !q) return;
    busy = true;
    stop();
    error = '';
    try {
      let requeue = grade === 1;
      if (mode === 'review' && onanswer) {
        const res = await onanswer(q, grade);
        requeue = res ? res.requeue : false;
      }
      answered += 1;
      if (grade > 1) correct += 1;
      else missed.set(q.item_id, q.item);
      const [head, ...rest] = queue;
      queue = requeue ? [...rest, head] : rest;
      if (!requeue) finished += 1;
      input = '';
      note = '';
      picked = null;
      phase = 'ask';
      if (queue.length === 0) end(true);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function end(completed: boolean) {
    ondone({ answered, correct, missed: [...missed.values()], completed });
  }

  function onkey(e: KeyboardEvent) {
    if (!q || e.ctrlKey || e.metaKey || e.altKey) return;
    if (phase === 'ask') {
      if (recall && (e.key === ' ' || e.key === 'Enter')) {
        e.preventDefault();
        phase = 'reveal';
      } else if (!recall && !typed && /^[1-4]$/.test(e.key)) {
        const c = q.choices[Number(e.key) - 1];
        if (c !== undefined) pick(c);
      }
    } else if (phase === 'reveal') {
      const grade = { '1': 1, '2': 3, '3': 4, Enter: 3 }[e.key];
      if (grade) {
        e.preventDefault();
        finish(grade);
      }
    } else if (e.key === 'Enter') {
      e.preventDefault();
      finish(ok ? 3 : 1);
    }
  }
</script>

<svelte:window onkeydown={onkey} />

{#if q}
  <div class="quiz">
    <div class="meter">
      <div class="track" role="progressbar" aria-valuemin="0" aria-valuemax={total} aria-valuenow={finished}>
        <div class="fill" style="width:{(finished / total) * 100}%"></div>
      </div>
      <span class="small soft">{queue.length} left</span>
      <button class="btn plain small" onclick={() => end(false)}>{mode === 'review' ? 'End session' : 'Stop quiz'}</button>
    </div>

    {#key q.card + ':' + finished + ':' + queue.length}
      <div class="prompt">
        {#if q.facet === 'listen'}
          <p class="ask">{LISTEN_ASK[q.item.ltype]}</p>
          {#if q.item.situation}<p class="situation">{q.item.situation}</p>{/if}
          <Speak clip={q.item.audio} pack={q.pack} big label="Play the recording" />
          {#if sound.error}<p class="error" role="alert">{sound.error}</p>{/if}
        {:else if passage}
          <div class="passage">
            {#each q.item.passage as line}<p><Ja text={line} /></p>{/each}
          </div>
          <p class="question"><Ja text={q.ask.q} /></p>
        {:else if q.facet === 'drill'}
          <p class="ask">Choose what fits the blank.</p>
          <p class="sentence"><Ja text={q.drill.q} fill={phase === 'feedback' ? q.answers[0] : undefined} /></p>
        {:else}
          <p class="ask">
            {#if q.facet === 'read'}How is this read?{:else if q.facet === 'reading'}Type the reading.{:else if write}Write this in {language}.{:else}What does this mean?{/if}
          </p>
          {#if write}
            <p class="gloss">{gloss}</p>
            <p class="soft">{q.item.pos_label}</p>
          {:else if q.kind === 'word'}
            <p class="word" lang={lang()} style="font-size:{wordSize}">{q.item.text}</p>
            {#if q.item.homograph && isJapanese()}
              <p class="soft">
                {#if q.facet === 'reading'}Here it means "{gloss}".{:else}Read {q.item.reading} here.{/if}
              </p>
            {/if}
          {:else}
            <Square text={q.item.text} size={168} />
          {/if}
        {/if}
      </div>

      {#if recall}
        {#if phase === 'ask'}
          <div class="actions">
            <button class="btn" onclick={() => (phase = 'reveal')}>Show answer <kbd>Space</kbd></button>
          </div>
        {:else}
          <div class="panel">
            <div>
              <p class="answer">{gloss}</p>
              {#if q.kind === 'word' && q.item.reading !== q.item.text}<p class="soft" lang={lang()}>{q.item.reading}</p>{/if}
              {#if example}<p class="example"><Ja text={example.ja} /><span class="soft">{example.en}</span></p>{/if}
            </div>
          </div>
          <div class="actions">
            <button class="btn quiet" disabled={busy} onclick={() => finish(1)}>Forgot <kbd>1</kbd></button>
            <button class="btn" bind:this={next} disabled={busy} onclick={() => finish(3)}>Knew it <kbd>2</kbd></button>
            <button class="btn quiet" disabled={busy} onclick={() => finish(4)}>Easy <kbd>3</kbd></button>
          </div>
        {/if}
      {:else}
        {#if typed}
          <form onsubmit={submitTyped}>
            <input
              bind:this={field}
              type="text"
              class={['typed', { kana: q.facet === 'reading' }]}
              lang={q.facet === 'reading' || write ? lang() : 'en'}
              autocomplete="off"
              autocapitalize="off"
              spellcheck="false"
              placeholder={write && lang() === 'ko' ? 'type Hangul (on the Korean layout: dkssud → 안녕)' : write ? `type it in ${language}` : q.facet === 'read' ? 'romaji' : 'type romaji, get kana'}
              aria-label={write ? `The word in ${language}` : q.facet === 'read' ? 'Reading in romaji' : 'Reading in kana'}
              readonly={phase !== 'ask'}
              value={input}
              oninput={(e) => {
                const value = e.currentTarget.value;
                // A real Korean input method composes the syllable itself; leave it alone until it has.
                if (write && lang() === 'ko' && !('isComposing' in e && e.isComposing)) input = toHangul(value);
                else input = q.facet === 'reading' ? toKana(value) : value;
                e.currentTarget.value = input;
              }}
            />
            {#if phase === 'ask'}
              <button class="btn" type="submit" disabled={!input.trim()}>Check <kbd>Enter</kbd></button>
            {/if}
          </form>
          {#if phase === 'ask' && write && lang() === 'ko'}
            <details class="layout">
              <summary class="small soft">Korean keyboard layout</summary>
              {#each LAYOUT as row, r}
                <div class="krow" style="padding-left:{r * 0.9}rem">
                  {#each row as [key, jamo]}
                    <span class="kcap"><span class="latin">{key}</span><span lang="ko">{jamo}</span></span>
                  {/each}
                </div>
              {/each}
              <p class="small soft">Hold Shift on q w e r t for ㅃ ㅉ ㄸ ㄲ ㅆ, and on o p for ㅒ ㅖ.</p>
            </details>
          {/if}
          {#if phase === 'ask' && write && isLatin()}
            <div class="accents" aria-label="Letters with accents">
              {#each ACCENTS as a}
                <button
                  type="button"
                  class="key"
                  lang={lang()}
                  onmousedown={(e) => e.preventDefault()}
                  onclick={() => {
                    const el = field;
                    const at = el?.selectionStart ?? input.length;
                    const end = el?.selectionEnd ?? at;
                    input = input.slice(0, at) + a + input.slice(end);
                    tick().then(() => el?.setSelectionRange(at + a.length, at + a.length));
                  }}>{a}</button
                >
              {/each}
            </div>
          {/if}
          {#if phase === 'ask' && needsApostrophe}
            <p class="small soft tip">Type <kbd>n'</kbd> for ん when a vowel or y follows.</p>
          {/if}
        {:else}
          <ol class={['choices', { row: listen && q.item.fixed, four: listen && q.item.fixed && q.choices.length === 4 }]}>
            {#each q.choices as c, i}
              <li>
                <button
                  class={['choice', { right: phase === 'feedback' && c === q.answers[0], wrong: phase === 'feedback' && c === picked && !ok }]}
                  disabled={phase !== 'ask'}
                  onclick={() => pick(c)}
                >
                  <kbd>{i + 1}</kbd>
                  {#if listen && q.item.fixed}{:else if q.facet === 'drill' || listen || passage}<Ja text={c} />{:else}<span>{c}</span>{/if}
                </button>
              </li>
            {/each}
          </ol>
        {/if}

        {#if phase === 'feedback'}
          <div class={['panel', { miss: !ok }]} role="status">
            <Mark {ok} />
            <div>
              <p class="verdict">{ok ? 'Correct' : 'Not quite'}</p>
              {#if q.facet === 'read'}
                <p><span lang="ja">{q.item.text}</span> is read <strong>{q.answers[0]}</strong>.</p>
              {:else if q.facet === 'reading'}
                <p><span lang="ja">{q.item.text}</span> is read <strong lang="ja">{q.answers.join(' or ')}</strong>. It means "{gloss}".</p>
              {:else if write}
                <p><strong lang={lang()}>{q.answers[0]}</strong> means "{gloss}".</p>
                {#if note}<p>{note}</p>{/if}
              {:else if q.facet === 'meaning'}
                <p>
                  <span lang={lang()}>{q.item.text}</span>{#if q.kind === 'word' && q.item.reading !== q.item.text}<span lang="ja">（{q.item.reading}）</span>{/if}
                  means <strong>{gloss}</strong>.
                </p>
              {:else if listen}
                <p>{q.item.gist}</p>
              {:else if passage}
                <p>The answer is <strong><Ja text={q.answers[0]} /></strong>{fullStop(q.answers[0])}</p>
                {#if q.ask.why}<p><Ja text={q.ask.why} furigana={false} mixed /></p>{/if}
              {:else}
                <p>{q.drill.en}</p>
              {/if}
              {#if example && (q.facet === 'meaning' || q.facet === 'reading' || write)}
                <p class="example"><Ja text={example.ja} /><span class="soft">{example.en}</span></p>
              {/if}
            </div>
            {#if !listen && q.item.audio}<Speak clip={q.item.audio} pack={q.pack} label="Hear it again" />{/if}
          </div>
          {#if passage && q.item.translation}
            <div class="script">
              <p class="small soft">In English</p>
              <p>{q.item.translation}</p>
            </div>
          {/if}
          {#if listen}
            <div class="script">
              <div class="again"><Speak clip={q.item.audio} pack={q.pack} label="Play the recording again" /> <span class="small soft">What was said</span></div>
              {#each q.item.lines as l}
                <p class="line"><span class="who" lang={lang()}>{who(l.who)}</span><Ja text={l.ja} furigana={true} /></p>
              {/each}
              {#if q.item.options}
                <ol>
                  {#each q.item.options as o, i}
                    <li class={{ right: String(i + 1) === q.answers[0] }}><Ja text={o} furigana={true} /></li>
                  {/each}
                </ol>
              {/if}
            </div>
          {/if}
          <div class="actions">
            <button class="btn" bind:this={next} disabled={busy} onclick={() => finish(ok ? 3 : 1)}>Continue <kbd>Enter</kbd></button>
            {#if ok && mode === 'review'}
              <button class="btn quiet" disabled={busy} onclick={() => finish(4)}>That was easy</button>
            {:else if !ok && typed}
              <button class="btn plain" disabled={busy} onclick={() => finish(3)}>I mistyped, count it as correct</button>
            {/if}
          </div>
        {/if}
      {/if}
    {/key}
    {#if error}<p class="error" role="alert">Could not save that answer: {error}</p>{/if}
  </div>
{/if}

<style>
  .quiz {
    max-width: 36rem;
    margin: 0 auto;
  }
  .meter {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin-bottom: 3rem;
  }
  .track {
    flex: 1;
    height: 6px;
    background: var(--rule-soft);
  }
  .fill {
    height: 100%;
    background: var(--indigo);
    transition: width 0.25s ease-out;
  }
  .prompt {
    display: grid;
    justify-items: center;
    gap: 1rem;
    text-align: center;
    margin-bottom: 2rem;
  }
  .ask {
    color: var(--ink-soft);
  }
  .word {
    line-height: 1.3;
  }
  .sentence {
    font-size: var(--step-3);
    line-height: 2.1;
  }
  form {
    display: flex;
    gap: 0.75rem;
    justify-content: center;
  }
  .typed {
    width: 16rem;
    font-size: var(--step-2);
    text-align: center;
  }
  .typed:lang(ko) {
    font-family: var(--font-ko);
  }
  .gloss {
    font-size: var(--step-2);
    font-weight: 700;
    margin: 0.4rem 0 0.2rem;
  }
  .layout {
    margin-top: 0.7rem;
    text-align: left;
    display: inline-block;
  }
  .krow {
    display: flex;
    gap: 0.25rem;
    margin-top: 0.25rem;
  }
  .kcap {
    display: inline-flex;
    align-items: baseline;
    gap: 0.25rem;
    min-width: 2.4rem;
    padding: 0.15rem 0.35rem;
    border: 1px solid var(--rule);
    border-radius: 3px;
    background: var(--sheet);
  }
  .kcap .latin {
    font-size: var(--step--1);
    color: var(--ink-soft);
  }
  .accents {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0.35rem;
    margin-top: 0.6rem;
  }
  .key {
    min-width: 2.2rem;
    padding: 0.3rem 0.5rem;
    border: 1.5px solid var(--rule);
    border-radius: 3px;
    background: var(--sheet);
    color: var(--ink);
    font-size: var(--step-0);
  }
  .key:hover {
    border-color: var(--indigo);
  }
  .typed.kana {
    font-family: var(--font-ja);
    font-weight: 600;
  }
  .tip {
    text-align: center;
    margin-top: 0.75rem;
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
    justify-content: center;
  }
  .choices.row.four {
    grid-template-columns: repeat(4, 6rem);
  }
  .row .choice {
    justify-content: center;
    font-size: var(--step-2);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    width: 100%;
    padding: 0.7rem 1rem;
    border: 1.5px solid var(--rule);
    border-radius: 3px;
    background: var(--sheet);
    text-align: left;
    font-size: var(--step-1);
    color: var(--ink);
  }
  .choice:hover:enabled {
    border-color: var(--indigo);
  }
  .choice:disabled {
    cursor: default;
    color: var(--ink-soft);
  }
  .choice.right {
    border-color: var(--shu);
    color: var(--ink);
    box-shadow: inset 4px 0 0 var(--shu);
  }
  .choice.wrong {
    text-decoration: line-through;
  }
  .panel {
    display: flex;
    align-items: center;
    gap: 1.1rem;
    margin-top: 1.5rem;
    padding: 1rem 1.25rem;
    border-top: 1.5px solid var(--rule);
    border-bottom: 1.5px solid var(--rule);
  }
  .panel > :last-child:not(:nth-child(2)) {
    margin-left: auto;
  }
  .situation {
    font-size: var(--step-1);
    max-width: 28rem;
  }
  /* A reading text: set like a page of the workbook, ruled down the left. */
  .passage {
    margin: 0 0 1.5rem;
    padding: 0.6rem 0 0.6rem 1.25rem;
    border-left: 4px solid var(--rule);
    justify-self: stretch;
    text-align: left;
    font-size: var(--step-1);
    line-height: 2.3;
  }
  .passage p {
    margin: 0;
  }
  .question {
    justify-self: stretch;
    text-align: left;
    font-size: var(--step-1);
    font-weight: 700;
    line-height: 2.1;
  }
  .example {
    margin-top: 0.5rem;
    line-height: 2;
  }
  .example .soft {
    display: block;
    line-height: 1.4;
  }
  .script .small + p {
    line-height: 1.55;
  }
  .script {
    margin-top: 1rem;
    padding: 0.9rem 1.25rem;
    background: var(--sheet);
    border-left: 4px solid var(--rule);
    line-height: 2.1;
  }
  .script .again {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-bottom: 0.4rem;
    line-height: 1.4;
  }
  /* The speaker sits in its own column, so a long line wraps under the text, not the name. */
  .script .line {
    display: grid;
    grid-template-columns: auto 1fr;
  }
  .script .who {
    display: inline-block;
    width: 1.8em;
    color: var(--ink-soft);
    font-size: var(--step--1);
  }
  /* Speaker names longer than 男 and 女 (Hombre, Mujer) need a wider column. */
  .script .who:not(:lang(ja)) {
    width: 4.6em;
  }
  .script ol {
    margin: 0.4rem 0 0;
    padding-left: 3.2em;
  }
  .script li.right {
    color: var(--shu);
  }
  .panel.miss {
    background: var(--wash);
  }
  .verdict {
    font-weight: 700;
    font-size: var(--step-1);
  }
  .answer {
    font-size: var(--step-2);
    font-weight: 700;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0.75rem;
    margin-top: 1.5rem;
  }
  .error {
    margin-top: 1rem;
    color: var(--shu);
    text-align: center;
  }
</style>
