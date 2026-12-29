<script lang="ts">
  import { deco, isJapanese, isLatin, lang } from '../lib/lang.svelte';
  import { app, go, type Route } from '../lib/state.svelte';

  const links: { name: Route['name']; label: string }[] = [
    { name: 'today', label: 'Today' },
    { name: 'lessons', label: 'Lessons' },
    { name: 'review', label: 'Review' },
    { name: 'exam', label: 'Mock exam' },
    { name: 'reference', label: 'Reference' },
    { name: 'progress', label: 'Progress' },
    { name: 'settings', label: 'Settings' },
  ];
  const current = $derived(app.route.name === 'lesson' ? 'lessons' : app.route.name);
  const due = $derived(app.overview?.due_now ?? 0);
</script>

<nav class="rail" aria-label="Main">
  <div class="brand">
    <span class={['logo', { alpha: isLatin() }]} lang={lang()}>{deco('logo')}</span>
    <div>
      <strong>Manabi</strong>
      <div class="small soft">{app.overview?.pack.language_name} {app.overview?.pack.level}</div>
    </div>
  </div>
  <ul>
    {#each links.filter((l) => l.name !== 'exam' || app.overview?.has_exam) as l}
      <li>
        <button class={{ current: current === l.name, alpha: !isJapanese() }} aria-current={current === l.name ? 'page' : undefined} onclick={() => go({ name: l.name } as Route)}>
          {#if isJapanese()}
            <span class="ja" lang="ja" aria-hidden="true">{deco(l.name)}</span>
            <span>{l.label}</span>
          {:else}
            <span class="pair"><span>{l.label}</span><span class={['word', { latin: isLatin() }]} lang={lang()} aria-hidden="true">{deco(l.name)}</span></span>
          {/if}
          {#if l.name === 'review' && due > 0}<span class="due" aria-label="{due} due">{due}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .rail {
    width: var(--rail);
    flex: none;
    padding: 1.5rem 0.75rem;
    border-right: 1.5px solid var(--rule);
    background: var(--sheet);
    display: flex;
    flex-direction: column;
    gap: 1.75rem;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0 0.6rem;
    line-height: 1.2;
  }
  .brand strong {
    font-size: var(--step-1);
  }
  .logo {
    display: grid;
    place-items: center;
    width: 2.5rem;
    height: 2.5rem;
    background: var(--indigo);
    color: var(--on-indigo);
    font-size: 1.5rem;
    border-radius: 3px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  button {
    display: grid;
    grid-template-columns: 2.6rem 1fr auto;
    align-items: center;
    width: 100%;
    padding: 0.5rem 0.6rem;
    border: 0;
    border-radius: 3px;
    background: none;
    text-align: left;
    color: var(--ink-soft);
    font-weight: 500;
  }
  button:hover {
    background: var(--wash);
    color: var(--ink);
  }
  button.current {
    background: var(--wash);
    color: var(--ink);
    font-weight: 700;
    box-shadow: inset 3px 0 0 var(--indigo);
  }
  .ja {
    font-size: 0.95rem;
  }
  button.alpha {
    grid-template-columns: 1fr auto;
  }
  .pair {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }
  .word {
    font-size: var(--step--1);
    font-weight: 400;
    color: var(--ink-soft);
  }
  .word.latin {
    font-style: italic;
  }
  .logo.alpha {
    font-family: Georgia, 'Iowan Old Style', serif;
    font-style: italic;
    font-size: 1.7rem;
    padding-bottom: 0.15rem;
  }
  .due {
    min-width: 1.6rem;
    padding: 0 0.4rem;
    border-radius: 0.8rem;
    background: var(--shu);
    color: #fff;
    font-size: var(--step--1);
    font-weight: 700;
    text-align: center;
  }
</style>
