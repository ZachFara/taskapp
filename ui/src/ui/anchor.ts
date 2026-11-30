// The Mac app's WebKit applies CSS zoom the legacy way: rects of elements inside the zoomed app come back in unzoomed
// px. bits-ui portals menus outside that zoom, so they opened at 1/zoom of their trigger, often over it, and the
// release of the opening click then picked an item and closed the menu. This anchor reports the trigger in viewport px.
let legacy: boolean | undefined;

function legacyZoom(): boolean {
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

/** A floating-ui anchor for the element `el` returns, for a bits-ui Content's `customAnchor`. */
export function zoomAnchor(el: () => HTMLElement | null | undefined) {
  return {
    get contextElement() {
      return el() ?? undefined;
    },
    getBoundingClientRect() {
      const r = el()?.getBoundingClientRect() ?? new DOMRect();
      const z = legacyZoom() ? Number(getComputedStyle(document.documentElement).getPropertyValue('--ui-zoom')) || 1 : 1;
      return new DOMRect(r.x * z, r.y * z, r.width * z, r.height * z);
    },
  };
}
