<script lang="ts">
  import { onMount } from 'svelte';
  import Sparkline from '../charts/Sparkline.svelte';
  import type { Day } from '../charts/geometry';
  import { chartsOn } from './estimation';
  import { progressToToday, today, trim } from './series';

  // A project row's progress: the percent and its burn-up in issues (like the percent) over the project's life. One call per row, because
  // the api has no batched progress query.
  let { projectId, name, pct }: { projectId: number; name: string; pct: number } = $props();
  let days = $state<Day[]>([]);

  onMount(async () => {
    if (!(await chartsOn())) return;
    const day = await today();
    const p = await progressToToday({ Project: projectId }, 'count', 'auto', day);
    days = p ? trim(p.days) : [];
  });
</script>

<span class="pspark">
  <span class="pct">{pct}%</span>
  <Sparkline {days} label={`${name}: scope and completed over time`} w={80} h={22} />
</span>

<style>
  .pspark { display: inline-flex; align-items: center; gap: var(--s-4); }
  .pct { min-width: 4ch; font-variant-numeric: tabular-nums; }
</style>
