import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useLocation } from "wouter";
import { Bell, BellOff, FileSearch, ListChecks, Play, Search, SlidersHorizontal } from "lucide-react";
import { CAN_ACT, canAct, withToken } from "@/lib/config";
import { money } from "@/lib/format";
import { readSeen } from "@/lib/seen";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Kbd } from "@/components/ui/kbd";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { AppShell } from "@/components/app-shell";
import { StateDot } from "@/components/status";
import { POLL_EVERY, useSessions, useStored, useTabs, useTick } from "@/hooks/use-live";
import type { Session } from "@/lib/types";
import { SessionRow, WantingRow } from "./rows";
import { Quota } from "./quota";
import { ProviderStatus } from "./provider-status";
import { Launcher } from "./launcher";
import { HostBanners } from "./host-banners";
import { Tabs } from "./tabs";
import { FindResults, type Find } from "./find-results";
import { BulkBar } from "./bulk-bar";
import { searchTranscripts, useTranscriptSearch } from "./use-transcript-search";
import { useWantingNotifications } from "./use-wanting-notifications";

// How many rows are drawn at once, one chunk more per click: drawing eight
// hundred is seconds on a phone, on load and again at every filter change.
const CHUNK = 100;

type Sort = "recent" | "cost" | "tokens" | "context";
const SORTS: [Sort, string][] = [["recent", "Recent"], ["cost", "Cost"], ["tokens", "Tokens"], ["context", "Context"]];
// Every order is descending: each is a "which is the most" question.
const share = (s: Session) => (s.context?.max ? s.context.used / s.context.max : -1);
const ORDER: Record<Sort, (a: Session, b: Session) => number> = {
  recent: (a, b) => String(b.last_active).localeCompare(String(a.last_active)),
  cost: (a, b) => (Number(b.cost?.total) || 0) - (Number(a.cost?.total) || 0),
  tokens: (a, b) => (Number(b.tokens?.total) || 0) - (Number(a.tokens?.total) || 0),
  // No window reported sorts last, not as empty.
  context: (a, b) => share(b) - share(a),
};

const matches = (s: Session, needle: string) => {
  if (!needle) return true;
  const hay = [s.project, s.title, s.model, s.harness, s.branch, s.provider, s.session_id, s.user, s.state].filter(Boolean).join(" ").toLowerCase();
  return needle.split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
};

const typing = (t: EventTarget | null) =>
  t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|SELECT|TEXTAREA)$/.test(t.tagName));

// What the reader chose, kept across reloads. Not the bulk selection — a mark
// that survived a reload could act on a session nobody remembers choosing —
// and not the bell, whose permission belongs to the browser.
type Prefs = { filter: string; sort: Sort; running: boolean; pins: string[]; dismissed: Record<string, string> };
const DEFAULT_PREFS: Prefs = { filter: "", sort: "recent", running: false, pins: [], dismissed: {} };

export function DashboardPage() {
  const { sessions, feed } = useSessions();
  // Here rather than in the tab bar, so the palette lists the same tabs.
  const { tabs } = useTabs(5000);
  const [prefs, setPrefs] = useStored<Prefs>("cctop-dash", DEFAULT_PREFS, (v): v is Prefs => !!v && typeof v === "object");
  // Held across renders so `p.pins` and the rest keep their identity until the
  // stored prefs change, which is what the memos below key on.
  const p = useMemo(() => ({ ...DEFAULT_PREFS, ...prefs }), [prefs]);
  const update = (patch: Partial<Prefs>) => setPrefs({ ...p, ...patch });
  const [filterText, setFilterText] = useState(p.filter);
  const filter = filterText.trim().toLowerCase();
  const searchHits = useTranscriptSearch(filter);
  const [find, setFind] = useState<Find | null>(null);
  const [pickedRaw, setPicked] = useState<Set<string>>(new Set());
  const [selId, setSelId] = useState<string | null>(null);
  const [drawn, setDrawn] = useState(CHUNK);
  // A phone's rows are for opening; marking and pinning them is a mode.
  const [editing, setEditing] = useState(false);
  const { notify, pushing, toggle: toggleNotify } = useWantingNotifications(sessions);
  const filterRef = useRef<HTMLInputElement>(null);
  const [, navigate] = useLocation();
  const now = useTick();

  const pins = useMemo(() => new Set(p.pins), [p.pins]);
  const seen = readSeen();
  const all = useMemo(() => sessions ?? [], [sessions]);
  const byId = useMemo(() => new Map(all.map((s) => [s.session_id, s])), [all]);

  const shown = all
    .filter((s) => matches(s, filter) || searchHits.has(s.session_id))
    .filter((s) => !p.running || s.running)
    .sort(ORDER[p.sort] ?? ORDER.recent);
  // Live sessions only, and a dismissal holds only for the state it was made
  // in: a session that starts wanting something new is back.
  const wanting = shown.filter((s) => s.running && (s.state === "waiting" || s.state === "asking" || s.state === "error") && p.dismissed[s.session_id] !== s.state);
  const rest = shown.filter((s) => !wanting.includes(s)).sort((a, b) => Number(pins.has(b.session_id)) - Number(pins.has(a.session_id)));

  // The tab title announces the count: the page cannot ring a bell from a
  // background tab, and the title asks no permission.
  useEffect(() => {
    document.title = wanting.length ? `(${wanting.length}) cctop` : "cctop";
  }, [wanting.length]);

  // Marks hold while their sessions exist, not while they are shown: a mark
  // whose session has gone is dropped here rather than acted on.
  const picked = useMemo(
    () => (sessions ? new Set([...pickedRaw].filter((id) => byId.has(id))) : pickedRaw),
    [pickedRaw, byId, sessions],
  );

  const togglePick = useCallback((id: string) => setPicked((cur) => {
    const next = new Set(cur);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  }), []);

  // One function for the page's life, as `togglePick` is: the rows are memoised
  // on it. What it does needs the stored prefs, so that part is kept current.
  const pinNow = useRef<(id: string) => void>(() => {});
  useEffect(() => {
    pinNow.current = (id) => update({ pins: pins.has(id) ? p.pins.filter((x) => x !== id) : [...p.pins, id] });
  });
  const togglePin = useCallback((id: string) => pinNow.current(id), []);

  const openFind = async () => {
    const q = filterText.trim();
    if (!q) return filterRef.current?.focus();
    if (q.length < 3) return setFind({ q, hits: [], error: "Three characters or more to search transcripts." });
    setFind({ q, hits: null });
    try {
      setFind({ q, hits: await searchTranscripts(q) });
    } catch (e) {
      setFind({ q, hits: [], error: String((e as Error).message || e) });
    }
  };

  // After the render, not in the key handler: the row a key moved to may be one
  // that same key had drawn.
  useEffect(() => {
    if (selId) document.querySelector(`[data-id="${CSS.escape(selId)}"]`)?.scrollIntoView({ block: "nearest" });
  }, [selId]);

  // --- keys ------------------------------------------------------------------
  const listed = find ? [] : [...wanting, ...rest];
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "/" && !typing(e.target)) {
        e.preventDefault();
        filterRef.current?.focus();
        filterRef.current?.select();
        return;
      }
      if (typing(e.target)) return;
      const move = (dir: number) => {
        e.preventDefault();
        if (!listed.length) return;
        const at = listed.findIndex((s) => s.session_id === selId);
        const to = at < 0 ? (dir > 0 ? 0 : listed.length - 1) : Math.min(listed.length - 1, Math.max(0, at + dir));
        setSelId(listed[to].session_id);
        setDrawn((n) => Math.max(n, to + 1 - wanting.length));
      };
      if (e.key === "j" || e.key === "ArrowDown") move(1);
      else if (e.key === "k" || e.key === "ArrowUp") move(-1);
      else if (e.key === "Enter" && selId && !/^(A|BUTTON)$/.test((e.target as HTMLElement).tagName)) {
        e.preventDefault();
        navigate("/session/" + encodeURIComponent(selId));
      } else if (e.key === "p" && selId) {
        togglePin(selId);
      } else if (e.key === "x" && selId && canAct(byId.get(selId))) togglePick(selId);
      else if (e.key === "Escape") {
        if (find) setFind(null);
        else setSelId(null);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  });

  const today = all.reduce((sum, s) => sum + (s.cost?.today || 0), 0);
  // Rolling, as the TUI's $/1H is: the clock hour reads $0 a minute past :00.
  const hour = all.reduce((sum, s) => sum + (s.cost?.last_hour || 0), 0);
  const running = all.filter((s) => s.running).length;
  const dot = feed === "live" ? "working" : feed === "polling" ? "waiting" : sessions ? "error" : "idle";
  const word = feed === "live" ? "live" : feed === "polling" ? "polling" : sessions ? "reconnecting…" : "connecting…";
  const isFresh = (s: Session) => {
    const at = seen[s.session_id]?.at;
    return at !== undefined && at > 0 && Date.parse(s.last_active ?? "") > at;
  };

  return (
    <AppShell
      live={{ sessions, tabs }}
      right={
        <div className="hidden items-baseline gap-4 font-mono text-sm md:flex">
          <span className="whitespace-nowrap"><b className="font-semibold">{money(today)}</b> <span className="text-muted-foreground font-sans text-[11px] tracking-wider uppercase">today</span></span>
          <span className="whitespace-nowrap max-lg:hidden"><b className="font-semibold">{money(hour)}</b> <span className="text-muted-foreground font-sans text-[11px] tracking-wider uppercase">last 60 min</span></span>
        </div>
      }
    >
      {/* On a compact screen this whole column scrolls, controls and all: held
          in place, they and an open terminal leave the list no room. */}
      <div className="flex min-h-0 flex-1 flex-col compact:overflow-y-auto">
      <div className="shrink-0 space-y-2.5 px-3 pt-3 sm:px-4">
        {/* The header has no room for these below md. */}
        <div className="text-muted-foreground flex flex-wrap items-center gap-x-1 text-xs md:hidden">
          <StateDot state={dot} className="mr-1 sm:hidden" />
          {feed !== "live" && <span className="sm:hidden">{word} ·</span>}
          <b className="text-foreground font-mono font-semibold">{money(today)}</b> today · <b className="text-foreground font-mono font-semibold">{money(hour)}</b> last 60 min
          <span className="sm:hidden">· {running} running</span>
        </div>
        <Quota />
        <HostBanners />
        <ProviderStatus />
        {/* A phone has these tabs under Workspace, a full screen each. */}
        <div className="space-y-2.5 max-sm:hidden"><Tabs tabs={tabs} /></div>
        <div className="touch-targets flex flex-wrap items-center gap-2 max-sm:flex-nowrap">
          <div className="relative min-w-52 flex-1 max-sm:min-w-0">
            <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2" />
            <Input
              ref={filterRef}
              value={filterText}
              onChange={(e) => {
                setFilterText(e.target.value);
                update({ filter: e.target.value });
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  openFind();
                } else if (e.key === "Escape") {
                  setFilterText("");
                  update({ filter: "" });
                  (e.target as HTMLInputElement).blur();
                }
              }}
              placeholder="Filter on project, model, branch, title…"
              enterKeyHint="search"
              className="h-8 pl-8"
              spellCheck={false}
              title="Type to filter · Enter to search every transcript"
            />
          </div>
          <Button variant="outline" size="sm" className="max-sm:hidden" onClick={openFind} title="Search every transcript for the filter text">
            <FileSearch /> Search transcripts
          </Button>
          <Button variant={p.running ? "secondary" : "outline"} size="sm" className="max-sm:hidden" aria-pressed={p.running} onClick={() => update({ running: !p.running })}>
            <Play /> Running
          </Button>
          <Button variant={notify ? "secondary" : "outline"} size="sm" className="max-sm:hidden" aria-pressed={notify} onClick={toggleNotify} title={pushing ? "This device is notified even with the page closed" : "Notify when a session starts waiting on you"}>
            {notify ? <Bell /> : <BellOff />} Notify
          </Button>
          <Select value={p.sort} onValueChange={(v) => update({ sort: v as Sort })}>
            <SelectTrigger size="sm" className="w-28 max-sm:hidden" aria-label="Order the table">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {SORTS.map(([v, label]) => <SelectItem key={v} value={v}>{label}</SelectItem>)}
            </SelectContent>
          </Select>
          {/* The same controls behind one button, where they were two rows. */}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant={p.running || editing ? "secondary" : "outline"} size="icon" className="sm:hidden" aria-label="Filter, order and notifications">
                <SlidersHorizontal />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="min-w-60">
              <DropdownMenuCheckboxItem checked={p.running} onCheckedChange={() => update({ running: !p.running })}>Running only</DropdownMenuCheckboxItem>
              <DropdownMenuCheckboxItem checked={notify} onCheckedChange={toggleNotify}>Notify me</DropdownMenuCheckboxItem>
              <DropdownMenuSeparator />
              <DropdownMenuLabel className="text-muted-foreground text-xs font-normal">Order</DropdownMenuLabel>
              <DropdownMenuRadioGroup value={p.sort} onValueChange={(v) => update({ sort: v as Sort })}>
                {SORTS.map(([v, label]) => <DropdownMenuRadioItem key={v} value={v}>{label}</DropdownMenuRadioItem>)}
              </DropdownMenuRadioGroup>
              <DropdownMenuSeparator />
              <DropdownMenuItem disabled={!filter} onSelect={openFind}><FileSearch /> Search transcripts for the filter</DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() => {
                  if (editing) setPicked(new Set());
                  setEditing(!editing);
                }}
              >
                <ListChecks /> {editing ? "Done selecting" : "Select and pin…"}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <Launcher sessions={all} />
        </div>
      </div>

      <div data-rows="" data-editing={editing || undefined} className="min-h-0 flex-1 overflow-y-auto px-3 pt-3 pb-4 sm:px-4 compact:flex-none compact:overflow-visible">
        {find ? (
          <FindResults find={find} byId={byId} now={now} onClose={() => setFind(null)} />
        ) : (
          <>
            {wanting.length > 0 && (
              <section className="border-warning/60 bg-card mb-4 overflow-hidden rounded-xl border shadow-xs">
                <h2 className="text-warning px-4 pt-3 pb-1 text-xs font-semibold tracking-wider uppercase">
                  {wanting.length === 1 ? "1 session needs you" : `${wanting.length} sessions need you`}
                </h2>
                {wanting.map((s) => (
                  <WantingRow
                    key={s.session_id}
                    s={s}
                    now={now}
                    picked={picked.has(s.session_id)}
                    onPick={togglePick}
                    onDismiss={() => update({ dismissed: { ...p.dismissed, [s.session_id]: s.state } })}
                  />
                ))}
              </section>
            )}
            <section className="bg-card overflow-hidden rounded-xl border shadow-xs" role="list">
              {sessions === null ? (
                <div className="text-muted-foreground p-10 text-center text-sm">Waiting for the first refresh…</div>
              ) : !shown.length ? (
                <div className="text-muted-foreground p-10 text-center text-sm" data-rendered="">
                  {all.length ? "Nothing matches that filter." : "No sessions yet."}
                </div>
              ) : (
                rest.slice(0, drawn).map((s) => (
                  <SessionRow
                    key={s.session_id}
                    s={s}
                    now={now}
                    selected={selId === s.session_id}
                    picked={picked.has(s.session_id)}
                    pinned={pins.has(s.session_id)}
                    fresh={isFresh(s)}
                    snippet={searchHits.get(s.session_id)}
                    onPick={togglePick}
                    onPin={togglePin}
                  />
                ))
              )}
              {rest.length > drawn && (
                <button type="button" onClick={() => setDrawn(drawn + CHUNK)} className="text-muted-foreground hover:text-primary w-full border-t px-4 py-2.5 text-left text-xs">
                  Show {Math.min(CHUNK, rest.length - drawn)} more sessions — {rest.length - drawn} not drawn
                </button>
              )}
            </section>
          </>
        )}
      </div>
      </div>

      {CAN_ACT && picked.size > 0 && <BulkBar picked={picked} byId={byId} onClear={() => setPicked(new Set())} />}

      <footer className="touch-targets text-muted-foreground flex max-sm:hidden shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t px-3 py-1.5 text-xs sm:px-4 pointer-coarse:py-0">
        <span
          className="flex items-center gap-1.5"
          title={
            feed === "polling"
              ? `The live stream is not getting through — a quick tunnel does not carry it — so the table is fetched every ${POLL_EVERY / 1000} seconds instead. It goes back to live on its own.`
              : undefined
          }
        >
          <StateDot state={dot} />
          {word}
        </span>
        <span>
          {all.length} sessions · {running} running{shown.length !== all.length ? ` · ${shown.length} shown` : ""}
        </span>
        <span className="flex-1" />
        <span className="hidden lg:inline">
          <Kbd>j</Kbd>/<Kbd>k</Kbd> select · <Kbd>Enter</Kbd> opens · <Kbd>p</Kbd> pins{CAN_ACT && <> · <Kbd>x</Kbd> marks</>} · <Kbd>/</Kbd> filters
        </span>
        <a className="hover:text-foreground underline-offset-2 hover:underline" href={withToken("/insight/optimize")}>optimize</a>
        <a className="hover:text-foreground underline-offset-2 hover:underline" href={withToken("/insight/compare")}>compare</a>
      </footer>
    </AppShell>
  );
}
