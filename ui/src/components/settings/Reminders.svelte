<script lang="ts">
  import SectionHead from './SectionHead.svelte';
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import Button from '../../ui/Button.svelte';
  import Select from '../../ui/Select.svelte';
  import { features } from '../../lib/features.svelte';
  import { refreshSync, rows, sync } from '../../lib/syncStatus.svelte';

  let lists = $state<[string, string][]>([]);
  let current = $state('');
  let error = $state('');
  // The value the settings store holds; the effect writes only when the owner picks a different list.
  let stored = '';

  const items = $derived(lists.map(([id, title]) => ({ value: id, label: title })));
  const connected = $derived(lists.length > 0);
  // The footer's status decides here too. Lists are not read on open: that read is what makes macOS ask for access.
  const row = $derived(rows(sync.status, features)[1]);
  const noAccess = $derived(!connected && row.actions.includes('allow'));
  const status = $derived(
    connected ? 'Connected'
    : noAccess ? 'No access'
    : row.tone === 'error' ? 'Sync failed'
    : row.tone === 'ok' ? `Connected · imported ${row.when}`
    : current ? 'List chosen, not imported yet' : 'Not set up',
  );
  const hint = $derived(
    connected ? 'Choose the list the app reads from.'
    : noAccess ? row.text
    : current ? 'Press Authorize to see your lists and change the one the app reads.'
    : 'Authorize once so macOS lets the app read your Reminders lists.',
  );

  onMount(async () => {
    stored = current = ((await api.settings.get('reminders_list_id')) as string | null) ?? '';
    await refreshSync();
  });

  $effect(() => {
    const id = current;
    if (id === stored) return;
    stored = id;
    void api.settings.set('reminders_list_id', id);
  });

  // Reading the lists is what makes macOS ask for Reminders access, so this is the authorize step.
  async function authorize() {
    error = '';
    try {
      lists = await api.reminders.listLists();
      if (!lists.length) error = 'Access is on, but Reminders has no lists. Make one in Reminders, then press Authorize again.';
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
</script>

<SectionHead lede="Tasks you add to the inbox list in Reminders are imported into the app." />

<div class="st-card">
  <span class="st-status" data-state={connected || row.tone === 'ok' ? 'ok' : row.tone === 'error' ? 'error' : undefined} data-status>{status}</span>
  {#if row.tone === 'error' && !connected}<p class="st-error">{row.text}</p>{/if}
  <p class="st-hint">{hint}</p>
  <div class="st-actions">
    <Button variant="primary" onclick={authorize}>Authorize</Button>
  </div>
  {#if connected}
    <div class="st-field">
      <span>Inbox list</span>
      <Select label="Inbox list" items={items} bind:value={current} placeholder="Choose a list" />
    </div>
  {/if}
  {#if error}<p role="alert" class="st-error">{error}</p>{/if}
</div>
