// The handover between the stream and the polling that covers for it. The hook
// runs as it is, on a `react` that keeps no state and a browser of stand-ins.
import { test, mock } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";

const REACT = `export const useState = (v) => [v, () => {}];
export const useEffect = (run) => { globalThis.unmount = run(); };
export const useRef = (current) => ({ current });
export const useCallback = (f) => f;`;

registerHooks({
  resolve(name, context, next) {
    if (name === "react") return { url: `data:text/javascript,${encodeURIComponent(REACT)}`, shortCircuit: true };
    if (name.startsWith("@/")) return next(new URL(`../src/${name.slice(2)}.ts`, import.meta.url).href, context);
    // The page's own files leave the extension out; a package's do not.
    if (name.startsWith("./") && !name.endsWith(".ts") && !context.parentURL?.includes("/node_modules/")) return next(`${name}.ts`, context);
    return next(name, context);
  },
});

class Source extends EventTarget {
  static CLOSED = 2;
  static last: Source;
  readyState = 0;
  constructor() {
    super();
    Source.last = this;
  }
  close() {}
  say(type: string, data = "") {
    this.dispatchEvent(new MessageEvent(type, { data }));
  }
}

test("a stream that comes back by itself stops the polling and voids its tag", async () => {
  mock.timers.enable({ apis: ["setTimeout", "setInterval", "Date"] });
  const tags: (string | undefined)[] = [];
  const document = Object.assign(new EventTarget(), { visibilityState: "visible" });
  Object.assign(globalThis, {
    window: Object.assign(new EventTarget(), { location: new URL("http://localhost/") }),
    location: new URL("http://localhost/"),
    document,
    EventSource: Source,
    fetch: async (_: string, init: { headers: Record<string, string> }) => {
      tags.push(init.headers["If-None-Match"]);
      return new Response("[]", { headers: { ETag: `"${tags.length}"` } });
    },
  });
  const settle = () => new Promise((done) => setImmediate(done));
  const { useSessions } = await import("../src/hooks/use-live.ts");
  useSessions();

  Source.last.say("sessions", "[]");
  Source.last.say("error");
  await settle();
  assert.deepEqual(tags, [undefined], "a drop is covered by a poll");

  // The same source again: EventSource reconnects without a new object.
  Source.last.say("sessions", "[]");
  mock.timers.tick(20_000);
  await settle();
  assert.equal(tags.length, 1, "still polling beside a live stream");

  Source.last.say("error");
  await settle();
  assert.deepEqual(tags, [undefined, undefined], "the first poll of a round names no table");
  (globalThis as unknown as { unmount: () => void }).unmount();
  mock.timers.reset();
});
