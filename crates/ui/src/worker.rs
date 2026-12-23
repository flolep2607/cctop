//! The worker thread and the messages it exchanges with the UI.
//!
//! Every filesystem walk, transcript parse and process kill happens here rather
//! than on the thread that draws, so a slow scan can never stall a keystroke.
//! The seam is the two enums: the UI only ever knows the worker through a
//! [`Request`] it sends and a [`Response`] it reads back, which is why they and
//! the thread that serves them live together and away from `App`.

use super::*;
use cctop_core::loader::Loader;
use cctop_core::loader::Stats;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Where a remote row's panel data is asked for: its machine, and which
/// session there — with the agent, for a subagent's row, whose stand-in is
/// named after the agent and not after anything the far side lists.
pub(super) struct Far {
    pub reach: cctop_core::reach::Reach,
    pub id: String,
    pub agent: Option<String>,
}

/// The app's end of the worker's queue, counting what quitting must wait for.
///
/// Counted here rather than where each is asked for, so a new key that deletes
/// or stops something cannot forget to.
pub(super) struct ToWorker {
    tx: Sender<Request>,
    unanswered: std::cell::Cell<usize>,
}

impl From<Sender<Request>> for ToWorker {
    fn from(tx: Sender<Request>) -> Self {
        ToWorker {
            tx,
            unanswered: Default::default(),
        }
    }
}

impl ToWorker {
    pub fn send(&self, request: Request) -> Result<(), ()> {
        let acts = matches!(
            request,
            Request::Delete(_)
                | Request::Terminate { .. }
                | Request::SendKeys { .. }
                | Request::WorktreeAct { .. }
        );
        self.tx.send(request).map_err(drop)?;
        self.unanswered
            .set(self.unanswered.get() + usize::from(acts));
        Ok(())
    }

    /// Told of every answer, to notice the ones to a delete, a stop or a send.
    pub fn answered(&self, answer: &Response) {
        if matches!(
            answer,
            Response::Deleted { .. }
                | Response::Terminated { .. }
                | Response::KeysSent { .. }
                | Response::WorktreeDone(_)
        ) {
            self.unanswered.set(self.unanswered.get().saturating_sub(1));
        }
    }

    /// Deletes, stops and sends asked for and not yet done.
    pub fn unanswered(&self) -> usize {
        self.unanswered.get()
    }
}

pub(super) enum Request {
    Refresh,
    /// One changed file read whole for the diff view, against `base`.
    FileDiff {
        from: super::diffview::From,
        path: String,
        untracked: bool,
    },
    /// The clipboard's text, for a right-click on the pane whose process is
    /// `pane` — by pid, not by place: a tab closed while Windows answered moves
    /// the next one into its place. Off the thread that draws, because under
    /// WSL it is PowerShell's to read.
    ReadClipboard {
        pane: u32,
    },
    /// Update the running sessions without re-walking every provider directory.
    RefreshLive,
    /// Extract full data for one session, to populate the bottom panels.
    /// `Far` is where to ask when the row is remote.
    Data(Box<Session>, Option<Far>),
    Delete(Box<Session>),
    /// What a session changed in its checkout, for the Changes panel. `started`
    /// is the session's start in seconds, which picks the base commit.
    Changes {
        key: String,
        dir: std::path::PathBuf,
        started: Option<i64>,
    },
    /// An agent tab's sidebar: the session's plan, and what it changed in
    /// `dir` — or, where there is no checkout to read, in its transcript.
    ///
    /// `reach` is the machine to ask, for a session on another one: the cctop
    /// there reads its own checkout.
    Sidebar {
        key: String,
        session: Box<Session>,
        reach: Option<cctop_core::reach::Reach>,
    },
    /// Install the timers for `[[schedule]]` if they changed, and read each
    /// schedule's next run from `path`'s entries — all of it systemd's to
    /// answer, which can take its time, so never on the thread that draws.
    Schedules {
        path: std::path::PathBuf,
    },
    /// The scheduled runs view's sessions: read each one's transcript for the
    /// files it edited and what it last said.
    AwayDetails {
        sessions: Vec<Session>,
    },
    /// The state of every worktree of the repositories sessions have used.
    Worktrees,
    /// How much disk each of these takes, answered one at a time.
    WorktreeSizes {
        paths: Vec<std::path::PathBuf>,
    },
    /// Remove, repair or clear one, which the person has confirmed.
    WorktreeAct {
        act: super::worktrees::Act,
        path: std::path::PathBuf,
        common: std::path::PathBuf,
    },
    /// Check a checkout's branch for `p`. `title` is the session's own, for
    /// the title box to start from.
    PullRequestCheck {
        dir: std::path::PathBuf,
        title: Option<String>,
    },
    /// Push the checked branch and open its pull request.
    PullRequestOpen {
        plan: Box<cctop_core::pull_request::Plan>,
        title: String,
        body: String,
    },
    /// Ask `host` where the session would land, for `X`'s confirmation.
    MoveCheck {
        session: Box<Session>,
        host: cctop_core::reach::Reach,
    },
    /// The person typed another directory: ask about that one.
    MoveReplan {
        plan: Box<cctop_core::migrate::send::Plan>,
        dir: String,
        host: cctop_core::reach::Reach,
    },
    /// Move it.
    MoveRun {
        plan: Box<cctop_core::migrate::send::Plan>,
        host: cctop_core::reach::Reach,
    },
    /// The session `id`'s checkpoints in its checkout, against how it is now.
    Checkpoints {
        key: String,
        dir: std::path::PathBuf,
        id: String,
    },
    /// Rewind the checkout to the session's checkpoint `n`. `owner` is the
    /// session's other user, if it is one, for the refusal.
    Rewind {
        key: String,
        dir: std::path::PathBuf,
        id: String,
        n: u64,
        owner: Option<String>,
    },
    Terminate {
        session_key: String,
        pid: u32,
    },
    /// Type a line into the terminal hosting a live session. `tag` is set
    /// when it is one of a fan-out's sends, and comes back on the reply.
    SendKeys {
        pid: u32,
        /// The row's owner when it is another user's, for the worker to
        /// refuse — see [`cctop_core::inject::not_theirs`].
        owner: Option<String>,
        text: String,
        tag: Option<super::fanout::SendTag>,
    },
    /// Build an `optimize` or `compare` report. Slow — it re-parses every
    /// transcript, because the tool calls it reasons about are never cached —
    /// so it goes to the worker like any other walk.
    Insight {
        which: &'static str,
    },
    /// Build a year's recap, from this machine and every other one on the
    /// table. As slow as `Insight`, for the same reason, and on every machine
    /// at once.
    Wrapped {
        year: i32,
        hosts: Vec<cctop_core::fleet::Host>,
    },
    /// A window of the open conversation view. `reach` is the machine to ask
    /// when the row is remote; `before` pages backwards through a session
    /// longer than one window.
    Chat {
        session: Box<Session>,
        reach: Option<cctop_core::reach::Reach>,
        before: Option<usize>,
        /// One of the session's subagents, by [`AgentCall::id`], to read its
        /// own transcript rather than the session's.
        ///
        /// [`AgentCall::id`]: cctop_core::chat::AgentCall::id
        agent: Option<String>,
    },
    /// What the agents' own hooks have said about which processes they run
    /// under. Sent when it changes rather than with each walk: events arrive on
    /// the agents' clock and walks on the UI's, and the worker is where the
    /// [`Loader`] that needs it lives.
    HookClaims(HashMap<String, Vec<u32>>),
    /// Look for `query` inside every listed session's transcript.
    Scan {
        query: String,
        targets: Vec<cctop_core::session::search::Target>,
    },
    /// The passages that answer `query`, for the recall view: the same
    /// [`cctop_core::recall`] the MCP tool answers with, over this machine's
    /// rows as the last walk found them.
    Recall {
        query: String,
    },
    /// The git repositories under the home directory, for the launcher's
    /// directory field.
    ///
    /// Sent once per session rather than per keystroke, and answered from the
    /// gentle pool: it walks the home directory, which on a machine with a large
    /// `~/code` is thousands of `stat` calls, and nothing else should wait
    /// behind it.
    Repos,
    /// Run `cctop --update` on a remote machine, which the user has confirmed.
    UpdateRemote(cctop_core::fleet::Host),
    /// Something the launcher's directory field wants to know about an ssh
    /// host: a connection, a listing, the repositories, a directory's state.
    Location(super::location::Ask),
    Shutdown,
}

pub(super) enum Response {
    /// What [`Request::FileDiff`] read, by the file's path.
    FileDiff {
        path: String,
        result: Result<cctop_core::diff_file::FileDiff, String>,
        /// Both versions, coloured: worked out here with the read rather
        /// than on the thread that draws.
        colours: super::syntax::Pair,
    },
    /// What [`Request::ReadClipboard`] read, or why it could not.
    Clipboard {
        pane: u32,
        text: Result<String, String>,
    },
    /// Cheap discovery result, shown before transcript extraction completes.
    Discovered(Vec<Session>),
    /// One row whose transcript has finished loading.
    Annotated(Box<Session>),
    Sessions(Box<(Vec<Session>, Stats)>),
    /// Only the rows that moved during a light refresh, plus recomputed totals.
    /// Shipping these instead of the whole table is the point of the light path:
    /// copying thousands of rows back every couple of seconds is the cost being
    /// avoided.
    LiveRows(Box<(Vec<Session>, Stats)>),
    /// The open session's extraction, shared with the cache. It arrives shared
    /// because the store keeps it; it is *taken* shared out of the run loop,
    /// which is the one place that copies — see there.
    Data(String, Arc<SessionData>),
    /// A remote row's machine could not give its data, and why.
    DataUnread(String, String),
    /// The Changes panel's read, for the session `key` names.
    Changes {
        key: String,
        result: Result<Option<cctop_core::changes::Changes>, String>,
    },
    /// The sidebar's read, for the session `key` names.
    Sidebar {
        key: String,
        answer: super::sidebar::Answer,
    },
    /// [`Request::Schedules`]: what a sync changed, if anything, and the rows.
    Schedules {
        said: Option<String>,
        rows: Vec<super::schedules::ScheduleRow>,
    },
    /// [`Request::AwayDetails`]: by session key, files edited and last words.
    AwayDetails(Vec<(String, Option<usize>, Option<String>)>),
    /// [`Request::Worktrees`]: worst first.
    Worktrees(Vec<cctop_core::worktree_state::Row>),
    /// One of [`Request::WorktreeSizes`].
    WorktreeSize {
        path: std::path::PathBuf,
        bytes: u64,
    },
    /// What a [`Request::WorktreeAct`] did, or why it did not.
    WorktreeDone(Result<String, String>),
    /// A step of `p`, or how it ended.
    PullRequest(super::pull_request::Event),
    /// A step of `X`, or how it ended.
    Move(super::moving::Event),
    /// The Changes panel's checkpoint list.
    Checkpoints {
        key: String,
        result: Result<Option<cctop_core::checkpoint::Survey>, String>,
    },
    /// A rewind's outcome.
    Rewound {
        key: String,
        result: Result<cctop_core::checkpoint::Rewound, String>,
    },
    Quota(Box<Quota>),
    /// One vendor's status page answered, or could not be reached.
    ProviderStatus(
        cctop_core::provider_status::Page,
        Box<cctop_core::provider_status::PageStatus>,
    ),
    /// Repositories on disk, newest first. Sent when the directory field opens,
    /// and only when the field is open to be helped by them.
    Repos(Vec<std::path::PathBuf>),
    /// Pricing landed, so cached costs are stale and a reload is due.
    PricingReady,
    /// A newer release exists. Reported once; cctop never updates itself.
    UpdateAvailable(String),
    Terminated {
        session_key: String,
        result: Result<cctop_core::proc::Stopped, String>,
    },
    Deleted {
        session_key: String,
        result: Result<(), String>,
    },
    KeysSent {
        tag: Option<super::fanout::SendTag>,
        result: Result<(), String>,
    },
    /// One remote machine's snapshot, or why it could not be read.
    Remote {
        host: String,
        snapshot: cctop_core::fleet::Snapshot,
    },
    /// A machine that is no longer on the Cloudflare account.
    RemoteGone {
        host: String,
    },
    /// What a host's `cctop --version` said. Sent once per connection by its
    /// poll thread, and again after an update there, which is the one time
    /// the answer is known to have changed.
    RemoteVersion {
        host: String,
        probe: cctop_core::fleet::Probe,
    },
    /// How a confirmed `--update` on a host went.
    RemoteUpdated {
        host: String,
        result: Result<String, cctop_core::fleet::UpdateFailure>,
    },
    /// A finished transcript scan: session key -> the text around its match.
    /// The query comes back with it, because the user has usually typed more by
    /// the time a scan over thousands of transcripts lands.
    Scanned {
        query: String,
        hits: HashMap<String, String>,
    },
    /// What [`Request::Recall`] found. The answer carries its query, so one
    /// that lands after the person has typed on is recognised as stale.
    Recalled(Box<cctop_core::recall::Recall>),
    /// A finished report, already laid out as text.
    Insight(String),
    /// A year's recap.
    Wrapped(Box<cctop_core::insight::wrapped::Wrapped>),
    /// The answer to a [`Request::Location`].
    Location(super::location::Answer),
    /// A conversation read. `key` and `before` echo the request so an answer
    /// for a view that has since moved on is recognised and dropped; the
    /// remote path's document deserialises into the same `Conversation` the
    /// local builder produces, which is why both come back in one arm.
    Chat {
        key: String,
        agent: Option<String>,
        before: Option<usize>,
        result: Result<Box<cctop_core::chat::Conversation>, String>,
    },
}

/// Remembered scan results, by query and then by session. `None` is a
/// remembered *miss*, which is the answer worth caching most: a miss costs a
/// full read of the transcript, a hit usually stops early.
///
/// Keyed by query first so that a shorter query already answered can be found
/// again in one lookup — which is what lets a query being typed narrow what it
/// has to read. See [`narrowed`].
type ScanCache = HashMap<String, HashMap<String, Option<String>>>;

/// Entries kept before the scan cache is dropped wholesale.
///
/// Reached only by someone who has run many distinct queries over many
/// sessions; forgetting everything then costs one re-scan rather than the
/// bookkeeping an eviction policy would need for a cache this cheap to refill.
const MAX_SCAN_CACHE: usize = 20_000;

/// Search every target's transcript for `needle`, in parallel.
///
/// Running sessions are never cached: their transcripts grow, so today's "not
/// found" is not tomorrow's, and the one case where a stale answer is most
/// visible is the session the user is watching right now.
/// A query with this many words is a sentence rather than a keyword, and is
/// asking a topical question even when the literal search found something.
///
/// Two words is `vast.ai nemotron` — a pair of names, which the literal tier is
/// better at. Four is "where did I price out GPUs", which it cannot answer at
/// all unless those words happen to be in the transcript.
const TOPICAL_WORDS: usize = 4;

/// How close a chunk has to be to count as being about the query.
///
/// Cosine over mean-pooled static vectors does not reach the high scores a
/// contextual model would; on a real corpus a right answer sits around 0.35 to
/// 0.5 and unrelated text around 0.05. This sits below the answers and well
/// above the noise, and is a floor rather than a ranking — everything above it
/// is still ordered by score.
const TOPICAL_FLOOR: f32 = 0.22;

/// Checked where it cannot drift from the value: a floor at or below the noise
/// admits every session, and one at or above the answers admits none. Both
/// bounds are from scoring a real corpus.
const _: () = assert!(TOPICAL_FLOOR > 0.10 && TOPICAL_FLOOR < 0.35);

/// At most this many sessions are added by the topical tier, so a vague query
/// widens the table rather than replacing it with everything on the machine.
const TOPICAL_LIMIT: usize = 10;

/// Whether a query is worth going to the index for.
///
/// Two ways in, and they are different failures. An empty result means the
/// words are not in any transcript, which is when "what was it about" is the
/// only question left. A long query means it reads as a sentence rather than a
/// keyword, and those ask a topical question even when some literal match did
/// turn up — "where did I price out GPUs" matching a transcript that happens to
/// contain "where" is not an answer.
///
/// A short query that already matched is left alone deliberately: the literal
/// tier is the better answer for `vast.ai nemotron`, and widening it would add
/// vaguer sessions underneath a precise hit.
fn worth_widening(no_hits: bool, needle: &str) -> bool {
    no_hits || needle.split_whitespace().count() >= TOPICAL_WORDS
}

/// The topical tier's state, built at most once per worker.
#[derive(Default)]
struct Topics {
    model: Option<cctop_core::embed::Model>,
    index: Option<cctop_core::embed::index::Index>,
    /// Set once the model has been looked for and not found, so a machine
    /// without one does not re-check the filesystem on every keystroke.
    absent: bool,
}

impl Topics {
    /// The model and an index brought up to date for `targets`, loading both
    /// the first time they are asked for — or `None` on a machine without the
    /// model, which every caller treats as "words alone".
    fn ready(
        &mut self,
        targets: &[cctop_core::session::search::Target],
    ) -> Option<(&cctop_core::embed::Model, &cctop_core::embed::index::Index)> {
        if self.absent {
            return None;
        }
        if self.model.is_none() {
            if !cctop_core::embed::fetch::present() {
                self.absent = true;
                return None;
            }
            match cctop_core::embed::Model::load(&cctop_core::embed::fetch::model_dir()) {
                Ok(m) => self.model = Some(m),
                Err(_) => {
                    // A model that will not load is the same as no model here:
                    // the search must keep working, and `--fetch-search-model`
                    // verifies the load, so this is the unusual case of a
                    // damaged cache.
                    self.absent = true;
                    return None;
                }
            }
        }
        let model = self.model.as_ref()?;
        let index = self.index.get_or_insert_with(|| {
            cctop_core::embed::index::Index::load(&cctop_core::config::EMBEDDING_INDEX_FILE)
                .unwrap_or_default()
        });
        if index.refresh(model, targets) > 0 {
            // Best effort: an index that cannot be written is rebuilt next
            // time, which costs a second, and is not worth failing a search
            // over.
            let _ = index.save(&cctop_core::config::EMBEDDING_INDEX_FILE);
        }
        Some((model, index))
    }
}

/// Widen `hits` with sessions that are *about* the query rather than containing
/// it.
///
/// Runs when the literal search found nothing, or when the query reads like a
/// question rather than a keyword. Those are the two cases where "the words are
/// not in the transcript" is the user's problem rather than their intent, and
/// they are also the only cases worth the index: a two-word query that already
/// matched is being answered well by the tier that answered it.
///
/// Anything missing — no model, no readable transcripts — leaves `hits` exactly
/// as the literal search left them. The topical tier is an addition to the
/// search, never a replacement for it, so it can be absent without the search
/// being broken.
fn topical(
    topics: &mut Topics,
    needle: &str,
    targets: &[cctop_core::session::search::Target],
    hits: &mut HashMap<String, String>,
) {
    if !worth_widening(hits.is_empty(), needle) {
        return;
    }
    let Some((model, index)) = topics.ready(targets) else {
        return;
    };
    let query = model.embed(&cctop_core::embed::topic_of(needle));
    for (key, snippet, score) in index.search(&query, TOPICAL_FLOOR, TOPICAL_LIMIT) {
        // A session the literal search already found keeps the snippet that
        // shows the words it matched; that is the more precise answer, and
        // overwriting it would replace evidence with a guess.
        hits.entry(key)
            .or_insert_with(|| format!("~{:.0}% {snippet}", score * 100.0));
    }
}

fn scan(
    cache: &mut ScanCache,
    targets: &[cctop_core::session::search::Target],
    needle: &str,
) -> HashMap<String, String> {
    use rayon::prelude::*;
    // Parsed once rather than per session: every target is matched against the
    // same terms, and splitting and folding them again for each would be the
    // only allocation in the parallel hot path.
    let query = cctop_core::session::search::Query::parse(needle);
    let narrower = narrowed(cache, needle);
    let found: Vec<(&cctop_core::session::search::Target, Option<String>)> = targets
        .par_iter()
        .filter(|target| !skippable(&narrower, target))
        .map(|target| {
            let memo = (!target.running)
                .then(|| cache.get(needle).and_then(|seen| seen.get(&target.key)))
                .flatten();
            match memo {
                Some(remembered) => (target, remembered.clone()),
                None => (
                    target,
                    cctop_core::session::search::find_query(target, &query).map(|hit| hit.snippet),
                ),
            }
        })
        .collect();

    let mut hits = HashMap::new();
    for (target, snippet) in found {
        if let Some(snippet) = &snippet {
            hits.insert(target.key.clone(), snippet.clone());
        }
        if !target.running {
            let seen = cache.entry(needle.to_string()).or_default();
            seen.insert(target.key.clone(), snippet);
        }
    }
    if cache.values().map(HashMap::len).sum::<usize>() > MAX_SCAN_CACHE {
        cache.clear();
    }
    hits
}

/// The sessions a shorter query has already cleared, when one has.
///
/// A match for a term contains a match for every prefix of it: a transcript
/// holding `refactor` holds `refacto`. So a session asked about `refacto` and
/// found not to have it cannot have `refactor` either, and reading it again to
/// discover that once per keystroke is the entire cost of typing. Only the
/// sessions that *did* match the longest prefix with an answer are worth
/// reading — which is what turns typing a query into a scan of the handful of
/// sessions that could still match rather than of every session on the machine.
///
/// `None` when nothing shorter has been asked, and then everything is read.
fn narrowed<'c>(cache: &'c ScanCache, needle: &str) -> Option<&'c HashMap<String, Option<String>>> {
    // Longest first, and only on character boundaries so a multi-byte query
    // cannot be cut in half.
    needle
        .char_indices()
        .map(|(at, _)| at)
        .filter(|&at| at > 0)
        .rev()
        .find_map(|at| cache.get(&needle[..at]))
}

/// Whether a session can be passed over without reading it.
///
/// True only on a remembered *miss* for a prefix of this query. Running sessions
/// are never skippable: they are not cached at all, because their transcripts
/// grow, so an answer about one is only ever true of the moment it was taken.
fn skippable(
    narrower: &Option<&HashMap<String, Option<String>>>,
    target: &cctop_core::session::search::Target,
) -> bool {
    if target.running {
        return false;
    }
    match narrower {
        Some(seen) => seen.get(&target.key).is_some_and(Option::is_none),
        None => false,
    }
}

/// Starts threads at the priority the worker had before it lowered itself.
struct Spawner(Sender<Box<dyn FnOnce() + Send>>);

impl Spawner {
    fn spawn(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.0.send(Box::new(job));
    }
}

/// A thread that only starts others, so they begin at its priority rather
/// than the worker's. It ends with the worker, when the sender is dropped.
fn spawner() -> Spawner {
    let (tx, rx) = channel::<Box<dyn FnOnce() + Send>>();
    std::thread::spawn(move || {
        for job in rx {
            std::thread::spawn(job);
        }
    });
    Spawner(tx)
}

/// Start a read where it can wait: the gentle pool for a file here, the remote
/// one when `far` — the answer comes from another machine.
///
/// The gentle pool is two to four threads and the table's own refresh runs on
/// it, so a few reads of a machine that has stopped answering would take all of
/// them and freeze the local table until it did.
fn read_from(loader: &Loader, far: bool, job: impl FnOnce() + Send + 'static) {
    match far {
        true => loader.remotely_spawn(job),
        false => loader.gently_spawn(job),
    }
}

/// How long another machine gets to make its half of the year's recap: it
/// re-reads every transcript it has, which is minutes at the slow end.
const WRAPPED_DEADLINE: std::time::Duration = std::time::Duration::from_secs(180);

/// The year over every machine: the others asked at once, and added to what
/// `local` brings from this one. `None` when that never comes.
fn recap(
    year: i32,
    hosts: &[cctop_core::fleet::Host],
    local: &Receiver<cctop_core::insight::wrapped::Tally>,
) -> Option<cctop_core::insight::wrapped::Wrapped> {
    use cctop_core::insight::wrapped;
    let peers: Vec<_> = cctop_core::peer::known()
        .into_iter()
        .filter(|(machine, _)| !hosts.iter().any(|h| h.is_sibling(machine)))
        .filter_map(|(machine, _)| cctop_core::peer::find(&machine))
        .collect();
    let arg = year.to_string();
    let arg = arg.as_str();
    let query = format!("year={arg}");
    let query = query.as_str();
    let tally_of = |json: String| {
        serde_json::from_str::<wrapped::Tally>(&json).map_err(|e| format!("unreadable answer: {e}"))
    };
    std::thread::scope(|scope| {
        // The ssh hosts, and the other cctops on the Cloudflare account: the
        // two ways a machine gets onto the table.
        let mut asked: Vec<_> = hosts
            .iter()
            .map(|host| {
                scope.spawn(move || {
                    let answer = host
                        .run_within(&["--wrapped", arg], WRAPPED_DEADLINE)
                        .and_then(tally_of);
                    (host.target.clone(), answer)
                })
            })
            .collect();
        asked.extend(peers.iter().map(|peer| {
            scope.spawn(move || {
                let answer = peer.get("/api/wrapped", query).and_then(tally_of);
                (peer.machine.clone(), answer)
            })
        }));
        let mut tally = local.recv().ok()?;
        let mut machines = 1;
        let mut unreachable = Vec::new();
        for handle in asked {
            let Ok((target, answer)) = handle.join() else {
                continue;
            };
            match answer {
                Ok(theirs) => {
                    tally.merge(theirs);
                    machines += 1;
                }
                Err(why) if never_heard_of_it(&why) => {
                    unreachable.push((target, "its cctop predates the recap".into()))
                }
                Err(why) => unreachable.push((target, why)),
            }
        }
        let mut w = wrapped::finish(year, tally);
        w.machines = machines;
        w.unreachable = unreachable;
        Some(w)
    })
}

/// Whether another machine's `why` is that of a cctop from before what it was
/// asked for: it refuses the flag — clap's last line is only a pointer to
/// `--help` — or, served, has no such page.
fn never_heard_of_it(why: &str) -> bool {
    why.contains("--help") || why.contains("no such page")
}

const TOO_OLD: &str = " — the cctop there may be too old, update it";

/// Another machine's `why`, with the advice to update only where that would
/// help: a slow or stuck machine is not an old one.
fn far_reason(why: String) -> String {
    match why.as_str() {
        "timed out" => "that machine did not answer in time".into(),
        old if never_heard_of_it(old) => format!("{why}{TOO_OLD}"),
        _ => why,
    }
}

/// Owns the `Loader` and does all filesystem and parsing work off the UI thread,
/// so a slow scan can never stall input or rendering.
pub(super) fn spawn_worker(
    plan: Plan,
    rx: Receiver<Request>,
    tx: Sender<Response>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        // Started while this thread is still at the UI's priority, because
        // what it starts inherits that: an ssh master the launcher opens is
        // what a remote tab's typing goes through later. See
        // `cctop_core::priority`.
        let spawner = spawner();
        cctop_core::priority::background();
        let mut loader = Loader::new();
        let mut sent_initial_discovery = false;
        // The last full walk's rows, kept so a light refresh has something to
        // update in place.
        let mut live_rows: Vec<Session> = Vec::new();
        // What earlier transcript scans found, so refining a query re-reads only
        // what it has to. See `scan`.
        let mut scans: ScanCache = HashMap::new();
        // The topical tier's model and index, loaded at most once and only if a
        // query ever asks for them. See `topical`.
        let mut topics = Topics::default();
        while let Ok(req) = rx.recv() {
            match req {
                Request::Refresh => {
                    // Row-by-row publishing exists so the first table isn't
                    // withheld for the slowest transcript. Later refreshes end
                    // with a `Sessions` payload that replaces everything anyway,
                    // so streaming them too only buys a redundant repaint — at the
                    // cost of one message and one table scan per session, per
                    // refresh, forever.
                    let first_load = !sent_initial_discovery;
                    sent_initial_discovery = true;
                    let walked = if first_load {
                        // Only the first table has someone waiting for it.
                        first_walk(&tx, |discovered, annotated| {
                            loader.load_progressive(plan, true, discovered, annotated)
                        })
                    } else {
                        survive(|| loader.load_progressive(plan, false, |_| {}, |_| {}))
                            .ok_or_else(|| std::mem::take(&mut live_rows))
                    };
                    let sessions = match walked {
                        Ok(sessions) => sessions,
                        Err(shown) => {
                            live_rows = shown;
                            let _ = tx.send(nothing_moved(&live_rows));
                            continue;
                        }
                    };
                    let stats = cctop_core::loader::compute_stats(&sessions);
                    // The light path needs its own copy to carry forward; one clone
                    // per full walk replaces one per refresh.
                    live_rows = sessions.clone();
                    if tx
                        .send(Response::Sessions(Box::new((sessions, stats))))
                        .is_err()
                    {
                        break;
                    }
                }
                Request::HookClaims(claims) => {
                    loader.set_hook_claims(claims);
                }
                Request::RefreshLive => {
                    // With no rows too: an answer is what lets the UI ask again,
                    // and on a machine with no sessions yet this is what finds
                    // the first one.
                    let Some(moved) = survive(|| loader.refresh_live(plan, &mut live_rows)) else {
                        let _ = tx.send(nothing_moved(&live_rows));
                        continue;
                    };
                    let stats = cctop_core::loader::compute_stats(&live_rows);
                    if tx
                        .send(Response::LiveRows(Box::new((moved, stats))))
                        .is_err()
                    {
                        break;
                    }
                }
                Request::ReadClipboard { pane } => {
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        let text = cctop_core::clipboard::text();
                        let _ = tx.send(Response::Clipboard { pane, text });
                    });
                }
                Request::FileDiff {
                    from,
                    path,
                    untracked,
                } => {
                    // Off the request loop, like a transcript: a big file's
                    // diff takes a moment, and the refresh queued behind it
                    // should not.
                    let tx = tx.clone();
                    let far = matches!(from, super::diffview::From::Remote { .. });
                    let job = move || {
                        let result = match from {
                            super::diffview::From::Checkout { root, base } => {
                                cctop_core::diff_file::read(&root, &base, &path, untracked)
                            }
                            super::diffview::From::Remote { reach, id } => {
                                reach.diff(&id, &path).map_err(|why| {
                                    format!(
                                        "could not read it on {}: {}",
                                        reach.machine(),
                                        far_reason(why)
                                    )
                                })
                            }
                        };
                        let colours = result
                            .as_ref()
                            .map(|view| super::diffview::colour(&path, view))
                            .unwrap_or_default();
                        let _ = tx.send(Response::FileDiff {
                            path,
                            result,
                            colours,
                        });
                    };
                    read_from(&loader, far, job);
                }
                Request::Data(session, Some(far)) => {
                    // The transcript is a file on the other machine: the cctop
                    // there parses it, and only the result crosses.
                    let tx = tx.clone();
                    read_from(&loader, true, move || {
                        let _ = tx.send(match far.reach.data(&far.id, far.agent.as_deref()) {
                            Ok(data) => Response::Data(session.key(), Arc::new(data)),
                            // A served cctop from before subagents' data takes
                            // the agent for part of a session id.
                            Err(why) if far.agent.is_some() && why.contains("no session with") => {
                                Response::DataUnread(session.key(), format!("{why}{TOO_OLD}"))
                            }
                            Err(why) => Response::DataUnread(session.key(), far_reason(why)),
                        });
                    });
                }
                Request::Data(session, None) => {
                    // Off the request loop: a big transcript takes seconds to
                    // re-read, and everything queued behind it on this thread —
                    // refreshes, searches, the next keystroke's work — waits
                    // with it. The UI drops responses for a selection it has
                    // already left, so an answer landing late is safe.
                    let store = loader.store_shared();
                    let tx = tx.clone();
                    loader.gently_spawn(move || {
                        let data = store.session_data_fresh(&session);
                        let _ = tx.send(Response::Data(session.key(), data));
                    });
                }
                // On the gentle pool, like an extraction: a `git diff` of a big
                // checkout is a disk walk, and the loop is what every keystroke's
                // work waits behind.
                Request::Changes { key, dir, started } => {
                    let tx = tx.clone();
                    loader.gently_spawn(move || {
                        let result = cctop_core::changes::read(&dir, started);
                        let _ = tx.send(Response::Changes { key, result });
                    });
                }
                // The same pool for the same reason, and the extraction is the
                // store's: one already read for a panel is not read again.
                Request::Sidebar {
                    key,
                    session,
                    reach,
                } => {
                    let store = loader.store_shared();
                    let tx = tx.clone();
                    let far = reach.is_some();
                    let job = move || {
                        let answer = match reach {
                            None => {
                                let data = store.session_data_fresh(&session);
                                cctop_core::sidebar::of(&session, &data)
                            }
                            // Read by the cctop that has the checkout. A cctop
                            // there from before the sidebar refuses, and the
                            // Files line says what fixes it.
                            Some(reach) => match reach.sidebar(&session.session_id) {
                                Ok(answer) => answer,
                                Err(why) => cctop_core::sidebar::Sidebar {
                                    plan: Vec::new(),
                                    files: Err(format!(
                                        "could not read it on {}: {}",
                                        reach.machine(),
                                        far_reason(why)
                                    )),
                                    more: 0,
                                    checkout: None,
                                },
                            },
                        };
                        let _ = tx.send(Response::Sidebar { key, answer });
                    };
                    read_from(&loader, far, job);
                }
                Request::Schedules { path } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let said = cctop_core::schedule::sync_if_changed();
                        let rows = super::schedules::rows(&path);
                        let _ = tx.send(Response::Schedules { said, rows });
                    });
                }
                // The gentle pool, as for a panel's extraction: each is a
                // transcript parse, and the store keeps what it reads.
                Request::AwayDetails { sessions } => {
                    let store = loader.store_shared();
                    let tx = tx.clone();
                    loader.gently_spawn(move || {
                        let details = sessions
                            .iter()
                            .map(|session| {
                                let data = store.session_data(session);
                                let (files, said) =
                                    cctop_core::schedule_log::details(session, Some(&data));
                                (session.key(), files, said)
                            })
                            .collect();
                        let _ = tx.send(Response::AwayDetails(details));
                    });
                }
                // A thread each, started here to keep this one's low priority,
                // and not the gentle pool: a repository on a disk that hangs
                // holds its thread until git is given up on.
                Request::Worktrees => {
                    let worked = cctop_core::worktree_state::worked(&live_rows);
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        let rows = survive(|| cctop_core::worktree_state::survey(&worked, None));
                        let _ = tx.send(Response::Worktrees(rows.unwrap_or_default()));
                    });
                }
                Request::WorktreeSizes { paths } => {
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        for path in &paths {
                            // Not the worktrees inside it, which have a row of
                            // their own.
                            let bytes = cctop_core::worktree_state::size(path, &paths);
                            let path = path.clone();
                            if tx.send(Response::WorktreeSize { path, bytes }).is_err() {
                                break;
                            }
                        }
                    });
                }
                Request::WorktreeAct { act, path, common } => {
                    use super::worktrees::Act;
                    use cctop_core::worktree_state as state;
                    let live = state::worked(&live_rows);
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        let done = survive(|| match act {
                            Act::Remove => state::remove(&path, &common, &live),
                            Act::Repair => state::repair(&path, &common),
                            Act::DeleteBuild => state::delete_build(&path, &common, &live),
                        });
                        let done = done.unwrap_or_else(|| Err("cctop failed at it".into()));
                        let _ = tx.send(Response::WorktreeDone(done));
                    });
                }
                // A thread each, not the gentle pool: a push can take its whole
                // deadline on a slow link, and the extractions queued there are
                // what the panels are waiting for.
                Request::PullRequestCheck { dir, title } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let send = |e| {
                            let _ = tx.send(Response::PullRequest(e));
                        };
                        let gh = cctop_core::pull_request::GH;
                        send(super::pull_request::check(
                            &dir,
                            title.as_deref(),
                            gh,
                            &send,
                        ));
                    });
                }
                Request::PullRequestOpen { plan, title, body } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let send = |e| {
                            let _ = tx.send(Response::PullRequest(e));
                        };
                        let gh = cctop_core::pull_request::GH;
                        send(super::pull_request::open(&plan, &title, &body, gh, &send));
                    });
                }
                // A thread each, as for a pull request: every step is a round
                // trip to another machine, and a move can take minutes.
                Request::MoveCheck { session, host } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let _ = tx.send(Response::Move(super::moving::check(&session, host)));
                    });
                }
                Request::MoveReplan { plan, dir, host } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let _ = tx.send(Response::Move(super::moving::replan(*plan, &dir, host)));
                    });
                }
                Request::MoveRun { plan, host } => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let tx_steps = std::sync::Mutex::new(tx.clone());
                        let send = |e| {
                            let _ = tx_steps
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .send(Response::Move(e));
                        };
                        let event = super::moving::run(&plan, host, &send);
                        let _ = tx.send(Response::Move(event));
                    });
                }
                // A snapshot of the checkout to compare against, so a disk walk
                // like the diff, and on the same pool.
                Request::Checkpoints { key, dir, id } => {
                    let tx = tx.clone();
                    loader.gently_spawn(move || {
                        let result = cctop_core::checkpoint::survey(&dir, &id);
                        let _ = tx.send(Response::Checkpoints { key, result });
                    });
                }
                // Refused here as well as at the key, as a delete is: a rewind
                // rewrites another user's files, and no path to one should get
                // round that.
                Request::Rewind {
                    key,
                    owner: Some(owner),
                    ..
                } => {
                    let result = Err(format!(
                        "{owner}'s session is read-only: cctop never changes another user's files"
                    ));
                    let _ = tx.send(Response::Rewound { key, result });
                }
                Request::Rewind {
                    key, dir, id, n, ..
                } => {
                    let tx = tx.clone();
                    loader.gently_spawn(move || {
                        let result = cctop_core::checkpoint::rewind(&dir, &id, n);
                        let _ = tx.send(Response::Rewound { key, result });
                    });
                }
                // Root reads other users' homes and never writes to them, and a
                // delete is a write: it removes their transcript and, for some
                // harnesses, rewrites a database they own. Refused here rather
                // than at the key, so no path to a delete can get round it.
                // A row from another machine names a file on that one, and a
                // delete goes by id: it would take this machine's copy.
                Request::Delete(session) if session.owner.is_some() || session.remote.is_some() => {
                    let result = Err(match &session.remote {
                        Some(remote) => format!(
                            "it is on {}, and cctop only deletes from this machine",
                            remote.host
                        ),
                        None => format!(
                            "{}'s session is read-only: cctop never changes another user's files",
                            session.owner.as_deref().unwrap_or_default()
                        ),
                    });
                    if tx
                        .send(Response::Deleted {
                            session_key: session.key(),
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                Request::Delete(session) => {
                    let result = match session.provider {
                        Provider::Claude => cctop_core::session::claude::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Codex => cctop_core::session::codex::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Cursor => cctop_core::session::cursor::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Devin => cctop_core::session::devin::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Gemini => cctop_core::session::gemini::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::OpenCode => cctop_core::session::opencode::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Pi => cctop_core::session::pi::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Vibe => cctop_core::session::vibe::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Windsurf => cctop_core::session::windsurf::delete(&session)
                            .map_err(|error| error.to_string()),
                        Provider::Antigravity => cctop_core::session::antigravity::delete(&session)
                            .map_err(|error| error.to_string()),
                    };
                    if result.is_ok() {
                        loader.store().evict(&session);
                    }
                    if tx
                        .send(Response::Deleted {
                            session_key: session.key(),
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                Request::Terminate { session_key, pid } => {
                    let result = cctop_core::proc::terminate(pid);
                    if tx
                        .send(Response::Terminated {
                            session_key,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                // Refused here as well as at `s` and `P`, as a delete is: no
                // path to another user's agent should get round it.
                Request::SendKeys {
                    pid,
                    owner,
                    text,
                    tag,
                } => {
                    let result = send_keys(pid, owner.as_deref(), &text);
                    if tx.send(Response::KeysSent { tag, result }).is_err() {
                        break;
                    }
                }
                Request::Insight { which } => {
                    // On the gentle pool: nobody is waiting on the table, and a
                    // full re-parse would otherwise take every core away from
                    // the session the user is watching.
                    // Walked first, because the walk needs the loader mutably
                    // and the analysis only needs its store. Warm, so this is
                    // the cheap half.
                    let sessions = loader.load(plan);
                    let store = loader.store();
                    let text = loader.gently(|| {
                        let found = cctop_core::insight::from_store(&sessions, store);
                        let all: Vec<&cctop_core::insight::Analysis> = found.iter().collect();
                        match which {
                            "optimize" => cctop_core::insight::optimize::report(&all),
                            _ => cctop_core::insight::compare::report(&all),
                        }
                    });
                    if tx.send(Response::Insight(text)).is_err() {
                        break;
                    }
                }
                Request::Wrapped { year, hosts } => {
                    use cctop_core::insight::wrapped;
                    // Each remote re-reads its own transcripts while this
                    // machine reads its own: the work is theirs, and all this
                    // side spends on them is the wait. That wait is on a
                    // thread of its own, or one stuck host would hold up every
                    // refresh queued behind the recap.
                    let (ours, local) = channel::<wrapped::Tally>();
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let recap = recap(year, &hosts, &local);
                        if let Some(recap) = recap {
                            let _ = tx.send(Response::Wrapped(Box::new(recap)));
                        }
                    });
                    // The same walk and the same gentle pool as `Insight`; the
                    // prompt history is one file, read beside it.
                    let sessions = loader.load(plan);
                    let store = loader.store();
                    let tally = loader.gently(|| {
                        let found = cctop_core::insight::from_store(&sessions, store);
                        wrapped::tally(year, &sessions, &found, &wrapped::read_history())
                    });
                    let _ = ours.send(tally);
                }
                Request::Chat {
                    session,
                    reach,
                    before,
                    agent,
                } => {
                    // Off the request loop, for the same reason as
                    // `Request::Data`: building the conversation re-reads a
                    // whole transcript, and a remote one waits on another
                    // machine entirely. Everything queued behind it on this
                    // thread — refreshes, searches, the next keystroke's work —
                    // would wait with it. The view drops an answer for a
                    // selection it has already left, so a late one is safe.
                    let tx = tx.clone();
                    let far = reach.is_some();
                    let job = move || {
                        let result = match reach {
                            // The transcript lives on the far side — ask the
                            // cctop there for the same document the local build
                            // would make, rather than parsing a local file that
                            // happens to share the path.
                            Some(reach) => {
                                reach.chat(&session.session_id, before, agent.as_deref())
                            }
                            None => Ok(match agent.as_deref() {
                                Some(agent) => {
                                    cctop_core::chat::build_agent(&session, agent, before)
                                        .unwrap_or_else(|| {
                                            agent_note("this session does not list that agent")
                                        })
                                }
                                None => cctop_core::chat::build(&session, before),
                            }),
                        };
                        // An agent's turns are a detail of a conversation that
                        // is already on screen, so failing to read them is a
                        // note in their place, as the web block says it.
                        let result = match (&agent, result) {
                            (Some(_), Err(why)) => Ok(agent_note(&format!(
                                "Could not read this agent's turns: {}",
                                far_reason(why)
                            ))),
                            (_, result) => result,
                        };
                        let _ = tx.send(Response::Chat {
                            key: session.key(),
                            agent,
                            before,
                            result: result.map(Box::new),
                        });
                    };
                    read_from(&loader, far, job);
                }
                Request::Scan { query, targets } => {
                    let needle = query.to_ascii_lowercase();
                    let mut hits = loader.gently(|| scan(&mut scans, &targets, &needle));
                    loader.gently(|| topical(&mut topics, &needle, &targets, &mut hits));
                    if tx.send(Response::Scanned { query, hits }).is_err() {
                        break;
                    }
                }
                // Inline and gentle, like `Scan`: the model and index stay
                // loaded in `topics` between queries, which is what makes
                // asking again on every pause in the typing affordable. Over
                // `live_rows` rather than rows sent with the request — the
                // passages are read from local transcripts, and the worker
                // already holds exactly those.
                Request::Recall { query } => {
                    let answer = loader.gently(|| {
                        let targets: Vec<cctop_core::session::search::Target> = live_rows
                            .iter()
                            .map(cctop_core::session::search::Target::of)
                            .collect();
                        let topics = topics.ready(&targets);
                        cctop_core::recall::recall_with(
                            &live_rows,
                            &query,
                            super::recall::LIMIT,
                            None,
                            topics,
                        )
                    });
                    if tx.send(Response::Recalled(Box::new(answer))).is_err() {
                        break;
                    }
                }
                Request::Repos => {
                    // On the gentle pool rather than inline: the walk is tens of
                    // milliseconds measured, but it is a `stat` per directory and
                    // this loop is what every refresh and every keystroke's work
                    // queues behind.
                    let home = cctop_core::config::HOME.clone();
                    let found = loader.gently(move || cctop_core::repos::repos_under(&home));
                    if tx.send(Response::Repos(found)).is_err() {
                        break;
                    }
                }
                // A thread of its own: the far side downloads a release and
                // swaps its binary, which takes seconds on a good link, and the
                // worker is what answers the keyboard's refresh meanwhile.
                Request::UpdateRemote(host) => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let result = host.update();
                        let updated = result.is_ok();
                        let _ = tx.send(Response::RemoteUpdated {
                            host: host.target.clone(),
                            result,
                        });
                        if updated {
                            let _ = tx.send(Response::RemoteVersion {
                                host: host.target.clone(),
                                probe: host.probe(),
                            });
                        }
                    });
                }
                // A thread each: a connect can take its whole deadline and a
                // listing its timeout, and a host that is not answering must
                // hold up neither the next keystroke's work nor another host.
                Request::Location(ask) => {
                    let tx = tx.clone();
                    spawner.spawn(move || {
                        let connect =
                            |host: &str| cctop_core::ssh_master::connect(host).map(|_| ());
                        let answer =
                            super::location::answer(ask, &cctop_core::ssh_master::Ssh, &connect);
                        let _ = tx.send(Response::Location(answer));
                    });
                }
                Request::Shutdown => break,
            }
        }
        loader.store().save();
    })
}

/// `job`, or `None` if it panicked, which the panic hook has recorded.
///
/// For the table's own refreshes: the UI asks for the next one only once the last
/// was answered, so a panic that took the worker with it stopped the table for
/// good without a word.
fn survive<T>(job: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).ok()
}

/// Run the first `walk`, publishing its rows as they come. If it panics, the
/// rows already published are the error.
///
/// They are on screen by then, so the refreshes after it have to start from
/// them: from nothing, every running agent would match no transcript and be
/// added a second time as a bare process.
fn first_walk(
    tx: &Sender<Response>,
    walk: impl FnOnce(&dyn Fn(&[Session]), &(dyn Fn(&Session) + Sync)) -> Vec<Session>,
) -> Result<Vec<Session>, Vec<Session>> {
    let shown = std::sync::Mutex::new(Vec::new());
    let rows = || {
        shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let walked = survive(|| {
        walk(
            &|sessions| {
                *rows() = sessions.to_vec();
                let _ = tx.send(Response::Discovered(sessions.to_vec()));
            },
            &|session| {
                if let Some(row) = rows().iter_mut().find(|row: &&mut Session| {
                    row.provider == session.provider && row.session_id == session.session_id
                }) {
                    *row = session.clone();
                }
                let _ = tx.send(Response::Annotated(Box::new(session.clone())));
            },
        )
    });
    walked.ok_or_else(|| std::mem::take(&mut *rows()))
}

/// The answer to a refresh that failed: the rows are as they were.
fn nothing_moved(rows: &[Session]) -> Response {
    let stats = cctop_core::loader::compute_stats(rows);
    Response::LiveRows(Box::new((Vec::new(), stats)))
}

/// A conversation that is only a note saying why there is nothing to read.
fn agent_note(why: &str) -> cctop_core::chat::Conversation {
    cctop_core::chat::Conversation {
        supported: false,
        note: Some(why.to_string()),
        ..cctop_core::chat::Conversation::default()
    }
}

/// The worker's half of `s` and `P`: another user's row is refused before a
/// key leaves, whatever the key path in front of it checked.
fn send_keys(pid: u32, owner: Option<&str>, text: &str) -> Result<(), String> {
    match owner {
        Some(owner) => Err(cctop_core::inject::not_theirs(owner)),
        None => cctop_core::inject::send_line(pid, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: with no rows yet this went unanswered, and the UI, which
    /// waits for the answer before asking again, never refreshed on its own.
    #[test]
    fn a_refresh_of_an_empty_table_is_answered() {
        let (tx, requests) = channel();
        let (responses, rx) = channel();
        let worker = spawn_worker(Plan::Retail, requests, responses);
        tx.send(Request::RefreshLive).unwrap();
        let answer = rx.recv_timeout(std::time::Duration::from_secs(60));
        assert!(matches!(answer, Ok(Response::LiveRows(_))));
        tx.send(Request::Shutdown).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn a_refresh_that_panics_still_has_an_answer() {
        assert_eq!(survive(|| 1), Some(1));
        assert_eq!(
            survive(|| -> u8 { panic!("a parser bug, on purpose") }),
            None
        );
    }

    /// Regression: the rows a panicking first walk had already shown were
    /// forgotten here, and the next refresh added each running agent again.
    #[test]
    fn a_first_walk_that_panics_keeps_the_rows_it_showed() {
        let (tx, _rx) = channel();
        let row = |id: &str| Session::new(Provider::Claude, id.into());
        let walked = first_walk(&tx, |discovered, annotated| {
            discovered(&[row("a"), row("b")]);
            let mut read = row("b");
            read.label_source = "read".into();
            annotated(&read);
            panic!("a parser bug, on purpose")
        });
        let kept = walked.unwrap_err();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].session_id, "a");
        assert_eq!(kept[1].label_source, "read");
    }

    /// A send that names an owner never reaches the injector: the pid here is
    /// this test's own, so had it been tried the error would be about the
    /// terminal, not the owner.
    #[test]
    fn a_send_to_another_users_agent_is_refused_at_the_worker() {
        assert_eq!(
            send_keys(std::process::id(), Some("ana"), "hello"),
            Err("ana's session — cctop never types into another user's agent".into())
        );
    }

    /// A machine that ran out its deadline was told to update its cctop.
    #[test]
    fn only_a_refusal_an_old_cctop_makes_is_answered_with_update_it() {
        let slow = far_reason("timed out".into());
        assert!(slow.contains("in time") && !slow.contains("update"));
        assert_eq!(far_reason("unknown host".into()), "unknown host");
        for old in [
            "For more information, try '--help'.",
            "box answered 404 Not Found: no such page",
        ] {
            assert!(far_reason(old.into()).ends_with("update it"), "{old}");
        }
    }

    /// Reads of a machine that took the connection and never answered used to
    /// fill the pool the table's refresh runs on, and the local table stopped.
    #[test]
    fn reads_of_a_stuck_machine_leave_the_local_work_running() {
        use cctop_core::peer::{Peer, fake};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let peer = std::sync::Arc::new(Peer::fixed("worker-test-stuck", &url, fake::SECRET));
        let session = Session::new(Provider::Claude, "far".into());
        let reach = || cctop_core::reach::Reach::Peer(peer.clone());

        let (req, req_rx) = channel();
        let (res_tx, res) = channel();
        spawn_worker(Plan::Retail, req_rx, res_tx);
        // More of each than the pool has threads.
        for _ in 0..5 {
            req.send(Request::Data(
                Box::new(session.clone()),
                Some(Far {
                    reach: reach(),
                    id: "far".into(),
                    agent: None,
                }),
            ))
            .unwrap();
            req.send(Request::Chat {
                session: Box::new(session.clone()),
                reach: Some(reach()),
                before: None,
                agent: None,
            })
            .unwrap();
            req.send(Request::Sidebar {
                key: session.key(),
                session: Box::new(session.clone()),
                reach: Some(reach()),
            })
            .unwrap();
        }
        // A local read takes a slot of that pool, as a refresh does. Well
        // inside the 30 s the far reads are given.
        req.send(Request::Changes {
            key: "here".into(),
            dir: std::env::temp_dir().join("cctop-worker-test-no-such-dir"),
            started: None,
        })
        .unwrap();
        let answer = res.recv_timeout(std::time::Duration::from_secs(10));
        assert!(matches!(answer, Ok(Response::Changes { .. })));
        drop(listener);
    }

    /// A transcript holding `refactor` holds `refacto`, so a query being typed
    /// only has to read the sessions that could still match. This is what makes
    /// typing cheap rather than one full pass over every transcript per letter.
    #[test]
    fn a_query_is_only_read_where_a_shorter_one_still_could_match() {
        use std::io::Write;
        let file = |name: &str, body: &str| {
            let path =
                std::env::temp_dir().join(format!("cctop-narrow-{name}-{}", std::process::id()));
            std::fs::File::create(&path)
                .unwrap()
                .write_all(body.as_bytes())
                .unwrap();
            path
        };
        let target = |name: &str, path: &std::path::Path, running: bool| {
            let mut s = cctop_core::session::Session::new(
                cctop_core::pricing::Provider::Claude,
                name.to_string(),
            );
            s.data_file = Some(path.to_path_buf());
            let mut t = cctop_core::session::search::Target::of(&s);
            t.running = running;
            t
        };

        let yes = file("yes", "{\"t\":\"a refactor landed here\"}\n");
        let no = file("no", "{\"t\":\"nothing relevant at all\"}\n");
        // A live session whose transcript grows, so a miss said about it now is
        // not a miss about it after the next line.
        let live = file("live", "{\"t\":\"nothing relevant at all\"}\n");
        let targets = vec![
            target("yes", &yes, false),
            target("no", &no, false),
            target("live", &live, true),
        ];

        let mut cache = ScanCache::new();
        // The short query clears everything but the session that matched.
        let short = scan(&mut cache, &targets, "refac");
        assert_eq!(short.keys().cloned().collect::<Vec<_>>(), ["claude:yes"]);

        // The long one reads only what the short one could not rule out, and
        // still answers the same.
        let long = scan(&mut cache, &targets, "refactor");
        assert_eq!(long.keys().cloned().collect::<Vec<_>>(), ["claude:yes"]);

        // And a session the prefix cleared is not read again, because its answer
        // is remembered.
        let again = scan(&mut cache, &targets, "refactor");
        assert_eq!(again.keys().cloned().collect::<Vec<_>>(), ["claude:yes"]);

        // A prefix that has never been asked reads everything, so the answer
        // does not depend on the order queries arrive in.
        let mut cold = ScanCache::new();
        assert_eq!(
            scan(&mut cold, &targets, "refactor")
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            ["claude:yes"]
        );
        assert_eq!(scan(&mut cold, &targets, "nomatch").len(), 0);

        // The live session is the exception, and it is the reason a miss about a
        // running transcript is not remembered: its file gains the term, and the
        // next query has to see it rather than trusting the earlier answer.
        std::fs::OpenOptions::new()
            .append(true)
            .open(&live)
            .unwrap()
            .write_all(b"{\"t\":\"and now a refactor landed\"}\n")
            .unwrap();
        let grown = scan(&mut cache, &targets, "refactor");
        assert!(
            grown.contains_key("claude:live"),
            "a running session's transcript grew and was not looked at again"
        );

        for path in [yes, no, live] {
            let _ = std::fs::remove_file(path);
        }
    }

    /// The two doors into the topical tier, and the case that must stay shut.
    #[test]
    fn only_an_empty_or_sentence_like_query_reaches_the_index() {
        // Nothing found: the index is the only thing left to ask.
        assert!(worth_widening(true, "nemotron"));
        assert!(worth_widening(true, "a"));

        // Found something, and the query is a keyword: the literal tier already
        // gave the better answer.
        assert!(!worth_widening(false, "nemotron"));
        assert!(!worth_widening(false, "vast.ai nemotron"));
        assert!(!worth_widening(false, "musl static build"));

        // Found something, but the query is a sentence: it is asking about a
        // subject, and a stray match on "where" is not that.
        assert!(worth_widening(false, "where did I price out GPUs"));
        assert!(worth_widening(
            false,
            "the conversation about running a language model"
        ));
    }
}
