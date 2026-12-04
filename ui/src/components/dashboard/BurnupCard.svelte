<script lang="ts">
  import ProgressChart from '../charts/ProgressChart.svelte';
  import type { CardProps } from './cards';
  import { burnupDays } from './metrics';

  // Counts, whatever the measure: the engine's scope and done_total are issue counts.
  // Days after today have no data, so the chart ends there instead of drawing flat lines to the end of the range.
  let { metrics: m, today }: CardProps = $props();
</script>

<ProgressChart days={burnupDays(m).filter((d) => d.date <= today)} measure="count" unit="issues" {today} compact />
