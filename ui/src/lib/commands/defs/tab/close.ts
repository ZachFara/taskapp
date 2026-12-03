import { defineCommand } from '../../registry';
import { closeTab, tabs } from '../../../tabs.svelte';
import { closeWindow } from '../../../windowChrome';

// Bound even with one tab, where it closes the window, as in any Mac app.
defineCommand({
  id: 'tab.close',
  label: 'Close tab',
  icon: 'close',
  group: 'Tabs',
  shortcut: 'mod+w',
  global: true,
  run: (ctx) => {
    if (tabs.routes.length < 2) return closeWindow();
    const route = closeTab();
    if (route) ctx.navigate(route);
  },
});
