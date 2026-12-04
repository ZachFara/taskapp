<script lang="ts">
  import { dateCommit } from '../../lib/dateCommit';
  import { api } from '../../lib/api';
  import type { Project } from '../../lib/bindings';
  import Button from '../../ui/Button.svelte';
  import Contour from '../../ui/Contour.svelte';
  import EntityIcon from '../../ui/EntityIcon.svelte';
  import IconButton from '../../ui/IconButton.svelte';
  import TextArea from '../../ui/TextArea.svelte';
  import Popover from '../../ui/Popover.svelte';
  import TextInput from '../../ui/TextInput.svelte';
  import { humanDate } from '../detail/format';
  import { images, openLinks, renderMarkdown } from '../detail/markdown';
  import ProgressSummary from '../insights/ProgressSummary.svelte';

  let { project, progress, renaming = $bindable(false), onsaved }: {
    project: Project;
    progress: [number, number];
    renaming?: boolean;
    onsaved: (p: Project) => void;
  } = $props();

  let name = $state('');
  let editingDesc = $state(false);
  let desc = $state('');
  let more = $state(false);
  // shortcut: a length guess, not a measurement of the rendered lines; measure if long short texts clip.
  const long = $derived((project.description ?? '').length > 400 || (project.description ?? '').split('\n').length > 6);
  $effect(() => {
    if (renaming) name = project.name;
  });

  async function saveName(e: Event) {
    e.preventDefault();
    const clean = name.trim();
    renaming = false;
    if (clean && clean !== project.name) onsaved(await api.projects.update({ ...project, name: clean }));
  }
  async function saveDescription(e: Event) {
    e.preventDefault();
    editingDesc = false;
    onsaved(await api.projects.update({ ...project, description: desc.trim() || null }));
  }
  // The command menu opens the same editor the button does, and focus follows so typing lands in it.
  let hero: HTMLElement | undefined = $state();
  $effect(() => {
    const go = () => {
      desc = project.description ?? '';
      editingDesc = true;
      queueMicrotask(() => hero?.querySelector('textarea')?.focus());
    };
    addEventListener('command:project.description.edit', go);
    return () => removeEventListener('command:project.description.edit', go);
  });
  let openDate = $state<string | null>(null);
  async function saveDate(field: 'start_date' | 'target_date', value: string) {
    onsaved(await api.projects.update({ ...project, [field]: value || null }));
  }
</script>

<div class="hero" bind:this={hero}>
  <div class="art" aria-hidden="true"><Contour rings={11} size={260} /></div>
  <div class="main">
    <div class="title">
      <EntityIcon icon={project.icon ?? 'icon:project'} color={project.color} size={28} />
      {#if renaming}
        <form onsubmit={saveName}>
          <TextInput label="Project name" bind:value={name} />
          <Button variant="primary" type="submit">Save</Button>
          <Button onclick={() => (renaming = false)}>Cancel</Button>
        </form>
      {:else}
        <h2>{project.name}</h2>
      {/if}
    </div>

    {#if editingDesc}
      <form class="descform" onsubmit={saveDescription}>
        <TextArea label="Description" images rows={Math.min(20, Math.max(4, desc.split('\n').length + 1))} bind:value={desc}>
          {#snippet actions()}
            <span class="push"></span>
            <Button onclick={() => (editingDesc = false)}>Cancel</Button>
            <Button variant="primary" type="submit">Save</Button>
          {/snippet}
        </TextArea>
      </form>
    {:else if project.description}
      <!-- Clicking the text edits it (links still open); the keyboard path is the "Edit project description" command. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="desc md" class:clamp={long && !more} data-testid="description" use:openLinks use:images={project.description}
        onclick={(e) => { if (!(e.target as Element).closest('a')) dispatchEvent(new Event('command:project.description.edit')); }}
      >{@html renderMarkdown(project.description)}</div>
      {#if long}<div><Button variant="quiet" onclick={() => (more = !more)}>{more ? 'Show less' : 'Show more'}</Button></div>{/if}
    {:else}
      <div><Button icon="plus" onclick={() => { desc = ''; editingDesc = true; }}>Add description</Button></div>
    {/if}
  </div>

  <dl class="facts">
    <div class="progress" data-testid="progress">
      <dt>Progress</dt>
      <dd>
        <ProgressSummary projectId={project.id} {progress} />
      </dd>
    </div>
    <div>
      <dt>Start</dt>
      <dd>{@render dateField('start_date', 'Start date', 'Set start')}</dd>
    </div>
    <div>
      <dt>Target</dt>
      <dd>{@render dateField('target_date', 'Target date', 'Set target')}</dd>
    </div>
  </dl>
</div>

{#snippet dateField(field: 'start_date' | 'target_date', label: string, empty: string)}
  <Popover bind:open={() => openDate === field, (v) => (openDate = v ? field : null)}>
    {#snippet trigger(props)}
      <button {...props} type="button" class="date" class:unset={!project[field]} aria-label={label}>{humanDate(project[field], new Date(), empty)}</button>
    {/snippet}
    <span style="display: contents" use:dateCommit={(v) => saveDate(field, v)}><TextInput label="{label} value" type="date" value={project[field] ?? ''} /></span>
  </Popover>
{/snippet}

<style>
  .hero { position: relative; display: flex; flex-wrap: wrap; gap: var(--s-8); align-items: flex-start; justify-content: space-between; padding: var(--s-7); border-bottom: 1px solid var(--border); background: var(--band-1); overflow: hidden; }
  .art { position: absolute; right: var(--s-7); top: calc(var(--s-8) * -1); color: var(--band-3); opacity: 0.7; pointer-events: none; }
  .main { position: relative; display: grid; gap: var(--s-5); min-width: 0; flex: 1 1 14em; }
  .title { display: flex; align-items: center; gap: var(--s-5); }
  h2 { font-size: var(--fs-display); font-weight: 800; letter-spacing: -0.03em; line-height: var(--lh-tight); }
  .desc { font-size: var(--fs-lg); line-height: var(--lh-body); cursor: text; }
  form { display: flex; gap: var(--s-4); align-items: center; }
  .descform { display: grid; }
  .descform :global(.wrap) { width: 100%; }
  .push { flex: 1; }
  .clamp { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 6; line-clamp: 6; overflow: hidden; }
  .facts { position: relative; --chart-bg: var(--band-1); display: grid; gap: var(--s-5); min-width: 280px; margin: 0; }
  dt { font-size: var(--fs-xs); font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--band-count); margin-bottom: var(--s-2); }
  dd { margin: 0; }
  .date { height: var(--ctl-h); padding: 0 var(--s-5); border: 1px solid var(--control); border-radius: var(--r-ctl); background: var(--sheet); color: var(--ink); font-weight: 600; }
  .date.unset { color: var(--muted); font-weight: 400; background: transparent; border-style: dashed; }
  .date:hover { border-color: var(--muted); }
  .progress dd { display: grid; gap: var(--s-3); }
  .md :global(img), .desc :global(img) { max-width: 100%; border-radius: var(--r-sm); cursor: zoom-in; }
</style>
