import type { Component } from 'svelte';
import ArchivePage from '../components/ArchivePage.svelte';
import DecisionsPage from '../components/DecisionsPage.svelte';
import GoalPage from '../components/GoalPage.svelte';
import GoalsPage from '../components/GoalsPage.svelte';
import DashboardPage from '../components/dashboard/DashboardPage.svelte';
import CyclesPage from '../components/CyclesPage.svelte';
import FocusPage from '../components/FocusPage.svelte';
import IssueDetail from '../components/IssueDetail.svelte';
import NextPage from '../components/NextPage.svelte';
import TicklerPage from '../components/TicklerPage.svelte';
import WaitingPage from '../components/WaitingPage.svelte';
import PlanPage from '../components/PlanPage.svelte';
import ProcessPage from '../components/ProcessPage.svelte';
import ReviewPage from '../components/ReviewPage.svelte';
import SincePage from '../components/SincePage.svelte';
import PinnedPage from '../components/PinnedPage.svelte';
import ProjectPage from '../components/ProjectPage.svelte';
import ProjectsPage from '../components/ProjectsPage.svelte';
import TodayPage from '../components/TodayPage.svelte';
import ViewsPage from '../components/ViewsPage.svelte';
import EventPage from '../components/events/EventPage.svelte';
import EventsPage from '../components/events/EventsPage.svelte';
import Settings from '../components/settings/Settings.svelte';
import GanttView from '../components/views/GanttView.svelte';
import ViewPage from './ViewPage.svelte';
import DesignGallery from './DesignGallery.svelte';

export const routes: { pattern: string; component: Component }[] = [
  // The app window opens on '/', which App sends on to the launch page; the route never shows itself.
  { pattern: '/today', component: TodayPage },
  { pattern: '/view/:id', component: ViewPage },
  { pattern: '/view/:id/:layout', component: ViewPage },
  { pattern: '/issue/:key', component: IssueDetail },
  { pattern: '/focus/:key', component: FocusPage },
  { pattern: '/project/:slug', component: ProjectPage },
  { pattern: '/projects/timeline', component: GanttView },
  { pattern: '/pinned', component: PinnedPage },
  { pattern: '/archive', component: ArchivePage },
  { pattern: '/cycles', component: CyclesPage },
  { pattern: '/dashboard', component: DashboardPage },
  { pattern: '/decisions', component: DecisionsPage },
  { pattern: '/goals', component: GoalsPage },
  { pattern: '/goal/:id', component: GoalPage },
  { pattern: '/next', component: NextPage },
  { pattern: '/waiting', component: WaitingPage },
  { pattern: '/since', component: SincePage },
  { pattern: '/tickler', component: TicklerPage },
  { pattern: '/events', component: EventsPage },
  { pattern: '/event/:id', component: EventPage },
  { pattern: '/settings/:section', component: Settings },
  { pattern: '/process', component: ProcessPage },
  { pattern: '/review', component: ReviewPage },
  { pattern: '/plan', component: PlanPage },
  { pattern: '/projects', component: ProjectsPage },
  { pattern: '/views', component: ViewsPage },
  // The design gallery is for development only; a shipped app has no route to it.
  ...(import.meta.env.DEV ? [{ pattern: '/design', component: DesignGallery }] : []),
];

/** The first route whose pattern fits `path`, with its `:name` segments as params. */
export function matchRoute(path: string) {
  const parts = path.split('/');
  for (const { pattern, component } of routes) {
    const want = pattern.split('/');
    if (want.length !== parts.length) continue;
    const params: Record<string, string> = {};
    const ok = want.every((w, i) => {
      if (w.startsWith(':')) return (params[w.slice(1)] = decodeURIComponent(parts[i])) !== '';
      return w === parts[i];
    });
    if (ok) return { component, params };
  }
  return null;
}

export function navigate(path: string, replace = false) {
  history[replace ? 'replaceState' : 'pushState'](null, '', path);
  dispatchEvent(new PopStateEvent('popstate'));
}
