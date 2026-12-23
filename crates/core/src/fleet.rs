//! Sessions from other machines, read over ssh.
//!
//! cctop is otherwise a monitor of one computer, which is the wrong shape for
//! the way people actually run agents: a laptop in front of them and a devbox
//! doing the heavy work, each with its own idea of what today cost. `--host`
//! merges the second into the first.
//!
//! The mechanism is deliberately the dullest one available. A thread per host
//! runs `ssh <host> cctop --json` on a timer and parses what comes back — no
//! daemon, no port, no protocol of cctop's own, and nothing to install on the
//! far side beyond the cctop that is already there. ssh has the authentication
//! and the transport, and `--json` is the wire format whether or not anyone
//! reads it over a wire.
//!
//! Remote rows carry [`Remote`], which is the single test every action guards
//! on. A signal, a deleted transcript, a pty, a git directory: all of those are
//! about *this* filesystem, and would quietly do the wrong thing to whatever
//! happens to live at the same path here.
//!
//! ponytail: an ssh host is read-only, and one direction. Attaching to or
//! typing into its agents needs a cctop on the far side that is listening —
//! which is what a sibling on the same Cloudflare account is ([`crate::peer`]):
//! its rows arrive the same way, as [`Remote`], and the web page reaches its
//! terminal and its actions through the hub's relay. An ssh host has no such
//! listener, and the reading is the half with no failure mode worse than a
//! stale row.

use crate::pricing::Provider;
use crate::session::{ActivityState, ContextUsage, Remote, Session, Surface};
use crate::ssh_master::ssh_dest;
use crate::util;
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

/// How long between polls of one host.
///
/// Much slower than the local refresh, and for a different reason than cost: an
/// ssh round trip spawns a process on both ends, and a dashboard that did that
/// every two seconds would be a noticeable load on a machine whose whole job is
/// to be doing something else. Fifteen seconds is inside the window in which
/// anyone looks up from one machine to check on another.
pub const POLL: Duration = Duration::from_secs(15);

/// How long ssh waits to reach the host, and how long a connection may go quiet
/// before it is torn down.
///
/// Both are needed and they cover different failures: `ConnectTimeout` is a
/// host that will not answer, and the keepalives are a connection that answered
/// and then went away — a laptop closed mid-poll, a VPN dropped. Without the
/// second, that thread waits on a socket the kernel will not give up on for
/// hours, and the host's rows never update again.
///
/// ponytail: neither bounds a remote cctop that *is* answering but is slow —
/// a first run over a corpus of thousands of transcripts can take a while, and
/// killing it would mean that machine never produced a first snapshot at all.
/// That is the poll's reasoning only: a browser's request is bounded, by
/// [`Host::run_within`].
const CONNECT_TIMEOUT_SECS: u64 = 10;
const ALIVE_INTERVAL_SECS: u64 = 5;
const ALIVE_RETRIES: u64 = 2;

/// A machine to read, and the command that reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// The ssh target as the user spelled it: `box`, `flo@box`, `box.local`.
    pub target: String,
    /// How cctop is invoked there.
    ///
    /// Configurable because the default is wrong more often than it looks. An
    /// `ssh host cctop` runs a *non-interactive* shell, which on most setups
    /// skips the rc file that put `~/.local/bin` or a version manager's shim on
    /// `PATH` — so a cctop that works when you ssh in by hand is not found by
    /// this. An absolute path is the fix, and naming it beats guessing at a
    /// login shell that may not be bash.
    pub command: String,
}

/// What a poll produced.
#[derive(Debug, Clone)]
pub enum Snapshot {
    Rows(Vec<Session>),
    /// The host could not be read. Kept and shown rather than logged: a machine
    /// silently missing from the table is worse than no machine at all, because
    /// the totals still look complete.
    Failed(String),
}

impl Host {
    /// Parse `[user@]host[:command]`.
    ///
    /// The separator is the last colon, so an IPv6 address has to be bracketed
    /// — `[::1]`, `me@[::1]:/opt/cctop`. The target keeps the brackets, since a
    /// sandbox still has a path to tell it apart from; ssh itself gets it
    /// without them: see [`ssh_dest`]. A spec with no colon takes the default
    /// command, which is the overwhelmingly common case.
    pub fn parse(spec: &str) -> Option<Host> {
        let spec = spec.trim();
        if spec.is_empty() {
            return None;
        }
        if let Some((target, command)) = bracketed(spec) {
            return Some(Host { target, command });
        }
        match spec.rsplit_once(':') {
            Some((target, command)) if !target.is_empty() && !command.is_empty() => Some(Host {
                target: target.to_string(),
                command: command.to_string(),
            }),
            _ => Some(Host {
                target: spec.to_string(),
                command: "cctop".to_string(),
            }),
        }
    }

    /// Every host named on the command line and in `$CCTOP_HOSTS`, in that
    /// order, with duplicates dropped so naming one in both is not an error.
    pub fn collect(flags: &[String]) -> Vec<Host> {
        let env = std::env::var("CCTOP_HOSTS").unwrap_or_default();
        let mut out: Vec<Host> = Vec::new();
        for spec in flags.iter().map(String::as_str).chain(env.split(',')) {
            if let Some(host) = Host::parse(spec)
                && !out.iter().any(|h| h.target == host.target)
            {
                out.push(host);
            }
        }
        out
    }

    /// Whether this is the sibling the Cloudflare account calls `machine`: read
    /// both ways, every session of it is listed and billed twice. The ssh host
    /// wins, as it does in [`crate::reach`].
    ///
    /// ponytail: by name, less the `user@`. An ssh_config alias or an address
    /// is a name of its own and is not recognised; telling those apart takes
    /// the far cctop saying which machine it is.
    pub fn is_sibling(&self, machine: &str) -> bool {
        let name = self
            .target
            .rsplit_once('@')
            .map_or(&*self.target, |(_, n)| n);
        name.eq_ignore_ascii_case(machine)
    }

    /// Read this host once.
    pub fn poll(&self) -> Snapshot {
        match self.run(&["--json"]) {
            Ok(json) => match parse(&self.target, &json) {
                Ok(rows) => Snapshot::Rows(rows),
                Err(why) => Snapshot::Failed(shell_noise(&json).unwrap_or(why)),
            },
            Err(why) => Snapshot::Failed(why),
        }
    }

    /// The ssh invocation that runs this host's cctop with `args`.
    ///
    /// Split out of [`Host::run`] so what is run and what a confirmation shows
    /// are one list and cannot drift apart.
    pub fn ssh_argv(&self, args: &[&str]) -> Vec<String> {
        // `BatchMode` is the important one: without it a host whose key needs a
        // passphrase, or one that is not in `known_hosts`, blocks on a prompt
        // that has nowhere to appear — the poll thread would hang forever
        // behind a question nobody can see.
        //
        // `-T` for the same reason from the other end: an ssh_config with
        // `RequestTTY force` would hand the far cctop a terminal, and a cctop
        // that sees one may ask a question (`--update` offers sudo) that nobody
        // here can answer. With no pty, and `output()` giving ssh a closed
        // stdin, every question the far side has is answered "no".
        let mut argv: Vec<String> = [
            "ssh",
            "-T",
            // The table is megabytes of JSON a poll, and compresses sevenfold.
            "-C",
            "-o",
            "BatchMode=yes",
            "-o",
            &format!("ConnectTimeout={CONNECT_TIMEOUT_SECS}"),
            "-o",
            &format!("ServerAliveInterval={ALIVE_INTERVAL_SECS}"),
            "-o",
            &format!("ServerAliveCountMax={ALIVE_RETRIES}"),
            &ssh_dest(&self.target),
            "--",
            &self.command,
        ]
        .iter()
        .map(|a| a.to_string())
        .collect();
        argv.extend(args.iter().map(|a| a.to_string()));
        argv
    }

    /// The command a confirmation shows for running `args` on this host.
    ///
    /// The transport options are left out: they are the same on every call,
    /// they would not fit a dialog, and none of them changes what happens on
    /// the far side. What is shown is what the user would type to do it by
    /// hand.
    pub fn shown_command(&self, args: &[&str]) -> String {
        let dest = ssh_dest(&self.target);
        let mut words = vec!["ssh", &dest, "--", self.command.as_str()];
        words.extend(args);
        words.join(" ")
    }

    /// Ask the far side which cctop it is.
    ///
    /// A separate `--version` round trip rather than a field in `--json`,
    /// because the remote that matters is the one that is *behind*: every
    /// cctop ever released answers `--version`, and none of the old ones would
    /// know to put a version in its snapshot. The bare array `--json` prints
    /// has nowhere to put one either without breaking every older local cctop
    /// that reads a newer remote. One extra ssh per connection is the price.
    pub fn probe(&self) -> Probe {
        probe_from(self.run(&["--version"]))
    }

    /// Run `cctop --update` over there.
    ///
    /// Only ever on a user's explicit yes (see the TUI's confirmation). It is
    /// non-interactive by construction rather than by flag: `--update` asks
    /// only when its stdin and stderr are terminals, and [`Host::run`] gives it
    /// neither — so its sudo offer and its cargo offer both fall through to the
    /// error that says what to do instead, which [`update_outcome`] reads.
    pub fn update(&self) -> Result<String, UpdateFailure> {
        update_outcome(self, self.run(&["--update"]))
    }

    /// The command to run by hand when the far binary is root's to replace.
    ///
    /// `-t` because sudo will want a password and needs a terminal to ask on;
    /// this is for a person at a shell, which is exactly what cctop is not.
    pub fn sudo_update_command(&self) -> String {
        format!(
            "ssh -t {} sudo {} --update",
            ssh_dest(&self.target),
            self.command
        )
    }

    /// Run this host's cctop with `args`, returning its stdout.
    ///
    /// `--json` is the poll; `--report`, `--chat` and `--access` are how a
    /// serve or the TUI reads a remote row's transcript on the machine that
    /// has it. Both are the same `ssh target -- command …` with the same
    /// options — the flag differs, the transport does not.
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = self
            .ssh(args)
            .output()
            .map_err(|e| format!("could not run ssh: {e}"))?;
        self.answer(out)
    }

    /// [`Host::run`], given up on after `timeout` — for an answer somebody is
    /// waiting on. A server's request holds one of its few connections until
    /// this returns, and a far cctop that hangs behind a live ssh would hold
    /// it for good.
    pub fn run_within(&self, args: &[&str], timeout: Duration) -> Result<String, String> {
        self.answer(crate::ssh_master::output_within(self.ssh(args), timeout)?)
    }

    fn ssh(&self, args: &[&str]) -> Command {
        let argv = self.ssh_argv(args);
        let mut ssh = Command::new(&argv[0]);
        ssh.args(&argv[1..]);
        ssh
    }

    /// What a finished run says: its stdout, or why there is none.
    fn answer(&self, out: std::process::Output) -> Result<String, String> {
        if !out.status.success() {
            // ssh's own diagnostics are on stderr and are almost always the
            // actual answer ("Permission denied", "command not found"), so they
            // are passed through rather than replaced with a status code.
            let why = String::from_utf8_lossy(&out.stderr);
            let why = why.lines().next_back().unwrap_or("").trim();
            return Err(match why.is_empty() {
                true => format!("{} exited {}", self.command, out.status),
                false => why.to_string(),
            });
        }
        String::from_utf8(out.stdout).map_err(|_| "output was not UTF-8".to_string())
    }

    /// [`Host::run`], with `feed` writing the far command's stdin.
    ///
    /// For what does not fit on a command line: ssh joins its arguments into
    /// one line for the far shell, so a path with a space in it would arrive
    /// as two words, and a moved session's files are no argument at all.
    /// `feed` runs on a thread of its own while the answer is read, so a far
    /// side that answers before it has read everything cannot deadlock it.
    pub fn run_input(
        &self,
        args: &[&str],
        feed: impl FnOnce(&mut std::process::ChildStdin) -> std::io::Result<()> + Send,
    ) -> Result<String, String> {
        use std::process::Stdio;
        let argv = self.ssh_argv(args);
        let mut child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not run ssh: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("ssh has no stdin")?;
        let (fed, out) = std::thread::scope(|scope| {
            let writer = scope.spawn(move || {
                let fed = feed(&mut stdin);
                drop(stdin);
                fed
            });
            let out = child.wait_with_output();
            (writer.join(), out)
        });
        let out = out.map_err(|e| format!("ssh: {e}"))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            let why = why.lines().next_back().unwrap_or("").trim();
            return Err(match why.is_empty() {
                true => format!("{} exited {}", self.command, out.status),
                false => why.to_string(),
            });
        }
        // A broken pipe after a complete answer is the far side refusing
        // early, which the answer itself says; anything else is the reason.
        if let Ok(Err(e)) = fed
            && e.kind() != std::io::ErrorKind::BrokenPipe
        {
            return Err(format!("sending: {e}"));
        }
        String::from_utf8(out.stdout).map_err(|_| "output was not UTF-8".to_string())
    }
}

/// `[user@][address][:command]` with the address in brackets, as a target that
/// keeps them and a command. `None` for any other spec.
fn bracketed(spec: &str) -> Option<(String, String)> {
    let at = match spec.starts_with('[') {
        true => 0,
        false => spec.find('@')? + 1,
    };
    let (address, rest) = spec[at..].strip_prefix('[')?.split_once(']')?;
    if address.is_empty() {
        return None;
    }
    let command = match rest {
        "" | ":" => "cctop",
        _ => rest.strip_prefix(':')?,
    };
    Some((format!("{}[{address}]", &spec[..at]), command.to_string()))
}

/// The reason `--json` could not be read when it is the login shell's: an rc
/// file that prints even with no terminal puts its line before cctop's answer.
///
/// Said rather than worked around, because everything else read from that host
/// comes through the same shell and would be broken the same way.
fn shell_noise(out: &str) -> Option<String> {
    let first = out.lines().find(|l| !l.trim().is_empty())?;
    if first.starts_with('[') || !out.lines().any(|l| l.starts_with('[')) {
        return None;
    }
    // Quoted with its control characters escaped: a banner is often coloured.
    Some(format!(
        "its login shell printed {:?} before cctop's answer — an rc file there should print \
         only in an interactive shell",
        util::truncate(first.trim(), 40)
    ))
}

/// What the far side's `cctop --version` came back as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// It answered, with this version.
    Version(String),
    /// There is no cctop where the command points. Distinct from a host that
    /// cannot be reached: this one can, and the fix is on it.
    Missing,
    /// It answered with something that is not a version, or not at all. Said
    /// nothing about rather than guessed at — see [`skew`].
    Unreadable(String),
}

/// How a remote's cctop stands against this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skew {
    /// The far side is behind, at this version: offer to update it.
    Older(String),
    /// The far side is ahead, at this version: it is *this* cctop that wants
    /// `--update`.
    Newer(String),
    /// Nothing to run there at all.
    Missing,
}

/// Compare a probe with the running version. `None` for a match, and for an
/// answer that could not be read — a marker on a guess would be a claim.
pub fn skew(probe: &Probe, local: &str) -> Option<Skew> {
    match probe {
        Probe::Missing => Some(Skew::Missing),
        Probe::Unreadable(_) => None,
        Probe::Version(v) if crate::update::is_newer(local, v) => Some(Skew::Older(v.clone())),
        Probe::Version(v) if crate::update::is_newer(v, local) => Some(Skew::Newer(v.clone())),
        Probe::Version(_) => None,
    }
}

/// How every failure to start ssh on this machine begins.
pub const NO_SSH: &str = "could not run ssh";

/// Whether an ssh failure says the command is not there, rather than that
/// the machine is not.
///
/// Read off the remote shell's own words, which every shell spells nearly the
/// same: bash's `cctop: command not found`, zsh's `command not found: cctop`,
/// and `No such file or directory` for an absolute path that points nowhere.
/// Not when it is ssh itself that is not here, which reads the same.
pub fn is_missing(why: &str) -> bool {
    if why.starts_with(NO_SSH) {
        return false;
    }
    let lower = why.to_ascii_lowercase();
    lower.contains("command not found") || lower.contains("no such file or directory")
}

/// Classify what a `--version` round trip produced.
fn probe_from(result: Result<String, String>) -> Probe {
    match result {
        Ok(out) => match parse_version(&out) {
            Some(v) => Probe::Version(v),
            None => Probe::Unreadable(format!("unexpected --version output: {}", out.trim())),
        },
        Err(why) if is_missing(&why) => Probe::Missing,
        Err(why) => Probe::Unreadable(why),
    }
}

/// The version out of clap's `cctop 0.18.1`.
///
/// Only the first line, and only a last word that starts with a digit: a
/// wrapper script that prints a banner first is not taken for a release.
pub fn parse_version(out: &str) -> Option<String> {
    let line = out.lines().find(|l| !l.trim().is_empty())?;
    let word = line.split_whitespace().last()?.trim_start_matches('v');
    word.starts_with(|c: char| c.is_ascii_digit())
        .then(|| word.to_string())
}

/// Why a remote `--update` did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFailure {
    /// The binary sits where only root can write — the documented
    /// `/usr/local/bin` install. Carries the command to run by hand: cctop
    /// does not run sudo on another machine on anyone's behalf.
    NeedsRoot(String),
    /// Anything else, in the far side's own words.
    Other(String),
}

/// Classify what a `--update` round trip produced.
///
/// On success, the one line worth a toast — "Updated 0.17.4 -> 0.18.1." or
/// "Already on the newest version" — rather than the release notes after it.
///
/// A root-owned install is recognised by the far cctop's own wording ("is not
/// writable by this user") or by the OS error it would have hit replacing the
/// file. Not by a bare "Permission denied": that is also how ssh says a key
/// was refused, and telling someone to reach for sudo over an ssh key would
/// send them the wrong way.
fn update_outcome(host: &Host, result: Result<String, String>) -> Result<String, UpdateFailure> {
    match result {
        Ok(out) => {
            let mut lines = out.lines().map(str::trim).filter(|l| !l.is_empty());
            let said = lines
                .clone()
                .find(|l| l.starts_with("Updated ") || l.starts_with("Already on"))
                .or_else(|| lines.next_back())
                .unwrap_or("updated");
            Ok(said.to_string())
        }
        Err(why) if why.contains("not writable by this user") || why.contains("os error 13") => {
            Err(UpdateFailure::NeedsRoot(host.sudo_update_command()))
        }
        Err(why) => Err(UpdateFailure::Other(
            why.trim_start_matches("Error: ").to_string(),
        )),
    }
}

/// Good polls between two `--version` probes of one host: about five minutes.
const REPROBE: u32 = 20;

/// When a host's poll thread should ask the far side which cctop it is.
///
/// At the first snapshot, and again at the first one after the host stopped
/// answering — a machine that went away may well have come back upgraded. In
/// between only every [`REPROBE`] polls: asking every one would double the ssh
/// traffic to learn nothing, and never asking again left a host updated by
/// hand, or whose first probe failed, marked wrong for the whole run. A missing
/// binary is reported the first time it is seen, without a probe, since the
/// poll that failed has already said so.
#[derive(Debug, Default)]
pub struct Handshake {
    /// Good polls left before the next probe.
    settled: u32,
    told_missing: bool,
}

/// What [`Handshake::after`] wants done.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    Nothing,
    Probe,
    Missing,
}

impl Handshake {
    pub fn after(&mut self, snapshot: &Snapshot) -> Ask {
        match snapshot {
            Snapshot::Rows(_) => {
                self.told_missing = false;
                match self.settled {
                    0 => {
                        self.settled = REPROBE;
                        Ask::Probe
                    }
                    _ => {
                        self.settled -= 1;
                        Ask::Nothing
                    }
                }
            }
            Snapshot::Failed(why) => {
                self.settled = 0;
                match is_missing(why) && !std::mem::replace(&mut self.told_missing, true) {
                    true => Ask::Missing,
                    false => Ask::Nothing,
                }
            }
        }
    }
}

/// Leave one row for a session two machines reported.
///
/// It happens when one machine is reached under two names — an ssh alias and
/// its Cloudflare sibling — and when two hold the same transcript, as synced
/// homes do. Counted twice it doubles the totals, and a page that tells rows
/// apart by id shows one of them in both places.
///
/// A row from a machine that still answers is kept first: the rows of one that
/// does not are only its last good ones, and nothing can be read or done
/// through it. Then the running one, since the others are copies nothing
/// writes to. Then one that went on elsewhere after the copy here stopped, as a
/// moved session does: hidden, resuming the row left would continue the stale
/// copy. Then this machine's own, a sibling's over an ssh host's, because it
/// can be acted on, and the newest. `down` and `is_ssh` say which a host is.
///
/// Two rows of this machine's are never touched: the loader decided on those.
/// Nor is a [`process_only`](Session::process_only) row, whose id is a pid and
/// so names a different agent on every machine.
pub fn dedupe(rows: &mut Vec<Session>, down: impl Fn(&str) -> bool, is_ssh: impl Fn(&str) -> bool) {
    let mut here: HashMap<(Provider, &str), &str> = HashMap::new();
    for s in rows.iter().filter(|s| s.remote.is_none()) {
        let at = here.entry((s.provider, &s.session_id)).or_default();
        *at = (*at).max(&s.last_active);
    }
    let mut best: HashMap<(Provider, &str), &Session> = HashMap::new();
    let rank = |s: &Session| {
        let on = |test: &dyn Fn(&str) -> bool| s.remote.as_ref().is_some_and(|r| test(&r.host));
        let went_on = s.remote.is_some()
            && here
                .get(&(s.provider, s.session_id.as_str()))
                .is_some_and(|at| s.last_active.as_str() > *at);
        (
            !on(&down),
            s.is_running(),
            went_on,
            s.remote.is_none(),
            !on(&is_ssh),
        )
    };
    let host = |s: &Session| s.remote.as_ref().map(|r| r.host.clone());
    for s in rows.iter().filter(|s| !s.process_only()) {
        best.entry((s.provider, s.session_id.as_str()))
            .and_modify(|held| {
                // The host last, so equals do not swap places with the order
                // the machines happened to be read in.
                let newer = (rank(s), &s.last_active, host(held))
                    > (rank(held), &held.last_active, host(s));
                if newer {
                    *held = s;
                }
            })
            .or_insert(s);
    }
    let keep: Vec<bool> = rows
        .iter()
        .map(|s| {
            best.get(&(s.provider, s.session_id.as_str()))
                .is_none_or(|held| {
                    std::ptr::eq(*held, s) || (s.remote.is_none() && held.remote.is_none())
                })
        })
        .collect();
    let mut keep = keep.into_iter();
    rows.retain(|_| keep.next().unwrap_or(true));
}

/// Turn one host's `--json` output into rows.
///
/// Deliberately field-by-field off a `Value` rather than a derived
/// `Deserialize`: the far side is a *different build* of cctop, quite possibly
/// an older one, and a missing field has to cost that field rather than the
/// whole machine. Every read below has an answer for absent.
pub fn parse(host: &str, json: &str) -> Result<Vec<Session>, String> {
    let doc: Value = serde_json::from_str(json).map_err(|e| format!("unreadable output: {e}"))?;
    let list = doc
        .as_array()
        .ok_or("output was not the array --json produces")?;

    let mut rows: Vec<Session> = list.iter().filter_map(|v| row(host, v)).collect();
    let unknown = list
        .iter()
        .filter(|v| {
            let word = text(v, "provider");
            !word.is_empty() && Provider::parse(word).is_none()
        })
        .count();
    if let Ok(mut held) = UNKNOWN_HARNESS.lock() {
        held.insert(host.to_string(), unknown);
    }
    // The abbreviation has to be computed over this host's paths as a set —
    // that is what makes it an abbreviation — and separately from the local
    // ones, whose directory tree has nothing to do with this machine's.
    let labels: Vec<String> = rows.iter().map(|s| s.label_source.clone()).collect();
    for (s, short) in rows.iter_mut().zip(util::abbreviate_paths(&labels)) {
        s.abbrev_label = short;
    }
    Ok(rows)
}

/// How many rows each host's last answer carried from a harness this build
/// does not know — dropped by [`row`], and counted here so the drop is not
/// silent. Read by [`unknown_harness`].
static UNKNOWN_HARNESS: std::sync::Mutex<std::collections::BTreeMap<String, usize>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// How many sessions `host`'s last answer had from a harness this cctop does
/// not know, and so left out of the table.
///
/// A count rather than the rows: the rows cannot be shown honestly (see
/// [`row`]), but the number is what explains a machine that looks quieter
/// here than it is — and it is always the far side being newer, so the
/// version skew's line is where it is said.
pub fn unknown_harness(host: &str) -> usize {
    UNKNOWN_HARNESS
        .lock()
        .ok()
        .and_then(|held| held.get(host).copied())
        .unwrap_or(0)
}

fn row(host: &str, v: &Value) -> Option<Session> {
    // A provider this build has never heard of: the far side is newer. Dropping
    // the row loses one session; guessing would file it under a harness it is
    // not and put its cost in the wrong column. [`parse`] counts the drops.
    let provider = Provider::parse(text(v, "provider"))?;
    let id = text(v, "session_id");
    if id.is_empty() {
        return None;
    }

    let mut s = Session::new(provider, id.to_string());
    s.remote = Some(Remote {
        host: host.to_string(),
        branch: v.get("branch").and_then(Value::as_str).map(str::to_string),
        ..Default::default()
    });
    s.surface = match text(v, "surface") {
        "editor" => Surface::Editor,
        "desktop-code" => Surface::DesktopCode,
        "desktop-cowork" => Surface::DesktopCowork,
        _ => Surface::Cli,
    };
    // In UTC, whatever offset the far side wrote them in: its clock may be set
    // to another zone than this one, and these are sorted as strings beside
    // the local rows' UTC stamps.
    let utc = |key| {
        let raw = text(v, key);
        util::parse_ts(raw).map_or_else(|| raw.to_string(), |t| t.to_rfc3339())
    };
    s.started_at = utc("started_at");
    s.last_active = utc("last_active");
    s.label_source = text(v, "project").to_string();
    s.model = text(v, "model").to_string();
    s.harness = text(v, "harness").to_string();
    s.title = v
        .get("title")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    // Absent from an older cctop on the far side, and absent for every harness
    // but Claude Code, which read the same either way: no profile to name.
    s.profile = v
        .get("profile")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .map(str::to_string);
    s.permission = crate::hook::Permission::parse(text(v, "permission"));
    s.activity_state = match text(v, "state") {
        "waiting" => ActivityState::WaitingForInput,
        "asking" => ActivityState::Asking,
        "error" => ActivityState::ApiError,
        // "working", absent, and a word a newer far side added all land here.
        // Not because a new word is known to mean working, but because none
        // of the others is a safer guess: waiting says the turn is over and
        // nobody need look, asking and error claim the row wants a person —
        // and an idle-or-unknown variant would be one more state for every
        // view to draw. Working is also what a row is told by `running`,
        // which the far side sends separately and which this does not touch:
        // an ended session reads as ended whatever its state word said.
        _ => ActivityState::Working,
    };
    // What the question is, when a newer peer on the far side recorded one.
    s.asking_for = v
        .get("asking_for")
        .and_then(Value::as_str)
        .filter(|a| !a.is_empty())
        .map(str::to_string);
    s.asking_question = v.get("asking_question").and_then(Value::as_bool) == Some(true);
    s.archived = v.get("archived").and_then(Value::as_bool) == Some(true);

    // There is no local process, and nothing may go looking for one — but the
    // row still has to read as live and still has the far side's figures. The
    // liveness inference is the same door Cursor sessions already come through.
    s.inferred_running = v.get("running").and_then(Value::as_bool).unwrap_or(false);
    // Whether it is in a tab over there. Absent from an older peer and for
    // every row not in one, which read the same: nobody said it was.
    s.in_tab = v.get("in_tab").and_then(Value::as_bool) == Some(true);
    if let Some(p) = v.get("process") {
        s.process = Some(crate::proc::ProcInfo {
            pids: num(p, "pids") as usize,
            cpu: num(p, "cpu") as f32,
            memory: num(p, "memory") as u64,
            command: text(p, "command").to_string(),
            process_list: Vec::new(),
        });
    }

    let tokens = v.get("tokens");
    s.input_tokens = tokens.map(|t| num(t, "input") as u64).unwrap_or(0);
    s.output_tokens = tokens.map(|t| num(t, "output") as u64).unwrap_or(0);
    s.tokens_per_min = num(v, "tokens_per_min");

    if let Some(a) = v.get("activity") {
        s.tool_count = num(a, "tool_count") as u64;
        s.tool_errors = num(a, "tool_errors") as u64;
        s.compactions = num(a, "compactions") as u32;
    }

    if let Some(c) = v.get("cost") {
        s.cost_available = c.get("available").and_then(Value::as_bool).unwrap_or(true);
        // `total` is a formatted string and `included` says why it is absent, so
        // the two have to be read together: a missing total under a bundled plan
        // is `None` on purpose, while one that simply failed to parse is zero.
        let included = c.get("included").and_then(Value::as_bool).unwrap_or(false);
        s.total_cost = match included {
            true => None,
            false => Some(
                c.get("total")
                    .and_then(Value::as_str)
                    .and_then(|t| t.trim_start_matches('$').replace(',', "").parse().ok())
                    .unwrap_or(0.0),
            ),
        };
        s.cost_is_free = c.get("free").and_then(Value::as_bool).unwrap_or(false);
        // A peer older than `last_hour` sends only the clock hour. That is the
        // nearest figure it has, and a row that under-reads until the peer
        // updates beats one that says nothing.
        s.cost_hour = c
            .get("last_hour")
            .and_then(Value::as_f64)
            .unwrap_or_else(|| num(c, "this_hour"));
        s.cost_today = num(c, "today");
        s.cost_per_min = num(c, "per_min");
        s.costs_by_day = Arc::new(buckets(c.get("by_day"), &s.model));
        s.costs_by_hour = Arc::new(buckets(c.get("by_hour"), &s.model));
    }

    if let Some(ctx) = v.get("context") {
        let max = num(ctx, "max") as u64;
        if max > 0 {
            s.context = Some(ContextUsage {
                used: num(ctx, "used") as u64,
                max,
                compacted: ctx
                    .get("compacted")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            });
        }
    }

    // Each machine detects its own collisions — it is the only one that can,
    // since the comparison is between paths on its disk — and reports the
    // verdict here.
    s.conflict = match text(v.get("conflict").unwrap_or(&Value::Null), "level") {
        "file" => Some(crate::collide::Overlap::File),
        "directory" => Some(crate::collide::Overlap::Directory),
        _ => None,
    };

    s.subagents = v
        .get("subagents")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|sa| serde_json::from_value(sa.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    s.subagents_cost = s.subagents.iter().map(|sa| sa.cost).sum();

    Some(s)
}

/// Re-nest a flattened `key -> USD` bucket map into the `key -> model -> USD`
/// shape the local pipeline uses.
///
/// The model breakdown is lost across the wire, so each bucket is filed whole
/// under the session's own model. The overview's Models row names these keys,
/// and a placeholder there read as a model called "remote".
fn buckets(v: Option<&Value>, model: &str) -> HashMap<String, HashMap<String, f64>> {
    let Some(map) = v.and_then(Value::as_object) else {
        return HashMap::new();
    };
    map.iter()
        .filter_map(|(k, v)| v.as_f64().map(|amount| (k.clone(), amount)))
        .map(|(k, amount)| (k, HashMap::from([(model.to_string(), amount)])))
        .collect()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_may_name_the_binary_that_ssh_cannot_find() {
        assert_eq!(
            Host::parse("box"),
            Some(Host {
                target: "box".into(),
                command: "cctop".into()
            })
        );
        assert_eq!(
            Host::parse("flo@box:/opt/bin/cctop"),
            Some(Host {
                target: "flo@box".into(),
                command: "/opt/bin/cctop".into()
            })
        );
        assert_eq!(Host::parse("   "), None);
        for (spec, target, command) in [
            ("[::1]", "[::1]", "cctop"),
            ("me@[::1]", "me@[::1]", "cctop"),
            ("[::1]:/path/cctop", "[::1]", "/path/cctop"),
        ] {
            let host = Host::parse(spec).expect(spec);
            assert_eq!((&*host.target, &*host.command), (target, command));
        }
    }

    #[test]
    fn a_host_is_the_sibling_of_its_name_whoever_logs_in() {
        let host = |spec| Host::parse(spec).expect("a host");
        assert!(host("me@Box").is_sibling("box"));
        assert!(host("box:/opt/cctop").is_sibling("box"));
        assert!(!host("me@box").is_sibling("me"));
        assert!(!host("box2").is_sibling("box"));
    }

    /// The brackets tell the address from the command; ssh would look them up
    /// as part of a host name.
    #[test]
    fn a_bracketed_ipv6_host_reaches_ssh_without_its_brackets() {
        for spec in ["[2001:db8::5]", "[2001:db8::5]:cctop"] {
            let host = Host::parse(spec).expect("a host");
            assert_eq!(host.target, "[2001:db8::5]", "{spec}");
            assert_eq!(host.command, "cctop", "{spec}");
            let argv = host.ssh_argv(&["--json"]);
            assert!(argv.ends_with(&["2001:db8::5", "--", "cctop", "--json"].map(String::from)));
            assert_eq!(
                host.shown_command(&["--update"]),
                "ssh 2001:db8::5 -- cctop --update"
            );
            assert_eq!(
                host.sudo_update_command(),
                "ssh -t 2001:db8::5 sudo cctop --update"
            );
        }
    }

    #[test]
    fn a_session_two_machines_report_is_one_row() {
        let row = |id: &str, host: Option<&str>, running: bool, at: &str| {
            let mut s = Session::new(Provider::Claude, id.into());
            s.inferred_running = running;
            s.last_active = at.into();
            s.remote = host.map(|host| Remote {
                host: host.into(),
                ..Default::default()
            });
            s
        };
        let left = |mut rows: Vec<Session>| -> Vec<Option<String>> {
            dedupe(
                &mut rows,
                |host| host.ends_with("down"),
                |host| host.starts_with("ssh"),
            );
            rows.into_iter().map(|s| s.remote.map(|r| r.host)).collect()
        };
        let some = |host: &str| Some(host.to_string());
        // This machine's own over a copy of it.
        let own = row("a", None, false, "1");
        assert_eq!(left(vec![row("a", Some("box"), false, "1"), own]), [None]);
        // Unless it went on there after it stopped here, as a moved one does.
        let (stale, moved) = (
            row("a", None, false, "1"),
            row("a", Some("box"), false, "2"),
        );
        assert_eq!(left(vec![moved.clone(), stale.clone()]), [some("box")]);
        assert_eq!(left(vec![stale, moved]), [some("box")]);
        // But not a stopped copy here over the one that is running there.
        let copy = row("a", None, false, "2");
        assert_eq!(
            left(vec![copy, row("a", Some("box"), true, "1")]),
            [some("box")]
        );
        // The sibling can be acted on, the ssh host only read.
        assert_eq!(
            left(vec![
                row("a", Some("ssh-box"), true, "2"),
                row("a", Some("box"), true, "1"),
            ]),
            [some("box")]
        );
        // A machine that stopped answering loses to one that still does, and
        // to a stopped copy here, whatever its last rows said.
        let gone = row("a", Some("box-down"), true, "2");
        assert_eq!(
            left(vec![gone.clone(), row("a", Some("ssh-box"), false, "1")]),
            [some("ssh-box")]
        );
        assert_eq!(left(vec![gone, row("a", None, false, "1")]), [None]);
        // A pid is not a session: the same one on two machines is two agents.
        assert_eq!(
            left(vec![
                row("_pid_42", Some("box"), true, "1"),
                row("_pid_42", Some("ssh-box"), true, "1"),
            ]),
            [some("box"), some("ssh-box")]
        );
        // Equals settle the same way whichever came first.
        let (x, y) = (
            row("a", Some("ssh-x"), true, "1"),
            row("a", Some("ssh-y"), true, "1"),
        );
        assert_eq!(left(vec![x.clone(), y.clone()]), [some("ssh-x")]);
        assert_eq!(left(vec![y, x]), [some("ssh-x")]);
        // Different sessions, and two rows of this machine's, are left alone.
        assert_eq!(
            left(vec![
                row("a", None, true, "1"),
                row("a", None, false, "1"),
                row("b", Some("box"), true, "1"),
            ]),
            [None, None, some("box")]
        );
    }

    /// A far side in Auckland and one in UTC, ten minutes apart: compared as
    /// written, `+13:00` would sort a day out of place.
    #[test]
    fn a_remote_in_another_zone_is_read_in_utc() {
        let json = r#"[{"provider":"claude","session_id":"a",
            "started_at":"2026-10-20T08:00:00+13:00","last_active":"2026-10-20T08:50:00+13:00"}]"#;
        let s = &parse("box", json).expect("parses")[0];
        assert_eq!(s.started_at, "2026-10-19T19:00:00+00:00");
        assert_eq!(s.last_active, "2026-10-19T19:50:00+00:00");
        assert!(s.last_active.as_str() < "2026-10-19T20:00:00Z");
    }

    /// A full row survives the wire: the figures the columns show, the state
    /// the dot shows, and the branch, which is the one field that must come
    /// from the far side rather than be looked up here.
    #[test]
    fn a_snapshot_round_trips_into_rows() {
        let json = r#"[{
            "provider": "claude",
            "surface": "cli",
            "state": "waiting",
            "session_id": "abc123",
            "started_at": "2026-08-11T09:00:00Z",
            "last_active": "2026-08-11T10:00:00Z",
            "project": "/srv/work/api",
            "title": null,
            "model": "claude-opus-5",
            "harness": "ClaudeCode",
            "branch": "feat/idle",
            "permission": "edits",
            "running": true,
            "process": {"cpu": 12.5, "memory": 4096, "command": "claude", "pids": 3},
            "cost": {
                "available": true, "total": "$1.25", "included": false, "free": false,
                "this_hour": 0.5, "today": 1.25, "per_min": 0.01,
                "by_day": {"2026-08-11": 1.25},
                "by_hour": {"2026-08-11T10": 0.5}
            },
            "tokens": {"input": 1000, "output": 200, "total": 1200},
            "tokens_per_min": 42.0,
            "activity": {"tool_count": 40, "tool_errors": 4, "compactions": 2},
            "context": {"used": 100000, "max": 200000},
            "conflict": {"level": "file", "peers": ["def"], "files": ["/srv/work/api/x.rs"]}
        }]"#;

        let rows = parse("box", json).expect("parses");
        let s = &rows[0];
        assert_eq!(s.remote.as_ref().map(|r| r.host.as_str()), Some("box"));
        assert_eq!(crate::branch::branch_of(s).as_deref(), Some("feat/idle"));
        assert!(s.is_running(), "a live remote row must read as live");
        assert_eq!(s.activity_state, ActivityState::WaitingForInput);
        assert_eq!(s.total_cost, Some(1.25));
        assert_eq!(s.cost_today, 1.25);
        // This snapshot predates `last_hour`, so the clock hour stands in.
        assert_eq!(s.cost_hour, 0.5);
        assert_eq!(s.tool_errors, 4);
        assert_eq!(s.error_rate(), Some(0.1));
        assert_eq!(s.compactions, 2);
        assert_eq!(s.conflict, Some(crate::collide::Overlap::File));
        assert_eq!(s.process.as_ref().map(|p| p.memory), Some(4096));
        // The buckets have to survive, or a remote machine's spend would reach
        // the lifetime total and none of the overview's windows.
        assert_eq!(s.costs_by_day["2026-08-11"].values().sum::<f64>(), 1.25);
        // Filed under the session's model, which the overview's Models row names.
        assert_eq!(s.costs_by_day["2026-08-11"]["claude-opus-5"], 1.25);
    }

    #[test]
    fn a_newer_peer_rolling_hour_wins_over_its_clock_hour() {
        let json = r#"[{
            "provider": "claude", "session_id": "abc123",
            "cost": {"available": true, "total": "$1.25", "included": false,
                     "this_hour": 0.0, "last_hour": 0.75}
        }]"#;
        let rows = parse("box", json).expect("parses");
        assert_eq!(rows[0].cost_hour, 0.75);
    }

    /// A subagent from another build — a status this one has no word for, a
    /// field it never sent — still arrives, with its cost.
    #[test]
    fn a_subagent_from_another_build_keeps_its_cost() {
        let json = r#"[{
            "provider": "claude", "session_id": "abc",
            "subagents": [
                {"agent_id": "a1", "type": "explore", "status": "paused-for-review",
                 "cost": 0.5, "tool_count": 3},
                {"agent_id": "a2", "status": "running", "cost": 0.25}
            ]
        }]"#;
        let rows = parse("box-subagents", json).expect("parses");
        let subs = &rows[0].subagents;
        assert_eq!(subs.len(), 2, "neither is dropped");
        assert_eq!(subs[0].status, crate::session::SubagentStatus::Done);
        assert_eq!(subs[0].description, "", "absent, so empty");
        assert_eq!(subs[1].status, crate::session::SubagentStatus::Running);
        assert_eq!(rows[0].subagents_cost, 0.75);
    }

    /// The far side is a different build. A row missing everything optional
    /// still has to arrive, because the alternative is a machine that vanishes
    /// from the table the day it is upgraded.
    #[test]
    fn an_older_remote_still_produces_rows() {
        let json = r#"[
            {"provider": "codex", "session_id": "x", "project": "/w"},
            {"provider": "codex"},
            {"provider": "some-future-agent", "session_id": "y"}
        ]"#;
        let rows = parse("box-of-futures", json).expect("parses");
        assert_eq!(
            rows.len(),
            1,
            "no id and no known provider are both dropped"
        );
        // Only the unknown harness is counted: a row with no id is broken,
        // not news from a newer build.
        assert_eq!(unknown_harness("box-of-futures"), 1);
        assert_eq!(unknown_harness("never-polled"), 0);
        assert_eq!(rows[0].session_id, "x");
        assert!(!rows[0].is_running());
        assert!(!rows[0].in_tab, "a peer too old to say is in no tab");
        assert!(crate::branch::branch_of(&rows[0]).is_none());
    }

    /// Whether a session is in a tab over there crosses with the row: what
    /// `--json` writes for it is what the reader here takes back.
    #[test]
    fn a_tab_on_the_far_side_crosses_with_the_row() {
        let mut open = Session::new(Provider::Claude, "open".into());
        open.in_tab = true;
        let shut = Session::new(Provider::Claude, "shut".into());
        let store = crate::cache::Store::default();
        let doc = crate::json::sessions(&[open, shut], crate::pricing::Plan::Retail, &store);
        let json = serde_json::to_string(&doc).unwrap();
        let rows = parse("far", &json).expect("parses");
        let in_tab: Vec<(&str, bool)> = rows
            .iter()
            .map(|s| (s.session_id.as_str(), s.in_tab))
            .collect();
        assert_eq!(in_tab, [("open", true), ("shut", false)]);
    }

    /// The answers a real far side gives, as ssh hands them back.
    #[test]
    fn a_version_probe_reads_what_the_far_side_said() {
        assert_eq!(
            probe_from(Ok("cctop 0.17.4\n".into())),
            Probe::Version("0.17.4".into())
        );
        // Every shell's way of saying the binary is not there, including an
        // absolute path from `--host box:/opt/cctop` that points nowhere.
        for why in [
            "bash: line 1: cctop: command not found",
            "zsh:1: command not found: cctop",
            "bash: /opt/cctop: No such file or directory",
        ] {
            assert_eq!(probe_from(Err(why.into())), Probe::Missing, "{why}");
        }
        // Nor is a machine without ssh, which is this one.
        assert!(!is_missing(
            "could not run ssh: No such file or directory (os error 2)"
        ));
        // A host that cannot be reached is not a host without cctop.
        assert!(matches!(
            probe_from(Err(
                "ssh: connect to host box port 22: Connection refused".into()
            )),
            Probe::Unreadable(_)
        ));
        assert!(matches!(
            probe_from(Ok("welcome to box!\n".into())),
            Probe::Unreadable(_)
        ));
    }

    #[test]
    fn skew_is_a_version_comparison_not_a_string_one() {
        let v = |s: &str| Probe::Version(s.into());
        assert_eq!(
            skew(&v("0.17.4"), "0.18.1"),
            Some(Skew::Older("0.17.4".into()))
        );
        // 0.9 against 0.10 is where comparing strings gets it backwards.
        assert_eq!(
            skew(&v("0.10.0"), "0.9.3"),
            Some(Skew::Newer("0.10.0".into()))
        );
        assert_eq!(skew(&v("0.18.1"), "0.18.1"), None);
        assert_eq!(skew(&Probe::Missing, "0.18.1"), Some(Skew::Missing));
        assert_eq!(skew(&Probe::Unreadable("?".into()), "0.18.1"), None);
    }

    /// Once per connection, once more after the host comes back, and now and
    /// then while it stays: it may be updated between two polls.
    #[test]
    fn the_version_is_asked_per_connection_and_now_and_then() {
        let rows = || Snapshot::Rows(Vec::new());
        let down = || Snapshot::Failed("Connection timed out".into());
        let gone = || Snapshot::Failed("bash: cctop: command not found".into());

        let mut h = Handshake::default();
        assert_eq!(h.after(&rows()), Ask::Probe);
        assert_eq!(h.after(&rows()), Ask::Nothing);
        assert_eq!(h.after(&down()), Ask::Nothing);
        assert_eq!(h.after(&rows()), Ask::Probe, "a reconnect asks again");

        // A missing binary is said once, not every poll it stays missing.
        assert_eq!(h.after(&gone()), Ask::Missing);
        assert_eq!(h.after(&gone()), Ask::Nothing);
        assert_eq!(h.after(&rows()), Ask::Probe, "installed since");

        let asked = (0..=REPROBE).filter(|_| h.after(&rows()) == Ask::Probe);
        assert_eq!(asked.count(), 1, "a host that never fails is asked again");
    }

    /// What the confirmation shows is the command that runs, less the
    /// transport options, and the run is never given a terminal.
    #[test]
    fn the_update_runs_the_command_it_shows() {
        let host = Host::parse("flo@box:/usr/local/bin/cctop").expect("a host");
        assert_eq!(
            host.shown_command(&["--update"]),
            "ssh flo@box -- /usr/local/bin/cctop --update"
        );
        let argv = host.ssh_argv(&["--update"]);
        assert_eq!(argv[0], "ssh");
        assert!(argv.contains(&"-T".to_string()), "no pty: {argv:?}");
        assert!(argv.contains(&"-C".to_string()), "compressed: {argv:?}");
        assert!(argv.contains(&"BatchMode=yes".to_string()));
        assert_eq!(
            &argv[argv.len() - 4..],
            ["flo@box", "--", "/usr/local/bin/cctop", "--update"]
        );
    }

    /// The far cctop's own words decide between "run sudo yourself" and
    /// everything else — and an ssh key refusal is everything else.
    #[test]
    fn a_root_owned_remote_is_told_to_run_sudo_by_hand() {
        let host = Host::parse("box").expect("a host");
        let sudo = || {
            Err(UpdateFailure::NeedsRoot(
                "ssh -t box sudo cctop --update".into(),
            ))
        };
        let root = "Error: /usr/local/bin is not writable by this user, so the new binary \
                    cannot replace the old one: re-run it as `sudo cctop --update`.";
        assert_eq!(update_outcome(&host, Err(root.into())), sudo());
        assert_eq!(
            update_outcome(&host, Err("Permission denied (os error 13)".into())),
            sudo()
        );
        let key = "flo@box: Permission denied (publickey).";
        assert_eq!(
            update_outcome(&host, Err(key.into())),
            Err(UpdateFailure::Other(key.into()))
        );
        // Success keeps the line that says what happened, not the notes.
        let out = "Current version 0.17.4; checking for updates…\nDownloading x.tar.gz…\n\
                   Updated 0.17.4 -> 0.18.1.\n\nWhat changed since 0.17.4:\n  0.18.0\n";
        assert_eq!(
            update_outcome(&host, Ok(out.into())),
            Ok("Updated 0.17.4 -> 0.18.1.".into())
        );
    }

    #[test]
    fn output_that_is_not_a_snapshot_is_an_error_not_an_empty_machine() {
        assert!(parse("box", "command not found: cctop").is_err());
        assert!(parse("box", "{}").is_err());
        assert!(parse("box", "[]").expect("valid, just empty").is_empty());

        // The shell's greeting is named; anything else keeps its own error.
        let why = shell_noise("\u{1b}[1mWelcome!\n[]\n").expect("the shell spoke first");
        assert!(why.contains("Welcome!") && !why.contains('\u{1b}'), "{why}");
        assert_eq!(shell_noise("command not found: cctop"), None);
        assert_eq!(shell_noise("[{\"truncated"), None);
    }
}
