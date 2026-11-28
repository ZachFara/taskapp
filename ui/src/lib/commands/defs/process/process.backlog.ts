import { defineCommand } from '../../registry';
import { emit } from '../_event';

// The Process Inbox page owns this: it acts on the issue it is showing.
defineCommand({
  id: 'process.backlog',
  label: 'Process: backlog (move on, pick a project)',
  icon: 'archive',
  group: 'Process Inbox',
  shortcut: 'i',
  when: (ctx) => ctx.route === '/process',
  run: emit('process.backlog'),
});
