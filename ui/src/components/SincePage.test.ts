import { afterEach, describe, expect, it } from 'vitest';
import { mount, tick, unmount } from 'svelte';
import { setApi } from '../lib/api';
import { createMockApi, fixtures } from '../lib/api.mock';
import { demoSince } from '../lib/api.mock.since';
import SincePage from './SincePage.svelte';

let app: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (app) unmount(app);
  app = null;
  document.body.innerHTML = '';
});

const wait = () => new Promise((r) => setTimeout(r, 20)).then(tick);
const open = async (api: ReturnType<typeof createMockApi>) => {
  setApi(api);
  app = mount(SincePage, { target: document.body });
  await wait();
};
const button = (name: string) => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === name);
const groups = () => [...document.querySelectorAll('section.grp')].map((g) => g.getAttribute('aria-label'));

describe('SincePage', () => {
  it('reads the summary and one group per step, newest first; opening does not mark seen', async () => {
    const api = createMockApi({ ...fixtures, since: demoSince() });
    await open(api);
    expect(document.body.textContent).toContain('AI filed 7 issues');
    expect(groups()).toContain('Filed 6 issues from a plan');
    expect(groups().indexOf('Added comment')).toBeLessThan(groups().indexOf('Filed 6 issues from a plan'));
    expect((await api.history.since()).steps).toHaveLength(4);
  });

  it('Mark all seen empties the page', async () => {
    await open(createMockApi({ ...fixtures, since: demoSince() }));
    button('Mark all seen')!.click();
    await wait();
    expect(document.body.textContent).toContain('Nothing changed since');
    expect(groups()).toEqual([]);
  });

  it('Revert this batch asks first, then takes the batch out', async () => {
    const api = createMockApi({ ...fixtures, since: demoSince() });
    await open(api);
    button('Revert this batch')!.click();
    await wait();
    expect(document.body.textContent).toContain('Revert this batch?');
    // The dialog's own Revert: rows with one change have a Revert button too.
    document.querySelector<HTMLButtonElement>('.cx-dialog [data-variant="danger"]')!.click();
    await wait();
    expect(groups()).not.toContain('Filed 6 issues from a plan');
    expect((await api.issues.get(17)).archived_at).not.toBeNull();
  });
});
