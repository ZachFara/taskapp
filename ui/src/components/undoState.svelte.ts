import type { ErrorPayload } from '../lib/bindings';
import { type Api, api } from '../lib/api';
import { changeToasts } from '../lib/changeToasts.svelte';
import { refreshAll } from '../lib/stores.svelte';

export type UndoMsg = {
  label: string;
  tone: 'info' | 'success' | 'error';
  action?: { run: 'undo' | 'redo'; text: string };
};

// Shared by the toast host and the commands. Messages stack, newest last, at most three; each leaves on its own timer.
export const undoToast = $state<{ items: (UndoMsg & { id: number })[] }>({ items: [] });
let nextId = 0;

export function say(msg: UndoMsg, ms = 6_000) {
  const id = ++nextId;
  // One write can be announced from several places; the same message replaces its copy instead of stacking.
  const others = undoToast.items.filter((m) => m.label !== msg.label || m.tone !== msg.tone);
  undoToast.items = [...others, { ...msg, id }].slice(-3);
  setTimeout(() => dismiss(id), ms);
}

/** One message by id, or all of them (a page change clears what the page left behind). */
export function dismiss(id?: number) {
  undoToast.items = id === undefined ? [] : undoToast.items.filter((m) => m.id !== id);
}

// The backend labels a step with the command that made it. Known commands get a sentence; a label that is
// already prose ("Created ABC-25") passes through; any other command name is sentence-cased.
const STEPS: Record<string, string> = {
  issues_create: 'Created issue', issues_update: 'Updated issue', issues_bulk_update: 'Updated issues', issues_archive: 'Archived issue',
  issues_delete: 'Deleted issue', properties_set_value: 'Set property value', comments_add: 'Added comment', pins_pin: 'Pinned', pins_unpin: 'Unpinned',
  views_save: 'Changed view', views_save_project: 'Changed view', views_delete: 'Deleted view', views_create_from_template: 'Created view from template',
  folders_create: 'Create folder', folders_rename: 'Rename folder', folders_delete: 'Delete folder', folders_place: 'Move folder', folders_place_item: 'Move to folder',
  views_save_as_template: 'Saved view as template', views_reset_to_template: 'Reset view to template',
  view_templates_create: 'Created view template', view_templates_update: 'Changed view template', view_templates_delete: 'Deleted view template',
};
export function stepLabel(raw: string): string {
  if (!/^[a-z]+(_[a-z]+)+$/.test(raw)) return raw;
  const words = raw.replace(/_/g, ' ');
  return STEPS[raw] ?? words[0].toUpperCase() + words.slice(1);
}

// Named by the app after any write; the step label comes from the backend, not from the write.
// A saved view's layout, grouping, sorting and filters change as the user looks around; that is not a step to announce
// (`u` still undoes it).
// An event delete is announced by the page, with the event's name.
// The backend words every view save "Changed display of <name>"; the page announces the saves that matter (a filter
// or a rename) itself, so the generic one is dropped.
const QUIET = new Set(['views_save', 'views_save_project', 'events_delete']);
const quiet = (label: string) => QUIET.has(label) || label.startsWith('Changed display of ');

/** An undoable change the app names itself. */
export const announce = (label: string) => changeToasts.on && say({ label, tone: 'success', action: { run: 'undo', text: 'Undo' } });

// The step already on top when the page loaded. A write that leaves it unchanged (a page saving its own state on load)
// added no step, so it is not announced; the first real change, or any undo/redo, ends the guard.
// shortcut: a first write whose label equals that old step is not announced, when history ids exist compare those.
let baseline: string | null | undefined;
export const markLoaded = () => api.history.undoStatus().then((s) => (baseline = s.undo), () => {});

export async function onWrote() {
  const { undo } = await api.history.undoStatus();
  if (baseline !== undefined && undo === baseline) return;
  baseline = undefined;
  if (changeToasts.on && undo && !quiet(undo)) say({ label: stepLabel(undo), tone: 'success', action: { run: 'undo', text: 'Undo' } });
}

const message = (e: unknown, fallback: string) => (e as Partial<ErrorPayload>)?.message ?? fallback;

/** A command from a key or the palette that threw: the owner sees why nothing happened. */
export const fail = (e: unknown) => say({ label: message(e, 'That did not work'), tone: 'error' });
// "Undid: moved ABC-3 to Backlog": the step's own words, lower-cased to read as one sentence.
const named = (verb: string, label: string | null) => (label ? `${verb}: ${stepLabel(label).replace(/^./, (c) => c.toLowerCase())}` : verb);

export async function runUndo(a: Api) {
  try {
    const { undo: label } = await a.history.undoStatus();
    await a.history.undo();
    baseline = undefined;
    await refreshAll();
    say({ label: named('Undid', label), tone: 'success', action: { run: 'redo', text: 'Redo' } });
  } catch (e) {
    say({ label: message(e, 'Undo failed'), tone: 'error' });
  }
}

export async function runRedo(a: Api) {
  try {
    const { redo: label } = await a.history.undoStatus();
    await a.history.redo();
    baseline = undefined;
    await refreshAll();
    say({ label: named('Redid', label), tone: 'success', action: { run: 'undo', text: 'Undo' } });
  } catch (e) {
    say({ label: message(e, 'Redo failed'), tone: 'error' });
  }
}
