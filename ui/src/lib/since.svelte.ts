import { api } from './api';
import type { Issue, SinceReport, SinceStep } from './bindings';

// shortcut: the plain-words sentences here are this page's own; fold them into the Activity renderer once it has them.

/** How many issues AI touched since the marker: the sidebar count. */
export const sinceCount = $state({ n: 0 });

export const touched = (r: SinceReport) => new Set(r.steps.flatMap((s) => [...s.created, ...s.changed, ...s.commented])).size;

export async function loadSince() {
  try {
    sinceCount.n = touched(await api.history.since());
  } catch {
    /* the count is a hint; the page shows the error */
  }
}

const n = (k: number, noun: string) => `${k} ${noun}${k === 1 ? '' : 's'}`;
const list = (parts: string[]) => (parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`);

/** "7:00 PM", or "Nov 28, 7:00 PM" when it is not today, in the workspace zone. */
export function timeText(at: string, tz: string, now = new Date()) {
  const d = new Date(at);
  const day = (x: Date) => x.toLocaleDateString('en-US', { timeZone: tz });
  const time = d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit', timeZone: tz });
  return day(d) === day(now) ? time : `${d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', timeZone: tz })}, ${time}`;
}

/** "7:00 PM to now, 3 h". */
export function windowText(since: string, now: Date, tz: string) {
  const min = Math.max(0, Math.round((now.getTime() - new Date(since).getTime()) / 60_000));
  const span = min < 60 ? `${min} min` : min < 48 * 60 ? `${Math.floor(min / 60)} h` : `${Math.floor(min / 1440)} d`;
  return `${timeText(since, tz, now)} to now, ${span}`;
}

/** Who did the steps: the AI's name when all of them gave the same one, else "AI". */
export const whoDid = (steps: SinceStep[]) => {
  const names = new Set(steps.map((s) => s.agent));
  return names.size === 1 ? ([...names][0] ?? 'AI') : 'AI';
};

/** The page's one sentence: what AI did, and how many of its issues wait in the Inbox (`inbox`: ids there now). */
export function summary(r: SinceReport, inbox: Set<number>, tz = 'UTC') {
  if (!r.steps.length) return `Nothing changed since ${timeText(r.since, tz)}.`;
  const created = r.steps.flatMap((s) => s.created);
  const createdSet = new Set(created);
  const changed = new Set(r.steps.flatMap((s) => s.changed).filter((i) => !createdSet.has(i)));
  const comments = r.steps.reduce((k, s) => k + s.commented.length, 0);
  const projects = new Set(r.issues.filter((i) => createdSet.has(i.id) && i.project_id !== null).map((i) => i.project_id)).size;
  const parts = [
    ...(created.length ? [`filed ${n(created.length, 'issue')}${projects ? ` in ${n(projects, 'project')}` : ''}`] : []),
    ...(changed.size ? [`changed ${n(changed.size, 'issue')}`] : []),
    ...(comments ? [`left ${n(comments, 'comment')}`] : []),
  ];
  const waiting = needsYou(r, inbox).length;
  const ask = waiting ? ` ${waiting} landed in your Inbox and need${waiting === 1 ? 's' : ''} a decision.` : '';
  return `${whoDid(r.steps)} ${parts.length ? list(parts) : 'changed settings'}.${ask}`;
}

/** Issues AI filed that sit in the Inbox now. */
export const needsYou = (r: SinceReport, inbox: Set<number>) => {
  const ids = new Set(r.steps.flatMap((s) => s.created).filter((i) => inbox.has(i)));
  return r.issues.filter((i) => ids.has(i.id));
};

/** A batch in one line: "Filed 19 issues: 1 in Next, 18 in Backlog. Commented on 5 of them." */
export function receipt(s: SinceStep, issues: Map<number, Issue>, statusNames: Map<number, string>) {
  const where = new Map<string, number>();
  for (const id of s.created) {
    const name = statusNames.get(issues.get(id)?.status_id ?? -1) ?? 'Archive';
    where.set(name, (where.get(name) ?? 0) + 1);
  }
  const at = [...where].sort((a, b) => b[1] - a[1]).map(([name, k]) => `${k} in ${name}`).join(', ');
  const on = new Set(s.commented.filter((i) => s.created.includes(i))).size;
  return `Filed ${n(s.created.length, 'issue')}${at ? `: ${at}` : ''}.${on ? ` Commented on ${on} of them.` : ''}`;
}
