//! Where the launcher starts an agent: this machine, or a directory on an ssh
//! host.
//!
//! A remote host is a *location*, not a kind of agent. The launcher's
//! directory field (`c`) takes `host:path` the way `scp` does, offers the hosts
//! in `~/.ssh/config` beside the local directories, and once a host is in the
//! field completes paths on it the way it completes local ones. Whichever agent
//! is then picked starts there — through `cctop sandbox` for an agent with a
//! way to run its commands on the host, over plain `ssh -t` for the shell — or
//! is shown greyed out with the reason it cannot.
//!
//! Completion needs the host to answer quickly, so the moment a host is in the
//! field an ssh ControlMaster is started for it on a background thread — never
//! prompting, see [`ssh_master`](cctop_core::ssh_master) — and each directory is
//! listed over it once and remembered. The per-host state is a small machine:
//! connecting, then ready (with the host's home) or offline (with why), and
//! the field says which while it is not ready.

use super::*;
use cctop_core::remote_fs::{self, Listing, RemoteFacts};
pub use cctop_core::remote_launch::{Typed, parse};
use cctop_core::remote_launch::{sandbox_argv, shell_argv, split_remote};
use cctop_core::ssh_master::Runner;

/// One host's connection, as far as the launcher knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conn {
    /// The master is being started on a background thread.
    Connecting,
    /// Commands run there; `home` is the host's `$HOME`.
    Ready { home: String },
    /// It could not be reached without asking anything, and why. The launch
    /// tab can still get there: it has a terminal to ask on.
    Offline(String),
}

/// One remote directory's listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    Pending,
    Listed(Listing),
    /// The host says there is no such directory.
    Missing,
    Failed(String),
}

/// Everything known about one host this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostState {
    pub conn: Conn,
    /// The repository scan's answer, once; `None` until it lands. Asked once
    /// per host per run — it walks the home directory there.
    pub repos: Option<Vec<String>>,
    /// The agents installed on the host; `None` until it has said, which a
    /// scan that failed has not. What the
    /// launcher offers as startable *there*, and what decides whether a
    /// remote launch is the host's own agent or this machine's, sandboxed.
    pub agents: Option<Vec<String>>,
    /// Listings by directory as typed (`~`, `~/src`, `/srv`), kept for the
    /// run: a directory seen once is completed again without a round trip.
    pub dirs: HashMap<String, Dir>,
}

impl HostState {
    fn connecting() -> HostState {
        HostState {
            conn: Conn::Connecting,
            repos: None,
            agents: None,
            dirs: HashMap::new(),
        }
    }
}

/// One thing the field offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// A directory on this machine, which exists.
    Dir(std::path::PathBuf),
    /// An ssh host, offered as `name:` — taking it puts the host in the field
    /// and starts connecting.
    Host { name: String, aliases: Vec<String> },
    /// A sibling cctop on the Cloudflare account, offered as `name:` like a
    /// host, and why its last poll failed when it did.
    Peer {
        name: String,
        offline: Option<String>,
    },
    /// A directory on a host, and why it cannot be used if it cannot.
    Remote {
        host: String,
        path: String,
        problem: Option<String>,
    },
}

impl Hit {
    /// What the field holds once this is taken.
    pub fn text(&self) -> String {
        match self {
            Hit::Dir(dir) => cctop_core::util::tildify(&dir.to_string_lossy()),
            Hit::Host { name, .. } | Hit::Peer { name, .. } => format!("{name}:"),
            Hit::Remote { host, path, .. } => format!("{host}:{path}"),
        }
    }

    /// What Tab fills in: the text, ready to go one level deeper.
    fn fill(&self) -> String {
        match self {
            Hit::Host { .. } | Hit::Peer { .. } => self.text(),
            _ => format!("{}/", self.text().trim_end_matches('/')),
        }
    }
}

/// Where a remote launch is going, as accepted from the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTarget {
    pub host: String,
    /// As typed: `~` and `~/…` are the host's home.
    pub path: String,
    /// The directory as the host resolves it, when the host could be asked.
    pub resolved: Option<String>,
    pub facts: Option<RemoteFacts>,
    /// Why the sandbox could not use it, as of the check. Blocks the agents
    /// that mount; the shell, which mounts nothing, still goes.
    pub problem: Option<String>,
    /// Why it was taken without asking the host: offline, or not connected
    /// yet. The sandbox checks it in the tab instead.
    pub unchecked: Option<String>,
    /// The host is a sibling on the Cloudflare account, not an ssh host: the
    /// agent runs *there*, started by that cctop ([`cctop_core::remote_open`]),
    /// rather than here under `cctop sandbox`.
    pub peer: bool,
}

impl RemoteTarget {
    pub fn spelled(&self) -> String {
        format!("{}:{}", self.host, self.path)
    }
}

/// What the worker is asked to find out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Connect(String),
    List {
        host: String,
        dir: String,
    },
    Repos(String),
    Agents(String),
    /// Which agents a sibling has: asked of it as an ssh host is, though
    /// through its tunnel.
    PeerAgents(String),
    Check {
        host: String,
        path: String,
    },
}

/// What it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Connected {
        host: String,
        result: Result<String, String>,
    },
    Listed {
        host: String,
        dir: String,
        result: Result<Option<Listing>, String>,
    },
    Repos {
        host: String,
        result: Result<Vec<String>, String>,
    },
    Agents {
        host: String,
        result: Result<Vec<String>, String>,
    },
    PeerAgents {
        host: String,
        result: Result<cctop_core::peer::Agents, String>,
    },
    Checked {
        host: String,
        path: String,
        result: Result<RemoteFacts, String>,
    },
}

/// Answer one [`Ask`]. Blocking — up to a connect deadline or a listing
/// timeout — so the worker runs it on a thread of its own.
///
/// `connect` and `runner` are passed in so the tests can stand in for ssh.
pub fn answer(
    ask: Ask,
    runner: &dyn Runner,
    connect: &dyn Fn(&str) -> Result<(), String>,
) -> Answer {
    match ask {
        Ask::Connect(host) => {
            let result = connect(&host).and_then(|()| remote_fs::home(runner, &host));
            Answer::Connected { host, result }
        }
        Ask::List { host, dir } => {
            let result = remote_fs::list(runner, &host, &dir);
            Answer::Listed { host, dir, result }
        }
        Ask::Repos(host) => {
            let result = remote_fs::repos(runner, &host);
            Answer::Repos { host, result }
        }
        Ask::Agents(host) => {
            let result = remote_fs::agents(runner, &host);
            Answer::Agents { host, result }
        }
        Ask::PeerAgents(host) => {
            let result = match cctop_core::peer::find(&host) {
                Some(peer) => peer.ask_agents(),
                None => Err("it is not on the account now".to_string()),
            };
            Answer::PeerAgents { host, result }
        }
        Ask::Check { host, path } => {
            let result = remote_fs::check(runner, &host, &path);
            Answer::Checked { host, path, result }
        }
    }
}

/// How the picked launcher row would reach a remote location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// Through `cctop sandbox --agent <agent>`.
    Sandbox(String),
    /// The login shell, over `ssh -t`: it mounts nothing and needs nothing.
    Shell(String),
    /// Not at all, and the sentence that says so.
    No(String),
}

/// Look the launcher row's command up: an agent goes by the sandbox's table,
/// the user's own shell goes over ssh, and anything else stays here.
pub fn reach_of(argv: &[String]) -> Reach {
    let label = tabs::label_of(argv);
    let name = label
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    if cctop_core::alias::AGENTS
        .split_whitespace()
        .any(|a| a == name)
    {
        return match cctop_core::sandbox::reach(&name) {
            cctop_core::sandbox::Reach::Local => Reach::No(cctop_core::sandbox::local_only(&name)),
            _ => Reach::Sandbox(name),
        };
    }
    let shell = std::env::var("SHELL").unwrap_or_default();
    match argv {
        [only] if !shell.is_empty() && *only == shell => Reach::Shell(name),
        _ => Reach::No(cctop_core::sandbox::local_only(&name)),
    }
}

/// A sibling the field offers, as the last listing of the account left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerHost {
    pub name: String,
    /// Why its last poll failed, when it did.
    pub offline: Option<String>,
}

/// The siblings on the Cloudflare account, as this process last found them.
/// Not read under test, where the list is process-wide and other tests'.
pub(super) fn peer_hosts() -> Vec<PeerHost> {
    match cfg!(test) {
        true => Vec::new(),
        false => cctop_core::peer::known()
            .into_iter()
            .map(|(name, offline)| PeerHost { name, offline })
            .collect(),
    }
}

/// The projects a sibling's rows report, as directories to start in there,
/// matching what is typed after `machine:`.
///
/// What the sibling already says about itself, and nothing more: there is no
/// way to list a directory on a sibling, and its sessions' projects are the
/// directories on it most worth starting in anyway. Last used first, as the
/// local list is. A path typed in full is still taken as typed — the sibling
/// checks it before it starts anything.
pub(super) fn peer_projects(sessions: &[Session], machine: &str, typed: &str) -> Vec<String> {
    let mut rows: Vec<&Session> = sessions
        .iter()
        .filter(|s| s.remote.as_ref().is_some_and(|r| r.host == machine))
        .filter(|s| cctop_core::remote_open::dir_ok(s.label_source.trim()))
        .filter(|s| !s.label_source.trim().is_empty())
        .collect();
    rows.sort_by(|a, b| b.last_active.cmp(&a.last_active));
    let typed = typed.trim();
    let needle = typed.to_lowercase();
    let mut seen = HashSet::new();
    rows.into_iter()
        .map(|s| s.label_source.trim().to_string())
        .filter(|dir| match typed.contains('/') || typed.starts_with('~') {
            true => dir.starts_with(typed) && dir != typed,
            // A bare word is a project's name, matched anywhere in its last
            // part, the way the local list matches one.
            false => dir
                .rsplit('/')
                .next()
                .is_some_and(|leaf| leaf.to_lowercase().contains(&needle)),
        })
        .filter(|dir| seen.insert(dir.clone()))
        .take(dirs::MAX_HITS)
        .collect()
}

/// What a remote tab is called: the agent, then where it works.
///
/// How it gets there is the bar's mark before the label (see
/// [`Pane::transport`](tabs::Pane::transport)), not part of the name, so a
/// rename keeps it. The agent first, because a tab's harness is read off the
/// front of its name and that is what picks which screen phrases mean
/// "working" and "asking". `@` rather than the ` · ` a session opened on a
/// sibling puts after its host, so which side is the machine reads the same
/// way in both.
pub(super) fn remote_label(agent: &str, host: &str) -> String {
    format!("{agent}@{host}")
}

/// Hosts offered beside the local directories before one is in the field, at
/// most: enough to show that hosts are on offer, few enough to leave room for
/// the projects.
const HOSTS_SHOWN: usize = 2;

impl App {
    /// Start connecting to `host` unless that has begun already — or retry it,
    /// when `retry` and it was offline. A host that is connected and has not
    /// said which agents it has is asked that again.
    pub(super) fn preconnect(&mut self, host: &str, retry: bool) {
        let fresh = match self.ssh_states.get(host) {
            None => true,
            Some(state) => retry && matches!(state.conn, Conn::Offline(_)),
        };
        if fresh {
            self.ssh_states
                .insert(host.to_string(), HostState::connecting());
            let _ = self
                .tx
                .send(worker::Request::Location(Ask::Connect(host.to_string())));
        } else if retry
            && let Some(state) = self.ssh_states.get(host)
            && matches!(state.conn, Conn::Ready { .. })
            && state.agents.is_none()
        {
            let _ = self
                .tx
                .send(worker::Request::Location(Ask::Agents(host.to_string())));
        }
    }

    /// Ask the sibling `host` which agents it has, every time the launcher is
    /// aimed at it: what is installed there is its own to say, as the web
    /// launcher has it. What it said last stands until it answers.
    pub(super) fn ask_peer_agents(&mut self, host: &str) {
        self.peer_agents.entry(host.to_string()).or_default();
        let _ = self
            .tx
            .send(worker::Request::Location(Ask::PeerAgents(host.to_string())));
    }

    /// Why the sibling `host` would start nothing, when it has said so.
    pub(super) fn peer_refuses(&self, host: &str) -> Option<String> {
        match self.peer_agents.get(host) {
            Some(Some(Ok(there))) if !there.actions => {
                Some(format!("{host} serves with actions off: it starts nothing"))
            }
            _ => None,
        }
    }

    /// The line under the launcher's list while the agents on it are this
    /// machine's though the launch is a sibling's. `true` marks a warning.
    pub fn peer_note(&self) -> Option<(String, bool)> {
        let host = &self.launch_remote.as_ref().filter(|t| t.peer)?.host;
        match self.peer_agents.get(host)? {
            None => Some((format!("asking {host} which agents it has…"), false)),
            Some(Err(why)) => Some((
                format!("{host} didn't say; these are this machine's ({why})"),
                true,
            )),
            Some(Ok(_)) => None,
        }
    }

    /// The suggestions for `host:path`: what is listed under the directory
    /// being typed, and, for a bare name, the repositories the scan found.
    ///
    /// Asks for what it does not have yet — a connection, a listing — and
    /// offers what it has; the answer redraws the list when it lands.
    pub(super) fn remote_hits(&mut self, host: &str, path: &str) -> Vec<Hit> {
        self.preconnect(host, false);
        let Some(state) = self.ssh_states.get(host) else {
            return Vec::new();
        };
        if !matches!(state.conn, Conn::Ready { .. }) {
            return Vec::new();
        }
        let (dir, _) = split_remote(path.trim());
        let listing = match state.dirs.get(&dir) {
            Some(Dir::Listed(listing)) => Some(listing),
            _ => None,
        };
        let mut hits: Vec<Hit> =
            cctop_core::remote_launch::suggest(path, state.repos.as_deref(), listing)
                .into_iter()
                .map(|s| Hit::Remote {
                    host: host.to_string(),
                    path: s.path,
                    problem: s.problem,
                })
                .collect();
        if !state.dirs.contains_key(&dir) {
            if let Some(state) = self.ssh_states.get_mut(host) {
                state.dirs.insert(dir.clone(), Dir::Pending);
            }
            let _ = self.tx.send(worker::Request::Location(Ask::List {
                host: host.to_string(),
                dir,
            }));
        }
        hits.truncate(dirs::MAX_HITS);
        hits
    }

    /// The hosts matching a bare word, as hits: the siblings on the account
    /// first — a machine already running cctop is the likelier place to
    /// want an agent — then the ssh hosts.
    pub(super) fn host_hits(&self, word: &str) -> Vec<Hit> {
        let needle = word.trim().to_lowercase();
        let peers = self
            .peer_hosts
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&needle))
            .filter(|p| self.is_peer(&p.name))
            .map(|p| Hit::Peer {
                name: p.name.clone(),
                offline: p.offline.clone(),
            });
        let ssh = self
            .ssh_hosts
            .iter()
            .filter(|h| h.matches(&needle))
            .map(|h| Hit::Host {
                name: h.name.clone(),
                aliases: h.aliases.clone(),
            });
        peers.chain(ssh).collect()
    }

    /// Whether `host` in the field is a sibling on the Cloudflare account
    /// rather than an ssh host.
    ///
    /// An ssh host of the same name wins, as it does for a row
    /// ([`cctop_core::reach::reach`]): it is the one the user named, and the
    /// one whose directories can be listed.
    pub(super) fn is_peer(&self, host: &str) -> bool {
        self.peer_hosts.iter().any(|p| p.name == host)
            && !self
                .ssh_hosts
                .iter()
                .any(|h| h.name == host || h.aliases.iter().any(|a| a == host))
    }

    /// The suggestions for `machine:path` on a sibling: the projects its
    /// rows report.
    pub(super) fn peer_hits(&self, machine: &str, path: &str) -> Vec<Hit> {
        peer_projects(&self.sessions, machine, path)
            .into_iter()
            .map(|path| Hit::Remote {
                host: machine.to_string(),
                path,
                problem: None,
            })
            .collect()
    }

    /// Local suggestions with the matching hosts after them, sharing the
    /// field's few lines: hosts get at most [`HOSTS_SHOWN`] of them unless the
    /// directories leave more.
    pub(super) fn with_hosts(&self, local: Vec<Hit>, word: &str) -> Vec<Hit> {
        let hosts = self.host_hits(word);
        let reserve = hosts.len().min(HOSTS_SHOWN);
        let mut out: Vec<Hit> = local.into_iter().take(dirs::MAX_HITS - reserve).collect();
        let room = dirs::MAX_HITS - out.len();
        out.extend(hosts.into_iter().take(room));
        out
    }

    /// An answer from the worker: move the host's state on, and redraw the
    /// suggestions if the field is open and nothing in it is highlighted —
    /// the same rule [`App::got_repos`] keeps, so a highlight never moves.
    pub(super) fn got_location(&mut self, answer: Answer) {
        // Only while the launcher is up: closed, nobody is waiting any more.
        let waiting =
            (self.mode == Mode::Launch && self.recent_wait.is_some()).then(|| answer.clone());
        match answer {
            Answer::Connected { host, result } => {
                let Some(state) = self.ssh_states.get_mut(&host) else {
                    return;
                };
                match result {
                    Ok(home) => {
                        let first = !matches!(state.conn, Conn::Ready { .. });
                        state.conn = Conn::Ready { home };
                        if state.repos.is_none() {
                            state.repos = Some(Vec::new());
                            let _ = self
                                .tx
                                .send(worker::Request::Location(Ask::Repos(host.clone())));
                        }
                        if first {
                            let _ = self
                                .tx
                                .send(worker::Request::Location(Ask::Agents(host.clone())));
                        }
                    }
                    Err(why) => state.conn = Conn::Offline(why),
                }
            }
            Answer::Listed { host, dir, result } => {
                if let Some(state) = self.ssh_states.get_mut(&host) {
                    let listed = match result {
                        Ok(Some(listing)) => Dir::Listed(listing),
                        Ok(None) => Dir::Missing,
                        Err(why) => Dir::Failed(why),
                    };
                    state.dirs.insert(dir, listed);
                }
            }
            Answer::Repos { host, result } => {
                if let Some(state) = self.ssh_states.get_mut(&host) {
                    state.repos = Some(result.unwrap_or_default());
                }
            }
            Answer::Agents { host, result } => {
                if let Some(state) = self.ssh_states.get_mut(&host)
                    && let Ok(agents) = result
                {
                    // A failure is "nothing known", not "nothing there": the
                    // launcher then offers what this machine has and sandboxes
                    // it, which is what it did before it could ask — and asks
                    // again the next time it opens.
                    state.agents = Some(agents);
                }
                // The list the launcher was opened with is now out of date:
                // the host has agents this machine does not, or lacks ones it
                // has. Rebuilt where the launcher is aimed at this host.
                if self.mode == Mode::Launch
                    && self
                        .launch_remote
                        .as_ref()
                        .is_some_and(|target| target.host == host)
                {
                    self.refresh_launch_offer(false);
                }
            }
            Answer::PeerAgents { host, result } => {
                self.peer_agents.insert(host, Some(result));
                if self.mode == Mode::Launch {
                    let on = |app: &App| Some(app.launch_offer.get(app.launch_cursor)?.label());
                    let was = on(self);
                    self.refresh_launch_offer(false);
                    // The list can shrink here, as an ssh host's never does.
                    // Said, or Enter would start whatever moved up.
                    if let Some(gone) = was.filter(|was| on(self).as_ref() != Some(was)) {
                        self.set_status(format!("{gone} is not on that machine"));
                    }
                }
            }
            Answer::Checked { host, path, result } => {
                if self.launch_cwd_checking.as_ref() == Some(&(host.clone(), path.clone())) {
                    self.launch_cwd_checking = None;
                    if self.mode == Mode::LaunchCwd {
                        self.checked_remote(host, path, result);
                    }
                }
            }
        }
        if self.mode == Mode::LaunchCwd && self.launch_cwd_pick.is_none() {
            self.launch_cwd_suggest();
        }
        if let Some(answer) = waiting {
            self.recent_answered(&answer);
        }
        self.needs_redraw = true;
    }

    /// Take `host:path` from the field: checked on the host first when it is
    /// connected, taken as it is when it is not.
    ///
    /// Not connected means the host would not answer without a prompt, or has
    /// not answered yet; neither is a reason to refuse it — the sandbox in the
    /// tab connects interactively and checks the same things there.
    pub(super) fn accept_remote(&mut self, host: &str, path: &str) {
        let path = match path.trim() {
            "" => "~".to_string(),
            path => path.to_string(),
        };
        // A sibling is not asked here: it checks the directory itself before
        // it starts anything, and says why in the tab when it cannot.
        if self.is_peer(host) {
            if !cctop_core::remote_open::dir_ok(&path) {
                self.refuse_launch_cwd(format!("a path on {host} starts with / or ~"));
                return;
            }
            let offline = self
                .peer_hosts
                .iter()
                .find(|p| p.name == host)
                .and_then(|p| p.offline.clone());
            self.take_remote(RemoteTarget {
                host: host.to_string(),
                path,
                resolved: None,
                facts: None,
                problem: None,
                unchecked: Some(offline.unwrap_or_else(|| format!("{host} checks it"))),
                peer: true,
            });
            return;
        }
        let unchecked = match self.ssh_states.get(host).map(|s| &s.conn) {
            Some(Conn::Ready { .. }) => {
                self.launch_cwd_checking = Some((host.to_string(), path.clone()));
                let _ = self.tx.send(worker::Request::Location(Ask::Check {
                    host: host.to_string(),
                    path,
                }));
                self.needs_redraw = true;
                return;
            }
            Some(Conn::Offline(why)) => why.clone(),
            _ => "not connected yet".to_string(),
        };
        self.take_remote(RemoteTarget {
            host: host.to_string(),
            path,
            resolved: None,
            facts: None,
            problem: None,
            unchecked: Some(unchecked),
            peer: false,
        });
    }

    /// The host's answer about the directory being accepted.
    ///
    /// Refused in the field when the host has no such directory — that is a
    /// typo, and the field is where it can be fixed. A directory the agent
    /// could not work in — unreadable, read-only — is kept with that as the
    /// target's problem: it greys out the agents that mount, and leaves the
    /// shell, which does not, free to go there.
    fn checked_remote(&mut self, host: String, path: String, result: Result<RemoteFacts, String>) {
        let facts = match result {
            Ok(facts) => facts,
            Err(why) => {
                self.refuse_launch_cwd(format!("couldn't check on {host}: {why}"));
                return;
            }
        };
        if !facts.exists || !facts.is_dir {
            let what = match facts.exists {
                false => "no such directory",
                true => "not a directory",
            };
            self.refuse_launch_cwd(format!("{what} on {host}"));
            return;
        }
        let problem = remote_fs::verdict(&facts).err();
        self.take_remote(RemoteTarget {
            host,
            path,
            resolved: facts.resolved.clone(),
            facts: Some(facts),
            problem,
            unchecked: None,
            peer: false,
        });
    }

    fn take_remote(&mut self, target: RemoteTarget) {
        if target.peer {
            self.ask_peer_agents(&target.host);
        }
        self.launch_remote = Some(target);
        self.launch_cwd_bad = false;
        self.launch_cwd_why = None;
        self.mode = self.launch_cwd_from;
        // The offer is what can start *there*, so it moves with the location:
        // a host with an agent this machine lacks is the only way to offer it,
        // and one both have starts there, which is worth knowing before Enter.
        self.refresh_launch_offer(true);
        self.needs_redraw = true;
    }

    /// Keep the field open and say why what is in it was not taken.
    pub(super) fn refuse_launch_cwd(&mut self, why: String) {
        self.launch_cwd_bad = true;
        self.launch_cwd_why = Some(why);
        self.needs_redraw = true;
    }

    /// The line under the field while a host is in it and not ready: what is
    /// being waited on, or why it will not come. `true` marks a warning.
    pub fn location_note(&self) -> Option<(String, bool)> {
        if let Some((host, path)) = &self.launch_cwd_checking {
            return Some((format!("checking {host}:{path}…"), false));
        }
        let Typed::Remote { host, path } = parse(&self.launch_cwd_input) else {
            return None;
        };
        if self.is_peer(host) {
            let offline = self
                .peer_hosts
                .iter()
                .find(|p| p.name == host)
                .and_then(|p| p.offline.as_ref());
            return Some(match offline {
                Some(why) => (format!("{host} offline: {why}"), true),
                None if self.launch_cwd_hits.is_empty() => (
                    format!("{host}'s projects are offered as it reports them — or type a path"),
                    false,
                ),
                None => (
                    format!("{host}'s projects, through its Cloudflare tunnel"),
                    false,
                ),
            });
        }
        let state = self.ssh_states.get(host)?;
        match &state.conn {
            Conn::Connecting => Some((format!("connecting to {host}…"), false)),
            Conn::Offline(why) => Some((
                // Said in the tab's terms when a prompt is all it needs: that
                // is a host that works, only not from here.
                match why.contains("prompt") {
                    true => format!("{host}: {why} — the tab will ask"),
                    false => format!("{host} offline: {why}"),
                },
                true,
            )),
            Conn::Ready { .. } => {
                let (dir, _) = split_remote(path.trim());
                match state.dirs.get(&dir) {
                    Some(Dir::Pending) => Some((format!("listing {dir}…"), false)),
                    Some(Dir::Missing) => Some((format!("{dir} isn't there on {host}"), true)),
                    Some(Dir::Failed(why)) => Some((format!("couldn't list {dir}: {why}"), true)),
                    _ => None,
                }
            }
        }
    }

    /// The agents the ssh host `host` said it has, as of the last time it was
    /// asked — empty when it has not said, or could not.
    pub(super) fn remote_agents(&self, host: &str) -> &[String] {
        self.ssh_states
            .get(host)
            .and_then(|state| state.agents.as_deref())
            .unwrap_or_default()
    }

    /// Whether `host` has ever answered what it has. A host that has not is
    /// not the same as one with nothing: the one is worth waiting for, the
    /// other is a reason to say so.
    pub(super) fn remote_agents_known(&self, host: &str) -> bool {
        self.ssh_states
            .get(host)
            .is_some_and(|state| state.agents.is_some())
    }

    /// Whether `host` has `agent` itself. Unknown counts as no: the launch
    /// then takes the sandbox, which needs nothing on the host.
    pub(super) fn remote_has(&self, host: &str, agent: &str) -> bool {
        self.remote_agents(host).iter().any(|there| there == agent)
    }

    /// Why the launcher row `choice` cannot start in the remote location, or
    /// `None` if it can — or if the location is this machine.
    pub fn launch_blocked(&self, choice: &tabs::Choice) -> Option<String> {
        // It has a place of its own, wherever the launcher is aimed.
        if let tabs::Choice::Recent(row) = choice {
            return row.gone.clone();
        }
        let target = self.launch_remote.as_ref()?;
        match choice {
            // Reattaching lands wherever that agent already is.
            tabs::Choice::Waiting(_) | tabs::Choice::Recent(_) => None,
            tabs::Choice::Handoff(_) => Some("a handoff starts on this machine".to_string()),
            // A sibling starts the agents cctop knows and its own login shell
            // ([`peer_agent`]). The shell needs no more than an agent does: the
            // same link may start `claude --dangerously-skip-permissions`
            // there, which is a shell already.
            tabs::Choice::Start(_) if target.peer => self.peer_refuses(&target.host),
            // Asked of the same function that starts it, so a row cannot be
            // offered as usable and then refused on Enter.
            tabs::Choice::Start(argv) => self.remote_argv(argv, target).err(),
        }
    }

    /// How `argv` starts on `target`: the host's own agent when it has one,
    /// the sandbox when it does not and the agent's shell can be pointed at
    /// the host, or why neither is possible.
    ///
    /// The host's copy wins whenever it exists, whatever the agent: nothing is
    /// mounted, nothing is redirected, and every harness works that way, not
    /// only the two whose shell cctop knows how to point. The sandbox is the
    /// fallback that made a host without the agent useful in the first place.
    pub(super) fn remote_argv(
        &self,
        argv: &[String],
        target: &RemoteTarget,
    ) -> Result<(String, Vec<String>), String> {
        let profile =
            Self::profile_provider(&[agent_of(argv)]).and_then(|p| self.chosen_profile(p));
        self.remote_argv_as(argv, target, profile)
    }

    /// [`App::remote_argv`], under `profile`.
    fn remote_argv_as(
        &self,
        argv: &[String],
        target: &RemoteTarget,
        profile: Option<&cctop_core::config::Profile>,
    ) -> Result<(String, Vec<String>), String> {
        let agent = agent_of(argv);
        let reach = reach_of(argv);
        // A shell is a command, not one of the agents the scan asks about: it
        // goes over ssh because that is what a shell on the host *is*.
        if let Reach::Shell(name) = reach {
            return Ok((name, shell_argv(&target.host, &target.path)));
        }
        let native = self.remote_has(&target.host, &agent);
        if !native {
            match reach {
                // The host's own copy is the only thing that would have
                // worked, and it said it has none.
                Reach::No(why) if self.remote_agents_known(&target.host) => {
                    return Err(format!("{why}, and it is not on {}", target.host));
                }
                // It has not answered yet: say what cctop knows, and nothing
                // about a host that may still surprise.
                Reach::No(why) => return Err(why),
                _ => {
                    if let Some(why) = target.problem.as_ref() {
                        return Err(format!("can't work in {}: {why}", target.path));
                    }
                }
            }
        }
        let mut argv = match native {
            true => argv.to_vec(),
            false => {
                let exe = cctop_core::mux::own_exe();
                sandbox_argv(&exe, &agent, &target.host, &target.path)
            }
        };
        // The model and the permission setting, as the agent arguments
        // `cctop sandbox` hands on after the location — or, natively, as the
        // arguments the host's own agent is started with.
        argv.extend(self.options_for(&agent).options.flags(&agent)?);
        // The account `p` picked, carried the way a local launch carries it:
        // as the environment the sandbox, and so the agent it starts,
        // inherits. Not to the host's own agent: an account is a directory or
        // a token of this machine's, and the host has neither.
        let argv = match profile {
            Some(profile) if !native => cctop_core::config::argv_under_profile(argv, profile),
            _ => argv,
        };
        Ok(match native {
            true => (
                agent,
                cctop_core::remote_launch::agent_argv(&target.host, &target.path, &argv),
            ),
            false => (agent, argv),
        })
    }

    /// Start the launcher's pick in the remote location, the way
    /// [`App::remote_argv`] decided it should run.
    ///
    /// A harness the host has is its own copy over ssh and nothing about this
    /// machine is involved. One it lacks is this machine's, sandboxed: whatever
    /// path the host cannot mount here is mounted under cctop's cache instead,
    /// and the sandbox asks the host again before mounting.
    pub(super) fn launch_remote_choice(&mut self, choice: &tabs::Choice, target: &RemoteTarget) {
        if let Some(why) = self.launch_blocked(choice) {
            self.set_status(why);
            return;
        }
        let tabs::Choice::Start(argv) = choice else {
            return;
        };
        let wanted = self.options_for(&agent_of(argv));
        // Said rather than dropped: the row says `⑂ branch`, and an agent
        // started somewhere else instead would be the surprise.
        if wanted.branch.is_some() {
            self.set_status(
                "A worktree is made on this machine only — clear it in the options (→, ←)",
            );
            return;
        }
        let options = wanted.options;
        if target.peer {
            return self.launch_on_peer(argv, target, options);
        }
        let bare = argv;
        let (agent, argv) = match self.remote_argv(argv, target) {
            Ok(planned) => planned,
            Err(why) => {
                self.set_status(why);
                return;
            }
        };
        let host = target.host.clone();
        let own = tabs::Own::Mux(cctop_core::rmux::free_name(&format!("{agent}-{host}")));
        let mut pane = match tabs::Pane::launch(&argv, None, own) {
            Ok(pane) => pane,
            Err(error) => {
                self.set_status(format!("Could not start {agent} on {host}: {error}"));
                return;
            }
        };
        let label = remote_label(&agent, &host);
        pane.label = label.clone();
        // A shell is ssh, and a sandbox's files are on the host over ssh.
        pane.transport = Some(cctop_core::reach::Transport::Ssh);
        let record = self.launch_record(bare, None);
        self.launched(record, pane.pid, pane.rmux.clone());
        let picked = Self::profile_provider(std::slice::from_ref(&agent))
            .and_then(|provider| self.chosen_profile(provider));
        // The host's own agent has the host's own login, whatever was picked;
        // said only when the pick would have changed something.
        let mut login = String::new();
        match self.remote_has(&host, &agent) {
            false => pane.profile = picked.map(|p| p.name.clone()),
            true if picked.is_some_and(|p| {
                !cctop_core::config::argv_under_profile(Vec::new(), p).is_empty()
            }) =>
            {
                login = format!(" with {host}'s own login");
            }
            true => {}
        }
        let kept = match pane.outlives_cctop() {
            true => " — it will outlive cctop",
            false => "",
        };
        match self.launch_into {
            LaunchInto::Split { stacked } => {
                let Some(tab) = self.active_tab() else { return };
                tab.split(pane, stacked);
            }
            LaunchInto::Tab => {
                self.tabs.push(tabs::Tab::new(pane));
                self.go_to_tab(self.tabs.len());
            }
        }
        self.set_status(format!(
            "Started {label} in {}{login}{kept}",
            target.spelled()
        ));
    }

    /// Start the launcher's pick on a sibling: a tab here running this
    /// cctop's `mux launch`, which asks the sibling's serve to start the
    /// agent in its own rmux and bridges this terminal to it.
    ///
    /// No ssh anywhere, and no account of this machine's: the account is one
    /// of the sibling's, as it named them, and goes by name for the sibling to
    /// look up. Where none was picked here, or it named fewer than two — or
    /// is too old to name any — none goes, and the sibling starts it as it
    /// always did.
    fn launch_on_peer(
        &mut self,
        argv: &[String],
        target: &RemoteTarget,
        options: cctop_core::launch_opts::Options,
    ) {
        let bare = argv;
        let agent = peer_agent(argv);
        let exe = cctop_core::mux::own_exe();
        let account = Self::profile_provider(std::slice::from_ref(&agent))
            .and_then(|provider| self.peer_account_to_send(&target.host, provider));
        let spec = cctop_core::remote_open::NewAgent {
            agent: agent.clone(),
            dir: target.path.clone(),
            options,
            account: account.clone(),
        };
        let argv = match cctop_core::remote_open::new_argv(&target.host, &exe, &spec) {
            Ok(argv) => argv,
            Err(why) => {
                self.set_status(why);
                return;
            }
        };
        let host = &target.host;
        let own = tabs::Own::Mux(cctop_core::rmux::free_name(&format!("{agent}-{host}")));
        let mut pane = match tabs::Pane::launch(&argv, None, own) {
            Ok(pane) => pane,
            Err(error) => {
                self.set_status(format!("Could not start {agent} on {host}: {error}"));
                return;
            }
        };
        let label = remote_label(&agent, host);
        pane.label = label.clone();
        pane.transport = Some(cctop_core::reach::Transport::Peer);
        let record = self.launch_record(bare, None);
        self.launched(record, pane.pid, pane.rmux.clone());
        match self.launch_into {
            LaunchInto::Split { stacked } => {
                let Some(tab) = self.active_tab() else { return };
                tab.split(pane, stacked);
            }
            LaunchInto::Tab => {
                self.tabs.push(tabs::Tab::new(pane));
                self.go_to_tab(self.tabs.len());
            }
        }
        // Not on the pane's `profile`: that names one of this machine's
        // accounts, whose limits the border would then show.
        let as_account = account.map(|a| format!(" as {a}")).unwrap_or_default();
        self.set_status(format!(
            "Starting {label}{as_account} in {}, through its Cloudflare tunnel",
            target.spelled()
        ));
    }
}

/// The agent a launcher row starts, by name: `claude` for `env X=1
/// /usr/bin/claude`.
/// What a sibling is asked to start for the launcher row `argv`: an agent by
/// its name, and the one other row — this machine's login shell — as
/// [`SHELL`](cctop_core::remote_open::SHELL), the sibling's own, which need
/// not be this one's or even exist there under that path.
pub(super) fn peer_agent(argv: &[String]) -> String {
    let agent = agent_of(argv);
    match cctop_core::alias::AGENTS
        .split_whitespace()
        .any(|a| a == agent)
    {
        true => agent,
        false => cctop_core::remote_open::SHELL.to_string(),
    }
}

pub(super) fn agent_of(argv: &[String]) -> String {
    tabs::label_of(argv)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Shared prefix of several strings, cut to a whole character.
pub(super) fn shared_prefix(texts: &[String]) -> String {
    let Some(first) = texts.first() else {
        return String::new();
    };
    let mut end = first.len();
    for text in &texts[1..] {
        end = first
            .char_indices()
            .zip(text.chars())
            .find(|((_, a), b)| a != b)
            .map_or(end.min(text.len()), |((i, _), _)| i.min(end));
    }
    first[..end].to_string()
}

/// What Tab fills in when nothing is highlighted and the hits are not all
/// local directories: the one hit, ready to go deeper, or as far as several
/// agree.
pub(super) fn complete_mixed(typed: &str, hits: &[Hit]) -> Option<String> {
    let filled = match hits {
        [] => return None,
        [one] => one.fill(),
        many => {
            let texts: Vec<String> = many.iter().map(Hit::text).collect();
            shared_prefix(&texts)
        }
    };
    (filled.chars().count() > typed.trim().chars().count() && filled != typed).then_some(filled)
}

/// Take what Tab or Enter fills in for a highlighted hit.
pub(super) fn fill_of(hit: &Hit) -> String {
    hit.fill()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cctop_core::remote_fs::LocalSh;
    use ratatui::crossterm::event::KeyCode;
    use std::sync::mpsc::{Receiver, channel};

    /// A host with the agent runs it there — any agent, not only the two whose
    /// shell cctop can point at a host — and one without falls back to the
    /// sandbox, which is what made a host that lacks it useful before.
    #[test]
    fn what_the_host_has_runs_there_and_what_it_hasnt_is_sandboxed() {
        let mut app = app_with_requests().0;
        let target = |host: &str| RemoteTarget {
            host: host.to_string(),
            path: "~/src".into(),
            resolved: None,
            facts: None,
            problem: None,
            unchecked: None,
            peer: false,
        };
        let devbox = target("devbox");
        let claude = vec!["claude".to_string()];

        // Not on the host: the agent runs here, with its shell pointed there.
        told_agents(&mut app, &[]);
        let (agent, argv) = app.remote_argv(&claude, &devbox).expect("sandbox");
        assert_eq!(agent, "claude");
        assert_eq!(&argv[..2], ["env", "CCTOP_SANDBOX_HOLD=1"]);
        assert!(argv.iter().any(|w| w == "sandbox"), "{argv:?}");

        // On the host: its own copy, over ssh, with no sandbox involved.
        told_agents(&mut app, &["claude"]);
        let (_, argv) = app.remote_argv(&claude, &devbox).expect("native");
        assert_eq!(&argv[..2], ["ssh", "-t"]);
        assert!(argv.contains(&"devbox".to_string()));
        let line = argv.last().expect("line");
        assert!(line.contains("claude"), "{line}");
        assert!(!line.contains("sandbox"), "sandboxed anyway: {line}");

        // An account is this machine's: it goes with the agent that runs here
        // and not with the one that runs there.
        let work = cctop_core::config::Profile {
            provider: Provider::Claude,
            name: "work".into(),
            dir: "/home/me/.claude-work".into(),
            source: cctop_core::config::AccountSource::Directory,
        };
        let (_, argv) = app
            .remote_argv_as(&claude, &devbox, Some(&work))
            .expect("native");
        assert!(!argv.last().expect("line").contains("claude-work"));
        told_agents(&mut app, &[]);
        let (_, argv) = app
            .remote_argv_as(&claude, &devbox, Some(&work))
            .expect("sandbox");
        assert!(
            argv.iter().any(|w| w.ends_with("/.claude-work")),
            "{argv:?}"
        );

        // An agent with no way to redirect its own shell is only usable there,
        // and says so when it is not.
        let devin = vec!["devin".to_string()];
        assert!(
            app.remote_argv(&devin, &devbox)
                .is_err_and(|why| why.contains("not on devbox"))
        );
        told_agents(&mut app, &["devin"]);
        let (_, argv) = app.remote_argv(&devin, &devbox).expect("native");
        assert!(argv.last().expect("line").contains("devin"));
    }

    /// The offer follows the host's agents without moving the cursor off the
    /// row it was on — a list that reshuffles under a cursor makes Enter start
    /// something other than the row highlighted.
    ///
    /// Anchored on whatever this machine actually offers rather than on a
    /// hard-coded command, because the row has to be in the rebuilt list for
    /// the rebuild to have anything to keep.
    #[test]
    fn a_rebuilt_offer_keeps_the_cursor_on_the_same_command() {
        let mut app = app_with_requests().0;
        app.launch_remote = Some(RemoteTarget {
            host: "devbox".into(),
            path: "~/src".into(),
            resolved: None,
            facts: None,
            problem: None,
            unchecked: None,
            peer: false,
        });
        told_agents(&mut app, &[]);
        app.launch_offer.clear();
        app.refresh_launch_offer(true);
        if app.launch_offer.is_empty() {
            // Nothing installed and no $SHELL: there is no row to hold.
            return;
        }
        let was = app.launch_offer.last().expect("a row").label();
        app.launch_cursor = app.launch_offer.len() - 1;

        // The host answers with every agent cctop knows, which is more than
        // this machine may have: the list grows around the row, and the row
        // under the cursor is still the same command.
        told_agents(&mut app, &["claude", "codex", "devin", "opencode", "pi"]);
        app.refresh_launch_offer(true);
        assert_eq!(
            app.launch_choices()[app.launch_cursor].label(),
            was,
            "the cursor moved off the row it was on"
        );
        let labels: Vec<String> = app.launch_choices().iter().map(|c| c.label()).collect();
        for agent in ["claude", "codex", "devin", "opencode", "pi"] {
            assert!(
                labels.iter().any(|label| label == agent),
                "the host's {agent} is not on the list: {labels:?}"
            );
        }
    }

    /// A scan that failed leaves the host unknown rather than empty.
    #[test]
    fn a_failed_agent_scan_is_not_a_host_without_agents() {
        let mut app = app_with_requests().0;
        app.preconnect("box", false);
        app.got_location(Answer::Agents {
            host: "box".into(),
            result: Err("timed out".into()),
        });
        assert!(!app.remote_agents_known("box"));
    }

    fn told_agents(app: &mut App, agents: &[&str]) {
        app.ssh_states.insert(
            "devbox".into(),
            HostState {
                conn: Conn::Ready {
                    home: "/home/me".into(),
                },
                repos: Some(Vec::new()),
                agents: Some(agents.iter().map(|a| a.to_string()).collect()),
                dirs: Default::default(),
            },
        );
    }

    /// The agents that have a way to run their commands on the host go through
    /// the sandbox; the shell goes over ssh; the rest are refused by name.
    #[test]
    fn each_launcher_row_knows_whether_it_can_go_remote() {
        let argv = |s: &str| vec![s.to_string()];
        assert_eq!(reach_of(&argv("claude")), Reach::Sandbox("claude".into()));
        assert_eq!(
            reach_of(&argv("/home/x/.opencode/bin/opencode")),
            Reach::Sandbox("opencode".into())
        );
        for agent in ["codex", "devin", "pi", "agy", "cursor-agent"] {
            assert_eq!(
                reach_of(&argv(agent)),
                Reach::No(format!("{agent} can't run commands on a remote host yet"))
            );
        }
        if let Ok(shell) = std::env::var("SHELL")
            && !shell.is_empty()
        {
            assert!(matches!(reach_of(&argv(&shell)), Reach::Shell(_)));
        }
        assert!(matches!(reach_of(&argv("htop")), Reach::No(_)));
    }

    #[test]
    fn a_remote_tab_is_named_for_its_agent_first() {
        let label = remote_label("opencode", "procdb");
        assert_eq!(cctop_core::screen::harness_of(&label), "opencode");
    }

    /// An App whose worker requests can be read back.
    fn app_with_requests() -> (App, Receiver<worker::Request>) {
        let (tx, rx) = channel();
        (
            App::with_prefs(Plan::Retail, tx, crate::UiPrefs::default()),
            rx,
        )
    }

    /// Answer every pending location request with `runner`, as the worker
    /// would — a stand-in ssh that runs the command here, in a fake home.
    fn serve(app: &mut App, rx: &Receiver<worker::Request>, runner: &dyn Runner, online: bool) {
        for _ in 0..10 {
            let asks: Vec<Ask> = rx
                .try_iter()
                .filter_map(|r| match r {
                    worker::Request::Location(ask) => Some(ask),
                    _ => None,
                })
                .collect();
            if asks.is_empty() {
                return;
            }
            for ask in asks {
                let connect = |_: &str| match online {
                    true => Ok(()),
                    false => Err("needs a password or key prompt".to_string()),
                };
                app.got_location(answer(ask, runner, &connect));
            }
        }
    }

    fn typed(app: &mut App, text: &str) {
        for c in text.chars() {
            app.on_key(crate::tests::key(KeyCode::Char(c)));
        }
    }

    fn remote_paths(app: &App) -> Vec<String> {
        app.launch_cwd_hits
            .iter()
            .filter_map(|h| match h {
                Hit::Remote { path, .. } => Some(path.clone()),
                _ => None,
            })
            .collect()
    }

    /// Typing a host connects to it, and the host's directories and
    /// repositories are then offered and completed like local ones.
    #[test]
    fn a_host_in_the_field_is_connected_to_and_its_paths_complete() {
        let home = tempfile::tempdir().expect("home");
        let home_path = home.path().canonicalize().expect("canonical");
        std::fs::create_dir_all(home_path.join("src/api/.git")).expect("repo");
        std::fs::create_dir_all(home_path.join("src/web")).expect("dir");
        std::fs::create_dir_all(home_path.join("notes")).expect("dir");
        let sh = LocalSh {
            home: home_path.clone(),
        };

        let (mut app, rx) = app_with_requests();
        app.mode = Mode::Launch;
        app.edit_launch_cwd();
        app.launch_cwd_input.clear();
        typed(&mut app, "box:");
        assert_eq!(
            app.ssh_states.get("box").map(|s| &s.conn),
            Some(&Conn::Connecting)
        );
        assert_eq!(
            app.location_note(),
            Some(("connecting to box…".to_string(), false))
        );
        serve(&mut app, &rx, &sh, true);
        assert_eq!(
            app.ssh_states.get("box").map(|s| s.conn.clone()),
            Some(Conn::Ready {
                home: home_path.to_string_lossy().into_owned()
            })
        );
        // The home's directories, and the repository the scan found.
        assert_eq!(remote_paths(&app), ["~/src/api", "~/notes", "~/src"]);

        // Into a directory: listed once, then completed from the cache.
        app.launch_cwd_input.set("box:~/src/".to_string());
        app.launch_cwd_edited();
        serve(&mut app, &rx, &sh, true);
        assert_eq!(remote_paths(&app), ["~/src/api", "~/src/web"]);
        // Tab completes as far as they agree, then outright.
        app.launch_cwd_input.set("box:~/src/w".to_string());
        app.launch_cwd_edited();
        assert!(
            rx.try_iter().next().is_none(),
            "a listed directory is not asked again"
        );
        app.on_key(crate::tests::key(KeyCode::Tab));
        assert_eq!(&*app.launch_cwd_input, "box:~/src/web/");
        // ↓ picks, Enter takes it after the host says it is usable.
        app.launch_cwd_input.set("box:~/src/".to_string());
        app.launch_cwd_edited();
        app.on_key(crate::tests::key(KeyCode::Down));
        app.on_key(crate::tests::key(KeyCode::Down));
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert!(app.launch_cwd_checking.is_some());
        serve(&mut app, &rx, &sh, true);
        assert_eq!(app.mode, Mode::Launch);
        let target = app.launch_remote.clone().expect("taken");
        assert_eq!(target.spelled(), "box:~/src/web");
        assert_eq!(
            target.resolved.as_deref(),
            Some(home_path.join("src/web").to_str().expect("utf8"))
        );
        assert_eq!(target.problem, None);
    }

    /// A directory the agent could not work in is marked, not hidden: it is
    /// still the way into the directories under it. One that is only awkward
    /// *here* — full of this machine's own files — is not marked at all: the
    /// sandbox mounts it somewhere else.
    #[test]
    fn an_unusable_remote_directory_is_marked_with_why() {
        use std::os::unix::fs::PermissionsExt;
        // Root writes anywhere, so a read-only directory is not one for it.
        // SAFETY: getuid cannot fail.
        if unsafe { libc::getuid() } == 0 {
            return;
        }
        let home = tempfile::tempdir().expect("home");
        let home_path = home.path().canonicalize().expect("canonical");
        std::fs::create_dir_all(home_path.join("full/inside")).expect("dir");
        std::fs::create_dir_all(home_path.join("frozen")).expect("dir");
        let frozen = home_path.join("frozen");
        std::fs::set_permissions(&frozen, std::fs::Permissions::from_mode(0o555)).expect("chmod");
        let sh = LocalSh { home: home_path };
        let (mut app, rx) = app_with_requests();
        app.mode = Mode::LaunchCwd;
        app.launch_cwd_input.set("box:f".to_string());
        app.launch_cwd_edited();
        serve(&mut app, &rx, &sh, true);
        assert_eq!(
            app.launch_cwd_hits,
            vec![
                Hit::Remote {
                    host: "box".into(),
                    path: "~/frozen".into(),
                    problem: Some("read-only on the host".into()),
                },
                Hit::Remote {
                    host: "box".into(),
                    path: "~/full".into(),
                    problem: None,
                },
            ]
        );
        // Taken anyway, it is kept with its problem, which greys the agents
        // that mount and not the shell.
        app.on_key(crate::tests::key(KeyCode::Down));
        app.on_key(crate::tests::key(KeyCode::Enter));
        serve(&mut app, &rx, &sh, true);
        let target = app.launch_remote.clone().expect("taken");
        assert_eq!(target.problem.as_deref(), Some("read-only on the host"));
        // "The host" is this machine under a local `sh` in this test, so its
        // own PATH would answer that it has every agent the developer does.
        // What is being checked here is the mount, so the host is taken at its
        // word that it has none.
        app.ssh_states
            .get_mut("box")
            .expect("the host was asked about")
            .agents = Some(Vec::new());
        let claude = tabs::Choice::Start(vec!["claude".into()]);
        assert!(
            app.launch_blocked(&claude)
                .is_some_and(|why| why.contains("can't work in ~/frozen"))
        );
        std::fs::set_permissions(&frozen, std::fs::Permissions::from_mode(0o755))
            .expect("chmod back");
        // A path the host does not have is refused in the field.
        app.edit_launch_cwd();
        app.launch_cwd_input.set("box:~/nope".to_string());
        app.launch_cwd_edited();
        app.on_key(crate::tests::key(KeyCode::Enter));
        serve(&mut app, &rx, &sh, true);
        assert_eq!(app.mode, Mode::LaunchCwd);
        assert_eq!(
            app.launch_cwd_why.as_deref(),
            Some("no such directory on box")
        );
    }

    /// One listing that timed out is not the directory's answer for the run:
    /// opening the field again asks again.
    #[test]
    fn a_failed_listing_is_asked_again_when_the_field_reopens() {
        let (mut app, rx) = app_with_requests();
        told_agents(&mut app, &[]);
        let dirs = |app: &mut App, dir: Dir| {
            let state = app.ssh_states.get_mut("devbox").unwrap();
            state.dirs.insert("~/src".into(), dir);
        };
        for broken in [Dir::Failed("timed out".into()), Dir::Missing] {
            dirs(&mut app, broken);
            app.edit_launch_cwd();
            app.launch_cwd_input.set("devbox:~/src/".to_string());
            app.launch_cwd_edited();
            assert!(
                rx.try_iter().any(|r| matches!(
                    r,
                    worker::Request::Location(Ask::List { dir, .. }) if dir == "~/src"
                )),
                "the directory was not asked about again"
            );
        }
    }

    /// `t` on a `--host` row asks the host which agents it has, though it was
    /// never typed in the field, and starts its own. A lookup that failed is
    /// neither "it has none" nor the last word.
    #[test]
    fn a_launch_from_a_hosts_row_asks_it_what_it_has() {
        let (mut app, rx) = app_with_requests();
        app.remote_hosts = vec![cctop_core::fleet::Host::parse("devbox").unwrap()];
        let mut row = crate::tests::session("away", true, "~/api");
        row.remote = Some(cctop_core::session::Remote {
            host: "devbox".into(),
            ..Default::default()
        });
        app.sessions = vec![row];
        app.refilter();
        let asks = |rx: &Receiver<worker::Request>| -> Vec<Ask> {
            rx.try_iter()
                .filter_map(|r| match r {
                    worker::Request::Location(ask) => Some(ask),
                    _ => None,
                })
                .collect()
        };
        let agents = |asks: &[Ask]| {
            asks.iter()
                .any(|a| matches!(a, Ask::Agents(h) if h == "devbox"))
        };

        app.launch_prompt(LaunchInto::Tab);
        assert!(matches!(&asks(&rx)[..], [Ask::Connect(h)] if h == "devbox"));
        app.got_location(Answer::Connected {
            host: "devbox".into(),
            result: Ok("/home/me".into()),
        });
        assert!(agents(&asks(&rx)));
        let codex = tabs::Choice::Start(vec!["codex".into()]);
        let unsure = app.launch_blocked(&codex).expect("nothing known yet");
        assert!(!unsure.contains("not on devbox"), "{unsure}");

        app.got_location(Answer::Agents {
            host: "devbox".into(),
            result: Err("timed out".into()),
        });
        assert!(!app.remote_agents_known("devbox"));
        app.launch_prompt(LaunchInto::Tab);
        assert!(agents(&asks(&rx)), "a failed lookup is asked again");

        app.got_location(Answer::Agents {
            host: "devbox".into(),
            result: Ok(vec!["codex".into()]),
        });
        assert_eq!(app.launch_blocked(&codex), None);
        app.launch_prompt(LaunchInto::Tab);
        assert!(asks(&rx).is_empty(), "a known host is not asked again");
    }

    /// A host that would need a prompt goes offline with the reason, the TUI
    /// never waits on it, and Enter still takes the location for the tab to
    /// check. Reopening the field tries again.
    #[test]
    fn a_host_that_will_not_connect_is_offline_and_still_usable() {
        let (mut app, rx) = app_with_requests();
        let sh = LocalSh {
            home: std::path::PathBuf::from("/"),
        };
        app.mode = Mode::LaunchCwd;
        app.launch_cwd_input.set("box:~/x".to_string());
        app.launch_cwd_edited();
        serve(&mut app, &rx, &sh, false);
        assert_eq!(
            app.ssh_states.get("box").map(|s| s.conn.clone()),
            Some(Conn::Offline("needs a password or key prompt".into()))
        );
        assert!(app.launch_cwd_hits.is_empty());
        let (note, warn) = app.location_note().expect("a note");
        assert!(warn && note.contains("needs a password"), "{note}");

        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Launch);
        let target = app.launch_remote.clone().expect("taken");
        assert_eq!(
            target.unchecked.as_deref(),
            Some("needs a password or key prompt")
        );

        // Opening the field again retries an offline host.
        app.edit_launch_cwd();
        assert_eq!(
            app.ssh_states.get("box").map(|s| s.conn.clone()),
            Some(Conn::Connecting)
        );
        // And Esc keeps the location that was taken.
        app.on_key(crate::tests::key(KeyCode::Esc));
        assert_eq!(app.launch_remote, Some(target));
    }

    /// The repository scan runs once per host, however often it connects.
    #[test]
    fn the_repository_scan_is_asked_once_per_host() {
        let (mut app, rx) = app_with_requests();
        app.preconnect("box", false);
        app.preconnect("box", false);
        let connected = || Answer::Connected {
            host: "box".into(),
            result: Ok("/home/x".into()),
        };
        app.got_location(connected());
        // Not answered is not "none": the launcher must not say so.
        assert!(!app.remote_agents_known("box"));
        app.got_location(Answer::Agents {
            host: "box".into(),
            result: Ok(vec!["codex".into()]),
        });
        app.got_location(connected());
        let asks: Vec<Ask> = rx
            .try_iter()
            .filter_map(|r| match r {
                worker::Request::Location(a) => Some(a),
                _ => None,
            })
            .collect();
        // Once each, and the agents with the repositories: what the host has
        // is asked on the same connect, so a launcher opened later knows.
        assert_eq!(
            asks,
            [
                Ask::Connect("box".into()),
                Ask::Repos("box".into()),
                Ask::Agents("box".into()),
            ]
        );
    }

    /// Hosts sit beside the local directories, as `name:`, and taking one puts
    /// it in the field rather than closing it.
    #[test]
    fn hosts_are_offered_beside_directories_and_taking_one_connects() {
        let (mut app, rx) = app_with_requests();
        app.mode = Mode::Launch;
        app.edit_launch_cwd();
        app.ssh_hosts = vec![cctop_core::ssh_config::Host {
            name: "nz-b-procurementdb1".into(),
            aliases: vec!["procdb".into()],
        }];
        app.launch_cwd_input.clear();
        typed(&mut app, "procdb");
        assert_eq!(
            app.launch_cwd_hits.last().map(Hit::text).as_deref(),
            Some("nz-b-procurementdb1:")
        );
        let at = app.launch_cwd_hits.len() - 1;
        app.launch_cwd_pick = Some(at);
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::LaunchCwd, "a host is not yet a folder");
        assert_eq!(&*app.launch_cwd_input, "nz-b-procurementdb1:");
        assert!(rx.try_iter().any(|r| matches!(
            r,
            worker::Request::Location(Ask::Connect(h)) if h == "nz-b-procurementdb1"
        )));
    }

    fn on_peer(app: &mut App, machine: &str, project: &str, when: &str) {
        let mut row = crate::tests::session(&format!("{machine}-{when}"), false, project);
        row.remote = Some(cctop_core::session::Remote {
            host: machine.into(),
            ..Default::default()
        });
        row.last_active = when.into();
        app.sessions.push(row);
    }

    /// A sibling on the account is offered beside the ssh hosts, and once it
    /// is in the field its rows' projects are offered — with no ssh asked,
    /// and nothing sent to the worker. Taking one points the launcher there.
    #[test]
    fn a_sibling_is_offered_and_its_projects_complete() {
        let (mut app, rx) = app_with_requests();
        app.mode = Mode::Launch;
        on_peer(&mut app, "desk", "/srv/api", "2026-10-02T00:00:00Z");
        on_peer(&mut app, "desk", "/home/me/notes", "2026-10-03T00:00:00Z");
        on_peer(&mut app, "other", "/srv/elsewhere", "2026-10-04T00:00:00Z");
        app.edit_launch_cwd();
        app.peer_hosts = vec![PeerHost {
            name: "desk".into(),
            offline: None,
        }];
        app.launch_cwd_input.clear();
        typed(&mut app, "de");
        assert_eq!(
            app.launch_cwd_hits.last(),
            Some(&Hit::Peer {
                name: "desk".into(),
                offline: None
            })
        );
        app.launch_cwd_pick = Some(app.launch_cwd_hits.len() - 1);
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(&*app.launch_cwd_input, "desk:");
        assert_eq!(remote_paths(&app), ["/home/me/notes", "/srv/api"]);
        typed(&mut app, "/s");
        assert_eq!(remote_paths(&app), ["/srv/api"]);
        assert!(
            !rx.try_iter()
                .any(|r| matches!(r, worker::Request::Location(_))),
            "a sibling is never asked over ssh"
        );
        app.on_key(crate::tests::key(KeyCode::Down));
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Launch);
        let target = app.launch_remote.clone().expect("taken");
        assert!(target.peer);
        assert_eq!(target.spelled(), "desk:/srv/api");

        // The agents go, and so does the shell — as the sibling's own.
        let claude = tabs::Choice::Start(vec!["claude".into()]);
        let codex = tabs::Choice::Start(vec!["codex".into()]);
        assert_eq!(app.launch_blocked(&claude), None);
        assert_eq!(app.launch_blocked(&codex), None, "no sandbox needed there");
        let shell = tabs::Choice::Start(vec!["/bin/zsh".into()]);
        assert_eq!(app.launch_blocked(&shell), None);
        assert_eq!(peer_agent(&["/bin/zsh".into()]), "shell");
        assert_eq!(peer_agent(&["claude".into()]), "claude");

        // A path that is neither absolute nor under the home is refused in
        // the field, as the sibling would refuse it.
        app.edit_launch_cwd();
        app.peer_hosts = vec![PeerHost {
            name: "desk".into(),
            offline: None,
        }];
        app.launch_cwd_input.set("desk:srv".to_string());
        app.launch_cwd_edited();
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::LaunchCwd);
        assert!(app.launch_cwd_why.is_some());
    }

    /// The launcher aimed at a sibling asks it what it has and offers that
    /// and its shell, nothing of this machine's; one that does not say leaves
    /// this machine's list up, with a line saying whose it is; and one with
    /// actions off is offered but starts nothing.
    #[test]
    fn a_sibling_is_offered_its_own_agents_only() {
        let (mut app, rx) = app_with_requests();
        app.mode = Mode::Launch;
        app.take_remote(RemoteTarget {
            host: "desk".into(),
            path: "/srv/api".into(),
            resolved: None,
            facts: None,
            problem: None,
            unchecked: None,
            peer: true,
        });
        assert!(
            rx.try_iter()
                .any(|r| matches!(r, worker::Request::Location(Ask::PeerAgents(h)) if h == "desk"))
        );
        assert!(app.peer_note().unwrap().0.contains("asking desk"));
        let said = |names: &[&str], actions| Answer::PeerAgents {
            host: "desk".into(),
            result: Ok(cctop_core::peer::Agents {
                names: names.iter().map(|n| n.to_string()).collect(),
                actions,
            }),
        };
        let fresh = |app: &App| -> Vec<String> {
            app.launch_choices()
                .iter()
                .filter_map(|c| match c {
                    tabs::Choice::Start(argv) => Some(peer_agent(argv)),
                    _ => None,
                })
                .collect()
        };
        app.got_location(said(&["devin", "pi"], true));
        assert_eq!(fresh(&app), ["devin", "pi", "shell"]);
        assert_eq!(app.peer_note(), None);

        app.got_location(said(&["devin"], false));
        let devin = tabs::Choice::Start(vec!["devin".into()]);
        assert!(app.launch_blocked(&devin).unwrap().contains("actions off"));

        app.got_location(Answer::PeerAgents {
            host: "desk".into(),
            result: Err("its cctop is too old to say".into()),
        });
        let (note, warn) = app.peer_note().unwrap();
        assert!(warn && note.contains("too old"), "{note}");
        assert_eq!(app.launch_blocked(&devin), None);
        let here: Vec<String> = tabs::harnesses(&[], true)
            .iter()
            .map(|a| peer_agent(a))
            .collect();
        if !here.is_empty() {
            assert_eq!(fresh(&app), here);
        }
    }

    /// An ssh host of the same name wins over a sibling, as it does for a
    /// row: it is the one the user named.
    #[test]
    fn an_ssh_host_of_the_same_name_is_not_a_sibling() {
        let mut app = crate::tests::test_app();
        app.peer_hosts = vec![PeerHost {
            name: "box".into(),
            offline: None,
        }];
        assert!(app.is_peer("box"));
        app.ssh_hosts = vec![cctop_core::ssh_config::Host {
            name: "box".into(),
            aliases: vec![],
        }];
        assert!(!app.is_peer("box"));
        assert!(
            app.host_hits("bo")
                .iter()
                .all(|h| matches!(h, Hit::Host { .. })),
            "offered once, as the ssh host"
        );
    }

    #[test]
    fn completion_of_mixed_hits_goes_as_far_as_they_agree() {
        let remote = |p: &str| Hit::Remote {
            host: "h".into(),
            path: p.into(),
            problem: None,
        };
        assert_eq!(
            complete_mixed("h:~/s", &[remote("~/src"), remote("~/srv")]),
            Some("h:~/sr".into())
        );
        assert_eq!(
            complete_mixed("h:~/sr", &[remote("~/src")]),
            Some("h:~/src/".into())
        );
        assert_eq!(
            complete_mixed("h:~/sr", &[remote("~/src"), remote("~/srv")]),
            None
        );
        let host = Hit::Host {
            name: "procdb".into(),
            aliases: vec![],
        };
        assert_eq!(complete_mixed("pro", &[host]), Some("procdb:".into()));
        assert_eq!(shared_prefix(&["héllo".into(), "hélp".into()]), "hél");
    }
}
