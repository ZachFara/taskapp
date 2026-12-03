import { describe, expect, it } from 'vitest';
import type { Change, Comment, Status } from '../../lib/bindings';
import { emptyCtx } from '../display/types';
import { timeline, whoOf, type Part } from './activity';

const st = (id: number, name: string): Status => ({ id, name, category: 'Backlog', position: id, icon: null, color: null } as unknown as Status);
const ctx = { ...emptyCtx, statuses: [st(4, 'Inbox'), st(10, 'Backlog')], projects: [{ id: 22, name: 'Cairn' }] as never[], labels: [{ id: 3, name: 'bug', color: 'red' }] as never[] };
let id = 0;
const ch = (at: string, field: string, old_value: unknown, new_value: unknown, source: Change['source'] = 'Ui'): Change =>
  ({ id: ++id, at, source, entity: 'issue', entity_id: '1', field, old_value, new_value } as Change);
const text = (parts: Part[]) => parts.map((p) => (typeof p === 'string' ? p : 'status' in p ? p.status.name : p.label.name)).join('');

describe('whoOf', () => {
  it('the app is you, the CLI and agents are AI, imports are imported', () => {
    expect(['Ui', 'Undo', 'Redo', 'Cli', 'Agent', 'Migration', 'RemindersImport', 'System'].map((s) => whoOf(s as Change['source'])))
      .toEqual(['you', 'you', 'you', 'ai', 'ai', 'imported', 'imported', 'cairn']);
  });
});

describe('timeline', () => {
  it('collapses_a_create_step_into_one_line_with_the_project', () => {
    const t = '2026-12-01T04:12:00.000001Z';
    const lines = timeline([ch(t, 'title', null, 'x'), ch(t, 'project_id', null, 22), ch(t, 'key', null, 'MIT-1')], [], new Map(), ctx);
    expect(lines.map((l) => text(l.parts))).toEqual(['created this in Cairn']);
  });

  it('names_statuses_labels_and_priority_in_words_newest_first', () => {
    const lines = timeline([
      ch('2026-12-01T04:13:00Z', 'status_id', 4, 10),
      ch('2026-12-01T05:00:00Z', 'label_ids', [], [3], 'Cli'),
      ch('2026-12-01T06:00:00Z', 'priority', 0, 2, 'Agent'),
    ], [], new Map(), ctx);
    expect(lines.map((l) => [l.who, text(l.parts)])).toEqual([
      ['ai', 'set priority to High'], ['ai', 'added bug'], ['you', 'moved it from Inbox to Backlog'],
    ]);
  });

  it('joins_changes_of_one_step_and_splits_different_authors', () => {
    const lines = timeline([
      ch('2026-12-01T04:13:00.1Z', 'status_id', 4, 10),
      ch('2026-12-01T04:13:00.2Z', 'priority', 0, 1),
      ch('2026-12-01T04:13:00.3Z', 'title', 'a', 'b', 'Cli'),
    ], [], new Map(), ctx);
    expect(lines.map((l) => text(l.parts))).toEqual(['renamed it to “b”', 'moved it from Inbox to Backlog and set priority to Urgent']);
  });

  it('puts_comments_in_the_same_timeline_with_their_author', () => {
    const c = { id: 7, issue_id: 1, body: 'hi', created_at: '2026-12-02T00:00:00Z', updated_at: '' } as Comment;
    const lines = timeline([ch('2026-12-01T00:00:00Z', 'archived_at', null, 'x')], [c], new Map([[7, { source: 'Agent', agent: null }]]), ctx);
    expect(lines.map((l) => [l.who, text(l.parts), l.comment?.body])).toEqual([['ai', 'commented', 'hi'], ['you', 'archived it', undefined]]);
  });

  it('names_the_ai_when_it_gave_its_name_and_splits_steps_by_name', () => {
    const t = '2026-12-01T00:00:00Z';
    const named = (field: string, agent: string | null) => ({ ...ch(t, field, null, 'x', 'Agent'), agent });
    const c = { id: 8, issue_id: 1, body: 'hi', created_at: '2026-12-02T00:00:00Z', updated_at: '' } as Comment;
    const lines = timeline([named('archived_at', 'Curia'), named('depth', null)], [c], new Map([[8, { source: 'Cli', agent: 'Night shift' }]]), ctx);
    expect(lines.map((l) => [l.who, l.name])).toEqual([['ai', 'Night shift'], ['ai', 'Curia'], ['ai', undefined]]);
  });

  it('says_something_readable_for_relations_and_unknown_fields', () => {
    const lines = timeline([
      ch('2026-12-01T00:00:00Z', 'relation', null, { from: 1, to: 6, kind: 'blocks' }),
      ch('2026-12-01T01:00:00Z', 'properties.effort', null, 3),
      ch('2026-12-01T02:00:00Z', 'mystery_id', 1, 2),
    ], [], new Map(), ctx, new Map([[6, 'ABC-6']]));
    expect(lines.map((l) => text(l.parts))).toEqual(['changed mystery', 'set effort to 3', 'linked it: blocks ABC-6']);
  });
});
