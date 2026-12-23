// What the OpenCode plugin cctop installs reports, run rather than read: the
// Rust tests beside it can only look at its text. Here because this is the one
// place in the repository with a JavaScript test runner.
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";

const SOURCE = new URL("../../crates/core/src/assets/opencode-plugin.ts", import.meta.url);

test("OpenCode 2's own events reach cctop in the names it reads", async () => {
  const dir = mkdtempSync(join(tmpdir(), "cctop-plugin-"));
  const log = join(dir, "log");
  const exe = join(dir, "cctop");
  writeFileSync(log, "");
  writeFileSync(exe, `#!/bin/sh\nprintf '%s\\n' "$3" >> '${log}'\n`);
  chmodSync(exe, 0o755);
  const file = join(dir, "plugin.ts");
  writeFileSync(file, readFileSync(SOURCE, "utf8").replace('"$CCTOP"', JSON.stringify(exe)));

  const reported = () =>
    readFileSync(log, "utf8").split("\n").filter(Boolean).map((line) => JSON.parse(line));
  const until = async (count: number) => {
    for (let i = 0; i < 200 && reported().length < count; i++) {
      await new Promise((done) => setTimeout(done, 25));
    }
    assert.equal(reported().length, count);
    return reported().at(-1);
  };

  let push: (type: string, data?: object) => void = () => {};
  async function* events() {
    for (;;) {
      yield await new Promise((next) => {
        push = (type, data) => next({ type, data: { sessionID: "ses_1", ...data } });
      });
    }
  }
  let forms: object[] = [];
  const plugin = (await import(file)).default;
  const stop = await plugin.setup({
    location: { directory: "/work" },
    event: { subscribe: events },
    permission: { list: async () => [] },
    session: { form: { list: async () => forms } },
  });
  try {
    // A question is a form, and the permission list stays empty beside it.
    forms = [{ id: "form_1", title: "Which way?" }];
    push("session.created");
    const asked = await until(2);
    assert.deepEqual(
      [asked.type, asked.tool_name, asked.message],
      ["permission.asked", "question", "Which way?"],
    );

    // Answered, and the turn over before the poll could notice: the end is the
    // last word, not an answer reported after it.
    forms = [];
    push("session.execution.succeeded");
    assert.equal((await until(3)).type, "session.idle");
    await new Promise((done) => setTimeout(done, 1300));

    push("session.compaction.started");
    assert.equal((await until(4)).type, "session.compacted");
    push("session.compaction.ended", { reason: "manual" });
    await new Promise((done) => setTimeout(done, 50));
    push("session.execution.failed");
    assert.equal((await until(5)).type, "session.idle");
    push("session.compaction.ended", { reason: "auto" });
    assert.equal((await until(6)).type, "PostCompact");
    push("session.compaction.failed", { reason: "auto" });
    assert.equal((await until(7)).type, "PostCompact");
  } finally {
    stop();
    rmSync(dir, { recursive: true, force: true });
  }
});
