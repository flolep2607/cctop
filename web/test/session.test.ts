// What the session page works out for itself: when its report is out of date,
// and what an action's message says to someone who is not at the terminal.
import { test } from "node:test";
import assert from "node:assert/strict";
import { forPage } from "../src/lib/utils.ts";
import { outdated } from "../src/lib/status.ts";

test("a report is out of date once the session starts or stops", () => {
  assert.equal(outdated({ running: false }, { running: true }), true, "resumed: Terminal must come alive");
  assert.equal(outdated({ running: true }, { running: false }), true);
  assert.equal(outdated({ running: true }, { running: true }), false);
  assert.equal(outdated(null, { running: true }), false);
  assert.equal(outdated({ running: false }, null), false);
});

test("a page is not told to run a command", () => {
  assert.equal(forPage("Resumed — attach with `cctop mux attach cctop-claude-1`"), "Resumed");
  assert.equal(forPage("Handed api to codex — attach with `cctop mux attach x`"), "Handed api to codex");
  assert.equal(forPage("Sent"), "Sent");
});
