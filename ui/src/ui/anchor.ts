// The Mac app's WebKit applies CSS zoom the legacy way: rects of elements inside the zoomed app come back in unzoomed
// px. bits-ui portals menus outside that zoom, so they opened at 1/zoom of their trigger, often over it, and the
// release of the opening click then picked an item and closed the menu. This anchor reports the trigger in viewport px.
import { legacyZoom, uiZoom } from '../lib/zoom';

/** A floating-ui anchor for the element `el` returns, for a bits-ui Content's `customAnchor`. */
export function zoomAnchor(el: () => HTMLElement | null | undefined) {
  return {
    get contextElement() {
      return el() ?? undefined;
    },
    getBoundingClientRect() {
      const r = el()?.getBoundingClientRect() ?? new DOMRect();
      const z = legacyZoom() ? uiZoom() : 1;
      return new DOMRect(r.x * z, r.y * z, r.width * z, r.height * z);
    },
  };
}

/** The pointer's x inside `el` in the element's own CSS px, at any interface zoom (rects and pointer coordinates
 *  disagree under legacy zoom, so the rect goes through the anchor first). */
export function localX(e: PointerEvent, el: Element): number {
  const z = Number(getComputedStyle(document.documentElement).getPropertyValue('--ui-zoom')) || 1;
  return (e.clientX - zoomAnchor(() => el as HTMLElement).getBoundingClientRect().x) / z;
}
