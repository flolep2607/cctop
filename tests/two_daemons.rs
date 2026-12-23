//! Two of a person's rmux daemons side by side: one a login's cctop started,
//! under the runtime directory, and one started by a cctop whose environment
//! names no `$XDG_RUNTIME_DIR`, under the cache.
//!
//! The binary itself, under a throwaway home, with a stand-in for `claude`
//! that writes down every line it is typed. Both daemons hold a `cctop-claude`,
//! as two that knew nothing of each other do.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use cctop_core::test_wait::waits_for;

/// A home, its login runtime directory, and what runs in them.
struct World {
    dir: PathBuf,
    terminals: Vec<Child>,
}

/// Which environment a command is run in.
#[derive(Clone, Copy)]
enum From {
    /// A login: `$XDG_RUNTIME_DIR` is set.
    Login,
    /// A service or cron: it is not.
    Service,
    /// Only this one runtime directory, as a cctop that predates looking in
    /// the other: what each daemon really holds.
    Alone(&'static str),
}

impl World {
    fn new(name: &str) -> World {
        // Short: a socket path has to fit in 107 bytes.
        let dir = std::env::temp_dir().join(format!("c2{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["home/.cache", "run", "far", "bin", "work"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        // The process is called `claude`, which is how a row is found for it.
        std::fs::copy("/bin/sh", dir.join("bin/claude")).unwrap();
        std::fs::write(
            dir.join("agent.sh"),
            "trap 'exit 0' TERM HUP\necho $$ > $1.pid\n\
             while read -r line; do echo \"$line\" >> $1.got; done\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("start.sh"),
            format!("exec claude {0}/agent.sh {0}/$1\n", dir.display()),
        )
        .unwrap();
        World {
            dir,
            terminals: Vec::new(),
        }
    }

    fn command(&self, from: From, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env_clear()
            .env("HOME", self.dir.join("home"))
            .env("TERM", "xterm-256color")
            .env("SHELL", "/bin/sh")
            .env("PATH", format!("{}/bin:/usr/bin:/bin", self.dir.display()))
            .env("CCTOP_TEST_LOGIN_RUNTIME", self.dir.join("run"))
            .current_dir(self.dir.join("work"));
        match from {
            From::Login => c.env("XDG_RUNTIME_DIR", self.dir.join("run")),
            From::Service => &mut c,
            From::Alone(runtime) => c
                .env("XDG_RUNTIME_DIR", self.dir.join(runtime))
                .env("CCTOP_TEST_LOGIN_RUNTIME", "/nonexistent"),
        };
        c
    }

    /// Run `cctop <args>` in a terminal of its own, its screen kept in a file.
    fn terminal(&mut self, from: From, args: &str) -> usize {
        let screen = self.screen(self.terminals.len());
        let child = self
            .command(from, "script")
            .args(["-qfc"])
            .arg(format!(
                "stty rows 24 cols 80; exec {} {args}",
                env!("CARGO_BIN_EXE_cctop")
            ))
            .arg(screen)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("script(1)");
        self.terminals.push(child);
        self.terminals.len() - 1
    }

    fn screen(&self, terminal: usize) -> PathBuf {
        self.dir.join(format!("screen{terminal}"))
    }

    fn read(&self, file: impl AsRef<Path>) -> String {
        let bytes = std::fs::read(self.dir.join(file)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Start the stand-in as `cctop <how> sh start.sh <name>`; its pid.
    fn agent(&mut self, from: From, how: &str, name: &str) -> u32 {
        let start = self.dir.join("start.sh");
        self.terminal(from, &format!("{how} sh {} {name}", start.display()));
        let pid = || self.read(format!("{name}.pid")).trim().parse().ok();
        assert!(waits_for(|| pid().is_some()), "{name} never ran");
        pid().unwrap()
    }

    fn close(&mut self, terminal: usize) {
        let _ = self.terminals[terminal].kill();
        let _ = self.terminals[terminal].wait();
    }

    /// Open the session with `args` and type into it until `name` has it.
    fn opens(&mut self, from: From, args: &str, name: &str) {
        let terminal = self.terminal(from, &format!("mux open {args}"));
        let said = format!("typed-into-{terminal}");
        let got = format!("{name}.got");
        // Typed again until it lands: a client still starting drops keys.
        let mut stdin = self.terminals[terminal].stdin.take().unwrap();
        let landed = waits_for(|| {
            let _ = stdin.write_all(format!("{said}\r").as_bytes());
            std::thread::sleep(std::time::Duration::from_millis(200));
            self.read(&got).contains(&said)
        });
        assert!(
            landed,
            "open {args} did not reach {name}: {}",
            self.read(self.screen(terminal))
        );
        self.close(terminal);
    }

    fn cctop(&self, from: From, args: &[&str]) -> String {
        let out = self
            .command(from, env!("CARGO_BIN_EXE_cctop"))
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        // The agents exit cleanly, and each daemon goes with its last one.
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|e| e == "pid")
                && let Ok(pid) = self.read(entry.path()).trim().parse::<i32>()
            {
                // SAFETY: a signal to a process this test started.
                unsafe { libc::kill(pid, libc::SIGTERM) };
            }
        }
        for terminal in 0..self.terminals.len() {
            self.close(terminal);
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Neither kind of cctop starts a second daemon beside the other's.
#[test]
fn a_new_agent_joins_the_daemon_already_running() {
    let mut w = World::new("j");
    w.agent(From::Service, "mux attach --create cctop-first --", "first");
    w.agent(From::Login, "mux attach --create cctop-second --", "second");
    let held = w.cctop(From::Alone("home/.cache"), &["mux", "ls"]);
    assert!(
        held.contains("cctop-first") && held.contains("cctop-second"),
        "{held}"
    );
    assert!(!w.dir.join("run/cctop/mux").exists());
}

/// Nor does a cctop that outlives the daemon it joined.
#[test]
fn a_long_lived_cctop_follows_to_the_daemon_running_now() {
    let mut w = World::new("l");
    std::fs::create_dir_all(w.dir.join("home/.config/cctop")).unwrap();
    std::fs::write(
        w.dir.join("home/.config/cctop/config.toml"),
        "[settings]\nmcp_drive = true\n",
    )
    .unwrap();
    let mut long_lived = w
        .command(From::Service, env!("CARGO_BIN_EXE_cctop"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut asked = long_lived.stdin.take().unwrap();
    let mut answers = BufReader::new(long_lived.stdout.take().unwrap()).lines();
    // The stand-in refuses the flags it is given, and its tab is kept to say so.
    let mut spawn = || {
        writeln!(
            asked,
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"spawn_agent","arguments":{{"harness":"claude","dir":"{}","prompt":"hi"}}}}}}"#,
            w.dir.join("work").display()
        )
        .unwrap();
        answers.next().unwrap().unwrap()
    };

    let said = spawn();
    let holds = |runtime| w.cctop(From::Alone(runtime), &["mux", "ls"]);
    assert!(holds("home/.cache").contains("cctop-claude"), "{said}");
    let cache = From::Alone("home/.cache");
    let socket = w.cctop(cache, &["mux", "socket"]);
    w.cctop(cache, &["mux", "kill-session", "-t", "cctop-claude"]);
    let gone = || std::os::unix::net::UnixStream::connect(socket.trim()).is_err();
    assert!(waits_for(gone), "the first daemon stayed");

    let start = w.dir.join("start.sh");
    let login = w
        .command(From::Login, "script")
        .args(["-qfc"])
        .arg(format!(
            "{} mux attach --create cctop-other -- sh {} other",
            env!("CARGO_BIN_EXE_cctop"),
            start.display()
        ))
        .arg(w.screen(0))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    assert!(waits_for(|| holds("run").contains("cctop-other")));

    let said = spawn();
    let (run, cache) = (holds("run"), holds("home/.cache"));
    drop(asked);
    let _ = long_lived.wait();
    w.cctop(From::Login, &["mux", "kill-session", "-t", "cctop-claude"]);
    w.terminals.push(login);
    assert!(run.contains("cctop-claude"), "{said}{run}");
    assert!(!cache.contains("cctop-claude"), "{cache}");
}

#[test]
fn an_agent_is_opened_wherever_its_cctop_keeps_its_sockets() {
    let mut w = World::new("d");
    let create = "mux attach --create cctop-claude --";
    let cached = w.agent(From::Alone("home/.cache"), create, "cached");
    let login = w.agent(From::Alone("run"), create, "login");
    // In neither usual place, and under the name both others also have.
    let far = w.agent(From::Alone("far"), create, "far");
    let own_pty = w.agent(From::Login, "run", "pty");

    // By the row's id alone, as a sibling asks, from either side.
    for from in [From::Service, From::Login] {
        w.opens(from, &format!("claude _pid_{login}"), "login");
        w.opens(from, &format!("claude _pid_{cached}"), "cached");
        w.opens(from, &format!("claude _pid_{far}"), "far");
        w.opens(from, &format!("claude _pid_{own_pty}"), "pty");
    }
    // And by the pid a serve hands on, before any scan.
    w.opens(From::Service, &format!("claude x --pid {login}"), "login");

    // What is started now goes in the login's daemon, whoever starts it.
    w.agent(From::Service, "mux attach --create cctop-new --", "new");
    let holds = |runtime| w.cctop(From::Alone(runtime), &["mux", "ls"]);
    assert!(holds("run").contains("cctop-new"), "{}", holds("run"));
    assert!(!holds("home/.cache").contains("cctop-new"));

    // A name both hand out: this side's own by itself, the other's by the pid.
    let kill = |name: &str| w.cctop(From::Login, &["mux", "kill-session", "-t", name]);
    kill("cctop-claude");
    assert!(!holds("run").contains("cctop-claude"), "{}", holds("run"));
    assert!(holds("home/.cache").contains("cctop-claude"));

    // The directory wiped under a running daemon: said so, and not blamed on
    // how the agent was started.
    let new = w.read("new.pid").trim().to_string();
    std::fs::remove_dir_all(w.dir.join("run/cctop")).unwrap();
    let terminal = w.terminal(From::Login, &format!("mux open claude _pid_{new}"));
    let honest = || w.read(w.screen(terminal)).contains("cannot be reached");
    assert!(waits_for(honest), "{}", w.read(w.screen(terminal)));
    assert!(!w.read(w.screen(terminal)).contains("did not start"));
}
