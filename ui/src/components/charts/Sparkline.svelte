<script lang="ts">
  import { scales, step, type Day } from './geometry';

  // A word-sized burn-up: scope (grey) and completed (accent) as soft steps, no axes. Fewer than two days keeps the space empty, so columns stay aligned.
  let { days, label, w = 64, h = 20 }: { days: Day[]; label: string; w?: number; h?: number } = $props();
  const paths = $derived.by(() => {
    const top = Math.max(1, ...days.map((d) => d.scope));
    const s = scales(days.length, top, { w, h, left: 1.5, right: 1.5, top: 2, bottom: 2 });
    const of = (k: 'scope' | 'completed') => step(days.map((d, i) => [s.x(i), s.y(d[k])]), 3);
    return { scope: of('scope'), completed: of('completed') };
  });
</script>

{#if days.length >= 2}
  <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={label}>
    <path class="scope" d={paths.scope} />
    <path class="completed" d={paths.completed} />
  </svg>
{:else}
  <span class="blank" style:width={`${w}px`}></span>
{/if}

<style>
  svg, .blank { display: block; flex: none; overflow: visible; }
  path { fill: none; stroke-width: 1.5; stroke-linejoin: round; stroke-linecap: round; }
  .scope { stroke: var(--spark-scope, var(--muted)); }
  .completed { stroke: var(--spark-done, var(--accent)); }
</style>
