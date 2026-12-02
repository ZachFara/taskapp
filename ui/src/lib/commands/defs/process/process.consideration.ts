import { defineCommand } from '../../registry';
import { emit } from '../_event';

// The Process Inbox page owns this: it acts on the issue it is showing.
defineCommand({
  id: 'process.consideration',
  label: 'Process: consideration',
  icon: 'lightbulb',
  group: 'Process Inbox',
  shortcut: 'shift+x',
  when: (ctx) => ctx.route === '/process',
  run: emit('process.consideration'),
});
