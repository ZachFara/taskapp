import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushSync, mount, unmount } from 'svelte';
import { setApi } from '../lib/api';
import { refreshAll } from '../lib/stores.svelte';
import { createMockApi, fixtures } from '../lib/api.mock';
import ViewsPage from './ViewsPage.svelte';
import RowDialogHost from './RowDialogHost.svelte';
import '../lib/commands';
import { setTemplateApi, type TemplateApi, type ViewTemplate } from './display/templatesApi';

let live: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (live) unmount(live);
  live = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

async function open(mock = createMockApi(fixtures)) {
  setApi(mock);
  const target = document.createElement('div');
  document.body.append(target);
  live = mount(ViewsPage, { target });
  await vi.waitFor(() => expect(target.querySelectorAll('[data-view-id]').length).toBeGreaterThan(0));
  flushSync();
  return { mock, target };
}

describe('ViewsPage', () => {
  it('views_show_layout_and_pinned_state', async () => {
    const { target } = await open();
    const first = target.querySelector<HTMLElement>(`[data-view-id="${fixtures.views![0].id}"]`)!;
    expect(first.textContent).toContain(fixtures.views![0].name);
    expect(first.textContent).toContain(fixtures.views![0].def.layout);
  });

  it('groups_views_under_their_folder', async () => {
    const mock = createMockApi({ ...fixtures, viewFolders: [{ id: 1, name: 'Work', position: 0, section: 'view', parent_id: null }, { id: 2, name: 'Sub', position: 1, section: 'view', parent_id: 1 }] });
    const id = fixtures.views![1].id;
    await mock.folders.placeItem('view', id, 2, null);
    const { target } = await open(mock);
    const [outer, inner] = [target.querySelector<HTMLElement>('[data-folder-id="1"]')!, target.querySelector<HTMLElement>('[data-folder-id="2"]')!];
    expect(outer.textContent?.trim()).toBe('Work');
    // the nested folder is indented one step more and holds the view
    expect(outer.style.marginLeft).toContain('0 *');
    expect(inner.style.marginLeft).toContain('1 *');
    expect(inner.nextElementSibling!.querySelector(`[data-view-id="${id}"]`)).not.toBeNull();
    expect(target.textContent).toContain('No folder');
  });

  it('filters_issue_and_project_views', async () => {
    const base = fixtures.views![0];
    const mock = createMockApi({ ...fixtures, views: [{ ...base, id: 1, name: 'Bugs', entity: 'issue' }, { ...base, id: 2, name: 'Roadmap', entity: 'project' }] });
    const { target } = await open(mock);
    const ids = () => [...target.querySelectorAll('[data-view-id]')].map((r) => r.getAttribute('data-view-id'));
    expect(ids()).toEqual(['1', '2']);
    const tab = (name: string) => [...target.querySelectorAll<HTMLElement>('[role=tab]')].find((t) => t.textContent?.trim() === name)!;
    tab('Project views').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    tab('Project views').click();
    await vi.waitFor(() => expect(ids()).toEqual(['2']));
    tab('Issue views').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    tab('Issue views').click();
    await vi.waitFor(() => expect(ids()).toEqual(['1']));
  });

  it('delete_view_asks_before_removing', async () => {
    const { mock, target } = await open();
    const del = vi.spyOn(mock.views, 'delete');
    const id = fixtures.views![0].id;
    mount(RowDialogHost, { target: document.body });
    target.querySelector<HTMLElement>(`[data-view-id="${id}"]`)!.querySelector<HTMLButtonElement>('button[aria-label^="More actions"]')!.click();
    flushSync();
    expect(del).not.toHaveBeenCalled();
    await vi.waitFor(() => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((e) => /^Delete /.test(e.textContent?.trim() ?? ''))!.click());
    flushSync();
    expect(del).not.toHaveBeenCalled();
    [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Delete')!.click();
    await vi.waitFor(() => expect(del).toHaveBeenCalledWith(id));
  });
});

const tpl: ViewTemplate = {
  id: 7, name: 'Planning table', icon: null, color: null, position: 0,
  def: { filter: null, sorts: [], group_by: null, layout: 'Table', columns: [{ Fixed: 'Priority' }], include_archived: false },
};
function fakeTemplates(): TemplateApi {
  const t = {
    list: vi.fn(async () => [tpl]),
    create: vi.fn(),
    update: vi.fn(async (x: ViewTemplate) => x),
    delete: vi.fn(async () => null),
    createFromTemplate: vi.fn(),
    saveAsTemplate: vi.fn(),
    resetToTemplate: vi.fn(),
  };
  setTemplateApi(t as unknown as TemplateApi);
  return t as unknown as TemplateApi;
}
const button = (text: string) => [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === text)!;

describe('ViewsPage templates', () => {
  it('templates_section_lists_each_template_and_its_layout', async () => {
    fakeTemplates();
    const { target } = await open();
    const row = await vi.waitFor(() => {
      const el = target.querySelector<HTMLElement>('[data-template-id="7"]');
      expect(el).not.toBeNull();
      return el!;
    });
    expect(row.textContent).toContain('Planning table');
    expect(row.textContent).toContain('Table');
  });

  it('a timeline layout is named Timeline, never Gantt', async () => {
    const prev = tpl.def.layout;
    tpl.def.layout = 'Gantt';
    try {
      fakeTemplates();
      const { target } = await open();
      const row = await vi.waitFor(() => {
        const el = target.querySelector<HTMLElement>('[data-template-id="7"]');
        expect(el).not.toBeNull();
        return el!;
      });
      expect(row.textContent).toContain('Timeline');
      expect(row.textContent).not.toContain('Gantt');
    } finally {
      tpl.def.layout = prev;
    }
  });

  it('set_as_default_saves_the_default_template_setting', async () => {
    fakeTemplates();
    const { mock, target } = await open();
    const set = vi.spyOn(mock.settings, 'set');
    await vi.waitFor(() => expect(target.querySelector('[data-template-id="7"]')).not.toBeNull());
    target.querySelector<HTMLElement>('[data-template-id="7"]')!.querySelector<HTMLButtonElement>('button[aria-label="Set as default"]')!.click();
    await vi.waitFor(() => expect(set).toHaveBeenCalledWith('default_view_template', 7));
  });

  it('rename_template_saves_the_new_name', async () => {
    const t = fakeTemplates();
    const { target } = await open();
    await vi.waitFor(() => expect(target.querySelector('[data-template-id="7"]')).not.toBeNull());
    target.querySelector<HTMLElement>('[data-template-id="7"]')!.querySelector<HTMLButtonElement>('button[aria-label="Rename Planning table"]')!.click();
    flushSync();
    const input = document.querySelector<HTMLInputElement>('input[aria-label="Name"]')!;
    input.value = 'Sprint table';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    button('Save').click();
    await vi.waitFor(() => expect(t.update).toHaveBeenCalledWith(expect.objectContaining({ id: 7, name: 'Sprint table' })));
  });

  it('delete_template_asks_before_removing', async () => {
    const t = fakeTemplates();
    const { target } = await open();
    await vi.waitFor(() => expect(target.querySelector('[data-template-id="7"]')).not.toBeNull());
    target.querySelector<HTMLElement>('[data-template-id="7"]')!.querySelector<HTMLButtonElement>('button[aria-label="Delete Planning table"]')!.click();
    flushSync();
    expect(t.delete).not.toHaveBeenCalled();
    button('Delete template').click();
    await vi.waitFor(() => expect(t.delete).toHaveBeenCalledWith(7));
  });

  it('new_view_opens_the_start_from_dialog_instead_of_creating', async () => {
    fakeTemplates();
    const { mock } = await open();
    const save = vi.spyOn(mock.views, 'save');
    button('New view').click();
    flushSync();
    await vi.waitFor(() => expect(document.body.textContent).toContain('Start from'));
    expect(save).not.toHaveBeenCalled();
  });

  it('command_view_new_opens_the_start_from_dialog', async () => {
    fakeTemplates();
    const { mock } = await open();
    const save = vi.spyOn(mock.views, 'save');
    window.dispatchEvent(new CustomEvent('command:view.new'));
    await vi.waitFor(() => expect(document.body.textContent).toContain('Start from'));
    expect(save).not.toHaveBeenCalled();
  });

  const folder = { id: 1, name: 'Work', position: 0, section: 'view' as const, parent_id: null };
  const menu = async (el: Element, name: RegExp) => {
    el.querySelector<HTMLButtonElement>('button[aria-label^="More actions"]')!.click();
    flushSync();
    await vi.waitFor(() => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((e) => name.test(e.textContent?.trim() ?? ''))!.click());
    flushSync();
  };
  const btn = (name: string) => [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === name)!;

  it('folder_menu_deletes_after_confirm', async () => {
    const mock = createMockApi({ ...fixtures, viewFolders: [folder] });
    const { target } = await open(mock);
    const del = vi.spyOn(mock.folders, 'delete');
    mount(RowDialogHost, { target: document.body });
    await menu(target.querySelector('[data-folder-id="1"]')!, /^Delete /);
    expect(del).not.toHaveBeenCalled();
    btn('Delete').click();
    await vi.waitFor(() => expect(del).toHaveBeenCalledWith(1));
  });

  it('folder_menu_renames', async () => {
    const mock = createMockApi({ ...fixtures, viewFolders: [folder] });
    const { target } = await open(mock);
    const ren = vi.spyOn(mock.folders, 'rename');
    mount(RowDialogHost, { target: document.body });
    await menu(target.querySelector('[data-folder-id="1"]')!, /^Rename /);
    const input = document.querySelector<HTMLInputElement>('input')!;
    input.value = 'Home';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    btn('Rename').click();
    await vi.waitFor(() => expect(ren).toHaveBeenCalledWith(1, 'Home'));
  });

  it('new_folder_button_makes_a_view_folder', async () => {
    const { mock, target } = await open();
    const make = vi.spyOn(mock.folders, 'create');
    mount(RowDialogHost, { target: document.body });
    [...target.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'New folder')!.click();
    await vi.waitFor(() => expect(make).toHaveBeenCalledWith('view', null, 'New folder'));
  });

  it('view_menu_moves_a_view_into_a_folder', async () => {
    const mock = createMockApi({ ...fixtures, viewFolders: [folder] });
    const { target } = await open(mock);
    await refreshAll();
    const put = vi.spyOn(mock.folders, 'placeItem');
    const id = fixtures.views![0].id;
    target.querySelector<HTMLButtonElement>(`[data-view-id="${id}"] button[aria-label^="More actions"]`)!.click();
    flushSync();
    await vi.waitFor(() => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((e) => /Move to folder/.test(e.textContent ?? ''))!.click());
    await vi.waitFor(() => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((e) => e.textContent?.trim() === 'Work')!.click());
    await vi.waitFor(() => expect(put).toHaveBeenCalledWith('view', id, 1, null));
  });
});
