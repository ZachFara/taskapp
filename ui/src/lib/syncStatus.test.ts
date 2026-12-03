import { describe, expect, it } from 'vitest';
import type { SyncStatus } from './bindings';
import { plain, rows, summary } from './syncStatus.svelte';

const now = new Date('2026-12-02T21:30:00');
const at = (hm: string) => new Date(`2026-12-02T${hm}:00`).toISOString();
const off: SyncStatus = { reminders: 'Off', gcal: 'Off', export: 'Off', backup: 'Off' };
const on = { gcal: true, reminders: true };
const footer = (s: SyncStatus, running = false, f = on) => summary(rows(s, f, now), running).map((p) => `${p.tone}:${p.text}`);
const denied = 'invalid: Reminders access is off: press Authorize in Settings > Reminders';

describe('sync status', () => {
  it('error messages lose their kind prefix and OS error codes', () => {
    expect(plain(denied)).toBe('Reminders access is off: press Authorize in Settings > Reminders');
    expect(plain('io error: Permission denied (os error 13)')).toBe('Permission denied');
    expect(plain('database error: disk I/O error')).toBe('Disk I/O error');
  });

  it('says when it last synced, and that Reminders is off when macOS gave no access', () => {
    const s = { ...off, gcal: { Ok: { at: at('21:14') } }, export: { Ok: { at: at('20:40') } }, reminders: { Error: { at: at('21:14'), message: denied } } };
    expect(footer(s)).toEqual(['ok:Synced 9:14 PM', 'off:Reminders off']);
    const r = rows(s, on, now).find((x) => x.service === 'reminders')!;
    expect(r).toMatchObject({ tone: 'off', when: 'Off', actions: ['allow', 'turnOff'] });
    expect(r.text).toMatch(/^macOS has not given Cairn access to Reminders/);
  });

  it('is grey and says Sync off when nothing syncs; backups alone do not count as synced', () => {
    expect(footer(off)).toEqual(['off:Sync off']);
    expect(footer({ ...off, backup: { Ok: { at: at('20:00') } } })).toEqual(['off:Sync off']);
  });

  it('is red only for a sync that broke, with a plain sentence that says what to do', () => {
    const s = { ...off, gcal: { Ok: { at: at('21:14') } }, export: { Error: { at: at('20:40'), message: 'io error: Permission denied (os error 13)' } } };
    expect(footer(s)).toEqual(['error:Export failed']);
    const r = rows(s, on, now).find((x) => x.service === 'export')!;
    expect(r).toMatchObject({ tone: 'error', when: '8:40 PM' });
    expect(r.text).toBe('Permission denied. Check Settings > Export.');
    expect(footer({ ...s, backup: { Error: { at: at('20:00'), message: 'disk full' } } })).toEqual(['error:2 syncs failed']);
  });

  it('a switched-off feature is off, whatever an old status says', () => {
    const s = { ...off, reminders: { Error: { at: at('21:14'), message: denied } } };
    expect(footer(s, false, { gcal: true, reminders: false })).toEqual(['off:Sync off']);
    expect(rows({ ...off, gcal: 'Skipped' }, on, now)[0]).toMatchObject({ tone: 'off', settings: 'features' });
  });

  it('says Syncing while a sync runs, and an older time carries its day', () => {
    expect(footer(off, true)).toEqual(['off:Syncing…']);
    expect(footer({ ...off, gcal: { Ok: { at: new Date('2026-12-01T09:05:00').toISOString() } } })).toEqual(['ok:Synced Dec 1, 9:05 AM']);
  });
});
