<script lang="ts">
  import { api } from '../../lib/api';
  import type { Issue } from '../../lib/bindings';
  import Button from '../../ui/Button.svelte';
  import Collapse from '../../ui/Collapse.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Pill from '../../ui/Pill.svelte';
  import StatusGlyph from '../../ui/StatusGlyph.svelte';
  import Tabs from '../../ui/Tabs.svelte';
  import { emptyCtx, loadCtx } from '../display/types';
  import { timeline, WHO, type Line } from './activity';
  import CommentBox from './CommentBox.svelte';
  import { dateTime, when } from './format';
  import { images, openLinks, renderMarkdown } from './markdown';
  import SectionHeading from './SectionHeading.svelte';

  let { issue, act, rev }: { issue: Issue; act: (p: Promise<unknown>) => void; rev: number } = $props();
  type Read = Parameters<typeof timeline>;
  let read = $state<{ changes: Read[0]; comments: Read[1]; sources: Read[2]; keys: Read[4] } | null>(null);
  let ctx = $state(emptyCtx);
  let collapsed = $state(false);
  let who = $state('all');
  let older = $state(false);
  const NEWEST = 10;

  $effect(() => void loadCtx().then((c) => (ctx = c)));
  let latest = 0;
  $effect(() => {
    rev;
    const id = issue.id;
    const mine = ++latest;
    void (async () => {
      const [changes, comments] = await Promise.all([api.history.listFor('issue', String(id)), api.comments.list(id)]);
      // shortcut: one history read per comment for its author; add the source to Comment if issues gather hundreds.
      const sources = new Map(await Promise.all(comments.map(async (m) => [m.id, (await api.history.listFor('comment', String(m.id)))[0] ?? { source: 'Ui' as const, agent: null }] as const)));
      const others = new Set<number>();
      for (const c of changes) {
        for (const v of [c.old_value, c.new_value] as unknown[]) {
          if (c.field === 'parent_id' && typeof v === 'number') others.add(v);
          if (c.field === 'relation' && v && typeof v === 'object') for (const x of [(v as { from: number }).from, (v as { to: number }).to]) if (x !== id) others.add(x);
        }
      }
      const keys = new Map(await Promise.all([...others].map(async (o) => [o, await api.issues.get(o).then((i) => i.key, () => `#${o}`)] as const)));
      // A slower, older read must not overwrite a newer one.
      if (mine === latest) read = { changes, comments, sources, keys };
    })();
  });
  // Derived from ctx too, so the names fill in whichever of the reads finishes last.
  const lines = $derived<Line[]>(read ? timeline(read.changes, read.comments, read.sources, ctx, read.keys) : []);
  const shown = $derived(lines.filter((l) => who === 'all' || l.who === who));
</script>

<section aria-label="Activity">
  <SectionHeading name="Activity" count={lines.length} {collapsed} ontoggle={() => (collapsed = !collapsed)} />
  <Collapse open={!collapsed}>
    <div class="who"><Tabs segmented label="Show activity by" bind:value={who} tabs={[{ id: 'all', label: 'All' }, { id: 'you', label: 'You' }, { id: 'ai', label: 'AI' }]} /></div>
    <ol>
      {#each older ? shown : shown.slice(0, NEWEST) as l (l.key)}
        <li data-who={l.who}>
          <span class="avatar" aria-hidden="true">{#if l.who === 'ai'}AI{:else}<Icon name={l.who === 'you' ? 'user' : l.who === 'imported' ? 'download' : 'cairn'} size={12} />{/if}</span>
          <p class="what">
            <b>{l.name ?? WHO[l.who]}</b>
            {#each l.parts as p, i (i)}{#if typeof p === 'string'}{p}{:else if 'status' in p}<span class="chip"><StatusGlyph category={p.status.category} icon={p.status.icon} color={p.status.color} size={12} />{p.status.name}</span>{:else}<Pill color={p.label.color}>{p.label.name}</Pill>{/if}{/each}
          </p>
          <time datetime={l.at} title={dateTime(l.at, ctx.tz, { seconds: true })}>{when(l.at, ctx.tz)}</time>
          {#if l.comment}<div class="md" use:openLinks use:images={l.comment.body}>{@html renderMarkdown(l.comment.body)}</div>{/if}
        </li>
      {:else}
        <li class="none">{who === 'all' ? `No activity yet. Created ${when(issue.created_at, ctx.tz)}.` : `Nothing by ${WHO[who as 'you' | 'ai']} yet.`}</li>
      {/each}
    </ol>
    {#if !older && shown.length > NEWEST}<Button variant="quiet" onclick={() => (older = true)}>Show older ({shown.length - NEWEST})</Button>{/if}
    <CommentBox {issue} {act} />
  </Collapse>
</section>

<style>
  .who { display: flex; justify-content: flex-end; padding-top: var(--s-3); }
  ol { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: var(--s-7) 1fr auto; column-gap: var(--s-4); align-items: baseline; padding: var(--s-4) 0; border-bottom: 1px solid var(--border); }
  .avatar { align-self: start; display: inline-grid; place-items: center; width: var(--s-7); height: var(--s-7); border-radius: var(--r-round); background: var(--control); color: var(--muted); font-size: var(--fs-xs); font-weight: 700; }
  li[data-who='ai'] .avatar { background: color-mix(in srgb, var(--c-purple) 30%, var(--sheet)); color: var(--ink); }
  .what { margin: 0; }
  .chip { display: inline-flex; align-items: center; gap: var(--s-1); font-weight: 600; vertical-align: -0.15em; }
  time { color: var(--muted); font-size: var(--fs-sm); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .md { grid-column: 2 / -1; margin-top: var(--s-2); padding: var(--s-3) var(--s-4); background: var(--raised); border-radius: var(--r-sm); }
  .md :global(p) { margin: var(--s-2) 0; }
  .md :global(img) { max-width: 100%; border-radius: var(--r-sm); cursor: zoom-in; }
  .none { display: block; color: var(--muted); }
</style>
