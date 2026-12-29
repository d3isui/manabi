<script lang="ts">
  // The practice square from Japanese writing paper: a box with dashed centre
  // guides. It shows a character either as type or as animated stroke order.
  let {
    text,
    strokes = undefined,
    size = 120,
    animate = false,
    dim = false,
    guides = true,
  }: {
    text: string;
    strokes?: string[];
    size?: number;
    animate?: boolean;
    dim?: boolean;
    guides?: boolean;
  } = $props();

  let run = $state(0);
  const drawn = $derived(animate && !!strokes && strokes.length > 0);
  const chars = $derived([...text].length);
  const fontSize = $derived(chars <= 1 ? 76 : chars === 2 ? 46 : 30);
  // Seconds between the start of one stroke and the next.
  const per = 0.42;
</script>

{#snippet art()}
  <svg
    class={['square', { dim }]}
    width={size}
    height={size}
    viewBox="0 0 109 109"
    role={drawn ? undefined : 'img'}
    aria-label={drawn ? undefined : text}
    aria-hidden={drawn ? 'true' : undefined}
  >
    <rect class="frame" x="1" y="1" width="107" height="107" />
    {#if guides}
      <path class="guide" d="M54.5 1V108M1 54.5H108" />
    {/if}
    {#if drawn && strokes}
      {#key run}
        {#each strokes as d, i}
          <path class="stroke" {d} pathLength="1" style="animation-delay:{(0.25 + i * per).toFixed(2)}s" />
        {/each}
      {/key}
    {:else}
      <text x="54.5" y="56" font-size={fontSize} text-anchor="middle" dominant-baseline="central" lang="ja">{text}</text>
    {/if}
  </svg>
{/snippet}

{#if drawn}
  <button class="replay" aria-label="{text}: replay the stroke order" onclick={() => run++}>{@render art()}</button>
{:else}
  {@render art()}
{/if}

<style>
  .square {
    display: block;
    flex: none;
    background: var(--sheet);
  }
  .replay {
    display: block;
    flex: none;
    padding: 0;
    border: 0;
    background: none;
  }
  .frame {
    fill: none;
    stroke: var(--rule);
    stroke-width: 1.6;
  }
  .guide {
    fill: none;
    stroke: var(--rule);
    stroke-width: 0.8;
    stroke-dasharray: 2.5 3;
  }
  text {
    fill: var(--ink);
    font-family: var(--font-ja);
    font-weight: 600;
  }
  .dim text {
    fill: var(--rule);
  }
  .stroke {
    fill: none;
    stroke: var(--ink);
    stroke-width: 4;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-dasharray: 1;
    stroke-dashoffset: 1;
    animation: draw 0.4s ease-out forwards;
  }
  @keyframes draw {
    to {
      stroke-dashoffset: 0;
    }
  }
</style>
