// What the session page works out for itself: when its report is out of date.
import { test } from "node:test";
import assert from "node:assert/strict";
import { outdated } from "../src/lib/status.ts";

test("a report is out of date once the session starts or stops", () => {
  assert.equal(outdated({ running: false }, { running: true }), true, "resumed: Terminal must come alive");
  assert.equal(outdated({ running: true }, { running: false }), true);
  assert.equal(outdated({ running: true }, { running: true }), false);
  assert.equal(outdated(null, { running: true }), false);
  assert.equal(outdated({ running: false }, null), false);
});
