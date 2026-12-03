// Pointer events report viewport px; the app root is zoomed by --ui-zoom, so layout px are those divided by the zoom.
export const uiZoom = () => Number(getComputedStyle(document.documentElement).getPropertyValue('--ui-zoom')) || 1;

// The Mac app's WebKit applies CSS zoom the legacy way: rects of elements inside the zoomed app come back in unzoomed px.
let legacy: boolean | undefined;

export function legacyZoom(): boolean {
  if (legacy === undefined) {
    const outer = document.createElement('div');
    outer.style.cssText = 'zoom: 2; position: fixed; visibility: hidden';
    const inner = document.createElement('div');
    inner.style.width = '10px';
    outer.append(inner);
    document.body.append(outer);
    legacy = inner.getBoundingClientRect().width === 10;
    outer.remove();
  }
  return legacy;
}

/** A pointer distance in layout px. */
export const cssDelta = (d: number) => d / uiZoom();

/** A pointer coordinate in the same px as getBoundingClientRect (legacy WebKit returns those unzoomed). */
export const cssPoint = (v: number) => (legacyZoom() ? v / uiZoom() : v);
