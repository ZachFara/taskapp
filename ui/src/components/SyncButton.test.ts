import { mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { setApi, type Api } from '../lib/api';
import { createMockApi } from '../lib/api.mock';
import type { SyncStatus } from '../lib/bindings';
import { features } from '../lib/features.svelte';
import SyncButton from './SyncButton.svelte';

const settle = async () => {
  for (let i = 0; i < 5; i++) await new Promise((r) => setTimeout(r, 0));
  await tick();
};
const at = new Date().toISOString();
const denied: SyncStatus = {
  reminders: { Error: { at, message: 'invalid: Reminders access is off: press Authorize in Settings > Reminders' } },
  gcal: { Ok: { at } },
  export: 'Off',
  backup: { Ok: { at } },
};

let app: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (app) unmount(app);
  app = null;
  document.body.innerHTML = '';
  features.reminders = true;
});

async function open(status: SyncStatus, edit: (api: Api, calls: string[]) => void = () => {}) {
  const api = createMockApi();
  const calls: string[] = [];
  let current = status;
  api.sync.status = async () => current;
  api.sync.now = async () => {
    calls.push('sync.now');
    return current;
  };
  edit(api, calls);
  setApi(api);
  app = mount(SyncButton, { target: document.body });
  await settle();
  return { api, calls, set: (s: SyncStatus) => (current = s) };
}
const footer = () => document.querySelector('.sync-btn')!.textContent!.replace(/\s+/g, ' ').trim();
async function press(text: string) {
  const b = [...document.querySelectorAll('button')].find((x) => x.textContent?.trim() === text);
  if (!b) throw new Error(`no button "${text}"`);
  b.click();
  await settle();
}

describe('SyncButton', () => {
  it('reads Synced and Reminders off, and the panel offers access or turning the import off', async () => {
    await open(denied);
    expect(footer()).toMatch(/^Synced \d+:\d\d [AP]M\s*·\s*Reminders off$/);
    expect(document.querySelector('.dot.error')).toBeNull();
    await press(footer());
    const row = document.querySelector('[data-service="reminders"]')!;
    expect(row.textContent).toContain('macOS has not given Cairn access to Reminders');
    expect([...row.querySelectorAll('button')].map((b) => b.textContent?.trim())).toEqual(['Allow access', 'Turn off Reminders import']);
  });

  it('Allow access asks macOS through the list read, then syncs', async () => {
    const { calls } = await open(denied, (api, calls) => {
      api.reminders.listLists = async () => {
        calls.push('reminders.listLists');
        return [['1', 'Inbox']];
      };
    });
    await press(footer());
    await press('Allow access');
    expect(calls).toEqual(['reminders.listLists', 'sync.now']);
  });

  it('Turn off Reminders import switches the feature off and the footer stops mentioning it', async () => {
    const { api } = await open(denied);
    await press(footer());
    await press('Turn off Reminders import');
    expect(await api.settings.get('feature_reminders')).toBe(false);
    expect(footer()).not.toContain('Reminders off');
  });

  it('refreshes when a background sync writes the status', async () => {
    const { set } = await open({ reminders: 'Off', gcal: 'Off', export: 'Off', backup: 'Off' });
    expect(footer()).toBe('Sync off');
    set({ ...denied, reminders: 'Off', gcal: { Error: { at, message: 'Google Calendar disconnected. Reconnect in Settings.' } } });
    dispatchEvent(new Event('rows:changed'));
    await settle();
    expect(footer()).toBe('Google Calendar failed');
    expect(document.querySelector('.dot.error')).not.toBeNull();
  });
});
