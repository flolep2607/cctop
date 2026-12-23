// The page's own notifications: on Android `new Notification()` throws, and that
// must neither escape (it would unmount the page) nor lose the notification.
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { showNotification } from "../src/lib/notify.ts";

const was = Object.getOwnPropertyDescriptor(globalThis, "navigator");
const browser = (registration: unknown, Constructor: unknown) => {
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { serviceWorker: { getRegistration: async () => registration } } });
  Object.assign(globalThis, { Notification: Constructor });
};
class Illegal {
  constructor() {
    throw new TypeError("Illegal constructor");
  }
}
afterEach(() => {
  if (was) Object.defineProperty(globalThis, "navigator", was);
  Reflect.deleteProperty(globalThis, "Notification");
});

test("the service worker shows it where the constructor throws", async () => {
  const shown: [string, NotificationOptions][] = [];
  browser({ showNotification: async (title: string, options: NotificationOptions) => void shown.push([title, options]) }, Illegal);
  assert.equal(await showNotification("Needs permission", "api", { session_id: "abc" }), true);
  assert.equal(shown[0][0], "Needs permission");
  assert.deepEqual(shown[0][1].data, { session: "abc" });
});

test("with no worker a throwing constructor is a false, not an error", async () => {
  browser(undefined, Illegal);
  assert.equal(await showNotification("Waiting on you", "api", { session_id: "abc" }), false);
});

test("with no worker the page raises its own", async () => {
  let raised = "";
  browser(undefined, class { constructor(title: string) { raised = title; } });
  assert.equal(await showNotification("Waiting on you", "api", { session_id: "abc" }), true);
  assert.equal(raised, "Waiting on you");
});
