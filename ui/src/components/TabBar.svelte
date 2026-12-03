<script lang="ts">
  import IconButton from '../ui/IconButton.svelte';
  import { shortcutFor } from '../lib/commands';
  import { closeTab, switchTab, tabs } from '../lib/tabs.svelte';

  // The open tabs over the page. `go` moves the app to a route; `title` names a route as the breadcrumb does.
  let { title, go }: { title: (route: string) => string; go: (route: string) => void } = $props();

  const close = (i: number) => {
    const route = closeTab(i);
    if (route) go(route);
  };
</script>

<div class="tabs" role="tablist" aria-label="Open tabs">
  {#each tabs.routes as route, i (i)}
    {@const name = title(route)}
    <div class="tab" class:on={i === tabs.active}>
      <button type="button" role="tab" aria-selected={i === tabs.active} title={name} onclick={() => go(switchTab(i)!)}
        onauxclick={(e) => e.button === 1 && close(i)}>{name}</button>
      <IconButton icon="close" label={`Close ${name}`} shortcut={i === tabs.active ? shortcutFor('tab.close') : undefined} onclick={() => close(i)} />
    </div>
  {/each}
</div>

<style>
  .tabs { user-select: none; -webkit-user-select: none; flex: none; display: flex; gap: var(--s-1); padding: var(--s-2) var(--s-2) 0; background: var(--raised); border-bottom: 1px solid var(--border); overflow-x: auto; }
  .tab { flex: 0 1 200px; min-width: 0; display: flex; align-items: center; border-radius: var(--r-ctl) var(--r-ctl) 0 0; color: var(--muted); }
  .tab:hover { color: var(--ink); }
  .tab.on { background: var(--sheet); color: var(--ink); box-shadow: 0 1px 0 var(--sheet); }
  button[role='tab'] { flex: 1; min-width: 0; height: var(--ctl-h); padding: 0 var(--s-2) 0 var(--s-4); border: 0; background: none; color: inherit; font: inherit; font-size: var(--fs-sm); text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tab.on button[role='tab'] { font-weight: 600; }
  .tab :global(.ib) { width: var(--s-8); height: var(--s-8); opacity: 0; }
  .tab.on :global(.ib), .tab:hover :global(.ib), .tab :global(.ib:focus-visible) { opacity: 1; }
</style>
