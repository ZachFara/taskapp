// An issue's history as plain sentences: who did it, what, when. Comments join the same timeline.
import type { Change, ChangeSource, Comment, Due, Label, Status } from '../../lib/bindings';
import { PRIORITIES } from '../../lib/priority';
import type { Ctx } from '../display/types';
import { comesBackText, dateTime, humanDate, minutes } from './format';

export type Who = 'you' | 'ai' | 'imported' | 'cairn';
/** The app (and its undo) is you; the CLI and MCP agents are AI; Reminders and migrations are imports. */
export const whoOf = (s: ChangeSource): Who =>
  s === 'Cli' || s === 'Agent' ? 'ai' : s === 'RemindersImport' || s === 'Migration' ? 'imported' : s === 'System' ? 'cairn' : 'you';
export const WHO: Record<Who, string> = { you: 'You', ai: 'AI', imported: 'Imported', cairn: 'Cairn' };

/** A sentence piece: text, or a status or label drawn with its glyph. */
export type Part = string | { status: Status } | { label: Label };
/** `name`: the AI's own name ("Curia") when it gave one. */
export type Line = { key: string; at: string; who: Who; name?: string; parts: Part[]; comment?: Comment };
type By = Pick<Change, 'source' | 'agent'>;

type V = unknown;
const has = (v: V) => v !== null && v !== undefined && v !== '' && !(Array.isArray(v) && !v.length);
const show = (v: V) => (Array.isArray(v) ? v.join(', ') : typeof v === 'object' ? JSON.stringify(v) : String(v));

function sentence(c: Change, ctx: Ctx, keys: Map<number, string>): Part[][] {
  const [o, n] = [c.old_value as V, c.new_value as V];
  const named = <T extends { id: number }>(list: T[], id: V, name: (t: T) => string, gone: string) => {
    const t = list.find((x) => x.id === id);
    return t ? name(t) : gone;
  };
  const status = (id: V): Part => {
    const s = ctx.statuses.find((x) => x.id === id);
    return s ? { status: s } : 'a deleted status';
  };
  const label = (id: V): Part => {
    const l = ctx.labels.find((x) => x.id === id);
    return l ? { label: l } : 'a deleted label';
  };
  const key = (id: V) => keys.get(id as number) ?? `#${id}`;
  const prop = (k: string) => ctx.defs.find((d) => d.key === k)?.name ?? k;
  const due = (d: Due) => (d.Date !== undefined ? humanDate(d.Date) : dateTime(d.DateTime!.utc, ctx.tz, { compact: true }));
  const set = (what: string, value: () => string) => [has(n) ? `set ${what} to ${value()}` : `cleared the ${what}`];
  switch (c.field) {
    case 'status_id': return [has(o) ? ['moved it from ', status(o), ' to ', status(n)] : ['set status ', status(n)]];
    case 'title': return [[`renamed it to “${show(n)}”`]];
    case 'description': return [[!has(n) ? 'cleared the description' : !has(o) ? 'added a description' : 'edited the description']];
    case 'priority': return [[n ? `set priority to ${PRIORITIES[n as number] ?? show(n)}` : 'cleared the priority']];
    case 'project_id': return [[has(n) ? `moved it to ${named(ctx.projects, n, (p) => p.name, 'a deleted project')}` : 'took it out of its project']];
    case 'milestone_id': return [set('milestone', () => named(ctx.milestones, n, (m) => m.name, 'a deleted milestone'))];
    case 'cycle_id': return [[has(n) ? `added it to ${named(ctx.cycles, n, (y) => y.name ?? `Cycle ${y.number}`, 'a deleted cycle')}` : 'took it out of its cycle']];
    case 'parent_id': return [[has(n) ? `made it a sub-issue of ${key(n)}` : 'made it a top-level issue']];
    case 'label_ids': {
      const [a, b] = [(o ?? []) as number[], (n ?? []) as number[]];
      return [...b.filter((x) => !a.includes(x)).map((x) => ['added ', label(x)]), ...a.filter((x) => !b.includes(x)).map((x) => ['removed ', label(x)])];
    }
    case 'label': return [has(n) ? ['added ', label(n)] : ['removed ', label(o)]];
    case 'start_date': return [set('start date', () => humanDate(n as string))];
    case 'due': return [set('due date', () => due(n as Due))];
    case 'estimate_minutes': return [set('estimate', () => minutes(n as number))];
    case 'points': return [set('points', () => show(n))];
    case 'hidden_until': return [[has(n) ? `deferred it until ${comesBackText(n as string)}` : 'brought it back']];
    case 'archived_at': return [[has(n) ? 'archived it' : 'restored it']];
    case 'repeat': return [[has(n) ? `set it to repeat ${show(n)}` : 'stopped it repeating']];
    case 'waiting_on': return [[has(n) ? `marked it waiting on ${show(n)}` : 'stopped waiting on anyone']];
    case 'follow_up': return [set('follow-up', () => humanDate(show(n)))];
    case 'depth': return [set('depth', () => show(n))];
    case 'key': return [[`gave it the key ${show(n)}`]];
    case 'relation': {
      const r = (n ?? o) as { from: number; to: number; kind: string };
      return [[`${has(n) ? 'linked it' : 'removed the link'}: ${r.kind} ${key(r.from === Number(c.entity_id) ? r.to : r.from)}`]];
    }
    case 'properties': {
      const [a, b] = [(o ?? {}) as Record<string, V>, (n ?? {}) as Record<string, V>];
      return [...new Set([...Object.keys(a), ...Object.keys(b)])]
        .filter((k) => JSON.stringify(a[k]) !== JSON.stringify(b[k]))
        .map((k) => [has(b[k]) ? `set ${prop(k)} to ${show(b[k])}` : `cleared ${prop(k)}`]);
    }
  }
  if (c.field.startsWith('properties.')) {
    const k = c.field.slice('properties.'.length);
    return [[has(n) ? `set ${prop(k)} to ${show(n)}` : `cleared ${prop(k)}`]];
  }
  return [[`changed ${c.field.replace(/_id$/, '').replace(/_/g, ' ')}`]];
}

const join = (sentences: Part[][]): Part[] =>
  sentences.flatMap((s, i) => [...(i === 0 ? [] : i === sentences.length - 1 ? [' and '] : [', ']), ...s]);

// Fields the core records when it creates an issue; they read as one "created this" line.
const CREATE_FIELDS = ['title', 'key', 'project_id', 'milestone_id', 'cycle_id', 'label'];

/**
 * Newest first. Changes in a row from one author within a second are one step and one line.
 * shortcut: a step is guessed from time and author because Change does not carry its step id, so two separate
 * edits by one author within a second read as one line; add the step to Change if that ever misleads.
 */
export function timeline(changes: Change[], comments: Comment[], commentBy: Map<number, By>, ctx: Ctx, keys = new Map<number, string>()): Line[] {
  const steps: Change[][] = [];
  for (const c of [...changes].sort((a, b) => a.id - b.id)) {
    const last = steps.at(-1)?.at(-1);
    if (last && last.source === c.source && last.agent === c.agent && Date.parse(c.at) - Date.parse(last.at) < 1000) steps.at(-1)!.push(c);
    else steps.push([c]);
  }
  const lines: Line[] = steps.map((step) => {
    const created = step.some((c) => c.field === 'title' && c.old_value === null);
    const rest = created ? step.filter((c) => !(CREATE_FIELDS.includes(c.field) && c.old_value === null)) : step;
    const project = created ? step.find((c) => c.field === 'project_id' && c.new_value !== null) : undefined;
    const head: Part[][] = created ? [[`created this${project ? ` in ${ctx.projects.find((p) => p.id === project.new_value)?.name ?? 'a deleted project'}` : ''}`]] : [];
    return { key: `c${step[0].id}`, at: step[0].at, who: whoOf(step[0].source), name: step[0].agent ?? undefined, parts: join([...head, ...rest.flatMap((c) => sentence(c, ctx, keys))]) };
  });
  for (const c of comments) {
    const by = commentBy.get(c.id);
    lines.push({ key: `m${c.id}`, at: c.created_at, who: whoOf(by?.source ?? 'Ui'), name: by?.agent ?? undefined, parts: ['commented'], comment: c });
  }
  return lines.sort((a, b) => Date.parse(b.at) - Date.parse(a.at));
}
