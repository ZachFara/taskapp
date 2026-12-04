import type { Issue, Label, Status } from './bindings';
import { localDay } from './gantt';
import { addDays } from './plan';
import { dayText, dueDay } from '../components/views/dates';

export type TodayLists = { overdue: Issue[]; coming: Issue[]; next: Issue[]; ai: Issue[]; done: Issue[]; backlog: Issue[] };

/** How far ahead "Coming up" looks. */
export const AHEAD = 14;

/** "For AI" is the label the owner puts on work meant for agents; that work stays out of the owner's own lists. */
export const isForAi = (labels: Label[]) => {
  const id = labels.find((l) => l.name.toLowerCase() === 'for ai')?.id;
  return (i: Issue) => id !== undefined && i.label_ids.includes(id);
};

/** The status named `name` (any case), else the first of `category`; the same choice Process Inbox makes. */
export const statusNamed = (statuses: Status[], name: string, category?: Status['category']) =>
  statuses.find((s) => s.name.toLowerCase() === name) ?? statuses.find((s) => s.category === category && s.name.toLowerCase() !== 'inbox');

/** Today's lists from every unarchived issue. Next means the status called Next or a project's flagged next action. */
export function todayLists(issues: Issue[], statuses: Status[], labels: Label[], nextIds: Set<number>, today: string, tz: string): TodayLists {
  const status = (i: Issue) => statuses.find((s) => s.id === i.status_id);
  const open = (i: Issue) => !i.archived_at && !['Completed', 'Canceled'].includes(status(i)?.category ?? '');
  const ai = isForAi(labels);
  const isNext = (i: Issue) => nextIds.has(i.id) || status(i)?.name.toLowerCase() === 'next';
  const mine = issues.filter((i) => open(i) && !ai(i));
  const due = (i: Issue) => dueDay(i, tz) ?? '';
  const byDue = (a: Issue, b: Issue) => due(a).localeCompare(due(b));
  const backlog = statusNamed(statuses, 'backlog', 'Backlog');
  return {
    overdue: mine.filter((i) => due(i) !== '' && due(i) < today).sort(byDue),
    coming: mine.filter((i) => due(i) >= today && due(i) <= addDays(today, AHEAD)).sort(byDue),
    next: mine.filter(isNext),
    ai: issues.filter((i) => open(i) && ai(i) && isNext(i)),
    done: issues.filter((i) => !i.archived_at && i.completed_at !== null && localDay(new Date(i.completed_at), tz) === today),
    backlog: mine.filter((i) => i.status_id === backlog?.id && !isNext(i)).sort((a, b) => a.created_at.localeCompare(b.created_at)),
  };
}

/** Whole days from `day` to `today`. */
export const daysLate = (day: string, today: string) => Math.round((Date.parse(today) - Date.parse(day)) / 864e5);

/** The one-sentence finding at the top of Today, with the part to show in bold. */
export function finding(l: TodayLists, today: string, tz: string): { before: string; strong: string; after: string } {
  const nextPart = l.next.length === 0 ? ' Nothing of yours is in Next.' : l.next.length === 1 ? ' One next action waits.' : ` ${l.next.length} next actions wait.`;
  if (l.overdue.length === 0) return { before: 'Nothing of yours is overdue.', strong: '', after: nextPart };
  if (l.overdue.length > 1) return { before: '', strong: `${l.overdue.length} of yours`, after: ` are overdue.${nextPart}` };
  const d = dueDay(l.overdue[0], tz)!;
  return { before: 'One of yours is overdue: ', strong: l.overdue[0].title, after: `, due ${daysLate(d, today) === 1 ? 'yesterday' : dayText(d)}.${nextPart}` };
}
