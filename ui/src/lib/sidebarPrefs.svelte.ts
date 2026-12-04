// Per-device sidebar choices, kept in this browser only.
const KEYS = { showProjects: 'sidebar.showProjects', showViews: 'sidebar.showViews' } as const;
const USE = 'sidebar.viewUse';
const read = (key: string) => {
  try {
    return localStorage.getItem(key) === '1';
  } catch {
    return false;
  }
};
const write = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* private window: the choice still works, it just is not remembered */
  }
};

/**
 * Whether the Projects and Views sections list everything in their folders (off: Projects shows the active and pinned
 * ones, Views the most used ones, each with a link to the full page).
 */
export const sidebarPrefs = $state({ showProjects: read(KEYS.showProjects), showViews: read(KEYS.showViews) });

export function toggleShowProjects() {
  sidebarPrefs.showProjects = !sidebarPrefs.showProjects;
  write(KEYS.showProjects, sidebarPrefs.showProjects ? '1' : '0');
}

export function toggleShowViews() {
  sidebarPrefs.showViews = !sidebarPrefs.showViews;
  write(KEYS.showViews, sidebarPrefs.showViews ? '1' : '0');
}

/** How often each saved view was opened on this device, by view id. */
const opens: Record<string, number> = (() => {
  try {
    const v = JSON.parse(localStorage.getItem(USE) ?? '{}');
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {};
  }
})();
export const viewUse = $state(opens);

export function noteViewOpen(id: number) {
  viewUse[id] = (Number(viewUse[id]) || 0) + 1;
  write(USE, JSON.stringify(viewUse));
}

/** The `n` most opened views, kept in their own order; views never opened fill up in that order too. */
export function mostUsed<T extends { id: number }>(views: T[], n = 6): T[] {
  const uses = (v: T) => Number(viewUse[v.id]) || 0;
  const top = new Set([...views].sort((a, b) => uses(b) - uses(a)).slice(0, n));
  return views.filter((v) => top.has(v));
}
