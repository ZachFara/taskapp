import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { setApi } from '../lib/api';
import { createMockApi } from '../lib/api.mock';
import { tabs } from '../lib/tabs.svelte';
import App from './App.svelte';

let app: ReturnType<typeof mount> | null = null;
const settle = async () => {
  for (let i = 0; i < 12; i++) await new Promise((r) => setTimeout(r, 0));
  flushSync();
};
const tabNames = () => [...document.querySelectorAll('[aria-label="Open tabs"] [role=tab]')].map((t) => t.textContent?.trim());
const press = (key: string, init: KeyboardEventInit) =>
  document.body.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init }));

beforeEach(async () => {
  tabs.routes = ['/views'];
  tabs.active = 0;
  setApi(createMockApi() as never);
  history.replaceState(null, '', '/views');
  app = mount(App, { target: document.body });
  await settle();
});
afterEach(() => {
  if (app) unmount(app);
  app = null;
  document.body.innerHTML = '';
  localStorage.clear();
});

describe('tabs in the window', () => {
  it('shows no tab bar with one tab', () => {
    expect(document.querySelector('[aria-label="Open tabs"]')).toBeNull();
  });

  it('⌘-click on a sidebar item opens it in a background tab', async () => {
    const link = document.querySelector<HTMLAnchorElement>('aside.sidebar a[href="/today"]')!;
    link.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, metaKey: true }));
    await settle();
    expect(location.pathname).toBe('/views');
    expect(tabNames()).toEqual(['Views', 'Today']);
    expect(document.querySelector('[aria-label="Open tabs"] [aria-selected=true]')?.textContent?.trim()).toBe('Views');
  });

  it('a middle click on an issue row opens the issue in a background tab', async () => {
    const row = document.createElement('div');
    row.dataset.key = 'ABC-1';
    document.querySelector('main')!.append(row);
    row.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }));
    await settle();
    expect(tabs.routes).toEqual(['/views', '/issue/ABC-1']);
    expect(location.pathname).toBe('/views');
  });

  it('⌘T, ⌘⇧] and ⌘W open, switch and close tabs; ⌘W on the last tab closes the window, not the tab', async () => {
    press('t', { metaKey: true });
    await settle();
    expect(tabs).toEqual({ routes: ['/views', '/views'], active: 1 });
    document.querySelector<HTMLAnchorElement>('aside.sidebar a[href="/today"]')!.click();
    await settle();
    expect(tabs.routes).toEqual(['/views', '/today']);
    press('}', { metaKey: true, shiftKey: true });
    await settle();
    expect(location.pathname).toBe('/views');
    press('w', { metaKey: true });
    await settle();
    expect(location.pathname).toBe('/today');
    expect(document.querySelector('[aria-label="Open tabs"]')).toBeNull();
    // With one tab ⌘W closes the window (a no-op outside the Mac app); the tab itself stays.
    press('w', { metaKey: true });
    await settle();
    expect(tabs.routes).toEqual(['/today']);
  });

  it('clicking a tab shows its page and its × closes it', async () => {
    press('t', { metaKey: true });
    await settle();
    document.querySelector<HTMLAnchorElement>('aside.sidebar a[href="/today"]')!.click();
    await settle();
    document.querySelectorAll<HTMLElement>('[aria-label="Open tabs"] [role=tab]')[0].click();
    await settle();
    expect(location.pathname).toBe('/views');
    document.querySelector<HTMLElement>('[aria-label="Close Today"]')!.click();
    await settle();
    expect(tabs.routes).toEqual(['/views']);
    expect(location.pathname).toBe('/views');
  });
});
