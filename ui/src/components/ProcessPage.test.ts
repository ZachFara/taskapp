import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { flushSync, mount, unmount } from 'svelte';
import { setApi, type Api } from '../lib/api';
import { createMockApi, fixtures } from '../lib/api.mock';
import { features } from '../lib/features.svelte';
import { listCommands, type Ctx } from '../lib/commands';
import ProcessPage from './ProcessPage.svelte';
import { pick } from './settings/testing';

let live: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (live) unmount(live);
  live = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

const settle = async () => {
  for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0));
  flushSync();
};
// The owner's statuses on top of the fixtures; the first Backlog-category status plays the Inbox.
const seed = () => ({
  ...fixtures,
  statuses: [
    ...fixtures.statuses,
    ...(['Next', 'Delegated', 'Someday'] as const).map((name, i) => ({ ...fixtures.statuses[0], id: 90 + i, name, position: 90 + i, category: (['Unstarted', 'Started', 'Backlog'] as const)[i], definition: name === 'Next' ? 'You would do it this week.' : '' })),
  ],
});
async function open(api: Api) {
  setApi(api);
  live = mount(ProcessPage, { target: document.body });
  await settle();
}
const inbox = (api: Api) => api.inbox.list();
const press = async (name: string) => {
  [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => new RegExp('^' + name + '(?![a-z])').test(b.textContent?.replace(/\s+/g, ' ').trim() ?? ''))!.click();
  await settle();
};
const submit = async () => {
  document.querySelector<HTMLButtonElement>('form button[type=submit]')!.click();
  await settle();
};
const progress = () => document.querySelector('.progress')?.textContent;

describe('ProcessPage', () => {
  it('shows the oldest Inbox issue first with its position, and Skip and Back walk the list', async () => {
    const api = createMockApi(seed());
    const all = await inbox(api);
    await open(api);
    expect(progress()).toBe(`1 of ${all.length}`);
    expect(document.querySelector<HTMLInputElement>('input[aria-label=Title]')!.value).toBe(all[0].title);
    await press('Skip');
    expect(progress()).toBe(`2 of ${all.length}`);
    await press('Back');
    expect(progress()).toBe(`1 of ${all.length}`);
  });

  it('Do it now sets Done and moves on, and the issue leaves the Inbox', async () => {
    const api = createMockApi(seed());
    const [first, second] = await inbox(api);
    await open(api);
    await press('Do it now');
    expect((await api.issues.get(first.id)).completed_at).not.toBeNull();
    expect(document.querySelector<HTMLInputElement>('input[aria-label=Title]')!.value).toBe(second.title);
    expect((await inbox(api)).map((i) => i.id)).not.toContain(first.id);
  });

  it('Delegate asks who, then sets Delegated with a Waiting on comment', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    await open(api);
    await press('Delegate');
    const field = document.querySelector<HTMLInputElement>('input[aria-label="Waiting on"]')!;
    field.value = 'Sam';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    await settle();
    await submit();
    expect((await api.comments.list(first.id)).map((c) => c.body)).toEqual(['Waiting on: Sam']);
    const now = await api.issues.get(first.id);
    expect((await api.statuses.list()).find((st) => st.id === now.status_id)!.name).toBe('Delegated');
  });

  it('Defer hides the issue until the chosen day', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    await open(api);
    await press('Defer');
    await press('Next week');
    await submit();
    expect((await api.issues.get(first.id)).hidden_until).toMatch(/^\d{4}-\d\d-\d\d$/);
    expect((await inbox(api)).map((i) => i.id)).not.toContain(first.id);
  });

  it('Schedule sets the due day, and the time when given, and moves the issue out of the Inbox', async () => {
    const api = createMockApi(seed());
    const [first, second] = await inbox(api);
    await open(api);
    await press('Schedule');
    document.querySelector<HTMLInputElement>('input[type=date]')!.value = '2999-01-05';
    document.querySelector<HTMLInputElement>('input[type=date]')!.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
    await submit();
    const done = await api.issues.get(first.id);
    expect(done.due).toEqual({ Date: '2999-01-05' });
    expect((await inbox(api)).map((i) => i.id)).not.toContain(first.id);
    expect(document.querySelector('.card')!.getAttribute('aria-label')).toBe(second.key);
    await press('Schedule');
    const time = document.querySelector<HTMLInputElement>('input[type=time]')!;
    time.value = '09:30';
    time.dispatchEvent(new Event('input', { bubbles: true }));
    await submit();
    expect((await api.issues.get(second.id)).due?.DateTime?.utc).toMatch(/^\d{4}-\d\d-\d\dT\d\d:30:00Z$/);
  });

  it('N moves the issue to Next at once and keeps its project', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    await api.issues.update(first.id, { project_id: 2 });
    await open(api);
    await press('Next');
    const now = await api.issues.get(first.id);
    expect(now.project_id).toBe(2);
    expect(now.status_id).toBe(90);
  });

  it('the on-card project and next-action fields apply to Next; the flag is on only when the project has no next action', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    // Project 1 already has an open next action; project 2 has none.
    const busy = fixtures.issues.find((i) => i.project_id === 1 && i.id !== first.id && !i.archived_at && !['Completed', 'Canceled'].includes(fixtures.statuses.find((x) => x.id === i.status_id)?.category ?? ''));
    if (!busy) throw new Error('fixture needs an open issue in project 1');
    await api.projects.setNext(1, busy.id);
    await open(api);
    const box = () => document.querySelector<HTMLElement>('[role=checkbox][aria-label="Also make it the project\'s next action"]')!;
    expect(box().getAttribute('aria-checked')).toBe('false');
    await pick(document.body, 'Project', 'Website relaunch');
    expect(box().getAttribute('aria-checked')).toBe('false');
    await pick(document.body, 'Project', 'Mobile app');
    expect(box().getAttribute('aria-checked')).toBe('true');
    await press('Next');
    expect((await api.issues.get(first.id)).project_id).toBe(2);
    expect((await api.next.list()).find((n) => n.project.id === 2)?.issue?.id).toBe(first.id);
  });

  it('leaves For AI issues out, then offers them at the end', async () => {
    const api = createMockApi(seed());
    const [first, ...rest] = await inbox(api);
    const ai = await api.labels.create('For AI', 'green', null);
    await api.issues.update(first.id, { label_ids: [ai.id] });
    await open(api);
    expect(progress()).toBe(`1 of ${rest.length}`);
    expect(document.querySelector<HTMLInputElement>('input[aria-label=Title]')!.value).toBe(rest[0].title);
    for (let i = 0; i < rest.length; i++) await press('Trash');
    expect(document.body.textContent).toContain('1 For AI item is in the Inbox.');
    await press('Show them');
    expect(document.querySelector<HTMLInputElement>('input[aria-label=Title]')!.value).toBe(first.title);
  });

  it('Comment adds a comment, shows it under the issue and stays on the issue', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    await open(api);
    await press('Comment');
    const box = document.querySelector<HTMLTextAreaElement>('textarea')!;
    box.value = 'call back Friday';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await settle();
    await submit();
    expect((await api.comments.list(first.id)).map((c) => c.body)).toEqual(['call back Friday']);
    expect(document.querySelector('[aria-label=Comments]')!.textContent).toContain('call back Friday');
    expect(document.querySelector('.card')!.getAttribute('aria-label')).toBe(first.key);
    expect((await inbox(api)).map((i) => i.id)).toContain(first.id);
  });

  it('Project sets the project and stays on the issue in the Inbox', async () => {
    const api = createMockApi(seed());
    const [first] = await inbox(api);
    await open(api);
    await press('Project');
    await pick(document.body, 'Project', 'Mobile app');
    await submit();
    expect((await api.issues.get(first.id)).project_id).toBe(2);
    expect(document.querySelector('.card')!.getAttribute('aria-label')).toBe(first.key);
    expect((await inbox(api)).map((i) => i.id)).toContain(first.id);
  });

  it('Backlog asks for an optional project and moves the issue on', async () => {
    const api = createMockApi(seed());
    const [first, second] = await inbox(api);
    await open(api);
    await press('Backlog');
    await pick(document.body, 'Project', 'Mobile app');
    await submit();
    expect((await api.issues.get(first.id)).project_id).toBe(2);
    expect(document.querySelector('.card')!.getAttribute('aria-label')).toBe(second.key);
  });

  it('a refused choice shows the error and stays on the issue', async () => {
    // No status called Someday in the plain fixtures.
    const api = createMockApi(fixtures);
    await open(api);
    const before = progress();
    await press('Someday');
    expect(document.querySelector('[role=alert]')!.textContent).toContain('no status called Someday');
    expect(progress()).toBe(before);
  });

  it('ends at Inbox zero once every issue is processed', async () => {
    const api = createMockApi(seed());
    const n = (await inbox(api)).length;
    await open(api);
    for (let i = 0; i < n; i++) await press('Trash');
    expect(document.body.textContent).toContain('Inbox zero');
    expect(document.body.textContent).toContain(`You processed ${n}`);
  });

  it('skipped issues are offered again at the end instead of Inbox zero', async () => {
    const api = createMockApi(seed());
    const n = (await inbox(api)).length;
    await open(api);
    await press('Trash');
    for (let i = 1; i < n; i++) await press('Skip');
    expect(document.body.textContent).toContain('End of the list');
    await press('Go through them again');
    expect(progress()).toBe(`1 of ${n - 1}`);
  });
});

describe('ProcessPage guidance', () => {
  const extra = (names: string[]) => ({ ...seed(), statuses: [...seed().statuses, ...names.map((name, i) => ({ ...fixtures.statuses[0], id: 120 + i, name, position: 120 + i, category: 'Unstarted' as const, definition: `${name} means this.` }))] });
  const row = (name: string) => [...document.querySelectorAll('.actions li')].find((l) => l.querySelector('.name')?.textContent === name);

  it('lists each action with its key and a hint, taking a status hint from its live definition', async () => {
    await open(createMockApi(seed()));
    expect(row('Next')!.querySelector('.hint')!.textContent).toBe('You would do it this week.');
    expect(row('Someday')!.querySelector('.hint')).toBeNull();
    expect(row('Do it now')!.querySelector('.hint')!.textContent).toContain('two minutes');
    expect(row('Trash')!.querySelector('kbd')!.textContent).toMatch(/q/i);
  });

  it('offers Consideration and Reminder only when the workspace has those statuses', async () => {
    await open(createMockApi(seed()));
    expect(row('Consideration')).toBeUndefined();
    expect(row('Reminder')).toBeUndefined();
  });

  it('Consideration and Reminder set that status and move on', async () => {
    const api = createMockApi(extra(['Consideration', 'Reminder']));
    const [first, second] = await inbox(api);
    await open(api);
    expect(row('Reminder')!.querySelector('.hint')!.textContent).toBe('Reminder means this.');
    await press('Consideration');
    const now = await api.issues.get(first.id);
    expect((await api.statuses.list()).find((st) => st.id === now.status_id)!.name).toBe('Consideration');
    expect(document.querySelector('.card')!.getAttribute('aria-label')).toBe(second.key);
    await press('Reminder');
    expect((await inbox(api)).map((i) => i.id)).not.toContain(second.id);
  });
});

describe('the process_inbox switch', () => {
  const ctx = (route: string) => ({ route, selection: [], focusedIssueId: null, openIssueId: null, api: {} as Ctx['api'], navigate: () => {} }) as Ctx;
  const live = (route: string) => listCommands(ctx(route)).map((c) => c.id).filter((id) => id === 'nav.process' || id.startsWith('process.'));
  afterEach(() => (features.process_inbox = true));

  it('hides the commands when off and shows them when on', () => {
    expect(live('/')).toEqual(['nav.process']);
    expect(live('/process')).toContain('process.do');
    features.process_inbox = false;
    expect(live('/')).toEqual([]);
    expect(live('/process')).toEqual([]);
  });
});
