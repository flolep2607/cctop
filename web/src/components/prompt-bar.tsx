import { useState } from "react";
import { Check, MessageCircleQuestion, ShieldAlert, X } from "lucide-react";
import { cn } from "@/lib/utils";
import { toast } from "sonner";
import { ANSWERABLE, answerPrompt, isNotAsking } from "@/lib/api";
import { dropPrompt } from "@/hooks/use-live";
import { canAct } from "@/lib/config";
import { Button } from "@/components/ui/button";
import { AllowAllButton } from "@/components/yolo";
import type { Session } from "@/lib/types";

// What a waiting agent is asking, and the two answers cctop can give for it.
// Callers key it on the question, so a new prompt starts with no stale answer.
// The question is always shown: Allow without it is approving blind. A harness
// whose menu keys the server does not know gets no buttons — its own terminal
// has the full menu.
export function PromptBar({ session, className, compact }: { session: Session; className?: string; compact?: boolean }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<{ ok: boolean; text: string } | null>(null);
  // A question with choices is answered by picking one, which only its own
  // terminal can do: Allow would press `1` — the first answer — and Deny
  // would press Esc and throw the question away.
  const question = !!session.asking_question;
  const answerable = canAct(session) && ANSWERABLE.has(session.provider) && !question;
  const go = async (choice: "allow" | "deny") => {
    setBusy(true);
    try {
      setSaid({ ok: true, text: await answerPrompt(session.session_id, choice) });
    } catch (e) {
      // Answered already — in its terminal, or by another page. The server is
      // current and this page is behind, so the prompt comes down now rather
      // than offering buttons that can only be refused again.
      if (isNotAsking(e)) {
        toast.message("Already answered", { description: "That prompt was no longer waiting." });
        dropPrompt(session.session_id);
        return;
      }
      setSaid({ ok: false, text: String((e as Error).message || e) });
    } finally {
      setBusy(false);
    }
  };
  return (
    <div
      role="group"
      aria-label="Permission prompt"
      // An answer tapped while typing leaves the focus in the box. Taking it
      // would close the phone's keyboard, and the page would move under the
      // finger before the tap became a click.
      onMouseDown={(e) => {
        if ((e.target as Element).closest("button")) e.preventDefault();
      }}
      className={cn(
        "flex min-h-0 min-w-0 items-center gap-2 rounded-md border px-2.5 py-1.5 max-sm:flex-col max-sm:items-stretch",
        question ? "bg-warning/[0.08] border-warning/40" : "bg-destructive/[0.07] border-destructive/30",
        className,
      )}
    >
      {/* The one part that gives way when the page is short, which a phone's
          is while its keyboard is up: it scrolls, and the answers stay. */}
      <div className="flex max-h-full min-h-0 min-w-0 items-center gap-2 sm:flex-1">
        {question ? <MessageCircleQuestion className="text-warning size-4 shrink-0" /> : <ShieldAlert className="text-destructive size-4 shrink-0" />}
        <span className="scroll-cue text-muted-foreground max-h-32 min-h-4 min-w-0 flex-1 self-stretch rounded-sm px-1.5 text-xs break-words whitespace-pre-wrap short:max-h-12">
          {session.asking_for ? (
            question ? <span className="text-foreground">{session.asking_for}</span> : <code className="text-foreground font-mono">{session.asking_for}</code>
          ) : question ? "Asking you a question" : "Waiting on a permission prompt"}
        </span>
      </div>
      <div className="flex shrink-0 flex-wrap items-center gap-2">
        {said && <span className={cn("shrink-0 text-xs", said.ok ? "text-success" : "text-destructive")}>{said.text}</span>}
        {answerable ? (
          <>
            <Button size={compact ? "xs" : "sm"} className="max-sm:h-11 max-sm:flex-1" disabled={busy} onClick={() => go("allow")} title="Press the first option — allow this once">
              <Check />
              Allow
            </Button>
            <Button size={compact ? "xs" : "sm"} variant="outline" className="max-sm:h-11 max-sm:flex-1" disabled={busy} onClick={() => go("deny")} title="Press Esc — refuse it">
              <X />
              Deny
            </Button>
            <AllowAllButton session={session} compact={compact} />
          </>
        ) : (
          <span className="text-muted-foreground shrink-0 text-xs">{question ? "pick an answer in its terminal" : "answer it in its terminal"}</span>
        )}
      </div>
    </div>
  );
}
