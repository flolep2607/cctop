import { Component, memo, useEffect, useRef, useState, type ReactNode } from "react";
import { getJson } from "@/lib/api";
import { withToken } from "@/lib/config";
import { frameWindow, freshLinks, swipeToWheel } from "@/lib/frame";
import { altEnter, CTRL_KEYS, isShiftEnter, press, TOUCH_KEYS, type TouchKey } from "@/lib/keys";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Empty } from "@/components/empty";
import { windowRoute } from "@/lib/remote";

// A session's terminal, drawn inside the page. rmux's terminal app is served
// from this origin at /term/ precisely so it can be framed; a share link
// carries everything in its fragment, which a browser never sends to any
// server, so the same fragment on our copy opens the same terminal.
//
// Moving the frame in the DOM would reload it — dropping the socket and the
// agent's screen — so callers keep it in place; re-rendering it is harmless.

/** The /term/ address a share link's fragment opens on this origin. */
const termSrc = (url: string) => {
  const at = url.indexOf("#");
  return withToken("/term/") + (at >= 0 ? url.slice(at) : "");
};

// How long after the last touch of the terminal the next one counts as coming
// back to it, how long the nudge holds the frame narrower, and how long after
// a nudge to look whether it took.
const QUIET_MS = 1500;
const NUDGE_MS = 220;
const VERIFY_MS = 1200;

type WindowInfo = { cols: number; rows: number; web?: [number, number][] };

// Whether the window is already a browser's: rmux lists each browser client
// with its exact size, so this is read from rmux, not measured off the frame.
// Any browser counts — two frames on one agent must not take it in turns.
const heldByBrowser = (w: WindowInfo) => (w.web ?? []).some(([c, r]) => c === w.cols && r === w.rows);

type FrameProps = {
  url: string; title: string; name?: string;
  /** The frame says its link would not connect; the caller mints a fresh one. */
  onBroken?: () => void;
};

/**
 * The terminal frame, and the end of the road for anything it throws: React
 * takes the whole page down for an error nobody catches, and the other
 * terminals and the conversation have nothing to do with this one's.
 */
export class TerminalFrame extends Component<FrameProps, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError = () => ({ failed: true });
  render(): ReactNode {
    if (!this.state.failed) return <Frame {...this.props} />;
    return (
      <Empty on="terminal" bad>
        This terminal could not be shown. Its agent is still running.
        <Button size="sm" variant="secondary" onClick={() => this.setState({ failed: false })}>Retry</Button>
      </Empty>
    );
  }
}

/**
 * The terminal frame's inside, which also takes the rmux window back when you use it.
 *
 * rmux fits a window to one client — the TUI's or a browser's — and its
 * `latest` setting only moves on attach or resize, never on input. So on the
 * first key, click or scroll after a pause, the frame asks the server for the
 * window's size and the browsers' sizes. Only if no browser holds the window
 * does it narrow itself for a moment and back: xterm's resize is what rmux
 * listens to.
 *
 * And it gives up rather than loop. If the window still is not a browser's a
 * moment after a nudge — something else keeps it, or this browser cannot be
 * found among the clients — no further nudge is tried until the frame's own
 * size changes. A nudge that does not work, repeated, is a terminal that
 * reflows on every keystroke, which is worse than one at the wrong size.
 */
const Frame = memo(function Frame({ url, title, name, onBroken }: FrameProps) {
  const ref = useRef<HTMLIFrameElement>(null);
  const [narrow, setNarrow] = useState(false);
  // rmux's app says so in its own words when its socket is refused or lost —
  // an expired share, a dropped tunnel — and offers only "try refreshing",
  // which reloads the same dead link. Reported once per link instead, so the
  // caller can mint a fresh share rather than leave a dead frame up.
  // The latest callback, so a parent re-rendering with a new closure does not
  // restart the watch — and with it the once-per-link promise.
  const broken = useRef(onBroken);
  useEffect(() => {
    broken.current = onBroken;
  });
  const asked = useRef(0);
  useEffect(() => {
    let told = false;
    const look = setInterval(() => {
      try {
        const now = freshLinks(ref.current?.contentDocument, asked.current);
        const ask = now > asked.current;
        if (ask && (told || !broken.current)) return;
        asked.current = now;
        if (!ask) return;
        told = true;
        broken.current?.();
      } catch {
        /* a frame mid-navigation has no document to read */
      }
    }, 1500);
    return () => clearInterval(look);
  }, [url]);
  // Shift+Enter as a newline, not a submit — see `isShiftEnter`. Heard on the
  // frame's window in the capture phase, so it is taken before xterm.js's own
  // listener on its textarea sees it, and re-pressed there as Alt+Enter. Only
  // a press xterm.js would have read: a key in the app's own dialogs is left
  // alone. Re-wired on every load, as below.
  useEffect(() => {
    const frame = ref.current;
    if (!frame) return;
    const onKey = (e: KeyboardEvent) => {
      // The frame's own realm: an `instanceof` against this window's classes
      // is false for every element in it.
      const win = frameWindow(frame);
      const target = e.target;
      if (!win || !isShiftEnter(e) || !(target instanceof win.HTMLTextAreaElement)) return;
      if (!target.classList.contains("xterm-helper-textarea")) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      target.dispatchEvent(altEnter(win));
    };
    // A signal rather than `removeEventListener`: by then the frame may hold a
    // document this page may not touch, and asking it anything throws.
    const off = new AbortController();
    const wire = () => {
      const win = frameWindow(frame);
      if (!win) return;
      win.addEventListener("keydown", onKey, { capture: true, signal: off.signal });
      swipeToWheel(win);
    };
    frame.addEventListener("load", wire);
    wire();
    return () => {
      frame.removeEventListener("load", wire);
      off.abort();
    };
  }, [url]);
  useEffect(() => {
    const frame = ref.current;
    if (!frame || !name) return;
    let last = 0;
    let busy = false;
    let gaveUp = false;
    let gone = false;
    const ask = () => getJson<WindowInfo>(windowRoute(url, name));
    const touched = async () => {
      const now = Date.now();
      const back = now - last >= QUIET_MS;
      last = now;
      if (!back || busy || gaveUp) return;
      busy = true;
      try {
        const w = await ask();
        if (!(w.web ?? []).length || heldByBrowser(w)) return;
        setNarrow(true);
        await new Promise((done) => setTimeout(done, NUDGE_MS));
        if (gone) return;
        setNarrow(false);
        await new Promise((done) => setTimeout(done, VERIFY_MS));
        if (gone) return;
        if (!heldByBrowser(await ask())) gaveUp = true;
      } catch {
        /* an older cctop, or a tab that just closed: nothing to take back */
      } finally {
        busy = false;
      }
    };
    // A different size is a new situation: the give-up applied to the old one.
    // Ignores the nudge's own resizes, which come and go while `busy`.
    const sized = new ResizeObserver(() => {
      if (!busy) gaveUp = false;
    });
    sized.observe(frame);
    // Same-origin, so the frame's own events are ours to hear. Re-wired on
    // every load, since a reconnect replaces the frame's document. Not
    // `focus`: it fires on every switch of window and on xterm's own
    // refocusing, which is not someone starting to use this terminal.
    const wire = () => {
      const win = frameWindow(frame);
      if (!win) return;
      for (const kind of ["keydown", "pointerdown", "wheel"]) win.addEventListener(kind, touched, { capture: true, passive: true });
    };
    frame.addEventListener("load", wire);
    wire();
    return () => {
      gone = true;
      sized.disconnect();
      frame.removeEventListener("load", wire);
    };
  }, [name, url]);
  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div className="flex min-h-0 flex-1">
        <iframe
          ref={ref}
          className="bg-terminal block h-full min-h-0 flex-1 border-0"
          // The frame grows to fill a flex row, where a width alone changes
          // nothing; the nudge has to take the growing away too.
          style={narrow ? { flex: "0 0 calc(100% - 24px)", width: "calc(100% - 24px)" } : { width: "100%" }}
          title={title}
          allow="clipboard-read; clipboard-write"
          src={termSrc(url)}
        />
      </div>
      <TouchKeys frame={ref} />
    </div>
  );
});

// The keys a phone's keyboard lacks, under the terminal wherever the pointer
// is a finger. They act on mousedown's default being refused, not on a
// pointerdown: that default is what would move the focus out of the frame,
// and the on-screen keyboard closes with it.
function TouchKeys({ frame }: { frame: React.RefObject<HTMLIFrameElement | null> }) {
  const [ctrl, setCtrl] = useState(false);
  const send = (make: (win: Window & typeof globalThis) => Event) => {
    const win = frameWindow(frame.current);
    if (win) win.document.querySelector(".xterm-helper-textarea")?.dispatchEvent(make(win));
  };
  const tap = (k: TouchKey) => {
    send((win) => press(win, k.key, k.keyCode, { ctrlKey: k.ctrlKey }));
    setCtrl(false);
  };
  const paste = async () => {
    // Only a secure page may read the clipboard. Over plain http on a LAN, or
    // when the browser refuses, the phone's own paste works in a prompt.
    const text = await (navigator.clipboard?.readText?.() ?? Promise.reject(new Error("no clipboard"))).catch(() =>
      window.prompt("Paste here to send it to the terminal"),
    );
    if (!text) return;
    send((win) => {
      const clipboardData = new win.DataTransfer();
      clipboardData.setData("text/plain", text);
      return new win.ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true });
    });
  };
  const key = "text-terminal-muted active:bg-white/15 h-11 min-w-11 flex-1 shrink-0 px-1.5 font-mono text-sm select-none";
  return (
    <div
      role="toolbar"
      aria-label="Terminal keys"
      className="bg-terminal hidden shrink-0 touch-pan-x overflow-x-auto border-t border-white/10 [scrollbar-width:none] pointer-coarse:flex"
      onMouseDown={(e) => e.preventDefault()}
    >
      <button type="button" className={cn(key, ctrl && "bg-white/15 text-white")} aria-pressed={ctrl} onClick={() => setCtrl(!ctrl)}>
        Ctrl
      </button>
      {(ctrl ? CTRL_KEYS : TOUCH_KEYS).map((k) => (
        <button key={k.name} type="button" className={key} aria-label={k.name} onClick={() => tap(k)}>
          {k.label}
        </button>
      ))}
      {!ctrl && (
        <button type="button" className={key} onClick={paste}>
          Paste
        </button>
      )}
    </div>
  );
}

/**
 * The page a popped-out terminal lives in: the frame, filling the window. The
 * share link rides in the fragment, as it does for /term/, so it never reaches
 * a server log; the rmux session name is the path.
 */
export function TerminalWindow({ name }: { name: string }) {
  const [hash] = useState(() => location.hash);
  useEffect(() => {
    document.title = name.replace(/^cctop-/, "") + " — cctop";
  }, [name]);
  if (!hash) return <div className="m-auto p-10 text-sm text-neutral-400">This window has no terminal link. Open it from cctop's pop-out button.</div>;
  return (
    <div className="bg-terminal flex h-[var(--app-h,100dvh)]">
      <TerminalFrame url={hash} name={name} title={"Terminal — " + name} />
    </div>
  );
}
