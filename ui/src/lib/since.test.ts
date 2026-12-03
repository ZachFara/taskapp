import { describe, expect, it } from 'vitest';
import type { Issue, SinceReport, SinceStep } from './bindings';
import { receipt, summary, touched, windowText } from './since.svelte';

const issue = (id: number, status_id: number, project_id: number | null = 1) => ({ id, key: `ABC-${id}`, title: `Issue ${id}`, status_id, project_id }) as Issue;
const step = (s: Partial<SinceStep>): SinceStep => ({ step: 1, label: 'Filed', source: 'Cli', agent: null, at: '2026-12-02T20:00:00Z', created: [], changed: [], commented: [], ...s });
const report = (steps: SinceStep[], issues: Issue[]): SinceReport => ({ since: '2026-12-02T19:00:00Z', until: '2026-12-02T22:00:00Z', steps, issues, filed_by_you: 0 });

describe('since sentences', () => {
  it('says what AI did in one sentence and how many wait in the Inbox', () => {
    const r = report([step({ created: [1, 2, 3], commented: [1, 2] }), step({ step: 2, created: [4], changed: [5] })], [issue(1, 1), issue(2, 1), issue(3, 1, 2), issue(4, 2, 3), issue(5, 2)]);
    expect(summary(r, new Set([1, 2]))).toBe('AI filed 4 issues in 3 projects, changed 1 issue and left 2 comments. 2 landed in your Inbox and need a decision.');
  });

  it('one of each reads in the singular', () => {
    const r = report([step({ created: [1], commented: [1] })], [issue(1, 1)]);
    expect(summary(r, new Set([1]))).toBe('AI filed 1 issue in 1 project and left 1 comment. 1 landed in your Inbox and needs a decision.');
  });

  it('says nothing about projects when the filed issues have none', () => {
    const r = report([step({ created: [1, 2] })], [issue(1, 1, null), issue(2, 1, null)]);
    expect(summary(r, new Set())).toBe('AI filed 2 issues.');
  });

  it('names the AI when every step gave the same name', () => {
    const one = report([step({ agent: 'Curia', created: [1, 2] }), step({ step: 2, agent: 'Curia', changed: [3] })], [issue(1, 1), issue(2, 1)]);
    expect(summary(one, new Set())).toBe('Curia filed 2 issues in 1 project and changed 1 issue.');
    const mixed = report([step({ agent: 'Curia', created: [1] }), step({ step: 2, changed: [3] })], [issue(1, 1)]);
    expect(summary(mixed, new Set())).toMatch(/^AI filed/);
  });

  it('nothing new says since when', () => {
    expect(summary(report([], []), new Set(), 'UTC')).toBe('Nothing changed since Dec 2, 7:00 PM.');
  });

  it('a batch receipt counts where its issues sit now', () => {
    const names = new Map([[1, 'Next'], [2, 'Backlog']]);
    const r = report([step({ created: [1, 2, 3], commented: [2, 3] })], [issue(1, 1), issue(2, 2), issue(3, 2)]);
    expect(receipt(r.steps[0], new Map(r.issues.map((i) => [i.id, i])), names)).toBe('Filed 3 issues: 2 in Backlog, 1 in Next. Commented on 2 of them.');
  });

  it('counts each touched issue once for the sidebar', () => {
    expect(touched(report([step({ created: [1, 2], commented: [1] }), step({ step: 2, changed: [2, 3] })], []))).toBe(3);
  });

  it('names the window it covers', () => {
    expect(windowText('2026-12-02T19:00:00Z', new Date('2026-12-02T22:10:00Z'), 'UTC')).toBe('7:00 PM to now, 3 h');
    expect(windowText('2026-11-28T19:00:00Z', new Date('2026-12-02T22:10:00Z'), 'UTC')).toBe('Nov 28, 7:00 PM to now, 4 d');
    expect(windowText('2026-12-02T22:00:00Z', new Date('2026-12-02T22:10:00Z'), 'UTC')).toBe('10:00 PM to now, 10 min');
  });
});
