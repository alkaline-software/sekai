<!--
  FlightSearchPanel.svelte: Svelte 5 with runes.
  Exercises: <script lang="ts"> with generics, $state/$derived/$effect/$props/$bindable,
  snippets and {@render}, {#each} with keys and destructuring, {#await},
  {#if}/{:else if}, {@html}, declaration tags with $derived, bind:, on* handlers,
  class objects, style: directives, transitions, and a <style> block with :global() and nesting.
-->
<script lang="ts" module>
  export type CabinClass = 'economy' | 'premium' | 'business' | 'first';

  export interface Flight {
    id: string;
    carrier: { code: string; name: string };
    from: string;
    to: string;
    departs: string; // ISO
    arrives: string;
    stops: Array<{ airport: string; minutes: number }>;
    price: { amount: number; currency: string };
    cabin: CabinClass;
  }

  const AIRPORTS: Record<string, string> = {
    HND: '東京 羽田 Tokyo Haneda',
    ICN: '서울 인천 Seoul Incheon',
    PVG: '上海 浦东 Shanghai Pudong',
    TPE: '台北 桃園 Taipei Taoyuan',
    CDG: 'Paris Charles-de-Gaulle',
    DXB: 'دبي Dubai',
    TLV: 'תל אביב Tel Aviv',
    MEX: 'Ciudad de México',
  };
</script>

<script lang="ts" generics="T extends Flight">
  import { fade, fly, slide } from 'svelte/transition';
  import { flip } from 'svelte/animate';
  import type { Snippet } from 'svelte';

  interface Props {
    search: (q: { from: string; to: string; date: string; cabin: CabinClass }) => Promise<T[]>;
    selected?: T | null;
    footer?: Snippet<[count: number]>;
  }

  let { search, selected = $bindable(null), footer }: Props = $props();

  let from = $state('HND');
  let to = $state('ICN');
  let date = $state(new Date(Date.now() + 864e5 * 14).toISOString().slice(0, 10));
  let cabin = $state<CabinClass>('economy');
  let maxStops = $state(1);
  let sortBy = $state<'price' | 'duration' | 'departs'>('price');
  let pending = $state<Promise<T[]> | null>(null);

  const swapped = $derived(from === to);
  const minutes = (f: Flight) => (Date.parse(f.arrives) - Date.parse(f.departs)) / 60000;

  const sorter = $derived.by(() => {
    switch (sortBy) {
      case 'price': return (a: T, b: T) => a.price.amount - b.price.amount;
      case 'duration': return (a: T, b: T) => minutes(a) - minutes(b);
      default: return (a: T, b: T) => a.departs.localeCompare(b.departs);
    }
  });

  $effect(() => {
    if (swapped) return;
    const handle = setTimeout(() => { pending = search({ from, to, date, cabin }); }, 300);
    return () => clearTimeout(handle);
  });

  function fmtTime(iso: string, tz = 'UTC') {
    return new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', timeZone: tz }).format(new Date(iso));
  }

  function fmtPrice({ amount, currency }: Flight['price']) {
    return new Intl.NumberFormat(currency === 'JPY' ? 'ja-JP' : currency === 'KRW' ? 'ko-KR' : 'en-US', { style: 'currency', currency }).format(amount);
  }

  const highlight = (text: string, q: string) =>
    q ? text.replace(new RegExp(`(${q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`, 'giu'), '<mark>$1</mark>') : text;
</script>

{#snippet airportSelect(label: string, value: string, onchange: (v: string) => void)}
  <label class="field">
    <span>{label}</span>
    <select {value} onchange={(e) => onchange(e.currentTarget.value)}>
      {#each Object.entries(AIRPORTS) as [code, name] (code)}
        <option value={code}>{code} · {name}</option>
      {/each}
    </select>
  </label>
{/snippet}

<form class="search" onsubmit={(e) => { e.preventDefault(); pending = search({ from, to, date, cabin }); }}>
  {@render airportSelect('From', from, (v) => (from = v))}
  <button type="button" class="swap" aria-label="Swap airports" onclick={() => ([from, to] = [to, from])}>⇄</button>
  {@render airportSelect('To', to, (v) => (to = v))}

  <label class="field">
    <span>Date</span>
    <input type="date" bind:value={date} min={new Date().toISOString().slice(0, 10)} />
  </label>

  <fieldset class="cabins">
    <legend>Cabin</legend>
    {#each ['economy', 'premium', 'business', 'first'] as const as c}
      <label class={{ active: cabin === c }}><input type="radio" bind:group={cabin} value={c} /> {c}</label>
    {/each}
  </fieldset>

  <label class="field">
    <span>Max stops: {maxStops === 0 ? 'nonstop' : maxStops}</span>
    <input type="range" min="0" max="3" bind:value={maxStops} />
  </label>
</form>

{#if swapped}
  <p class="warning" transition:slide>Origin and destination are the same ✈️↩️</p>
{:else if pending}
  {#await pending}
    <div class="loading" in:fade aria-busy="true">Searching {AIRPORTS[from]} → {AIRPORTS[to]}…</div>
  {:then flights}
    {const shown = $derived(flights.filter((f) => f.stops.length <= maxStops).toSorted(sorter))}
    <div class="sort" role="radiogroup" aria-label="Sort">
      {#each [['price', 'Cheapest'], ['duration', 'Fastest'], ['departs', 'Earliest']] as [key, label]}
        <button type="button" role="radio" aria-checked={sortBy === key} onclick={() => (sortBy = key as typeof sortBy)}>{label}</button>
      {/each}
    </div>
    <ul class="results">
      {#each shown as flight, i (flight.id)}
        {const dur = $derived(minutes(flight))}
        <li
          animate:flip={{ duration: 200 }}
          in:fly={{ y: 12, delay: i * 30 }}
          class={{ selected: selected?.id === flight.id }}
          style:--stripe={i % 2 ? 'var(--row-alt)' : 'transparent'}
          style:--width="{Math.min(100, dur / 6)}%"
        >
          <button type="button" onclick={() => (selected = flight)}>
            <strong>{fmtTime(flight.departs)} → {fmtTime(flight.arrives)}</strong>
            <span class="carrier">{@html highlight(flight.carrier.name, 'Air')}</span>
            <span class="duration">{Math.floor(dur / 60)}h {dur % 60}m</span>
            <span class="stops">
              {#if flight.stops.length === 0}Nonstop{:else}
                {flight.stops.length} stop{flight.stops.length > 1 ? 's' : ''}:
                {#each flight.stops as { airport, minutes: layover }, j}
                  {airport} ({layover}m){j < flight.stops.length - 1 ? ', ' : ''}
                {/each}
              {/if}
            </span>
            <span class="price">{fmtPrice(flight.price)}</span>
          </button>
        </li>
      {:else}
        <li class="empty">No flights with {maxStops} stop{maxStops === 1 ? '' : 's'} or fewer.</li>
      {/each}
    </ul>
    {@render footer?.(shown.length)}
  {:catch error}
    <p class="error" role="alert">Search failed: {error.message}</p>
  {/await}
{/if}

<style>
  .search {
    display: grid;
    grid-template-columns: 1fr auto 1fr repeat(3, auto);
    gap: 0.75rem;
    align-items: end;

    & .swap { border-radius: 50%; inline-size: 2.25rem; aspect-ratio: 1; }
  }

  .cabins label {
    text-transform: capitalize;
    &.active { font-weight: 600; color: var(--accent, #0a6cff); }
  }

  .results li {
    background: var(--stripe);
    position: relative;
    &::after {
      content: '';
      position: absolute;
      inset-block-end: 0;
      inset-inline-start: 0;
      inline-size: var(--width);
      block-size: 2px;
      background: linear-gradient(90deg, #0a6cff, #00c2a8);
    }
    &.selected { outline: 2px solid var(--accent, #0a6cff); }
  }

  :global(mark) { background: #fff3a3; padding: 0 0.1em; }
  :global([dir='rtl']) .search { direction: rtl; }
</style>
