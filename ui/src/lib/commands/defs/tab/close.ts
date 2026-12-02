import { defineCommand } from '../../registry';
import { closeTab } from '../../../tabs.svelte';

// Bound even with one tab, so ⌘W never falls through to the window menu's Close Window.
defineCommand({
  id: 'tab.close',
  label: 'Close tab',
  icon: 'close',
  group: 'Tabs',
  shortcut: 'mod+w',
  global: true,
  run: (ctx) => {
    const route = closeTab();
    if (route) ctx.navigate(route);
  },
});
