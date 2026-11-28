<script lang="ts">
  import { onMount } from 'svelte';
  import Sparkline from '../charts/Sparkline.svelte';
  import type { Day } from '../charts/geometry';
  import { progressToToday, today, trim } from './series';

  // A project's burn-up over its life, as a tiny chart on its sidebar row. One call per row, because the api has
  // no batched progress query.
  let { projectId, name }: { projectId: number; name: string } = $props();
  let days = $state<Day[]>([]);

  onMount(async () => {
    const p = await progressToToday({ Project: projectId }, 'count', 'auto', await today());
    days = p ? trim(p.days) : [];
  });
</script>

<span class="spark"><Sparkline {days} label={`${name}: scope and completed over time`} w={44} h={16} /></span>

<style>
  /* The row sits on the frame, so scope takes a faint frame ink instead of the page's muted grey. */
  .spark { --spark-scope: color-mix(in srgb, var(--frame-ink) 45%, transparent); display: flex; margin-left: auto; }
</style>
