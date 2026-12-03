import { describe, expect, it } from 'vitest';
import type { Issue, Label, Status } from './bindings';
import { finding, todayLists } from './today';

const st = (id: number, name: string, category: Status['category']) => ({ id, name, category }) as Status;
const statuses = [st(1, 'Backlog', 'Backlog'), st(2, 'Todo', 'Unstarted'), st(3, 'Next', 'Unstarted'), st(4, 'Done', 'Completed')];
const labels = [{ id: 7, name: 'For AI' }] as Label[];
let n = 0;
const is = (over: Partial<Issue>) =>
  ({ id: ++n, key: `T-${n}`, title: `Issue ${n}`, status_id: 2, label_ids: [], due: null, created_at: `2030-01-0${(n % 9) + 1}T00:00:00Z`, completed_at: null, archived_at: null, ...over }) as Issue;
const today = '2030-03-10';

describe('Today lists', () => {
  it('splits open issues by due day and leaves For AI and finished work out of yours', () => {
    const late = is({ due: { Date: '2030-03-09' } });
    const later = is({ due: { Date: '2030-03-24' } });
    const far = is({ due: { Date: '2030-03-25' } });
    const aiLate = is({ due: { Date: '2030-03-01' }, label_ids: [7] });
    const doneLate = is({ due: { Date: '2030-03-01' }, status_id: 4 });
    const dueToday = is({ due: { Date: today } });
    const l = todayLists([later, late, far, aiLate, doneLate, dueToday], statuses, labels, new Set(), today, 'UTC');
    expect(l.overdue).toEqual([late]);
    expect(l.coming).toEqual([dueToday, later]);
  });

  it('next actions are yours; For AI ones in Next are listed apart', () => {
    const mine = is({ status_id: 3 });
    const flagged = is({});
    const ai = is({ status_id: 3, label_ids: [7] });
    const l = todayLists([mine, flagged, ai, is({})], statuses, labels, new Set([flagged.id]), today, 'UTC');
    expect(l.next).toEqual([mine, flagged]);
    expect(l.ai).toEqual([ai]);
  });

  it('done today counts issues finished today in the workspace zone', () => {
    const done = is({ status_id: 4, completed_at: '2030-03-10T23:30:00Z' });
    const yesterday = is({ status_id: 4, completed_at: '2030-03-09T12:00:00Z' });
    expect(todayLists([done, yesterday], statuses, labels, new Set(), today, 'UTC').done).toEqual([done]);
    // 23:30 UTC is already the 11th in Tokyo.
    expect(todayLists([done], statuses, labels, new Set(), today, 'Asia/Tokyo').done).toEqual([]);
  });

  it('backlog is yours, oldest first', () => {
    const newer = is({ status_id: 1, created_at: '2030-02-02T00:00:00Z' });
    const older = is({ status_id: 1, created_at: '2030-01-01T00:00:00Z' });
    const ai = is({ status_id: 1, label_ids: [7] });
    expect(todayLists([newer, ai, older], statuses, labels, new Set(), today, 'UTC').backlog).toEqual([older, newer]);
  });
});

describe('the finding', () => {
  const lists = (over: Partial<ReturnType<typeof todayLists>>) => ({ overdue: [], coming: [], next: [], ai: [], done: [], backlog: [], ...over });
  const text = (f: ReturnType<typeof finding>) => f.before + f.strong + f.after;
  it('names the one overdue issue and says when Next is empty', () => {
    const f = finding(lists({ overdue: [is({ title: 'Apply for card', due: { Date: '2030-03-09' } })] }), today, 'UTC');
    expect(f.strong).toBe('Apply for card');
    expect(text(f)).toBe('One of yours is overdue: Apply for card, due yesterday. Nothing of yours is in Next.');
  });
  it('gives the date when it is older than yesterday, and counts several', () => {
    const one = is({ title: 'Old', due: { Date: '2030-03-01' } });
    expect(text(finding(lists({ overdue: [one], next: [is({})] }), today, 'UTC'))).toBe('One of yours is overdue: Old, due Mar 1. One next action waits.');
    expect(text(finding(lists({ overdue: [one, one], next: [one, one] }), today, 'UTC'))).toBe('2 of yours are overdue. 2 next actions wait.');
    expect(text(finding(lists({}), today, 'UTC'))).toBe('Nothing of yours is overdue. Nothing of yours is in Next.');
  });
});
