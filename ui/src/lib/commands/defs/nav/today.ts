import { defineCommand } from '../../registry';

defineCommand({
  id: 'nav.today',
  label: 'Go to Today',
  icon: 'sun',
  group: 'Navigation',
  shortcut: 'g y',
  run: (ctx) => ctx.navigate('/today'),
});
