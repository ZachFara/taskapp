<script lang="ts">
  import { onMount } from 'svelte';
  import { navigate } from '../app/routes';
  import { api } from '../lib/api';
  import { features, setFeature } from '../lib/features.svelte';
  import { plain, refreshSync, rows, summary, sync, syncNow, type Action, type Row } from '../lib/syncStatus.svelte';
  import Button from '../ui/Button.svelte';
  import Popover from '../ui/Popover.svelte';

  // The footer's quiet sync button and its panel: one row per service, each with the one thing to do about it.
  let open = $state(false);
  let problem = $state('');
  const all = $derived(rows(sync.status, features));
  const parts = $derived(summary(all, sync.running));
  const calm = $derived(all.every((r) => r.tone !== 'error' && !r.actions.includes('allow')));
  const LABELS: Record<Action, string> = { sync: 'Sync now', allow: 'Allow access', turnOff: 'Turn off Reminders import', settings: 'Settings' };

  onMount(() => {
    void refreshSync();
    // Background syncs write the status to the database, which the app hears as rows:changed; own writes as history:wrote.
    addEventListener('rows:changed', refreshSync);
    addEventListener('history:wrote', refreshSync);
    return () => {
      removeEventListener('rows:changed', refreshSync);
      removeEventListener('history:wrote', refreshSync);
    };
  });

  async function act(r: Row, a: Action) {
    problem = '';
    try {
      if (a === 'sync') await syncNow();
      else if (a === 'allow') {
        // Reading the lists is what makes macOS ask for access; the import then runs at once.
        await api.reminders.listLists();
        await syncNow();
      } else if (a === 'turnOff') await setFeature('reminders', false);
      else {
        open = false;
        navigate(`/settings/${r.settings}`);
      }
    } catch (e) {
      problem = plain((e as { message?: string })?.message ?? String(e));
    }
  }
</script>

<Popover bind:open>
  {#snippet trigger(props)}
    <button {...props} type="button" class="sync-btn" aria-live="polite">
      {#each parts as p, i (p.text)}
        {#if i}<span class="sep">·</span>{/if}
        <span class="dot" data-tone={p.tone} class:error={p.tone === 'error'}></span>{p.text}
      {/each}
    </button>
  {/snippet}
  <div class="sync-panel">
    <h3>Sync</h3>
    <p class="sub">Cairn copies your work to these places.{calm ? ' Nothing here needs you now.' : ''}</p>
    {#each all as r (r.service)}
      <div class="svc" data-service={r.service}>
        <span class="dot" data-tone={r.tone}></span><b>{r.name}</b><span class="when">{r.when}</span>
        <p>{r.text}</p>
        <div class="acts">
          {#each r.actions as a (a)}
            <Button disabled={a === 'sync' && sync.running} onclick={() => act(r, a)}>{a === 'sync' && sync.running ? 'Syncing…' : LABELS[a]}</Button>
          {/each}
        </div>
      </div>
    {/each}
    {#if problem}<p role="alert" class="problem">{problem}</p>{/if}
  </div>
</Popover>

<style>
  .sync-btn { display: inline-flex; align-items: center; gap: var(--s-3); height: var(--ctl-h-sm); padding: 0 var(--s-5); border: 1px solid var(--control); border-radius: var(--r-ctl); background: transparent; color: var(--ink); font: inherit; white-space: nowrap; }
  .sync-btn:hover { background: var(--active); }
  .sep { color: var(--muted); }
  .dot { flex: none; width: var(--s-4); height: var(--s-4); border-radius: var(--r-round); background: var(--muted); }
  .dot[data-tone='ok'] { background: var(--positive); }
  .dot[data-tone='error'] { background: var(--signal); }
  .sync-panel { width: 26rem; max-width: 80vw; }
  h3 { margin: 0 0 var(--s-1); font-size: var(--fs-lg); }
  .sub { margin: 0 0 var(--s-5); color: var(--muted); font-size: var(--fs-sm); }
  .svc { display: grid; grid-template-columns: var(--s-4) 1fr auto; gap: var(--s-2) var(--s-5); align-items: center; padding: var(--s-5) 0; border-top: 1px solid var(--border); }
  .svc b { font-weight: 600; }
  .svc p { grid-column: 2 / 4; margin: 0; color: var(--muted); font-size: var(--fs-sm); line-height: var(--lh-body); }
  .acts { grid-column: 2 / 4; display: flex; flex-wrap: wrap; gap: var(--s-3); margin-top: var(--s-3); }
  .when { color: var(--muted); font-variant-numeric: tabular-nums; }
  .problem { margin: var(--s-3) 0 0; color: var(--signal); font-size: var(--fs-sm); }
</style>
