<script lang="ts">
  import { publishRows, selection } from '../lib/selection.svelte';
  import { dateCommit } from '../lib/dateCommit';
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import type { Comment, InboxChoice, Issue, IssuePatch, Project, Status } from '../lib/bindings';
  import { navigate } from '../app/routes';
  import Button from '../ui/Button.svelte';
  import Checkbox from '../ui/Checkbox.svelte';
  import EmptyState from '../ui/EmptyState.svelte';
  import PageHeader from '../ui/PageHeader.svelte';
  import Select from '../ui/Select.svelte';
  import Skeleton from '../ui/Skeleton.svelte';
  import TextArea from '../ui/TextArea.svelte';
  import TextInput from '../ui/TextInput.svelte';
  import Description from './detail/Description.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';

  type Mode = 'delegate' | 'defer' | 'schedule' | 'backlog' | 'project' | 'comment' | null;
  // The Inbox as it was when the page opened, oldest first. A processed issue stays in the list (as `gone`) so
  // "12 of 74" keeps its meaning and Back and Skip walk the same order.
  let order = $state<Issue[]>([]);
  let gone = $state(new Set<number>());
  let at = $state(0);
  let loaded = $state(false);
  let error = $state('');
  let mode = $state<Mode>(null);
  let note = $state('');
  let remark = $state('');
  // Comments on the shown issue, so an added one is visible at once.
  let remarks = $state<Comment[]>([]);
  let until = $state('');
  let time = $state('');
  let projectId = $state('');
  let asNext = $state(false);
  // The Inbox view leaves For AI items to AI, so Process Inbox does too until the owner asks for them.
  let showAi = $state(false);
  let aiLeft = $state(0);
  let labelIds = $state(new Set<number>());
  // Projects that already have an open next action; a Next pick there leaves the flag off by default.
  let withNext = $state(new Set<number>());
  let projects = $state<Project[]>([]);
  let statuses = $state<Status[]>([]);
  let editingDescription = $state(false);
  let title = $state('');

  const current = $derived(order[at] as Issue | undefined);
  // The one issue on the card is the row the keys act on.
  publishRows(() => (current ? [current.id] : []));
  $effect(() => selection.focus(current?.id ?? null));
  const left = $derived(order.length - gone.size);
  const iso = (days: number) => {
    const d = new Date();
    d.setDate(d.getDate() + days);
    return d.toLocaleDateString('sv');
  };
  const ahead = (from: number, step: number) => {
    for (let i = from + step; i >= 0 && i < order.length; i += step) if (!gone.has(order[i].id)) return i;
    return null;
  };

  // Consideration and Reminder are plain status moves, so they exist only where the workspace has that status.
  const named = (n: string) => statuses.find((x) => x.name.toLowerCase() === n.toLowerCase());
  async function setStatus(name: string) {
    const st = named(name);
    if (!current || !st) return;
    const id = current.id;
    try {
      await api.issues.update(id, { status_id: st.id });
      error = '';
      gone = new Set([...gone, id]);
      move(ahead(at, 1));
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
  // `status` ties the hint to that status's live definition; the other hints are fixed.
  type Choice = { id: string; name: string; icon: string; kbd: string; hint?: string; status?: string; mode?: Exclude<Mode, null>; variant?: 'primary' | 'danger'; go: () => void };
  const choices = $derived<Choice[]>([
    { id: 'do', name: 'Do it now', icon: 'check', kbd: 'o', hint: 'Takes under two minutes: do it and mark it Done.', variant: 'primary', go: () => void run('Done') },
    { id: 'delegate', name: 'Delegate', icon: 'user', kbd: 'y', hint: 'Someone else should do it; note who you are waiting on.', status: 'Delegated', mode: 'delegate', go: () => open('delegate') },
    { id: 'defer', name: 'Defer', icon: 'clock', kbd: 'z', hint: 'Hide it until a date, then it comes back to the Inbox.', mode: 'defer', go: () => open('defer') },
    { id: 'schedule', name: 'Schedule', icon: 'calendar', kbd: 'v', hint: 'It belongs on a specific day.', mode: 'schedule', go: () => open('schedule') },
    { id: 'next', name: 'Next', icon: 'arrow-right', kbd: 'n', status: 'Next', go: () => void toNext() },
    { id: 'backlog', name: 'Backlog', icon: 'archive', kbd: 'i', status: 'Backlog', mode: 'backlog', go: () => open('backlog') },
    { id: 'someday', name: 'Someday', icon: 'star', kbd: 'b', status: 'Someday', go: () => void run('Someday') },
    { id: 'consideration', name: 'Consideration', icon: 'lightbulb', kbd: 'shift+x', status: 'Consideration', go: () => void setStatus('Consideration') },
    { id: 'reminder', name: 'Reminder', icon: 'bell', kbd: 'shift+r', status: 'Reminder', go: () => void setStatus('Reminder') },
    { id: 'project', name: 'Project', icon: 'project', kbd: 'shift+a', hint: 'It belongs to a project.', mode: 'project', go: () => open('project') },
    { id: 'comment', name: 'Comment', icon: 'chat', kbd: 'shift+m', hint: 'Add a note and keep processing.', mode: 'comment', go: () => open('comment') },
    { id: 'trash', name: 'Trash', icon: 'trash', kbd: 'q', hint: 'Not worth keeping.', variant: 'danger', go: () => void run('Trash') },
  ].filter((c) => c.id !== 'consideration' && c.id !== 'reminder' || named(c.name)));
  const hintOf = (c: Choice) => c.status ? named(c.status)?.definition.trim() ?? c.hint : c.hint;

  async function load(keep: number | null = null) {
    try {
      const all = await api.inbox.list();
      order = showAi ? all : all.filter((i) => !i.label_ids.some((l) => labelIds.has(l)));
      aiLeft = all.length - order.length;
      gone = new Set();
      const i = keep === null ? -1 : order.findIndex((x) => x.id === keep);
      at = Math.max(i, 0);
      error = '';
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
    loaded = true;
  }
  $effect(() => {
    title = current?.title ?? '';
    projectId = current?.project_id ? String(current.project_id) : '';
    mode = null;
    editingDescription = false;
    const id = current?.id;
    remarks = [];
    if (id !== undefined) api.comments.list(id).then((l) => current?.id === id && (remarks = l), () => {});
  });

  const move = (to: number | null) => to === null ? (at = order.length) : (at = to);
  const skip = () => current && move(ahead(at, 1));
  const back = () => ahead(at, -1) !== null && move(ahead(at, -1));

  async function run(choice: InboxChoice) {
    if (!current) return;
    const id = current.id;
    try {
      await api.inbox.process(id, choice);
      error = '';
      gone = new Set([...gone, id]);
      move(ahead(at, 1));
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
  const toNext = () => run({ Next: { project: projectId ? Number(projectId) : null, as_next_action: asNext && !!projectId } });
  const open = (m: Exclude<Mode, null>) => {
    if (!current) return;
    mode = mode === m ? null : m;
    if ((m === 'defer' || m === 'schedule') && !until) until = iso(1);
  };
  async function stay(f: () => Promise<unknown>) {
    try {
      await f();
      error = '';
      mode = null;
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  }
  const confirm = (e: Event) => {
    e.preventDefault();
    if (mode === 'delegate') void run({ Delegate: { note } }).then(() => (note = ''));
    else if (mode === 'defer') void run({ Defer: { until } });
    else if (mode === 'schedule') void run({ Schedule: { date: until, time: time || null } }).then(() => (time = ''));
    else if (mode === 'backlog') void run({ Backlog: { project: projectId ? Number(projectId) : null } });
    else if (mode === 'project') void stay(async () => { order[at] = await api.issues.update(current!.id, { project_id: projectId ? Number(projectId) : null }); });
    else if (mode === 'comment') void stay(async () => { remarks = [...remarks, await api.comments.addComment(current!.id, remark.trim())]; remark = ''; });
  };

  $effect(() => {
    asNext = !!projectId && !withNext.has(Number(projectId));
  });

  const save = async (patch: IssuePatch) => {
    if (!current) return;
    try {
      order[at] = await api.issues.update(current.id, patch);
      error = '';
    } catch (e) {
      error = (e as { message?: string }).message ?? String(e);
    }
  };
  const saveTitle = () => {
    const t = title.trim();
    if (current && t && t !== current.title) void save({ title: t });
    else title = current?.title ?? '';
  };

  $effect(() => {
    const on: Record<string, () => void> = {
      'process.do': () => void run('Done'),
      'process.delegate': () => open('delegate'),
      'process.defer': () => open('defer'),
      'process.schedule': () => open('schedule'),
      'process.next': () => void toNext(),
      'process.backlog': () => open('backlog'),
      'process.project': () => open('project'),
      'process.comment': () => open('comment'),
      'process.someday': () => void run('Someday'),
      'process.consideration': () => void setStatus('Consideration'),
      'process.reminder': () => void setStatus('Reminder'),
      'process.trash': () => void run('Trash'),
      'process.skip': skip,
      'process.back': back,
      // An undo (or any write elsewhere) changed the Inbox: read it again and stay on this issue.
      'view.refresh': () => void load(current?.id ?? null),
    };
    for (const [k, f] of Object.entries(on)) addEventListener(`command:${k}`, f);
    return () => Object.entries(on).forEach(([k, f]) => removeEventListener(`command:${k}`, f));
  });

  onMount(() => {
    api.projects.list().then((p) => (projects = p.filter((x) => !x.archived_at)), () => {});
    api.labels.list().then((l) => { labelIds = new Set(l.filter((x) => x.name.toLowerCase() === 'for ai').map((x) => x.id)); void load(); }, () => void load());
    api.statuses.list().then((l) => (statuses = l), () => {});
    api.next.list().then((l) => (withNext = new Set(l.filter((n) => n.issue).map((n) => n.project.id))), () => {});
  });
</script>

<PageHeader title="Process Inbox" icon="icon:inbox">
  {#snippet actions()}
    {#if current}<span class="progress" aria-live="polite">{at + 1} of {order.length}</span>{/if}
  {/snippet}
</PageHeader>

<div class="body">
  {#if error}<p role="alert" class="error">{error}</p>{/if}
  {#if !loaded}
    <Skeleton />
  {:else if current}
    <article class="card" aria-label={current.key}>
      <div class="side" role="group" aria-label="Choices"><ul class="actions">
        {#each choices as c (c.id)}
          <li>
            <button type="button" class="act {c.variant ?? ''}" aria-pressed={c.mode ? mode === c.mode : undefined} onclick={c.go}>
              <Icon name={c.icon} />
              <span class="name">{c.name}</span>
              <span class="cap"><Kbd keys={c.kbd} /></span>
              {#if hintOf(c)}<span class="hint">{hintOf(c)}</span>{/if}
            </button>
          </li>
        {/each}
      </ul></div>

      <div class="work">
      <p class="key">{current.key}</p>
      <TextInput label="Title" bind:value={title} onchange={saveTitle} />
      <Description issue={current} {save} bind:editing={editingDescription} />

      <div class="ask">
        <Select label="Project" placeholder="No project" bind:value={projectId} items={[{ value: '', label: 'No project' }, ...projects.map((p) => ({ value: String(p.id), label: p.name }))]} />
        <label class="also"><Checkbox label="Also make it the project's next action" disabled={!projectId} bind:checked={asNext} /><span>Also make it the project's next action</span></label>
      </div>

      {#if mode}
        <form class="ask" onsubmit={confirm} onkeydown={(e) => e.key === 'Escape' && (mode = null)}>
          {#if mode === 'delegate'}
            <TextInput label="Waiting on" placeholder="Waiting on whom?" bind:value={note} />
            <Button type="submit" variant="primary" disabled={!note.trim()} title={note.trim() ? undefined : 'Say who it is delegated to first'}>Delegate</Button>
          {:else if mode === 'defer'}
            <span style="display: contents" use:dateCommit={(v) => (until = v)}><TextInput label="Hide until" type="date" value={until} /></span>
            <Button onclick={() => (until = iso(1))}>Tomorrow</Button>
            <Button onclick={() => (until = iso(7))}>Next week</Button>
            <Button onclick={() => (until = iso(30))}>Next month</Button>
            <Button type="submit" variant="primary" disabled={!until} title={until ? undefined : 'Pick a date first'}>Defer</Button>
          {:else if mode === 'schedule'}
            <span style="display: contents" use:dateCommit={(v) => (until = v)}><TextInput label="Due on" type="date" value={until} /></span>
            <TextInput label="At (optional)" type="time" bind:value={time} />
            <Button type="submit" variant="primary" disabled={!until} title={until ? undefined : 'Pick a date first'}>Schedule</Button>
          {:else if mode === 'comment'}
            <TextArea label="Comment" rows={3} bind:value={remark} />
            <Button type="submit" variant="primary" disabled={!remark.trim()} title={remark.trim() ? undefined : 'Write a comment first'}>Add comment</Button>
          {:else}
            <Button type="submit" variant="primary">{mode === 'backlog' ? 'Move to Backlog' : 'Set project'}</Button>
          {/if}
          <Button onclick={() => (mode = null)}>Cancel</Button>
        </form>
      {/if}

      {#if remarks.length}
        <ul class="remarks" aria-label="Comments">
          {#each remarks as c (c.id)}<li>{c.body}</li>{/each}
        </ul>
      {/if}

      <div class="nav">
        <Button icon="chevron-left" kbd="shift+arrowleft" disabled={ahead(at, -1) === null} title={ahead(at, -1) === null ? 'This is the first issue' : undefined} onclick={back}>Back</Button>
        <Button icon="chevron-right" kbd="shift+arrowright" onclick={skip}>Skip</Button>
      </div>
      </div>
    </article>
  {:else if left === 0}
    <EmptyState title="Inbox zero" hint={order.length ? `You processed ${order.length} ${order.length === 1 ? 'issue' : 'issues'}. Nothing is waiting.` : 'Nothing is waiting in the Inbox.'}>
      {#snippet action()}<Button variant="primary" onclick={() => navigate('/')}>Done</Button>{/snippet}
    </EmptyState>
  {:else}
    <EmptyState title="End of the list" hint={`${left} ${left === 1 ? 'issue was' : 'issues were'} skipped.`}>
      {#snippet action()}<Button variant="primary" onclick={() => load()}>Go through them again</Button>{/snippet}
    </EmptyState>
  {/if}
  {#if loaded && aiLeft > 0 && !current}
    <p class="ai">{aiLeft} For AI {aiLeft === 1 ? 'item is' : 'items are'} in the Inbox. <Button onclick={() => { showAi = true; void load(); }}>Show them.</Button></p>
  {/if}
</div>

<style>
  .body { padding: 0 var(--s-7) var(--s-7); display: grid; gap: var(--s-5); }
  .progress { color: var(--muted); font-size: var(--fs-sm); font-variant-numeric: tabular-nums; }
  .card { display: grid; gap: var(--s-5); padding: var(--s-6); border: 1px solid var(--border); border-radius: var(--r-sheet); background: var(--card); }
  .card { grid-template-columns: minmax(240px, 340px) minmax(0, 1fr); }
  .work { display: grid; gap: var(--s-5); align-content: start; min-width: 0; }
  .key { margin: 0; color: var(--muted); font-size: var(--fs-sm); font-weight: 600; }
  .actions { margin: 0; padding: 0; list-style: none; display: grid; gap: var(--s-2); align-content: start; }
  .act { width: 100%; display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: var(--s-1) var(--s-3); padding: var(--s-3) var(--s-4); border: 1px solid var(--border); border-radius: var(--r-pop); background: transparent; color: var(--ink); font: inherit; text-align: left; cursor: pointer; }
  .act:hover, .act[aria-pressed='true'] { background: var(--raised); }
  .act.primary { border-color: var(--accent); }
  .act.danger { color: var(--signal); }
  .name { font-weight: 600; }
  .hint { grid-column: 2 / -1; color: var(--muted); font-size: var(--fs-sm); line-height: 1.35; }
  @media (max-width: 760px) { .card { grid-template-columns: 1fr; } }
  .ask, .nav { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-3); }
  .ask :global(.field) { flex: 1 1 220px; width: auto; }
  .also { display: inline-flex; align-items: center; gap: var(--s-2); color: var(--muted); font-size: var(--fs-sm); }
  .remarks { margin: 0; padding: 0; list-style: none; display: grid; gap: var(--s-3); color: var(--muted); font-size: var(--fs-sm); }
  .remarks li { white-space: pre-wrap; padding-left: var(--s-4); border-left: 2px solid var(--border); }
  .nav { justify-content: space-between; border-top: 1px solid var(--border); padding-top: var(--s-5); }
  .ai { margin: 0; color: var(--muted); font-size: var(--fs-sm); }
  .error { color: var(--warning); margin: 0; }
</style>
