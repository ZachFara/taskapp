import { defineCommand } from '../../registry';
import { cycleTab } from '../../../tabs.svelte';

// `mod+{` is ⌘⇧[ (the shifted key arrives as `{`).
defineCommand({
  id: 'tab.previous',
  label: 'Previous tab',
  icon: 'chevron-left',
  group: 'Tabs',
  shortcut: ['mod+shift+tab', 'mod+{'],
  global: true,
  run: (ctx) => ctx.navigate(cycleTab(-1)!),
});
