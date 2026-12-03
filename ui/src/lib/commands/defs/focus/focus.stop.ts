import { defineCommand } from '../../registry';
import { refreshView } from '../../defs/issue/_issue';

defineCommand({
  id: 'focus.stop', label: 'Stop focus timer', icon: 'clock', group: 'Actions',
  when: (ctx) => ctx.route.startsWith('/focus/'), // the timer runs on the Focus page
  noShortcutReason: 'Ends the running focus session from the command menu.',
  run: async (ctx) => {
    await ctx.api.focus.stop();
    refreshView();
  },
});
