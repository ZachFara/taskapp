import { api } from './api';
import type { SyncState, SyncStatus } from './bindings';

export type Service = 'gcal' | 'reminders' | 'export' | 'backup';
export type Tone = 'ok' | 'off' | 'error';
export type Action = 'sync' | 'allow' | 'turnOff' | 'settings';
/** One service in the sync panel: its state, when, one sentence, and what the owner can do. `settings` is its Settings page. */
export type Row = { service: Service; name: string; tone: Tone; when: string; at: string | null; text: string; actions: Action[]; settings: string };

/** The one copy of the sync status: the footer, the panel, Sync now and the Settings pages all read it. */
export const sync = $state<{ status: SyncStatus | null; running: boolean }>({ status: null, running: false });

export const refreshSync = () => api.sync.status().then((s) => void (sync.status = s), () => {});

/** Runs every sync now; the footer says Syncing… meanwhile. */
export async function syncNow(): Promise<SyncStatus> {
  sync.running = true;
  try {
    const s = await api.sync.now();
    sync.status = s;
    return s;
  } finally {
    sync.running = false;
  }
}

const KIND = /^(not found|invalid|conflict|database error|io error): /i;
/** A stored error as a sentence: no error-kind prefix, no OS error code. */
export function plain(message: string): string {
  const s = message.replace(KIND, '').replace(/\s*\(os error \d+\)/g, '').trim();
  return s && s[0].toUpperCase() + s.slice(1);
}

// shortcut: recognised by the helper's own wording, upgrade when SyncState carries a reason.
const noAccess = (message: string) => plain(message).startsWith('Reminders access is off');

const NAMES: Record<Service, string> = { gcal: 'Google Calendar', reminders: 'Reminders import', export: 'Export', backup: 'Backups' };
const PAGES: Record<Service, string> = { gcal: 'calendar', reminders: 'reminders', export: 'export', backup: 'backups' };
const OK: Record<Service, string> = {
  gcal: 'Due-date digests on your Google calendar. Updates soon after a due date changes, and every 15 minutes.',
  reminders: 'Imports what you add to your Reminders inbox list, every 5 minutes and when the list changes.',
  export: 'Your issues as Markdown files, written every hour.',
  backup: 'A copy of the database, checked every hour.',
};
const OFF: Record<Service, string> = {
  gcal: 'Not connected. Connect it to get due-date alerts on your phone.',
  reminders: 'Not set up. Turn it on only if you capture in Reminders.',
  export: 'Not set up. Writes your issues as Markdown files, and can push them to Git.',
  backup: 'No backup yet. One is made when the app starts.',
};

/** "9:14 PM" today, "Dec 1, 9:05 AM" on another day. */
export function clock(iso: string, now = new Date()): string {
  const d = new Date(iso);
  const time = d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  return d.toDateString() === now.toDateString() ? time : `${d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}, ${time}`;
}

function row(service: Service, state: SyncState | undefined, featureOn: boolean, now: Date): Row {
  const base = { service, name: NAMES[service], at: null, settings: PAGES[service] };
  if (!featureOn || state === 'Skipped') {
    return { ...base, tone: 'off', when: 'Off', text: 'Switched off in Settings > Features.', actions: ['settings'], settings: 'features' };
  }
  if (!state || state === 'Off') return { ...base, tone: 'off', when: 'Off', text: OFF[service], actions: ['settings'] };
  if (state.Ok) return { ...base, tone: 'ok', at: state.Ok.at, when: clock(state.Ok.at, now), text: OK[service], actions: service === 'gcal' || service === 'reminders' ? ['sync', 'settings'] : ['settings'] };
  const { at, message } = state.Error!;
  if (service === 'reminders' && noAccess(message)) {
    return {
      ...base, tone: 'off', when: 'Off', actions: ['allow', 'turnOff'],
      text: 'macOS has not given Cairn access to Reminders, so nothing is imported. Turn it on only if you capture in Reminders.',
    };
  }
  let text = plain(message);
  if (!/[.!?]$/.test(text)) text += '.';
  if (!text.includes('Settings')) text += ` Check Settings > ${PAGES[service][0].toUpperCase()}${PAGES[service].slice(1)}.`;
  return { ...base, tone: 'error', at, when: clock(at, now), text, actions: ['sync', 'settings'] };
}

/** One row per service, in the order the panel shows them. A feature switched off reads as off, whatever an older status says. */
export function rows(s: SyncStatus | null, on: { gcal: boolean; reminders: boolean }, now = new Date()): Row[] {
  return (['gcal', 'reminders', 'export', 'backup'] as const).map((k) => row(k, s?.[k], k === 'gcal' || k === 'reminders' ? on[k] : true, now));
}

/** The footer's words: what broke, else when it last synced; and Reminders off when macOS gave no access. Backups alone are not "synced". */
export function summary(all: Row[], running: boolean): { tone: Tone; text: string }[] {
  if (running) return [{ tone: 'off', text: 'Syncing…' }];
  const failed = all.filter((r) => r.tone === 'error');
  const synced = all.filter((r) => r.tone === 'ok' && r.service !== 'backup').sort((a, b) => Date.parse(b.at!) - Date.parse(a.at!))[0];
  const parts: { tone: Tone; text: string }[] = [];
  if (failed.length) parts.push({ tone: 'error', text: failed.length === 1 ? `${failed[0].name} failed` : `${failed.length} syncs failed` });
  else if (synced) parts.push({ tone: 'ok', text: `Synced ${synced.when}` });
  if (all.some((r) => r.actions.includes('allow'))) parts.push({ tone: 'off', text: 'Reminders off' });
  return parts.length ? parts : [{ tone: 'off', text: 'Sync off' }];
}
