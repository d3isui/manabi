<script lang="ts">
  // Everything worth knowing about one item. Used when a lesson introduces it
  // and again in the reference shelves.
  import { lang } from '../lib/lang.svelte';
  import Ja from './Ja.svelte';
  import Speak from './Speak.svelte';
  import Square from './Square.svelte';

  let { item, big = false, onopen = undefined }: { item: any; big?: boolean; onopen?: (id: string) => void } = $props();
  const size = $derived(big ? 220 : 160);
  const okurigana = (r: string) => r.split('.');
  // Long words step down in size so they stay on one line.
  const wordSize = $derived([...(item.text ?? '')].length <= 4 ? '4rem' : [...item.text].length <= 7 ? '2.8rem' : '2rem');
</script>

{#if item.kind === 'char'}
  <div class="lead">
    <Square text={item.text} strokes={item.strokes} animate {size} />
    <div>
      <p class="reading">{item.roman[0]} {#if item.audio}<Speak clip={item.audio} label="Hear {item.text}" />{/if}</p>
      <p class="soft">{item.script === 'hiragana' ? 'Hiragana' : item.script === 'hangul' ? 'Hangul' : 'Katakana'}</p>
      {#if item.strokes}<p class="small soft">Press the square to watch the strokes again.</p>{/if}
      {#if item.roman.length > 1}<p class="small soft">Also accepted when typing: {item.roman.slice(1).join(', ')}</p>{/if}
    </div>
  </div>
{:else if item.kind === 'glyph'}
  <div class="lead">
    <Square text={item.text} strokes={item.strokes} animate {size} />
    <div>
      <p class="reading">{item.meanings.join(', ')}</p>
      <dl>
        {#if item.on.length}
          <dt>On reading</dt>
          <dd lang="ja">{item.on.join('、')}</dd>
        {/if}
        {#if item.kun.length}
          <dt>Kun reading</dt>
          <dd lang="ja">
            {#each item.kun as r, i}{#if i}、{/if}{okurigana(r)[0]}{#if okurigana(r)[1]}<span class="oku">{okurigana(r)[1]}</span>{/if}{/each}
          </dd>
        {/if}
        <dt>Strokes</dt>
        <dd>{item.stroke_count}</dd>
      </dl>
    </div>
  </div>
  {#if item.word_list?.length}
    <h3>Words that use it</h3>
    <ul class="words">
      {#each item.word_list as w}
        <li>
          {#if onopen}
            <button class="link" lang="ja" onclick={() => onopen?.(w.id)}>{w.text}</button>
          {:else}
            <span lang="ja">{w.text}</span>
          {/if}
          <span class="soft" lang="ja">{w.reading}</span>
          <span>{w.meanings.join('; ')}</span>
        </li>
      {/each}
    </ul>
  {/if}
{:else if item.kind === 'word'}
  <div class="word">
    <p class="text" lang={lang()} style="font-size:{wordSize}">{item.text}</p>
    {#if item.reading !== item.text.replace('～', '')}
      <p class="kana" lang="ja">{item.reading}{#if item.alt_readings}<span class="soft">、{item.alt_readings.join('、')}</span>{/if}</p>
    {/if}
    {#if item.audio}<p class="say"><Speak clip={item.audio} label="Hear {item.text}" /></p>{/if}
    <p class="reading">{item.meanings.join('; ')}</p>
    <p class="soft">{item.pos_label}</p>
    {#if item.note}<p class="note">{item.note}</p>{/if}
  </div>
  {#if item.examples?.length}
    <h3>In a sentence</h3>
    <ul class="examples">
      {#each item.examples as ex}
        <li>
          <p class="ex"><Ja text={ex.ja} /> {#if ex.audio}<Speak clip={ex.audio} label="Hear this sentence" />{/if}</p>
          <p class="soft">{ex.en}</p>
        </li>
      {/each}
    </ul>
  {/if}
  {#if item.glyphs?.length}
    <h3>Kanji in this word</h3>
    <ul class="words">
      {#each item.glyphs as g}
        <li>
          {#if onopen}
            <button class="link" lang="ja" onclick={() => onopen?.(g.id)}>{g.text}</button>
          {:else}
            <span lang="ja">{g.text}</span>
          {/if}
          <span>{g.meanings.join(', ')}</span>
        </li>
      {/each}
    </ul>
  {/if}
{:else if item.kind === 'grammar'}
  <article class="grammar">
    <p class="pattern"><Ja text={item.pattern} furigana={true} mixed /></p>
    {#each item.explanation as para}
      <p class="para"><Ja text={para} furigana={true} mixed /></p>
    {/each}
    <h3>Examples</h3>
    <ul class="examples">
      {#each item.examples as ex}
        <li>
          <p class="ex"><Ja text={ex.ja} /> {#if ex.audio}<Speak clip={ex.audio} label="Hear this sentence" />{/if}</p>
          <p class="soft">{ex.en}</p>
        </li>
      {/each}
    </ul>
  </article>
{/if}

<style>
  .note {
    margin-top: 0.6rem;
    max-width: 34rem;
  }
  .lead {
    display: flex;
    gap: 1.75rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .reading {
    font-size: var(--step-2);
    font-weight: 700;
    line-height: 1.25;
    margin-bottom: 0.35rem;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.2rem 1rem;
    margin: 0.75rem 0 0;
  }
  dt {
    color: var(--ink-soft);
  }
  dd {
    margin: 0;
  }
  .oku {
    color: var(--ink-soft);
  }
  h3 {
    margin: 1.75rem 0 0.5rem;
  }
  .words {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .words li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 0.9rem;
    align-items: baseline;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--rule-soft);
  }
  .words li > :first-child {
    font-size: var(--step-1);
    min-width: 4.5rem;
  }
  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--indigo);
    text-align: left;
    text-decoration: underline;
    text-decoration-color: var(--rule);
    text-underline-offset: 0.2em;
  }
  .word .text {
    line-height: 1.3;
  }
  .say {
    margin-bottom: 0.6rem;
  }
  .word .kana {
    font-size: var(--step-2);
    margin-bottom: 0.75rem;
  }
  .pattern {
    padding: 0.8rem 1rem;
    border-left: 4px solid var(--indigo);
    background: var(--sheet);
    font-size: var(--step-1);
    font-weight: 500;
    line-height: 2;
  }
  .para {
    margin-top: 1rem;
    line-height: 1.9;
  }
  .examples {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .examples li {
    padding: 0.7rem 0;
    border-bottom: 1px solid var(--rule-soft);
  }
  .ex {
    font-size: var(--step-2);
    line-height: 2;
  }
</style>
