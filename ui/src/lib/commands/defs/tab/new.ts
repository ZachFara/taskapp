import { defineCommand } from '../../registry';
import { openTab, switchTab } from '../../../tabs.svelte';

defineCommand({
  id: 'tab.new',
  label: 'New tab',
  icon: 'plus',
  group: 'Tabs',
  shortcut: 'mod+t',
  global: true,
  run: (ctx) => ctx.navigate(switchTab(openTab(ctx.route))!),
});
