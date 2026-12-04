import { defineCommand } from '../../registry';
import { choices, pageOf, patchOf, targets, type Row } from './_issue';

defineCommand({
  id: 'issue.status', label: 'Set status', icon: 'circle', group: 'Issue', shortcut: 's',
  page: (ctx) =>
    pageOf(ctx, 'Status', () => {
      // With one issue, its own status carries the tick; several issues have no one status.
      const [one, ...more] = targets(ctx);
      const now = more.length ? undefined : choices.issues.find((i) => i.id === one)?.status_id;
      return choices.statuses.map((s): Row => [s.name, patchOf({ status_id: s.id }), { status: s, checked: now === undefined ? undefined : s.id === now }]);
    }),
});
