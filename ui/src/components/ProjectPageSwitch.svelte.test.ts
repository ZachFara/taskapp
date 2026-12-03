import { afterEach, describe, expect, it, vi } from 'vitest';
import { mount, unmount } from 'svelte';
import { setApi } from '../lib/api';
import { createMockApi, fixtures } from '../lib/api.mock';
import { insightsApi } from './insights/insightsApi';
import ProjectPage from './ProjectPage.svelte';

const chart = (scope: number) => ({
  measure: 'count' as const, from: '2026-11-01', to: '2026-11-03',
  days: [1, 2, 3].map((d) => ({ date: `2026-11-0${d}`, scope: scope + d, started: 0, completed: d })),
});
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) void unmount(app);
  app = undefined;
  document.body.innerHTML = '';
  insightsApi.setSource(null);
});

describe('ProjectPage', () => {
  it('shows_the_current_projects_chart_after_a_slug_switch_and_after_issues_change', async () => {
    const [a, b] = [fixtures.projects[0], { ...fixtures.projects[0], id: 99, slug: 'other', name: 'Other' }];
    let bump = 0;
    insightsApi.setSource({
      progress: async (scope) => chart(('Project' in scope && scope.Project === 99 ? 700 : 100) + bump),
      velocity: async () => [],
    });
    const mock = createMockApi({ ...fixtures, projects: [a, b] });
    setApi(mock);
    const props = $state({ params: { slug: a.slug } });
    app = mount(ProjectPage, { target: document.body, props });
    const label = () => document.body.querySelector('[data-testid="progress"] svg')?.getAttribute('aria-label') ?? '';
    await vi.waitFor(() => expect(label()).toMatch(/scope 10\d/));
    props.params = { slug: b.slug };
    await vi.waitFor(() => expect(label()).toMatch(/scope 70\d/));
    props.params = { slug: a.slug };
    await vi.waitFor(() => expect(label()).toMatch(/scope 10\d/));
    const before = label();
    bump = 5;
    dispatchEvent(new Event('rows:changed'));
    await vi.waitFor(() => expect(label()).not.toBe(before));
  });
});
