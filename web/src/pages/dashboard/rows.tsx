import { memo, useState } from "react";
import { Link } from "wouter";
import { Check, ImageUp, SendHorizontal, Star, X } from "lucide-react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { act, ANSWERABLE, ask, isNotAsking } from "@/lib/api";
import { dropPrompt } from "@/hooks/use-live";
import { canAct } from "@/lib/config";
import { ago, costLabel, shortModel, shortPath, tokens } from "@/lib/format";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { StateDot } from "@/components/status";
import { dotOf } from "@/lib/status";
import { stripAnsi } from "@/lib/ansi";
import { YoloBadge } from "@/components/yolo";
import { useHosts } from "@/hooks/use-hosts";
import type { Session } from "@/lib/types";

/** The machine a remote row is on, with a dot for whether it answered last time. */
function HostTag({ host }: { host: string }) {
  const why = useHosts().get(host);
  return (
    <span className="inline-flex items-center gap-1 font-mono" title={why ? `${host} is offline: ${why}` : `On ${host}, which is answering`}>
      <span aria-hidden className={cn("inline-block size-1.5 rounded-full", why ? "bg-destructive" : "bg-success")} />
      {host}
      {why && <span className="sr-only"> (offline)</span>}
    </span>
  );
}

/** How full the context window is: the one figure that is a proportion. */
export function ContextBar({ used, max, className }: { used: number; max: number; className?: string }) {
  const pct = Math.min(100, (used / max) * 100);
  return (
    <span className={cn("bg-muted inline-block h-1.5 w-12 overflow-hidden rounded-full align-middle", className)} title={Math.round(pct) + "% of the context window"}>
      <i className={cn("block h-full", pct >= 90 ? "bg-destructive" : pct >= 70 ? "bg-warning" : "bg-muted-foreground/60")} style={{ width: pct.toFixed(1) + "%" }} />
    </span>
  );
}

export const SessionRow = memo(function SessionRow({
  s, now, selected, picked, pinned, fresh, snippet, href, onPick, onPin, className,
}: {
  s: Session; now: number; selected: boolean; picked: boolean; pinned: boolean; fresh: boolean; snippet?: string; href?: string;
  onPick?: (id: string) => void; onPin?: (id: string) => void; className?: string;
}) {
  const state = dotOf(s);
  const errRate = s.activity && s.activity.tool_count > 0 ? (s.activity.tool_errors ?? 0) / s.activity.tool_count : 0;
  return (
    <div
      data-id={s.session_id}
      className={cn(
        "group relative flex items-start gap-3 border-t px-3 py-2.5 transition-colors first:border-t-0 sm:px-4",
        // Rows out of view are not laid out until they are scrolled to.
        "[contain-intrinsic-size:auto_58px] [content-visibility:auto]",
        "hover:bg-primary/[0.05]",
        selected && "bg-primary/10 hover:bg-primary/[0.14]",
        picked && "shadow-[inset_3px_0_0_var(--primary)]",
        className,
      )}
    >
      {canAct(s) && onPick && (
        // Over the row's link, and on a touch screen 44px of it: a finger that
        // misses the box by a little marks the row rather than opening it.
        <label className="relative z-10 mt-1.5 flex shrink-0 cursor-pointer pointer-coarse:-mt-[9px] pointer-coarse:-mr-[18px] pointer-coarse:-mb-[15px] pointer-coarse:-ml-3 pointer-coarse:py-[15px] pointer-coarse:pr-[18px] pointer-coarse:pl-3">
          <input
            type="checkbox"
            checked={picked}
            onChange={() => onPick(s.session_id)}
            className={cn("accent-primary size-3.5 cursor-pointer transition-opacity", !picked && "opacity-30 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100")}
            aria-label={"Select for a bulk action — " + (shortPath(s.project) || s.session_id.slice(0, 8))}
          />
        </label>
      )}
      <StateDot state={state} className="mt-2" />
      <Link href={href ?? "/session/" + encodeURIComponent(s.session_id)} className="min-w-0 flex-1 outline-none after:absolute after:inset-0 focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset">
        <div className="flex min-w-0 items-baseline gap-1.5" title={s.project ?? undefined}>
          {pinned && <Star className="text-warning size-3 shrink-0 fill-current self-center pointer-coarse:hidden" />}
          {picked && <Check className="text-primary size-3.5 shrink-0 self-center" />}
          {/* The title gives way first: the project is what names the row, and
              the two shrinking together left "…/code/…" on every one. */}
          <span className={cn("truncate font-medium", s.title && "max-w-[70%] shrink-0")}>{s.project ? shortPath(s.project) : s.session_id.slice(0, 8)}</span>
          {s.title && <span className="text-muted-foreground truncate">· {s.title}</span>}
          {fresh && <span className="bg-primary size-1.5 shrink-0 self-center rounded-full" title="Activity since you last opened this session" />}
        </div>
        <div className="text-muted-foreground mt-0.5 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-xs">
          {s.host && <HostTag host={s.host} />}
          <span>{s.provider}</span>
          {s.model && <span>{shortModel(s.model)}</span>}
          {s.branch && <span className="font-mono text-[11px]">{s.branch}</span>}
          <span>{ago(s.last_active, now)}</span>
          {/* The figures column is gone at phone width; the cost is the one
              figure worth keeping, so it moves into this line there. */}
          <span className="text-foreground font-mono sm:hidden">{costLabel(s.cost)}</span>
          {s.running && s.state === "waiting" && <Badge variant="outline" className="text-warning border-warning/40 font-normal">waiting on you</Badge>}
          {s.running && s.state === "asking" &&
            (s.asking_question ? (
              <Badge variant="outline" className="text-warning border-warning/40 bg-warning/5 font-normal">has a question</Badge>
            ) : (
              <Badge variant="outline" className="text-destructive border-destructive/40 bg-destructive/5 font-normal">needs permission</Badge>
            ))}
          {s.yolo && <YoloBadge />}
          {s.archived && <Badge variant="outline" className="font-normal" title="Only in cctop's archive; resuming it here puts it back">archived</Badge>}
          {s.state === "error" && <Badge variant="outline" className="text-destructive border-destructive/40 font-normal">{s.running ? "api error" : "ended on an api error"}</Badge>}
          {errRate >= 0.25 && <Badge variant="outline" className="text-destructive border-destructive/40 font-normal">{Math.round(errRate * 100)}% tool errors</Badge>}
          {s.conflict && (
            <Badge variant="outline" className="text-warning border-warning/40 font-normal">
              {s.conflict.level === "file" ? "same file as another agent" : "same repo as another agent"}
            </Badge>
          )}
          {s.sandbox && (
            <span className="font-mono" title={`Bash runs on ${s.sandbox.host}; ${s.sandbox.path} is mounted here`}>
              {s.sandbox.host}⇄
            </span>
          )}
          {s.user && <span>{s.user}</span>}
          {s.profile && s.profile !== "default" && <span>{s.profile}</span>}
          {s.context?.max ? <ContextBar used={s.context.used} max={s.context.max} /> : null}
          {snippet && <span className="basis-full truncate italic">“{stripAnsi(snippet)}”</span>}
        </div>
      </Link>
      <div className="shrink-0 text-right font-mono text-[13px] tabular-nums max-sm:hidden">
        <div>{costLabel(s.cost)}</div>
        <div className="text-muted-foreground text-[11px]">{tokens(s.tokens?.total)} tok</div>
      </div>
      {/* Touch only: with a keyboard `p` pins, and the star says which are. */}
      {onPin && (
        <button
          type="button"
          className={cn("relative z-10 -my-2 -mr-3 hidden size-11 shrink-0 items-center justify-center pointer-coarse:inline-flex", pinned ? "text-warning" : "text-muted-foreground")}
          aria-pressed={pinned}
          aria-label={"Pin " + (shortPath(s.project) || s.session_id.slice(0, 8))}
          onClick={() => onPin(s.session_id)}
        >
          <Star className={cn("size-4", pinned && "fill-current")} />
        </button>
      )}
    </div>
  );
});

// A session that wants a person: its row, what it is asking, and the box for
// answering it — one line, since that is what a pty submit is. The one-tap
// answers are the commonest replies: Allow/Deny for a permission menu (pressing
// the key the harness's own menu names), Continue for a turn that ended.
export function WantingRow({ s, now, picked, onPick, onDismiss }: { s: Session; now: number; picked: boolean; onPick: (id: string) => void; onDismiss: () => void }) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const post = async (verb: string, body: object, label?: string) => {
    setBusy(true);
    try {
      const done = await act(verb, s.session_id, body);
      toast.success(done.message || label || "Sent");
      return true;
    } catch (e) {
      // The same stale prompt the session page can hold: drop it here too.
      if (verb === "answer" && isNotAsking(e)) {
        toast.message("Already answered", { description: "That prompt was no longer waiting." });
        dropPrompt(s.session_id);
        return false;
      }
      toast.error(String((e as Error).message || e));
      return false;
    } finally {
      setBusy(false);
    }
  };
  // A picture pasted or picked into the box reaches an agent on a machine you are only
  // sshed into: the bytes land in a file over there and the box gets its path,
  // which is how every one of these agents reads an image.
  const attach = (file: File) => {
    const reader = new FileReader();
    reader.onerror = () => toast.error("Could not read that image");
    reader.onload = async () => {
      try {
        const res = await ask("/api/act/image/" + encodeURIComponent(s.session_id), {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ data: String(reader.result) }),
        });
        const filed = await res.json();
        setText((t) => t + (t && !t.endsWith(" ") ? " " : "") + filed.path + " ");
        toast.success("Image filed on that machine");
      } catch (err) {
        toast.error(String((err as Error).message || err));
      }
    };
    reader.readAsDataURL(file);
  };
  const onPaste = (e: React.ClipboardEvent<HTMLInputElement>) => {
    const picture = Array.from(e.clipboardData?.items ?? []).find((i) => i.type?.startsWith("image/"));
    const file = picture?.getAsFile();
    if (!file) return;
    e.preventDefault();
    attach(file);
  };
  const asking = s.running && s.state === "asking";
  return (
    <div className="relative border-t first:border-t-0">
      <SessionRow s={s} now={now} selected={false} picked={picked} pinned={false} fresh={false} onPick={onPick} className="pr-10 sm:pr-10 pointer-coarse:pr-12" />
      <Button variant="ghost" size="icon-xs" className="text-muted-foreground absolute top-2 right-2 z-10 pointer-coarse:top-0 pointer-coarse:right-0 pointer-coarse:size-11" onClick={onDismiss} title="Dismiss until its state changes" aria-label="Dismiss until its state changes">
        <X />
      </Button>
      {asking && s.asking_for && (
        <div className="px-4 pb-2 sm:pl-12">
          {s.asking_question ? (
            <p className="bg-warning/5 border-warning/30 rounded-md border px-2.5 py-1.5 text-sm">
              {s.asking_for}
              <span className="text-muted-foreground block text-xs">A question with choices — pick an answer in its terminal or session page.</span>
            </p>
          ) : (
            <code className="scroll-cue block max-h-64 rounded-md border px-2.5 py-1.5 font-mono text-xs break-words whitespace-pre-wrap">{s.asking_for}</code>
          )}
        </div>
      )}
      {canAct(s) && s.running && (
        <form
          className="touch-targets flex flex-wrap gap-1.5 px-3 pb-3 sm:pl-12 pointer-coarse:gap-3"
          onSubmit={async (e) => {
            e.preventDefault();
            if (text.trim() && (await post("send", { text: text.trim() }))) setText("");
          }}
        >
          {asking && ANSWERABLE.has(s.provider) && !s.asking_question && (
            <>
              <Button type="button" size="sm" className="max-sm:flex-1" disabled={busy} onClick={() => post("answer", { choice: "allow" }, "Allowed")}>
                <Check /> Allow
              </Button>
              <Button type="button" size="sm" variant="outline" className="max-sm:flex-1" disabled={busy} onClick={() => post("answer", { choice: "deny" }, "Denied")}>
                <X /> Deny
              </Button>
            </>
          )}
          {s.state === "waiting" && (
            <Button type="button" size="sm" variant="outline" className="max-sm:flex-1" disabled={busy} onClick={() => post("send", { text: "continue" })}>
              Continue
            </Button>
          )}
          {/* Together, so a phone never wraps Send away from the box it sends. */}
          <div className="flex min-w-40 flex-1 gap-1.5 max-sm:basis-full">
            <div className="relative min-w-0 flex-1">
              <Input value={text} onChange={(e) => setText(e.target.value)} onPaste={onPaste} maxLength={4000} placeholder="Answer this session…" className="h-7 pr-7 text-[13px] pointer-coarse:pr-11" />
              <label
                className="text-muted-foreground hover:text-foreground focus-within:ring-ring absolute inset-y-0 right-0 grid w-7 cursor-pointer place-items-center rounded-lg focus-within:ring-2 pointer-coarse:w-11"
                title="Attach a picture, or paste one into the box"
              >
                <ImageUp className="size-3.5 pointer-coarse:size-4" aria-hidden />
                <input
                  type="file"
                  accept="image/*"
                  className="sr-only"
                  aria-label="Attach a picture"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    // Cleared, so picking the same picture again is a change.
                    e.target.value = "";
                    if (file) attach(file);
                  }}
                />
              </label>
            </div>
            <Button type="submit" size="sm" disabled={busy}>
              <SendHorizontal /> <span className="max-sm:sr-only">Send</span>
            </Button>
          </div>
        </form>
      )}
    </div>
  );
}
