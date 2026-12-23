//! cctop's own rmux daemon, built into the cctop binary (#197).
//!
//! Every agent cctop keeps alive lives in an rmux daemon, and that daemon is
//! this one: the rmux server linked into this binary, run as `cctop mux
//! daemon`, on a socket under cctop's own runtime directory, which nothing of
//! the user's knows about. No `rmux` has to be installed, and an `rmux` the
//! user does run never sees cctop's agents, never applies its config to them,
//! and ends none of them with its `kill-server`.
//!
//! What keeps the two apart is that the socket is computed here and nowhere
//! else, and from nothing the user's rmux reads: not `$RMUX`, `$TMUX`,
//! `RMUX_TMPDIR`, `TMUX_TMPDIR` or any `RMUX_SDK_*` variable. A cctop started
//! inside one of the user's rmux panes therefore still reaches its own daemon.
//!
//! The cost of that, said plainly because it lands on upgrade: cctop up to
//! 0.31 kept its agents in the user's own rmux daemon, as `cctop-*` sessions.
//! Those are still running there after an update, and this cctop does not see
//! them — it never lists, attaches to or touches a session of another daemon.
//! `rmux attach -t cctop-…` reaches one by hand, and `cctop doctor` says so.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rmux_proto::{
    CapturePaneRequest, CopyModeRequest, DisplayMessageRequest, HasSessionRequest,
    KillSessionRequest, ListClientsRequest, ListPanesRequest, ListSessionsRequest,
    NewSessionExtRequest, OptionScopeSelector, PaneTarget, Request, Response, SendKeysExtRequest,
    SessionName, SetOptionByNameRequest, SetOptionMode, Target,
};

/// The longest path a unix socket address holds: `sun_path` is 108 bytes on
/// Linux, one of which is the terminating NUL.
const SUN_PATH_MAX: usize = 107;

/// Where cctop's daemon keeps its socket and the config it starts with.
///
/// Under `mux/` so the shim's sweep of `<pid>.sock` files in the directory
/// above never looks at it (see `shim::socket_dir`), and per wire version so a
/// cctop that speaks a newer protocol than the daemon left running by an older
/// one starts its own beside it rather than talking past it.
pub fn dir() -> PathBuf {
    dir_in(&crate::config::runtime_base())
}

/// [`dir`], under a runtime directory given.
pub(crate) fn dir_in(runtime: &Path) -> PathBuf {
    runtime
        .join("cctop")
        .join("mux")
        .join(format!("w{}", rmux_proto::RMUX_WIRE_VERSION))
}

/// The socket of cctop's daemon, or why there cannot be one.
///
/// Where this process starts agents. One it only finds may be in the user's
/// other daemon: see [`others`] and [`route`].
///
/// A login's cctop and one whose environment names no runtime directory would
/// each start a daemon the other never looks in, so both use the one already
/// running: the login's if both are, as the place an older cctop looks. Settled
/// by the first daemon found, since one coming or going later must not change
/// what this process's names mean; until there is one, no name means anything.
/// Only a launch, once that daemon has gone, settles on another: see [`resettle`].
pub fn socket() -> Result<PathBuf, String> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(socket) = TEST_SOCKET.with(|socket| socket.borrow().clone()) {
        return Ok(socket);
    }
    let own = dir().join("default");
    if crate::under_test() {
        return checked(own);
    }
    let mut joined = JOINED.lock().unwrap_or_else(|e| e.into_inner());
    if joined.is_none() {
        let usual = usual();
        if usual.contains(&own) {
            *joined = usual.into_iter().find_map(Daemon::at).map(|d| d.socket);
        }
    }
    // Unless a logout has taken the directory since.
    match joined
        .as_ref()
        .filter(|s| s.parent().is_some_and(Path::exists))
    {
        Some(joined) => checked(joined.clone()),
        None => checked(own),
    }
}

/// The daemon [`socket`] settled on.
static JOINED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Settle on the user's other daemon when the one settled on has gone, so that
/// a long-lived cctop does not start a second beside it.
fn resettle() {
    if let Ok(own) = socket()
        && let Some(daemon) = successor(&own, others())
    {
        *JOINED.lock().unwrap_or_else(|e| e.into_inner()) = Some(daemon.socket);
    }
}

/// Which of `others` a launch goes to instead of `own`: none while `own` may
/// still be there, however slow to answer.
///
/// ponytail: nor one holding a session under a name of [`OURS`]. A tab whose
/// agent ended still goes by that name, and closing it would kill the other's.
/// The launch then starts a second daemon, which is searched like any; telling
/// them apart would take tabs that know their daemon and not only their name.
fn successor(own: &Path, others: Vec<Daemon>) -> Option<Daemon> {
    if others.is_empty()
        || !matches!(
            rmux_client::connect_or_absent(own),
            Ok(rmux_client::ConnectResult::Absent)
        )
    {
        return None;
    }
    others.into_iter().find(|daemon| {
        let socket = daemon.socket.clone();
        within(OTHER_DEADLINE, move || {
            list_named(&socket, "", str::to_string)
        })
        .flatten()
        .is_some_and(|(names, _)| !names.iter().any(|name| was_ours(name)))
    })
}

/// Where a daemon of this user's may be, whichever cctop started it: under the
/// login's runtime directory, or the cache.
fn usual() -> Vec<PathBuf> {
    crate::config::login_runtime()
        .into_iter()
        .chain([crate::config::cache_base()])
        .map(|dir| standard(&dir))
        .collect()
}

/// The socket under a runtime directory.
fn standard(runtime: &Path) -> PathBuf {
    dir_in(runtime).join("default")
}

/// How long one of [`others`] is given to answer. It is never waited for
/// longer: a daemon this process did not choose must not hang it.
const OTHER_DEADLINE: Duration = Duration::from_secs(2);

/// A running daemon of this user's that is not this process's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Daemon {
    pub(crate) pid: u32,
    socket: PathBuf,
}

impl Daemon {
    /// The daemon answering on `socket`, if it is this user's, under this home.
    /// Asked of the kernel, which knows who bound it, not of the path.
    fn at(socket: PathBuf) -> Option<Daemon> {
        use std::os::fd::AsRawFd;
        let stream = crate::hook::reach(&socket)?;
        let mut peer = libc::ucred {
            pid: 0,
            uid: u32::MAX,
            gid: 0,
        };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: an open descriptor, and a `ucred` whose length is passed in.
        let asked = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                std::ptr::from_mut(&mut peer).cast(),
                &mut len,
            )
        };
        let pid = u32::try_from(peer.pid).ok()?;
        (asked == 0 && peer.uid == crate::config::euid() && crate::config::same_home(pid))
            .then_some(Daemon { pid, socket })
    }

    /// [`list_all_panes`] of this daemon, its sessions called what [`route`]
    /// finds them by when a name is one of [`OURS`].
    pub(crate) fn panes(&self, format: &str) -> Option<String> {
        let (daemon, format) = (self.clone(), format.to_string());
        within(OTHER_DEADLINE, move || {
            list_named(&daemon.socket, &format, |name| match was_ours(name) {
                true => format!("{name}@{}", daemon.pid),
                false => name.to_string(),
            })
        })?
        .map(|(_, listing)| listing)
    }
}

/// The daemon running as `pid`, by the `--socket` on its command line.
pub(crate) fn daemon_at_pid(pid: u32) -> Option<Daemon> {
    // Asked before connecting: a fixture's cctop has no business on the socket
    // of the daemon its developer works in, nor has a test run in one's tab.
    if crate::under_test() || !crate::config::same_home(pid) {
        return None;
    }
    let line = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let mut args = line.split(|b| *b == 0).skip(1);
    if (args.next(), args.next(), args.next()) != (Some(b"mux"), Some(b"daemon"), Some(b"--socket"))
    {
        return None;
    }
    use std::os::unix::ffi::OsStrExt;
    let socket = PathBuf::from(std::ffi::OsStr::from_bytes(args.next()?));
    // One of another wire version cannot be talked to: see [`dir`].
    let wire = dir_in(Path::new(""));
    if socket.parent()?.file_name() != wire.file_name() {
        return None;
    }
    // A socket wiped and bound again answers for some other daemon.
    Daemon::at(socket).filter(|daemon| daemon.pid == pid)
}

/// This user's daemon in the other of the two [`usual`] places, when it is
/// running.
///
/// Two run side by side when one cctop was started in a login and another by
/// something with no `$XDG_RUNTIME_DIR`. Each holds agents the person has open,
/// so what is asked about sessions is asked of both.
///
/// None for a cctop pointed at a runtime directory of its own, which is how a
/// test or an experiment asks to be left alone.
fn others() -> Vec<Daemon> {
    #[cfg(test)]
    if let Some(other) = TEST_OTHER.with(|other| other.borrow().clone()) {
        return vec![other];
    }
    if crate::under_test() {
        return Vec::new();
    }
    let usual = usual();
    match socket() {
        Ok(own) if usual.contains(&own) => usual
            .into_iter()
            .filter(|socket| *socket != own)
            .filter_map(Daemon::at)
            .collect(),
        _ => Vec::new(),
    }
}

/// Every name this process has known a session of its own daemon by.
///
/// Such a name is never looked for in [`others`]: two daemons hand out the same
/// `cctop-claude`, and once ours had ended, the kill or the keystrokes meant
/// for it would have gone to the other's.
static OURS: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

fn remember(name: &str) {
    OURS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(name.to_string());
}

fn was_ours(name: &str) -> bool {
    OURS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(name)
}

/// A session's name, and the pid of the daemon holding it when the name says.
///
/// `cctop-claude@4242` is the `cctop-claude` of the daemon running as 4242: two
/// daemons hand out the same names, and typing into the wrong agent is worse
/// than not finding one. No name cctop gives has an `@` in it.
pub(crate) fn split_daemon(name: &str) -> (&str, Option<u32>) {
    match name.rsplit_once('@').map(|(n, pid)| (n, pid.parse())) {
        Some((bare, Ok(pid))) => (bare, Some(pid)),
        _ => (name, None),
    }
}

/// The socket of the daemon holding `name`, and what it calls it there: this
/// process's own daemon unless only another has it.
pub(crate) fn route(name: &str) -> Result<(PathBuf, String), String> {
    route_from(socket()?, others(), name)
}

/// `work` on the daemon holding `name`, given its socket and what it calls it
/// there: finding which it is and the work together take [`ANSWER_DEADLINE`]
/// at most, for a caller on the draw loop.
pub(crate) fn routed_within<T: Send + 'static>(
    name: &str,
    work: impl FnOnce(&Path, &str) -> T + Send + 'static,
) -> Option<T> {
    // Where the daemons are is asked here, since a test's belong to its thread.
    // Neither waits for a daemon to answer.
    let (own, others, name) = (socket().ok()?, others(), name.to_string());
    within(ANSWER_DEADLINE, move || {
        let (socket, name) = route_from(own, others, &name).ok()?;
        Some(work(&socket, &name))
    })?
}

/// [`route`], among daemons already found.
fn route_from(own: PathBuf, others: Vec<Daemon>, name: &str) -> Result<(PathBuf, String), String> {
    if let (bare, Some(pid)) = split_daemon(name) {
        let daemon = daemon_at_pid(pid).ok_or("the cctop daemon holding it is gone")?;
        return Ok((daemon.socket, bare.to_string()));
    }
    let holds = |socket: &Path| {
        let (socket, name) = (socket.to_path_buf(), name.to_string());
        within(OTHER_DEADLINE, move || has_session_at(&socket, &name))
    };
    let ours = others.is_empty()
        || was_ours(name)
        || match holds(&own) {
            Some(true) => {
                remember(name);
                true
            }
            Some(false) => false,
            // It did not say, and another's of the same name may be some other
            // agent.
            None => true,
        };
    let socket = match ours {
        true => own,
        false => others
            .into_iter()
            .map(|daemon| daemon.socket)
            .find(|socket| holds(socket) == Some(true))
            .unwrap_or(own),
    };
    Ok((socket, name.to_string()))
}

/// A socket path the kernel can bind, or a message saying which one could not.
fn checked(path: PathBuf) -> Result<PathBuf, String> {
    let length = path.as_os_str().len();
    if length > SUN_PATH_MAX {
        return Err(format!(
            "cctop's rmux socket would be {} ({length} bytes), longer than the {SUN_PATH_MAX} a \
             unix socket path can hold; set XDG_RUNTIME_DIR to a shorter directory",
            path.display()
        ));
    }
    Ok(path)
}

/// How many lines of an agent's output a pane keeps.
///
/// rmux reports no `history-limit` until one is set, so what a pane keeps
/// unasked is rmux's business and not something to rely on — tmux's answer was
/// 2000, which is a few minutes of a working agent: a pane you can scroll but
/// not scroll *back* to anything. These lines cost nothing until they exist and
/// are gone with the session.
pub const HISTORY_LINES: &str = "50000";

/// The options every session in cctop's daemon starts with, as the config the
/// daemon loads at startup.
///
/// Defaults of the daemon rather than options set on each session after the
/// fact, because the daemon is cctop's to configure and because one of them
/// cannot be set after the fact: a pane's scrollback is allocated when the
/// pane is *made* and never resized, so `history-limit` has to be in force
/// before the agent's pane exists.
///
/// - `history-limit`: [`HISTORY_LINES`].
/// - `mouse on`: rmux is on the alternate screen, so the scrollback of the
///   terminal cctop runs in holds none of the agent's output, and the history
///   that does is reachable only from copy-mode. With the mouse on, the wheel
///   enters copy-mode and scrolls, as it does in a terminal with no rmux.
/// - `status off`: a cctop pane already has a border with the agent's name on
///   it, and rmux's bar carries a clock that repaints every `status-interval`.
///   A pane's fallback idleness test is "has the screen stopped changing", so a
///   ticking clock made every abandoned agent read as busy forever.
/// - `window-size latest`: several cctops may hold a client on one session —
///   that is what sharing tabs means — and at rmux's default the window is
///   sized to the smallest of them. `latest` fits whichever is being used.
/// - `allow-passthrough on`: a harness wraps its desktop notification (OSC 9)
///   in rmux's passthrough sequence, which rmux swallows unless told
///   otherwise, and cctop listens for it in the pane's parser.
/// - `set-clipboard on`: at `external`, clipboard writes from inside a pane are
///   dropped, so a copy in Claude Code went nowhere.
/// - `remain-on-exit failed`: see [`REMAIN_ON_EXIT`].
/// - `extended-keys on`: see [`EXTENDED_KEYS`].
/// - `prefix None`, `prefix2 None`: cctop's keys are its own and nobody drives
///   these sessions with rmux's bindings, so tmux's `C-b` prefix only ate a key
///   an agent wanted — Claude Code's Ctrl+B, "run in background", never
///   arrived in a tab whose keys went through an rmux client, which is every
///   remote tab.
/// - [`MOUSE_MENUS`]: no right-click menus.
fn defaults() -> String {
    format!(
        "\
set-option -g history-limit {HISTORY_LINES}
set-option -g mouse on
set-option -g status off
set-option -g window-size latest
set-option -g allow-passthrough on
set-option -s set-clipboard on
set-option -wg remain-on-exit {REMAIN_ON_EXIT}
set-option -s extended-keys {EXTENDED_KEYS}
set-option -g prefix None
set-option -g prefix2 None
{MOUSE_MENUS}"
    )
}

/// rmux's menus, taken off — the right-click ones, and the kill confirmation
/// on a pane control — and a right-click on a pane handed to its program only
/// when that program asked for the mouse.
///
/// tmux's defaults, which rmux keeps, answer a right-click on a pane whose
/// program did not ask for the mouse with a menu of splits, swaps and a kill,
/// drawn over the agent. In Windows Terminal a right-click is how you paste,
/// and through an rmux client — every tab opened from another machine — that
/// paste opened the menu instead, with `X` one keystroke from ending the
/// agent. Nobody drives these sessions with rmux's menus (see `prefix` above),
/// so they go; the pass-through half of the default binding stays, so an
/// agent that does want its right-click still gets it.
pub const MOUSE_MENUS: &str = "\
unbind-key -q -n M-MouseDown3Pane
unbind-key -q -n MouseDown3Status
unbind-key -q -n M-MouseDown3Status
unbind-key -q -n MouseDown3StatusLeft
unbind-key -q -n M-MouseDown3StatusLeft
unbind-key -q -n MouseDown1Control9
bind-key -n MouseDown3Pane if-shell -F -t = \"#{mouse_any_flag}\" { select-pane -t = ; send-keys -M }
";

/// Apply [`MOUSE_MENUS`] to a daemon already running.
///
/// A daemon reads [`defaults`] once, when it starts, and lives as long as any
/// session does — weeks, on a machine whose tabs are always open — so a daemon
/// started by an older cctop would keep the menus until every tab closed.
/// Sent on each attach, which is cheap, and best effort: a daemon that refuses
/// it still attaches, with the menus it had.
fn take_menus_off(connection: &mut rmux_client::Connection) {
    let request = Request::SourceFile(Box::new(rmux_proto::SourceFileRequest {
        paths: vec!["-".to_string()],
        quiet: true,
        parse_only: false,
        verbose: false,
        expand_paths: false,
        target: None,
        caller_cwd: None,
        stdin: Some(MOUSE_MENUS.to_string()),
    }));
    let _ = exchange(connection, &request);
}

/// What a session's pane does when its agent exits: stay, frozen, when the
/// exit was a failure, and go as before when it was not.
///
/// Without it an agent that died at once took its session with it, and with
/// the session went everything it printed — the client attached to it saw the
/// session end and exited, and the pane in cctop vanished before anyone could
/// read why. Kept, the dead pane still shows the agent's last screen and rmux
/// can say how it ended (`#{pane_dead_status}`), which is what
/// [`rmux::ended`](crate::rmux::ended) reads.
///
/// `failed` rather than `on`, so an agent that was asked to exit and did — a
/// `/exit`, a shell's `exit` — closes its session as it always did, with no
/// cctop needing to be there to clean it up. A kept session is ended by the
/// cctop showing it, once dismissed, or swept by any cctop once nobody is; see
/// `ui::panes::App::sync_shared_tabs`.
pub const REMAIN_ON_EXIT: &str = "failed";

/// Whether rmux asks the terminal its client runs in for keys that have no
/// legacy encoding, so that Shift+Enter reaches an agent as Shift+Enter — a
/// newline in Claude Code — rather than as the Enter that submits.
///
/// At rmux's default, `off`, it never asks, and a terminal that was not asked
/// sends Shift+Enter as a bare carriage return, which nothing downstream can
/// tell from Enter. cctop's own panes got by without it, because cctop sends
/// the extended form unasked (`attach::Attach::assume_extended_keys`); a person
/// running `cctop mux attach` in their own terminal had no such help, and
/// Shift+Enter submitted. `on` is what Claude Code's documentation asks of
/// tmux, and does no more than ask: rmux still hands a pane's program the
/// extended form only when that program asked for it, and the plain key
/// otherwise, so a shell is never given `[13;2u` to print. The terminals that
/// are asked are the ones rmux knows to understand it, xterm's family among
/// them, which is why tmux's companion `terminal-features 'xterm*:extkeys'` is
/// not needed here: rmux has that one built in.
pub const EXTENDED_KEYS: &str = "on";

/// How long cctop waits for its daemon to come up, or to answer.
const DEADLINE: Duration = Duration::from_secs(30);

/// Run the daemon on `socket` in this process until its last session ends.
///
/// What `cctop mux daemon` runs. The config is written here, by the binary that
/// is about to read it, so a daemon never starts with options from a different
/// cctop than its own.
pub fn serve(socket: &Path) -> Result<(), String> {
    let socket = checked(socket.to_path_buf())?;
    let parent = socket
        .parent()
        .ok_or_else(|| format!("{} has no directory", socket.display()))?;
    let config = parent.join("cctop.conf");
    std::fs::write(&config, defaults())
        .map_err(|e| format!("could not write {}: {e}", config.display()))?;
    let config = rmux_server::DaemonConfig::new(socket)
        // Only cctop's own file: never `~/.rmux.conf` or `~/.tmux.conf`, which
        // belong to the user's own sessions.
        .with_config_files(vec![config], true, None)
        // The shim it would put on a pane's PATH runs an `rmux` binary, which
        // this daemon does not have.
        .without_tmux_shim();
    // The runtime upstream's `rmux-daemon` builds: one worker, and a stack
    // big enough for the command queue's large futures in a debug build.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_stack_size(8 * 1024 * 1024)
        .max_blocking_threads(128)
        .thread_keep_alive(Duration::from_secs(2))
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("could not start the daemon's runtime: {e}"))?;
    runtime
        .block_on(async move {
            let server = rmux_server::ServerDaemon::new(config).bind().await?;
            server.wait().await
        })
        .map_err(|e| format!("cctop's rmux daemon: {e}"))
}

/// The variables that would point a process at some other multiplexer.
///
/// Stripped from the daemon's environment, so a cctop started inside the user's
/// rmux or tmux does not hand that address down to every agent's pane. The
/// daemon sets `TMUX` for its own panes to its own socket, as tmux does.
const FOREIGN: &[&str] = &[
    "TMUX",
    "TMUX_PANE",
    "TMUX_TMPDIR",
    "RMUX",
    "RMUX_PANE",
    "RMUX_TMPDIR",
];

/// Whether `var` is one of the variables a pane must not inherit from cctop.
///
/// That includes the marks [`crate::drive`] puts on an agent an agent started.
/// They are set per session, never inherited, and a daemon first started by
/// such an agent's MCP server would otherwise hand them to every pane it ever
/// makes — counting the person's own agents as spawned ones, and against the
/// depth limit.
fn foreign(var: &std::ffi::OsStr) -> bool {
    var.to_str().is_some_and(|v| {
        FOREIGN.contains(&v) || v.starts_with("RMUX_SDK_") || crate::drive::MARKS.contains(&v)
    })
}

/// Start cctop's daemon unless one is answering already.
///
/// Only the paths that create a session call this: a tab being launched, a
/// detached start, the web launcher. Everything that only asks questions uses
/// [`ask`], which never starts anything and reads "no daemon" as "no sessions".
///
/// The daemon is this very binary, `cctop mux daemon`, detached into a session
/// of its own so that quitting cctop, or closing the terminal it ran in, leaves
/// the agents running. `/proc/self/exe` rather than a path, so a cctop whose
/// binary was replaced by `--update` still starts the daemon it speaks to.
///
/// ponytail: the daemon stays this process's child, and the SDK does not wait
/// on it, so one that exits (with its last session) while this cctop runs is a
/// zombie until cctop exits: a process-table entry for each daemon that ended
/// while this cctop ran, and nothing else.
pub fn start() -> Result<(), String> {
    resettle();
    let socket = socket()?;
    #[cfg(any(test, feature = "test-support"))]
    if TEST_SOCKET.with(|s| s.borrow().is_some()) {
        return TestDaemon::ensure(&socket);
    }
    #[cfg(any(test, feature = "test-support"))]
    if in_test_harness() {
        return Err("a test that starts an agent needs a mux::TestDaemon".into());
    }
    let mut daemon = match in_a_service() && scope_works() {
        // A daemon started from inside a systemd service is in that service's
        // cgroup, and goes when the service does: a scheduled run is a
        // oneshot, so its agent was killed the moment the run that started it
        // exited. A scope of its own keeps the daemon out of the service's
        // cgroup; `systemd-run --scope` execs the daemon in place, so it is
        // still this process's child, with this environment.
        true => {
            let mut scope = std::process::Command::new("systemd-run");
            scope
                .args(["--user", "--scope", "--quiet", "--collect", "--"])
                .arg("/proc/self/exe");
            scope
        }
        false => {
            let mut daemon = std::process::Command::new("/proc/self/exe");
            // Named for `ps` as what it is, rather than as the path it was run by.
            std::os::unix::process::CommandExt::arg0(&mut daemon, "cctop");
            daemon
        }
    };
    daemon.args(["mux", "daemon", "--socket"]).arg(&socket);
    for (var, _) in std::env::vars_os() {
        if foreign(&var) {
            daemon.env_remove(var);
        }
    }
    // The service's identity is not the daemon's, nor any agent's in it: a
    // cctop opened later in one of its tabs would take itself for a service.
    daemon
        .env_remove("INVOCATION_ID")
        .env_remove("JOURNAL_STREAM");
    daemon
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("could not start a runtime for rmux: {e}"))?;
    runtime.block_on(async move {
        rmux_sdk::Rmux::builder()
            .unix_socket(socket)
            .default_timeout(DEADLINE)
            .connect_or_start_with(daemon)
            .await
            .map(drop)
            .map_err(|e| format!("could not start cctop's rmux daemon: {e}"))
    })
}

/// Whether this process runs as part of a systemd unit — a scheduled run, or
/// a `cctop serve` installed as a service — which sets `INVOCATION_ID`.
fn in_a_service() -> bool {
    std::env::var_os("INVOCATION_ID").is_some()
}

/// Whether `systemd-run --user --scope` can be used here: asked once by
/// running `true` in one, since a machine with a user manager but no bus to
/// it answers only by failing.
fn scope_works() -> bool {
    std::process::Command::new("systemd-run")
        .args(["--user", "--scope", "--quiet", "--collect", "--", "true"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A connection to cctop's daemon, or `None` when it is not running.
fn connect() -> Option<rmux_client::Connection> {
    connect_at(&socket().ok()?)
}

/// A connection to the daemon holding `name`, and its name there.
fn connect_to(name: &str) -> Option<(rmux_client::Connection, SessionName)> {
    let (socket, name) = route(name).ok()?;
    Some((connect_at(&socket)?, session(&name).ok()?))
}

/// [`connect`], to a socket already resolved.
///
/// The socket is a parameter so that a caller which works on a thread of its
/// own reaches the same daemon: the path is computed once, on the thread
/// that knows where it is, and the work happens wherever it happens to run.
fn connect_at(socket: &Path) -> Option<rmux_client::Connection> {
    match rmux_client::connect_or_absent(socket) {
        Ok(rmux_client::ConnectResult::Connected(connection)) => Some(connection),
        _ => None,
    }
}

/// One request to cctop's daemon, its error turned into a message.
///
/// Never starts the daemon: a question asked of no daemon is answered by the
/// caller as "nothing there".
pub fn ask(request: Request) -> Result<Response, String> {
    ask_at(&socket()?, request)
}

/// [`ask`], of the daemon on `socket`.
fn ask_at(socket: &Path, request: Request) -> Result<Response, String> {
    let mut connection = connect_at(socket).ok_or("cctop's rmux daemon is not running")?;
    exchange(&mut connection, &request)
}

fn exchange(
    connection: &mut rmux_client::Connection,
    request: &Request,
) -> Result<Response, String> {
    match connection.roundtrip(request) {
        Ok(Response::Error(error)) => Err(error.error.to_string()),
        Ok(response) => Ok(response),
        Err(error) => Err(error.to_string()),
    }
}

/// What a command printed, as the `rmux` command line would have printed it.
///
/// The formats cctop asks for are rendered by the daemon, so the text is the
/// same as the shell-out's stdout and the parsing in [`crate::rmux`] serves
/// both.
fn printed(response: &Response) -> String {
    response
        .command_output()
        .map(|output| String::from_utf8_lossy(output.stdout()).into_owned())
        .unwrap_or_default()
}

fn session(name: &str) -> Result<SessionName, String> {
    SessionName::new(name.to_string()).map_err(|e| e.to_string())
}

/// Whether a session by exactly this name is alive.
pub fn has_session(name: &str) -> bool {
    route(name).is_ok_and(|(socket, name)| has_session_at(&socket, &name))
}

fn has_session_at(socket: &Path, name: &str) -> bool {
    let Ok(target) = session(name) else {
        return false;
    };
    matches!(
        ask_at(socket, Request::HasSession(HasSessionRequest { target })),
        Ok(Response::HasSession(found)) if found.exists
    )
}

/// Create a detached session running `argv`, starting the daemon if need be.
pub fn new_session(
    name: &str,
    cwd: Option<&Path>,
    mut environment: Vec<String>,
    argv: &[String],
) -> Result<(), String> {
    start()?;
    // Every session says its own name to what runs in it: a remote tab's
    // bridge keys its link stats by it (see `link_health`), and has no other
    // way to learn which session it is in short of a client of its own.
    environment.push(format!("{}={name}", crate::link_health::TAB_ENV));
    // Also set here, and not only in [`defaults`], because a daemon started by
    // an older cctop read a config without them and runs until its last session
    // ends. Before the session is made: an agent that fails does so at once,
    // and an option set after it would be set on a pane that had already gone.
    // A client already attached to that daemon is asked for extended keys as
    // soon as the option changes, without reattaching.
    for (scope, name, value) in [
        (
            OptionScopeSelector::WindowGlobal,
            "remain-on-exit",
            REMAIN_ON_EXIT,
        ),
        (
            OptionScopeSelector::ServerGlobal,
            "extended-keys",
            EXTENDED_KEYS,
        ),
        (OptionScopeSelector::SessionGlobal, "prefix", "None"),
        (OptionScopeSelector::SessionGlobal, "prefix2", "None"),
    ] {
        let _ = set_option(&socket()?, scope, name, value);
    }
    let request = NewSessionExtRequest {
        session_name: Some(session(name)?),
        working_directory: cwd
            .filter(|d| d.is_dir())
            .map(|d| d.to_string_lossy().into_owned()),
        detached: true,
        size: None,
        environment: (!environment.is_empty()).then_some(environment),
        group_target: None,
        attach_if_exists: false,
        detach_other_clients: false,
        kill_other_clients: false,
        flags: None,
        window_name: None,
        print_session_info: false,
        print_format: None,
        // The form `rmux new-session -- argv` sends, so an agent's argv is read
        // exactly as it was through the command line.
        command: (!argv.is_empty()).then(|| argv.to_vec()),
        process_command: None,
        // None, as the `rmux` command line sends on unix: the pane's
        // environment is the daemon's, plus `environment` above.
        client_environment: None,
        skip_environment_update: false,
    };
    ask(Request::NewSessionExt(Box::new(request)))?;
    remember(name);
    Ok(())
}

/// End a session, and the agent in it.
pub fn kill_session(name: &str) -> Result<(), String> {
    let (socket, name) = route(name)?;
    let request = KillSessionRequest {
        target: session(&name)?,
        kill_all_except_target: false,
        clear_alerts: false,
        kill_group: false,
    };
    ask_at(&socket, Request::KillSession(request)).map(drop)
}

/// Set a session option — one of the `@cctop_*` records, usually.
pub fn set_session_option(name: &str, option: &str, value: &str) -> Result<(), String> {
    let (socket, name) = route(name)?;
    let scope = OptionScopeSelector::Session(session(&name)?);
    set_option(&socket, scope, option, value)
}

/// Set `option` at `scope`, replacing whatever it held.
fn set_option(
    socket: &Path,
    scope: OptionScopeSelector,
    option: &str,
    value: &str,
) -> Result<(), String> {
    let request = SetOptionByNameRequest {
        scope,
        name: option.to_string(),
        value: Some(value.to_string()),
        mode: SetOptionMode::Replace,
        only_if_unset: false,
        unset: false,
        unset_pane_overrides: false,
        format: false,
        format_target: None,
    };
    ask_at(socket, Request::SetOptionByName(Box::new(request))).map(drop)
}

/// The panes of one session, rendered through `format`, one line each.
pub fn list_panes(name: &str, format: &str) -> Option<String> {
    let (mut connection, target) = connect_to(name)?;
    // Answered under the name it was asked by, which callers look for.
    let format = format.replace("#{session_name}", name);
    panes_of(&mut connection, target, &format)
}

fn panes_of(
    connection: &mut rmux_client::Connection,
    target: SessionName,
    format: &str,
) -> Option<String> {
    let request = Request::ListPanes(Box::new(ListPanesRequest {
        target,
        target_window_index: None,
        format: Some(format.to_string()),
        filter: None,
        sort_order: None,
        reversed: false,
    }));
    exchange(connection, &request).ok().map(|r| printed(&r))
}

/// Every pane of every session, rendered through `format` — what
/// `list-panes -a -F` prints. `None` when no daemon is running.
///
/// The protocol lists panes per session, so this is one listing of sessions and
/// one of panes for each, over a single connection. A session that ends between
/// the two is skipped rather than failing the lot.
///
/// The sessions of [`others`] come after this process's own, one whose name is
/// taken here under the name [`split_daemon`] describes.
///
/// ponytail: only the session's name is told apart, not the names its options
/// hold, so a split of another daemon's whose leading session's name is taken
/// here is drawn beside the tab of that name.
pub fn list_all_panes(format: &str) -> Option<String> {
    let own = list_named(&socket().ok()?, format, str::to_string);
    if let Some((names, _)) = &own {
        names.iter().for_each(|name| remember(name));
    }
    let others = others();
    if others.is_empty() {
        return own.map(|(_, listing)| listing);
    }
    let (_, mut out) = own.unwrap_or_default();
    for daemon in others {
        out.push_str(&daemon.panes(format).unwrap_or_default());
    }
    Some(out)
}

/// [`list_all_panes`], against a socket already resolved.
///
/// The socket is a parameter so that a caller which works on a thread of its
/// own reaches the same daemon: the path is computed once, on the thread
/// that knows where it is, and the work happens wherever it happens to run.
pub fn list_all_panes_at(socket: &Path, format: &str) -> Option<String> {
    list_named(socket, format, str::to_string).map(|(_, listing)| listing)
}

/// The sessions on `socket`, and [`list_all_panes_at`] with each called what
/// `called` makes of its name.
fn list_named(
    socket: &Path,
    format: &str,
    called: impl Fn(&str) -> String,
) -> Option<(Vec<String>, String)> {
    let mut connection = connect_at(socket)?;
    let sessions = exchange(
        &mut connection,
        &Request::ListSessions(ListSessionsRequest {
            format: Some("#{session_name}".to_string()),
            filter: None,
            sort_order: None,
            reversed: false,
        }),
    )
    .ok()?;
    let mut out = String::new();
    let names: Vec<String> = printed(&sessions).lines().map(str::to_string).collect();
    for name in &names {
        let Ok(target) = session(name) else { continue };
        let format = format.replace("#{session_name}", &called(name));
        if let Some(panes) = panes_of(&mut connection, target, &format) {
            out.push_str(&panes);
        }
    }
    Some((names, out))
}

/// A session's first pane: the one cctop started its agent in.
fn first_pane(connection: &mut rmux_client::Connection, name: &str) -> Option<PaneTarget> {
    let listing = panes_of(
        connection,
        session(name).ok()?,
        "#{session_name}:#{window_index}.#{pane_index}",
    )?;
    pane_target(listing.lines().next()?)
}

/// A pane named the way [`list_all_panes`] can print it, `session:window.pane`.
pub fn pane_target(text: &str) -> Option<PaneTarget> {
    match Target::parse(text.trim()).ok()? {
        Target::Pane(pane) => Some(pane),
        _ => None,
    }
}

/// `display-message -p` against a session's first pane.
pub fn display(name: &str, format: &str) -> Option<String> {
    let (socket, name) = route(name).ok()?;
    display_at(&socket, &name, format)
}

/// [`display`], against a socket already resolved.
///
/// The socket is a parameter so that a caller which works on a thread of its
/// own reaches the same daemon: the path is computed once, on the thread
/// that knows where it is, and the work happens wherever it happens to run.
pub fn display_at(socket: &Path, name: &str, format: &str) -> Option<String> {
    let mut connection = connect_at(socket)?;
    let pane = first_pane(&mut connection, name)?;
    let response = exchange(
        &mut connection,
        &Request::DisplayMessage(DisplayMessageRequest {
            target: Some(Target::Pane(pane)),
            print: true,
            message: Some(format.to_string()),
            empty_target_context: false,
        }),
    )
    .ok()?;
    Some(printed(&response))
}

/// What rmux says of the client whose process is `pid`, attached to `name`:
/// its `client_activity` — the time of its last input, in seconds — and the
/// size of the window it shows. `None` when that client is not there.
///
/// Two requests: `list-clients` leaves the window's formats empty, so the size
/// is asked of the session's pane.
pub fn client_view(name: &str, pid: u32) -> Option<(u64, (u16, u16))> {
    let listing = list_clients(name, "#{client_pid}\t#{client_activity}")?;
    let activity = listing.lines().find_map(|line| {
        let (who, activity) = line.split_once('\t')?;
        (who.trim().parse::<u32>().ok()? == pid).then(|| activity.trim().parse().ok())?
    })?;
    let size = display(name, "#{window_width} #{window_height}")?;
    let mut parts = size.split_whitespace().map(|v| v.parse::<u16>().ok());
    Some((
        activity,
        parts.next().flatten().zip(parts.next().flatten())?,
    ))
}

/// The clients attached to a session, rendered through `format`.
pub fn list_clients(name: &str, format: &str) -> Option<String> {
    let (mut connection, target) = connect_to(name)?;
    let request = Request::ListClients(Box::new(ListClientsRequest {
        format: Some(format.to_string()),
        filter: None,
        sort_order: None,
        reversed: false,
        target_session: Some(target),
    }));
    let response = exchange(&mut connection, &request).ok()?;
    Some(printed(&response))
}

/// How long a caller on the draw loop waits for the daemon.
///
/// The rmux client's own bounds are five seconds to connect and fifteen to
/// read, and a caller that waits those out is a caller that has stopped
/// drawing: the keystroke would be pressed on a frozen screen, and `q` would
/// not answer either. The daemon is a process on this machine answering over
/// a unix socket, so it answers in microseconds when it is well; a quarter
/// of a second is a long time for that and short enough that nothing on
/// screen waits for it.
pub const ANSWER_DEADLINE: Duration = Duration::from_millis(250);

/// Run `work` on a thread of its own, and take its answer if it comes within
/// `limit`.
///
/// The thread is not abandoned: it ends when the daemon answers, or when the
/// client's own timeout expires, so nothing is left running for long. What
/// is given up is the answer — a caller that waited out its deadline takes
/// the question as unanswered, which for the paths that use this is the
/// safe answer: the key goes to the agent instead of the screen, and the
/// page says nothing rather than something false.
pub fn within<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx.recv_timeout(limit).ok()
}

/// How a scroll key reaches a session's first pane: see `rmux::scroll_key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// `copy-mode -eu`: enter copy-mode a page up, leaving it at the bottom.
    PageUp,
    /// `copy-mode -e`: enter copy-mode, leaving it at the bottom.
    Enter,
    /// `send-keys -X <command>`: a copy-mode command.
    Command(&'static str),
}

/// Apply one [`Scroll`] to a session's first pane.
pub fn scroll(name: &str, how: Scroll) -> bool {
    route(name).is_ok_and(|(socket, name)| scroll_at(&socket, &name, how))
}

/// [`scroll`], against a socket already resolved.
///
/// The socket is a parameter so that a caller which works on a thread of its
/// own reaches the same daemon: the path is computed once, on the thread
/// that knows where it is, and the work happens wherever it happens to run.
pub fn scroll_at(socket: &Path, name: &str, how: Scroll) -> bool {
    let Some(mut connection) = connect_at(socket) else {
        return false;
    };
    let Some(pane) = first_pane(&mut connection, name) else {
        return false;
    };
    let request = match how {
        Scroll::PageUp | Scroll::Enter => Request::CopyMode(CopyModeRequest {
            target: Some(pane),
            page_down: false,
            exit_on_scroll: true,
            hide_position: false,
            mouse_drag_start: false,
            cancel_mode: false,
            scrollbar_scroll: false,
            source: None,
            page_up: how == Scroll::PageUp,
        }),
        Scroll::Command(command) => Request::SendKeysExt(SendKeysExtRequest {
            target: Some(pane),
            keys: vec![command.to_string()],
            expand_formats: false,
            hex: false,
            literal: false,
            dispatch_key_table: false,
            copy_mode_command: true,
            forward_mouse_event: false,
            reset_terminal: false,
            repeat_count: None,
        }),
    };
    exchange(&mut connection, &request).is_ok()
}

/// The daemon holding `pane`'s session, and the pane as it is known there.
fn route_pane(pane: &PaneTarget) -> Result<(PathBuf, PaneTarget), String> {
    let (socket, name) = route(pane.session_name().as_str())?;
    let pane = PaneTarget::with_window(session(&name)?, pane.window_index(), pane.pane_index());
    Ok((socket, pane))
}

/// Type into a pane: `text` literally when `literal`, else as one named key.
pub fn send_keys(pane: &PaneTarget, key: &str, literal: bool) -> Result<(), String> {
    let (socket, pane) = route_pane(pane)?;
    let request = Request::SendKeysExt(SendKeysExtRequest {
        target: Some(pane),
        keys: vec![key.to_string()],
        expand_formats: false,
        hex: false,
        literal,
        dispatch_key_table: false,
        copy_mode_command: false,
        forward_mouse_event: false,
        reset_terminal: false,
        repeat_count: None,
    });
    ask_at(&socket, request).map(drop)
}

/// `capture-pane -p`: the visible screen of a pane, `-e` when `escapes` (the
/// colours kept) and `-J` when `join` (wrapped lines kept whole).
pub fn capture(pane: &PaneTarget, escapes: bool, join: bool) -> Option<Vec<u8>> {
    capture_from(pane, None, escapes, join)
}

/// [`capture`] from line `start` — negative reaches back into the history —
/// to the bottom of the screen: `capture-pane -p -S start`.
pub fn capture_from(
    pane: &PaneTarget,
    start: Option<i64>,
    escapes: bool,
    join: bool,
) -> Option<Vec<u8>> {
    let (socket, target) = route_pane(pane).ok()?;
    let request = Request::CapturePane(Box::new(CapturePaneRequest {
        target,
        start,
        end: None,
        print: true,
        buffer_name: None,
        alternate: false,
        escape_ansi: escapes,
        escape_sequences: false,
        include_format: false,
        hyperlinks: false,
        line_numbers: false,
        join_wrapped: join,
        use_mode_screen: false,
        preserve_trailing_spaces: false,
        do_not_trim_spaces: false,
        pending_input: false,
        quiet: false,
        start_is_absolute: false,
        end_is_absolute: false,
    }));
    let response = ask_at(&socket, request).ok()?;
    match response {
        Response::CapturePane(capture) => Some(capture.output?.stdout),
        _ => None,
    }
}

/// The argv a tab's pane runs to sit on a session of cctop's daemon: this
/// binary as an rmux client, creating the session first when `create` gives
/// the agent to put in it.
///
/// This binary, for a command line that this process or the daemon will run.
///
/// Its path, while there is a file at it. Once `cctop --update` has put a new
/// binary there, `current_exe` answers `/usr/local/bin/cctop (deleted)`, a
/// path with no file at it, and every tab the old cctop opened after that
/// failed to start its client until cctop was restarted. The new binary at the
/// plain path will not do either: it may speak another wire version, and so
/// look for its sessions under a daemon of its own (see [`dir`]), where the
/// running cctop's sessions are not.
///
/// So then `/proc/self/exe`, which the kernel resolves for whoever execs it:
/// a pane's client forked from this cctop runs this cctop's binary, and a
/// command the daemon runs, the daemon's — the two that speak to each other,
/// for the reason [`start`] starts the daemon the same way. Not while the file
/// is there, because then the path is what a person reads in `ps` and what a
/// later cctop could run again.
pub fn own_exe() -> PathBuf {
    match std::env::current_exe() {
        Ok(exe) if exe.exists() => exe,
        _ => PathBuf::from("/proc/self/exe"),
    }
}

/// The cctop installed where this one was run from: this binary's path, or —
/// once `--update` has replaced it, and the path reads `… (deleted)` — that
/// same path, which now holds the newer cctop. `None` when nothing is there.
///
/// For what another process will run later: a timer, an agent's MCP server.
/// [`own_exe`]'s `/proc/self/exe` is no good there — in another process it
/// names that process's own binary, so an agent handed it as its MCP server
/// ran `claude --mcp`.
pub fn installed_exe() -> Option<PathBuf> {
    installed_from(std::env::current_exe().ok()?)
}

/// [`installed_exe`] from a path as `current_exe` reports it.
fn installed_from(exe: PathBuf) -> Option<PathBuf> {
    if exe.exists() {
        return Some(exe);
    }
    let replaced = PathBuf::from(exe.to_str()?.strip_suffix(" (deleted)")?);
    replaced.exists().then_some(replaced)
}

/// The command a tab's pane runs to sit on session `name`: this binary's
/// `mux attach`, by [`own_exe`].
pub fn attach_argv(name: &str, create: Option<(&[String], Option<&Path>)>) -> Vec<String> {
    #[cfg(any(test, feature = "test-support"))]
    if in_test_harness() {
        // The harness would read `mux attach …` as test filters and run them in
        // a pane. A program that is not there fails the spawn instead, which is
        // what a pane whose client cannot run reports.
        return vec!["/nonexistent/cctop-mux-in-a-test-binary".to_string()];
    }
    attach_argv_of(
        own_exe().to_string_lossy().into_owned(),
        &pinned(name),
        create,
    )
}

/// `name` as another process must be told it while two daemons run: the client
/// decides for itself which of them is its own, and may decide otherwise.
fn pinned(name: &str) -> String {
    let holder = || Daemon::at(route(name).ok()?.0);
    match split_daemon(name).1.is_none() && !others().is_empty() {
        true => holder().map_or(name.to_string(), |d| format!("{name}@{}", d.pid)),
        false => name.to_string(),
    }
}

fn attach_argv_of(
    exe: String,
    name: &str,
    create: Option<(&[String], Option<&Path>)>,
) -> Vec<String> {
    let mut out = vec![exe, "mux".into(), "attach".into()];
    if let Some((argv, cwd)) = create {
        out.push("--create".into());
        if let Some(dir) = cwd.filter(|d| d.is_dir()) {
            out.push("--cwd".into());
            out.push(dir.to_string_lossy().into_owned());
        }
        out.push(name.to_string());
        out.push("--".into());
        out.extend(argv.iter().cloned());
    } else {
        out.push(name.to_string());
    }
    out
}

/// `cctop mux …`: the daemon itself, and the few commands a human (and the
/// test driver) needs to look inside it. All of them act on cctop's socket and
/// no other. Returns the exit code.
pub fn main(args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        Some("daemon") => match args.get(1..) {
            Some([flag, socket]) if flag == "--socket" => serve(Path::new(socket)),
            _ => Err("usage: cctop mux daemon --socket <path>".to_string()),
        },
        Some("attach") => attach(&args[1..]),
        Some("ls") => ls(),
        // A session of this machine's, opened from a tab on another: see
        // [`crate::remote_open`]. `open` runs here; `reach` is the other
        // machine's end of a sibling's terminal.
        Some("open") => crate::remote_open::held(crate::remote_open::open_here(&args[1..])),
        Some("reach") => crate::remote_open::held(crate::remote_open::bridge(&args[1..])),
        // A new agent rather than a session: `new` starts it here, `launch`
        // is the other machine's end of it.
        Some("new") => crate::remote_open::held(crate::remote_open::new_here(&args[1..])),
        Some("launch") => crate::remote_open::held(crate::remote_open::bridge_new(&args[1..])),
        Some("kill-session") => match args.get(1..) {
            Some([flag, name]) if flag == "-t" => kill_session(name),
            _ => Err("usage: cctop mux kill-session -t <name>".to_string()),
        },
        Some("socket") => socket().map(|path| println!("{}", path.display())),
        _ => Err(
            "usage: cctop mux <attach NAME | ls | kill-session -t NAME | socket | \
             open PROVIDER ID [DIR] | reach MACHINE PROVIDER ID | new AGENT DIR | \
             launch MACHINE AGENT DIR>"
                .to_string(),
        ),
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("cctop mux: {error}");
            1
        }
    }
}

/// `cctop mux ls`: cctop's sessions, as `rmux ls` would list them.
fn ls() -> Result<(), String> {
    let Some(mut connection) = connect() else {
        // No daemon is no sessions, as `running` reads it too.
        return Ok(());
    };
    let response = exchange(
        &mut connection,
        &Request::ListSessions(ListSessionsRequest {
            format: None,
            filter: None,
            sort_order: None,
            reversed: false,
        }),
    )?;
    print!("{}", printed(&response));
    Ok(())
}

/// `cctop mux attach [--create [--cwd DIR] ] NAME [-- ARGV…]`: become the
/// terminal client of a session, the way `rmux attach-session` does, and
/// return when it detaches or ends.
///
/// `--create` is `new-session -A`: the agent is started when the session is
/// not there yet, and attached to as it is otherwise.
fn attach(args: &[String]) -> Result<(), String> {
    let mut create = false;
    let mut follow = false;
    let mut cwd = None;
    let mut rest = args;
    loop {
        match rest {
            [flag, tail @ ..] if flag == "--create" => {
                create = true;
                rest = tail;
            }
            [flag, tail @ ..] if flag == "--follow" => {
                follow = true;
                rest = tail;
            }
            [flag, dir, tail @ ..] if flag == "--cwd" => {
                cwd = Some(PathBuf::from(dir));
                rest = tail;
            }
            _ => break,
        }
    }
    let (name, argv) = match rest {
        [name] => (name, &[][..]),
        [name, dash, argv @ ..] if dash == "--" => (name, argv),
        _ => {
            return Err(
                "usage: cctop mux attach [--follow] [--create [--cwd DIR]] NAME [-- ARGV…]".into(),
            );
        }
    };
    if create && !has_session(name) {
        // The fallback for a tab whose `prepare` failed, so the same additions
        // as `rmux::start_detached` makes: without them this agent alone came
        // up without cctop's MCP server and Claude's fullscreen interface.
        let env = crate::rmux::launch_env(argv);
        new_session(
            split_daemon(name).0,
            cwd.as_deref(),
            env,
            &crate::rmux::launch_argv(argv),
        )?;
    }
    let (mut connection, target) = connect_to(name).ok_or("cctop's rmux daemon is not running")?;
    take_menus_off(&mut connection);
    let geometry = connection
        .supports_capability(rmux_proto::CAPABILITY_ATTACH_RESIZE_GEOMETRY)
        .map_err(|e| e.to_string())?;
    let render = connection
        .supports_capability(rmux_proto::CAPABILITY_ATTACH_RENDER)
        .map_err(|e| e.to_string())?;
    let request = rmux_proto::AttachSessionExt2Request {
        target: Some(target),
        target_spec: None,
        detach_other_clients: false,
        kill_other_clients: false,
        read_only: false,
        skip_environment_update: false,
        flags: None,
        working_directory: None,
        client_terminal: rmux_proto::ClientTerminalContext {
            terminal_features: Vec::new(),
            utf8: utf8_locale(),
        },
        client_size: None,
    };
    let transition = match render {
        true => connection.begin_attach_with_capabilities(
            rmux_proto::AttachSessionExt3Request::from_ext2(
                request,
                vec![rmux_proto::CAPABILITY_ATTACH_RENDER.to_string()],
            ),
        ),
        false => connection.begin_attach_with_target_spec(request),
    }
    .map_err(|e| e.to_string())?;
    match transition {
        rmux_client::AttachTransition::Upgraded(upgrade) => {
            let (stream, initial) = upgrade.into_parts();
            // Drawn through a letterbox for whenever another client holds the
            // window, and with `--follow` taking it back on input: see
            // `letterbox`.
            crate::letterbox::around(name, follow, || match geometry {
                true => rmux_client::attach_terminal_with_initial_bytes_and_resize_geometry(
                    stream, initial,
                ),
                false => rmux_client::attach_terminal_with_initial_bytes(stream, initial),
            })
            .map_err(|e| e.to_string())
        }
        rmux_client::AttachTransition::Rejected(Response::Error(error)) => {
            Err(error.error.to_string())
        }
        rmux_client::AttachTransition::Rejected(other) => {
            Err(format!("the daemon refused to attach: {}", printed(&other)))
        }
    }
}

/// Whether the locale says UTF-8, which is what `rmux` reports for its client
/// too: the first of `LC_ALL`, `LC_CTYPE`, `LANG` that is set decides.
fn utf8_locale() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|var| std::env::var(var).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| {
            let v = v.to_ascii_lowercase();
            v.contains("utf-8") || v.contains("utf8")
        })
}

/// Whether this process is a test harness rather than cctop: cargo puts those
/// in `target/<profile>/deps/`, and the `cctop` binary a test runs one level up.
///
/// Every agent now lives in this daemon, so a test that opens a tab without a
/// [`TestDaemon`] would otherwise run `/proc/self/exe mux daemon` — the harness,
/// reading `mux` as a filter and running every test that matches, in a loop.
#[cfg(any(test, feature = "test-support"))]
fn in_test_harness() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.file_name()? == "deps"))
        .unwrap_or(false)
}

/// What `cctop doctor` says about the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// The rmux version the running daemon was built from.
    pub version: String,
    /// How many sessions it holds — cctop's agents, all of them.
    pub sessions: usize,
}

/// The running daemon's own account of itself, or `None` when none answers on
/// [`socket`]. Never starts one: a doctor that started a daemon to report on
/// it would be reporting on itself.
pub fn status() -> Option<Status> {
    let mut connection = connect()?;
    match connection.daemon_status().ok()? {
        Response::DaemonStatus(status) => Some(Status {
            version: status.rmux_version,
            sessions: status.session_count,
        }),
        _ => None,
    }
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// The socket of this thread's [`TestDaemon`], while one is held.
    static TEST_SOCKET: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    /// What [`others`] finds on this thread.
    #[cfg(test)]
    static TEST_OTHER: std::cell::RefCell<Option<Daemon>> = const { std::cell::RefCell::new(None) };
}

/// A daemon of a test's own: a private runtime directory, and cctop's daemon
/// running in this process on a socket inside it, which is the one [`socket`]
/// names on this thread while the guard is held.
///
/// In this process rather than as `cctop mux daemon`, because a test binary is
/// not cctop: `/proc/self/exe mux daemon` there would be the test harness
/// reading `mux` as a filter. The daemon is the same code either way
/// ([`serve`]), and it is started again on demand if it exited when its last
/// session ended, as the real one would be.
///
/// On drop it ends the sessions this test made, then the daemon, through its
/// own socket and no other.
#[cfg(any(test, feature = "test-support"))]
pub struct TestDaemon {
    socket: PathBuf,
    _runtime: crate::config::RuntimeBase,
    previous: Option<PathBuf>,
}

#[cfg(any(test, feature = "test-support"))]
impl TestDaemon {
    /// A fresh daemon for the test calling it. `name` is only a label for the
    /// directory, and must be unique to the test.
    pub fn new(name: &str) -> TestDaemon {
        let runtime = crate::config::claim_test_runtime_base(name);
        // Short and private: `sun_path` holds 107 bytes, and the shared
        // runtime root under a long `$TMPDIR` can be most of that already.
        let dir = std::env::temp_dir().join(format!("cm{}-{:x}", std::process::id(), {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            name.hash(&mut h);
            h.finish() as u32
        }));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a socket directory for this test");
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let socket = dir.join("s");
        let previous = TEST_SOCKET.with(|s| s.replace(Some(socket.clone())));
        TestDaemon {
            socket,
            _runtime: runtime,
            previous,
        }
    }

    /// The socket this test's daemon listens on.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Start the in-process daemon on `socket` unless it is answering.
    fn ensure(socket: &Path) -> Result<(), String> {
        if matches!(
            rmux_client::connect_or_absent(socket),
            Ok(rmux_client::ConnectResult::Connected(_))
        ) {
            return Ok(());
        }
        let _ = std::fs::remove_file(socket);
        let owned = socket.to_path_buf();
        std::thread::spawn(move || {
            if let Err(error) = serve(&owned) {
                eprintln!("test daemon on {}: {error}", owned.display());
            }
        });
        let deadline = std::time::Instant::now() + DEADLINE;
        while std::time::Instant::now() < deadline {
            if let Ok(rmux_client::ConnectResult::Connected(mut connection)) =
                rmux_client::connect_or_absent(socket)
                && matches!(
                    connection.daemon_status(),
                    Ok(Response::DaemonStatus(status)) if !status.config_loading
                )
            {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!(
            "the test daemon on {} never answered",
            socket.display()
        ))
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for TestDaemon {
    fn drop(&mut self) {
        // Every session on this socket is this test's: the daemon is.
        if let Ok(rmux_client::ConnectResult::Connected(mut connection)) =
            rmux_client::connect_or_absent(&self.socket)
        {
            let _ = connection.kill_server();
        }
        TEST_SOCKET.with(|s| *s.borrow_mut() = self.previous.take());
        if let Some(dir) = self.socket.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A socket that accepts connections and never answers them, for a test of
/// what a caller does when the daemon does not reply.
///
/// The rmux client's own bounds are five seconds to connect and fifteen to
/// read, so a caller that waits for the daemon waits twenty seconds. This is
/// the socket that makes that visible.
#[cfg(any(test, feature = "test-support"))]
pub struct SilentDaemon {
    socket: PathBuf,
    _runtime: crate::config::RuntimeBase,
    previous: Option<PathBuf>,
}

#[cfg(any(test, feature = "test-support"))]
impl SilentDaemon {
    /// A silent socket for the test calling it. `name` is only a label for
    /// the directory, and must be unique to the test.
    pub fn new(name: &str) -> SilentDaemon {
        let runtime = crate::config::claim_test_runtime_base(name);
        let dir = std::env::temp_dir().join(format!("cs{}-{:x}", std::process::id(), {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            name.hash(&mut h);
            h.finish() as u32
        }));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a socket directory for this test");
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let socket = dir.join("s");
        let listener =
            std::os::unix::net::UnixListener::bind(&socket).expect("a socket to listen on");
        std::thread::spawn(move || {
            // Every connection is accepted and held, and none is answered:
            // a caller waits for its own timeout, which is the point.
            let mut held = Vec::new();
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                held.push(stream);
            }
        });
        let previous = TEST_SOCKET.with(|s| s.replace(Some(socket.clone())));
        SilentDaemon {
            socket,
            _runtime: runtime,
            previous,
        }
    }

    /// The socket this test's daemon listens on.
    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for SilentDaemon {
    fn drop(&mut self) {
        // No shutting down: there is no daemon to shut down, and asking one
        // would wait for the very timeout this test is about.
        TEST_SOCKET.with(|s| *s.borrow_mut() = self.previous.take());
        if let Some(dir) = self.socket.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_lives_under_ctops_runtime_dir_whatever_rmux_variables_say() {
        let _runtime = crate::config::claim_test_runtime_base("mux-socket-path");
        // Not set on the process, which other tests share: these are what the
        // user's rmux would read, and the resolver takes none of them as input,
        // so the assertion is that the path is a function of the runtime dir
        // alone.
        let path = socket().expect("a socket path");
        assert_eq!(
            path,
            crate::config::runtime_base()
                .join("cctop/mux")
                .join(format!("w{}", rmux_proto::RMUX_WIRE_VERSION))
                .join("default")
        );
    }

    #[test]
    fn a_socket_path_too_long_to_bind_says_so() {
        let long = PathBuf::from("/").join("x".repeat(200));
        let error = checked(long).expect_err("too long");
        assert!(error.contains("XDG_RUNTIME_DIR"), "{error}");
    }

    #[test]
    fn the_daemon_inherits_no_other_multiplexers_address() {
        for var in [
            "TMUX",
            "RMUX",
            "RMUX_TMPDIR",
            "TMUX_TMPDIR",
            "RMUX_SDK_ENDPOINT",
        ] {
            assert!(foreign(std::ffi::OsStr::new(var)), "{var}");
        }
        assert!(!foreign(std::ffi::OsStr::new("PATH")));
    }

    #[test]
    fn a_pane_attaches_through_this_binary() {
        let cctop = || "/usr/bin/cctop".to_string();
        let argv = attach_argv_of(cctop(), "cctop-a", Some((&["claude".to_string()], None)));
        assert_eq!(
            argv,
            [
                "/usr/bin/cctop",
                "mux",
                "attach",
                "--create",
                "cctop-a",
                "--",
                "claude"
            ]
        );
        let argv = attach_argv_of(cctop(), "cctop-a", None);
        assert_eq!(argv, ["/usr/bin/cctop", "mux", "attach", "cctop-a"]);
        // A directory that is not there is left off rather than failing the
        // spawn, matching what the pty path does with a stale cwd.
        let gone = attach_argv_of(
            cctop(),
            "cctop-a",
            Some((
                &["claude".to_string()],
                Some(Path::new("/nonexistent/gone")),
            )),
        );
        assert!(!gone.contains(&"--cwd".to_string()));
    }

    /// A test binary is not cctop, and running it as `cctop mux` would run its
    /// own tests in a pane: the guard is what keeps a test that opens a tab
    /// without a daemon of its own from doing that.
    /// While the binary is where it was started from, a command line names
    /// it by that path, as `ps` shows it; once it is not, by
    /// `/proc/self/exe`, which is still this binary to whatever forks from it.
    #[test]
    fn own_exe_is_the_path_while_the_file_is_there() {
        let exe = std::env::current_exe().expect("exe");
        assert_eq!(own_exe(), exe);
    }

    #[test]
    fn a_test_binary_never_runs_itself_as_the_daemon() {
        assert!(in_test_harness());
        assert!(!Path::new(&attach_argv("cctop-a", None)[0]).exists());
        let _runtime = crate::config::claim_test_runtime_base("mux-harness-guard");
        assert!(start().is_err());
    }

    #[test]
    fn a_session_made_on_the_private_daemon_is_listed_and_ended_there() {
        let daemon = TestDaemon::new("mux-roundtrip");
        new_session("cctop-t", None, Vec::new(), &["sleep".into(), "30".into()])
            .expect("session made");
        assert!(daemon.socket().exists());
        assert!(has_session("cctop-t"));
        // What `cctop doctor` reports: the daemon's own count, not a listing.
        assert_eq!(status().map(|s| s.sessions), Some(1));
        let listing = list_all_panes("#{session_name}\t#{pane_pid}").expect("listing");
        assert!(
            listing.lines().any(|l| l.starts_with("cctop-t\t")),
            "{listing}"
        );
        set_session_option("cctop-t", "@cctop_label", "hello").expect("option set");
        let label = list_panes("cctop-t", "#{@cctop_label}").expect("panes");
        assert_eq!(label.trim(), "hello");
        let size = display("cctop-t", "#{window_width} #{window_height}").expect("size");
        assert_eq!(size.split_whitespace().count(), 2, "{size}");
        kill_session("cctop-t").expect("killed");
        assert!(!has_session("cctop-t"));
    }

    /// Both daemons hold a `cctop-twin`. Once ours has ended, the name must not
    /// come to mean the other's: a second kill would end somebody's agent.
    #[test]
    fn a_name_of_ours_never_becomes_the_other_daemons() {
        let sleeper = ["sleep".to_string(), "30".to_string()];
        let theirs = TestDaemon::new("mux-twin-theirs");
        new_session("cctop-twin", None, Vec::new(), &sleeper).expect("theirs made");
        new_session("cctop-lone", None, Vec::new(), &sleeper).expect("lone made");
        OURS.lock().unwrap().remove("cctop-lone");
        let other = Daemon {
            pid: 4242,
            socket: theirs.socket().to_path_buf(),
        };
        let _ours = TestDaemon::new("mux-twin-ours");
        new_session("cctop-twin", None, Vec::new(), &sleeper).expect("ours made");
        TEST_OTHER.with(|o| *o.borrow_mut() = Some(other));

        let names = || list_all_panes("#{session_name}").unwrap_or_default();
        assert_eq!(names(), "cctop-twin\ncctop-lone\ncctop-twin@4242\n");
        assert!(pane_target("cctop-twin@4242:0.0").is_some());
        kill_session("cctop-twin").expect("ours killed");
        assert!(!has_session("cctop-twin"));
        assert!(kill_session("cctop-twin").is_err());
        assert!(has_session_at(theirs.socket(), "cctop-twin"));
        // A name only the other has is found there by itself.
        assert!(has_session("cctop-lone"));
        TEST_OTHER.with(|o| *o.borrow_mut() = None);
    }

    /// Neither a key nor a click waits for daemons that do not answer, and a
    /// name our own could not be asked about is not taken for the other's.
    #[test]
    fn a_name_is_looked_for_within_the_draw_loops_deadline() {
        let sleeper = ["sleep".to_string(), "30".to_string()];
        let theirs = TestDaemon::new("mux-slow-theirs");
        new_session("cctop-slow", None, Vec::new(), &sleeper).expect("theirs made");
        OURS.lock().unwrap().remove("cctop-slow");
        let other = Daemon {
            pid: 4242,
            socket: theirs.socket().to_path_buf(),
        };
        let ours = SilentDaemon::new("mux-slow-ours");
        TEST_OTHER.with(|o| *o.borrow_mut() = Some(other));
        let started = std::time::Instant::now();
        let page_up = crossterm::event::KeyCode::PageUp;
        assert!(!crate::rmux::scroll_key("cctop-slow", page_up));
        assert!(!crate::rmux::mouse_wanted("cctop-slow"));
        let took = started.elapsed();
        let routed = route("cctop-slow").map(|(socket, _)| socket);
        TEST_OTHER.with(|o| *o.borrow_mut() = None);
        assert!(took < Duration::from_millis(1500), "waited {took:?}");
        assert_eq!(routed.as_deref(), Ok(ours.socket()));
    }

    #[test]
    fn a_launch_moves_only_from_a_daemon_gone_to_one_with_no_name_of_ours() {
        let sleeper = ["sleep".to_string(), "30".to_string()];
        let theirs = TestDaemon::new("mux-successor");
        new_session("cctop-moved", None, Vec::new(), &sleeper).expect("theirs made");
        let other = Daemon {
            pid: 4242,
            socket: theirs.socket().to_path_buf(),
        };
        let gone = Path::new("/nonexistent/s");
        assert_eq!(successor(gone, vec![other.clone()]), None, "a name of ours");
        OURS.lock().unwrap().remove("cctop-moved");
        assert_eq!(successor(theirs.socket(), vec![other.clone()]), None);
        assert_eq!(successor(gone, vec![other.clone()]), Some(other));
    }

    /// After `--update` a running cctop's path reads `… (deleted)`; what
    /// another process should run is the cctop now at that path, and nothing
    /// when there is none.
    #[test]
    fn the_installed_cctop_is_found_past_an_update() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("cctop");
        std::fs::write(&exe, "").unwrap();
        assert_eq!(installed_from(exe.clone()), Some(exe.clone()));
        let replaced = PathBuf::from(format!("{} (deleted)", exe.display()));
        assert_eq!(installed_from(replaced.clone()), Some(exe.clone()));
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(installed_from(replaced), None);
        assert_eq!(installed_from(exe), None);
    }

    /// A terminal rmux never asked for extended keys sends Shift+Enter as the
    /// Enter that submits, so every session must be made on a daemon that asks
    /// — including one an older cctop started, whose config said nothing.
    #[test]
    fn every_session_is_made_on_a_daemon_that_asks_for_extended_keys() {
        let _daemon = TestDaemon::new("mux-extended-keys");
        let sleeper = || vec!["sleep".to_string(), "30".to_string()];
        let asks = || display("cctop-k", "#{extended-keys}").map(|s| s.trim().to_string());
        new_session("cctop-k", None, Vec::new(), &sleeper()).expect("session made");
        assert_eq!(asks().as_deref(), Some(EXTENDED_KEYS));

        // What a daemon started before the option was cctop's holds.
        let socket = socket().unwrap();
        set_option(
            &socket,
            OptionScopeSelector::ServerGlobal,
            "extended-keys",
            "off",
        )
        .expect("option set");
        assert_eq!(asks().as_deref(), Some("off"));
        new_session("cctop-l", None, Vec::new(), &sleeper()).expect("session made");
        assert_eq!(
            asks().as_deref(),
            Some(EXTENDED_KEYS),
            "a newer cctop left an older daemon not asking"
        );
        kill_session("cctop-k").expect("killed");
        kill_session("cctop-l").expect("killed");
    }

    /// No right-click opens a menu: not on a new daemon, and not on one an
    /// older cctop started with tmux's menus bound, once anything attaches.
    #[test]
    fn a_right_click_never_opens_rmuxs_menu() {
        let _daemon = TestDaemon::new("mux-menus");
        new_session("cctop-m", None, Vec::new(), &["sleep".into(), "30".into()])
            .expect("session made");
        let root = || {
            let request = Request::ListKeys(Box::new(rmux_proto::ListKeysRequest {
                table_name: Some("root".into()),
                first_only: false,
                notes: false,
                include_unnoted: false,
                reversed: false,
                format: None,
                sort_order: None,
                prefix: None,
                key: None,
            }));
            printed(&ask(request).expect("keys listed"))
        };
        let keys = root();
        assert!(!keys.contains("display-menu"), "{keys}");
        assert!(
            keys.contains("send-keys -M"),
            "the pass-through went too: {keys}"
        );

        // An older daemon, menus and all.
        let older = Request::SourceFile(Box::new(rmux_proto::SourceFileRequest {
            paths: vec!["-".into()],
            quiet: false,
            parse_only: false,
            verbose: false,
            expand_paths: false,
            target: None,
            caller_cwd: None,
            stdin: Some(
                "bind-key -n MouseDown3Status display-menu -T x Kill X { kill-window }\n".into(),
            ),
        }));
        ask(older).expect("menu bound");
        assert!(root().contains("display-menu"));
        take_menus_off(&mut connect().expect("connected"));
        let keys = root();
        assert!(!keys.contains("display-menu"), "{keys}");
        kill_session("cctop-m").expect("killed");
    }
}
