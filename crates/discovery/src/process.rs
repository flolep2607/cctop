//! OS process attribution: map running agent processes onto sessions.
//!
//! Hidden: cctop-core drives it with what only cctop knows (its hooks' own
//! claims); the crate's public listing wraps it.
//!
//! The Node original shelled out to `ps`, then `lsof` in PID chunks,
//! re-parsing text output twice a second. `sysinfo` exposes the same facts
//! (parent, cmdline, cwd, start time, CPU, RSS) as typed data, so all of that
//! goes away.

use crate::session::Discovered;
use std::collections::{HashMap, HashSet};
use sysinfo::{
    Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, Signal, System, UpdateKind,
};

/// Cycles an exited child stays visible before being dropped from the list.
/// Without this, short-lived tool subprocesses flicker in and out.
const PROC_LINGER_TICKS: u8 = 3;

#[derive(Debug, Clone)]
pub struct ProcEntry {
    pub pid: u32,
    pub cpu: f32,
    pub memory: u64,
    pub args: String,
    pub is_root: bool,
    /// Recently exited; retained briefly so the list doesn't flicker.
    pub ghost: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ProcInfo {
    pub pids: usize,
    pub cpu: f32,
    pub memory: u64,
    pub command: String,
    pub process_list: Vec<ProcEntry>,
}

/// How a stop that worked went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// The signal was delivered; the process is on its way out.
    Signalled,
    /// Nothing was running by then. What a stop is for — the agent not
    /// running — is already true, so this is not a failure: the row was a
    /// moment out of date, and a refresh is all it needs.
    AlreadyExited,
}

/// Gracefully stop an agent root process by PID.
///
/// The process table is refreshed immediately before sending the signal, so a
/// PID that exited after the confirmation dialog is told apart from one that
/// was signalled, rather than either being reported as the other.
pub fn terminate(pid: u32) -> Result<Stopped, String> {
    let mut sys = System::new();
    let process_pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[process_pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    let Some(process) = sys.process(process_pid) else {
        return Ok(Stopped::AlreadyExited);
    };
    match process.kill_with(Signal::Term) {
        Some(true) => Ok(Stopped::Signalled),
        Some(false) => Err(format!("permission denied stopping process {pid}")),
        None => Err("graceful termination is not supported on this platform".into()),
    }
}

/// A running agent with no matching transcript yet.
#[derive(Debug, Clone)]
pub struct Orphan {
    pub provider: crate::Provider,
    pub cwd: String,
    /// Whose process it is, in [`Discovered::owner`]'s terms, so the row it
    /// becomes is shown under the right user.
    pub owner: Option<String>,
}

pub struct Collector {
    sys: System,
    /// Discovered key -> pid -> (entry, remaining linger ticks).
    ghosts: HashMap<String, HashMap<u32, (ProcEntry, u8)>>,
    orphans: HashMap<String, Orphan>,
    /// Why each root was given to the session it was given to, newest collect
    /// only. See [`Collector::attributions`].
    attributions: Vec<Attribution>,
    /// Discovered id -> the process tree its own hook reported running under.
    /// See [`Collector::set_hook_claims`].
    claims: HashMap<String, Vec<u32>>,
    /// See [`Collector::held`].
    held: HashSet<String>,
}

/// One process, and the rule that decided which session owns it.
///
/// Recorded where the decision is made rather than re-derived by whatever wants
/// to explain it: a second copy of this reasoning is a second copy that can
/// disagree with the first, and the whole value of an explanation is that it is
/// the real one.
#[derive(Debug, Clone)]
pub struct Attribution {
    pub pid: u32,
    /// `provider:session_id`, or `provider:_pid_N` for a process no transcript
    /// claims.
    pub key: String,
    /// The command line, as far as it is worth printing.
    pub argv: String,
    /// The rule: which of the four ways this process found its session.
    pub rule: &'static str,
    /// What the rule matched on — a uuid, a title, a directory.
    pub matched: String,
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

/// Background daemons that are not interactive sessions.
///
/// Matched per argv element, not per word of the joined command line: a prompt
/// is one argument, and `claude "restart the dev server"` is a session.
fn is_daemon(tokens: &[String]) -> bool {
    tokens.iter().any(|tok| {
        matches!(tok.as_str(), "app-server" | "server" | "daemon")
            || tok.ends_with("/app-server")
            || tok.ends_with("/daemon")
    })
}

/// OpenCode's server modes: `opencode serve` (often installed as a background
/// service) and `opencode web` run for days with no conversation of their own,
/// and each showed up as a session row with nothing in it.
///
/// Only the subcommand position counts — the first argument, or the second
/// for a node-hosted build whose first is the script — so a session that was
/// merely asked about serving something is still a session.
fn is_opencode_service(tokens: &[String]) -> bool {
    tokens
        .iter()
        .skip(1)
        .take(2)
        .any(|t| t == "serve" || t == "web")
}

/// macOS `.app` bundle paths, excluding the Claude Code binary that Claude for
/// Mac ships inside one.
fn is_app_bundle(args: &str) -> bool {
    (args.contains(".app/") || args.contains(".app\\")) && !args.contains("/claude-code/")
}

fn tokens_of(p: &sysinfo::Process) -> Vec<String> {
    p.cmd()
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect()
}

/// The executable's comparable command name, if the kernel let us read it.
fn exe_stem(p: &sysinfo::Process) -> Option<String> {
    p.exe()
        .map(|e| command_stem(&e.to_string_lossy()))
        .filter(|n| !n.is_empty())
}

fn basename(s: &str) -> &str {
    s.rsplit(['/', '\\']).next().unwrap_or(s)
}

/// When `pid` started, in clock ticks since boot.
///
/// Read from `/proc` directly, as cctop-core's hook ancestry walk is: the hook
/// asks this on the agent's time.
pub fn start_time(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // `comm` is parenthesised and may hold spaces and parens of its own, so
    // fields are counted from the last `)`: state is the first after it, and
    // starttime (field 22 of the whole line) the twentieth.
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

/// The background servers Codex runs for `homes`: the app-server its sessions
/// share, and that server's updater.
///
/// One server holds every session, so it can never be the process of any one
/// row: its CPU is all of theirs, and stopping it stops them all. Codex records
/// each beside its start time, which is what tells a server from a later
/// process that was given its pid.
fn codex_daemons(homes: impl Iterator<Item = std::path::PathBuf>) -> HashSet<u32> {
    homes
        .flat_map(|home| {
            ["daemon.pid", "daemon-updater.pid"].map(|f| home.join("app-server-daemon").join(f))
        })
        .filter_map(|file| {
            let record: serde_json::Value =
                serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
            let pid = u32::try_from(record.get("pid")?.as_u64()?).ok()?;
            let ticks = record.pointer("/processIdentity/startTicks")?.as_u64()?;
            (start_time(pid) == Some(ticks)).then_some(pid)
        })
        .collect()
}

/// When `pid` started, in seconds since the epoch.
///
/// `/proc/<pid>/stat` counts a process's start in clock ticks since boot, and
/// `/proc/stat`'s `btime` says when boot was.
pub fn started_epoch(pid: u32) -> Option<i64> {
    let ticks = start_time(pid)?;
    let boot: i64 = std::fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    // SAFETY: sysconf has no preconditions.
    let per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    (per_second > 0).then(|| boot + (ticks / per_second as u64) as i64)
}

/// Strip a path and any `.js`/`.exe` suffix to get a comparable command name.
pub fn command_stem(s: &str) -> String {
    let base = basename(s);
    base.strip_suffix(".js")
        .or_else(|| base.strip_suffix(".exe"))
        .unwrap_or(base)
        .to_ascii_lowercase()
}

/// Detect a Node process whose *script argument* is `codex`.
///
/// Checking only that "codex" appears somewhere in the command line would match
/// any process with `~/.codex/...` in its arguments.
fn is_node_hosted_codex(tokens: &[String]) -> bool {
    is_node_hosted_agent(tokens, "codex")
}

fn is_codex_process(name: &str, tokens: &[String]) -> bool {
    is_codex_binary(name)
        || is_sandboxed_codex_launcher(name, tokens)
        // The managed sandbox can expose only its argv[0] as the process name;
        // `app-server` is the Codex-specific proof that this is the agent
        // root, rather than a generic sandbox helper.
        || (name == "codex-linux-sandbox" && tokens.iter().any(|t| t == "app-server"))
        || (name == "node" && is_node_hosted_codex(tokens))
}

fn is_sandboxed_codex_launcher(name: &str, tokens: &[String]) -> bool {
    if !matches!(name, "bwrap" | "codex-linux-sandbox") {
        return false;
    }
    let launches_codex = tokens
        .iter()
        .any(|token| is_codex_binary(&command_stem(token)));
    launches_codex
        && (flag_value(tokens, "--command-cwd").is_some()
            || flag_value(tokens, "--sandbox-policy-cwd").is_some())
}

/// Codex release archives keep the target triple in the executable name when
/// users run them without renaming (for example
/// `codex-x86_64-unknown-linux-musl`). Do not use a broad `codex-` prefix here:
/// helper processes such as `codex-linux-sandbox` are descendants, not agent
/// roots in their own right.
fn is_codex_binary(name: &str) -> bool {
    name == "codex"
        || (name.starts_with("codex-")
            && (name.contains("-unknown-linux-")
                || name.ends_with("-apple-darwin")
                || name.ends_with("-pc-windows-msvc")))
}

/// Generic agent daemons do not represent an interactive session, but Codex
/// editor integrations run active sessions through `codex app-server`. Those
/// processes have no UUID argument, so they must reach the cwd-based fallback
/// below instead of being discarded as daemons up front.
fn exclude_agent_process(name: &str, tokens: &[String], args: &str) -> bool {
    is_app_bundle(args) || (is_daemon(tokens) && !is_codex_process(name, tokens))
}

fn is_node_hosted_agent(tokens: &[String], agent: &str) -> bool {
    tokens
        .iter()
        .skip(1)
        .take(3)
        .find(|t| !t.starts_with('-'))
        .is_some_and(|script| command_stem(script) == agent)
}

/// Claude Code is not always installed as a file called `claude`.
///
/// Both the native installer (`~/.local/share/claude/versions/<version>`) and
/// the remote/web harness (`~/.claude/remote/ccd-cli/<version>`) ship it as a
/// version-named binary, so the executable name is something like `2.1.222`.
/// Since the name is derived from the executable path, it never says `claude`
/// for those installs and the process would be discarded as unrelated.
///
/// `argv[0]` still says `claude`, so trust it first and only fall back to
/// matching the install path for launchers that exec by absolute path.
fn is_claude_binary(name: &str, tokens: &[String]) -> bool {
    name == "claude" || tokens.first().is_some_and(|argv0| is_claude_argv0(argv0))
}

pub fn is_claude_argv0(argv0: &str) -> bool {
    command_stem(argv0) == "claude"
        || argv0.contains("/.claude/remote/ccd-cli/")
        || argv0.contains("\\.claude\\remote\\ccd-cli\\")
        || argv0.contains("/claude/versions/")
        || argv0.contains("\\claude\\versions\\")
}

/// Who owns `pid`: the owner of `/proc/<pid>`, which is the process's real
/// uid and needs no permission to see — unlike its `cwd` or `environ`. A
/// process that vanished between the scan and this check has none, and is
/// dropped, which is the answer the next scan would give anyway.
fn proc_uid(pid: u32) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(format!("/proc/{pid}"))
        .ok()
        .map(|m| m.uid())
}

/// Whether a process owned by `uid` is one cctop running as `me` should show.
///
/// Root, including under `sudo`, sees every process while it is sweeping every
/// home ([`crate::paths::OTHER_HOMES`]): someone running cctop as root on a
/// shared machine is asking what every agent on it is doing, and root can read
/// each one's directory and transcripts to say so. Everyone else — and root
/// with the sweep turned off — sees their own, since without the owner's
/// transcripts the process alone would be a `$0.00` row in an `unknown`
/// directory.
fn visible_to(uid: u32, me: u32, sweeping: bool) -> bool {
    uid == me || (me == 0 && sweeping)
}

/// Sessions ranked for attribution, keyed by provider, owner and whatever a
/// process would name to reach them — a working directory, or a resume id.
///
/// The owner is in the key because a directory is not an identity across
/// users. Two people with `~/src/app` checked out at the same absolute path —
/// a shared `/srv/app`, a container mounting one tree for everyone — would
/// otherwise have root pair one user's agent with the other's transcript, and
/// report the second user's spend as the first's CPU. A process's owner comes
/// from its uid ([`crate::paths::owner_for_uid`]) and a session's from the
/// home its transcript was read out of, and only equal ones meet.
///
/// Most recently active first, since a directory usually holds many finished
/// sessions and only the newest are plausibly live, and one resume id can lead
/// to several sessions — the original and every one resumed from it.
type Index<'a> = HashMap<(crate::Provider, Option<&'a str>, &'a str), Vec<&'a Discovered>>;

fn index_by<'a>(
    sessions: impl Iterator<Item = &'a Discovered>,
    value: impl Fn(&'a Discovered) -> &'a str,
) -> Index<'a> {
    let mut index: Index<'a> = HashMap::new();
    for s in sessions {
        index
            .entry((s.provider, s.owner.as_deref(), value(s)))
            .or_default()
            .push(s);
    }
    for candidates in index.values_mut() {
        candidates.sort_by(|a, b| {
            b.touched()
                .cmp(a.touched())
                .then_with(|| a.session_id.cmp(&b.session_id))
        });
    }
    index
}

/// Cheap rejection test, run over every process on the machine before any
/// command line is copied out of `sysinfo`.
///
/// It must stay a strict superset of the per-provider tests below: a process it
/// rejects is never looked at again. Everything it needs is the executable stem
/// and `argv[0]`, both of which are already in hand.
fn could_be_agent(name: &str, argv0: Option<&str>) -> bool {
    matches!(
        name,
        // `node` hosts the JS-packaged builds of codex, opencode and pi.
        "claude" | "node" | "opencode" | "opencode-cli" | "pi"
        // Codex's sandbox launchers, which can be the agent root themselves.
        | "bwrap" | "codex-linux-sandbox"
        // Devin's ACP backend, spawned per session by the CLI and by editor
        // integrations.
        | "devin"
        // Mistral Vibe's frontend, which the `vibe` launcher execs into.
        | "vibe-rs"
        // The Antigravity CLI.
        | "agy"
    ) || is_codex_binary(name)
        || argv0.is_some_and(is_claude_argv0)
}

/// Locate a `resume` argument and return its value plus the index it came from.
///
/// Both spellings occur in the wild: `--resume VALUE` as separate tokens, and
/// `--resume=VALUE` as one. Handling only the first form silently loses every
/// session started by a harness that uses the second.
fn resume_value(tokens: &[String]) -> Option<(&str, usize)> {
    for (i, t) in tokens.iter().enumerate() {
        if let Some(v) = t.strip_prefix("--resume=") {
            return Some((v, i));
        }
        if t == "resume" || t == "--resume" {
            return tokens.get(i + 1).map(|v| (v.as_str(), i + 1));
        }
    }
    None
}

/// The session UUID a process was resumed with, if it was resumed by UUID.
///
/// `agy` calls the flag `--conversation`, with `-r` and `--resume` for short.
/// Read for it alone, so an `-r` that means something else elsewhere stays so.
fn resume_uuid(provider: crate::Provider, tokens: &[String]) -> Option<&str> {
    let value = match provider {
        crate::Provider::Antigravity => ["--conversation", "-r", "--resume"]
            .iter()
            .find_map(|flag| flag_value(tokens, flag))?,
        _ => resume_value(tokens)?.0,
    };
    crate::paths::is_full_uuid(value).then_some(value)
}

/// Whether an `agy` process is a conversation someone has open in a terminal,
/// rather than a tool, a server, or a headless `-p` run.
///
/// The subcommand is the first word that is neither a flag nor a flag's value:
/// `agy --add-dir ../x server start` is a server, and `agy -i "update"` is a
/// session that was asked something. A server or a headless run may well be
/// working in a conversation, and [`Collector::held`] says so — but neither is
/// a process to type at, so neither is ever a root.
fn is_agy_session(tokens: &[String]) -> bool {
    let mut args = tokens.iter().skip(1).map(String::as_str);
    let first_word = loop {
        match args.next() {
            Some(
                "--add-dir"
                | "--agent"
                | "--conversation"
                | "--effort"
                | "--log-file"
                | "--mode"
                | "--model"
                | "--project"
                | "--prompt-interactive"
                | "-i"
                | "--resume"
                | "-r"
                | "--settings",
            ) => _ = args.next(),
            Some(flag) if flag.starts_with('-') => {}
            word => break word,
        }
    };
    let subcommand = matches!(
        first_word,
        Some(
            "acp"
                | "agent"
                | "agents"
                | "changelog"
                | "conversations"
                | "help"
                | "install"
                | "login"
                | "logout"
                | "mcp"
                | "mic-serve"
                | "models"
                | "plugin"
                | "plugins"
                | "remote-control"
                | "server"
                | "update"
                | "usage"
        )
    );
    let headless = tokens.iter().skip(1).any(|t| {
        let flag = t.split_once('=').map_or(t.as_str(), |(flag, _)| flag);
        matches!(flag, "-p" | "--print" | "--prompt" | "--bg-updater")
    });
    !subcommand && !headless
}

/// Who holds each exclusive `flock` in a `/proc/locks` listing, by inode.
///
/// Only a held lock counts: a line with `->` is a process waiting for one.
fn flock_holders(locks: &str) -> HashMap<u64, u32> {
    locks
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace().skip(1);
            if (fields.next()?, fields.nth(1)?) != ("FLOCK", "WRITE") {
                return None;
            }
            let pid = fields.next()?.parse().ok()?;
            let inode = fields.next()?.rsplit(':').next()?.parse().ok()?;
            Some((inode, pid))
        })
        .collect()
}

/// The conversations an `agy` process has open, newest first, as (session key,
/// holder).
///
/// `agy` takes an exclusive `flock` on `presence/<conversation>.lock` for as
/// long as it has a conversation open, so this is a match it states rather
/// than one cctop infers — and the one that follows a conversation switched
/// inside a running `agy`. Only listed rows are asked about: a subagent's
/// conversation may hold a lock of its own.
fn agy_presence(sessions: &[&Discovered], locks: &str) -> Vec<(String, u32)> {
    use std::os::unix::fs::MetadataExt;
    let holders = flock_holders(locks);
    let mut held: Vec<(&Discovered, u32)> = sessions
        .iter()
        .filter(|s| s.provider == crate::Provider::Antigravity)
        .filter_map(|s| {
            let (app_dir, id) = crate::session::antigravity::locate(s.data_file.as_deref()?)?;
            let lock = app_dir.join("presence").join(format!("{id}.lock"));
            let pid = holders.get(&std::fs::metadata(lock).ok()?.ino())?;
            Some((*s, *pid))
        })
        .collect();
    held.sort_by(|a, b| b.0.touched().cmp(a.0.touched()));
    held.into_iter().map(|(s, pid)| (s.key(), pid)).collect()
}

fn session_value(tokens: &[String]) -> Option<&str> {
    for (i, token) in tokens.iter().enumerate() {
        if let Some(value) = token.strip_prefix("--session=") {
            return (!value.is_empty()).then_some(value);
        }
        if let Some(value) = token.strip_prefix("-s=") {
            return (!value.is_empty()).then_some(value);
        }
        if token == "--session" || token == "-s" {
            return tokens.get(i + 1).map(String::as_str);
        }
    }
    None
}

/// The session `pi --session <value>` opened: `value` is an id, the path of a
/// session file, or enough of an id to be the only one.
fn pi_session_named<'a>(
    sessions: &[&'a Discovered],
    value: &str,
    owner: Option<&str>,
) -> Option<&'a Discovered> {
    let mine = || {
        sessions
            .iter()
            .copied()
            .filter(|s| s.provider == crate::Provider::Pi && s.owner.as_deref() == owner)
    };
    mine()
        .find(|s| {
            s.session_id == value || s.data_file.as_deref() == Some(std::path::Path::new(value))
        })
        .or_else(|| {
            let mut starts = mine().filter(|s| s.session_id.starts_with(value));
            starts.next().filter(|_| starts.next().is_none())
        })
}

fn flag_value<'a>(tokens: &'a [String], flag: &str) -> Option<&'a str> {
    for (i, token) in tokens.iter().enumerate() {
        if let Some(value) = token.strip_prefix(&format!("{flag}=")) {
            return (!value.is_empty()).then_some(value);
        }
        if token == flag {
            return tokens.get(i + 1).map(String::as_str);
        }
    }
    None
}

/// The free-text title a process was resumed with (Claude for Mac form).
///
/// Titles can contain spaces, so for the separate-token spelling everything
/// after the flag belongs to the title.
fn resume_title(tokens: &[String]) -> Option<String> {
    let (value, idx) = resume_value(tokens)?;
    if tokens.get(idx).is_some_and(|t| t.starts_with("--resume=")) {
        return (!value.is_empty()).then(|| value.to_string());
    }
    let rest = tokens.get(idx..)?;
    (!rest.is_empty()).then(|| rest.join(" ").trim().to_string())
}

impl Collector {
    pub fn new() -> Self {
        Collector {
            sys: System::new(),
            ghosts: HashMap::new(),
            orphans: HashMap::new(),
            attributions: Vec::new(),
            claims: HashMap::new(),
            held: HashSet::new(),
        }
    }

    /// Record what each session's own hooks said about where they are running.
    ///
    /// Kept on the collector rather than passed to [`collect`](Self::collect)
    /// because the two arrive on different clocks: hook events land whenever an
    /// agent does something, and a walk happens when a walk happens. The map is
    /// replaced wholesale, so a session that has gone quiet stops being claimed
    /// when the UI drops it.
    pub fn set_hook_claims(&mut self, claims: HashMap<String, Vec<u32>>) {
        self.claims = claims;
    }

    pub fn orphans(&self) -> &HashMap<String, Orphan> {
        &self.orphans
    }

    /// Keys of the sessions some process has open that is not one to type at:
    /// an `agy` server or a headless `agy -p`. Running, with no root.
    pub fn held(&self) -> &HashSet<String> {
        &self.held
    }

    /// How the last [`collect`](Self::collect) matched processes to sessions.
    ///
    /// The answer to "why does cctop think this session is not running", which
    /// is not a question any other output can answer: a row shows the verdict
    /// and nothing about how it was reached. Read by `cctop why`.
    pub fn attributions(&self) -> &[Attribution] {
        &self.attributions
    }

    /// Aggregate CPU/memory per session, keyed by `provider:session_id`.
    ///
    /// Takes anything that is a [`Discovered`] record, so cctop-core can hand
    /// in its own sessions as they are rather than copying them out.
    pub fn collect<S: AsRef<Discovered>>(&mut self, sessions: &[S]) -> HashMap<String, ProcInfo> {
        let sessions: Vec<&Discovered> = sessions.iter().map(AsRef::as_ref).collect();
        self.collect_in(&sessions)
    }

    fn collect_in(&mut self, sessions: &[&Discovered]) -> HashMap<String, ProcInfo> {
        // A process's command line and executable never change for its lifetime
        // (an exec makes it a different process, which `sysinfo` notices by its
        // start time and re-reads in full), so re-reading `/proc/<pid>/cmdline`
        // and re-`readlink`ing `/proc/<pid>/exe` on every tick is pure waste.
        // A cwd genuinely can change, so that one stays unconditional.
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_cwd(UpdateKind::Always)
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_memory()
                .with_cpu()
                .without_tasks(),
        );
        self.orphans.clear();
        self.attributions.clear();
        self.held.clear();
        // Filled as the decisions below are made, and moved onto `self` at the
        // end: `self` is borrowed immutably as `sys` for the length of this.
        let mut found: Vec<Attribution> = Vec::new();
        let sys = &self.sys;

        // Every process contributes its place in the tree and its resource
        // usage, and nothing else: copying out command lines for all of them is
        // what used to make this scale with the size of the machine rather than
        // with the number of agents. The few processes that turn out to matter
        // read theirs back out of `sys` further down.
        struct Proc {
            ppid: u32,
            cpu: f32,
            memory: u64,
            /// Seconds since the epoch, used to pair concurrent processes in one
            /// directory with the sessions they most plausibly started.
            start_time: u64,
        }
        /// A process that survived the cheap name filter, with the command line
        /// the provider tests need.
        struct Candidate {
            pid: u32,
            /// Whose sessions this process may be matched to; see [`Index`].
            owner: Option<String>,
            name: String,
            tokens: Vec<String>,
            args: String,
        }

        // SAFETY: getuid has no preconditions and cannot fail.
        let me = unsafe { libc::getuid() };
        let sweeping = !crate::paths::OTHER_HOMES.is_empty();
        let mut procs: HashMap<u32, Proc> = HashMap::with_capacity(sys.processes().len());
        let mut candidates: Vec<Candidate> = Vec::new();
        for (pid, p) in sys.processes() {
            // Threads share their process's command line, so every one of them
            // matches the same session. Left in, they compete to be picked as
            // the root — nondeterministically, since map order isn't stable —
            // and whichever thread wins reports its own CPU and no children.
            if p.thread_kind().is_some() {
                continue;
            }
            let pid = pid.as_u32();
            procs.insert(
                pid,
                Proc {
                    ppid: p.parent().map(Pid::as_u32).unwrap_or(0),
                    cpu: p.cpu_usage(),
                    memory: p.memory(),
                    start_time: p.start_time(),
                },
            );

            let argv0 = p.cmd().first().map(|a| a.to_string_lossy());
            let name = exe_stem(p).unwrap_or_else(|| match &argv0 {
                Some(a) => command_stem(a),
                None => command_stem(&p.name().to_string_lossy()),
            });
            if !could_be_agent(&name, argv0.as_deref()) {
                continue;
            }
            // A zombie has exited and is only waiting for its parent to reap
            // it — rmux has been seen to leave an opencode in that state for
            // days. It is not running anything, so it is not a running agent;
            // it stays in `procs` only so the tree around it is intact.
            if matches!(p.status(), ProcessStatus::Zombie | ProcessStatus::Dead) {
                continue;
            }
            // On a shared machine every user's agents are in the process table,
            // but only ours can own a row unless we are root; see `visible_to`.
            // The rest stay in `procs`, since an ancestor walk may still pass
            // through another user's process.
            let Some(uid) = proc_uid(pid).filter(|&uid| visible_to(uid, me, sweeping)) else {
                continue;
            };
            let tokens = tokens_of(p);
            candidates.push(Candidate {
                pid,
                owner: crate::paths::owner_for_uid(uid),
                name,
                args: tokens.join(" "),
                tokens,
            });
        }
        // Map order is not stable, so fix it before anything claims a session:
        // `claim_root` and the title match below both prefer the lowest PID.
        candidates.sort_by_key(|c| c.pid);

        let daemons = codex_daemons(
            crate::paths::codex_sessions_roots()
                .iter()
                .filter_map(|sessions| Some(sessions.parent()?.to_path_buf())),
        );
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for (pid, s) in &procs {
            // Started by whichever session came first, and not its work.
            if daemons.contains(pid) {
                continue;
            }
            children.entry(s.ppid).or_default().push(*pid);
        }

        // A cctop launched inside the managed Codex sandbox has a bwrap
        // ancestor whose command line contains the Codex launcher. Other
        // bwrap processes are short-lived tool sandboxes and must not affect
        // session liveness.
        let mut current_ancestors = HashSet::new();
        let mut current = Some(std::process::id());
        while let Some(pid) = current {
            if !current_ancestors.insert(pid) {
                break;
            }
            current = procs
                .get(&pid)
                .and_then(|s| (s.ppid != 0).then_some(s.ppid));
        }

        // --- Identify agent root processes and attribute them to sessions ---
        let mut roots: HashMap<String, u32> = HashMap::new();
        let mut unmatched: Vec<(u32, crate::Provider, Option<String>)> = Vec::new();

        // Candidate sessions per working directory, for the cwd-based
        // fallback. More than one can be running at once, so keep them all and
        // rank rather than collapsing to a single winner.
        let cwd_index = index_by(
            sessions
                .iter()
                .copied()
                .filter(|s| !s.label_source.is_empty()),
            |s| s.label_source.as_str(),
        );

        // Sessions by the id a process would name to reach them. A resume
        // forks the transcript, and the newest of the sessions an id leads to
        // is the one the process is actually in.
        let launched_index = index_by(sessions.iter().copied(), Discovered::launched_as);

        // Which agent a candidate process is, if it is one at all. Hoisted out
        // of the attribution loop because the hook claims below have to know it
        // before the loop starts: a chain that reached a Claude process must not
        // be allowed to claim it for a Codex session.
        let provider_of = |snap: &Candidate| -> Option<crate::Provider> {
            if daemons.contains(&snap.pid)
                || exclude_agent_process(&snap.name, &snap.tokens, &snap.args)
            {
                return None;
            }
            let is_claude = is_claude_binary(&snap.name, &snap.tokens);
            let is_codex = is_codex_process(&snap.name, &snap.tokens)
                && (snap.name != "bwrap" || current_ancestors.contains(&snap.pid));
            let is_opencode = (matches!(snap.name.as_str(), "opencode" | "opencode-cli")
                || (snap.name == "node" && is_node_hosted_agent(&snap.tokens, "opencode")))
                && !is_opencode_service(&snap.tokens);
            let is_pi = snap.name == "pi"
                || (snap.name == "node" && is_node_hosted_agent(&snap.tokens, "pi"));
            // The `acp` subcommand is the agent backend; the bare `devin` CLI
            // that spawns it is the session's frontend, and every other
            // subcommand (`auth`, `mcp`, `models`, …) is a short-lived tool
            // that must not become a phantom session row.
            let is_devin = snap.name == "devin" && snap.tokens.iter().any(|t| t == "acp");
            // `vibe-rs` is the session; the Python app server it spawns is its
            // child. Its `mcp` and `update` subcommands are short-lived tools.
            //
            // ponytail: matched to a session by working directory, so two Vibe
            // sessions in one directory share the newest row. The store's
            // `active/<id>.lock.json` names each session's app-server pid, which
            // would attribute them exactly. The Python-only CLI runs as a
            // `python` process and is not matched at all.
            let is_vibe = snap.name == "vibe-rs"
                && !snap
                    .tokens
                    .iter()
                    .skip(1)
                    .any(|t| matches!(t.as_str(), "mcp" | "update" | "help"));
            let is_agy = snap.name == "agy" && is_agy_session(&snap.tokens);
            if is_agy {
                Some(crate::Provider::Antigravity)
            } else if is_opencode {
                Some(crate::Provider::OpenCode)
            } else if is_pi {
                Some(crate::Provider::Pi)
            } else if is_devin {
                Some(crate::Provider::Devin)
            } else if is_vibe {
                Some(crate::Provider::Vibe)
            } else if is_codex {
                Some(crate::Provider::Codex)
            } else if is_claude {
                Some(crate::Provider::Claude)
            } else {
                None
            }
        };

        // What each session's own hook said it is running under, resolved to one
        // process. This is the only attribution an agent states rather than one
        // cctop infers: `cctop hook` is spawned by the agent, so the chain it
        // reported contains the agent's pid, and cctop need only recognise which
        // link of it is an agent at all.
        //
        // Nearest link first, so an agent launched from inside another agent
        // claims itself rather than its host. Newest session first, so a stale
        // claim from a session that has since been resumed cannot outrank the
        // live one when a pid is reused.
        let agent_pids: HashMap<u32, crate::Provider> = candidates
            .iter()
            .filter_map(|c| provider_of(c).map(|p| (c.pid, p)))
            .collect();
        let hook_claimed = hook_claims(sessions, &self.claims, &agent_pids, &daemons);

        // Which `agy` has which conversation open. The holder must itself be an
        // `agy`, since an inode number alone says nothing of its filesystem.
        let agys: HashSet<u32> = candidates
            .iter()
            .filter(|c| c.name == "agy")
            .map(|c| c.pid)
            .collect();
        let mut present: HashMap<u32, String> = HashMap::new();
        if !agys.is_empty() {
            let locks = std::fs::read_to_string("/proc/locks").unwrap_or_default();
            for (key, pid) in agy_presence(sessions, &locks) {
                if agent_pids.contains_key(&pid) && !present.contains_key(&pid) {
                    present.insert(pid, key);
                } else if agys.contains(&pid) {
                    self.held.insert(key);
                }
            }
        }

        let registries: Vec<std::path::PathBuf> = crate::paths::claude_projects_roots()
            .iter()
            .filter_map(|projects| Some(projects.parent()?.join("sessions")))
            .collect();
        // In a session with no transcript to show yet. The directory's other
        // sessions are certainly not it, so these skip the match by directory.
        let mut unlisted: HashSet<u32> = HashSet::new();

        for snap in &candidates {
            let pid = snap.pid;
            let Some(provider) = provider_of(snap) else {
                continue;
            };

            if provider == crate::Provider::Claude
                && let Some(id) = registered_session(pid, &registries)
            {
                let listed = sessions.iter().find(|s| {
                    s.provider == provider && s.session_id == id && s.owner == snap.owner
                });
                if let Some(session) = listed {
                    found.push(Attribution {
                        pid,
                        key: session.key(),
                        argv: snap.args.clone(),
                        rule: "Claude Code's own record of the session this process is in",
                        matched: id,
                    });
                    claim_root(&mut roots, session.key(), pid);
                    continue;
                }
                unlisted.insert(pid);
            }

            if let Some(key) = present.get(&pid) {
                found.push(Attribution {
                    pid,
                    key: key.clone(),
                    argv: snap.args.clone(),
                    rule: "the presence lock agy holds on the conversation it has open",
                    matched: key.clone(),
                });
                claim_root(&mut roots, key.clone(), pid);
                continue;
            }

            // Ahead of every rule below, all of which infer what this one was
            // told.
            if let Some((key, matched)) = hook_claimed.get(&pid) {
                found.push(Attribution {
                    pid,
                    key: key.clone(),
                    argv: snap.args.clone(),
                    rule: "the agent's own hook, which runs as its child",
                    matched: matched.clone(),
                });
                claim_root(&mut roots, key.clone(), pid);
                continue;
            }

            // Pi also takes a path or the start of an id, so what it was given
            // is looked up; a value that names no known session leaves the
            // match to the working directory below.
            let named = session_value(&snap.tokens).and_then(|value| match provider {
                crate::Provider::OpenCode => Some((format!("opencode:{value}"), value)),
                crate::Provider::Pi => pi_session_named(sessions, value, snap.owner.as_deref())
                    .map(|s| (s.key(), value)),
                _ => None,
            });
            if let Some((key, id)) = named {
                found.push(Attribution {
                    pid,
                    key: key.clone(),
                    argv: snap.args.clone(),
                    rule: "--session <id> on the command line",
                    matched: id.to_string(),
                });
                claim_root(&mut roots, key, pid);
                continue;
            }

            if let Some(uuid) = resume_uuid(provider, &snap.tokens) {
                let launched = launched_index
                    .get(&(provider, snap.owner.as_deref(), uuid))
                    .map(Vec::as_slice);
                let key = resumed_key(launched, provider, uuid, &roots);
                // The subtle one, and the reason this record exists: the key is
                // usually *not* the uuid on the command line. A resume forks.
                let rule = match key.ends_with(uuid) {
                    true => "--resume <id>, and that id's own transcript",
                    false => "--resume <id>, forwarded to the transcript it forked into",
                };
                found.push(Attribution {
                    pid,
                    key: key.clone(),
                    argv: snap.args.clone(),
                    rule,
                    matched: uuid.to_string(),
                });
                claim_root(&mut roots, key, pid);
                continue;
            }

            // Claude for Mac resumes by title rather than UUID.
            if provider == crate::Provider::Claude
                && let Some(title) = resume_title(&snap.tokens)
                && let Some(session) = sessions.iter().find(|s| {
                    s.surface.is_desktop()
                        && s.owner == snap.owner
                        && s.title.as_deref() == Some(title.as_str())
                })
            {
                found.push(Attribution {
                    pid,
                    key: session.key(),
                    argv: snap.args.clone(),
                    rule: "Claude for Mac, matched by window title",
                    matched: title.to_string(),
                });
                roots.entry(session.key()).or_insert(pid);
                continue;
            }

            unmatched.push((pid, provider, snap.owner.clone()));
        }

        // Fallback: match by working directory. Codex's app-server does not
        // carry a rollout UUID in its command line, so an unmatched Codex PID
        // cannot be safely attributed to a transcript. Do not manufacture a
        // running session for it; only a real rollout may own a Codex PID.
        // Resolve every unmatched PID to a directory first, then attribute each
        // directory's processes as a group. Handling them one at a time pointed
        // every process in a directory at that directory's newest session, so a
        // second concurrent agent in the same checkout always looked stopped.
        let mut by_cwd: HashMap<(crate::Provider, Option<String>, String), Vec<u32>> =
            HashMap::new();
        for (pid, provider, owner) in unmatched {
            // The Codex worker is often a child of `codex-linux-sandbox`; the
            // child has no useful cwd, while the parent carries the managed
            // workspace in `--command-cwd`. Walk ancestors so the PID still
            // resolves to the rollout that owns that workspace.
            let mut current = Some(pid);
            let mut seen = HashSet::new();
            let cwd = loop {
                let Some(current_pid) = current else {
                    break String::new();
                };
                if !seen.insert(current_pid) {
                    break String::new();
                }
                let (Some(s), Some(p)) = (
                    procs.get(&current_pid),
                    sys.process(Pid::from_u32(current_pid)),
                ) else {
                    break String::new();
                };
                if let Some(cwd) = p
                    .cwd()
                    .map(|c| c.to_string_lossy())
                    .filter(|c| !c.is_empty())
                {
                    break cwd.into_owned();
                }
                let tokens = tokens_of(p);
                if let Some(value) = flag_value(&tokens, "--command-cwd")
                    .or_else(|| flag_value(&tokens, "--sandbox-policy-cwd"))
                {
                    break value.to_string();
                }
                current = (s.ppid != 0).then_some(s.ppid);
            };
            by_cwd.entry((provider, owner, cwd)).or_default().push(pid);
        }

        // Map order is not stable, so fix it before attributing anything.
        type Group = ((crate::Provider, Option<String>, String), Vec<u32>);
        let mut groups: Vec<Group> = by_cwd.into_iter().collect();
        groups.sort_by(|a, b| {
            (a.0.0.as_str(), &a.0.1, &a.0.2).cmp(&(b.0.0.as_str(), &b.0.1, &b.0.2))
        });

        for ((provider, owner, cwd), mut pids) in groups {
            // Oldest process first, so it pairs with the session that started
            // first and each keeps its own CPU and memory.
            pids.sort_by_key(|pid| (procs.get(pid).map_or(0, |s| s.start_time), *pid));

            let start_of = |pid: &u32| procs.get(pid).map_or(0, |s| s.start_time);
            let mut unclaimed: Vec<u32> =
                pids.extract_if(.., |pid| unlisted.contains(pid)).collect();
            match cwd_index.get(&(provider, owner.as_deref(), cwd.as_str())) {
                Some(candidates) if !cwd.is_empty() => {
                    let earliest = pids.first().map_or(0, start_of);
                    let live = live_sessions_for_group(
                        candidates,
                        pids.len(),
                        &roots,
                        &self.held,
                        earliest,
                    );
                    for (i, pid) in pids.iter().enumerate() {
                        // Paired oldest with oldest, but each pair is checked
                        // again on its own: the group's earliest start let the
                        // session through, and this process may be younger.
                        let Some(session) = live
                            .get(i)
                            .filter(|s| written_since_start(s, start_of(pid)))
                        else {
                            unclaimed.push(*pid);
                            continue;
                        };
                        found.push(Attribution {
                            pid: *pid,
                            key: session.key(),
                            argv: String::new(),
                            rule: "no id on the command line; matched by working directory",
                            matched: cwd.clone(),
                        });
                        claim_root(&mut roots, session.key(), *pid);
                    }
                }
                _ => unclaimed.extend(pids),
            }

            // Whatever is left has no transcript that can own it.
            for pid in unclaimed {
                if provider == crate::Provider::Codex {
                    continue;
                }
                let key = format!("{}:_pid_{}", provider.as_str(), pid);
                found.push(Attribution {
                    pid,
                    key: key.clone(),
                    argv: String::new(),
                    rule: "no transcript claims it; shown as a row of its own",
                    matched: cwd.clone(),
                });
                claim_root(&mut roots, key.clone(), pid);
                self.orphans.insert(
                    key,
                    Orphan {
                        provider,
                        cwd: cwd.clone(),
                        owner: owner.clone(),
                    },
                );
            }
        }

        // --- Aggregate each root's process subtree ---
        // Only here does a command line get copied for a non-agent process, and
        // only for the handful that are descendants of an agent root.
        let mut result = HashMap::new();
        for (key, root_pid) in roots {
            let pids = descendants(root_pid, &children);
            let mut info = ProcInfo::default();
            for pid in &pids {
                let (Some(snap), Some(p)) = (procs.get(pid), sys.process(Pid::from_u32(*pid)))
                else {
                    continue;
                };
                let args = tokens_of(p).join(" ");
                if *pid == root_pid {
                    info.command = args.clone();
                }
                info.cpu += snap.cpu;
                info.memory += snap.memory;
                info.process_list.push(ProcEntry {
                    pid: *pid,
                    cpu: snap.cpu,
                    memory: snap.memory,
                    args,
                    is_root: *pid == root_pid,
                    ghost: false,
                });
            }
            info.pids = pids.len();
            info.cpu = (info.cpu * 10.0).round() / 10.0;
            result.insert(key, info);
        }
        for (key, info) in &mut result {
            self.apply_linger(key, info);
        }

        // Drop linger state for sessions that are no longer running at all.
        self.ghosts.retain(|k, _| result.contains_key(k));
        found.sort_by_key(|a| a.pid);
        self.attributions = found;
        result
    }

    /// Re-inject recently exited children so the Processes panel doesn't flicker.
    fn apply_linger(&mut self, key: &str, info: &mut ProcInfo) {
        let cache = self.ghosts.entry(key.to_string()).or_default();
        let live: HashSet<u32> = info.process_list.iter().map(|p| p.pid).collect();

        for p in &info.process_list {
            cache.insert(p.pid, (p.clone(), PROC_LINGER_TICKS));
        }
        cache.retain(|pid, (entry, remaining)| {
            if live.contains(pid) {
                return true;
            }
            if *remaining == 0 {
                return false;
            }
            *remaining -= 1;
            let mut ghost = entry.clone();
            ghost.ghost = true;
            ghost.cpu = 0.0;
            info.process_list.push(ghost);
            true
        });
    }
}

/// Record a candidate root for a session, keeping the lowest PID.
///
/// Several live processes can legitimately claim one session (a resumed session
/// re-launched, or a wrapper that re-execs). Taking whichever the process map
/// happened to yield first made the choice vary between refreshes; the lowest
/// PID is stable and is virtually always the ancestor of the others.
/// Pick which of a directory's sessions are the live ones, ordered oldest first.
///
/// `candidates` must be ranked most-recently-active first: a directory
/// accumulates finished sessions and at most `process_count` of them can be
/// running. Sessions an exact UUID or title match already claimed are skipped,
/// since that attribution is stronger than a shared working directory. So are
/// the ones in `held`: a process that is no terminal has them open, and a
/// terminal paired with one would be typed at in its place.
///
/// The result is ordered by start time so the caller can pair it against
/// processes ordered the same way, keeping CPU and memory with the session that
/// actually incurred them.
///
/// `earliest_start` is the oldest process's start, in seconds since the epoch:
/// a session nothing has written to since then cannot be any of theirs, and is
/// passed over rather than allowed to take a slot from one that can.
fn live_sessions_for_group<'a>(
    candidates: &[&'a Discovered],
    process_count: usize,
    claimed: &HashMap<String, u32>,
    held: &HashSet<String>,
    earliest_start: u64,
) -> Vec<&'a Discovered> {
    let mut key = String::new();
    let mut live: Vec<&Discovered> = candidates
        .iter()
        .copied()
        .filter(|s| written_since_start(s, earliest_start))
        // One buffer for the whole filter: a candidate's key is looked up and
        // dropped, and this runs for every process group on every refresh.
        .filter(|s| {
            let key = s.key_into(&mut key);
            !claimed.contains_key(key) && !held.contains(key)
        })
        .take(process_count)
        .collect();
    live.sort_by_key(|s| crate::time::parse_ts(&s.started_at));
    live
}

/// How long before a process started its transcript may have last been written
/// and still be its own. Not zero, because the two clocks are not the same one:
/// a process's start is boot time plus ticks, rounded to the second, and a
/// transcript's is a file mtime or a timestamp the agent wrote.
const START_SLACK_SECS: i64 = 10;

/// Whether a session's transcript was written to after a process with no id on
/// its command line started — that is, whether the process could be the one
/// writing it.
///
/// A fresh `codex` or `claude` has written nothing yet (Codex creates its
/// rollout only on the first prompt), so the directory's newest transcript is
/// someone else's, however old: matching it anyway showed a months-old session
/// as running, and stopping that row signalled the new agent. Such a process is
/// left unclaimed instead, which is what an agent with no transcript yet already
/// gets — a row of its own for Claude, nothing for Codex.
///
/// `codex resume --last` and `claude --continue` do reopen an old conversation
/// without naming it. They show the same way until their first write — a resume
/// writes to (or forks) a transcript, which then postdates the process — and
/// are matched from then on.
///
/// A session with no readable timestamp, or a process with no start time, is
/// not ruled out: this can only reject on evidence.
fn written_since_start(session: &Discovered, start_secs: u64) -> bool {
    if start_secs == 0 {
        return true;
    }
    crate::time::parse_ts(session.touched())
        .is_none_or(|t| t.timestamp() + START_SLACK_SECS >= start_secs as i64)
}

/// Resolve each session's reported process tree to the one process that is its
/// agent — the half of the hook rule with the judgement in it, split out so it
/// can be tested without a process table.
///
/// Returns the pid each claim landed on, with the session it belongs to and the
/// chain that said so, ready for [`Attribution`].
///
/// Two orderings carry the whole decision. The chain is searched *nearest
/// first*, because it runs from the hook outwards and the first agent it meets
/// is the one that spawned it — an agent launched from inside another agent
/// must claim itself, not its host. Sessions are considered *newest first*, so
/// that when a pid has been reused, or a session was resumed into a new
/// transcript while the old one still holds a chain, the live session takes it.
///
/// The provider has to agree as well as the pid: a chain that reached a Claude
/// process says nothing about a Codex session that happens to have reported the
/// same tree.
///
/// A chain is read no further than one of `daemons` ([`codex_daemons`]): the
/// terminal that happened to start the shared server is above every session's
/// hooks alike.
fn hook_claims(
    sessions: &[&Discovered],
    claims: &HashMap<String, Vec<u32>>,
    agent_pids: &HashMap<u32, crate::Provider>,
    daemons: &HashSet<u32>,
) -> HashMap<u32, (String, String)> {
    let mut claimants: Vec<&Discovered> = sessions
        .iter()
        .copied()
        .filter(|s| claims.contains_key(&s.session_id))
        .collect();
    claimants.sort_by(|a, b| {
        b.touched()
            .cmp(a.touched())
            .then_with(|| a.session_id.cmp(&b.session_id))
    });

    let mut claimed: HashMap<u32, (String, String)> = HashMap::new();
    for session in claimants {
        let chain = &claims[&session.session_id];
        let Some(pid) = chain
            .iter()
            .take_while(|pid| !daemons.contains(pid))
            .find(|pid| agent_pids.get(pid) == Some(&session.provider))
        else {
            continue;
        };
        let matched = chain
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(" < ");
        claimed
            .entry(*pid)
            .or_insert_with(|| (session.key(), matched));
    }
    claimed
}

/// The session Claude Code says `pid` is in, from the `sessions/<pid>.json` it
/// keeps in its config directory for as long as it runs, and rewrites when a
/// `/clear` or a resume moves the process to another transcript.
///
/// Nothing cleans up after one that was killed, so a file whose `procStart` is
/// not this process's is about an earlier holder of the pid. `None` as well
/// from versions that do not write it; every rule below is for those.
fn registered_session(pid: u32, dirs: &[std::path::PathBuf]) -> Option<String> {
    let started = start_time(pid)?.to_string();
    dirs.iter().find_map(|dir| {
        let text = std::fs::read(dir.join(format!("{pid}.json"))).ok()?;
        let entry: serde_json::Value = serde_json::from_slice(&text).ok()?;
        if entry.get("procStart")?.as_str()? != started {
            return None;
        }
        Some(entry.get("sessionId")?.as_str()?.to_string())
    })
}

/// The session a `--resume <uuid>` process belongs to.
///
/// Not the session called `uuid`, which is the trap this exists to avoid. A
/// resume does not reopen a transcript — it forks one: Claude Code writes a new
/// file under a new id and records the id it was launched from. The command line
/// therefore names a conversation that stopped the moment this process started,
/// and reading it literally hands the live agent to the dead transcript. The
/// running session then shows as stopped, its CPU and memory land on a row
/// nobody is in, and a `resume` of the real session sees nothing running and
/// offers to start a second agent on it.
///
/// So the answer is the newest unclaimed session that was *launched* as `uuid`
/// — the id's own session until it is resumed, and its continuation after that.
/// `candidates` must be ranked most-recently-active first.
///
/// `None` and an empty list both mean no transcript claims that id, which is a
/// real state: a session under a config directory cctop is not reading, or one
/// whose file has been deleted out from under a running agent. That keeps the
/// id itself as the key, so the process still counts as one running thing.
fn resumed_key(
    candidates: Option<&[&Discovered]>,
    provider: crate::Provider,
    uuid: &str,
    claimed: &HashMap<String, u32>,
) -> String {
    // Written into a buffer this reuses: the key is looked up and dropped for
    // every candidate, and this runs for every process with a `--resume` on it.
    let mut key = String::new();
    candidates
        .unwrap_or_default()
        .iter()
        .find(|s| !claimed.contains_key(s.key_into(&mut key)))
        .map(|s| s.key())
        .unwrap_or_else(|| format!("{}:{uuid}", provider.as_str()))
}

fn claim_root(roots: &mut HashMap<String, u32>, key: String, pid: u32) {
    roots
        .entry(key)
        .and_modify(|existing| {
            if pid < *existing {
                *existing = pid;
            }
        })
        .or_insert(pid);
}

/// Breadth-first collection of a PID and all its descendants.
fn descendants(root: u32, children: &HashMap<u32, Vec<u32>>) -> Vec<u32> {
    let mut seen = HashSet::from([root]);
    let mut out = vec![root];
    let mut queue = vec![root];
    while let Some(pid) = queue.pop() {
        let Some(kids) = children.get(&pid) else {
            continue;
        };
        for &child in kids {
            if seen.insert(child) {
                out.push(child);
                queue.push(child);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    const UUID: &str = "7026d578-8cba-4880-b464-9700f1b77b71";

    #[test]
    fn an_agy_in_a_terminal_is_a_session_and_its_tools_are_not() {
        assert!(could_be_agent("agy", Some("agy")));
        for line in [
            "agy",
            "agy -i update",
            "agy --model gemini-3-pro --mode plan",
            "agy agentview",
            "agy --no-server agentview",
            "agy --sandbox -i update",
        ] {
            assert!(is_agy_session(&toks(line)), "{line}");
        }
        for line in [
            "agy --bg-updater",
            "agy -p hello",
            "agy --print=hello",
            "agy --model m --prompt hello",
            "agy acp",
            "agy server run",
            "agy --add-dir ../x server start",
            "agy --no-browser --log-file=x models",
            "agy remote-control start",
            "agy conversations list",
        ] {
            assert!(!is_agy_session(&toks(line)), "{line}");
        }
    }

    #[test]
    fn an_agy_names_its_conversation_under_three_flags() {
        use crate::Provider::{Antigravity, Claude};
        for flag in ["--conversation", "--resume", "-r"] {
            for line in [format!("agy {flag} {UUID}"), format!("agy {flag}={UUID}")] {
                assert_eq!(resume_uuid(Antigravity, &toks(&line)), Some(UUID), "{line}");
            }
        }
        let short = toks(&format!("claude -r {UUID}"));
        assert_eq!(resume_uuid(Claude, &short), None);
    }

    /// The row whose lock is held is the one that is open, whichever is newer,
    /// and a process only waiting for a lock has nothing open.
    #[test]
    fn a_held_presence_lock_names_the_open_conversation() {
        use std::os::fd::AsRawFd;
        let app = std::env::temp_dir().join(format!("cctop-agy-presence-{}", std::process::id()));
        std::fs::create_dir_all(app.join("presence")).unwrap();
        let row = |id: &str, touched: &str| {
            let mut s = Discovered::new(crate::Provider::Antigravity, id.into());
            s.data_file = Some(crate::session::antigravity::transcript_in(&app, id));
            s.touched_at = touched.into();
            s
        };
        let (open, newer) = (
            row("open", "2026-01-01T00:00:00Z"),
            row("newer", "2026-01-02T00:00:00Z"),
        );
        let lock = std::fs::File::create(app.join("presence/open.lock")).unwrap();
        std::fs::File::create(app.join("presence/newer.lock")).unwrap();
        let sessions = [&newer, &open];
        let read = || std::fs::read_to_string("/proc/locks").unwrap();
        let before = agy_presence(&sessions, &read());
        // SAFETY: an open descriptor this test owns.
        assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);
        let during = agy_presence(&sessions, &read());
        let _ = std::fs::remove_dir_all(&app);
        assert!(before.is_empty());
        assert_eq!(during, [("antigravity:open".into(), std::process::id())]);

        let waiting = "1: FLOCK  ADVISORY  WRITE 10 08:20:77 0 EOF\n\
                       1: -> FLOCK  ADVISORY  WRITE 11 08:20:77 0 EOF\n\
                       2: POSIX  ADVISORY  WRITE 12 08:20:78 0 EOF";
        assert_eq!(flock_holders(waiting), HashMap::from([(77, 10)]));
    }

    /// A record left by an earlier process under the same pid names a session
    /// this one is not in.
    #[test]
    fn claudes_own_record_counts_only_for_the_process_it_was_written_by() {
        let me = std::process::id();
        let dir = std::env::temp_dir().join(format!("cctop-registry-{me}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("{me}.json"));
        let dirs = [dir.clone()];
        let write = |start: u64| {
            let entry = format!(r#"{{"pid":{me},"sessionId":"{UUID}","procStart":"{start}"}}"#);
            std::fs::write(&file, entry).unwrap();
        };
        let started = start_time(me).unwrap();
        write(started);
        let own = registered_session(me, &dirs);
        write(started + 1);
        let reused = registered_session(me, &dirs);
        std::fs::write(&file, "{").unwrap();
        let torn = registered_session(me, &dirs);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(own.as_deref(), Some(UUID));
        assert_eq!(reused, None);
        assert_eq!(torn, None);
    }

    /// The owner is read off `/proc`, and a process that is gone has none.
    /// pid 1 is root's on any machine the suite runs on.
    #[test]
    fn a_process_owner_is_read_from_proc() {
        assert_eq!(
            proc_uid(std::process::id()),
            Some(unsafe { libc::getuid() })
        );
        assert_eq!(proc_uid(1), Some(0));
        assert_eq!(proc_uid(u32::MAX), None);
    }

    /// Root sees every user's agents while it reads every home; an ordinary
    /// user sees none but their own, sweeping or not.
    #[test]
    fn root_sees_every_users_processes() {
        assert!(visible_to(0, 0, true));
        assert!(visible_to(1000, 0, true));
        assert!(visible_to(1000, 1000, true));
        assert!(!visible_to(0, 1000, true));
        assert!(!visible_to(1001, 1000, true));
        // `CCTOP_ALL_USERS=0`: root's own rows, and nobody else's processes to
        // turn into transcript-less ones.
        assert!(visible_to(0, 0, false));
        assert!(!visible_to(1000, 0, false));
    }

    /// Two users with a checkout at the same absolute path: each one's agent
    /// finds its own transcript and never the other's, and an agent whose
    /// owner has no home in view finds nothing — rather than falling to the
    /// operator's session in that directory.
    #[test]
    fn attribution_is_scoped_to_the_process_owner() {
        use crate::Provider;
        use crate::paths::{OtherHome, owner_among};
        let homes = [OtherHome {
            home: "/home/ana".into(),
            user: "ana".into(),
            uid: Some(1001),
        }];
        // Root's own process, ana's, and a uid no home in view belongs to.
        let mine = owner_among(0, 0, &homes);
        let anas = owner_among(1001, 0, &homes);
        let strangers = owner_among(1002, 0, &homes);
        assert_eq!(mine, None);
        assert_eq!(anas.as_deref(), Some("ana"));
        assert_eq!(strangers.as_deref(), Some("uid 1002"));
        // With no home in view a stranger is still a stranger, not this user.
        assert_eq!(owner_among(1001, 0, &[]).as_deref(), Some("uid 1001"));

        let mut root_s = Discovered::new(Provider::Claude, "root-s".into());
        root_s.label_source = "/srv/app".into();
        let mut ana_s = Discovered::new(Provider::Claude, "ana-s".into());
        ana_s.label_source = "/srv/app".into();
        ana_s.owner = Some("ana".into());
        // Newer, so an unscoped index would rank it first for everyone.
        ana_s.last_active = "2026-09-24T12:00:00Z".into();
        let sessions = [root_s, ana_s];
        let index = index_by(sessions.iter(), |s| s.label_source.as_str());

        let found = |owner: &Option<String>| -> Vec<&str> {
            index
                .get(&(Provider::Claude, owner.as_deref(), "/srv/app"))
                .map(|v| v.iter().map(|s| s.session_id.as_str()).collect())
                .unwrap_or_default()
        };
        assert_eq!(found(&mine), ["root-s"]);
        assert_eq!(found(&anas), ["ana-s"]);
        assert!(found(&strangers).is_empty());
    }

    fn session_at(id: &str, started_at: &str, last_active: &str) -> Discovered {
        let mut s = Discovered::new(crate::Provider::Claude, id.to_string());
        s.started_at = started_at.to_string();
        s.last_active = last_active.to_string();
        s
    }

    /// Regression: every process in a directory used to resolve to that
    /// directory's newest session, so a second agent running in the same
    /// checkout was reported as stopped.
    #[test]
    fn concurrent_sessions_in_one_directory_each_claim_a_process() {
        // Ranked most-recently-active first, as the cwd index provides them.
        let newest = session_at(
            "newest",
            "2026-08-05T12:00:00+00:00",
            "2026-08-05T15:00:00+00:00",
        );
        let older = session_at(
            "older",
            "2026-08-05T09:00:00+00:00",
            "2026-08-05T14:00:00+00:00",
        );
        let stale = session_at(
            "stale",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:00+00:00",
        );
        let candidates = vec![&newest, &older, &stale];

        // Two live processes: the two newest sessions are claimed, not just one.
        let live = live_sessions_for_group(&candidates, 2, &HashMap::new(), &HashSet::new(), 0);
        let ids: Vec<&str> = live.iter().map(|s| s.session_id.as_str()).collect();
        // Oldest start first, so it pairs with the oldest process.
        assert_eq!(ids, vec!["older", "newest"]);

        // One process still resolves to the newest session alone, as before.
        let single = live_sessions_for_group(&candidates, 1, &HashMap::new(), &HashSet::new(), 0);
        assert_eq!(
            single
                .iter()
                .map(|s| s.session_id.as_str())
                .collect::<Vec<_>>(),
            vec!["newest"]
        );

        // Nothing is attributed when no process is running in the directory.
        assert!(
            live_sessions_for_group(&candidates, 0, &HashMap::new(), &HashSet::new(), 0).is_empty()
        );
    }

    /// Regression: a `codex` started in `~` before its first prompt has no
    /// rollout yet, and was handed the newest one in `~` — written three months
    /// earlier — which then showed as running, and whose stop signalled the
    /// new agent.
    #[test]
    fn a_fresh_process_is_not_given_a_transcript_older_than_itself() {
        let secs = |ts: &str| crate::time::parse_ts(ts).unwrap().timestamp() as u64;
        let mut old = session_at(
            "old",
            "2026-07-03T10:00:00+00:00",
            "2026-07-03T10:02:00+00:00",
        );
        old.touched_at = "2026-07-03T10:02:00+00:00".into();
        let candidates = vec![&old];
        let started = secs("2026-10-14T09:00:00+00:00");

        assert!(!written_since_start(&old, started));
        assert!(
            live_sessions_for_group(&candidates, 1, &HashMap::new(), &HashSet::new(), started)
                .is_empty()
        );

        // Once the process writes, the transcript postdates it and it matches —
        // which is also how a `codex resume --last` is picked up.
        old.touched_at = "2026-10-14T09:00:30+00:00".into();
        assert!(written_since_start(&old, started));
        // A write a moment before the start is within the clocks' disagreement.
        old.touched_at = "2026-10-14T08:59:55+00:00".into();
        assert!(written_since_start(&old, started));

        // With nothing to compare, nothing is ruled out.
        let untimed = Discovered::new(crate::Provider::Codex, "untimed".into());
        assert!(written_since_start(&untimed, started));
        assert!(written_since_start(&old, 0));
    }

    /// The two lookups above write each candidate's key into one buffer the pass
    /// reuses, rather than formatting a `String` per row. What that must not
    /// change is the comparison itself: keys that are prefixes of one another are
    /// the case where a stale or half-copied buffer would match the wrong session,
    /// so a session is skipped only on its own exact key.
    #[test]
    fn a_reused_key_buffer_matches_exactly_the_key_a_fresh_one_would() {
        let short = session_at("a", "t0", "t1");
        let long = session_at("a-long", "t2", "t3");
        let candidates = vec![&short, &long];

        // Claiming the longer key must not take the shorter one with it.
        let claimed = HashMap::from([(long.key(), 7u32)]);
        let live = live_sessions_for_group(&candidates, 2, &claimed, &HashSet::new(), 0);
        assert_eq!(
            live.iter()
                .map(|s| s.session_id.as_str())
                .collect::<Vec<_>>(),
            vec!["a"]
        );

        // And claiming neither leaves both, so the buffer is not being reused
        // with anything still in it.
        let both = live_sessions_for_group(&candidates, 2, &HashMap::new(), &HashSet::new(), 0);
        assert_eq!(both.len(), 2);

        // The same for a resume: a forked session's key is the one compared, and
        // a claimed id that merely contains it claims nothing.
        let mut original = session_at(UUID, "t0", "t1");
        original.launch_id = UUID.to_string();
        let mut forked = session_at("forked", "t2", "t3");
        forked.launch_id = UUID.to_string();
        let unrelated = HashMap::from([("codex:unrelated".to_string(), 9u32)]);
        assert_eq!(
            resumed_key(
                Some(&[&forked, &original]),
                crate::Provider::Claude,
                UUID,
                &unrelated
            ),
            "claude:forked"
        );
        assert_eq!(
            resumed_key(
                Some(&[&forked, &original]),
                crate::Provider::Claude,
                UUID,
                &HashMap::from([(forked.key(), 9u32)])
            ),
            format!("claude:{UUID}"),
            "the claimed candidate is skipped and the one below it is taken"
        );
    }

    /// An exact UUID or title match owns its session; a shared working directory
    /// must not steal it and leave the other process unattributed.
    #[test]
    fn exact_matches_are_not_reclaimed_by_directory_matching() {
        let newest = session_at(
            "newest",
            "2026-08-05T12:00:00+00:00",
            "2026-08-05T15:00:00+00:00",
        );
        let older = session_at(
            "older",
            "2026-08-05T09:00:00+00:00",
            "2026-08-05T14:00:00+00:00",
        );
        let candidates = vec![&newest, &older];

        let mut claimed = HashMap::new();
        claimed.insert(newest.key(), 4242);

        let live = live_sessions_for_group(&candidates, 1, &claimed, &HashSet::new(), 0);
        assert_eq!(
            live.iter()
                .map(|s| s.session_id.as_str())
                .collect::<Vec<_>>(),
            vec!["older"]
        );

        // Nor may one that a server or a headless run has open: a process
        // with nothing else to match is left without a transcript.
        let held = HashSet::from([newest.key(), older.key()]);
        assert!(live_sessions_for_group(&candidates, 1, &HashMap::new(), &held, 0).is_empty());
    }

    /// The bug the hook rule exists for. Two agents in one checkout, neither
    /// carrying a session id on its command line, used to be paired with their
    /// transcripts by recency — so the alerts followed the ranking onto the
    /// wrong tab. A chain each agent reported itself settles it outright.
    #[test]
    fn a_reported_process_tree_claims_its_own_agent() {
        let a = session_at("a", "t0", "2026-08-05T15:00:00+00:00");
        let b = session_at("b", "t0", "2026-08-05T09:00:00+00:00");
        // `b`'s agent is pid 200 and `a`'s is 100, which is the pairing recency
        // would have got backwards.
        let claims = HashMap::from([
            ("a".to_string(), vec![9001, 9000, 100, 7]),
            ("b".to_string(), vec![9011, 9010, 200, 7]),
        ]);
        let agents = HashMap::from([
            (100, crate::Provider::Claude),
            (200, crate::Provider::Claude),
        ]);

        let claimed = hook_claims(&[&a, &b], &claims, &agents, &HashSet::new());
        assert_eq!(claimed.get(&100).map(|c| c.0.as_str()), Some("claude:a"));
        assert_eq!(claimed.get(&200).map(|c| c.0.as_str()), Some("claude:b"));
        // The shells and the multiplexer above them are in the chain too, and
        // none of them is an agent.
        assert!(!claimed.contains_key(&9001));
        assert!(!claimed.contains_key(&7));
    }

    /// An agent started from inside another agent's session is in its own
    /// chain twice over. The nearer one is the one that spawned the hook.
    #[test]
    fn a_nested_agent_claims_itself_rather_than_its_host() {
        let inner = session_at("inner", "t0", "t1");
        let claims = HashMap::from([("inner".to_string(), vec![500, 300, 100])]);
        let agents = HashMap::from([
            (300, crate::Provider::Claude),
            (100, crate::Provider::Claude),
        ]);

        let claimed = hook_claims(&[&inner], &claims, &agents, &HashSet::new());
        assert_eq!(
            claimed.get(&300).map(|c| c.0.as_str()),
            Some("claude:inner")
        );
        assert!(!claimed.contains_key(&100));
    }

    /// A pid is reused as freely as any other number, and a session that has
    /// been resumed leaves its old chain behind. The live session takes it.
    #[test]
    fn the_newest_session_wins_a_contested_pid() {
        let stale = session_at("stale", "t0", "2026-08-05T09:00:00+00:00");
        let live = session_at("live", "t0", "2026-08-05T15:00:00+00:00");
        let claims = HashMap::from([
            ("stale".to_string(), vec![42, 100]),
            ("live".to_string(), vec![42, 100]),
        ]);
        let agents = HashMap::from([(100, crate::Provider::Claude)]);

        let claimed = hook_claims(&[&stale, &live], &claims, &agents, &HashSet::new());
        assert_eq!(claimed.get(&100).map(|c| c.0.as_str()), Some("claude:live"));
    }

    /// A chain says which processes, not which agent. A Codex session that
    /// reported a tree containing a Claude process claims nothing.
    #[test]
    fn a_claim_needs_the_provider_to_agree_as_well_as_the_pid() {
        let mut codex = session_at("c", "t0", "t1");
        codex.provider = crate::Provider::Codex;
        let claims = HashMap::from([("c".to_string(), vec![100])]);
        let agents = HashMap::from([(100, crate::Provider::Claude)]);

        assert!(hook_claims(&[&codex], &claims, &agents, &HashSet::new()).is_empty());
    }

    /// Hooks run by Codex's shared server have it in their chain, and above it
    /// the terminal that started it — which is one session's, not all of them.
    #[test]
    fn a_chain_through_the_shared_codex_server_claims_nothing() {
        let mut codex = session_at("c", "t0", "t1");
        codex.provider = crate::Provider::Codex;
        let claims = HashMap::from([("c".to_string(), vec![300, 200, 100])]);
        let agents = HashMap::from([(100, crate::Provider::Codex)]);

        assert!(hook_claims(&[&codex], &claims, &agents, &HashSet::from([200])).is_empty());
        assert!(!hook_claims(&[&codex], &claims, &agents, &HashSet::new()).is_empty());
    }

    /// The pid file outlives the server, so a pid counts only with the start
    /// time recorded beside it.
    #[test]
    fn a_codex_server_is_known_by_its_pid_and_start_time() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("app-server-daemon");
        std::fs::create_dir(&dir).unwrap();
        let pid = std::process::id();
        let ticks = start_time(pid).unwrap();
        let read = |ticks: u64| {
            let record = serde_json::json!({"pid": pid, "processIdentity": {"startTicks": ticks}});
            std::fs::write(dir.join("daemon.pid"), record.to_string()).unwrap();
            codex_daemons(std::iter::once(home.path().to_path_buf()))
        };
        assert_eq!(read(ticks), HashSet::from([pid]));
        assert!(read(ticks + 1).is_empty());
    }

    /// A session that has never been resumed answers to its own id, which is
    /// the case that already worked and must keep working.
    #[test]
    fn a_resume_of_a_fresh_session_claims_that_session() {
        let s = session_at(UUID, "t0", "t1");
        let key = resumed_key(Some(&[&s]), crate::Provider::Claude, UUID, &HashMap::new());
        assert_eq!(key, format!("claude:{UUID}"));
    }

    /// The bug this is here for. `claude --resume X` forks: the agent runs on a
    /// new transcript that records X as where it came from, and X itself stops.
    /// Attributing the process to X marks the conversation nobody is in as
    /// working and the one being typed into as stopped.
    #[test]
    fn a_resume_claims_the_transcript_it_forked_into_not_the_one_it_names() {
        let mut original = session_at(UUID, "t0", "t1");
        original.launch_id = UUID.to_string();
        let mut forked = session_at("forked", "t2", "t3");
        forked.launch_id = UUID.to_string();

        // Ranked most-recently-active first, as the caller guarantees.
        let key = resumed_key(
            Some(&[&forked, &original]),
            crate::Provider::Claude,
            UUID,
            &HashMap::new(),
        );
        assert_eq!(key, "claude:forked");
    }

    /// Two agents can be resumed from one id. The second process takes the next
    /// session down the ranking rather than piling onto the first one's.
    #[test]
    fn a_second_process_on_one_launch_id_takes_the_next_session() {
        let mut original = session_at(UUID, "t0", "t1");
        original.launch_id = UUID.to_string();
        let mut forked = session_at("forked", "t2", "t3");
        forked.launch_id = UUID.to_string();
        let claimed = HashMap::from([("claude:forked".to_string(), 42)]);

        let key = resumed_key(
            Some(&[&forked, &original]),
            crate::Provider::Claude,
            UUID,
            &claimed,
        );
        assert_eq!(key, format!("claude:{UUID}"));
    }

    /// The rule `cctop why` prints has to be the rule that ran, so it is worth
    /// pinning that the forked case is spelled as the forked case. A resume
    /// that silently reported "that id's own transcript" while forwarding the
    /// process elsewhere would make the diagnostic lie in exactly the situation
    /// it exists for.
    #[test]
    fn a_forwarded_resume_is_labelled_as_forwarded() {
        let mut original = session_at(UUID, "t0", "t1");
        original.launch_id = UUID.to_string();
        let mut forked = session_at("forked", "t2", "t3");
        forked.launch_id = UUID.to_string();

        let key = resumed_key(
            Some(&[&forked, &original]),
            crate::Provider::Claude,
            UUID,
            &HashMap::new(),
        );
        // What `collect` branches on to choose the wording.
        assert!(
            !key.ends_with(UUID),
            "a forwarded resume must not look like a direct one: {key}"
        );

        let direct = resumed_key(
            Some(&[&original]),
            crate::Provider::Claude,
            UUID,
            &HashMap::new(),
        );
        assert!(direct.ends_with(UUID), "a direct resume must look direct");
    }

    /// A transcript cctop cannot see is still a process worth counting, so the
    /// id stays the key and the caller's orphan path picks it up.
    #[test]
    fn a_resume_of_a_transcript_cctop_cannot_see_keeps_the_id() {
        let key = resumed_key(None, crate::Provider::Claude, UUID, &HashMap::new());
        assert_eq!(key, format!("claude:{UUID}"));
    }

    #[test]
    fn resume_uuid_extraction() {
        assert_eq!(
            resume_uuid(
                crate::Provider::Claude,
                &toks(&format!("claude --resume {UUID}"))
            ),
            Some(UUID)
        );
        assert_eq!(
            resume_uuid(
                crate::Provider::Claude,
                &toks("claude --resume My Discovered")
            ),
            None
        );
        assert_eq!(resume_uuid(crate::Provider::Claude, &toks("claude")), None);
    }

    /// Regression: the remote harness spells this `--resume=UUID`. Handling only
    /// the space-separated form loses every session it starts.
    #[test]
    fn resume_uuid_accepts_equals_form() {
        let t = toks(&format!(
            "/home/f/.claude/remote/ccd-cli/2.1.221 --verbose --resume={UUID} -"
        ));
        assert_eq!(resume_uuid(crate::Provider::Claude, &t), Some(UUID));
    }

    /// Regression: the native installer lives at
    /// `~/.local/share/claude/versions/<version>`, so the executable name is a
    /// version string. Matching only on the name marked every locally
    /// installed session as stopped, including the one running cctop.
    #[test]
    fn version_named_claude_binaries_are_recognised() {
        // `name` comes from the exe path, so it is the version, not `claude`.
        assert!(is_claude_binary("2.1.222", &toks("claude")));
        assert!(is_claude_binary("2.1.222", &toks("claude --resume")));
        // Launchers that exec by absolute path lose the `claude` argv[0] too.
        assert!(is_claude_binary(
            "2.1.222",
            &toks("/home/f/.local/share/claude/versions/2.1.222")
        ));
        assert!(is_claude_binary(
            "2.1.221",
            &toks("/home/f/.claude/remote/ccd-cli/2.1.221 --verbose")
        ));
        // Unrelated version-named binaries must stay out.
        assert!(!is_claude_binary("2.1.222", &toks("/opt/other/2.1.222")));
        assert!(!is_claude_binary("node", &toks("node server.js")));
    }

    #[test]
    fn resume_title_joins_remaining_args() {
        assert_eq!(
            resume_title(&toks("claude --resume My Long Title")).as_deref(),
            Some("My Long Title")
        );
        // The `=` form carries the whole title in one token.
        assert_eq!(
            resume_title(&toks("claude --resume=Solo")).as_deref(),
            Some("Solo")
        );
    }

    /// Regression: Claude Code installs as a version-named binary under
    /// `~/.claude/remote/ccd-cli/`, so a name check alone never matches it.
    #[test]
    fn version_named_remote_binary_is_recognised() {
        let t = toks("/home/flo/.claude/remote/ccd-cli/2.1.221 --verbose");
        assert!(is_claude_binary(&command_stem(&t[0]), &t));
        assert!(is_claude_binary("claude", &toks("claude")));
        assert!(!is_claude_binary("node", &toks("node server.js")));
        // The remote *server* daemon lives elsewhere and must not match.
        assert!(!is_claude_binary(
            "server",
            &toks("/home/flo/.claude/remote/srv/abc/server --serve")
        ));
    }

    #[test]
    fn node_codex_requires_script_arg_not_stray_path() {
        assert!(is_node_hosted_codex(&toks("node /usr/lib/codex.js run")));
        // A path mentioning .codex must not count as the codex binary.
        assert!(!is_node_hosted_codex(&toks(
            "node /home/f/app.js --config /home/f/.codex/config.toml"
        )));
    }

    #[test]
    fn platform_named_codex_binaries_are_agent_roots() {
        assert!(is_codex_binary("codex"));
        assert!(is_codex_binary("codex-x86_64-unknown-linux-musl"));
        assert!(is_codex_binary("codex-aarch64-apple-darwin"));
        assert!(is_codex_binary("codex-x86_64-pc-windows-msvc"));
        // This is spawned by Codex and must remain part of the root's process
        // tree instead of competing with it for session attribution.
        assert!(!is_codex_binary("codex-linux-sandbox"));
    }

    #[test]
    fn sandbox_wrapper_with_codex_executable_is_an_agent_root() {
        let argv = toks("/home/f/.cursor-server/extensions/openai.chatgpt/bin/codex app-server");
        assert!(is_codex_process("codex-linux-sandbox", &argv));
        assert!(!is_codex_process(
            "codex-linux-sandbox",
            &toks("codex-linux-sandbox --helper")
        ));
    }

    #[test]
    fn codex_app_server_reaches_cwd_session_matching() {
        let native = toks("/opt/codex -c features.code_mode_host=true app-server");
        assert!(is_daemon(&native));
        assert!(!exclude_agent_process("codex", &native, &native.join(" ")));

        let claude = toks("claude app-server");
        assert!(exclude_agent_process("claude", &claude, &claude.join(" ")));
        let helper = toks("codex-code-mode-host");
        assert!(!is_codex_process("codex-code-mode-host", &helper));
    }

    #[test]
    fn node_hosted_agents_are_identified_by_script_name() {
        assert!(is_node_hosted_agent(
            &toks("node /usr/lib/opencode.js --session ses_1"),
            "opencode"
        ));
        assert!(is_node_hosted_agent(&toks("node /usr/lib/pi.js -c"), "pi"));
        assert!(!is_node_hosted_agent(
            &toks("node app.js --config /home/f/.pi/settings.json"),
            "pi"
        ));
    }

    #[test]
    fn opencode_servers_are_not_sessions() {
        assert!(is_opencode_service(&toks(
            "/home/u/.opencode/bin/opencode serve --service"
        )));
        assert!(is_opencode_service(&toks("opencode web --port 4096")));
        assert!(is_opencode_service(&toks(
            "node /usr/lib/opencode.js serve"
        )));
        // The sessions themselves.
        assert!(!is_opencode_service(&toks("opencode")));
        assert!(!is_opencode_service(&toks("opencode --session ses_1")));
        assert!(!is_opencode_service(&toks(
            "opencode run how do I serve static files"
        )));
    }

    #[test]
    fn session_flag_supports_opencode_and_pi_forms() {
        assert_eq!(
            session_value(&toks("opencode --session ses_123")),
            Some("ses_123")
        );
        assert_eq!(session_value(&toks("opencode -s=ses_123")), Some("ses_123"));
        assert_eq!(session_value(&toks("pi --session=abc123")), Some("abc123"));
    }

    #[test]
    fn a_pi_session_is_found_by_id_path_or_the_start_of_an_id() {
        let pi = |id: &str| {
            let mut s = Discovered::new(crate::Provider::Pi, id.into());
            s.data_file = Some(format!("/s/{id}.jsonl").into());
            s
        };
        let (a, b) = (pi("abc-1"), pi("abd-2"));
        let named = |value| {
            pi_session_named(&[&a, &b], value, None).map(|s| s.session_id.as_str().to_string())
        };
        assert_eq!(named("abc-1").as_deref(), Some("abc-1"));
        assert_eq!(named("/s/abd-2.jsonl").as_deref(), Some("abd-2"));
        assert_eq!(named("abc").as_deref(), Some("abc-1"));
        assert_eq!(named("ab"), None, "two sessions start so");
        assert_eq!(named("/elsewhere/x.jsonl"), None);
        assert!(pi_session_named(&[&a], "abc-1", Some("other")).is_none());
    }

    #[test]
    fn sandbox_codex_app_server_uses_command_cwd() {
        let tokens = toks("codex-linux-sandbox --command-cwd /home/f/cctop app-server");
        assert!(is_codex_process("codex-linux-sandbox", &tokens));
        assert_eq!(flag_value(&tokens, "--command-cwd"), Some("/home/f/cctop"));
    }

    #[test]
    fn bwrap_codex_launcher_is_recognized_with_workspace_flags() {
        let tokens = toks(
            "codex-linux-sandbox -- /opt/codex --sandbox-policy-cwd /home/f/cctop --command-cwd /home/f/cctop app-server",
        );
        assert!(is_codex_process("codex-linux-sandbox", &tokens));
        assert!(is_codex_process("bwrap", &tokens));
    }

    /// Regression: the daemon test split the *joined* argv on whitespace, so a
    /// prompt passed as one argument was read word by word, and a session
    /// started as `claude "restart the dev server"` was dropped as a daemon.
    #[test]
    fn a_prompt_that_mentions_a_server_is_still_a_session() {
        let argv = vec!["claude".to_string(), "restart the dev server".to_string()];
        assert!(!exclude_agent_process("claude", &argv, &argv.join(" ")));
    }

    #[test]
    fn daemons_and_bundles_excluded() {
        assert!(is_daemon(&toks("codex app-server")));
        assert!(!is_daemon(&toks("codex resume abc")));
        assert!(is_app_bundle(
            "/Applications/Claude.app/Contents/MacOS/Claude"
        ));
        // The bundled Claude Code binary is a real session process.
        assert!(!is_app_bundle(
            "/Users/x/claude-code/versions/1.2/claude.app/Contents/MacOS/claude"
        ));
    }

    #[test]
    fn command_stem_strips_path_and_extension() {
        assert_eq!(command_stem("/usr/local/bin/claude"), "claude");
        assert_eq!(command_stem("C:\\bin\\codex.exe"), "codex");
        assert_eq!(command_stem("codex.js"), "codex");
    }

    /// Regression: root choice must not depend on hash-map iteration order,
    /// or CPU and the process tree change shape between refreshes.
    #[test]
    fn root_claim_is_order_independent() {
        let mut a = HashMap::new();
        for pid in [900u32, 120, 4000] {
            claim_root(&mut a, "claude:x".into(), pid);
        }
        let mut b = HashMap::new();
        for pid in [4000u32, 900, 120] {
            claim_root(&mut b, "claude:x".into(), pid);
        }
        assert_eq!(a["claude:x"], 120);
        assert_eq!(a, b);
    }

    #[test]
    fn descendants_walks_full_subtree() {
        let children = HashMap::from([(1, vec![2, 3]), (2, vec![4]), (3, vec![]), (4, vec![5])]);
        let mut got = descendants(1, &children);
        got.sort();
        assert_eq!(got, vec![1, 2, 3, 4, 5]);
    }

    /// `could_be_agent` decides, for every process on the machine, whether its
    /// command line is worth copying at all. If it ever rejects something the
    /// provider tests would have accepted, that agent silently disappears from
    /// cctop — so pin every shape the tests below rely on.
    #[test]
    fn the_cheap_filter_admits_every_agent_shape() {
        let admits = |name: &str, argv: &str| {
            let tokens = toks(argv);
            could_be_agent(name, tokens.first().map(String::as_str))
        };
        // Claude, including the version-named native and remote installs whose
        // executable stem says nothing about Claude.
        assert!(admits("claude", "claude"));
        assert!(admits("2.1.222", "claude --resume"));
        assert!(admits(
            "2.1.222",
            "/home/f/.local/share/claude/versions/2.1.222"
        ));
        assert!(admits("2.1.221", "/home/f/.claude/remote/ccd-cli/2.1.221"));
        // Codex, its release-archive names and its sandbox launchers.
        assert!(admits("codex", "codex resume abc"));
        assert!(admits("codex-x86_64-unknown-linux-musl", ""));
        assert!(admits(
            "codex-linux-sandbox",
            "codex-linux-sandbox app-server"
        ));
        assert!(admits("bwrap", "bwrap -- /opt/codex app-server"));
        // opencode and pi, native and node-hosted.
        assert!(admits("opencode", "opencode"));
        assert!(admits("opencode-cli", "opencode-cli"));
        assert!(admits("pi", "pi"));
        assert!(admits("node", "node /usr/lib/opencode.js"));
        // Everything else on the machine stops here.
        assert!(!admits("firefox", "/usr/bin/firefox"));
        assert!(!admits("cargo", "cargo build"));
        assert!(!admits("2.1.222", "/opt/other/2.1.222"));
    }

    /// Regression: stopping a row whose process had exited a moment earlier
    /// said "Could not stop …: process N has already exited", for a stop whose
    /// whole point — nothing running — was already true.
    #[test]
    fn stopping_a_process_that_already_exited_is_a_stop() {
        let mut child = std::process::Command::new("true").spawn().expect("spawn");
        let pid = child.id();
        child.wait().expect("reaped");
        assert_eq!(terminate(pid), Ok(Stopped::AlreadyExited));
    }

    #[test]
    fn stopping_a_running_process_signals_it() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn");
        assert_eq!(terminate(child.id()), Ok(Stopped::Signalled));
        let status = child.wait().expect("reaped");
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(libc::SIGTERM));
    }

    #[test]
    fn descendants_survives_cycles() {
        // A malformed parent chain must not hang the collector.
        let children = HashMap::from([(1, vec![2]), (2, vec![1])]);
        let mut got = descendants(1, &children);
        got.sort();
        assert_eq!(got, vec![1, 2]);
    }
}
