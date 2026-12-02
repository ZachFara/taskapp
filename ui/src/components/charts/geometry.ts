// Pure chart maths: scales, paths, tick and label choices, and the text summary. No DOM, so it is tested directly.
export type Day = { date: string; scope: number; started: number; completed: number };
export type Step = Day & { hour: number };
export type Box = { w: number; h: number; left: number; right: number; top: number; bottom: number };
type Pt = [number, number];

const r = (n: number) => String(Math.round(n * 10) / 10);

/** Ticks from 0 in a 1/2/5 step; the top tick is always above the maximum so a line never touches the edge. */
export function niceTicks(max: number, count = 4): number[] {
  if (!(max > 0)) return [0, 1];
  const raw = max / count;
  const exp = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5, 10].find((f) => f * exp >= raw - 1e-9)! * exp);
  const top = (Math.floor(max / step + 1e-9) + 1) * step;
  return Array.from({ length: Math.round(top / step) + 1 }, (_, i) => Math.round(i * step * 1e6) / 1e6);
}

/** Day index to x, value to y, inside the box's padding. `top` is the value at the top of the plot. */
export function scales(n: number, top: number, b: Box) {
  const width = b.w - b.left - b.right;
  const height = b.h - b.top - b.bottom;
  return {
    x: (i: number) => b.left + (n <= 1 ? 0 : (i / (n - 1)) * width),
    y: (v: number) => b.top + height - (v / top) * height,
  };
}

export const line = (p: Pt[]) => p.map(([x, y], i) => `${i ? 'L' : 'M'}${r(x)} ${r(y)}`).join('');
/** A value holds until the next day, then jumps: totals that change on a day are steps, not slopes.
 *  With a `radius`, each corner is rounded (no more than half of either side), the soft step Linear draws. */
export function step(p: Pt[], radius = 0): string {
  if (!radius) return p.map(([x, y], i) => (i ? `H${r(x)}V${r(y)}` : `M${r(x)} ${r(y)}`)).join('');
  // The corners of the stepped polyline, without repeats or points in the middle of a straight run.
  const v: Pt[] = [];
  const add = (q: Pt) => {
    const [a, b] = [v.at(-2), v.at(-1)];
    if (b && b[0] === q[0] && b[1] === q[1]) return;
    if (a && b && ((a[0] === b[0] && b[0] === q[0]) || (a[1] === b[1] && b[1] === q[1]))) v.pop();
    v.push(q);
  };
  p.forEach(([x, y], i) => (i ? (add([x, p[i - 1][1]]), add([x, y])) : add([x, y])));
  if (!v.length) return '';
  let d = `M${r(v[0][0])} ${r(v[0][1])}`;
  for (let i = 1; i < v.length; i++) {
    const [b, c] = [v[i], v[i + 1]];
    if (!c) {
      d += `L${r(b[0])} ${r(b[1])}`;
      break;
    }
    const a = v[i - 1];
    const k = Math.min(radius, Math.hypot(b[0] - a[0], b[1] - a[1]) / 2, Math.hypot(c[0] - b[0], c[1] - b[1]) / 2);
    const toward = (from: Pt, to: Pt): Pt => {
      const len = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
      return [from[0] + ((to[0] - from[0]) / len) * k, from[1] + ((to[1] - from[1]) / len) * k];
    };
    const [p1, p2] = [toward(b, a), toward(b, c)];
    d += `L${r(p1[0])} ${r(p1[1])}Q${r(b[0])} ${r(b[1])} ${r(p2[0])} ${r(p2[1])}`;
  }
  return d;
}
export const area = (p: Pt[], base: number, draw: (p: Pt[]) => string = line) =>
  p.length ? `${draw(p)}L${r(p.at(-1)![0])} ${r(base)}L${r(p[0][0])} ${r(base)}Z` : '';

/** The points to draw: one per change (x is the day index plus the hour of the day) when `steps` are given, else one per day.
 *  The first point holds the state at the left edge, which `days` may start later than `steps` (it is trimmed). */
export function timed(days: Day[], steps?: Step[]): (Day & { at: number })[] {
  if (!steps?.length) return days.map((d, i) => ({ ...d, at: i }));
  const out: (Day & { at: number })[] = [];
  let before: Day = { date: '', scope: 0, started: 0, completed: 0 };
  for (const s of steps) {
    const i = days.findIndex((d) => d.date === s.date);
    if (i < 0) before = s;
    else out.push({ ...s, at: Math.min(days.length - 1, i + s.hour / 24) });
  }
  return [{ ...before, at: 0 }, ...out];
}

export const todayIndex = (days: Day[], today?: string) => {
  const i = today ? days.findIndex((d) => d.date === today) : -1;
  return i < 0 ? null : i;
};

/** Indices of the x labels: up to `max` (3 to 6 on one step that lands on the last day), else a step that leaves the end bare. */
export function xLabels(n: number, max = 6): number[] {
  if (n <= 1) return [0];
  const last = n - 1;
  for (let s = 1; s <= last; s++) {
    if (last % s === 0 && last / s + 1 >= Math.min(3, max) && last / s + 1 <= max) return Array.from({ length: last / s + 1 }, (_, i) => i * s);
  }
  const s = Math.ceil(last / Math.max(1, max - 2));
  return Array.from({ length: Math.floor(last / s) + 1 }, (_, i) => i * s);
}

export function summary(days: Day[], measure: string): string {
  const end = days.at(-1);
  if (!end) return 'No progress data yet.';
  const pct = end.scope ? Math.round((end.completed / end.scope) * 100) : 0;
  return `Progress in ${measure} from ${days[0].date} to ${end.date}. On the last day: scope ${end.scope}, started ${end.started}, completed ${end.completed} (${pct}%).`;
}

/** The strip between two lines, for the stacked variant. */
export const band = (upper: Pt[], lower: Pt[]) =>
  upper.length ? `${line(upper)}${[...lower].reverse().map(([x, y]) => `L${r(x)} ${r(y)}`).join('')}Z` : '';

/** Pushes label y positions apart so none is closer than `gap`, keeping their order. */
export function spread(ys: number[], gap: number): number[] {
  const order = ys.map((y, i) => [y, i] as const).sort((a, b) => a[0] - b[0]);
  const out = [...ys];
  let prev = -Infinity;
  for (const [y, i] of order) prev = out[i] = Math.max(y, prev + gap);
  return out;
}
