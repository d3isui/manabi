<script lang="ts">
  // A round red seal, the kind pressed onto finished schoolwork. Japanese gets
  // a hanko character; other languages a rubber-stamp word.
  import { isLatin, lang } from '../lib/lang.svelte';

  let {
    kind = 'done',
    size = 64,
    faded = false,
    tilt = -8,
  }: { kind?: 'done' | 'pass'; size?: number; faded?: boolean; tilt?: number } = $props();

  const WORDS: Record<string, Record<string, string>> = {
    ja: { done: '済', pass: '合格' },
    es: { done: '✓', pass: 'Aprobado' },
    ko: { done: '완료', pass: '합격' },
  };
  const text = $derived((WORDS[lang()] ?? WORDS.ja)[kind]);
  const word = $derived(isLatin() && [...text].length > 2);
</script>

<span class={['stamp', { faded, word, alpha: isLatin(), pair: !isLatin() && [...text].length === 2 && kind === 'done' }]} style="--size:{size}px; --tilt:{tilt}deg" lang={lang()} aria-hidden="true">{text}</span>

<style>
  .stamp {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--size);
    height: var(--size);
    border: calc(var(--size) * 0.07) solid var(--shu);
    border-radius: 50%;
    color: var(--shu);
    font-family: var(--font-ja);
    font-size: calc(var(--size) * 0.5);
    line-height: 1;
    transform: rotate(var(--tilt));
  }
  .alpha {
    font-family: Georgia, 'Iowan Old Style', serif;
    font-weight: 700;
  }
  .word {
    font-size: calc(var(--size) * 0.16);
    text-transform: uppercase;
    letter-spacing: 0.08em;
  }
  /* Two Hangul syllables in a small seal: a little smaller so they fit. */
  .pair {
    font-size: calc(var(--size) * 0.34);
  }
  .faded {
    border-color: var(--rule-soft);
    border-style: dashed;
    border-width: 1.5px;
    color: transparent;
    transform: none;
  }
</style>
