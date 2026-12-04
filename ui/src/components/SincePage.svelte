<script lang="ts">
  import { publishRows, rowState } from '../lib/selection.svelte';
  import { onMount } from 'svelte';
  import { navigate } from '../app/routes';
  import { api } from '../lib/api';
  import type { ErrorPayload, Issue, SinceReport, SinceStep } from '../lib/bindings';
  import { isOn } from '../lib/features.svelte';
  import { loadSince, needsYou, receipt, sinceCount, summary, timeText, touched, windowText } from '../lib/since.svelte';
  import { projects, refreshAll, statuses } from '../lib/stores.svelte';
  import Button from '../ui/Button.svelte';
  import Dialog from '../ui/Dialog.svelte';
  import PageHeader from '../ui/PageHeader.svelte';
  import Skeleton from '../ui/Skeleton.svelte';
  import StatusGlyph from '../ui/StatusGlyph.svelte';
  import { workspaceZone } from './views/dates';
  import { say } from './undoState.svelte';

  let report = $state<SinceReport | null>(null);
  let inbox = $state(new Set<number>());
  let tz = $state('UTC');
  let error = $state('');
  let open = $state<Record<string, boolean>>({});
  let reverting = $state<SinceStep | null>(null);
  let confirming = $state(false);

  const load = async () => {
    try {
      const [r, box, zone] = await Promise.all([api.history.since(), api.inbox.list(), workspaceZone()]);
      [report, inbox, tz, error] = [r, new Set(box.map((i) => i.id)), zone, ''];
      sinceCount.n = touched(r);
    } catch (e) {
      error = (e as Partial<ErrorPayload>).message ?? String(e);
    }
  };
  // Opening the page only reads: the marker moves on Mark all seen alone.
  onMount(() => {
    void load();
    if (!statuses.length) void refreshAll();
  });

  const byId = $derived(new Map((report?.issues ?? []).map((i) => [i.id, i])));
  const statusNames = $derived(new Map(statuses.map((s) => [s.id, s.name])));
  const needs = $derived(report ? needsYou(report, inbox) : []);
  const needIds = $derived(new Set(needs.map((i) => i.id)));
  const allFiled = $derived(report?.steps.flatMap((s) => s.created) ?? []);
  const comments = $derived(report?.steps.reduce((k, s) => k + s.commented.length, 0) ?? 0);
  const closed = $derived((report?.issues ?? []).filter((i) => i.completed_at && report && i.completed_at > report.since).length);

  // The when strip: AI's issues per slice of the window, 24 slices.
  const SLICES = 24;
  const strip = $derived.by(() => {
    if (!report) return [];
    const [from, to] = [new Date(report.since).getTime(), new Date(report.until).getTime()];
    const bins = Array<number>(SLICES).fill(0);
    for (const s of report.steps) {
      const k = Math.min(SLICES - 1, Math.max(0, Math.floor(((new Date(s.at).getTime() - from) / Math.max(1, to - from)) * SLICES)));
      bins[k] += new Set([...s.created, ...s.changed, ...s.commented]).size;
    }
    const top = Math.max(1, ...bins);
    return bins.map((v) => v / top);
  });

  // One project for everything a batch filed: the batch offers to open it.
  const projectOf = (s: SinceStep) => {
    const ids = new Set(s.created.map((i) => byId.get(i)?.project_id));
    const only = ids.size === 1 ? [...ids][0] : null;
    return only == null ? undefined : projects.find((p) => p.id === only);
  };
  const projectName = (i: Issue) => projects.find((p) => p.id === i.project_id)?.name;
  const statusOf = (i: Issue) => statuses.find((s) => s.id === i.status_id);

  type Row = { issue: Issue; what: string };
  // A batch that filed many issues reads as one receipt; smaller steps list their issues, three at first.
  const BATCH = 5;
  const SHOWN = 3;
  const rowsOf = (s: SinceStep): Row[] => {
    const created = s.created.filter((i) => !needIds.has(i));
    const out: Row[] = [
      ...created.map((id) => ({ id, what: s.commented.includes(id) ? 'Filed, with a comment' : 'Filed' })),
      ...s.changed.map((id) => ({ id, what: s.commented.includes(id) ? 'Changed, with a comment' : 'Changed' })),
      ...s.commented.filter((id) => !s.created.includes(id) && !s.changed.includes(id)).map((id) => ({ id, what: 'Commented' })),
    ].flatMap(({ id, what }) => (byId.get(id) ? [{ issue: byId.get(id)!, what }] : []));
    return out.filter((r, k) => out.findIndex((x) => x.issue.id === r.issue.id && x.what === r.what) === k);
  };
  const sub = (s: SinceStep) => {
    const parts = [s.created.length && `${s.created.length} filed`, s.changed.length && `${s.changed.length} changed`, s.commented.length && `${s.commented.length} comment${s.commented.length === 1 ? '' : 's'}`];
    return [s.agent, parts.filter(Boolean).join(', '), timeText(s.at, tz)].filter(Boolean).join(' · ');
  };

  // The rows on screen, in the order of the groups below: each list stops at SHOWN until it is opened.
  publishRows(() => {
    const take = (id: string, list: Row[]) => (open[id] ? list : list.slice(0, SHOWN)).map((r) => r.issue.id);
    return [
      ...take('needs', needs.map((issue) => ({ issue, what: 'Filed' }))),
      ...(report?.steps ?? []).flatMap((s) => {
        const list = rowsOf(s);
        if (s.created.length < BATCH) return take(`s${s.step ?? s.at}`, list);
        const rest = list.filter((r) => !r.what.startsWith('Filed'));
        return take(`s${s.step}`, rest);
      }),
    ];
  });

  async function markSeen() {
    if (!report) return;
    await api.history.markSeen(report.until);
    await load();
  }

  async function revert() {
    const s = reverting;
    confirming = false;
    if (s?.step == null) return;
    try {
      await api.history.revertStep(s.step);
      say({ label: `Reverted: ${s.label}`, tone: 'success' });
      await Promise.all([load(), refreshAll(), loadSince()]);
    } catch (e) {
      say({ label: (e as Partial<ErrorPayload>).message ?? 'Revert failed', tone: 'error' });
    }
  }
  const go = (e: MouseEvent, to: string) => (e.preventDefault(), navigate(to));
</script>

{#snippet row(r: Row)}
  {@const st = statusOf(r.issue)}
  <li data-key={r.issue.key} {...rowState(r.issue.id)}>
    <a href={`/issue/${r.issue.key}`} onclick={(e) => go(e, `/issue/${r.issue.key}`)}>
      <span class="glyph">{#if st}<StatusGlyph category={st.category} icon={st.icon} color={st.color} size={14} label={st.name} />{/if}</span>
      <span class="key">{r.issue.key}</span>
      <span class="title" class:gone={r.issue.archived_at}>{r.issue.title}</span>
      {#if r.what !== 'Filed'}<span class="pill">{r.what}</span>{:else if projectName(r.issue)}<span class="pill">{projectName(r.issue)}</span>{/if}
    </a>
  </li>
{/snippet}

{#snippet rows(id: string, list: Row[])}
  <ul>{#each open[id] ? list : list.slice(0, SHOWN) as r (r.issue.id + r.what)}{@render row(r)}{/each}</ul>
  {#if list.length > SHOWN && !open[id]}<button type="button" class="more" onclick={() => (open[id] = true)}>Show {list.length - SHOWN} more</button>{/if}
{/snippet}

<PageHeader title="Since you looked" icon="icon:undo">
  {#snippet actions()}
    {#if report}<span class="window">{windowText(report.since, new Date(report.until), tz)}</span>{/if}
    <Button variant="primary" disabled={!report?.steps.length} onclick={markSeen}>Mark all seen</Button>
  {/snippet}
</PageHeader>

<main class="body">
  {#if error}<p role="alert" class="error">{error}</p>{/if}
  {#if report === null}
    {#if !error}<Skeleton height="var(--row-h)" />{/if}
  {:else}
    <div class="finding">
      <p>{summary(report, inbox, tz)}</p>
      {#if needs.length}<Button onclick={() => navigate(isOn('process_inbox') ? '/process' : '/inbox')}>Process the {needs.length}</Button>{/if}
    </div>
    {#if report.steps.length}
      <div class="wrap">
        <div class="groups">
          {#if needs.length}
            <section class="grp" aria-label="Needs you">
              <h2>Needs you <span>{needs.length} filed into your Inbox</span></h2>
              {@render rows('needs', needs.map((issue) => ({ issue, what: 'Filed' })))}
            </section>
          {/if}
          {#each report.steps as s (s.step ?? s.at + s.label)}
            {@const list = rowsOf(s)}
            {@const p = projectOf(s)}
            <section class="grp" aria-label={s.label}>
              <h2>
                <span class="lbl">{s.label}</span> <span class="sub">{sub(s)}</span>
                <span class="act">
                  {#if p && s.created.length >= BATCH}<Button onclick={() => navigate(`/project/${p.slug}`)}>Open project</Button>{/if}
                  {#if s.step != null}<Button onclick={() => ((reverting = s), (confirming = true))}>{s.created.length + s.changed.length > 1 ? 'Revert this batch' : 'Revert'}</Button>{/if}
                </span>
              </h2>
              {#if s.created.length >= BATCH}
                <div class="receipt">
                  <p>{receipt(s, byId, statusNames)}</p>
                  <p class="steps">{s.created.slice(0, 4).map((i) => byId.get(i)?.title).filter(Boolean).join(' · ')}{s.created.length > 4 ? ` … ${byId.get(s.created.at(-1)!)?.title ?? ''}` : ''}</p>
                </div>
                {#if list.some((r) => !r.what.startsWith('Filed'))}{@render rows(`s${s.step}`, list.filter((r) => !r.what.startsWith('Filed')))}{/if}
              {:else if list.length}
                {@render rows(`s${s.step ?? s.at}`, list)}
              {/if}
            </section>
          {/each}
        </div>
        <aside>
          <dl class="card kv">
            <div><dt>Filed by AI</dt><dd>{allFiled.length}</dd></div>
            <div><dt>Filed by you</dt><dd>{report.filed_by_you}</dd></div>
            <div><dt>Comments by AI</dt><dd>{comments}</dd></div>
            <div><dt>Closed</dt><dd>{closed}</dd></div>
          </dl>
          <div class="card">
            <h3>When it happened</h3>
            <div class="strip" role="img" aria-label="Changes by AI over the window">
              {#each strip as h, k (k)}<i style:height={`${Math.round(h * 100)}%`}></i>{/each}
            </div>
            <div class="ticks"><span>{timeText(report.since, tz)}</span><span>now</span></div>
          </div>
          <p class="note">Every row opens the issue. Revert takes one batch out; ⌘Z only walks back your own steps.</p>
        </aside>
      </div>
    {/if}
  {/if}
</main>

<Dialog bind:open={confirming} title="Revert this batch?" description={reverting ? `“${reverting.label}” is taken back: issues it filed go to the Archive and its edits are undone. You can restore archived issues.` : undefined}>
  {#snippet actions()}
    <Button onclick={() => (confirming = false)}>Cancel</Button>
    <Button variant="danger" onclick={revert}>Revert</Button>
  {/snippet}
</Dialog>

<style>
  .body { padding: 0 var(--s-7) var(--s-7); display: grid; gap: var(--s-6); align-content: start; }
  .window { color: var(--muted); font-size: var(--fs-sm); font-variant-numeric: tabular-nums; }
  .finding { display: flex; align-items: center; gap: var(--s-6); font-size: var(--fs-lg); }
  .finding p { margin: 0; }
  .wrap { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--s-7); align-items: start; }
  .groups { display: grid; gap: var(--s-7); min-width: 0; }
  h2 { display: flex; align-items: center; gap: var(--s-4); margin: 0 0 var(--s-3); font-size: var(--fs-md); font-weight: 600; }
  h2 span { color: var(--muted); font-weight: 500; }
  h2 .act { margin-left: auto; display: flex; flex: none; gap: var(--s-3); }
  h2 .lbl, h2 .sub { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  h2 .lbl { color: var(--ink); font-weight: 600; flex: none; max-width: 100%; }
  ul { margin: 0; padding: 0; list-style: none; }
  li a { display: grid; grid-template-columns: 16px 72px minmax(0, 1fr) auto; align-items: center; gap: var(--s-4); min-height: var(--row-h); padding: 0 var(--s-4); border-bottom: 1px solid var(--border); color: inherit; text-decoration: none; }
  li a:hover { background: var(--active); }
  .glyph { display: inline-flex; }
  .key { color: var(--muted); font-variant-numeric: tabular-nums; }
  .title { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 500; }
  .title.gone { color: var(--muted); text-decoration: line-through; }
  .pill { padding: 0 var(--s-3); border-radius: var(--r-round); background: var(--raised); color: var(--muted); font-size: var(--fs-sm); white-space: nowrap; }
  .more { margin-top: var(--s-2); padding: 0; border: 0; background: none; color: var(--accent); font: inherit; cursor: pointer; }
  .receipt { padding: var(--s-4) var(--s-5); border-radius: var(--r-ctl); background: var(--raised); line-height: 1.45; }
  .receipt p { margin: 0; }
  .receipt .steps { margin-top: var(--s-2); color: var(--muted); font-size: var(--fs-sm); }
  aside { display: grid; gap: var(--s-5); }
  .card { margin: 0; padding: var(--s-5); border-radius: var(--r-ctl); background: var(--raised); }
  .kv { display: grid; grid-template-columns: 1fr 1fr; row-gap: var(--s-5); }
  dt, h3 { margin: 0; color: var(--muted); font-size: var(--fs-sm); font-weight: 600; }
  dd { margin: 0; font-size: var(--fs-title); font-weight: 600; font-variant-numeric: tabular-nums; }
  .strip { display: flex; align-items: flex-end; gap: 2px; height: 56px; margin-top: var(--s-4); border-bottom: 1px solid var(--border); }
  .strip i { flex: 1; min-height: 0; border-radius: 2px 2px 0 0; background: var(--c-purple); }
  .ticks { display: flex; justify-content: space-between; margin-top: var(--s-2); color: var(--muted); font-size: var(--fs-xs); }
  .note { margin: 0; color: var(--muted); font-size: var(--fs-sm); line-height: 1.45; }
  .error { margin: 0; color: var(--signal); }
</style>
