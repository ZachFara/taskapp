// Browser-style tabs in the one window: each tab is a route, one page is mounted at a time (the active tab's).
// Per device, kept in this browser like the other pane choices. Functions that change the shown page return the route
// to go to; the caller navigates, so this module stays free of the router.
import { firstPageOn, routeOn } from './features.svelte';

const KEY = 'cairn.tabs';
type Tabs = { routes: string[]; active: number };

function read(): Tabs {
  try {
    const t = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Tabs | null;
    const ok =
      Array.isArray(t?.routes) && t.routes.length > 0 && t.routes.every((r) => typeof r === 'string' && r.startsWith('/') && !r.startsWith('//')) &&
      Number.isInteger(t.active) && t.active >= 0 && t.active < t.routes.length;
    if (ok) return { routes: t.routes, active: t.active };
  } catch {
    /* unreadable: start over with one tab */
  }
  return { routes: [location.pathname], active: 0 };
}

export const tabs = $state<Tabs>(read());

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(tabs));
  } catch {
    /* private window: the tabs still work, they just are not remembered */
  }
}

/** The active tab shows whatever page the app moved to. */
export function follow(route: string) {
  if (tabs.routes[tabs.active] === route) return;
  tabs.routes[tabs.active] = route;
  save();
}

/** A new tab after the others, left in the background; returns its index. */
export function openTab(route: string) {
  tabs.routes.push(route);
  save();
  return tabs.routes.length - 1;
}

export function switchTab(i: number) {
  if (i < 0 || i >= tabs.routes.length) return null;
  tabs.active = i;
  save();
  return tabs.routes[i];
}

export const cycleTab = (step: 1 | -1) => switchTab((tabs.active + step + tabs.routes.length) % tabs.routes.length);

/** ⌘1 to ⌘8 pick that tab; ⌘9 the last one, as in a browser. */
export const jumpTab = (n: number) => switchTab(n === 9 ? tabs.routes.length - 1 : n - 1);

/** Closes a tab (the active one by default); the last tab never closes. Returns the route to show, or null to stay. */
export function closeTab(i = tabs.active) {
  if (tabs.routes.length < 2 || i < 0 || i >= tabs.routes.length) return null;
  tabs.routes.splice(i, 1);
  const was = tabs.active;
  if (i < was) tabs.active = was - 1;
  else if (i === was) tabs.active = Math.min(i, tabs.routes.length - 1);
  save();
  return i === was ? tabs.routes[tabs.active] : null;
}

const LAUNCH = 'cairn.launchPage';
const isPage = (r: unknown): r is string => typeof r === 'string' && r.startsWith('/') && !r.startsWith('//') && r !== '/';

/** The page the window opens on (Settings, General): Today unless another was chosen on this device; a page switched off gives way to the first one on. */
export function launchRoute() {
  try {
    const r = localStorage.getItem(LAUNCH);
    if (isPage(r) && routeOn(r)) return r;
  } catch {
    /* unreadable: Today */
  }
  return firstPageOn();
}

export function setLaunchRoute(route: string) {
  try {
    localStorage.setItem(LAUNCH, route);
  } catch {
    /* private window: the choice is not remembered */
  }
}

/** '/' has no page of its own: it stands for the launch page. */
export const home = (route: string) => (route === '/' ? launchRoute() : route);

/** With several tabs the app reopens on the one last shown; with one it opens where the window does, as before tabs. */
export const startRoute = (current: string) => home(tabs.routes.length > 1 ? tabs.routes[tabs.active] : current);

/**
 * ⌘-click (ctrl-click) on an app link, or a middle click on a link or an issue row, opens it in a background tab.
 * ⌘-click on a row is left alone: it selects rows. Listen in the capture phase so the link's own navigation never runs.
 */
export function openInTab(e: MouseEvent) {
  const middle = e.type === 'auxclick' && e.button === 1;
  if (!middle && !(e.type === 'click' && (e.metaKey || e.ctrlKey))) return;
  const el = e.target instanceof Element ? e.target : null;
  const href = el?.closest('a[href^="/"]')?.getAttribute('href');
  const key = middle ? el?.closest<HTMLElement>('[data-key]')?.dataset.key : undefined;
  const route = href ?? (key ? `/issue/${encodeURIComponent(key)}` : null);
  if (!route) return;
  e.preventDefault();
  e.stopPropagation();
  openTab(route);
}
