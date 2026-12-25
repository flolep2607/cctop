import { useState } from "react";
import { MessageCircleQuestion, SendHorizontal } from "lucide-react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { act, isNotAsking } from "@/lib/api";
import { dropPrompt } from "@/hooks/use-live";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { Question } from "@/lib/gen/Question";
import type { Session } from "@/lib/types";

type Reply = { picks: string[]; other: string };

// An answer half made outlives the form: a row can stop asking for a moment,
// and a phone throws away a page it is not showing.
const KEY = "cctop-answer:";

function kept(id: string, asked: string): Reply[] | null {
  try {
    const was = JSON.parse(sessionStorage.getItem(KEY + id) ?? "null");
    return was?.asked === asked ? was.replies : null;
  } catch {
    return null;
  }
}

function keep(id: string, asked: string, replies: Reply[] | null) {
  try {
    if (replies) sessionStorage.setItem(KEY + id, JSON.stringify({ asked, replies }));
    else sessionStorage.removeItem(KEY + id);
  } catch {
    /* best effort */
  }
}

/** What a waiting agent asks, with its choices, answered in one go. */
export function QuestionForm({ session, questions, className }: { session: Session; questions: Question[]; className?: string }) {
  const id = session.session_id;
  const asked = JSON.stringify(questions);
  const [replies, setReplies] = useState<Reply[]>(() => kept(id, asked) ?? questions.map(() => ({ picks: [], other: "" })));
  const [busy, setBusy] = useState(false);
  const [why, setWhy] = useState("");
  const set = (i: number, reply: Reply) => {
    const now = replies.map((r, at) => (at === i ? reply : r));
    setReplies(now);
    keep(id, asked, now);
  };
  const ready = replies.every((r) => r.picks.length || r.other.trim());
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy || !ready) return;
    setBusy(true);
    setWhy("");
    try {
      await act("answer", id, { answers: questions.map((q, i) => ({ question: q.question, ...replies[i] })) });
      keep(id, asked, null);
      toast.success("Answered");
      dropPrompt(id);
    } catch (err) {
      if (isNotAsking(err)) {
        toast.message("Already answered", { description: "That question was no longer waiting." });
        dropPrompt(id);
      } else setWhy(String((err as Error).message || err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <form onSubmit={submit} data-question="" className={cn("flex flex-col gap-3", className)}>
      {questions.map((q, i) => {
        const reply = replies[i];
        return (
          <fieldset key={q.question} disabled={busy} className="flex min-w-0 flex-col gap-1.5">
            <legend className="mb-1.5 flex items-start gap-2 text-sm font-medium">
              <MessageCircleQuestion className="text-warning mt-0.5 size-4 shrink-0" />
              <span className="min-w-0 break-words">
                {q.question}
                {q.multiSelect && <span className="text-muted-foreground font-normal"> — pick any</span>}
              </span>
            </legend>
            {q.options.map((o) => {
              const on = reply.picks.includes(o.label);
              return (
                <label
                  key={o.label}
                  className={cn(
                    "flex cursor-pointer items-start gap-2.5 rounded-md border px-3 py-2 text-sm pointer-coarse:min-h-11",
                    "has-focus-visible:ring-ring/50 has-focus-visible:ring-[3px]",
                    on ? "border-primary bg-primary/10" : "hover:bg-accent",
                  )}
                >
                  <input
                    type={q.multiSelect ? "checkbox" : "radio"}
                    name={id + ":" + i}
                    checked={on}
                    onChange={() =>
                      set(
                        i,
                        q.multiSelect
                          ? { ...reply, picks: on ? reply.picks.filter((p) => p !== o.label) : [...reply.picks, o.label] }
                          : { picks: [o.label], other: "" },
                      )
                    }
                    className="accent-primary mt-0.5 size-4 shrink-0"
                  />
                  <span className="min-w-0 break-words">
                    {o.label}
                    {o.description && <span className="text-muted-foreground block text-xs">{o.description}</span>}
                  </span>
                </label>
              );
            })}
            <Input
              value={reply.other}
              // One answer is wanted, so words of one's own replace the pick.
              onChange={(e) => set(i, { picks: q.multiSelect || !e.target.value ? reply.picks : [], other: e.target.value })}
              maxLength={1000}
              aria-label={"Your own answer to: " + q.question}
              placeholder={q.multiSelect ? "And something else…" : "Something else…"}
              className="pointer-coarse:h-11"
            />
          </fieldset>
        );
      })}
      {why && (
        <p role="alert" className="text-destructive text-xs">
          {why}
        </p>
      )}
      <Button type="submit" disabled={busy || !ready} className="self-end pointer-coarse:h-11 max-sm:w-full">
        <SendHorizontal /> {busy ? "Sending…" : "Send answer"}
      </Button>
    </form>
  );
}
