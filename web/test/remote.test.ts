// Another machine's row and terminal, and the read that never stacks.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readOnlyRow, windowRoute } from "../src/lib/remote.ts";
import { oneAtATime } from "../src/lib/one-at-a-time.ts";

test("an ssh host's row is read only, a sibling's and this machine's are not", () => {
  assert.equal(readOnlyRow({ host: "box" }, ["box"]), true);
  assert.equal(readOnlyRow({ host: "sibling" }, ["box"]), false);
  assert.equal(readOnlyRow({}, ["box"]), false);
  assert.equal(readOnlyRow(null, ["box"]), false);
});

test("a relayed terminal's window is asked of the machine it is on", () => {
  assert.equal(
    windowRoute("https://box.example.test/term/#e=wss://hub.example.test/api/peer/box/rmux-ws/4123/s/abc&k=key", "cctop-a b"),
    "/api/peer/box/api/window/cctop-a%20b",
  );
  assert.equal(windowRoute("http://127.0.0.1:7777/term/#e=ws://127.0.0.1:7777/rmux-ws/4123/s/abc&k=key", "cctop-a"), "/api/window/cctop-a");
});

test("calls made while a read is out become one read after it", async () => {
  const lands: (() => void)[] = [];
  const read = oneAtATime(() => new Promise<void>((done) => lands.push(done)));
  const settled = read();
  read();
  read();
  assert.equal(lands.length, 1);
  lands[0]();
  await new Promise((r) => setTimeout(r));
  assert.equal(lands.length, 2);
  lands[1]();
  await settled;
  assert.equal(lands.length, 2);
  read();
  assert.equal(lands.length, 3);
});
