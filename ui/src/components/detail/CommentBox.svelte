<script lang="ts">
  import { api } from '../../lib/api';
  import type { Issue } from '../../lib/bindings';
  import Button from '../../ui/Button.svelte';
  import TextArea from '../../ui/TextArea.svelte';

  let { issue, act }: { issue: Issue; act: (p: Promise<unknown>) => void } = $props();
  let draft = $state('');
  let sending = $state(false);
  let box = $state<HTMLElement>();

  // The draft stays until the save succeeds, so a failed save loses nothing; text typed meanwhile stays too.
  function send() {
    const body = draft;
    if (!body.trim() || sending) return;
    sending = true;
    act(api.comments.addComment(issue.id, body).then(() => { if (draft === body) draft = ''; }).finally(() => (sending = false)));
  }
  const keys = (e: KeyboardEvent) => {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && box?.contains(e.target as Node)) { e.preventDefault(); send(); }
  };
  // The command menu focuses the same control the section's button does.
  $effect(() => {
    const go = () => queueMicrotask(() => box?.querySelector<HTMLElement>('textarea')?.focus());
    addEventListener('command:issue.comment.focus', go);
    return () => removeEventListener('command:issue.comment.focus', go);
  });
</script>

<svelte:window onkeydown={keys} />
<div class="new" bind:this={box}>
  <TextArea label="New comment" images rows={2} placeholder="Leave a comment" bind:value={draft}>
    {#snippet actions()}
      <span class="hint">Markdown · ⌘↵ to send</span>
      <Button variant="primary" disabled={!draft.trim() || sending} title={draft.trim() ? undefined : 'Write a comment first'} onclick={send}>Comment</Button>
    {/snippet}
  </TextArea>
</div>

<style>
  .new { padding: var(--s-5) 0; }
  .hint { color: var(--muted); font-size: var(--fs-xs); }
</style>
