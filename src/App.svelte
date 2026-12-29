<script lang="ts">
  import { onMount } from 'svelte';
  import Rail from './components/Rail.svelte';
  import { app, init, refresh } from './lib/state.svelte';
  import Exam from './views/Exam.svelte';
  import Lesson from './views/Lesson.svelte';
  import Lessons from './views/Lessons.svelte';
  import Progress from './views/Progress.svelte';
  import Reference from './views/Reference.svelte';
  import Review from './views/Review.svelte';
  import Settings from './views/Settings.svelte';
  import Today from './views/Today.svelte';

  let systemDark = $state(false);

  onMount(() => {
    init();
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    systemDark = mq.matches;
    const onChange = (e: MediaQueryListEvent) => (systemDark = e.matches);
    mq.addEventListener('change', onChange);
    // Cards on short steps come due while the app sits open.
    const timer = setInterval(() => app.ready && refresh().catch(() => {}), 60_000);
    return () => {
      mq.removeEventListener('change', onChange);
      clearInterval(timer);
    };
  });

  $effect(() => {
    const t = app.settings.theme;
    document.documentElement.dataset.theme = t === 'system' ? (systemDark ? 'dark' : 'light') : t;
  });
</script>

{#if app.error}
  <div class="fatal">
    <h1>Manabi could not start</h1>
    <p>{app.error}</p>
    <button class="btn" onclick={() => location.reload()}>Try again</button>
  </div>
{:else if app.ready}
  <div class="shell">
    {#if !app.sitting}<Rail />{/if}
    <main>
      {#if app.route.name === 'today'}
        <Today />
      {:else if app.route.name === 'lessons'}
        <Lessons />
      {:else if app.route.name === 'lesson'}
        {#key app.route.id}<Lesson id={app.route.id} />{/key}
      {:else if app.route.name === 'review'}
        <Review />
      {:else if app.route.name === 'exam'}
        <Exam />
      {:else if app.route.name === 'reference'}
        <Reference />
      {:else if app.route.name === 'progress'}
        <Progress />
      {:else}
        <Settings />
      {/if}
    </main>
  </div>
{/if}

<style>
  .shell {
    display: flex;
    height: 100vh;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }
  .fatal {
    max-width: 32rem;
    margin: 20vh auto;
    padding: 2rem;
    display: grid;
    gap: 1rem;
    justify-items: start;
  }
</style>
