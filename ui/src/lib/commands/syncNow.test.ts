import { describe, expect, it } from 'vitest';
import { undoToast } from '../../components/undoState.svelte';
import { setApi, type Api } from '../api';
import { createMockApi } from '../api.mock';
import { sync } from '../syncStatus.svelte';
import { listCommands, type Ctx } from './index';

const run = async (status: object) => {
  const api = createMockApi();
  api.sync.now = async () => status as Awaited<ReturnType<Api['sync']['now']>>;
  setApi(api);
  const ctx = { route: '/', selection: [], focusedIssueId: null, openIssueId: null, navigate: () => {}, api } as unknown as Ctx;
  await listCommands(ctx, { all: true }).find((c) => c.id === 'sync.now')!.run!(ctx);
  return undoToast.items.at(-1);
};

describe('sync.now', () => {
  it('is in the command menu, shows a toast, and updates the footer status', async () => {
    const at = '2026-11-27T00:00:00Z';
    const ok = { reminders: 'Off', gcal: { Ok: { at } }, export: 'Off', backup: 'Off' };
    expect(await run(ok)).toMatchObject({ label: 'Synced', tone: 'success' });
    expect(sync.status).toEqual(ok);
    const msg = 'io error: Permission denied (os error 13)';
    expect(await run({ ...ok, export: { Error: { at, message: msg } } })).toMatchObject({
      label: 'Export failed: Permission denied. Check Settings > Export.',
      tone: 'error',
    });
  });
});
