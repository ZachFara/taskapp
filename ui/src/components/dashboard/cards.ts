import type { Component } from 'svelte';
import type { Filter, Issue, NextAction, StaleIssue } from '../../lib/bindings';
import type { Metrics } from './metrics';
import AiVsMeCard from './AiVsMeCard.svelte';
import BurnupCard from './BurnupCard.svelte';
import ByLabelCard from './ByLabelCard.svelte';
import CreatedDoneCard from './CreatedDoneCard.svelte';
import ForecastCard from './ForecastCard.svelte';
import StaleCard from './StaleCard.svelte';
import StuckCard from './StuckCard.svelte';
import SummaryCard from './SummaryCard.svelte';
import CycleTimeCard from './CycleTimeCard.svelte';
import LeadTimeCard from './LeadTimeCard.svelte';
import WipCard from './WipCard.svelte';
import ThroughputCard from './ThroughputCard.svelte';
import VelocityCard from './VelocityCard.svelte';
import CycleCard from './CycleCard.svelte';
import BlockedCard from './BlockedCard.svelte';
import FlowCard from './FlowCard.svelte';
import DeepHoursCard from './DeepHoursCard.svelte';
import ReviewCard from './ReviewCard.svelte';

export type CardProps = { metrics: Metrics; measure: 'Count' | 'Points'; filter: Filter | null; cycle: number | null; stale: StaleIssue[]; stuck: NextAction[]; lastReview: string | null; today: string; waiting: Issue[] };
import WaitingCard from './WaitingCard.svelte';

/** One entry per card; the later tickets (MIT-328 to 334) add theirs here. A card never fetches: it draws `metrics`. */
/** `empty` says a card has nothing to show; it is hidden unless Show empty cards is on. */
export const CARDS: { id: string; title: string; wide?: boolean; component: Component<CardProps>; empty?: (p: CardProps) => boolean }[] = [
  { id: 'summary', title: 'Summary', component: SummaryCard },
  { id: 'burnup', title: 'Burn-up', wide: true, component: BurnupCard },
  { id: 'cycletime', title: 'Cycle time', component: CycleTimeCard },
  { id: 'leadtime', title: 'Lead time', component: LeadTimeCard },
  { id: 'wip', title: 'Work in progress', wide: true, component: WipCard },
  { id: 'throughput', title: 'Throughput', component: ThroughputCard },
  { id: 'created-done', title: 'Created vs completed', component: CreatedDoneCard },
  { id: 'velocity', title: 'Velocity', component: VelocityCard, empty: (p) => p.metrics.velocity.length === 0 },
  { id: 'ai-vs-me', title: 'AI vs me', component: AiVsMeCard },
  { id: 'by-label', title: 'By label', component: ByLabelCard },
  { id: 'forecast', title: 'Forecast', component: ForecastCard },
  { id: 'cycle', title: 'Cycle commitment', component: CycleCard, empty: (p) => !p.metrics.cycle },
  { id: 'blocked', title: 'Blocked work', component: BlockedCard },
  { id: 'flow', title: 'Flow efficiency', component: FlowCard, empty: (p) => !p.metrics.flow || p.metrics.flow.n === 0 },
  { id: 'stale', title: 'Stale', component: StaleCard, empty: (p) => p.stale.length === 0 },
  { id: 'stuck', title: 'Stuck projects', component: StuckCard, empty: (p) => p.stuck.length === 0 },
  { id: 'deep', title: 'Deep hours', component: DeepHoursCard, empty: (p) => !p.metrics.deep || p.metrics.deep.total_hours === 0 },
  { id: 'review', title: 'Weekly review', component: ReviewCard },
  { id: 'followups', title: 'Follow-ups due', component: WaitingCard, empty: (p) => p.waiting.length === 0 },
];
