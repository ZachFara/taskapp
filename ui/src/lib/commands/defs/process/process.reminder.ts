import { defineCommand } from '../../registry';
import { emit } from '../_event';

// The Process Inbox page owns this: it acts on the issue it is showing.
defineCommand({
  id: 'process.reminder',
  label: 'Process: reminder',
  icon: 'bell',
  group: 'Process Inbox',
  shortcut: 'shift+r',
  when: (ctx) => ctx.route === '/process',
  run: emit('process.reminder'),
});
