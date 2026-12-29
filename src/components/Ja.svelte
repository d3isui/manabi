<script lang="ts">
  // Japanese text with optional furigana, from the pack's {漢字|かんじ} markup.
  // `fill` writes an answer into the blank of a drill sentence.
  import { parseRuns, type Run } from '../lib/furigana';
  import { lang } from '../lib/lang.svelte';
  import { app } from '../lib/state.svelte';

  // `mixed` is for English prose with Japanese in it: no Japanese typeface for the whole run.
  let {
    text,
    fill = undefined,
    furigana = undefined,
    mixed = false,
  }: { text: string; fill?: string; furigana?: boolean; mixed?: boolean } = $props();

  type Piece = Run & { filled?: boolean };
  const runs = $derived(
    parseRuns(text).flatMap((r): Piece[] =>
      r.blank && fill !== undefined ? parseRuns(fill).map((f) => ({ ...f, filled: true })) : [r],
    ),
  );
  const show = $derived(furigana ?? app.settings.furigana);
</script>

<span lang={mixed ? undefined : lang()} class={{ mixed }}
  >{#each runs as r}{#if r.blank}<span class="blank" aria-label="blank"></span>{:else}<span class={{ filled: r.filled, mark: r.mark }}
        >{#if r.ruby && show}<ruby>{r.text}<rt>{r.ruby}</rt></ruby>{:else}{r.text}{/if}</span
      >{/if}{/each}</span
>

<style>
  /* In English prose, keep a Japanese word from breaking across lines. */
  .mixed {
    word-break: keep-all;
  }
  .blank {
    display: inline-block;
    width: 3.2em;
    height: 1.1em;
    margin: 0 0.15em;
    vertical-align: -0.2em;
    border: 1.5px dashed var(--indigo);
    border-radius: 2px;
  }
  .mark {
    text-decoration: underline;
    text-decoration-thickness: 2px;
    text-underline-offset: 0.25em;
    text-decoration-color: var(--indigo);
  }
  .filled {
    color: var(--shu);
    border-bottom: 2px solid var(--shu);
  }
</style>
