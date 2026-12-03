<script lang="ts">
  import SectionHead from './SectionHead.svelte';
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import Button from '../../ui/Button.svelte';
  import Select from '../../ui/Select.svelte';
  import Switch from '../../ui/Switch.svelte';
  import { features } from '../../lib/features.svelte';
  import { refreshSync, rows, sync } from '../../lib/syncStatus.svelte';

  let enabled = $state(false);
  let calendars = $state<[string, string][]>([]);
  let current = $state('');
  let error = $state('');
  // What the settings store holds; each effect writes only when the owner changed the value.
  let storedEnabled = false;
  let storedCurrent = '';

  const items = $derived(calendars.map(([id, title]) => ({ value: id, label: title })));
  // The footer's status decides here too, so this page cannot say "Not connected" while the calendar syncs.
  const row = $derived(rows(sync.status, features)[0]);
  const connected = $derived(calendars.length > 0 || row.tone === 'ok');
  const status = $derived(
    row.tone === 'error' ? 'Sync failed'
    : !connected ? 'Not connected'
    : !enabled ? 'Connected, notifications off'
    : row.tone === 'ok' ? `Connected · synced ${row.when}` : 'Notifications on',
  );

  onMount(async () => {
    storedEnabled = enabled = ((await api.settings.get('gcal_enabled')) as boolean | null) === true;
    storedCurrent = current = ((await api.settings.get('gcal_calendar_id')) as string | null) ?? '';
    await refreshSync();
    // Signed in already: fill the picker without asking to connect again. A failure leaves the status line to explain.
    if (row.tone === 'ok') calendars = await api.gcal.listCalendars().catch(() => []);
  });

  $effect(() => {
    const on = enabled;
    if (on === storedEnabled) return;
    storedEnabled = on;
    void api.settings.set('gcal_enabled', on);
  });

  $effect(() => {
    const id = current;
    if (id === storedCurrent) return;
    storedCurrent = id;
    void api.settings.set('gcal_calendar_id', id);
  });

  async function connect() {
    error = '';
    try {
      await api.gcal.connect();
      calendars = await api.gcal.listCalendars();
      await refreshSync();
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
</script>

<SectionHead lede="Use a dedicated calendar for these events, and view it in the Google Calendar phone app so reminders reach your phone." />

<div class="st-card">
  <span
    class="st-status"
    data-state={row.tone === 'error' ? 'error' : connected && enabled ? 'ok' : connected ? 'warn' : undefined}
    data-status
  >{status}</span>
  {#if row.tone === 'error'}<p class="st-error">{row.text}</p>{/if}
  <div class="st-actions">
    <Button variant={connected ? 'quiet' : 'primary'} onclick={connect}>{connected ? 'Reconnect' : 'Connect Google Calendar'}</Button>
  </div>
  <div class="st-actions">
    <Switch label="Enable Google Calendar" bind:checked={enabled} />
    <span>Enable notifications</span>
  </div>
  {#if connected}
    <div class="st-field">
      <span>Calendar</span>
      <Select label="Calendar" items={items} bind:value={current} placeholder="Choose a calendar" />
    </div>
  {/if}
  {#if error}<p role="alert" class="st-error">{error}</p>{/if}
</div>
