import { beforeEach, describe, expect, it } from 'vitest';
import { setApi } from './api';
import { waitingOnYou } from './dockBadge.svelte';

const issue = (id: number, label_ids: number[]) => ({ id, label_ids });
const decision = (mode: string) => ({ mode });

beforeEach(() =>
  setApi({
    inbox: { list: async () => [issue(1, []), issue(2, [7]), issue(3, [8])] },
    labels: { list: async () => [{ id: 7, name: 'For AI' }, { id: 8, name: 'Home' }] },
    decisions: { list: async () => [decision('blocking'), decision('assume')] },
    settings: { get: async () => null },
  } as never),
);

describe('dock badge count', () => {
  it('counts Inbox issues not for AI plus blocking decisions, nothing else', async () => {
    expect(await waitingOnYou()).toBe(3);
  });
});
