import { defineCommand } from '../../registry';
import { jumpTab } from '../../../tabs.svelte';

// ⌘1 to ⌘8 go to that tab, ⌘9 to the last; nine keys, one per command, kept out of the menu.
for (let n = 1; n <= 9; n++)
  defineCommand({
    id: `tab.go${n}`,
    label: n === 9 ? 'Go to last tab' : `Go to tab ${n}`,
    icon: 'layers',
    group: 'Tabs',
    shortcut: `mod+${n}`,
    global: true,
    menu: false,
    run: (ctx) => {
      const route = jumpTab(n);
      if (route) ctx.navigate(route);
    },
  });
