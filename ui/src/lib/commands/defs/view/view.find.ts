import { defineCommand } from '../../registry';
import { emit, onView } from '../_event';

// ⌘F: the view's filter box on a view page, the issue search anywhere else.
defineCommand({
  id: 'view.find',
  label: 'Find',
  icon: 'search',
  group: 'Navigation',
  shortcut: 'mod+f',
  global: true,
  run: (ctx) => (onView(ctx) ? emit('view.find')() : emit('nav.search')()),
});
