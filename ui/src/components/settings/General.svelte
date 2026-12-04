<script lang="ts">
  import SectionHead from './SectionHead.svelte';
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import Button from '../../ui/Button.svelte';
  import Select from '../../ui/Select.svelte';
  import TextInput from '../../ui/TextInput.svelte';
  import { SKINS, setSkin, setTheme, theme, type ThemeMode } from '../../lib/theme.svelte';
  import { interfaceSize, setInterfaceSize, SIZES } from '../../lib/interfaceSize.svelte';
  import { motion, setSpeed, type Speed } from '../../lib/motion.svelte';
  import { linkPrompt, setLinkPrompt } from '../../lib/linkPrompt.svelte';
  import { setTooltips, tooltips } from '../../lib/tooltips.svelte';
  import { changeToasts, setChangeToasts } from '../../lib/changeToasts.svelte';
  import Switch from '../../ui/Switch.svelte';
  import { isOn } from '../../lib/features.svelte';
  import { launchRoute, setLaunchRoute } from '../../lib/tabs.svelte';
  import { views } from '../../lib/stores.svelte';
  import { estimationItems, scaleItems } from '../insights/estimation';

  const KEY = /^[A-Z]{2,5}$/;
  const systemZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const zoneNames = (Intl as unknown as { supportedValuesOf?: (k: string) => string[] }).supportedValuesOf?.('timeZone') ?? [];
  // A stored zone the browser's list lacks (the backend's default, "UTC", is one) is still offered, so it shows.
  const zoneItems = $derived(
    [systemZone, ...new Set([zone, ...zoneNames].filter((z) => z && z !== systemZone))].map((z) => ({
      value: z,
      label: z === systemZone ? `${z} (system)` : z,
    })),
  );
  const themeItems = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const sizeItems = SIZES.map((n) => ({ value: String(n), label: `${n}%` }));
  const speedItems = [
    { value: 'off', label: 'Off' },
    { value: 'fast', label: 'Fast' },
    { value: 'normal', label: 'Normal' },
    { value: 'slow', label: 'Slow' },
  ];
  const launchItems = $derived([
    ...(isOn('today') ? [{ value: '/today', label: 'Today' }] : []),
    ...(isOn('pinned') ? [{ value: '/pinned', label: 'Pinned' }] : []),
    ...views.map((v) => ({ value: `/view/${v.id}`, label: v.name })),
  ]);
  let launch = $state(launchRoute());
  const weekItems = [
    { value: 'sunday', label: 'Sunday' },
    { value: 'monday', label: 'Monday' },
  ];

  let name = $state('');
  let key = $state('');
  let zone = $state(systemZone);
  let week = $state('sunday');
  let error = $state('');
  let saved = $state(false);
  let estimation = $state('both');
  let scale = $state('fibonacci');
  let sparklines = $state(false);

  const read = (k: string) => api.settings.get(k) as Promise<string | null>;

  onMount(async () => {
    name = (await read('workspace_name')) ?? '';
    key = (await read('issue_prefix')) ?? '';
    zone = (await read('timezone')) || systemZone;
    week = (await read('week_start')) ?? 'sunday';
    estimation = (await read('estimation')) ?? 'both';
    scale = (await read('point_scale')) ?? 'fibonacci';
    sparklines = (await api.settings.get('sidebar_sparklines')) === true;
  });

  $effect(() => {
    const run = () => void save();
    addEventListener('command:settings.save', run);
    
    return () => removeEventListener('command:settings.save', run);
  });

  async function save() {
    if (!KEY.test(key)) {
      error = 'Use 2 to 5 uppercase letters, such as ABC.';
      saved = false;
      return;
    }
    error = '';
    try {
      await api.settings.set('workspace_name', name.trim());
      await api.settings.set('issue_prefix', key);
      await api.settings.set('timezone', zone);
      await api.settings.set('week_start', week);
      await api.settings.set('estimation', estimation);
      await api.settings.set('point_scale', scale);
      await api.settings.set('sidebar_sparklines', sparklines);
      saved = true;
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
</script>

<SectionHead lede="Name the workspace, choose its issue keys, and set how dates and the theme look." />

<form class="st-card" onsubmit={(e) => { e.preventDefault(); void save(); }}>
  <div class="st-form">
    <div class="st-field">
      <span>Workspace name</span>
      <TextInput label="Workspace name" placeholder="Home" bind:value={name} oninput={() => (saved = false)} />
    </div>
    <div class="st-field">
      <span>Workspace key</span>
      <TextInput label="Workspace key" bind:value={key} invalid={error !== ''} oninput={() => (saved = false)} />
      <span class="st-hint">New issues get keys such as {key || 'ABC'}-1. Existing issue keys keep working.</span>
    </div>
    <div class="st-field">
      <span>Time zone</span>
      <Select label="Time zone" items={zoneItems} bind:value={zone} />
      <span class="st-hint">Days start and end in this zone: today, due dates and the calendar digests follow it. A change applies after restart.</span>
    </div>
    <div class="st-field">
      <span>Week starts on</span>
      <Select label="Week starts on" items={weekItems} bind:value={week} />
    </div>
    <div class="st-field">
      <span>Launch page</span>
      <Select label="Launch page" items={launchItems} bind:value={() => launch, (v) => setLaunchRoute((launch = v))} />
      <span class="st-hint">The page the app opens on, on this device. Applies at the next launch; no need to save.</span>
    </div>
    <div class="st-field">
      <span>Theme</span>
      <Select label="Theme" items={themeItems} bind:value={() => theme.mode, (v) => setTheme(v as ThemeMode)} />
    </div>
    <div class="st-field">
      <span>Interface size</span>
      <Select label="Interface size" items={sizeItems} bind:value={() => String(interfaceSize.size), (v) => setInterfaceSize(Number(v))} />
      <span class="st-hint">Scales the whole app on this device. Applies at once; no need to save.</span>
      <span>Look</span>
      <div class="skins" role="group" aria-label="Look">
        {#each SKINS as s (s.id)}
          <button type="button" class="skin" aria-pressed={theme.skin === s.id} onclick={() => setSkin(s.id)}>
            <span class="sw">
              {#each ['light', 'dark'] as m (m)}
                <span class="half" data-skin={s.id} data-theme={m}><i></i><b></b></span>
              {/each}
            </span>
            {s.label}
          </button>
        {/each}
      </div>
      <span class="st-hint">Applies at once. Light, dark or system above works with every look.</span>
    </div>
    <div class="st-field">
      <span>Animation speed</span>
      <Select label="Animation speed" items={speedItems} bind:value={() => motion.speed, (v) => setSpeed(v as Speed)} />
      <span class="st-hint">How long dialogs, menus and the issue panel take to arrive. Off is the default when the system asks for reduced motion. Applies at once.</span>
    </div>
    <div class="st-field">
      <span>Show tooltips</span>
      <Switch label="Show tooltips" bind:checked={() => tooltips.show, setTooltips} />
      <span class="st-hint">Name and shortcut on hover, for this device only (the other optional features are on the Features page). Off by default; every shortcut is still listed in the command menu. Applies at once.</span>
    </div>
    <div class="st-field">
      <span>Show a notification after each change</span>
      <Switch label="Show a notification after each change" bind:checked={() => changeToasts.on, setChangeToasts} />
      <span class="st-hint">The "Edited MIT-1 · Undo" message. Off hides it; errors and the result of pressing undo or redo still show, and ⌘Z still works. For this device only. On by default; applies at once.</span>
    </div>
    <div class="st-field">
      <span>Ask for the solution link</span>
      <Switch label="Ask for the solution link" bind:checked={() => linkPrompt.on, setLinkPrompt} />
      <span class="st-hint">When an issue moves to a Completed status, offer to link its pull request, commit or doc. Skippable, never blocks. On by default; applies at once.</span>
    </div>
    <div class="st-field">
      <span>Estimation</span>
      <Select label="Estimation" items={estimationItems} bind:value={estimation} />
      <span class="st-hint">None and Time hide points everywhere.</span>
    </div>
    <div class="st-field">
      <span>Point scale</span>
      <Select label="Point scale" items={scaleItems} bind:value={scale} disabled={estimation === 'none' || estimation === 'time'} />
    </div>
    <div class="st-field">
      <span>Sidebar sparklines</span>
      <Switch label="Sidebar sparklines" bind:checked={sparklines} />
    </div>
  </div>
  <div class="st-actions">
    <Button type="submit" variant="primary">Save</Button>
    {#if error}<p role="alert" class="st-error">{error}</p>{/if}
    {#if saved}<span class="st-status" data-state="ok" data-status>Saved</span>{/if}
  </div>
</form>

<style>
  .skins { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: var(--s-4); }
  .skin { display: grid; gap: var(--s-3); padding: var(--s-3); background: var(--card); border: 1px solid var(--border); border-radius: var(--r-pop); color: var(--ink); font-size: var(--fs-sm); text-align: left; }
  .skin[aria-pressed='true'] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .sw { display: grid; grid-template-columns: 1fr 1fr; border-radius: var(--r-ctl); overflow: hidden; border: 1px solid var(--border); }
  .half { display: grid; gap: var(--s-2); align-content: center; height: 40px; padding: 0 var(--s-3); background: var(--sheet); border-left: 4px solid var(--frame); }
  .half i { height: 4px; width: 60%; background: var(--ink); border-radius: var(--r-round); }
  .half b { height: 4px; width: 100%; background: var(--accent); border-radius: var(--r-round); }
</style>
