import { defineCommand } from '../../registry';

defineCommand({
  id: 'nav.decisions',
  label: 'Go to Decisions',
  icon: 'chat',
  group: 'Navigation',
  shortcut: 'g q',
  run: (ctx) => ctx.navigate('/decisions'),
});
