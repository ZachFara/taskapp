import { defineCommand } from '../../registry';
import { cycleTab } from '../../../tabs.svelte';

// `mod+}` is ⌘⇧] (the shifted key arrives as `}`); ctrl+tab reads as mod+tab in the key grammar.
defineCommand({
  id: 'tab.next',
  label: 'Next tab',
  icon: 'chevron-right',
  group: 'Tabs',
  shortcut: ['mod+tab', 'mod+}'],
  global: true,
  run: (ctx) => ctx.navigate(cycleTab(1)!),
});
