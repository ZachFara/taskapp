<script lang="ts">
  import { onMount } from 'svelte';
  import Sparkline from '../charts/Sparkline.svelte';
  import type { Day } from '../charts/geometry';
  import { insightsApi } from './insightsApi';

  // One past cycle's burn-up, day by day, as a word-sized chart on its row.
  let { cycleId, name }: { cycleId: number; name: string } = $props();
  let days = $state<Day[]>([]);

  onMount(async () => {
    const p = await insightsApi.progress({ Cycle: cycleId }, 'count');
    days = p?.days ?? [];
  });
</script>

<Sparkline {days} label={`${name}: scope and completed over time`} />
