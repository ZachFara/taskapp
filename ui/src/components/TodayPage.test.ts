import { mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { setApi } from '../lib/api';
import { createMockApi } from '../lib/api.mock';
import { localDay } from '../lib/gantt';
import { addDays } from '../lib/plan';
import TodayPage from './TodayPage.svelte';

const settle = async () => {
  for (let i = 0; i < 40; i++) await new Promise((r) => setTimeout(r, 0));
  await tick();
};
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = '';
});
const today = () => localDay(new Date(), 'UTC');
const section = (name: string) => document.querySelector<HTMLElement>(`section[aria-label="${name}"]`);

async function page(prep: (api: ReturnType<typeof createMockApi>) => Promise<void> = async () => {}) {
  const api = createMockApi(undefined, 'UTC');
  // Start from an empty workspace so each test sees only its own issues.
  for (const i of await api.views.query({ filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: true })) await api.issues.archive(i.id);
  await prep(api);
  setApi(api);
  app = mount(TodayPage, { target: document.body });
  await settle();
  return api;
}

describe('the Today page', () => {
  it('says what is overdue and moves it to tomorrow from the row', async () => {
    const api = await page(async (api) => {
      await api.issues.create({ title: 'Apply for the card', due: { Date: addDays(today(), -1) } });
    });
    expect(document.querySelector('.finding')!.textContent).toBe('One of yours is overdue: Apply for the card, due yesterday. Nothing of yours is in Next.');
    const row = section('Overdue')!;
    expect(row.textContent).toContain('1 day late');
    [...row.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Tomorrow')!.click();
    await settle();
    const [issue] = (await api.views.query({ filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: false }));
    expect(issue.due).toEqual({ Date: addDays(today(), 1) });
    expect(section('Overdue')).toBeNull();
    expect(section('Coming up')!.textContent).toContain('Apply for the card');
  });

  it('the date picker saves once when the field loses focus, not on every change', async () => {
    const api = await page(async (api) => {
      await api.issues.create({ title: 'Apply for the card', due: { Date: addDays(today(), -1) } });
    });
    const input = section('Overdue')!.querySelector<HTMLInputElement>('input[type="date"]')!;
    const due = async () => (await api.views.query({ filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: false }))[0].due;
    input.focus();
    input.value = '0002-12-10';
    input.dispatchEvent(new Event('change', { bubbles: true }));
    await settle();
    expect(await due()).toEqual({ Date: addDays(today(), -1) });
    input.value = '2026-12-10';
    input.dispatchEvent(new Event('change', { bubbles: true }));
    input.blur();
    await settle();
    expect(await due()).toEqual({ Date: '2026-12-10' });
  });

  it('Done finishes an overdue issue and lists it under Done today', async () => {
    await page(async (api) => {
      await api.issues.create({ title: 'Pay rent', due: { Date: addDays(today(), -3) } });
    });
    [...section('Overdue')!.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Done')!.click();
    await settle();
    expect(section('Done today')!.textContent).toContain('Pay rent');
  });

  it('keeps For AI work out of your next actions and shows it read-only on the right', async () => {
    await page(async (api) => {
      const next = await api.statuses.create('Next', 'Unstarted', 'blue', null);
      const ai = await api.labels.create('For AI', 'green', null);
      await api.issues.create({ title: 'Mine to do', status_id: next.id });
      await api.issues.create({ title: 'Agent work', status_id: next.id, label_ids: [ai.id] });
    });
    expect(section('Your next actions')!.textContent).toContain('Mine to do');
    expect(section('Your next actions')!.textContent).not.toContain('Agent work');
    const ai = section("AI's next work")!;
    expect(ai.textContent).toContain('Agent work');
    expect(ai.querySelector('button')).toBeNull();
  });

  it('an empty Next offers the oldest Backlog issues to pick from', async () => {
    const api = await page(async (api) => {
      await api.statuses.create('Next', 'Unstarted', 'blue', null);
      await api.issues.create({ title: 'Old idea', status_id: 1 });
    });
    const card = section('Your next actions')!;
    expect(card.textContent).toContain('Nothing of yours is in Next. 1 of your issues waits in Backlog, oldest first.');
    [...card.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Pick from Backlog')!.click();
    await settle();
    [...section('Your next actions')!.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Move to Next')!.click();
    await settle();
    const next = (await api.statuses.list()).find((s) => s.name === 'Next')!;
    const [issue] = await api.views.query({ filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: false });
    expect(issue.status_id).toBe(next.id);
    expect(section('Your next actions')!.textContent).toContain('Old idea');
  });

  it('shows the Inbox count with Process', async () => {
    await page(async (api) => {
      await api.issues.create({ title: 'Captured', status_id: 1 });
    });
    const q = document.querySelector('[aria-label="Waiting on you"]')!;
    expect(q.textContent).toContain('1');
    expect(q.textContent).toContain('in the Inbox');
    expect([...q.querySelectorAll('button')].some((b) => b.textContent?.trim() === 'Process')).toBe(true);
  });

  it('counts the Inbox the way Process does: For AI items are not yours to process', async () => {
    await page(async (api) => {
      const ai = await api.labels.create('For AI', 'green', null);
      await api.issues.create({ title: 'Captured', status_id: 1 });
      await api.issues.create({ title: 'Agent work', status_id: 1, label_ids: [ai.id] });
    });
    expect(document.querySelector('[aria-label="Waiting on you"] .queue b')!.textContent).toBe('1');
  });
});
