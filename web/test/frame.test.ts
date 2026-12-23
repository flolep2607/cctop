// What the page does inside the framed terminal: when a link counts as dead,
// and a swipe becoming the wheel events rmux acts on.
import { test } from "node:test";
import assert from "node:assert/strict";
import { linkBroken, swipeToWheel } from "../src/lib/frame.ts";

const doc = (connected: string, text: string) =>
  ({ querySelector: () => ({ dataset: { connected } }), body: { innerText: text } }) as unknown as Document;

test("the agent's own output never counts as a dead link", () => {
  assert.equal(linkBroken(doc("true", "curl: (7) Connection refused")), false);
  assert.equal(linkBroken(doc("false", "connection refused — check the share link")), true);
  assert.equal(linkBroken(doc("false", "Disconnected. Reconnecting…")), false);
  assert.equal(linkBroken(null), false);
});

class FakeWheel extends Event {
  deltaY: number;
  constructor(type: string, init: WheelEventInit) {
    super(type, init);
    this.deltaY = init.deltaY ?? 0;
  }
}

function frame() {
  const screen = new EventTarget();
  const wheels: number[] = [];
  screen.addEventListener("wheel", (e) => wheels.push((e as FakeWheel).deltaY));
  const asked: string[] = [];
  const win = Object.assign(new EventTarget(), {
    WheelEvent: FakeWheel,
    matchMedia: (q: string) => (asked.push(q), {}),
    document: {
      documentElement: { dataset: {} },
      head: { append: () => {} },
      createElement: () => ({}),
      querySelector: () => screen,
    },
    // The events below are dispatched on the window, so it is their target.
    closest: (s: string) => (s === ".share-terminal" ? {} : null),
  });
  let passed = 0;
  swipeToWheel(win as unknown as Window & typeof globalThis);
  // A second link in the same document must not wire it twice.
  swipeToWheel(win as unknown as Window & typeof globalThis);
  win.addEventListener("pointermove", () => passed++);
  const point = (type: string, clientY: number, pointerType = "touch") =>
    win.dispatchEvent(Object.assign(new Event(type), { pointerType, isPrimary: true, pointerId: 1, clientX: 5, clientY }));
  return { win, wheels, asked, point, passed: () => passed };
}

test("a swipe down is a wheel up, by as much as the finger moved", () => {
  const f = frame();
  f.point("pointerdown", 100);
  for (const y of [110, 120, 130, 140]) f.point("pointermove", y);
  f.point("pointerup", 140);
  f.point("pointermove", 200);
  assert.deepEqual(f.wheels, [-20, -20]);
  assert.equal(f.passed(), 1, "rmux must not scroll the same swipe again");
});

test("a tap and a mouse are left alone", () => {
  const f = frame();
  f.point("pointerdown", 100);
  f.point("pointermove", 105);
  f.point("pointerup", 105);
  f.point("pointerdown", 100, "mouse");
  f.point("pointermove", 200, "mouse");
  assert.deepEqual(f.wheels, []);
  assert.equal(f.passed(), 2);
});

test("rmux's phone layout is off, its other queries are not", () => {
  const f = frame();
  f.win.matchMedia("(max-width: 760px) and (pointer: coarse)");
  f.win.matchMedia("(prefers-color-scheme: dark)");
  assert.deepEqual(f.asked, ["not all", "(prefers-color-scheme: dark)"]);
});
