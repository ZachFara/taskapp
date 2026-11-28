import { defineCommand } from '../../registry';
import { emit } from '../_event';

// The Process Inbox page owns this: it acts on the issue it is showing.
defineCommand({
  id: 'process.comment',
  label: 'Process: add a comment (stay on this issue)',
  icon: 'chat',
  group: 'Process Inbox',
  shortcut: 'shift+m',
  when: (ctx) => ctx.route === '/process',
  run: emit('process.comment'),
});
