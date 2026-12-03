import { api } from './api';
import { isOn, loadFeatures } from './features.svelte';
import { setDockBadge } from './windowChrome';

/** What waits on the owner: untriaged Inbox issues not labelled "For AI", plus blocking decisions that are open. */
export async function waitingOnYou() {
  const [inbox, labels, decisions] = await Promise.all([api.inbox.list(), api.labels.list(), api.decisions.list('open')]);
  const forAi = new Set(labels.filter((l) => l.name.toLowerCase() === 'for ai').map((l) => l.id));
  return inbox.filter((i) => !i.label_ids.some((id) => forAi.has(id))).length + (isOn('decisions') ? decisions.filter((d) => d.mode === 'blocking').length : 0);
}

/** Keeps the Dock badge current: now, every minute, and after a write; returns the stop function. */
export function watchDockBadge() {
  const refresh = async () => {
    try {
      await loadFeatures();
      setDockBadge(isOn('dock_badge') ? await waitingOnYou() : 0);
    } catch {
      /* keep the last badge */
    }
  };
  void refresh();
  const timer = setInterval(() => void refresh(), 60_000);
  addEventListener('history:wrote', refresh);
  addEventListener('rows:changed', refresh);
  return () => (clearInterval(timer), removeEventListener('history:wrote', refresh), removeEventListener('rows:changed', refresh));
}
