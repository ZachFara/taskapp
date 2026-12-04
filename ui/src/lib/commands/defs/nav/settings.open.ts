import { defineCommand } from '../../registry';

defineCommand({
  id: 'nav.settings.open',
  label: 'Open Settings',
  icon: 'settings',
  group: 'Navigation',
  shortcut: 'mod+,',
  global: true,
  run: (ctx) => ctx.navigate('/settings/general'),
});
