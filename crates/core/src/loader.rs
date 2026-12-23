//! Loading pipeline: discover sessions, extract data in parallel, annotate.

use crate::cache::Store;
use crate::fingerprint;
use crate::pricing::{Plan, Provider};
use crate::proc;
use crate::session::{self, ContextUsage, Session, SessionData};
use crate::settings::Window;
use crate::util;
use chrono::Utc;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Half-life for the token- and cost-rate exponential moving averages. Short
/// enough to react to a burst, long enough not to jitter between refreshes.
const EMA_HALF_LIFE_MS: f64 = 10_000.0;

/// Cores an aggregate CPU reading is measured against.
///
/// A process's CPU% is measured against one core, so summing the agents on a
/// 128-core machine reads 9000% — a true number answering a question nobody
/// asked, and one the sparkline beside it cannot draw, since that is scaled to
/// 100. Divided by the cores available it becomes the share of the machine,
/// which is what a summary line is for. The per-row `CPU%` column keeps the
/// per-core reading, because "this agent is using a whole core" is exactly what
/// you want from a row and htop spells it the same way.
///
/// `available_parallelism` rather than a physical core count, so a container
/// with a CPU quota is measured against what it may actually use.
static CORES: std::sync::LazyLock<f32> = std::sync::LazyLock::new(|| {
    std::thread::available_parallelism().map_or(1.0, |n| n.get() as f32)
});

/// Per-session state carried across refreshes to derive rates.
#[derive(Debug, Clone)]
struct RateState {
    ts_ms: i64,
    tokens: u64,
    cost: f64,
    ema_tokens: f64,
    ema_cost: f64,
}

/// Threads used for background re-extraction.
///
/// Rayon defaults to one per core, which is right when someone is waiting for the
/// first table and wrong forever after: it turns each refresh into a spike across
/// every core, so the machine alternates between idle and fully committed. A
/// monitor should hum rather than stampede, so background walks get a quarter of
/// the machine and take proportionally longer, which nobody is waiting on.
fn gentle_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get() / 4)
        .unwrap_or(2)
        .clamp(2, 4)
}

/// One session's tail reading, as [`Loader`] keeps it between walks.
type Tail = (
    session::ActivityState,
    String,
    Option<crate::hook::Permission>,
);

/// Remote reads under way at once. Each is mostly a wait, and an ssh process;
/// the requests come one per row the selection crosses, so something has to cap
/// them.
const REMOTE_THREADS: usize = 4;

fn pool(threads: usize, name: &'static str) -> Option<rayon::ThreadPool> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(move |i| format!("cctop-{name}-{i}"))
        // Without one, rayon aborts the process when a spawned job panics. The
        // panic hook has recorded it by now, and all that is lost is an answer.
        .panic_handler(|_| {})
        .build()
        .ok()
}

#[derive(Default)]
pub struct Loader {
    /// Behind an `Arc` so a parse can be handed to a pool thread — see
    /// [`Self::store_shared`]. The `OnceLock` stays because the store is only
    /// worth its disk read once a walk actually asks for it.
    store: OnceLock<Arc<Store>>,
    /// Small pool for background extraction; `None` if one can't be built, which
    /// just means falling back to rayon's default.
    gentle: Option<rayon::ThreadPool>,
    /// The pool for reads another machine answers, built when there is one. Not
    /// `gentle`: every full walk needs a thread of that, and a far side slow to
    /// answer held them all.
    remote: OnceLock<Option<rayon::ThreadPool>>,
    collector: proc::Collector,
    rates: HashMap<String, RateState>,
    /// Last known-good context reading, so a tail read that misses doesn't
    /// blank the CTX% column for a frame.
    context_cache: HashMap<String, ContextUsage>,
    /// What a session's tail said — activity state, last tool, permission
    /// mode — so a walk re-reads only the transcripts that can still change.
    ///
    /// The permission mode is kept with the rest because a row rebuilt from
    /// this cache starts without one: it used to come back blank on every full
    /// walk after the first, and every stopped Claude session flipped from its
    /// mode to none at once, which on a machine with hundreds of them was
    /// hundreds of rows resent to every open page for a change that was not
    /// one.
    tail_cache: HashMap<String, Tail>,
    /// The corpus reading the rows in `walked` were built from.
    corpus: fingerprint::Snapshot,
    /// The last full walk's rows, so a walk the corpus says nothing changed for
    /// has something to serve instead of repeating itself.
    ///
    /// Held here rather than left to the caller because this is the only layer
    /// that knows the reading they correspond to, and a caller passing back rows
    /// from some other moment is precisely the mixture the fingerprint exists to
    /// prevent.
    walked: Option<Vec<Session>>,
}

fn spawn_on(pool: Option<&rayon::ThreadPool>, job: impl FnOnce() + Send + 'static) {
    match pool {
        Some(pool) => pool.spawn(job),
        None => {
            std::thread::spawn(job);
        }
    }
}

impl Loader {
    pub fn new() -> Self {
        Loader {
            store: OnceLock::new(),
            gentle: pool(gentle_threads(), "extract"),
            remote: OnceLock::new(),
            collector: proc::Collector::new(),
            rates: HashMap::new(),
            context_cache: HashMap::new(),
            tail_cache: HashMap::new(),
            corpus: fingerprint::Snapshot::default(),
            walked: None,
        }
    }

    /// How the last walk matched processes to sessions. See `cctop why`.
    pub fn attributions(&self) -> &[crate::proc::Attribution] {
        self.collector.attributions()
    }

    /// Hand on what the agents' own hooks reported about where they run.
    /// See [`Collector::set_hook_claims`](crate::proc::Collector::set_hook_claims).
    pub fn set_hook_claims(&mut self, claims: std::collections::HashMap<String, Vec<u32>>) {
        self.collector.set_hook_claims(claims);
    }

    pub fn store(&self) -> &Store {
        self.store.get_or_init(|| Arc::new(Store::new()))
    }

    /// The store as a shared handle, for work sent off this thread.
    ///
    /// [`Self::gently`] borrows the loader, so anything it runs can already
    /// reach `store()`. A job that outlives the borrow — a parse reporting back
    /// over a channel instead of returning — needs the `Arc`.
    pub fn store_shared(&self) -> Arc<Store> {
        self.store.get_or_init(|| Arc::new(Store::new())).clone()
    }

    /// Run `job` on the background pool, or inline when there isn't one.
    ///
    /// Anything that fans out across every session on disk belongs here rather
    /// than on rayon's default pool: the reason [`gentle_threads`] exists is
    /// that a monitor should not seize the machine to do work nobody is
    /// blocking on, and a transcript scan is exactly that kind of work.
    pub fn gently<R: Send>(&self, job: impl FnOnce() -> R + Send) -> R {
        match self.gentle.as_ref() {
            Some(pool) => pool.install(job),
            None => job(),
        }
    }

    /// Run `job` on the background pool without waiting for it.
    ///
    /// [`Self::gently`] blocks the caller, which is wrong for work whose result
    /// is reported out of band: a slow read on the worker's request loop
    /// delays everything queued behind it, so the job goes to the pool and its
    /// answer travels a channel instead. No pool means a plain thread — the
    /// fallback is "somewhere else", never "on the request loop".
    pub fn gently_spawn(&self, job: impl FnOnce() + Send + 'static) {
        spawn_on(self.gentle.as_ref(), job);
    }

    /// [`Self::gently_spawn`] for a job that waits on another machine.
    pub fn remotely_spawn(&self, job: impl FnOnce() + Send + 'static) {
        let pool = self.remote.get_or_init(|| pool(REMOTE_THREADS, "remote"));
        spawn_on(pool.as_ref(), job);
    }

    /// Discover, extract, and annotate every session.
    pub fn load(&mut self, plan: Plan) -> Vec<Session> {
        // The CLI's caller is always waiting on the result.
        self.load_progressive(plan, true, |_| {}, |_| {})
    }

    /// One session and the process running it, without reading any transcript
    /// through.
    ///
    /// For a caller with somebody waiting on a single row: [`Self::load`] reads
    /// and prices every transcript of every agent on the machine, which on a
    /// cold cache is minutes. This lists one provider's, and costs, context and
    /// last tool are left unread.
    pub fn find(&mut self, provider: Provider, id: &str) -> Option<Session> {
        let mut sessions = session::list_for(provider);
        self.attach_processes(&mut sessions);
        sessions.into_iter().find(|s| s.session_id == id)
    }

    /// Discover sessions first, then report each fully annotated row as soon as
    /// its transcript finishes loading. Callbacks run on the loader worker and
    /// Rayon threads respectively, so they must stay cheap and non-blocking.
    pub fn load_progressive<D, A>(
        &mut self,
        plan: Plan,
        eager: bool,
        on_discovered: D,
        on_annotated: A,
    ) -> Vec<Session>
    where
        D: FnOnce(&[Session]),
        A: Fn(&Session) + Sync,
    {
        let _span = crate::trace::span("walk");

        // Nothing below this can produce a different table while the corpus is
        // byte-for-byte what the last walk read, so ask that question first and
        // in stat calls only. What it buys is discovery, every tail read and
        // every extraction — four fifths of a warm walk on a hundred-session
        // machine — and what it costs on a miss is one stat per file, which
        // discovery was going to pay anyway.
        //
        // Read only once there is a previous walk to serve, because otherwise
        // the answer cannot be used: `cctop --list`, `--json`, `mcp` and `why`
        // walk exactly once and exit, and a reading taken for them would be pure
        // cost. The TUI and `serve` pay it from their second walk onwards, which
        // is the first one that could have been skipped.
        let now = util::now_ms();
        let corpus = self
            .walked
            .is_some()
            .then(fingerprint::compute_corpus_fingerprint);
        if let Some(corpus) = &corpus {
            let verdict = self.corpus.decide(corpus, now);
            crate::trace::fact("corpus", format!("{verdict:?}"));
            if verdict != fingerprint::Verdict::Recompute
                && let Some(sessions) = self.without_walking(plan)
            {
                on_discovered(&sessions);
                return sessions;
            }
        }

        let mut sessions = session::list_all();

        // Process state and labels are cheap enough to include in the first
        // visible rows; transcript tails and full extraction can follow.
        {
            let _span = crate::trace::span("walk.processes");
            self.attach_processes(&mut sessions);
        }
        self.abbreviate(&mut sessions);
        on_discovered(&sessions);

        self.attach_tail_state(&mut sessions, eager);
        let store = self.store();

        // Extraction dominates wall time on large transcripts, and each session
        // is independent, so fan out across cores and publish rows individually
        // instead of withholding the entire table for the slowest transcript.
        //
        // How wide to fan out depends on who is waiting: the first table should
        // arrive as fast as the machine allows, while a background refresh that
        // nobody asked for should not seize every core to do it.
        let step = |s: &mut Session| {
            annotate(s, &store.session_data(s), plan);
            on_annotated(s);
        };
        {
            let _span = crate::trace::span("walk.extract");
            match self.gentle.as_ref().filter(|_| !eager) {
                Some(pool) => pool.install(|| sessions.par_iter_mut().for_each(step)),
                None => sessions.par_iter_mut().for_each(step),
            }
        }

        self.update_rates(&mut sessions);

        // Recorded with the reading taken before the walk, not a fresh one: a
        // transcript appended to while this ran is then a mismatch next time,
        // which is what it should be.
        if let Some(corpus) = &corpus {
            self.corpus.recorded(corpus, now);
        }
        self.walked = Some(sessions.clone());

        sessions
    }

    /// The last walk's rows with the live ones read again.
    ///
    /// Processes too: a corpus is unchanged by an agent *exiting* — the
    /// transcript it leaves behind is the file it had already written — and a
    /// monitor that went on showing a dead process as running would be worse
    /// than a slow one. And the live rows' figures, because a walk is deferred
    /// precisely while they are being written: the rows as last walked are
    /// older than what the light refreshes since have shown, and serving those
    /// sent a busy row's cost and tokens backwards until the next refresh.
    fn without_walking(&mut self, plan: Plan) -> Option<Vec<Session>> {
        let mut sessions = self.walked.clone()?;
        self.refresh_live(plan, &mut sessions);
        // The refresh can append a row for an agent whose transcript does not
        // exist yet, and a row with no abbreviated label renders as a blank
        // cell, so the labels are re-derived here as well.
        self.abbreviate(&mut sessions);
        self.walked = Some(sessions.clone());
        Some(sessions)
    }

    /// Shorten every row's working directory against the others, so the labels
    /// stay distinguishable. Derived from the whole set at once, which is why it
    /// is a pass rather than a per-row field.
    fn abbreviate(&self, sessions: &mut [Session]) {
        let labels: Vec<String> = sessions.iter().map(|s| s.label_source.clone()).collect();
        for (s, label) in sessions.iter_mut().zip(util::abbreviate_paths(&labels)) {
            s.abbrev_label = label;
        }
    }

    /// Match processes to rows, and give a row for an agent whose transcript
    /// does not exist yet.
    ///
    /// Appends to `sessions` and never reorders or removes, which is what lets
    /// the light refresh remember liveness as a `Vec<bool>` over the rows it was
    /// given rather than as a set of keys — see [`Self::refresh_live`].
    fn attach_processes(&mut self, sessions: &mut Vec<Session>) {
        // Not a deleted conversation's, nor one only the archive has: a process
        // in its directory is in some other one, and would make the row look
        // alive.
        let found: Vec<&session::Discovered> = sessions
            .iter()
            .filter(|s| !s.leftover && !s.archived)
            .map(AsRef::as_ref)
            .collect();
        let metrics = self.collector.collect(&found);
        let mut matched = std::collections::HashSet::new();
        // One key buffer for the whole sweep: every row here needs its key only
        // to look something up, and this runs on every light refresh.
        let mut key = String::new();

        for s in sessions.iter_mut() {
            let stored = s.leftover || s.archived;
            let key = s.key_into(&mut key);
            // A stopped session has no command line to read, but its provider
            // and surface still say where it ran; without this every row that
            // is not live showed the column as unknown.
            if s.harness.is_empty() {
                s.harness = default_harness(s).into();
            }
            if let Some(pm) = metrics.get(key).filter(|_| !stored) {
                s.process = Some(pm.clone());
                s.harness = harness_from_process(s, &pm.command).into();
                matched.insert(key.to_string());
            } else if s.provider == Provider::Antigravity {
                // Open in a process with no terminal to type into. Running all
                // the same, so a resume is refused rather than put beside it.
                s.inferred_running = self.collector.held().contains(key);
            } else if s.surface == session::Surface::DesktopCowork {
                // Cowork runs in a cloud VM, so there is no local process. Recent
                // activity is the only available liveness signal; CPU and memory
                // stay unavailable by design.
                let recent = util::parse_ts(&s.last_active)
                    .map(|d| util::now_ms() - d.timestamp_millis() < 90_000)
                    .unwrap_or(false);
                s.process = recent.then(|| proc::ProcInfo {
                    command: "(cowork VM)".into(),
                    ..Default::default()
                });
            } else if s.provider == Provider::Cursor {
                // Cursor has a shared editor process rather than one process
                // per native-agent transcript. A freshly growing transcript is
                // the only trustworthy per-session liveness signal available.
                s.inferred_running = util::parse_ts(s.touched())
                    .map(|d| util::now_ms() - d.timestamp_millis() < 90_000)
                    .unwrap_or(false);
            }
        }

        // Running agents with no transcript yet still deserve a row.
        for (key, pm) in &metrics {
            if matched.contains(key) {
                continue;
            }
            let Some(orphan) = self.collector.orphans().get(key) else {
                // In particular, never turn an unattributed Codex app-server
                // PID into a synthetic session with no rollout file.
                continue;
            };
            let provider = orphan.provider;
            let cwd = orphan.cwd.clone();
            let now = Utc::now().to_rfc3339();

            let id = key.split(':').nth(1).unwrap_or(key).to_string();
            let mut s = Session::new(provider, id);
            s.started_at = now.clone();
            s.last_active = now;
            s.label_source = cwd;
            s.owner = orphan.owner.clone();
            s.process = Some(pm.clone());
            s.harness = harness_from_process(&s, &pm.command).into();
            sessions.push(s);
        }

        // Here because every path to a table passes through here — the full
        // walk, the cached one and the light refresh — and a tab is as much a
        // fact about the process as its liveness is. One listing for every
        // row, and none at all when nothing is running to be in a tab.
        let live = sessions.iter().any(|s| s.root_pid().is_some());
        let panes = match live {
            true => crate::rmux::running(),
            false => Vec::new(),
        };
        stamp_tabs(sessions, &panes, crate::hook::ancestors_of);
    }

    /// Read the last tool and context usage from transcript tails.
    ///
    /// Fanned out, because each session's tail is an independent read and there
    /// are as many as have ever been recorded. Serially this was the largest
    /// thing left in a walk once extraction was cached — 2.07s of a 3.03s run
    /// on a 2020-session machine, done one session at a time on 52 cores.
    ///
    /// Which sessions need reading is decided first, so the parallel pass
    /// borrows nothing of the loader, and the caches are folded back in
    /// afterwards. The alternative — locking them — would serialise the reads
    /// again for the sake of two maps that are only written once each.
    fn attach_tail_state(&mut self, sessions: &mut [Session], eager: bool) {
        let _span = crate::trace::span("walk.tails");
        // A stopped session's transcript cannot change, so its tail only needs
        // reading once.
        //
        // ponytail: keyed by session, not by mtime, so a stopped session whose
        // file is edited behind cctop's back keeps its old dot until it runs
        // again. Extraction still notices, so only the tail-derived fields go
        // stale; re-check the mtime here if that ever matters.
        //
        // One key buffer for both passes, below and here: this runs over every
        // session on every full walk, and each key is only ever looked up.
        let mut key = String::new();
        let wanted: Vec<Option<bool>> = sessions
            .iter()
            .map(|s| {
                let running = s.is_running();
                if !running && self.tail_cache.contains_key(s.key_into(&mut key)) {
                    return None; // already known, and it cannot have changed
                }
                Some(running || !self.context_cache.contains_key(s.key_into(&mut key)))
            })
            .collect();

        let read = || {
            sessions
                .par_iter()
                .zip(wanted.par_iter())
                .map(|(s, want)| want.map(|context| read_tail(s, context)))
                .collect::<Vec<_>>()
        };
        // Same bargain as extraction: seize the machine only when somebody is
        // waiting for the first table.
        let reads = match self.gentle.as_ref().filter(|_| !eager) {
            Some(pool) => pool.install(read),
            None => read(),
        };

        for (s, read) in sessions.iter_mut().zip(reads) {
            let key = s.key_into(&mut key);
            let Some(read) = read else {
                if let Some((state, tool, permission)) = self.tail_cache.get(key) {
                    s.activity_state = *state;
                    s.last_tool = tool.clone();
                    s.permission = *permission;
                }
                s.context = self.context_cache.get(key).copied();
                continue;
            };
            self.apply_tail(s, read, key);
        }
    }

    /// Copy one tail read onto its row and remember what it found.
    fn apply_tail(&mut self, s: &mut Session, read: TailRead, key: &str) {
        s.activity_state = read.state;
        // The transcript is the baseline, and every Claude Code session has one
        // whether or not cctop's hooks are installed. A live agent's own report
        // is fresher and outranks it, which `App::apply_reports` applies on
        // top of this.
        s.permission = read.permission;
        if s.is_running() {
            s.last_tool = read.last_tool;
        }
        if let Some(ctx) = read.context {
            self.context_cache.insert(key.to_string(), ctx);
        }
        s.context = self.context_cache.get(key).copied();
        self.tail_cache.insert(
            key.to_string(),
            (s.activity_state, s.last_tool.clone(), s.permission),
        );
    }

    /// Activity dot, last tool, and context window for one row.
    ///
    /// The single-session path, for the light refresh. The full walk reads every
    /// session at once through [`Self::attach_tail_state`].
    fn tail_state(&mut self, s: &mut Session) {
        let key = s.key();
        if !s.is_running()
            && let Some((state, tool, permission)) = self.tail_cache.get(&key)
        {
            s.activity_state = *state;
            s.last_tool = tool.clone();
            s.permission = *permission;
            s.context = self.context_cache.get(&key).copied();
            return;
        }
        let want_context = s.is_running() || !self.context_cache.contains_key(&key);
        let read = read_tail(s, want_context);
        self.apply_tail(s, read, &key);
    }

    /// Refresh only what can have moved since the last full walk.
    ///
    /// Discovery is what costs at scale: walking every provider's directories and
    /// stat-ing thousands of transcripts, nearly all of which belong to sessions
    /// that ended days ago. New sessions appear rarely compared to how often the
    /// running ones change, so the caller carries the last full result forward and
    /// pays here only for the rows that are actually moving.
    ///
    /// Returns the rows that changed, so the caller can ship those instead of
    /// copying the whole table back to the UI.
    pub fn refresh_live(&mut self, plan: Plan, sessions: &mut Vec<Session>) -> Vec<Session> {
        let _span = crate::trace::span("refresh-live");
        // A row that has just stopped changed too, and its cleared process has to
        // reach the table, so remember who was live before the process sweep.
        //
        // A flag per row rather than a set of keys, which is what this used to
        // build every two seconds: a `String` per live session, hashed, and a
        // second one per row to ask the set. `attach_processes` only appends, so
        // a row's position cannot move under us and the flag beside it is the
        // same answer for a fifteenth of the work.
        let rows_before = sessions.len();
        let was_live: Vec<bool> = sessions.iter().map(Session::is_running).collect();

        // Runs first: it can also append a row for an agent that started since the
        // last walk and has no transcript yet, and those need annotating too.
        self.attach_processes(sessions);

        let mut moved: Vec<usize> = sessions
            .iter()
            .take(rows_before)
            .zip(&was_live)
            .enumerate()
            .filter(|(_, (s, was))| s.is_running() || **was)
            .map(|(i, _)| i)
            .collect();
        // Every row the sweep appended has a process on it — that is what it is
        // appended for — so it is live by construction, and would have been
        // picked up above had the flags covered it.
        moved.extend(rows_before..sessions.len());
        {
            let store = self.store();
            for &i in &moved {
                let s = &mut sessions[i];
                annotate(s, &store.session_data(s), plan);
            }
        }
        // Separate pass: `store()` borrows self immutably, `tail_state` mutably.
        for &i in &moved {
            self.tail_state(&mut sessions[i]);
        }

        // Rates are pure arithmetic over figures already in hand, and the EMAs
        // decay with wall time, so every row still gets one.
        self.update_rates(sessions);
        moved.iter().map(|&i| sessions[i].clone()).collect()
    }

    /// Fold this refresh's deltas into each session's smoothed rates.
    fn update_rates(&mut self, sessions: &mut [Session]) {
        let now = util::now_ms();
        // `rates` is retained across walks, so its keys are genuinely owned — but
        // a key is only *written* the first time a session is seen, and this runs
        // on every tick over every row. Formatting each one into a buffer the
        // loop reuses leaves the map as it was and stops the other N of every N
        // keys from being allocated and dropped.
        let mut key = String::new();
        for s in sessions.iter_mut() {
            let key = s.key_into(&mut key);
            let tokens = s.input_tokens + s.output_tokens;
            let cost = s.total_cost.unwrap_or(0.0);

            let Some(prev) = self.rates.get_mut(key) else {
                // First sighting: no interval to measure a rate over yet.
                self.rates.insert(
                    key.to_string(),
                    RateState {
                        ts_ms: now,
                        tokens,
                        cost,
                        ema_tokens: 0.0,
                        ema_cost: 0.0,
                    },
                );
                continue;
            };

            let dt_ms = (now - prev.ts_ms) as f64;
            if dt_ms < 100.0 {
                s.tokens_per_min = prev.ema_tokens;
                s.cost_per_min = prev.ema_cost;
                continue;
            }

            let dt_min = dt_ms / 60_000.0;
            let inst_tokens = tokens.saturating_sub(prev.tokens) as f64 / dt_min;
            let inst_cost = (cost - prev.cost).max(0.0) / dt_min;
            let alpha = 1.0 - 2f64.powf(-dt_ms / EMA_HALF_LIFE_MS);

            prev.ema_tokens = alpha * inst_tokens + (1.0 - alpha) * prev.ema_tokens;
            prev.ema_cost = alpha * inst_cost + (1.0 - alpha) * prev.ema_cost;
            prev.ts_ms = now;
            prev.tokens = tokens;
            prev.cost = cost;

            s.tokens_per_min = prev.ema_tokens;
            s.cost_per_min = prev.ema_cost;
        }
    }
}

/// Infer the host application from a matched process without confusing it with
/// the model. The Codex binary may be installed under Cursor's server
/// extension directory, which does not make the running harness Cursor.
/// Everything a tail read produces for one session.
struct TailRead {
    state: session::ActivityState,
    permission: Option<crate::hook::Permission>,
    last_tool: String,
    context: Option<ContextUsage>,
}

/// Read one session's tail, borrowing nothing that the caller holds — which is
/// what lets every session be read at once.
fn read_tail(s: &Session, want_context: bool) -> TailRead {
    // Split by provider and by step: this is the dominant cost of a walk once
    // extraction is cached, and "the tails are slow" cannot say whether that is
    // reading transcript text or querying a database.
    let _by_provider = crate::trace::span(s.provider.tails_trace_name());
    let (state, permission) = {
        let _span = crate::trace::span("tails.state");
        session::live_state(s)
    };
    let last_tool = match s.is_running() {
        false => String::new(),
        true => match s.provider {
            Provider::Claude => session::claude::extract_last_tool(s),
            Provider::Codex => session::codex::extract_last_tool(s),
            Provider::Cursor | Provider::Windsurf => String::new(),
            Provider::Devin => session::devin::extract_last_tool(s),
            Provider::Gemini => session::gemini::extract_last_tool(s),
            Provider::OpenCode => session::opencode::extract_last_tool(s),
            Provider::Pi => session::pi::extract_last_tool(s),
            Provider::Vibe => session::vibe::extract_last_tool(s),
            Provider::Antigravity => session::antigravity::extract_last_tool(s),
        },
    };
    let context = want_context
        .then(|| {
            let _span = crate::trace::span("tails.context");
            match s.provider {
                Provider::Claude => session::claude::extract_context(s),
                Provider::Codex => session::codex::extract_context(s),
                Provider::Devin => session::devin::extract_context(s),
                Provider::Gemini => session::gemini::extract_context(s),
                Provider::OpenCode => session::opencode::extract_context(s),
                Provider::Pi => session::pi::extract_context(s),
                Provider::Vibe => session::vibe::extract_context(s),
                Provider::Cursor => session::cursor::extract_context(s),
                Provider::Windsurf => None,
                Provider::Antigravity => session::antigravity::extract_context(s),
            }
        })
        .flatten();
    TailRead {
        state,
        permission,
        last_tool,
        context,
    }
}

/// Copy an extraction's figures onto the row that owns it.
///
/// Shared by the full walk and the light refresh so the two can never disagree
/// about what a row's numbers mean.
/// Set [`Session::in_tab`] on every row from one listing of cctop's rmux.
///
/// `ancestors` is only walked for a live row whose own pid no pane holds —
/// an agent typed into a shell in a tab — so a table of agents cctop started
/// costs one listing and no reads of `/proc`. A remote row is left as its
/// machine said: its pid is a number on that machine.
fn stamp_tabs(
    sessions: &mut [Session],
    panes: &[crate::rmux::Running],
    ancestors: impl Fn(u32) -> Vec<u32>,
) {
    for s in sessions.iter_mut().filter(|s| s.remote.is_none()) {
        s.in_tab = !panes.is_empty()
            && s.root_pid()
                .is_some_and(|pid| crate::rmux::holding_in(panes, pid, &ancestors).is_some());
    }
}

fn annotate(s: &mut Session, data: &SessionData, plan: Plan) {
    let m = &data.metrics;
    s.input_tokens = data.tokens.all_input();
    s.output_tokens = data.tokens.output;
    s.tool_count = m.tool_count;
    s.tool_errors = m.tool_errors;
    s.compactions = data.compactions;
    s.ultracode_at = data.ultracode_at.clone();
    s.ultracode_off_at = data.ultracode_off_at.clone();
    s.total_cost = (s.cost_available && !plan.includes(s.provider)).then_some(data.costs.total);
    if !data.last_model.is_empty() {
        s.model = data.last_model.clone();
    }
    // "Free" is a statement about the model's price, so it needs the table's
    // answer to back it: a model nobody has a rate for also costs $0.00, and
    // calling that free says something false about it. The doctor's parsers
    // section says which of the two a zero is; this is the same question, and
    // it is asked here because the table is only consulted once.
    //
    // A bundled plan is not free either — it is included — and its rows say
    // so, so the flag stays off and the column reads `incl`.
    s.cost_is_free = s.cost_available
        && !plan.includes(s.provider)
        && data.costs.total == 0.0
        && data.tokens.all_input() + data.tokens.output > 0
        && crate::pricing::is_free(s.provider, &s.model);
    if s.title.is_none() {
        s.title = data.title.clone();
    }
    // Rolling as of this annotation, so it ages only as often as the row is
    // re-annotated — the same cadence every other figure on the row has.
    s.cost_hour = data.cost_last_hour(&Utc::now());
    s.cost_today = data.cost_today();
    // A refcount bump rather than a copy: this runs for every row on every
    // refresh, the 2-second light one included, and the maps behind them are
    // written once when the transcript is parsed and only read from there on.
    s.costs_by_day = data.costs_by_day.clone();
    s.costs_by_hour = data.costs_by_hour.clone();
    s.subagents_cost = data.subagents.iter().map(|sa| sa.cost).sum();
    s.subagents = data.subagents.clone();
    s.recent_writes = recent_writes(&data.recent_writes, &s.label_source);
    s.stuck = data.stuck.clone();
    s.recent_minutes = data.minutes_last_hour(&Utc::now());
}

/// Resolve the session's recent writes against the directory it runs in.
///
/// The paths themselves are distilled during extraction — see
/// [`session::SessionData::recent_writes`] — because the tool history they come
/// from is not persisted. Only this step needs the cwd, and only this step is
/// cheap enough to redo on every walk.
///
/// Deduplicated by scanning the kept list rather than through a set. The list is
/// bounded at [`session::MAX_RECENT_WRITES`] paths, so the worst case is a few
/// hundred string comparisons against strings of the same length, which is
/// cheaper than the set it replaced: that hashed every path *and* kept a second
/// copy of each one it had already resolved, on a row, per refresh. A path is
/// now resolved once and moved into the row that has to hold it.
fn recent_writes(paths: &[String], cwd: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(paths.len().min(session::MAX_RECENT_WRITES));
    for path in paths {
        let resolved = crate::collide::normalise(path, cwd);
        if !out.contains(&resolved) {
            out.push(resolved);
        }
    }
    out
}

fn harness_from_process(session: &Session, command: &str) -> &'static str {
    let command = command.to_ascii_lowercase();
    if command.contains("anysphere.cursor")
        || command.contains("cursor.app/")
        || command.contains("/cursor-server/bin/")
    {
        return "Cursor";
    }
    if command.contains("hermes") {
        return "Hermes";
    }
    default_harness(session)
}

/// The harness a session's own record implies, for when no command line says
/// otherwise. An editor session is named by its provider, not assumed to be
/// Cursor: Windsurf is an editor too.
fn default_harness(session: &Session) -> &'static str {
    match session.surface {
        session::Surface::DesktopCode => "Claude Desktop",
        session::Surface::DesktopCowork => "Claude Cowork",
        session::Surface::Cli | session::Surface::Editor => match session.provider {
            Provider::Claude => "ClaudeCode",
            Provider::Codex => "Codex",
            Provider::Cursor => "Cursor",
            Provider::Devin => "Devin",
            Provider::Gemini => "Gemini",
            Provider::OpenCode => "OpenCode",
            Provider::Pi => "Pi",
            Provider::Vibe => "Vibe",
            Provider::Windsurf => "Windsurf",
            Provider::Antigravity => "Antigravity",
        },
    }
}

// ---------------------------------------------------------------------------
// Aggregate statistics
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub total: usize,
    pub total_claude: usize,
    pub total_codex: usize,
    pub total_cursor: usize,
    pub total_devin: usize,
    pub total_gemini: usize,
    pub total_opencode: usize,
    pub total_pi: usize,
    pub total_vibe: usize,
    pub total_windsurf: usize,
    pub total_antigravity: usize,
    pub active_1h: usize,
    pub active_24h: usize,
    pub active_7d: usize,
    /// Sessions that are currently backed by a detected process or a trusted
    /// provider-specific liveness inference. This deliberately differs from
    /// the recent-activity windows above.
    pub running: usize,
    pub total_input: u64,
    pub total_output: u64,
    /// Share of the whole machine the agents are using, 0-100 — not the sum of
    /// their per-core readings. See [`CORES`].
    pub total_cpu: f32,
    pub total_memory: u64,
    pub total_tools: u64,
    pub spend_total: f64,
    pub spend_claude: f64,
    pub spend_codex: f64,
    pub spend_cursor: f64,
    pub spend_devin: f64,
    pub spend_gemini: f64,
    pub spend_opencode: f64,
    pub spend_pi: f64,
    pub spend_vibe: f64,
    /// Always zero: Windsurf records no local accounting. Kept so the
    /// per-provider breakdown stays exhaustive rather than silently skipping a
    /// provider that might start reporting cost later.
    pub spend_windsurf: f64,
    pub spend_antigravity: f64,
    /// Spend in the last 60 minutes, rolling: the sum of the rows' `cost_hour`.
    pub spend_hour: f64,
    pub spend_today: f64,
    pub spend_week: f64,
    pub spend_month: f64,
    /// Smoothed live spend rate across billable sessions, in USD per minute.
    pub spend_per_min: f64,
    /// Spend since the 1st of the current calendar month.
    pub spend_calendar_month: f64,
    /// Today's spend bucketed by hour (24 entries).
    pub daily_hourly: Vec<f64>,
    /// This calendar month's spend bucketed by day.
    pub monthly_daily: Vec<f64>,
    /// Spend in the last 24 hours, ending with the one it is now: what "Today"
    /// means when [`settings::Window::Rolling`] is chosen.
    pub spend_last_24h: f64,
    /// The last 24 hours bucketed by hour, oldest first — the rolling day's
    /// chart, drawn where [`Self::daily_hourly`] is when the day is the
    /// calendar one.
    pub rolling_hourly: Vec<f64>,
    /// The last 30 days bucketed by day, today last.
    pub rolling_daily: Vec<f64>,
    /// The last 24 hours' spend per project label, largest first: the rolling
    /// spelling of [`Self::top_today`].
    pub top_last_24h: Vec<(String, f64)>,
    /// The last 24 hours' spend per model, largest first.
    pub models_last_24h: Vec<(String, f64)>,
    pub models: HashMap<String, usize>,
    /// Today's spend per project label, largest first.
    ///
    /// Grouped by the abbreviated working directory rather than by session,
    /// because the question the Overview answers is "where did today's money
    /// go", and one piece of work is usually several sessions of it.
    pub top_today: Vec<(String, f64)>,
    /// Today's spend per model, largest first. Distinct from [`models`], which
    /// counts sessions ever seen and so is dominated by whatever was in fashion
    /// months ago.
    ///
    /// [`models`]: Self::models
    pub models_today: Vec<(String, f64)>,
}

impl Stats {
    /// The figure the Overview's day row shows: since midnight, or the last
    /// 24 hours.
    pub fn day_spend(&self, window: Window) -> f64 {
        match window {
            Window::Calendar => self.spend_today,
            Window::Rolling => self.spend_last_24h,
        }
    }

    /// That row's chart.
    pub fn day_hours(&self, window: Window) -> &[f64] {
        match window {
            Window::Calendar => &self.daily_hourly,
            Window::Rolling => &self.rolling_hourly,
        }
    }

    /// That row's per-project ranking, and its model mix.
    pub fn day_top(&self, window: Window) -> &[(String, f64)] {
        match window {
            Window::Calendar => &self.top_today,
            Window::Rolling => &self.top_last_24h,
        }
    }

    pub fn day_models(&self, window: Window) -> &[(String, f64)] {
        match window {
            Window::Calendar => &self.models_today,
            Window::Rolling => &self.models_last_24h,
        }
    }

    /// The figure the Overview's month row shows: this calendar month, or the
    /// last 30 days.
    pub fn month_spend(&self, window: Window) -> f64 {
        match window {
            Window::Calendar => self.spend_calendar_month,
            Window::Rolling => self.spend_month,
        }
    }

    /// That row's chart.
    pub fn month_days(&self, window: Window) -> &[f64] {
        match window {
            Window::Calendar => &self.monthly_daily,
            Window::Rolling => &self.rolling_daily,
        }
    }
}

/// The name a session's spend is ranked under: its abbreviated working
/// directory, or an em dash for a session without one.
fn project_label(s: &Session) -> &str {
    match s.abbrev_label.is_empty() {
        true => "—",
        false => s.abbrev_label.as_str(),
    }
}

/// Largest first, ties broken by name so the Overview does not reshuffle two
/// equal rows every frame.
fn descending(map: HashMap<String, f64>) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = map.into_iter().filter(|(_, v)| *v > 0.0).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

pub fn compute_stats(sessions: &[Session]) -> Stats {
    let now = Utc::now();
    let now_ms = now.timestamp_millis();
    let midnight = util::local_midnight_today();
    let today_key = util::local_date_key(&midnight);
    let week_key = util::local_date_key(&(midnight - chrono::Duration::days(6)));
    let month_key = util::local_date_key(&(midnight - chrono::Duration::days(29)));

    let days = util::days_in_current_month() as usize;
    let month_start_key = format!("{}-01", &today_key[..7]);

    // The rolling windows are the same buckets read from the other end: the
    // 24 local hours ending with this one, and the 30 local days ending
    // today. A zone that moves its clocks twice a year gives one label two
    // buckets or none; the totals are still every bucket in the window.
    let rolling_hours: Vec<String> = (0..24)
        .rev()
        .map(|i| util::local_hour_key(&(now - chrono::Duration::hours(i))))
        .collect();
    let rolling_days: Vec<String> = (0..30)
        .rev()
        .map(|i| util::local_date_key(&(now - chrono::Duration::days(i))))
        .collect();
    let hour_at: HashMap<&str, usize> = rolling_hours
        .iter()
        .enumerate()
        .map(|(i, key)| (key.as_str(), i))
        .collect();
    let day_at: HashMap<&str, usize> = rolling_days
        .iter()
        .enumerate()
        .map(|(i, key)| (key.as_str(), i))
        .collect();

    let mut st = Stats {
        daily_hourly: vec![0.0; 24],
        monthly_daily: vec![0.0; days],
        rolling_hourly: vec![0.0; 24],
        rolling_daily: vec![0.0; 30],
        ..Default::default()
    };
    st.total = sessions.len();
    let mut today_by_project: HashMap<String, f64> = HashMap::new();
    let mut today_by_model: HashMap<String, f64> = HashMap::new();
    let mut rolling_by_project: HashMap<String, f64> = HashMap::new();
    let mut rolling_by_model: HashMap<String, f64> = HashMap::new();

    for s in sessions {
        match s.provider {
            Provider::Claude => st.total_claude += 1,
            Provider::Codex => st.total_codex += 1,
            Provider::Cursor => st.total_cursor += 1,
            Provider::Devin => st.total_devin += 1,
            Provider::Gemini => st.total_gemini += 1,
            Provider::OpenCode => st.total_opencode += 1,
            Provider::Pi => st.total_pi += 1,
            Provider::Vibe => st.total_vibe += 1,
            Provider::Windsurf => st.total_windsurf += 1,
            Provider::Antigravity => st.total_antigravity += 1,
        }
        if let Some(la) = util::parse_ts(&s.last_active) {
            let age = now_ms - la.timestamp_millis();
            if age < 3_600_000 {
                st.active_1h += 1;
            }
            if age < 86_400_000 {
                st.active_24h += 1;
            }
            if age < 604_800_000 {
                st.active_7d += 1;
            }
        }
        // A machine that has not been read for a while: what it was doing then
        // is no part of what is live now. What it had spent still is.
        let unread = s.remote.as_ref().and_then(|r| r.unread_secs);
        if s.counts_as_live() {
            st.running += 1;
        }

        st.total_input += s.input_tokens;
        st.total_output += s.output_tokens;
        st.total_tools += s.tool_count;
        if let Some(p) = &s.process
            && unread.is_none()
        {
            st.total_cpu += p.cpu;
            st.total_memory += p.memory;
        }
        if let Some(cost) = s.total_cost {
            match s.provider {
                Provider::Claude => st.spend_claude += cost,
                Provider::Codex => st.spend_codex += cost,
                Provider::Cursor => st.spend_cursor += cost,
                Provider::Devin => st.spend_devin += cost,
                Provider::Gemini => st.spend_gemini += cost,
                Provider::OpenCode => st.spend_opencode += cost,
                Provider::Pi => st.spend_pi += cost,
                Provider::Vibe => st.spend_vibe += cost,
                Provider::Windsurf => st.spend_windsurf += cost,
                Provider::Antigravity => st.spend_antigravity += cost,
            }
            if unread.is_none() {
                st.spend_per_min += s.cost_per_min;
            }
            // The rows' rolling hour rather than the clock-hour bucket, so the
            // overview and the `$/1H` column agree about what an hour is — and
            // a reading older than an hour is of another one.
            if unread.is_none_or(|secs| secs < 3600) {
                st.spend_hour += s.cost_hour;
            }

            // A missing total means this provider is included in the selected
            // billing plan. Its retail-equivalent buckets must not leak back
            // into the overview totals.
            for (day, models) in s.costs_by_day.iter() {
                let amount: f64 = models.values().sum();
                if day.as_str() >= month_key.as_str() {
                    st.spend_month += amount;
                }
                if day.as_str() >= week_key.as_str() {
                    st.spend_week += amount;
                }
                if let Some(at) = day_at.get(day.as_str()) {
                    st.rolling_daily[*at] += amount;
                }
                if day.as_str() >= today_key.as_str() {
                    st.spend_today += amount;
                    *today_by_project
                        .entry(project_label(s).to_string())
                        .or_default() += amount;
                    for (model, spend) in models {
                        *today_by_model.entry(util::short_model(model)).or_default() += spend;
                    }
                }
                if day.as_str() >= month_start_key.as_str()
                    && let Some(day_part) = day.get(8..10)
                    && let Ok(day_num) = day_part.parse::<usize>()
                    && (1..=days).contains(&day_num)
                {
                    st.monthly_daily[day_num - 1] += amount;
                }
            }
            for (key, models) in s.costs_by_hour.iter() {
                let amount: f64 = models.values().sum();
                if let Some(at) = hour_at.get(key.as_str()) {
                    st.rolling_hourly[*at] += amount;
                    *rolling_by_project
                        .entry(project_label(s).to_string())
                        .or_default() += amount;
                    for (model, spend) in models {
                        *rolling_by_model
                            .entry(util::short_model(model))
                            .or_default() += spend;
                    }
                }
                if key.starts_with(&today_key)
                    && let Some(hour_part) = key.get(11..13)
                    && let Ok(hour) = hour_part.parse::<usize>()
                    && hour < 24
                {
                    st.daily_hourly[hour] += amount;
                }
            }
        }

        if !s.model.is_empty() {
            *st.models.entry(util::short_model(&s.model)).or_insert(0) += 1;
        }
    }

    st.spend_total = st.spend_claude
        + st.spend_codex
        + st.spend_cursor
        + st.spend_devin
        + st.spend_gemini
        + st.spend_opencode
        + st.spend_pi
        + st.spend_vibe
        + st.spend_windsurf
        + st.spend_antigravity;
    st.spend_calendar_month = st.monthly_daily.iter().sum();
    st.spend_last_24h = st.rolling_hourly.iter().sum();
    st.top_today = descending(today_by_project);
    st.models_today = descending(today_by_model);
    st.top_last_24h = descending(rolling_by_project);
    st.models_last_24h = descending(rolling_by_model);
    // Summed per-core above; reported as a share of the machine.
    st.total_cpu /= *CORES;
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Machines that never answer hold up neither the walks nor the panels.
    #[test]
    fn remote_reads_leave_the_gentle_pool_free() {
        let loader = Loader::new();
        let (release, held) = std::sync::mpsc::channel::<()>();
        let held = Arc::new(std::sync::Mutex::new(held));
        for _ in 0..REMOTE_THREADS * 2 {
            let held = Arc::clone(&held);
            loader.remotely_spawn(move || {
                let _ = held.lock().map(|held| held.recv());
            });
        }
        let (tx, rx) = std::sync::mpsc::channel();
        loader.gently_spawn(move || {
            let _ = tx.send(());
        });
        let answered = rx.recv_timeout(std::time::Duration::from_secs(30));
        drop(release);
        assert!(answered.is_ok(), "a remote read held the local pool");
    }

    /// Without the pool's panic handler this does not fail but abort the run.
    #[test]
    fn a_background_job_that_panics_costs_only_itself() {
        let loader = Loader::new();
        for _ in 0..gentle_threads() {
            loader.gently_spawn(|| panic!("a parser bug, on purpose"));
        }
        assert_eq!(loader.gently(|| 7), 7);
    }
    use crate::pricing::Provider;

    fn live_as(id: &str, pid: u32) -> Session {
        let mut s = Session::new(Provider::Claude, id.into());
        s.process = Some(crate::proc::ProcInfo {
            process_list: vec![crate::proc::ProcEntry {
                pid,
                is_root: true,
                ghost: false,
                cpu: 0.0,
                memory: 0,
                args: String::new(),
            }],
            ..Default::default()
        });
        s
    }

    /// A row is in a tab when a pane holds its agent or a process above it,
    /// and only a live row with a pid of this machine's can be. The process
    /// tree is walked only for a row no pane holds by its own pid.
    #[test]
    fn a_row_is_in_a_tab_when_a_pane_holds_its_agent() {
        let mut pane = crate::rmux::Running::unrecorded("cctop-claude");
        pane.pid = Some(10);
        let mut shell = crate::rmux::Running::unrecorded("cctop-shell");
        shell.pid = Some(20);
        let panes = [pane, shell];

        let mut remote = live_as("far", 10);
        remote.remote = Some(crate::session::Remote {
            host: "procdb".into(),
            ..Default::default()
        });
        remote.in_tab = true;
        let mut rows = vec![
            live_as("direct", 10),
            live_as("typed-in-a-shell", 21),
            live_as("plain-terminal", 30),
            Session::new(Provider::Claude, "ended".into()),
            remote,
        ];
        let walked = std::cell::RefCell::new(Vec::new());
        stamp_tabs(&mut rows, &panes, |pid| {
            walked.borrow_mut().push(pid);
            match pid {
                21 => vec![20, 1],
                _ => vec![1],
            }
        });
        let in_tab: Vec<bool> = rows.iter().map(|s| s.in_tab).collect();
        assert_eq!(in_tab, [true, true, false, false, true]);
        assert_eq!(*walked.borrow(), [21, 30]);

        // No rmux: nothing is in a tab, and a row that was is told so.
        stamp_tabs(&mut rows, &[], |_| unreachable!());
        assert!(!rows[0].in_tab && !rows[1].in_tab);
        assert!(rows[4].in_tab, "a remote row keeps its machine's word");
    }

    /// A walk put off because a transcript is being written still serves that
    /// session's figures as they are, not as the last walk left them.
    #[test]
    fn a_walk_put_off_reads_the_live_rows_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("live.jsonl");
        std::fs::write(&path, r#"{"type":"assistant","timestamp":"2026-12-23T08:00:01Z","message":{"id":"m","role":"assistant","model":"claude-opus-5-6","content":[],"stop_reason":"end_turn","usage":{"input_tokens":3,"output_tokens":42}}}"#).unwrap();
        let mut row = live_as("live", u32::MAX);
        row.data_file = Some(path);
        let mut loader = Loader::new();
        assert!(loader.without_walking(Plan::Retail).is_none());
        loader.walked = Some(vec![row]);
        let rows = loader.without_walking(Plan::Retail).unwrap();
        let row = rows.iter().find(|s| s.session_id == "live").unwrap();
        assert_eq!(row.output_tokens, 42);
    }

    fn session_with_day(day: &str, amount: f64) -> Session {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.total_cost = Some(amount);
        s.costs_by_day = Arc::new(HashMap::from([(
            day.to_string(),
            HashMap::from([("m".into(), amount)]),
        )]));
        s.last_active = Utc::now().to_rfc3339();
        s
    }

    #[test]
    fn stats_bucket_today_into_calendar_month() {
        let today = util::local_date_key(&Utc::now());
        let st = compute_stats(&[session_with_day(&today, 2.5)]);
        assert_eq!(st.total, 1);
        assert!((st.spend_today - 2.5).abs() < 1e-9);
        assert!((st.spend_calendar_month - 2.5).abs() < 1e-9);
        assert_eq!(st.active_1h, 1);
        assert_eq!(st.running, 0);
    }

    #[test]
    fn stats_count_only_running_sessions_as_live() {
        let mut running = session_with_day(&util::local_date_key(&Utc::now()), 0.0);
        running.process = Some(crate::proc::ProcInfo::default());
        let recently_stopped = session_with_day(&util::local_date_key(&Utc::now()), 0.0);

        let st = compute_stats(&[running, recently_stopped]);

        assert_eq!(st.active_1h, 2);
        assert_eq!(st.running, 1);
    }

    fn session_with_hours(hours: &[(&str, f64)]) -> Session {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.total_cost = Some(hours.iter().map(|(_, v)| v).sum());
        s.costs_by_hour = Arc::new(
            hours
                .iter()
                .map(|(key, amount)| (key.to_string(), HashMap::from([("m".to_string(), *amount)])))
                .collect(),
        );
        s.last_active = Utc::now().to_rfc3339();
        s
    }

    /// The rolling day is the 24 hours ending with this one, not the calendar
    /// day: an hour that crossed midnight still counts there, and the calendar
    /// buckets keep their own answer.
    #[test]
    fn the_rolling_day_is_the_last_twenty_four_hours() {
        let now = Utc::now();
        let hour = |back: i64| util::local_hour_key(&(now - chrono::Duration::hours(back)));
        // Back to yesterday's 23:00 from whatever the hour is now: always
        // inside a rolling day, never inside this calendar one — except in the
        // 23:00 hour, when yesterday's 23:00 is a full day back and every hour
        // of the rolling day is also today's. Then there is nothing to cross.
        let crossed = chrono::Timelike::hour(&now.with_timezone(&chrono::Local)) as i64 + 1;
        let crossed = (crossed < 24).then_some(crossed);
        let mut sessions = vec![
            session_with_hours(&[(&hour(0), 1.0)]),
            session_with_hours(&[(&hour(30), 4.0)]),
        ];
        if let Some(crossed) = crossed {
            sessions.push(session_with_hours(&[(&hour(crossed), 2.0)]));
        }
        let st = compute_stats(&sessions);
        let expected = 1.0 + crossed.map_or(0.0, |_| 2.0);
        assert!(
            (st.spend_last_24h - expected).abs() < 1e-9,
            "{:?}",
            st.rolling_hourly
        );
        assert_eq!(st.rolling_hourly.len(), 24);
        // The newest bar is this hour; yesterday's 23:00 is `crossed` back.
        assert!((st.rolling_hourly[23] - 1.0).abs() < 1e-9);
        if let Some(crossed) = crossed {
            assert!((st.rolling_hourly[23 - crossed as usize] - 2.0).abs() < 1e-9);
        }
        // The calendar day saw only this hour, and 30 hours back is in none
        // of its buckets.
        assert!((st.daily_hourly.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    /// The rolling month is 30 days ending today, which is what `spend_month`
    /// has always summed — the two must not drift apart.
    #[test]
    fn the_rolling_month_is_thirty_days_and_agrees_with_spend_month() {
        let now = Utc::now();
        let day = |back: i64| util::local_date_key(&(now - chrono::Duration::days(back)));
        let st = compute_stats(&[
            session_with_day(&day(0), 1.0),
            session_with_day(&day(29), 2.0),
            session_with_day(&day(30), 8.0),
        ]);
        assert_eq!(st.rolling_daily.len(), 30);
        assert!((st.rolling_daily[29] - 1.0).abs() < 1e-9);
        assert!((st.rolling_daily[0] - 2.0).abs() < 1e-9);
        assert!((st.spend_month - 3.0).abs() < 1e-9);
        assert!((st.rolling_daily.iter().sum::<f64>() - st.spend_month).abs() < 1e-9);
        // The calendar month may or may not hold the 29th, so only its own
        // sum is asserted: it is exactly the buckets it keeps.
        assert!((st.spend_calendar_month - st.monthly_daily.iter().sum::<f64>()).abs() < 1e-9);
    }

    #[test]
    fn stats_exclude_old_days_from_windows() {
        let st = compute_stats(&[session_with_day("2001-01-01", 9.0)]);
        assert_eq!(st.spend_today, 0.0);
        assert_eq!(st.spend_week, 0.0);
        assert_eq!(st.spend_month, 0.0);
        // Lifetime total still counts it.
        assert!((st.spend_claude - 9.0).abs() < 1e-9);
    }

    #[test]
    fn bundled_plan_hides_cost_but_keeps_tokens() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.total_cost = None;
        s.input_tokens = 100;
        s.cost_per_min = 1.25;
        let today = util::local_date_key(&Utc::now());
        let hour = util::local_hour_key(&Utc::now());
        s.costs_by_day = Arc::new(HashMap::from([(today, HashMap::from([("m".into(), 3.0)]))]));
        s.costs_by_hour = Arc::new(HashMap::from([(hour, HashMap::from([("m".into(), 2.0)]))]));
        let st = compute_stats(&[s]);
        assert_eq!(st.spend_claude, 0.0);
        assert_eq!(st.spend_today, 0.0);
        assert_eq!(st.spend_hour, 0.0);
        assert_eq!(st.spend_calendar_month, 0.0);
        assert_eq!(st.spend_per_min, 0.0);
        assert_eq!(st.total_input, 100);
    }

    /// Summed per-core readings are what a process reports and not what a
    /// machine has: four agents each using a whole core is 400% of a core and,
    /// on anything with four or more of them, a fraction of the box. The
    /// headline figure answers the second question — the row answers the first.
    #[test]
    fn agent_cpu_is_a_share_of_the_machine_not_a_sum_of_cores() {
        let busy = |cpu: f32| {
            let mut s = Session::new(Provider::Claude, "x".into());
            s.process = Some(crate::proc::ProcInfo {
                cpu,
                ..Default::default()
            });
            s
        };
        let st = compute_stats(&[busy(100.0), busy(100.0), busy(50.0)]);

        // 250% of a core, divided by however many this machine has.
        let expected = 250.0 / *CORES;
        assert!(
            (st.total_cpu - expected).abs() < 1e-3,
            "got {}, expected {expected}",
            st.total_cpu
        );
        // …and on any machine with three or more cores it cannot read above 100,
        // which is the scale the sparkline beside it is drawn against.
        if *CORES >= 3.0 {
            assert!(st.total_cpu <= 100.0, "{} is off the chart", st.total_cpu);
        }
    }

    #[test]
    fn stats_sum_billable_live_spend_rate() {
        let mut a = Session::new(Provider::Claude, "a".into());
        a.total_cost = Some(4.0);
        a.cost_per_min = 0.25;
        let mut b = Session::new(Provider::Codex, "b".into());
        b.total_cost = Some(6.0);
        b.cost_per_min = 0.75;

        let st = compute_stats(&[a, b]);
        assert!((st.spend_per_min - 1.0).abs() < 1e-9);
    }

    /// The paths reach a row from the extraction now that the tool history they
    /// were derived from is no longer cached — so a cached session and a
    /// re-parsed one must still light the same collision warning. Resolving them
    /// against the cwd stays here, which is why a relative path has to arrive
    /// spelled absolutely.
    #[test]
    fn a_row_takes_its_recent_writes_from_the_extraction() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.label_source = "/repo".into();
        let data = SessionData {
            recent_writes: vec![
                "src/main.rs".into(),
                "/repo/src/lib.rs".into(),
                // Two spellings of one file collapse once resolved.
                "./src/main.rs".into(),
            ],
            ..Default::default()
        };

        annotate(&mut s, &data, Plan::Retail);

        // Spelled with the host's separator, because that is what `normalise`
        // resolves to and what the collision check compares.
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            s.recent_writes,
            [
                format!("{sep}repo{sep}src{sep}main.rs"),
                format!("{sep}repo{sep}src{sep}lib.rs"),
            ]
        );
    }

    /// Annotating happens for every row on every refresh, the 2-second light one
    /// included, so the cost buckets are shared with the extraction rather than
    /// copied out of it. This is the claim that makes it cheap, and it is worth
    /// a test because a copy would look identical from every call site.
    #[test]
    fn a_row_shares_the_extractions_cost_buckets() {
        let mut s = Session::new(Provider::Claude, "x".into());
        let mut data = SessionData::default();
        data.record_cost(&chrono::Utc::now(), "m", 1.0);

        annotate(&mut s, &data, Plan::Retail);

        assert!(Arc::ptr_eq(&s.costs_by_day, &data.costs_by_day));
        assert!(Arc::ptr_eq(&s.costs_by_hour, &data.costs_by_hour));
    }

    #[test]
    fn harness_distinguishes_cursor_from_model() {
        let s = Session::new(Provider::Codex, "x".into());
        assert_eq!(
            harness_from_process(
                &s,
                "/home/flo/.cursor-server/extensions/openai.chatgpt/bin/codex app-server"
            ),
            "Codex"
        );
        assert_eq!(
            harness_from_process(&s, "/opt/Cursor.app/Contents/MacOS/Cursor"),
            "Cursor"
        );
        assert_eq!(harness_from_process(&s, "codex resume x"), "Codex");

        let mut other = Session::new(Provider::Claude, "x".into());
        assert_eq!(
            harness_from_process(&other, "claude --resume x"),
            "ClaudeCode"
        );
        other.provider = Provider::OpenCode;
        assert_eq!(
            harness_from_process(&other, "opencode --session x"),
            "OpenCode"
        );
        other.provider = Provider::Pi;
        assert_eq!(harness_from_process(&other, "pi --session x"), "Pi");
        assert_eq!(harness_from_process(&other, "hermes run"), "Hermes");

        let mut windsurf = Session::new(Provider::Windsurf, "x".into());
        windsurf.surface = session::Surface::Editor;
        assert_eq!(
            harness_from_process(&windsurf, "/usr/share/windsurf/windsurf"),
            "Windsurf"
        );
    }

    /// A stopped session's tail is read once and kept; what comes back from
    /// the keeping has to include its permission mode, or every walk after
    /// the first blanks it — and resends the row to every page that had it.
    #[test]
    fn a_kept_tail_keeps_the_permission_mode() {
        let mut loader = Loader::default();
        let mut s = Session::new(Provider::Claude, "stopped".into());
        let key = s.key();
        loader.tail_cache.insert(
            key,
            (
                session::ActivityState::WaitingForInput,
                "Edit".into(),
                Some(crate::hook::Permission::Bypass),
            ),
        );
        loader.tail_state(&mut s);
        assert_eq!(s.permission, Some(crate::hook::Permission::Bypass));
        assert_eq!(s.last_tool, "Edit");

        let mut walked = vec![Session::new(Provider::Claude, "stopped".into())];
        loader.attach_tail_state(&mut walked, false);
        assert_eq!(walked[0].permission, Some(crate::hook::Permission::Bypass));
    }
}
