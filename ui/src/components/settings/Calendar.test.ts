import { describe, expect, it } from 'vitest';
import Calendar from './Calendar.svelte';
import { hasButton, mountSettings, pick, press, statusText, toggle } from './testing';

const calendars = async () => [['cal-1', 'Survey dates']] as [string, string][];

describe('Calendar', () => {
  it('calendar_picker_saves_setting', async () => {
    const { target, calls, api } = await mountSettings(Calendar, { gcal: { listCalendars: calendars } });
    await press(target, 'Connect Google Calendar');
    expect(calls).toContain('gcal.connect');
    expect(calls).toContain('gcal.listCalendars');
    expect(target.textContent).toContain('dedicated calendar');
    await pick(target, 'Calendar', 'Survey dates');
    expect(await api.settings.get('gcal_calendar_id')).toBe('cal-1');
  });

  it('the notifications switch saves gcal_enabled', async () => {
    const { target, api } = await mountSettings(Calendar);
    await toggle(target, 'Enable Google Calendar');
    expect(await api.settings.get('gcal_enabled')).toBe(true);
    expect(statusText(target)).toMatch(/not connected/i);
  });

  it('reads the same sync status as the footer: connected after a good sync, with the calendar list loaded', async () => {
    const at = new Date().toISOString();
    const { target } = await mountSettings(Calendar, {
      gcal: { listCalendars: calendars },
      sync: { status: async () => ({ reminders: 'Off', gcal: { Ok: { at } }, export: 'Off', backup: 'Off' }) },
    });
    expect(statusText(target)).toMatch(/^Connected/);
    expect(target.querySelector('[aria-label="Calendar"]')).not.toBeNull();
    expect(hasButton(target, 'Reconnect')).toBe(true);
  });

  it('a broken sync says so in plain words', async () => {
    const { target } = await mountSettings(Calendar, {
      sync: { status: async () => ({ reminders: 'Off', gcal: { Error: { at: new Date().toISOString(), message: 'invalid: token expired' } }, export: 'Off', backup: 'Off' }) },
    });
    expect(statusText(target)).toBe('Sync failed');
    expect(target.textContent).toContain('Token expired. Check Settings > Calendar.');
  });
});
