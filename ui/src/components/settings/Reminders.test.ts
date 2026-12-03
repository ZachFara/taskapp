import { describe, expect, it } from 'vitest';
import Reminders from './Reminders.svelte';
import { mountSettings, pick, press, statusText } from './testing';

const lists = async () => [['r-1', 'Inbox'], ['r-2', 'Errands']] as [string, string][];

describe('Reminders', () => {
  it('reminders_list_picker_saves_setting', async () => {
    const { target, calls, api } = await mountSettings(Reminders, { reminders: { listLists: lists } });
    await press(target, 'Authorize');
    expect(calls).toContain('reminders.listLists');
    await pick(target, 'Inbox list', 'Errands');
    expect(await api.settings.get('reminders_list_id')).toBe('r-2');
  });

  it('says it is not set up until access is granted', async () => {
    const { target } = await mountSettings(Reminders, { reminders: { listLists: lists } });
    expect(statusText(target)).toMatch(/not set up/i);
    await press(target, 'Authorize');
    expect(statusText(target)).toMatch(/connected/i);
  });

  it('shows the error when access is refused', async () => {
    const denied = async () => {
      throw { kind: 'Denied', message: 'Reminders access was refused' };
    };
    const { target } = await mountSettings(Reminders, { reminders: { listLists: denied } });
    await press(target, 'Authorize');
    expect(target.querySelector('[role="alert"]')?.textContent).toContain('refused');
  });

  it('reads the same sync status as the footer', async () => {
    const at = new Date().toISOString();
    const status = (reminders: unknown) => ({ sync: { status: async () => ({ reminders, gcal: 'Off', export: 'Off', backup: 'Off' }) } });
    let { target } = await mountSettings(Reminders, status({ Error: { at, message: 'invalid: Reminders access is off: press Authorize in Settings > Reminders' } }));
    expect(statusText(target)).toBe('No access');
    expect(target.textContent).toContain('macOS has not given Cairn access to Reminders');
    ({ target } = await mountSettings(Reminders, status({ Ok: { at } })));
    expect(statusText(target)).toMatch(/^Connected · imported \d+:\d\d [AP]M$/);
  });

  it('a chosen list is not "Not set up"', async () => {
    const { api } = await mountSettings(Reminders);
    await api.settings.set('reminders_list_id', 'r-1');
    const { target } = await mountSettings(Reminders, { settings: { get: api.settings.get as never } });
    expect(statusText(target)).not.toMatch(/not set up/i);
  });
});
