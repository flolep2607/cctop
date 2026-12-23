// Keys the framed terminal (rmux's xterm.js, under /term/) cannot spell on its
// own. `components/terminal.tsx` listens inside the frame and re-presses them.

type Press = { key: string; shiftKey: boolean; altKey: boolean; ctrlKey: boolean; metaKey: boolean; isComposing?: boolean };

/**
 * Shift+Enter, and nothing held with it.
 *
 * xterm.js sends Enter as a bare carriage return whatever Shift says, so in
 * the browser Shift+Enter submits an agent's prompt instead of breaking the
 * line. A terminal on the desktop sends Claude Code something distinct — the
 * kitty `CSI 13;2u`, which the TUI's own tabs send (`extended` in
 * crates/core/src/attach.rs) — but xterm.js has no kitty keyboard, so the
 * frame sends the other spelling every agent reads as a newline: `ESC CR`,
 * which is what xterm.js already sends for Alt+Enter. A press mid-composition
 * is the input method's to finish.
 */
export const isShiftEnter = (e: Press) =>
  e.key === "Enter" && e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey && !e.isComposing;

/**
 * A press built in the frame's own window, so xterm.js takes it as one of its
 * own.
 *
 * xterm.js reads `keyCode`, which the `KeyboardEvent` constructor cannot set
 * (it is a legacy field, always 0 on a synthetic event), so it is pinned on the
 * instance. Nothing in xterm.js asks whether an event is trusted.
 */
export function press(win: Window & typeof globalThis, key: string, keyCode: number, held: { altKey?: boolean; ctrlKey?: boolean } = {}): KeyboardEvent {
  const event = new win.KeyboardEvent("keydown", { key, ...held, bubbles: true, cancelable: true });
  for (const field of ["keyCode", "which"]) Object.defineProperty(event, field, { get: () => keyCode });
  return event;
}

/** The press that stands in for Shift+Enter. */
export const altEnter = (win: Window & typeof globalThis) => press(win, "Enter", 13, { altKey: true });

export type TouchKey = { label: string; name: string; key: string; keyCode: number; ctrlKey?: boolean };

/** The keys an agent's menus need and a phone's keyboard does not have. */
export const TOUCH_KEYS: TouchKey[] = [
  { label: "Esc", name: "Escape", key: "Escape", keyCode: 27 },
  { label: "Tab", name: "Tab", key: "Tab", keyCode: 9 },
  { label: "↑", name: "Up", key: "ArrowUp", keyCode: 38 },
  { label: "↓", name: "Down", key: "ArrowDown", keyCode: 40 },
  { label: "←", name: "Left", key: "ArrowLeft", keyCode: 37 },
  { label: "→", name: "Right", key: "ArrowRight", keyCode: 39 },
  { label: "⏎", name: "Enter", key: "Enter", keyCode: 13 },
  { label: "PgUp", name: "Page up", key: "PageUp", keyCode: 33 },
  { label: "PgDn", name: "Page down", key: "PageDown", keyCode: 34 },
];

/**
 * What the row's Ctrl shows in their place. Whole chords rather than a Ctrl
 * that waits for the next letter: a phone's keyboard composes its letters and
 * reports no key, so there would be nothing to hold Ctrl against.
 */
export const CTRL_KEYS: TouchKey[] = [..."CDORTBLUWZ"].map((c) => ({
  label: "^" + c,
  name: "Control " + c,
  key: c.toLowerCase(),
  keyCode: c.charCodeAt(0),
  ctrlKey: true,
}));
