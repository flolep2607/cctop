// What the page does inside the framed terminal (rmux's app, under /term/),
// which is same-origin and vendored unmodified: its patches live out here.

/**
 * The frame's own window, while there is one this page may touch.
 *
 * A frame between two documents has no `documentElement` yet, and one whose
 * load failed holds the browser's error page, where any touch of the window
 * throws. Either way a `load` follows once there is something to attach to.
 */
export const frameWindow = (frame: HTMLIFrameElement | null) => {
  const doc = frame?.contentDocument;
  return doc?.documentElement ? (doc.defaultView as (Window & typeof globalThis) | null) : null;
};

/** rmux's own word on its socket: "true", "false", or nothing before it loads. */
const connected = (doc: Document | null | undefined) =>
  doc?.querySelector<HTMLElement>(".share-app")?.dataset.connected;

/**
 * Whether the frame says its link would not connect.
 *
 * rmux writes its notice into the terminal itself, among the agent's own
 * output, so the words alone prove nothing: a failed curl prints the same
 * "connection refused". They count only while rmux says it is not connected.
 */
export const linkBroken = (doc: Document | null | undefined) =>
  connected(doc) === "false" && /connection refused|lost connection|could not connect|handshake/i.test(doc?.body?.innerText ?? "");

// How many fresh links in a row a frame asks for before it lets the notice
// stand: a share that will not connect when fresh is not fixed by a third.
const FRESH_LINKS = 2;

/**
 * How many fresh links in a row the frame has asked for, once it has looked at
 * `doc`: more than `asked` when it should ask for another now, and none again
 * once a link has connected.
 */
export const freshLinks = (doc: Document | null | undefined, asked: number) =>
  connected(doc) === "true" ? 0 : asked < FRESH_LINKS && linkBroken(doc) ? asked + 1 : asked;

// How far a finger moves before it is a swipe rather than a tap — rmux's own
// threshold — and how much of a swipe makes one wheel event, about a row.
const SLOP_PX = 8;
const STEP_PX = 16;

/**
 * Make a swipe scroll the terminal, whatever the agent has on screen.
 *
 * rmux scrolls by touch only its own scrollback, so a full-screen agent, which
 * keeps its own, never hears a swipe; its wheel path serves both. So a
 * vertical drag becomes wheel events there. Three things have to give way:
 * the browser's own panning, which would cancel the drag; rmux's touch
 * handler, which would scroll a second time; and rmux's phone layout, which
 * makes a full-screen agent's pty taller than the frame and spends the wheel
 * on panning it. That layout asks `matchMedia` for a coarse pointer, so that
 * question is answered no.
 *
 * Once per document: a new link in the same frame changes only the fragment.
 */
export function swipeToWheel(win: Window & typeof globalThis) {
  const root = win.document.documentElement;
  if (root.dataset.cctopSwipe) return;
  root.dataset.cctopSwipe = "on";
  const matchMedia = win.matchMedia.bind(win);
  win.matchMedia = (query) => matchMedia(/pointer:\s*coarse/.test(query) ? "not all" : query);
  const style = win.document.createElement("style");
  // A touch belongs to the element it began on, and xterm.js redraws a row by
  // replacing its elements: a swipe begun on a letter would go silent at the
  // first line it scrolled. With the rows out of the way it begins on the
  // screen behind them, which stays.
  style.textContent = `@media (pointer: coarse) {
    .share-terminal-shell, .share-terminal-shell * { touch-action: none }
    .share-terminal-shell .xterm-rows { pointer-events: none }
  }`;
  // Not in the head, which a document still being read may not have yet.
  root.append(style);

  let drag: { id: number; y: number; moving: boolean } | null = null;
  win.addEventListener("pointerdown", (e) => {
    const on = e.target as Element;
    drag =
      e.pointerType === "touch" && e.isPrimary && on.closest(".share-terminal") && !on.closest(".share-pane-scrollbar")
        ? { id: e.pointerId, y: e.clientY, moving: false }
        : null;
  }, true);
  win.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const by = drag.y - e.clientY;
    if (!drag.moving) {
      // rmux has taken this finger to move the divider between two panes.
      if (win.document.querySelector("[data-resizing]")) drag = null;
      if (!drag || Math.abs(by) < SLOP_PX) return;
      drag.moving = true;
    }
    e.stopImmediatePropagation();
    if (Math.abs(by) < STEP_PX) return;
    drag.y = e.clientY;
    win.document.querySelector(".xterm-screen")?.dispatchEvent(
      new win.WheelEvent("wheel", { deltaY: by, clientX: e.clientX, clientY: e.clientY, bubbles: true, cancelable: true }),
    );
  }, true);
  win.addEventListener("pointercancel", () => (drag = null), true);
  win.addEventListener("pointerup", (e) => {
    const swiped = drag?.moving && drag.id === e.pointerId;
    drag = null;
    if (!swiped) return;
    // rmux saw the finger land and never saw it move, so lifting it would read
    // as a tap: another pane selected, or another window. A cancel instead
    // has it forget the touch.
    e.stopImmediatePropagation();
    e.target?.dispatchEvent(new win.PointerEvent("pointercancel", { pointerId: e.pointerId, pointerType: e.pointerType, bubbles: true }));
  }, true);
}
