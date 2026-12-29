<script lang="ts">
  // The teacher's marks: a red circle (maru) for right, an ink cross (batsu) for wrong.
  let { ok, size = 56 }: { ok: boolean; size?: number } = $props();
</script>

<svg class={['mark', { ok }]} width={size} height={size} viewBox="0 0 60 60" aria-hidden="true">
  {#if ok}
    <path pathLength="1" d="M33 7C16 4 6 17 7 31c1 14 11 23 24 22 13-1 22-11 22-24C53 17 45 8 31 7" />
  {:else}
    <path pathLength="1" d="M13 12L47 49" />
    <path pathLength="1" d="M48 11L12 48" style="animation-delay:.14s" />
  {/if}
</svg>

<style>
  .mark {
    flex: none;
  }
  path {
    fill: none;
    stroke: var(--ink-soft);
    stroke-width: 5;
    stroke-linecap: round;
    stroke-dasharray: 1;
    stroke-dashoffset: 1;
    animation: draw 0.28s ease-out forwards;
  }
  .ok path {
    stroke: var(--shu);
  }
  @keyframes draw {
    to {
      stroke-dashoffset: 0;
    }
  }
</style>
