import { defineCommand } from '../../registry';
import { say } from '../../../../components/undoState.svelte';
import { features } from '../../../features.svelte';
import { rows, syncNow } from '../../../syncStatus.svelte';

defineCommand({
  id: 'sync.now',
  label: 'Sync now',
  icon: 'cycle',
  group: 'Help',
  noShortcutReason: 'rare; the command menu covers it',
  run: async () => {
    // The footer shows Syncing… then the time; the toast says how it ended.
    const failed = rows(await syncNow(), features).find((r) => r.tone === 'error');
    say(failed ? { label: `${failed.name} failed: ${failed.text}`, tone: 'error' } : { label: 'Synced', tone: 'success' });
  },
});
