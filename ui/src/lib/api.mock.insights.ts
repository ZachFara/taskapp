// Port of crates/core/src/insights.rs: progress rebuilt from the change history, one local day at a time.
import type { Change, Issue, Measure, ProgressSeries, ProgressStep, Status, VelocityPeriod } from './bindings';

type Cat = Status['category'];
type Timeline = {
  created: string; cat0: Cat; cat: [string, Cat][]; value0: number; value: [string, number][];
  /** In the scope's cycle (always true for other scopes), and the days it only carries work finished before the cycle. */
  member0: boolean; member: [string, boolean][]; carried: [string, string] | null;
};

export const MAX_DAYS = 1100;
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
export const addDays = (date: string, n: number) => {
  const d = new Date(`${date}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + n);
  return d.toISOString().slice(0, 10);
};
export const localDay = (iso: string, tz: string) => new Date(iso).toLocaleDateString('sv', { timeZone: tz });
const iso = (iso: string) => new Date(iso).toISOString();
const wall = (ms: number, tz: string) => new Date(ms).toLocaleString('sv', { timeZone: tz }).replace(' ', 'T');
/** The instant a local day starts in `tz`. */
const midnight = (day: string, tz: string) => {
  const want = Date.parse(`${day}T00:00:00Z`);
  let t = want;
  for (let k = 0; k < 2; k++) t -= Date.parse(`${wall(t, tz)}Z`) - want;
  return t;
};

const latest = <T>(initial: T, events: [string, T][], day: string): T => [...events].reverse().find(([d]) => d <= day)?.[1] ?? initial;
const num = (v: unknown) => (typeof v === 'number' ? v : 0);

export function timelines(issues: Issue[], changes: Change[], statuses: Status[], measure: Measure, tz: string, cycle?: { id: number; start: string }, exact = false): Timeline[] {
  // `exact` keys every change by its instant instead of its local day, for the per-change steps.
  const key = (at: string) => (exact ? iso(at) : localDay(at, tz));
  const open = exact && cycle ? new Date(midnight(cycle.start, tz) + 1).toISOString() : null;
  const cat = (id: number): Cat => statuses.find((s) => s.id === id)?.category ?? 'Backlog';
  const field = { points: 'points', time: 'estimate_minutes', count: '' }[measure];
  const mine = changes
    .filter((c) => c.entity === 'issue' && (c.field === 'status_id' || c.field === 'cycle_id' || c.field === 'key' || c.field === field))
    .sort((a, b) => Date.parse(a.at) - Date.parse(b.at) || a.id - b.id);
  return issues.map((i) => {
    const of = (f: string) => mine.filter((c) => c.entity_id === String(i.id) && c.field === f);
    // Creation records its rows (the key last) first: they are the starting state, not a move (core: insights::timeline_of).
    const made = of('key')[0]?.id ?? -Infinity;
    const [status, value, moves] = [of('status_id'), of(field), of('cycle_id').filter((c) => c.id > made)];
    const inCycle = (v: unknown) => !cycle || v === cycle.id;
    const cats: [string, Cat][] = status.flatMap((c) => (typeof c.new_value === 'number' ? [[key(c.at), cat(c.new_value)] as [string, Cat]] : []));
    const cat0 = cat(typeof status[0]?.old_value === 'number' ? status[0].old_value : i.status_id);
    const before = cycle ? latest(cat0, cats, exact ? new Date(midnight(cycle.start, tz) - 1).toISOString() : addDays(cycle.start, -1)) : null;
    const current = measure === 'points' ? (i.points ?? 0) : measure === 'time' ? (i.estimate_minutes ?? 0) : 1;
    return {
      created: key(i.created_at),
      cat0,
      cat: cats,
      member0: inCycle(moves.length ? moves[0].old_value : i.cycle_id),
      member: moves.map((c) => [key(c.at), inCycle(c.new_value)] as [string, boolean]),
      carried: cycle && before === 'Completed' ? [open ?? cycle.start, cats.find(([d]) => d >= (open ?? cycle.start))?.[0] ?? '9999-12-31'] : null,
      value0: value.length ? num(value[0].old_value) : current,
      value: value.map((c) => [key(c.at), num(c.new_value)] as [string, number]),
    };
  });
}

function at(t: Timeline, day: string): [number, number, number] {
  if (day < t.created || (t.carried && t.carried[0] <= day && day < t.carried[1]) || !latest(t.member0, t.member, day)) return [0, 0, 0];
  const v = latest(t.value0, t.value, day);
  switch (latest(t.cat0, t.cat, day)) {
    case 'Canceled': return [0, 0, 0];
    case 'Completed': return [v, v, v];
    case 'Started': return [v, v, 0];
    default: return [v, 0, 0];
  }
}
export const totals = (tls: Timeline[], day: string): [number, number, number] =>
  tls.reduce<[number, number, number]>((a, t) => { const b = at(t, day); return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]; }, [0, 0, 0]);

/** First creation to last status or value change; today when there are no issues. */
export function activity(tls: Timeline[], today: string): [string, string] {
  if (!tls.length) return [today, today];
  const days = tls.flatMap((t) => [t.created, ...t.cat.map((e) => e[0]), ...t.value.map((e) => e[0])]);
  return [tls.map((t) => t.created).sort()[0], days.sort().at(-1)!];
}

const STEP_DAYS = 45;
/** The totals when the range opens, then just after each change in it (ranges under 45 days only). */
function steps(exact: Timeline[], tz: string, from: string, to: string): ProgressStep[] {
  const [lo, hi] = [midnight(from, tz), midnight(addDays(to, 1), tz)];
  const moments = [...new Set(exact.flatMap((t) => [t.created, ...t.cat.map((e) => e[0]), ...t.value.map((e) => e[0]), ...t.member.map((e) => e[0])]))]
    .filter((m) => Date.parse(m) >= lo && Date.parse(m) < hi)
    .sort();
  const state = (at: string) => totals(exact, at);
  const [scope, started, completed] = state(new Date(lo - 1).toISOString());
  const out: ProgressStep[] = [{ date: from, hour: 0, scope, started, completed }];
  for (const m of moments) {
    const [date, time] = wall(Date.parse(m), tz).split('T');
    const [h, mi, se] = time.split(':').map(Number);
    const [sc, st, co] = state(m);
    out.push({ date, hour: (h * 3600 + mi * 60 + se) / 3600, scope: sc, started: st, completed: co });
  }
  return out;
}

export function series(tls: Timeline[], measure: Measure, from: string, to: string, exact?: Timeline[], tz = 'UTC'): ProgressSeries {
  const days = [];
  for (let date = from; date <= to; date = addDays(date, 1)) {
    const [scope, started, completed] = totals(tls, date);
    days.push({ date, scope, started, completed });
  }
  const long = (Date.parse(to) - Date.parse(from)) / 86_400_000 >= STEP_DAYS;
  return { days, ...(exact && !long ? { steps: steps(exact, tz, from, to) } : {}), measure, from, to };
}

/** Spans are cycles that have started (last `n`), else the last `n` weeks. */
export function velocity(tls: Timeline[], spans: { start: string; end: string; label: string }[]): VelocityPeriod[] {
  return spans.map(({ start, end, label }) => ({ start, end, label, completed: Math.max(0, totals(tls, end)[2] - totals(tls, addDays(start, -1))[2]) }));
}

/** Weeks before the scope's first issue are left out, as in the engine. */
export function weekSpans(today: string, n: number, monday: boolean, tls: Timeline[]) {
  const first = addDays(today, -((new Date(`${today}T00:00:00Z`).getUTCDay() + (monday ? 6 : 0)) % 7));
  const born = tls.length ? tls.map((t) => t.created.slice(0, 10)).sort()[0] : '';
  return Array.from({ length: n }, (_, k) => {
    const start = addDays(first, -7 * (n - 1 - k));
    const [, m, d] = start.split('-').map(Number);
    return { start, end: addDays(start, 6), label: `Week of ${MONTHS[m - 1]} ${d}` };
  }).filter((w) => w.end >= born);
}
