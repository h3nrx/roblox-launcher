/** Feeds the cursor position to the `.spot` element under it as --mx / --my, for the hover glow. */
export function installSpotlight() {
  let frame = 0;
  let last: PointerEvent | null = null;
  window.addEventListener(
    "pointermove",
    (e) => {
      last = e;
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        const el = (last?.target as Element | null)?.closest?.<HTMLElement>(".spot");
        if (!el || !last) return;
        const r = el.getBoundingClientRect();
        el.style.setProperty("--mx", `${last.clientX - r.left}px`);
        el.style.setProperty("--my", `${last.clientY - r.top}px`);
      });
    },
    { passive: true },
  );
}
