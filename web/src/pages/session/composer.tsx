import { useLayoutEffect, useRef, useState } from "react";
import { SendHorizontal } from "lucide-react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { act } from "@/lib/api";
import { CAN_ACT, canAct } from "@/lib/config";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { AttachButton } from "@/components/attach";
import { PromptBar } from "@/components/prompt-bar";
import { QuestionForm } from "@/components/question-form";
import { useQuestions } from "@/hooks/use-questions";
import { useAttach, useDraft } from "@/hooks/use-reply";
import type { Session } from "@/lib/types";

// The prompt box, pinned under the conversation rather than inside it, so it
// is always on screen. It wraps and grows so a long reply can be read back, but
// sends one line, because that is what a pty submit is: Enter sends, and a
// pasted line break becomes a space. While the session is stopped it is the Resume button instead.
export function Composer({ id, live }: { id: string; live: Session | null }) {
  const [text, setText] = useDraft(id);
  const { attach, onPaste } = useAttach(id, setText);
  const box = useRef<HTMLTextAreaElement>(null);
  // By hand rather than `field-sizing`, which older iPhones do not have.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = el.scrollHeight + 2 + "px";
    // The buttons beside it differ by whether it runs, and so does its width.
  }, [text, live?.running]);
  const [busy, setBusy] = useState(false);
  const questions = useQuestions(live);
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
  const submit = async (e?: React.FormEvent, say = text) => {
    e?.preventDefault();
    if (busy) return;
    setBusy(true);
    try {
      if (!running) {
        const done = await act("resume", id);
        toast.success(done.message || "Resumed");
      } else {
        const line = say.trim().replace(/\s*\n\s*/g, " ");
        if (!line) return;
        const done = await act("send", id, { text: line });
        toast.success(done.message || "Sent");
        if (say === text) setText("");
      }
    } catch (err) {
      toast.error(String((err as Error).message || err));
    } finally {
      setBusy(false);
    }
  };
  if (live && questions)
    return (
      <div data-composer="" className="bg-background flex min-h-0 flex-col overflow-y-auto border-t px-4 py-2.5 max-sm:px-3">
        <QuestionForm key={JSON.stringify(questions)} session={live} questions={questions} />
      </div>
    );
  return (
    // Never taller than the page has room for: the prompt's text gives way, not
    // the answers or the box.
    <div data-composer="" className="bg-background flex min-h-0 flex-col overflow-y-auto border-t px-4 py-2.5 max-sm:px-3">
      {asking && live && <PromptBar key={live.asking_for ?? ""} session={live} className="mb-2" />}
      <form onSubmit={submit} className="flex shrink-0 items-end gap-2">
        <div className="relative min-w-0 flex-1">
        <Textarea
          ref={box}
          rows={1}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onPaste={onPaste}
          onKeyDown={(e) => {
            // Not the Enter that picks a word from an input method's list.
            if (e.key === "Enter" && !e.nativeEvent.isComposing) submit(e);
          }}
          // Not disabled while it sends: that takes the focus, and a phone's
          // keyboard goes with it after every message.
          disabled={!running}
          readOnly={busy}
          enterKeyHint="send"
          maxLength={4000}
          placeholder={running ? "Answer this session…" : "Nothing is running this session"}
          className={cn("max-h-40 min-h-9 resize-none py-[7px] pr-8 pointer-coarse:min-h-11 pointer-coarse:py-2.5 pointer-coarse:pr-11", !running && "opacity-60")}
        />
        {running && <AttachButton onFile={attach} />}
        </div>
        <Button type="submit" disabled={busy} className="h-9 pointer-coarse:h-11" onMouseDown={(e) => e.preventDefault()} title={running ? "" : "Start this session's harness back up on this transcript"}>
          {running ? <SendHorizontal /> : null}
          {running ? <span className="max-sm:sr-only">Send</span> : "Resume"}
        </Button>
        {/* The commonest reply to a finished turn, while nothing is typed. */}
        {running && live?.state === "waiting" && !text && (
          <Button type="button" variant="outline" disabled={busy} className="h-9 pointer-coarse:h-11" onMouseDown={(e) => e.preventDefault()} onClick={() => submit(undefined, "continue")}>
            Continue
          </Button>
        )}
      </form>
    </div>
  );
}
