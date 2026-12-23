import { useCallback, useContext, useEffect, useRef, useState } from "react";
import { getJson } from "@/lib/api";
import { oneAtATime } from "@/lib/one-at-a-time";
import type { Chat, Turn } from "@/lib/types";
import { ChatSignal } from "./chat-signal";

/** How often a running conversation is fetched while the event stream is not getting through. */
const FALLBACK_EVERY = 10_000;

// The conversation, as the server pages it out.
//
// Every turn carries `seq`, its transcript-wide number, and that is the only
// name that stays true across a poll (which re-reads the tail) and a page-back
// (which prepends older turns) — so turns are merged by seq, fresh copy wins,
// and seq is what DOM ids, deep links and the find box use.
//
// Once something is held, a poll asks only for what it lacks: `since` the
// stamp of the transcript as last read (nothing at all comes back if it has
// not moved) and `after` the newest held turn (which a landing tool result
// changes) and anything after it.
//
// With `agent`, the same for one subagent's own conversation, whose seqs are
// its own file's — never mixed with the main conversation's.
export function useChat(id: string, running: boolean, agent?: string) {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [meta, setMeta] = useState<Pick<Chat, "supported" | "note" | "earlier"> | null>(null);
  const [error, setError] = useState("");
  const stamp = useRef<string | null>(null);
  const held = useRef<Turn[]>([]);

  const merge = useCallback((fresh: Turn[]) => {
    const bySeq = new Map(fresh.map((t) => [t.seq, t]));
    const next = held.current.filter((t) => !bySeq.has(t.seq)).concat(fresh).sort((a, b) => a.seq - b.seq);
    held.current = next;
    setTurns(next);
  }, []);

  // Written as a promise chain rather than an async body so that every state
  // update visibly sits in a callback that runs once the read lands: the
  // effects below call this on mount, and React's lint takes a setState in an
  // async function's own body for one made synchronously in the effect.
  const read = useCallback(() => {
    const newest = held.current.length ? held.current[held.current.length - 1].seq : null;
    const narrow = stamp.current !== null && newest !== null;
    const scope = agent ? { agent } : {};
    return getJson<Chat>("/api/chat/" + encodeURIComponent(id), narrow ? { ...scope, since: stamp.current, after: newest } : agent ? scope : undefined)
      .then((chat) => {
        if (chat.stamp) stamp.current = chat.stamp;
        setError("");
        if (chat.unchanged) return;
        if (!narrow) setMeta({ supported: chat.supported, note: chat.note, earlier: chat.earlier });
        merge(chat.turns ?? []);
      })
      .catch((e) => setError(String((e as Error).message || e)));
  }, [id, agent, merge]);
  // One read out at a time: a machine slow to answer must not be asked again
  // on every mark and tick, each holding one of the server's connections.
  const gate = useRef<{ read: typeof read; go: typeof read } | null>(null);
  const refresh = useCallback(() => {
    if (gate.current?.read !== read) gate.current = { read, go: oneAtATime(read) };
    return gate.current.go();
  }, [read]);

  // Turns the transcript holds before everything fetched: the seq of the
  // oldest held turn is exactly the count of what came before it.
  const earlier = turns.length ? turns[0].seq : meta?.earlier ?? 0;

  const loadEarlier = useCallback(async () => {
    const first = held.current.length ? held.current[0].seq : 0;
    if (!first) return;
    const chat = await getJson<Chat>("/api/chat/" + encodeURIComponent(id), agent ? { agent, before: first } : { before: first });
    merge(chat.turns ?? []);
  }, [id, agent, merge]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  // Followed by the session stream's `chat` mark, which moves when the
  // transcript does: a quiet session costs nothing, and a busy one is read
  // as soon as the server notices rather than on the next five-second tick.
  // The read is narrowed by `since`, so a mark that moved for some other
  // conversation in the same file (a sibling subagent) comes back empty.
  const { mark, live } = useContext(ChatSignal);
  useEffect(() => {
    if (mark !== null) refresh();
  }, [mark, refresh]);

  // Polled only while the stream is not getting through and the session runs
  // — not the once-read report, which would poll a stopped session forever or
  // never follow one that started. One last read on stopping: the final turns
  // can postdate the last read.
  const wasRunning = useRef(running);
  useEffect(() => {
    if (wasRunning.current && !running) refresh();
    wasRunning.current = running;
    if (!running || live) return;
    const t = setInterval(refresh, FALLBACK_EVERY);
    return () => clearInterval(t);
  }, [running, live, refresh]);

  return { turns, meta, error, earlier, loadEarlier, refresh, held };
}
