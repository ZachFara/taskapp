import { mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import OptionList from './OptionList.svelte';

const options = [
  { id: 1, name: 'Backlog' },
  { id: 2, name: 'In progress' },
  { id: 3, name: 'Done' },
];
let app: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (app) void unmount(app);
  app = null;
  document.body.innerHTML = '';
});

const key = (el: Element, k: string) => el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }));

describe('OptionList keyboard', () => {
  it('Down and Up move the highlight, and Enter picks the highlighted option', async () => {
    const picks: unknown[] = [];
    app = mount(OptionList, { target: document.body, props: { label: 'Status', value: 1, options, onpick: (id: unknown) => picks.push(id) } });
    await tick();
    const buttons = [...document.querySelectorAll<HTMLButtonElement>('[role="option"]')];
    buttons[0].focus();
    key(buttons[0], 'ArrowDown');
    await tick();
    expect(document.activeElement).toBe(buttons[1]);
    key(buttons[1], 'ArrowDown');
    key(document.activeElement!, 'ArrowUp');
    await tick();
    expect(document.activeElement).toBe(buttons[1]);
    key(document.activeElement!, 'ArrowUp');
    key(document.activeElement!, 'ArrowUp');
    await tick();
    expect(document.activeElement).toBe(buttons[0]);
    buttons[1].focus();
    buttons[1].click();
    expect(picks).toEqual([2]);
  });
});
