import { defineCommand } from '../../registry';

defineCommand({
  id: 'nav.since',
  label: 'Go to Since you looked',
  icon: 'undo',
  group: 'Navigation',
  noShortcutReason: 'The sidebar row with its count, and the command menu.',
  run: (ctx) => ctx.navigate('/since'),
});
