<script lang="ts">
  // The small word in the studied language that opens each page heading.
  import { deco, isLatin, lang } from '../lib/lang.svelte';

  let { key }: { key: string } = $props();
</script>

<span class={['deco', { alpha: isLatin() }]} lang={lang()}>{deco(key)}</span>

<style>
  .deco {
    margin-right: 0.3em;
  }
  .alpha {
    font-style: italic;
    font-weight: 500;
    color: var(--ink-soft);
  }
</style>
