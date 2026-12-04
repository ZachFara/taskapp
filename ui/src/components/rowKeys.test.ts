import { type Component, flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { setApi } from '../lib/api';
import type { ViewDef } from '../lib/bindings';
import { createMockApi, fixtures } from '../lib/api.mock';
import { demoSince } from '../lib/api.mock.since';
import { addDays } from '../lib/gantt';
import { selection } from '../lib/selection.svelte';
import NextPage from './NextPage.svelte';
import PinnedPage from './PinnedPage.svelte';
import PlanPage from './PlanPage.svelte';
import ProcessPage from './ProcessPage.svelte';
import SincePage from './SincePage.svelte';
import TicklerPage from './TicklerPage.svelte';
import TodayPage from './TodayPage.svelte';
import WaitingPage from './WaitingPage.svelte';

// R2-1: pages with issue rows publish them, so j/k/x/s and the command menu reach those rows.
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  flushSync();
  document.body.innerHTML = '';
});
const settle = async () => {
  for (let i = 0; i < 30; i++) await new Promise((r) => setTimeout(r, 0));
  await tick();
};
const noView: ViewDef = { filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: false };
const today = new Date().toLocaleDateString('sv');

// eslint-disable-next-line @typescript-eslint/no-explicit-any -- any page component
async function show(page: Component<any>, api = createMockApi(fixtures), marker: string | null = '[aria-current="true"]') {
  setApi(api);
  app = mount(page, { target: document.body });
  await settle();
  const ids = selection.columns.flat();
  expect(ids.length).toBeGreaterThan(0);
  selection.move(ids, 1);
  flushSync();
  const row = marker ? document.querySelector<HTMLElement>(marker) : null;
  if (marker) expect(row, 'the focused row is marked').not.toBeNull();
  return { api, ids, row: row! };
}
const first = async (api: ReturnType<typeof createMockApi>) => (await api.views.query(noView))[0];

describe('row keys on the short issue pages', () => {
  it('Today', async () => {
    const api = createMockApi(fixtures);
    await api.issues.update((await first(api)).id, { due: { Date: addDays(today, -2) } });
    const { ids, row } = await show(TodayPage, api);
    expect(row.getAttribute('data-key')).toBeTruthy();
    expect(selection.focused).toBe(ids[0]);
  });
  it('Waiting', async () => {
    const api = createMockApi(fixtures);
    await api.issues.update((await first(api)).id, { waiting_on: 'Sam' });
    await show(WaitingPage, api);
  });
  it('Tickler', async () => {
    const api = createMockApi(fixtures);
    await api.issues.update((await first(api)).id, { hidden_until: addDays(today, 3) });
    await show(TicklerPage, api);
  });
  it('Pinned', async () => {
    const api = createMockApi(fixtures);
    await api.pins.pin('Issue', (await first(api)).key, null);
    await show(PinnedPage, api, '[data-focused="true"]');
  });
  it('Next', async () => {
    const api = createMockApi();
    const p = await api.projects.create('alpha', 'Alpha', null, null);
    await api.projects.update({ ...p, status_id: 2 });
    const i = await api.issues.create({ title: 'Call the bank', project_id: p.id } as never);
    await api.projects.setNext(p.id, i.id);
    await show(NextPage, api);
  });
  it('Plan', async () => {
    const api = createMockApi();
    await api.issues.create({ title: 'Write the report' } as never);
    await show(PlanPage, api);
  });
  it('Since you looked', async () => {
    await show(SincePage, createMockApi({ ...fixtures, since: demoSince() }));
  });
  it('Process', async () => {
    const { ids } = await show(ProcessPage, createMockApi(fixtures), null); // the card is the one row
    expect(ids).toHaveLength(1);
  });
});
