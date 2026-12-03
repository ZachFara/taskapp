import { localDay } from '../../lib/gantt';
import { workspaceZone } from './dates';

// The workspace's calendar day for screens that mark today. Checked each minute, so it rolls over at midnight
// while a screen stays open.
let zone = $state(Intl.DateTimeFormat().resolvedOptions().timeZone);
let now = $state(new Date());
let started = false;

export function workspaceToday(): string {
  if (!started) {
    started = true;
    void workspaceZone().then((z) => (zone = z));
    setInterval(() => (now = new Date()), 60_000);
  }
  return localDay(now, zone);
}
