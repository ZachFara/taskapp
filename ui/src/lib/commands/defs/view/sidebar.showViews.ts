import { defineCommand } from '../../registry';
import { toggleShowViews } from '../../../sidebarPrefs.svelte';

defineCommand({
  id: 'sidebar.showViews', label: 'Show all views in the sidebar', icon: 'list', group: 'View',
  noShortcutReason: 'Rare setting, reached from the Views header menu and the command menu.',
  run: () => toggleShowViews(),
});
