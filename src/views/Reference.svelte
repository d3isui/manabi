<script lang="ts">
  import Deco from '../components/Deco.svelte';
  import { isJapanese, lang } from '../lib/lang.svelte';
  import { bare } from '../lib/spell';
  // The reference shelves: everything in the course, browsable at any time.
  import ItemView from '../components/ItemView.svelte';
  import Square from '../components/Square.svelte';
  import { call } from '../lib/api';
  import { app, go } from '../lib/state.svelte';

  const ALL_TABS = [
    { id: 'char', label: 'Kana' },
    { id: 'glyph', label: 'Kanji' },
    { id: 'word', label: 'Words' },
    { id: 'grammar', label: 'Grammar' },
  ];
  // Kana and kanji shelves only exist for Japanese.
  const TABS = $derived(
    isJapanese() ? ALL_TABS : lang() === 'ko' ? [{ id: 'char', label: 'Hangul' }, ...ALL_TABS.slice(2)] : ALL_TABS.slice(2),
  );
  const STATUS: Record<string, string> = {
    new: 'Not learned yet',
    learning: 'Learning',
    young: 'Learned',
    mature: 'Known well',
  };

  const tab = $derived((app.route.name === 'reference' && app.route.tab) || TABS[0].id);
  const selected = $derived(app.route.name === 'reference' ? app.route.item : undefined);

  let cache = $state<Record<string, any[]>>({});
  let detail = $state<any>(null);
  let error = $state('');
  let script = $state<'hiragana' | 'katakana'>('hiragana');
  let query = $state('');

  const items = $derived(cache[tab] ?? []);

  $effect(() => {
    const kind = tab;
    if (cache[kind]) return;
    call('items', { pack: app.pack, kind })
      .then((list) => (cache[kind] = list))
      .catch((e) => (error = String(e)));
  });

  $effect(() => {
    const id = selected;
    if (!id) {
      detail = null;
      return;
    }
    call('item', { pack: app.pack, item: id })
      .then((v) => (detail = v))
      .catch((e) => (error = String(e)));
  });

  const open = (id: string) => go({ name: 'reference', tab, item: id });
  const close = () => go({ name: 'reference', tab });

  // Kana laid out by row, the way the charts on classroom walls are.
  const kanaRows = $derived.by(() => {
    const rows: { row: string; items: any[] }[] = [];
    for (const it of items.filter((i) => i.script === script)) {
      const last = rows[rows.length - 1];
      if (last && last.row === it.row) last.items.push(it);
      else rows.push({ row: it.row, items: [it] });
    }
    return rows;
  });

  const kanjiGroups = $derived.by(() => {
    const groups: { lesson: string; items: any[] }[] = [];
    for (const it of items) {
      const last = groups[groups.length - 1];
      if (last && last.lesson === it.lesson) last.items.push(it);
      else groups.push({ lesson: it.lesson, items: [it] });
    }
    return groups;
  });

  const words = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    // English matches at the start of a word, so "eat" does not find "weather".
    const english = (m: string) => (' ' + m.toLowerCase().replace(/[^a-z0-9']+/g, ' ')).includes(' ' + q);
    // Spanish matches without accents too, so "manana" finds "mañana".
    const word = (t: string) => t.includes(q) || (!isJapanese() && bare(t.toLowerCase()).includes(bare(q)));
    return items.filter((w) => word(w.text) || w.reading.includes(q) || w.meanings.some(english));
  });
</script>

<div class="page wide">
  <header class="page-head">
    <div>
      <h1><Deco key="reference" /> Reference</h1>
      <p class="soft">Pale entries are ones you have not met in a lesson yet.</p>
    </div>
  </header>

  <div class="tabs" role="tablist">
    {#each TABS as t}
      <button role="tab" aria-selected={t.id === tab} onclick={() => go({ name: 'reference', tab: t.id })}>{t.label}</button>
    {/each}
  </div>
  {#if error}<p role="alert">Could not load this shelf: {error}</p>{/if}

  <div class={['shelf', { split: !!selected }]}>
    <div class="list">
      {#if tab === 'char'}
        <div class="switch" role="group" aria-label="Script">
          <button class={['btn', { quiet: script !== 'hiragana' }]} onclick={() => (script = 'hiragana')}>Hiragana</button>
          <button class={['btn', { quiet: script !== 'katakana' }]} onclick={() => (script = 'katakana')}>Katakana</button>
        </div>
        {#each kanaRows as r (r.row + script)}
          <div class="kana-row">
            {#each r.items as it (it.id)}
              <button class={['cell', { on: it.id === selected }]} title={STATUS[it.status]} onclick={() => open(it.id)}>
                <Square text={it.text} size={58} dim={it.status === 'new'} guides={false} />
                <span class="small soft">{it.roman[0]}</span>
              </button>
            {/each}
          </div>
        {/each}
      {:else if tab === 'glyph'}
        {#each kanjiGroups as g (g.lesson)}
          <div class="kana-row wrap">
            {#each g.items as it (it.id)}
              <button class={['cell', { on: it.id === selected }]} title={STATUS[it.status]} onclick={() => open(it.id)}>
                <Square text={it.text} size={58} dim={it.status === 'new'} guides={false} />
                <span class="small soft">{it.meanings[0]}</span>
              </button>
            {/each}
          </div>
        {/each}
      {:else if tab === 'word'}
        <input type="search" placeholder="Search {app.overview?.pack.language_name ?? 'Japanese'} or English" aria-label="Search words" bind:value={query} />
        <p class="small soft count">{words.length} {words.length === 1 ? 'word' : 'words'}</p>
        <ul class="rows">
          {#each words as w (w.id)}
            <li>
              <button class={['row', { on: w.id === selected, new: w.status === 'new' }]} onclick={() => open(w.id)}>
                <span class="t" lang={lang()}>{w.text}</span>
                <span class="r soft" lang={lang()}>{w.reading === w.text ? '' : w.reading}</span>
                <span class="m">{w.meanings.join('; ')}</span>
              </button>
            </li>
          {:else}
            <li class="soft none">No word matches "{query}". {isJapanese() ? 'Try the reading in kana or a shorter English word.' : 'Try a shorter word.'}</li>
          {/each}
        </ul>
      {:else}
        <ul class="rows">
          {#each items as g (g.id)}
            <li>
              <button class={['row grammar', { on: g.id === selected, new: g.status === 'new' }]} onclick={() => open(g.id)}>
                <span class="t">{g.text}</span>
                <span class="m soft">{g.summary}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    {#if selected && detail}
      <aside class="detail" aria-label="Details">
        <div class="bar">
          <span class="small soft">{STATUS[detail.status]}</span>
          <button class="btn plain small" onclick={close}>Close</button>
        </div>
        {#if detail.kind === 'grammar'}<h2>{detail.text}</h2>{/if}
        {#key detail.id}<ItemView item={detail} onopen={(id) => go({ name: 'reference', tab, item: id })} />{/key}
        {#if detail.lesson}
          <p class="from small soft">
            Taught in
            <button class="inline" onclick={() => go({ name: 'lesson', id: detail.lesson.id })}>{detail.lesson.title}</button>
          </p>
        {/if}
      </aside>
    {/if}
  </div>
</div>

<style>
  .shelf.split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(20rem, 26rem);
    gap: 2rem;
    align-items: start;
  }
  .switch {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 1.25rem;
  }
  .kana-row {
    display: flex;
    gap: 4px;
    margin-bottom: 4px;
  }
  .kana-row.wrap {
    flex-wrap: wrap;
    margin-bottom: 1.25rem;
  }
  .cell {
    display: grid;
    justify-items: center;
    gap: 0.1rem;
    width: 66px;
    padding: 4px 4px 2px;
    border: 0;
    background: none;
    overflow: hidden;
  }
  .cell span {
    max-width: 100%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .cell:hover,
  .cell.on {
    background: var(--wash);
  }
  .cell.on {
    box-shadow: inset 0 -3px 0 var(--indigo);
  }
  input[type='search'] {
    width: min(100%, 24rem);
  }
  .count {
    margin: 0.5rem 0;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr) minmax(0, 1.7fr);
    gap: 0.75rem;
    align-items: baseline;
    width: 100%;
    padding: 0.4rem 0.5rem;
    border: 0;
    border-bottom: 1px solid var(--rule-soft);
    background: none;
    text-align: left;
  }
  .row.grammar {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr);
  }
  .row:hover,
  .row.on {
    background: var(--sheet);
  }
  .row.on {
    box-shadow: inset 3px 0 0 var(--indigo);
  }
  .row .t {
    font-size: var(--step-1);
    font-weight: 700;
  }
  .row.new .t {
    color: var(--ink-soft);
    font-weight: 500;
  }
  .row.new .t:lang(ja) {
    font-weight: 600;
  }
  .none {
    padding: 1rem 0;
  }
  .detail {
    position: sticky;
    top: 1.5rem;
    padding: 1rem 1.25rem 1.5rem;
    border: 1.5px solid var(--rule);
    background: var(--paper);
    max-height: calc(100vh - 3rem);
    overflow-y: auto;
  }
  .bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
  }
  .detail h2 {
    margin-bottom: 0.75rem;
  }
  .from {
    margin-top: 1.5rem;
  }
  .inline {
    border: 0;
    padding: 0;
    background: none;
    color: var(--indigo);
    text-decoration: underline;
  }
</style>
