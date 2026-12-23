//! One ssh connection per host, shared by the launcher and the sandbox.
//!
//! The launcher's directory field completes paths on a host by listing them
//! over ssh, one round trip per directory. Each of those authenticating on its
//! own would be a second or two per keystroke on a good day and a password
//! prompt inside the TUI on a bad one. So as soon as a host is picked, one
//! OpenSSH ControlMaster is started for it in the background, and every listing
//! rides it — and so does the `cctop sandbox` that the launch then starts,
//! which finds the master at the same socket and borrows it instead of
//! authenticating again.
//!
//! **Started non-interactively, always.** `BatchMode=yes`, no controlling
//! terminal (`setsid`), stdin from `/dev/null`: a host that wants a password,
//! a passphrase or a host-key answer fails here with ssh's own reason instead
//! of asking on a terminal the TUI is drawing on. The sandbox in the launch tab
//! has a terminal of its own and starts a master interactively when there is
//! none to borrow, so such a host still works — it just completes no paths.
//!
//! **Shared, so counted.** A master outlives whoever started it — the launch
//! tab may be in rmux and outlast cctop — so a master is taken down by whoever
//! lets go of it last rather than by whoever started it. Each user writes a
//! lease file named by its pid next to the socket; letting go removes it, and
//! the one that finds no live lease left asks the master to stop: to take no new
//! session and exit once the ones it carries are done. Not to exit outright —
//! a tab's `ssh -t` rides the master without a lease, and in rmux it is meant to
//! outlive the cctop that opened it. A cctop that
//! is killed outright never lets go, which is what `ControlPersist`'s idle
//! timeout is for: a master nobody is using exits on its own.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// The longest a Unix socket path may be, less a margin.
///
/// `sun_path` is 108 bytes on Linux, and ssh appends a random suffix to the
/// ControlPath while it binds — a path that fits on paper fails at bind time.
pub const SOCKET_PATH_MAX: usize = 90;

/// How long a master with no session on it lingers before exiting.
///
/// The backstop for a cctop that did not get to let go — killed, or its
/// terminal closed. Long enough that picking a host, wandering off and coming
/// back to launch still finds it up; short enough that nothing is left
/// connected overnight. A running sandbox always has its sshfs session on the
/// master, so this never cuts one off.
const PERSIST_IDLE: &str = "10m";

/// How long ssh may take to reach the host, and how long the whole connect may
/// take before it is given up on. The second is the one that bounds a host
/// that accepts the TCP connection and then says nothing.
const CONNECT_TIMEOUT_SECS: u64 = 8;
const CONNECT_DEADLINE: Duration = Duration::from_secs(15);

/// The control socket for `host`: the same path for every cctop of this user,
/// which is what lets the sandbox find what the launcher started.
///
/// Named by a hash of the host and the uid rather than the host itself: a
/// `user@long.host.name` would not fit in a socket path, and the runtime
/// directory may be `/tmp`-backed and shared.
pub fn socket_for(host: &str) -> Option<PathBuf> {
    // FNV-1a, not `DefaultHasher`: two cctop binaries of different Rust
    // versions — an update while a TUI is open — must agree on the name.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    for byte in host.bytes().chain(uid.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let name = format!("m-{:012x}.sock", hash & 0xffff_ffff_ffff);
    socket_dirs()
        .into_iter()
        .map(|dir| dir.join(&name))
        .find(|path| path.as_os_str().len() <= SOCKET_PATH_MAX)
}

/// Where control sockets may go, preferred first. Created private on demand by
/// [`private_dir`].
pub fn socket_dirs() -> Vec<PathBuf> {
    let runtime = crate::config::runtime_base().join("cctop");
    std::iter::once(runtime)
        .chain(dirs::home_dir().map(|h| h.join(".ssh")))
        .collect()
}

/// Make `dir` exist and be this user's alone, as ssh insists a socket's
/// directory is.
pub fn private_dir(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let _ = std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    true
}

/// `host` as ssh takes it for a destination: an IPv6 address without the
/// brackets `[addr]:path` needs. sshfs and `CCTOP_SANDBOX` keep them, since
/// they still have a path to be told apart from.
///
/// What is inside has to pass [`host_ok`](crate::remote_launch::host_ok) on
/// its own, or `[-oProxyCommand=…]` would become an option by losing them.
pub fn ssh_dest(host: &str) -> String {
    let (user, address) = match host.rfind('@') {
        Some(at) => host.split_at(at + 1),
        None => ("", host),
    };
    address
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .filter(|addr| crate::remote_launch::host_ok(addr))
        .map_or_else(|| host.to_string(), |addr| format!("{user}{addr}"))
}

/// How long a master may take over a control command. It answers from this
/// machine, so longer than this is a master that is stuck, not a slow link.
const CONTROL_TIMEOUT: Duration = Duration::from_secs(3);

/// `ssh -O <op>`, asked of the master on `socket`.
fn control(op: &str, socket: &Path, host: &str) -> Command {
    let mut cmd = Command::new("ssh");
    cmd.arg("-S")
        .arg(socket)
        .args(["-O", op])
        .arg(ssh_dest(host));
    cmd
}

/// Whether a master is answering on `socket`. One that is there and says
/// nothing is not.
pub fn is_up(socket: &Path, host: &str) -> bool {
    run_bounded(control("check", socket, host), CONTROL_TIMEOUT).is_ok()
}

/// The ssh options every call over a master uses.
///
/// `ControlMaster=no` so a call never tries to become a master of its own,
/// and `BatchMode` so one made after the master has gone fails rather than
/// asking for a password on a terminal that is not its to use.
pub fn mux_args(socket: &Path) -> Vec<std::ffi::OsString> {
    vec![
        "-S".into(),
        socket.as_os_str().to_owned(),
        "-o".into(),
        "ControlMaster=no".into(),
        "-o".into(),
        "BatchMode=yes".into(),
        "-T".into(),
    ]
}

/// What a failed non-interactive connect said, in the few words the field has
/// room for.
///
/// The cases that matter are the ones the person can do something about: a
/// host that needs a password or a key prompt still works from the launch tab,
/// which has a terminal to ask on, and saying so is the difference between
/// "broken" and "fine, just not completable".
pub fn failure_reason(stderr: &str, timed_out: bool) -> String {
    if timed_out {
        return "timed out".to_string();
    }
    let text = stderr.to_lowercase();
    let said = |needle: &str| text.contains(needle);
    if said("permission denied") || said("passphrase") || said("keyboard-interactive") {
        return "needs a password or key prompt".to_string();
    }
    if said("host key verification failed") || said("remote host identification has changed") {
        return "host key not trusted yet".to_string();
    }
    if said("could not resolve hostname") {
        return "unknown host".to_string();
    }
    if said("connection refused") {
        return "connection refused".to_string();
    }
    if said("connection timed out") || said("operation timed out") {
        return "timed out".to_string();
    }
    if said("no route to host") || said("network is unreachable") {
        return "unreachable".to_string();
    }
    stderr
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .map(|l| crate::util::truncate(l, 60))
        .unwrap_or_else(|| "ssh failed".to_string())
}

/// The hosts this process holds a lease on, to let go of at exit.
static HELD: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

/// Start a master for `host` without ever prompting, or join the one already
/// there. Blocks for up to [`CONNECT_DEADLINE`]; call it off the UI thread.
///
/// On success this process holds a lease on the master, let go of by
/// [`release_all`].
pub fn connect(host: &str) -> Result<PathBuf, String> {
    let socket = socket_for(host).ok_or("no directory short enough for an ssh socket")?;
    if let Some(dir) = socket.parent()
        && !private_dir(dir)
    {
        return Err(format!("cannot create {}", dir.display()));
    }
    start_once(&socket, || is_up(&socket, host), || start(host, &socket))?;
    take_lease(&socket, std::process::id());
    if let Ok(mut held) = HELD.lock()
        && !held.iter().any(|(h, _)| h == host)
    {
        held.push((host.to_string(), socket.clone()));
    }
    Ok(socket)
}

/// Run `start` unless a master is already `up` on `socket`, one cctop at a
/// time.
///
/// `ssh -M` finding the socket's file there — left by a master that was killed,
/// or just made by another cctop — does not replace it and does not fail: it
/// logs in, goes to the background without a socket and stays there, where
/// nothing can reach it to stop it. So a file nobody answers on is removed
/// first, and the lock is what keeps that from being another cctop's new one.
fn start_once(
    socket: &Path,
    up: impl FnOnce() -> bool,
    start: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // Close-on-exec, as std opens everything, so the backgrounded master does
    // not inherit the lock and keep it.
    let lock = std::fs::File::create(socket.with_extension("lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if up() {
        return Ok(());
    }
    let _ = std::fs::remove_file(socket);
    start()
}

/// `ssh -f -N -M`: authenticate, then fork into the background as the master.
///
/// `-f` is what makes "connected" a plain exit status — ssh forks only once
/// authentication is done and the control socket is listening — and lets the
/// master outlive this process, which a launch tab borrowing it needs.
fn start(host: &str, socket: &Path) -> Result<(), String> {
    let log = socket.with_extension("log");
    let stderr = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("ssh");
    cmd.args(["-f", "-N", "-M", "-S"])
        .arg(socket)
        .args([
            "-o",
            "BatchMode=yes",
            "-o",
            &format!("ControlPersist={PERSIST_IDLE}"),
            "-o",
            &format!("ConnectTimeout={CONNECT_TIMEOUT_SECS}"),
            "-o",
            "ClearAllForwardings=yes",
            "-o",
            "ServerAliveInterval=15",
            "-o",
            "ServerAliveCountMax=3",
        ])
        .arg(ssh_dest(host))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // A file, not a pipe: the backgrounded master keeps whatever stderr it
        // was given, and a pipe would then never reach end-of-file.
        .stderr(stderr);
    // No controlling terminal, so nothing ssh does can reach the one the TUI
    // is drawing on — BatchMode says not to ask, and this makes sure.
    // SAFETY: setsid is async-signal-safe and allocates nothing.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not run ssh: {e}"))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > CONNECT_DEADLINE => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_file(&log);
    match status {
        Some(s) if s.success() && is_up(socket, host) => Ok(()),
        Some(_) => Err(failure_reason(&said, false)),
        None => Err(failure_reason(&said, true)),
    }
}

/// The directory of lease files beside `socket`.
fn lease_dir(socket: &Path) -> PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(".leases");
    PathBuf::from(name)
}

/// Record that `pid` is using the master on `socket`.
pub fn take_lease(socket: &Path, pid: u32) {
    let dir = lease_dir(socket);
    if private_dir(&dir) {
        let _ = std::fs::write(dir.join(pid.to_string()), "");
    }
}

/// The pids holding a lease that are still running.
fn live_leases(socket: &Path) -> Vec<u32> {
    let Ok(entries) = std::fs::read_dir(lease_dir(socket)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists())
        .collect()
}

/// Let go of `pid`'s lease, and take the master down if nobody else holds one.
///
/// Returns whether the master was asked to stop.
pub fn release(host: &str, socket: &Path, pid: u32) -> bool {
    release_with(socket, pid, || {
        let _ = run_bounded(stop_command(socket, host), CONTROL_TIMEOUT);
    })
}

/// `stop`, never `exit`: exit ends every session on the master at once, and a
/// tab's agent holds no lease to say it is there. An idle master goes just as
/// promptly on either.
fn stop_command(socket: &Path, host: &str) -> Command {
    control("stop", socket, host)
}

/// [`release`] with the stop itself passed in, so the counting can be tested
/// without an ssh.
fn release_with(socket: &Path, pid: u32, stop: impl FnOnce()) -> bool {
    let dir = lease_dir(socket);
    let _ = std::fs::remove_file(dir.join(pid.to_string()));
    if !live_leases(socket).is_empty() {
        return false;
    }
    stop();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(socket);
    true
}

/// Let go of every master this process connected to, at exit.
pub fn release_all() {
    let held = match HELD.lock() {
        Ok(mut held) => std::mem::take(&mut *held),
        Err(_) => return,
    };
    for (host, socket) in held {
        release(&host, &socket, std::process::id());
    }
}

/// Something that runs one shell command line on a host and returns its
/// stdout: ssh over the master in cctop, a local `sh` in the tests.
pub trait Runner: Send + Sync {
    fn run(&self, host: &str, command: &str, timeout: Duration) -> Result<String, String>;
}

/// The real [`Runner`]: `ssh` over the host's shared master, never prompting.
pub struct Ssh;

impl Runner for Ssh {
    fn run(&self, host: &str, command: &str, timeout: Duration) -> Result<String, String> {
        let socket = socket_for(host).ok_or("no ssh socket")?;
        let mut cmd = Command::new("ssh");
        cmd.args(mux_args(&socket))
            .arg(ssh_dest(host))
            .arg("--")
            .arg(command);
        run_bounded(cmd, timeout)
    }
}

/// Run `cmd`, give up on it after `timeout`, and return its stdout.
pub fn run_bounded(cmd: Command, timeout: Duration) -> Result<String, String> {
    let out = output_within(cmd, timeout)?;
    if !out.status.success() {
        return Err(failure_reason(&String::from_utf8_lossy(&out.stderr), false));
    }
    String::from_utf8(out.stdout).map_err(|_| "output was not UTF-8".to_string())
}

/// `Command::output`, killed after `timeout`.
///
/// The pipes are read on threads of their own, and waited for under the same
/// deadline as the process: something `cmd` left in the background may hold
/// one open long after `cmd` itself has gone.
pub(crate) fn output_within(mut cmd: Command, timeout: Duration) -> Result<Output, String> {
    fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            let _ = tx.send(buf);
        });
        rx
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run ssh: {e}"))?;
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timed out".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e.to_string()),
        }
    };
    // At least a moment, for a process that finished right at its deadline.
    let left = timeout
        .saturating_sub(started.elapsed())
        .max(Duration::from_secs(1));
    let stdout = out.recv_timeout(left).map_err(|_| "timed out")?;
    // Only a failure is explained by it, so only a failure waits for it.
    let stderr = match status.success() {
        true => Vec::new(),
        false => err.recv_timeout(left).unwrap_or_default(),
    };
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_is_stable_short_and_per_host() {
        let a = socket_for("procdb").expect("a socket path");
        assert_eq!(Some(a.clone()), socket_for("procdb"), "the same every time");
        assert_ne!(Some(a.clone()), socket_for("devbox"));
        assert!(a.as_os_str().len() <= SOCKET_PATH_MAX, "{}", a.display());
        let long = socket_for(&format!("someone@{}.example.com", "x".repeat(200)))
            .expect("a long host still fits");
        assert!(long.as_os_str().len() <= SOCKET_PATH_MAX);
    }

    #[test]
    fn a_failed_connect_says_what_the_person_can_do_about_it() {
        assert_eq!(
            failure_reason("flo@box: Permission denied (publickey,password).\n", false),
            "needs a password or key prompt"
        );
        assert_eq!(
            failure_reason("Host key verification failed.\n", false),
            "host key not trusted yet"
        );
        assert_eq!(
            failure_reason(
                "ssh: Could not resolve hostname nope: Name or service not known",
                false
            ),
            "unknown host"
        );
        assert_eq!(failure_reason("", true), "timed out");
        assert_eq!(
            failure_reason("\nsomething odd\n\n", false),
            "something odd"
        );
        assert_eq!(failure_reason("", false), "ssh failed");
    }

    /// The last one out takes the master down; anyone still running keeps it.
    #[test]
    fn a_master_is_kept_while_any_lease_is_live() {
        let dir = tempfile::tempdir().expect("tempdir");
        let socket = dir.path().join("m-test.sock");
        // This process is alive; pid 0x7fff_fff0 is not.
        take_lease(&socket, std::process::id());
        take_lease(&socket, 0x7fff_fff0);
        assert_eq!(live_leases(&socket), vec![std::process::id()]);
        // A dead holder letting go leaves the live one's lease, so no exit.
        let mut exited = false;
        assert!(!release_with(&socket, 0x7fff_fff0, || exited = true));
        assert!(!exited);
        // The last live one out asks the master to go, and the bookkeeping
        // goes with it.
        assert!(release_with(&socket, std::process::id(), || exited = true));
        assert!(exited);
        assert!(!lease_dir(&socket).exists());
    }

    /// `exit` would end the tabs riding the master, which hold no lease.
    #[test]
    fn letting_go_stops_the_master_without_ending_its_sessions() {
        let cmd = stop_command(Path::new("/run/m.sock"), "[::1]");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, ["-S", "/run/m.sock", "-O", "stop", "::1"]);
    }

    /// A socket nobody answers on is out of the way before a master is
    /// started, and two cctops arriving together start one between them.
    #[test]
    fn one_master_is_started_and_a_dead_ones_socket_is_cleared() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let dir = tempfile::tempdir().expect("tempdir");
        let socket = dir.path().join("m-test.sock");
        std::fs::write(&socket, "stale").expect("stale socket");
        let started = AtomicUsize::new(0);
        let is_live = || std::fs::read(&socket).is_ok_and(|s| s == b"live");
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start_once(&socket, is_live, || {
                        assert!(!socket.exists(), "ssh -M would not have replaced it");
                        started.fetch_add(1, Ordering::SeqCst);
                        // Long enough for the others to have looked meanwhile.
                        std::thread::sleep(Duration::from_millis(50));
                        std::fs::write(&socket, "live").map_err(|e| e.to_string())
                    })
                    .expect("started")
                });
            }
        });
        assert_eq!(started.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn an_ipv6_host_loses_its_brackets_and_an_option_does_not() {
        assert_eq!(ssh_dest("[2001:db8::5]"), "2001:db8::5");
        assert_eq!(ssh_dest("[fe80::1%eth0]"), "fe80::1%eth0");
        assert_eq!(ssh_dest("me@[2001:db8::5]"), "me@2001:db8::5");
        assert_eq!(ssh_dest("me@box"), "me@box");
        assert_eq!(ssh_dest("[-oProxyCommand=x]"), "[-oProxyCommand=x]");
    }

    #[test]
    fn a_command_that_overruns_is_cut_off() {
        // A minute, against a bound of a fifth of a second: coming back at
        // all well inside the minute is the property, and leaves the bound
        // below room for any stall a busy machine can produce. `exec`, so the
        // kill lands on the sleep itself and nothing is left running.
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "exec sleep 60"]);
        let started = Instant::now();
        assert_eq!(
            run_bounded(cmd, Duration::from_millis(200)),
            Err("timed out".to_string())
        );
        assert!(started.elapsed() < Duration::from_secs(30));
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo hi"]);
        assert_eq!(run_bounded(cmd, Duration::from_secs(5)), Ok("hi\n".into()));
        // One that exits but leaves something holding its stdout is bounded
        // too: waiting for the pipe to close would be waiting for that.
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 20 & echo hi"]);
        let started = Instant::now();
        assert!(run_bounded(cmd, Duration::from_millis(200)).is_err());
        assert!(started.elapsed() < Duration::from_secs(15));
    }
}
