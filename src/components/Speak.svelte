<script lang="ts">
  // A small "say it" button for one audio clip.
  import { play, sound, stop } from '../lib/audio.svelte';

  let {
    clip,
    label = 'Listen',
    big = false,
    pack = undefined,
  }: { clip: string; label?: string; big?: boolean; pack?: string } = $props();
  const on = $derived(sound.playing === clip);
</script>

<button
  class={['speak', { on, big }]}
  type="button"
  aria-label={on ? 'Stop' : label}
  title={on ? 'Stop' : label}
  onclick={(e) => {
    e.stopPropagation();
    if (on) stop();
    else play(clip, pack);
  }}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <path class="body" d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" />
    <path class="wave" d="M15 9.2c1.6 1.5 1.6 4.1 0 5.6" />
    <path class="wave far" d="M17.6 6.8c3 2.9 3 7.5 0 10.4" />
  </svg>
</button>

<style>
  .speak {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: 2rem;
    height: 2rem;
    padding: 0;
    border: 1.5px solid var(--rule);
    border-radius: 50%;
    background: var(--sheet);
    color: var(--indigo);
    vertical-align: middle;
  }
  .speak.big {
    width: 4.5rem;
    height: 4.5rem;
    border-width: 2px;
    border-color: var(--indigo);
  }
  .speak:hover {
    border-color: var(--indigo);
  }
  svg {
    width: 62%;
    height: 62%;
  }
  .body {
    fill: currentColor;
  }
  .wave {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
  .far {
    opacity: 0.35;
  }
  .on {
    background: var(--indigo);
    color: var(--on-indigo);
    border-color: var(--indigo);
  }
  .on .far {
    opacity: 1;
    animation: pulse 0.9s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.25;
    }
  }
</style>
