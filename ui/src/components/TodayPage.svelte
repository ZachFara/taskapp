<script lang="ts">
  import { publishRows, rowState } from '../lib/selection.svelte';
  import { dateCommit } from '../lib/dateCommit';
  import { onMount } from 'svelte';
  import { navigate } from '../app/routes';
  import { api } from '../lib/api';
  import type { Event, Issue, IssuePatch, Label, Status } from '../lib/bindings';
  import { openDecisions } from '../lib/decisions.svelte';
  import { isOn } from '../lib/features.svelte';
  import { localDay } from '../lib/gantt';
  import { addDays, clock, minutesOf } from '../lib/plan';
  import { projects, selectedIssueId } from '../lib/stores.svelte';
  import { AHEAD, daysLate, finding, isForAi, statusNamed, todayLists } from '../lib/today';
  import Button from '../ui/Button.svelte';
  import CommandButton from './CommandButton.svelte';
  import PageHeader from '../ui/PageHeader.svelte';
  import Pill from '../ui/Pill.svelte';
  import Skeleton from '../ui/Skeleton.svelte';
  import StatusGlyph from '../ui/StatusGlyph.svelte';
  import TextInput from '../ui/TextInput.svelte';
  import { dayHeading } from './events/format';
  import { say } from './undoState.svelte';
  import { dayText, dueDay, workspaceZone } from './views/dates';

  // Today: what is late, what is due soon, your next actions, today's work blocks and what got done, with the Inbox
  // and AI's queue on the right. Every list comes from the issues as they are; the page owns no data of its own.
  let tz = $state(Intl.DateTimeFormat().resolvedOptions().timeZone);
  let today = $state('');
  let issues = $state<Issue[]>([]);
  let statuses = $state<Status[]>([]);
  let labels = $state<Label[]>([]);
  let nextIds = $state(new Set<number>());
  let blocks = $state<Event[]>([]);
  let inboxIssues = $state<Issue[]>([]);
  let loaded = $state(false);
  let picking = $state(false);
  let allAi = $state(false);

  const AI_SHOWN = 5;
  const PICK_SHOWN = 5;
  const noView = { filter: null, sorts: [], group_by: null, layout: 'List', columns: [], include_archived: false } as const;

  async function load() {
    tz = await workspaceZone();
    today = localDay(new Date(), tz);
    [issues, statuses, labels, nextIds, blocks, inboxIssues] = await Promise.all([
      api.views.query(noView),
      api.statuses.list(),
      api.labels.list(),
      isOn('next_actions') ? api.next.list().then((n) => new Set(n.flatMap((r) => (r.issue ? [r.issue.id] : [])))) : new Set<number>(),
      isOn('time_blocking') ? api.events.list(today, addDays(today, 1)).then((l) => l.filter((e) => e.issue_ids.length > 0 && !e.all_day && e.starts_at.slice(0, 10) === today)) : [],
      api.inbox.list(),
    ]);
    loaded = true;
  }
  onMount(() => {
    const refresh = () => void load().catch(fail);
    refresh();
    for (const e of ['rows:changed', 'history:wrote']) addEventListener(e, refresh);
    return () => ['rows:changed', 'history:wrote'].forEach((e) => removeEventListener(e, refresh));
  });
  const fail = (e: unknown) => say({ label: (e as { message?: string }).message ?? String(e), tone: 'error' });

  const lists = $derived(todayLists(issues, statuses, labels, nextIds, today, tz));
  // Process Inbox leaves For AI items to AI, so the count does too.
  const inbox = $derived.by(() => {
    const ai = isForAi(labels);
    return inboxIssues.filter((i) => !ai(i)).length;
  });
  const said = $derived(finding(lists, today, tz));
  const statusOf = (i: Issue) => statuses.find((s) => s.id === i.status_id);
  const projectOf = (i: Issue) => projects.find((p) => p.id === i.project_id);
  const doneStatus = $derived(statusNamed(statuses, 'done', 'Completed'));
  const nextStatus = $derived(statuses.find((s) => s.name.toLowerCase() === 'next'));
  // The rows on screen, top to bottom, for j/k/x/s and the command menu.
  publishRows(() => [...lists.overdue, ...lists.coming, ...lists.next, ...(picking ? lists.backlog.slice(0, PICK_SHOWN) : []), ...lists.done, ...(allAi ? lists.ai : lists.ai.slice(0, AI_SHOWN))].map((i) => i.id));
  const decisions = $derived(isOn('decisions') ? openDecisions().length : null);

  // One bulk write per click, so each is one undo step like the same change from the command menu.
  async function write(i: Issue, patch: IssuePatch) {
    try {
      await api.issues.bulkUpdate([i.id], { patch });
      await load();
    } catch (e) {
      fail(e);
    }
  }
  const due = (i: Issue, day: string) => write(i, { due: { Date: day } });
  const open = (e: MouseEvent, i: Issue) => (e.preventDefault(), (selectedIssueId.value = i.id));
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

{#snippet row(i: Issue, meta?: import('svelte').Snippet)}
  {@const st = statusOf(i)}
  {@const p = projectOf(i)}
  <li class="row" data-key={i.key} {...rowState(i.id)}>
    {#if st}<StatusGlyph category={st.category} icon={st.icon} color={st.color} size={14} label={st.name} />{/if}
    <span class="key">{i.key}</span>
    <a class="t" href={`/issue/${i.key}`} title={i.title} onclick={(e) => open(e, i)}>{i.title}</a>
    <span class="meta">{#if p}<Pill>{p.name}</Pill>{/if}{@render meta?.()}</span>
  </li>
{/snippet}

<PageHeader title="Today" icon="icon:sun">
  {#snippet actions()}<CommandButton command="shutdown.open" />{/snippet}
</PageHeader>

<main class="body">
  {#if !loaded}
    <Skeleton height="var(--row-h)" />
  {:else}
    <p class="finding">{said.before}{#if said.strong}<b>{said.strong}</b>{/if}{said.after}</p>
    <p class="date">{dayHeading(today)}</p>
    <div class="wrap">
      <div class="main">
        {#if lists.overdue.length}
          <section aria-label="Overdue">
            <h2>Overdue <span>{lists.overdue.length}</span></h2>
            <ul>
              {#each lists.overdue as i (i.id)}
                {@const d = dueDay(i, tz)!}
                {#snippet late()}<span class="late">{dayText(d)}, {plural(daysLate(d, today), 'day', 'days')} late</span>{/snippet}
                {@render row(i, late)}
                <li class="acts">
                  {#if doneStatus}<Button onclick={() => write(i, { status_id: doneStatus.id })}>Done</Button>{/if}
                  <Button onclick={() => due(i, addDays(today, 1))}>Tomorrow</Button>
                  <Button onclick={() => due(i, addDays(today, 7))}>Next week</Button>
                  <span class="pick" use:dateCommit={(v) => v && due(i, v)}><TextInput type="date" label={`Pick a due date for ${i.key}`} value={d} /></span>
                </li>
              {/each}
            </ul>
          </section>
        {/if}

        {#if lists.coming.length}
          <section aria-label="Coming up">
            <h2>Coming up <span>next {AHEAD} days</span></h2>
            <ul>
              {#each lists.coming as i (i.id)}
                {#snippet when()}<span class="due">{dayText(dueDay(i, tz)!)}</span>{/snippet}
                {@render row(i, when)}
              {/each}
            </ul>
          </section>
        {/if}

        <section aria-label="Your next actions">
          <h2>Your next actions <span>{lists.next.length}</span></h2>
          {#if lists.next.length}
            <ul>{#each lists.next as i (i.id)}{@render row(i)}{/each}</ul>
          {:else if !picking}
            <div class="empty">
              <p>Nothing of yours is in Next.{lists.backlog.length ? ` ${lists.backlog.length} of your issues ${lists.backlog.length === 1 ? 'waits' : 'wait'} in Backlog, oldest first.` : ''}</p>
              {#if lists.backlog.length && nextStatus}<Button onclick={() => (picking = true)}>Pick from Backlog</Button>{/if}
            </div>
          {/if}
          {#if picking && nextStatus}
            <ul aria-label="Oldest in Backlog">
              {#each lists.backlog.slice(0, PICK_SHOWN) as i (i.id)}
                {#snippet move()}<Button onclick={() => write(i, { status_id: nextStatus.id })}>Move to Next</Button>{/snippet}
                {@render row(i, move)}
              {/each}
            </ul>
          {/if}
        </section>

        {#if isOn('time_blocking')}
          <section aria-label="Work blocks">
            <h2>Work blocks <span>{blocks.length ? plural(blocks.length, 'block', 'blocks') : 'none planned yet'}</span><span class="act"><Button onclick={() => navigate('/plan')}>Plan the day</Button></span></h2>
            {#if blocks.length}
              <ul class="blocks">
                {#each blocks as e (e.id)}
                  {@const from = minutesOf(e.starts_at)}
                  <li>{clock(from)}<span>{e.ends_at ? `${minutesOf(e.ends_at) - from} min, ` : ''}{e.title}</span></li>
                {/each}
              </ul>
            {/if}
          </section>
        {/if}

        {#if lists.done.length}
          <section aria-label="Done today">
            <h2>Done today <span>{lists.done.length}</span></h2>
            <ul>{#each lists.done as i (i.id)}{@render row(i)}{/each}</ul>
          </section>
        {/if}
      </div>

      <aside class="side">
        <section aria-label="Waiting on you">
          <h2>Waiting on you</h2>
          <div class="queue">
            <div><b>{inbox}</b> <span class="lbl">in the Inbox</span></div>
            {#if isOn('process_inbox') && inbox > 0}<Button variant="primary" onclick={() => navigate('/process')}>Process</Button>{:else}<span></span>{/if}
            {#if decisions !== null}
              <div><b>{decisions}</b> <span class="lbl">{decisions === 1 ? 'decision' : 'decisions'} to answer</span></div>
              {#if decisions > 0}<Button onclick={() => navigate('/decisions')}>Answer</Button>{:else}<span></span>{/if}
            {/if}
          </div>
        </section>
        <section class="ai" aria-label="AI's next work">
          <h2>AI's next work <span>{plural(lists.ai.length, 'For AI issue', 'For AI issues')} in Next</span>
            {#if lists.ai.length > AI_SHOWN}<span class="act"><Button onclick={() => (allAi = !allAi)}>{allAi ? 'Show fewer' : 'Show all'}</Button></span>{/if}</h2>
          <ul>{#each allAi ? lists.ai : lists.ai.slice(0, AI_SHOWN) as i (i.id)}{@render row(i)}{/each}</ul>
          <p class="note">AI's work stays out of your lists. It is here so you can see what it will pick up next.</p>
        </section>
      </aside>
    </div>
  {/if}
</main>

<style>
  .body { padding: 0 var(--s-7) var(--s-7); }
  .finding { margin: 0; font-size: var(--fs-lg); line-height: var(--lh-body); }
  .finding b { font-weight: 600; }
  .date { margin: var(--s-2) 0 var(--s-6); color: var(--muted); font-size: var(--fs-sm); }
  .wrap { display: grid; grid-template-columns: minmax(0, 1fr) minmax(220px, 300px); gap: var(--s-8); align-items: start; }
  @media (max-width: 900px) { .wrap { grid-template-columns: minmax(0, 1fr); } }
  section { margin-bottom: var(--s-7); }
  h2 { display: flex; align-items: baseline; gap: var(--s-3); margin: 0 0 var(--s-3); font-size: var(--fs-md); font-weight: 600; }
  h2 span { color: var(--muted); font-weight: 500; }
  h2 .act { margin-left: auto; }
  ul { list-style: none; margin: 0; padding: 0; }
  .row { display: flex; align-items: center; gap: var(--s-4); min-height: var(--row-h); border-bottom: 1px solid var(--border); }
  .key { flex: none; color: var(--muted); font-variant-numeric: tabular-nums; }
  .t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: inherit; text-decoration: none; }
  .t:hover { text-decoration: underline; }
  .meta { display: flex; align-items: center; gap: var(--s-3); flex: none; }
  .due { color: var(--muted); font-variant-numeric: tabular-nums; }
  .late { color: var(--signal); font-weight: 600; font-size: var(--fs-sm); }
  .acts { display: flex; align-items: center; gap: var(--s-3); padding: var(--s-3) 0 var(--s-4); }
  .pick { width: 9em; }
  .empty { display: flex; align-items: center; gap: var(--s-5); padding: var(--s-5) var(--s-6); border-radius: var(--r-ctl); background: var(--raised); }
  .empty p { margin: 0; flex: 1; line-height: var(--lh-body); }
  .blocks { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: var(--s-3); }
  .blocks li { display: flex; flex-direction: column; gap: var(--s-1); padding: var(--s-3) var(--s-4); border: 1px solid var(--border); border-radius: var(--r-ctl); font-weight: 600; font-variant-numeric: tabular-nums; }
  .blocks span { font-weight: 400; color: var(--muted); font-size: var(--fs-sm); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .queue { display: grid; grid-template-columns: 1fr auto; gap: var(--s-4) var(--s-5); align-items: center; padding: var(--s-5) var(--s-6); border-radius: var(--r-ctl); background: var(--raised); }
  .queue b { font-size: var(--fs-title); font-weight: 600; font-variant-numeric: tabular-nums; }
  .lbl { color: var(--muted); font-size: var(--fs-sm); }
  .ai .row { color: var(--muted); }
  .ai .t { color: var(--ink); }
  .note { margin: var(--s-4) 0 0; color: var(--muted); font-size: var(--fs-sm); line-height: var(--lh-body); }
</style>
