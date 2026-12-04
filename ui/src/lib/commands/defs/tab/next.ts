import { defineCommand } from '../../registry';
import { cycleTab } from '../../../tabs.svelte';

// `mod+}` is ⌘⇧] (the shifted key arrives as `}`). No ⌘Tab: macOS reserves it for the app switcher.
defineCommand({
  id: 'tab.next',
  label: 'Next tab',
  icon: 'chevron-right',
  group: 'Tabs',
  shortcut: 'mod+}',
  global: true,
  run: (ctx) => ctx.navigate(cycleTab(1)!),
});
