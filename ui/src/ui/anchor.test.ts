import { afterEach, describe, expect, it, vi } from 'vitest';

// Each case loads a fresh module, since the zoom behaviour of the engine is measured once.
const load = async () => {
  vi.resetModules();
  return (await import('./anchor')).zoomAnchor;
};

// Make the engine look legacy (rects inside a zoomed element stay in unzoomed px) or standard (they scale).
function engine(legacy: boolean) {
  const real = HTMLElement.prototype.getBoundingClientRect;
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.style.width === '10px') return new DOMRect(0, 0, legacy ? 10 : 20, 0);
    if (this.id === 'trigger') return new DOMRect(100, 200, 50, 20);
    return real.call(this);
  });
}

describe('zoomAnchor', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    document.documentElement.style.removeProperty('--ui-zoom');
    document.body.innerHTML = '';
  });

  const trigger = () => {
    const el = document.createElement('button');
    el.id = 'trigger';
    document.body.append(el);
    return el;
  };

  it('scales the trigger rect by the interface zoom in legacy WebKit', async () => {
    engine(true);
    document.documentElement.style.setProperty('--ui-zoom', '1.25');
    const el = trigger();
    const r = (await load())(() => el).getBoundingClientRect();
    expect([r.x, r.y, r.width, r.height]).toEqual([125, 250, 62.5, 25]);
  });

  it('leaves the rect alone where zoom already scales rects', async () => {
    engine(false);
    document.documentElement.style.setProperty('--ui-zoom', '1.25');
    const el = trigger();
    const r = (await load())(() => el).getBoundingClientRect();
    expect([r.x, r.y, r.width, r.height]).toEqual([100, 200, 50, 20]);
  });

  it('keeps the trigger as the context element so scrolling still moves the menu', async () => {
    engine(true);
    const el = trigger();
    expect((await load())(() => el).contextElement).toBe(el);
  });
});
