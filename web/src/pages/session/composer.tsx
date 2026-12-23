import { useState } from "react";
import { SendHorizontal } from "lucide-react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { act } from "@/lib/api";
import { CAN_ACT, canAct } from "@/lib/config";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PromptBar } from "@/components/prompt-bar";
import type { Session } from "@/lib/types";

// The prompt box, pinned under the conversation rather than inside it, so it
// is always on screen. One line, because that is what a pty submit is. While
// the session is stopped it is the Resume button instead.
export function Composer({ id, live }: { id: string; live: Session | null }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  if (!CAN_ACT)
    return (
      <div className="text-muted-foreground shrink-0 border-t px-4 py-2.5 text-xs">
        View-only link — replies, Allow/Deny and resume need the “serving on” link <code>cctop serve</code> printed first.
      </div>
    );
  if (!canAct(live))
    return (
      <div className="text-muted-foreground shrink-0 border-t px-4 py-2.5 text-xs">
        This session is on {live?.host}, which cctop only reads over ssh — reply to it or resume it there.
      </div>
    );
  const running = !!live?.running;
  const asking = running && live?.state === "asking";
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    try {
      if (!running) {
        const done = await act("resume", id);
        toast.success(done.message || "Resumed");
      } else {
        if (!text.trim()) return;
        const done = await act("send", id, { text: text.trim() });
        toast.success(done.message || "Sent");
        setText("");
      }
    } catch (err) {
      toast.error(String((err as Error).message || err));
    } finally {
      setBusy(false);
    }
  };
  return (
    // Never taller than the page has room for: the prompt's text gives way, not
    // the answers or the box.
    <div data-composer="" className="bg-background flex min-h-0 flex-col overflow-y-auto border-t px-4 py-2.5">
      {asking && live && <PromptBar key={live.asking_for ?? ""} session={live} className="mb-2" />}
      <form onSubmit={submit} className="flex shrink-0 gap-2">
        <Input
          value={text}
          onChange={(e) => setText(e.target.value)}
          // Not disabled while it sends: that takes the focus, and a phone's
          // keyboard goes with it after every message.
          disabled={!running}
          readOnly={busy}
          enterKeyHint="send"
          maxLength={4000}
          placeholder={running ? "Answer this session…" : "Nothing is running this session"}
          className={cn("h-9 pointer-coarse:h-11", !running && "opacity-60")}
        />
        <Button type="submit" disabled={busy} className="h-9 pointer-coarse:h-11" onMouseDown={(e) => e.preventDefault()} title={running ? "" : "Start this session's harness back up on this transcript"}>
          {running ? <SendHorizontal /> : null}
          {running ? "Send" : "Resume"}
        </Button>
      </form>
    </div>
  );
}
