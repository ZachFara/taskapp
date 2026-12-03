<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '../../ui/Button.svelte';
  import ChartTable from './ChartTable.svelte';
  import EmptyChart from './EmptyChart.svelte';
  import { localX } from '../../ui/anchor';
  import { fit } from './fit';
  import { area, band, niceTicks, scales, spread, step, summary, timed, todayIndex, xLabels, type Day, type Step } from './geometry';

  // Burn-up: scope (grey), started (light accent) and done (accent over a faint area) as soft steps, Linear's look.
  // `kind="stacked"` shows the same three numbers as bands. `days` is null while loading.
  let {
    days,
    steps,
    nowHour = 0,
    measure,
    unit,
    kind = 'burnup',
    today,
    ideal = false,
    compact = false,
    format = (n: number) => String(Math.round(n * 10) / 10),
  }: {
    days: Day[] | null;
    /** One point per change, so the lines rise when the work happened; without it each day is one point. */
    steps?: Step[];
    /** Hours into today, for the Today line. */
    nowHour?: number;
    measure: string;
    unit: string;
    kind?: 'burnup' | 'stacked';
    today?: string;
    ideal?: boolean;
    compact?: boolean;
    format?: (n: number) => string;
  } = $props();

  let width = $state(0);
  let hover = $state<number | null>(null);
  let table = $state(false);

  const w = $derived(width || 480);
  const h = $derived(compact ? 120 : 190);
  const R = 4; // corner radius of the soft steps
  const box = $derived({ w, h, left: 32, right: compact ? 60 : 76, top: 14, bottom: 22 });
  const list = $derived(days ?? []);
  const empty = $derived(list.length < 2 || list.every((d) => d.scope === 0));
  const ticks = $derived(niceTicks(Math.max(0, ...list.map((d) => d.scope)), compact ? 3 : 4));
  const top = $derived(ticks.at(-1)!);
  const s = $derived(scales(list.length, top, box));
  const base = $derived(s.y(0));
  const mark = $derived(todayIndex(list, today));
  // Only what has happened is drawn after the fact: after today there is no data, so the actual lines stop there.
  const at = $derived(steps?.length && mark !== null ? Math.min(list.length - 1, mark + nowHour / 24) : (mark ?? list.length - 1));
  // shortcut: 40px is a guess at the label's width; the label goes right of the line when it would reach the y ticks.
  const nearStart = $derived(s.x(at) - box.left < 40);
  const all = $derived(timed(list, steps));
  const live = $derived.by(() => {
    const kept = all.filter((p) => p.at <= at);
    return [...kept, { ...(kept.at(-1) ?? all[0]), at }];
  });
  const pts = (from: typeof all, pick: (d: Day) => number) => from.map((d) => [s.x(d.at), s.y(pick(d))] as [number, number]);
  const scope = $derived(pts([...all, { ...all.at(-1)!, at: list.length - 1 }], (d) => d.scope));
  const started = $derived(pts(live, (d) => d.started));
  const done = $derived(pts(live, (d) => d.completed));
  // About one label per 64 px of plot, so a narrow panel does not run them together.
  const labels = $derived(xLabels(list.length, Math.max(2, Math.floor((w - box.left - box.right) / 64))));

  const end = $derived(live.at(-1)!);
  const marks = $derived.by(() => {
    if (!end) return [];
    const raw = [
      { text: `Scope ${format(list.at(-1)!.scope)}`, y: s.y(list.at(-1)!.scope), x: s.x(list.length - 1), tone: 'scope' },
      ...(compact ? [] : [{ text: `Started ${format(end.started)}`, y: s.y(end.started), x: s.x(at), tone: 'started' }]),
      { text: `Done ${format(end.completed)}`, y: s.y(end.completed), x: s.x(at), tone: 'done' },
    ];
    const ys = spread(raw.map((m) => m.y + 4), 13);
    return raw.map((m, i) => ({ ...m, y: ys[i] }));
  });
  const idealEnd = $derived(list.length ? list.at(-1)!.scope : 0);

  function move(e: PointerEvent) {
    const frac = localX(e, e.currentTarget as Element) / (w - box.left - box.right);
    hover = Math.min(list.length - 1, Math.max(0, Math.round(frac * (list.length - 1))));
  }
  const tip = $derived(hover === null ? null : list[hover]);
  const said = $derived(tip ? `${tip.date.slice(5)}: scope ${format(tip.scope)}, started ${format(tip.started)}, done ${format(tip.completed)}` : '');

  // The arrow-key commands (defs/insights/chart.day.*) say which way to go; only the chart that has focus moves.
  let svg = $state<SVGSVGElement>();
  onMount(() => {
    const go = (e: Event) => {
      if (!svg?.contains(document.activeElement)) return;
      const by = (e as CustomEvent<number>).detail;
      hover = hover === null ? list.length - 1 : Math.min(list.length - 1, Math.max(0, hover + by));
    };
    addEventListener('command:chart.day', go);
    return () => removeEventListener('command:chart.day', go);
  });
</script>

{#if days === null || empty}
  <EmptyChart loading={days === null} height={compact ? 64 : 120} />
{:else}
  <figure use:fit={(w) => (width = w)}>
    <div class="plot">
      <svg bind:this={svg} data-chart tabindex="0" width={w} height={h} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={summary(list, unit)} onblur={() => (hover = null)}>
        {#each ticks as t, i (t)}
          <line class={i === 0 ? 'base' : 'grid'} x1={box.left} x2={w - box.right} y1={s.y(t)} y2={s.y(t)} />
          <text class="tick" x={box.left - 6} y={s.y(t) + 4} text-anchor="end">{format(t)}</text>
        {/each}
        {#each labels as i (i)}
          <text class="tick" x={s.x(i)} y={h - 5} text-anchor={i === 0 ? 'start' : i === list.length - 1 ? 'end' : 'middle'}>{list[i].date.slice(5)}</text>
        {/each}

        {#if kind === 'stacked'}
          <path class="band b-done" d={band(done, done.map(([x]) => [x, base]))} />
          <path class="band b-started" d={band(started, done)} />
          <path class="band b-rest" d={band(pts(live, (d) => d.scope), started)} />
        {:else}
          {#if ideal}
            <line class="ideal" x1={s.x(0)} y1={base} x2={s.x(list.length - 1)} y2={s.y(idealEnd)} />
            <text class="tick" x={s.x(Math.round((list.length - 1) * 0.6))} y={s.y(idealEnd * 0.6) - 6} text-anchor="middle">Ideal</text>
          {/if}
          <path class="scope" d={step(scope, R)} />
          <path class="completed-area" d={area(done, base, (p) => step(p, R))} />
          <path class="started" d={step(started, R)} />
          <path class="completed" d={step(done, R)} />
        {/if}

        {#if mark !== null}
          <line class="today" x1={s.x(at)} x2={s.x(at)} y1={box.top - 4} y2={base} />
          <text class="today-label" x={s.x(at) + (nearStart ? 4 : -4)} y={box.top + 4} text-anchor={nearStart ? 'start' : 'end'}>Today</text>
        {/if}
        {#if hover !== null}<line class="guide" x1={s.x(hover)} x2={s.x(hover)} y1={box.top} y2={base} />{/if}
        {#each marks as m (m.tone)}<text class={`end-label ${m.tone}`} x={m.x + 6} y={m.y}>{m.text}</text>{/each}
        <rect class="hit" x={box.left} y="0" width={w - box.left - box.right} height={h} role="presentation" onpointermove={move} onpointerleave={() => (hover = null)} />
      </svg>
      {#if tip && hover !== null}
        <div class="tip" aria-hidden="true" class:flip={s.x(hover) > w / 2} style:left={`${s.x(hover)}px`}>{said}</div>
      {/if}
      <div class="said" role="status">{said}</div>
    </div>
    {#if !compact}
      <div class="more"><Button aria-pressed={table} onclick={() => (table = !table)}>{table ? 'Hide table' : 'View as table'}</Button></div>
      {#if table}
        <ChartTable caption={`Progress in ${unit}`} head={['Day', 'Scope', 'Started', 'Completed']} rows={list.map((d) => [d.date, format(d.scope), format(d.started), format(d.completed)])} />
      {/if}
    {/if}
  </figure>
{/if}

<style>
  figure { margin: 0; display: grid; gap: var(--s-4); min-width: 0; }
  .plot { position: relative; }
  svg { display: block; overflow: visible; }
  .grid { stroke: var(--border); stroke-width: 1; }
  .base { stroke: var(--control); stroke-width: 1.5; }
  .tick { fill: var(--muted); font-size: var(--fs-xs); font-variant-numeric: tabular-nums; }
  .scope { fill: none; stroke: var(--muted); stroke-width: 2; stroke-linejoin: round; }
  .completed { fill: none; stroke: var(--accent); stroke-width: 2; stroke-linejoin: round; }
  .completed-area { fill: var(--accent); fill-opacity: 0.14; stroke: none; }
  .started { fill: none; stroke: var(--accent); stroke-opacity: 0.45; stroke-width: 1.5; stroke-linejoin: round; }
  .ideal { stroke: var(--muted); stroke-width: 1; stroke-dasharray: 4 4; }
  .today { stroke: var(--signal); stroke-width: 1; }
  .today-label { stroke: var(--chart-bg, var(--sheet)); stroke-width: 3px; paint-order: stroke; fill: var(--signal); font-size: var(--fs-xs); font-weight: 600; }
  .guide { stroke: var(--control); stroke-width: 1; }
  .band { stroke: var(--sheet); stroke-width: 1.5; }
  .b-done { fill: var(--accent); }
  .b-started { fill: var(--accent); fill-opacity: 0.4; }
  .b-rest { fill: var(--active); }
  .end-label { stroke: var(--chart-bg, var(--sheet)); stroke-width: 3px; paint-order: stroke; font-size: var(--fs-xs); font-weight: 600; font-variant-numeric: tabular-nums; fill: var(--muted); }
  .end-label.scope { fill: var(--ink); }
  .end-label.done { fill: var(--accent); }
  .hit { fill: transparent; }
  .tip { position: absolute; top: 0; padding: var(--s-2) var(--s-4); background: var(--card); border: 1px solid var(--border); border-radius: var(--r-sm); color: var(--ink); font-size: var(--fs-xs); font-variant-numeric: tabular-nums; pointer-events: none; white-space: nowrap; }
  .tip.flip { transform: translateX(-100%); }
  .more { display: flex; }
  svg:focus-visible { outline: 2px solid var(--focus, var(--accent)); outline-offset: 2px; }
  .said { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
