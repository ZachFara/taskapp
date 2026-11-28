import { defineCommand } from '../../registry';
import { emit } from '../_event';

// The Process Inbox page owns this: it acts on the issue it is showing.
defineCommand({
  id: 'process.project',
  label: 'Process: set project (stay on this issue)',
  icon: 'project',
  group: 'Process Inbox',
  shortcut: 'shift+a',
  when: (ctx) => ctx.route === '/process',
  run: emit('process.project'),
});
