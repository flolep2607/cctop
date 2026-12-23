//! `cctop doctor` — why is it not showing what you expected?
//!
//! Nearly every question cctop gets asked is one of a handful: my sessions are
//! missing, the costs are all zero, `s` does nothing, the other machine never
//! appeared. Each has a cause that is perfectly visible from inside the process
//! and completely invisible from the outside — a `CLAUDE_CONFIG_DIR` pointing
//! somewhere else, a pricing table that never downloaded, hooks installed
//! against a binary that has since moved.
//!
//! So this prints them. One line per check, worst news first within a section,
//! and a suggested fix attached to anything that is not fine — a diagnosis with
//! no next step just moves the question along.
//!
//! It is deliberately *not* the hooks panel with more in it. [`cctop_core::hook`]
//! already answers "are the agents reporting", and that answer is quoted here
//! whole rather than reimplemented; the rest of these checks have never had a
//! home.

mod parsers;

use cctop_core::config;
use cctop_core::pricing::Provider;
use cctop_core::util::plural;
use std::io::IsTerminal;
use std::path::Path;

/// How bad a finding is.
///
/// The distinction that matters is the last one: `Fail` means cctop will do
/// something visibly wrong — miss sessions, price them at zero, drop a machine
/// you asked for. Everything a user might reasonably choose to live without is
/// a `Warn`, so that a clean run means clean rather than merely quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

impl Level {
    fn glyph(self) -> &'static str {
        match self {
            Level::Ok => "✓",
            Level::Warn => "!",
            Level::Fail => "✗",
        }
    }

    /// ANSI colour, or nothing when the output is not a terminal — doctor
    /// output gets pasted into issues, and escape codes there help nobody.
    fn colour(self, tty: bool) -> &'static str {
        match (tty, self) {
            (false, _) => "",
            (true, Level::Ok) => "\x1b[32m",
            (true, Level::Warn) => "\x1b[33m",
            (true, Level::Fail) => "\x1b[31m",
        }
    }
}

/// One finding: what was checked, what was found, and what to do about it.
pub struct Check {
    pub level: Level,
    pub label: String,
    pub detail: String,
    /// Shown indented under a `Warn` or `Fail`. `None` for anything that needs
    /// no action, which is every `Ok` and the handful of findings that are
    /// merely worth knowing.
    pub fix: Option<String>,
}

fn ok(label: impl Into<String>, detail: impl Into<String>) -> Check {
    Check {
        level: Level::Ok,
        label: label.into(),
        detail: detail.into(),
        fix: None,
    }
}

fn warn(label: impl Into<String>, detail: impl Into<String>, fix: &str) -> Check {
    Check {
        level: Level::Warn,
        label: label.into(),
        detail: detail.into(),
        fix: Some(fix.to_string()),
    }
}

fn fail(label: impl Into<String>, detail: impl Into<String>, fix: &str) -> Check {
    Check {
        level: Level::Fail,
        label: label.into(),
        detail: detail.into(),
        fix: Some(fix.to_string()),
    }
}

/// A titled group of findings.
pub struct Section {
    pub title: &'static str,
    pub checks: Vec<Check>,
}

/// Parse doctor's own arguments.
///
/// Its own, rather than clap's, because `doctor` is intercepted before clap
/// ever runs — cctop takes no positionals, so a subcommand cannot be declared
/// there. Unknown flags are refused rather than ignored: a mistyped `--hosts`
/// that silently checked nothing would be read as "the remote is fine".
fn parse_args(args: &[String]) -> Result<Vec<String>, String> {
    let mut hosts = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.split_once('=') {
            Some(("--host", value)) => hosts.push(value.to_string()),
            _ if arg == "--host" => match rest.next() {
                Some(value) => hosts.push(value.clone()),
                None => return Err("--host needs a value".into()),
            },
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }
    Ok(hosts)
}

/// Run every check and print the report. The return value is the exit code.
///
/// `--host` specs are checked by actually reading them: the ssh path has more
/// ways to fail than the rest of cctop put together, and the only honest test
/// of it is to make the round trip.
pub fn run(args: &[String]) -> i32 {
    let hosts = match parse_args(args) {
        Ok(hosts) => hosts,
        Err(why) => {
            eprintln!("cctop doctor: {why}");
            eprintln!("usage: cctop doctor [--host [user@]host[:command]]…");
            return 2;
        }
    };
    let hosts = &hosts;
    let sections = vec![
        cctop_itself(),
        environment(),
        sources(),
        pricing(),
        parsers(),
        cache(),
        archive(),
        secrets(),
        hooks(),
        typing(),
        remotes(hosts),
        fleet(),
    ];

    let tty = std::io::stdout().is_terminal();
    let reset = if tty { "\x1b[0m" } else { "" };

    for section in &sections {
        if section.checks.is_empty() {
            continue;
        }
        println!("\n{}", section.title);
        for check in &section.checks {
            // An empty label means the detail is already a whole sentence and
            // should not be squeezed into a column — the hooks report writes
            // that way, and chopping its lines in two to fill a label misaligns
            // every one of them.
            match check.label.is_empty() {
                true => println!(
                    "  {}{}{reset} {}",
                    check.level.colour(tty),
                    check.level.glyph(),
                    check.detail
                ),
                false => println!(
                    "  {}{}{reset} {:<22} {}",
                    check.level.colour(tty),
                    check.level.glyph(),
                    check.label,
                    check.detail
                ),
            }
            if let Some(fix) = &check.fix {
                println!("      → {fix}");
            }
        }
    }

    let counts = |want: Level| {
        sections
            .iter()
            .flat_map(|s| &s.checks)
            .filter(|c| c.level == want)
            .count()
    };
    let (warns, fails) = (counts(Level::Warn), counts(Level::Fail));
    println!();
    match (fails, warns) {
        (0, 0) => println!("All checks passed."),
        (0, w) => println!("{w} warning(s). Nothing is broken."),
        (f, w) => println!("{f} problem(s), {w} warning(s)."),
    }

    // Non-zero only for `Fail`. A warning is a thing someone chose not to set
    // up, and a doctor that exits non-zero for those cannot be used in a script
    // to mean "is this installation sound".
    i32::from(fails > 0)
}

/// Ordered by severity, so a caller can take the worst of a set.
impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Level {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        fn rank(l: Level) -> u8 {
            match l {
                Level::Ok => 0,
                Level::Warn => 1,
                Level::Fail => 2,
            }
        }
        rank(*self).cmp(&rank(*other))
    }
}

// ---------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------

fn cctop_itself() -> Section {
    let mut checks = vec![ok("version", cctop_core::update::current_version())];

    checks.push(match std::env::current_exe() {
        Ok(path) => ok("binary", path.display().to_string()),
        // Not fatal — everything except the hook installer works fine without
        // knowing where the binary is — but it is the first thing to know when
        // hooks turn out to point somewhere unexpected.
        Err(e) => warn(
            "binary",
            format!("could not resolve this executable's path: {e}"),
            "hook installs record an absolute path, so they may be wrong",
        ),
    });

    // The cached answer only. A doctor that blocks on GitHub to tell you your
    // config is fine has misjudged what it is for. The advice names the route
    // this binary can actually take: a build output refuses `--update`, and a
    // cargo install is cargo's to replace.
    if let Some(latest) = cctop_core::update::cached_latest_version()
        && latest != cctop_core::update::current_version()
    {
        let route = match cctop_core::update::built_by_cargo() {
            true => "cargo install cctop --force",
            false => "cctop --update",
        };
        checks.push(warn("update", format!("v{latest} is available"), route));
    }
    Section {
        title: "cctop",
        checks,
    }
}

/// Environment variables that move where cctop looks.
///
/// Only the ones actually set. These are the single most common reason for "my
/// sessions are missing" — a `CLAUDE_CONFIG_DIR` left over from an experiment
/// sends discovery somewhere with nothing in it, and nothing else on screen
/// would ever mention it.
fn environment() -> Section {
    const VARS: &[&str] = &[
        "CLAUDE_CONFIG_DIR",
        "CODEX_HOME",
        "CURSOR_HOME",
        "GEMINI_DIR",
        "GEMINI_CLI_HOME",
        "DEVIN_SESSIONS_DIR",
        "CHISEL_SESSION_DB",
        "OPENCODE_DATA_DIR",
        "PI_CODING_AGENT_DIR",
        "PI_CODING_AGENT_SESSION_DIR",
        "VIBE_HOME",
        "WINDSURF_USER_DIR",
        "ANTIGRAVITY_DIR",
        "CCTOP_ALL_USERS",
        "CCTOP_HOMES",
        "CCTOP_HOSTS",
        "CCTOP_COLUMNS_HIDE",
        "CCTOP_SETTLE_MS",
    ];
    let mut checks: Vec<Check> = VARS
        .iter()
        .filter_map(|name| {
            let value = std::env::var(name).ok()?;
            Some(ok(*name, value))
        })
        .collect();
    // Not an override but the lack of one, and the one here whose absence
    // makes numbers look wrong rather than missing: see `unzoned_over_ssh`.
    if cctop_core::util::unzoned_over_ssh().is_some() {
        checks.push(warn(
            "TZ",
            "unset over ssh, and this machine's clock is UTC: \"today\" and \"this hour\" \
             are cut at UTC midnight, not yours",
            "export TZ=<your zone, e.g. Pacific/Auckland> in the shell rc on this machine",
        ));
    }
    Section {
        title: "Environment overrides",
        checks,
    }
}

/// The daily archive: for a machine where only `cctop serve` runs, this is where
/// what it did is seen.
fn archive() -> Section {
    let settings = cctop_core::settings::Settings::load();
    let mut checks = Vec::new();
    if settings.auto_archive == Some(true) {
        let lines = cctop_core::archive::auto::lines();
        checks.extend(lines.into_iter().map(|(line, bad)| Check {
            level: if bad { Level::Warn } else { Level::Ok },
            label: String::new(),
            detail: line,
            fix: None,
        }));
        if checks.is_empty() {
            checks.push(ok("", "No run yet."));
        }
    }
    Section {
        title: "Daily archive",
        checks,
    }
}

/// Where one harness keeps the sessions cctop reads for it.
///
/// A `match` rather than a table beside the report because the thing that
/// goes stale is exactly a hand-written pair: Devin was absent from this list
/// for a release, which meant a machine that only ever ran Devin was told it
/// had no session source at all. The directory per provider is not something
/// both halves of a pair can disagree about when only one of them is written.
pub(crate) fn sessions_root(provider: Provider) -> std::path::PathBuf {
    match provider {
        Provider::Claude => config::CLAUDE_PROJECTS_ROOT.clone(),
        Provider::Codex => config::CODEX_SESSIONS_ROOT.clone(),
        Provider::Cursor => config::CURSOR_PROJECTS_ROOT.clone(),
        Provider::Devin => config::DEVIN_CLI_DIR.clone(),
        Provider::Gemini => config::GEMINI_CHATS_ROOT.clone(),
        Provider::OpenCode => config::OPENCODE_DATA_DIR.clone(),
        Provider::Pi => config::PI_SESSIONS_ROOT.clone(),
        Provider::Vibe => config::VIBE_SESSIONS_ROOT.clone(),
        Provider::Windsurf => config::WINDSURF_USER_DIR.clone(),
        Provider::Antigravity => config::ANTIGRAVITY_DIR.clone(),
    }
}

/// Where each harness's sessions live, and how many were found.
///
/// A directory that is missing is reported as such rather than as zero
/// sessions: not having Windsurf installed is not a fault, and the two need to
/// look different or every report has five red lines in it.
fn sources() -> Section {
    let sessions = cctop_core::session::list_all();
    let mut checks: Vec<Check> = Provider::ALL
        .into_iter()
        .map(|provider| {
            let name = provider.display_name();
            let root = sessions_root(provider);
            let found = sessions.iter().filter(|s| s.provider == provider).count();
            // Sessions can come from another user's home while this one has no
            // such directory at all, which is the ordinary case for root.
            match (config::dir_exists(&root) || found > 0, found) {
                (false, _) => ok(name, format!("not installed ({})", root.display())),
                (true, 0) => warn(
                    name,
                    format!(
                        "directory exists but holds no sessions ({})",
                        root.display()
                    ),
                    "if that is wrong, check the environment overrides above",
                ),
                (true, n) => ok(name, format!("{n} session(s)")),
            }
        })
        .collect();

    let others = &*config::OTHER_HOMES;
    if !others.is_empty() {
        let names: Vec<&str> = others.iter().map(|o| o.user.as_str()).collect();
        checks.push(ok(
            "all users",
            format!(
                "also reading {} other home(s): {}",
                names.len(),
                names.join(", ")
            ),
        ));
    }

    if sessions.is_empty() {
        checks.push(warn(
            "total",
            "no sessions found in any harness",
            "run an agent once, then try again — cctop reads what they leave on disk",
        ));
    } else {
        let running = sessions.iter().filter(|s| s.is_running()).count();
        checks.push(ok(
            "total",
            format!("{} session(s), {running} running now", sessions.len()),
        ));
    }
    Section {
        title: "Session sources",
        checks,
    }
}

/// Whether costs will be real numbers.
///
/// The failure this exists for is silent: with no table and no cache every
/// session prices at `$0.00`, which looks like a well-behaved free plan rather
/// than like a missing download.
///
/// The check *is* the load. Nothing has loaded pricing by the time doctor runs
/// — only the interactive path does that — so asking [`cctop_core::pricing`] whether
/// a table is installed would report "no" every time and say nothing about
/// whether one could be. Reading the cache is both the question and the answer.
fn pricing() -> Section {
    let path: &Path = &config::PRICING_CACHE_FILE;
    let fresh = cctop_core::pricing::load_cached_pricing();
    let loaded = cctop_core::pricing::pricing_epoch() != 0;
    let age = cache_age_secs(path);

    let checks = vec![match (loaded, fresh, age) {
        (true, true, _) => ok("LiteLLM table", "cached and fresh"),
        (true, false, Some(secs)) => warn(
            "LiteLLM table",
            format!(
                "cached but {} old",
                cctop_core::util::long_duration((secs * 1000) as i64)
            ),
            "the next interactive run refreshes it; \
             costs use the stale rates until then",
        ),
        (true, false, None) => ok("LiteLLM table", "loaded"),
        (false, _, _) => fail(
            "LiteLLM table",
            format!("no usable pricing cache at {}", path.display()),
            "check network access to raw.githubusercontent.com; until it downloads, \
             models outside the built-in tables price at $0.00, \
             which is indistinguishable from a free plan",
        ),
    }];
    Section {
        title: "Pricing",
        checks,
    }
}

/// Whether the parsers read what the harnesses wrote — see [`parsers`].
///
/// After [`pricing`] and because of it: that check is what loads the rate
/// table, and every figure judged here was priced against whatever it found.
/// The walk is the ordinary cached one, so on a machine that has run cctop it
/// costs what `cctop --list` does; it is saved afterwards for the same reason
/// `--list` saves it, so the next run of anything starts warm.
fn parsers() -> Section {
    let mut loader = cctop_core::loader::Loader::new();
    let sessions = loader.load(cctop_core::pricing::Plan::Retail);
    let data: Vec<_> = sessions
        .iter()
        .map(|s| loader.store().session_data(s))
        .collect();
    loader.store().save();
    parsers::section(&sessions, &data)
}

/// The extraction cache: where it is, how big, and whether it can be written.
///
/// Writability is a real `Fail`. cctop still works without it, but it re-parses
/// every transcript on every launch, which on a corpus of any size is the
/// difference between a second and a minute.
fn cache() -> Section {
    let dir: &Path = &config::CACHE_DIR;
    let mut checks = Vec::new();

    match writable(dir) {
        Ok(()) => checks.push(ok("directory", dir.display().to_string())),
        Err(e) => checks.push(fail(
            "directory",
            format!("{} is not writable: {e}", dir.display()),
            "without it every transcript is re-parsed on each launch",
        )),
    }

    let bytes = dir_size(dir);
    if bytes > 0 {
        checks.push(ok("size", cctop_core::util::compact_bytes(bytes)));
    }
    Section {
        title: "Cache",
        checks,
    }
}

/// Where the tokens are kept, and whether they can be read.
///
/// Looked at, never changed: a plain-text token still in the config is
/// reported rather than moved, since the doctor is what someone runs to find
/// out what state things are in. Every value is shown redacted — doctor
/// output is meant to be pasted into an issue.
fn secrets() -> Section {
    use cctop_core::secrets::{Store, redact};
    let store = Store::current();
    let status = store.status();
    let at = |p: &Path| cctop_core::util::tildify(&p.to_string_lossy());
    let wide = |mode: u32| mode & 0o077 != 0;
    let mut checks = vec![ok(
        "kept in",
        format!("{}, key {}", at(&store.enc), at(&store.key)),
    )];

    checks.push(match status.key_mode {
        None if status.enc_mode.is_some() => fail(
            "key",
            format!("{} is missing", at(&store.key)),
            "the saved tokens cannot be read without it; add them again",
        ),
        None => ok("key", "none yet · made with the first token saved"),
        Some(mode) if wide(mode) => warn(
            "key",
            format!("{} is mode {mode:o}, readable by others", at(&store.key)),
            &format!("chmod 600 {}", at(&store.key)),
        ),
        Some(_) => ok("key", "present, owner-only"),
    });

    match &status.sealed {
        Ok(sealed) => {
            checks.push(match status.enc_mode {
                None => ok("tokens", "none saved"),
                Some(mode) if wide(mode) => warn(
                    "tokens",
                    format!("{} is mode {mode:o}", at(&store.enc)),
                    &format!("chmod 600 {}", at(&store.enc)),
                ),
                Some(_) => ok(
                    "tokens",
                    format!("{} encrypted", plural(sealed.len(), "token")),
                ),
            });
            for (key, value) in sealed {
                checks.push(ok(format!("  {key}"), redact(value)));
            }
        }
        Err(why) => checks.push(fail(
            "tokens",
            format!("{} does not open: {why}", at(&store.enc)),
            "add the tokens again; the old file is moved aside then, and kept",
        )),
    }

    if !status.machine_id {
        checks.push(warn(
            "machine id",
            "no /etc/machine-id, so the key alone opens the file",
            "the two files copied together would open on another machine",
        ));
    }

    if !status.plaintext.is_empty() {
        let found: Vec<String> = status
            .plaintext
            .iter()
            .map(|(key, value)| format!("{key} {}", redact(value)))
            .collect();
        checks.push(warn(
            "plain text",
            format!("in {}: {}", at(&store.config), found.join(", ")),
            match status.sealed {
                Ok(_) => "start cctop: it moves them into the encrypted file",
                Err(_) => "left there while the encrypted file does not open",
            },
        ));
    }
    Section {
        title: "Secrets",
        checks,
    }
}

/// The hooks report, quoted from the module that owns it.
///
/// `cctop_core::hook::status` already decides what is wrong with an install and how
/// to say it; restating that here would give two answers to one question. Only
/// the severity is added, and conservatively — an uninstalled hook is a feature
/// someone has not turned on.
fn hooks() -> Section {
    let cwd = std::env::current_dir().ok();
    let checks = cctop_core::hook::status(cwd.as_deref(), None)
        .lines()
        .into_iter()
        .map(|(text, problem)| {
            // The listener is the socket the *UI* binds to receive events.
            // doctor is not the UI, so its absence here is a tautology rather
            // than a finding — reporting it as one sends people to reinstall
            // hooks that were never the problem.
            if text.starts_with("Listener") {
                return Check {
                    level: Level::Ok,
                    label: String::new(),
                    detail: "Listener: only runs inside the cctop UI, so not expected here".into(),
                    fix: None,
                };
            }
            Check {
                level: if problem { Level::Warn } else { Level::Ok },
                label: String::new(),
                detail: text,
                fix: problem.then(|| "cctop --install-hooks".to_string()),
            }
        })
        .collect();
    Section {
        title: "Agent hooks",
        checks,
    }
}

/// What `s` and `a` can reach on this machine.
///
/// Three backends with three different preconditions, none of which announces
/// itself: the answer to "why does `s` do nothing" is always one of these lines
/// and has never been printable before.
fn typing() -> Section {
    let mut checks = vec![
        match alias_installed() {
            true => ok(
                "shell aliases",
                "installed; agents started from a shell run under cctop",
            ),
            false => warn(
                "shell aliases",
                "not installed",
                "cctop --install-alias — or start agents as `cctop claude`; \
                 this is what lets `s` and `a` reach a session",
            ),
        },
        mux_check(),
    ];

    checks.extend(tiocsti_check());

    Section {
        title: "Typing into sessions",
        checks,
    }
}

/// cctop's own rmux daemon, which every tab's agent lives in.
///
/// Built in, so there is nothing to install and nothing to warn about: the
/// line says where it is and how much it holds. No daemon is not a problem —
/// one starts with the first tab and ends with the last agent.
fn mux_check() -> Check {
    let socket = match cctop_core::mux::socket() {
        Ok(socket) => socket,
        Err(why) => return fail("rmux", why, "set XDG_RUNTIME_DIR to a shorter directory"),
    };
    let mut check = match cctop_core::mux::status() {
        Some(status) => ok(
            "rmux",
            format!(
                "built in (rmux {}); {} at {}",
                status.version,
                plural(status.sessions, "agent session"),
                socket.display()
            ),
        ),
        None => ok(
            "rmux",
            format!(
                "built in; not running — it starts with the first tab, at {}",
                socket.display()
            ),
        ),
    };
    // Agents an older cctop left in the user's own rmux are still running
    // there, and this cctop does not look: it never touches another daemon.
    // Only said where there is an `rmux` to have left them in, and found on
    // PATH rather than run, since nothing here starts an `rmux`.
    if cctop_core::shim::is_command("rmux") {
        check.fix = Some(
            "agents cctop 0.31 or older started are still in your own rmux, and not \
             shown here: `rmux ls` lists them, `rmux attach -t <name>` reaches one"
                .into(),
        );
    }
    check
}

/// The `TIOCSTI` backend's availability.
fn tiocsti_check() -> Option<Check> {
    Some(match is_root() {
        true => ok(
            "TIOCSTI",
            "running as root; sessions in plain terminals can be typed into",
        ),
        false => ok(
            "TIOCSTI",
            "unavailable (not root) — the last-resort backend only, \
             and not needed if the aliases above are installed",
        ),
    })
}

/// Actually read every configured host.
///
/// The only check here that does real work, and the one most worth doing: ssh
/// has more ways to fail than everything above put together — a key that needs
/// a passphrase, a cctop that a non-interactive shell cannot find, a host that
/// no longer resolves — and none of them are visible until the table stays
/// empty. Failing outright is right: these were asked for by name.
fn remotes(hosts: &[String]) -> Section {
    let checks = cctop_core::fleet::Host::collect(hosts)
        .iter()
        .map(|host| match host.poll() {
            cctop_core::fleet::Snapshot::Rows(rows) => {
                let mut read = format!("{} session(s) via `{}`", rows.len(), host.command);
                // Rows from a harness this build does not know are left out of
                // the table; said here so a quiet machine is not mistaken for
                // an idle one.
                let dropped = cctop_core::fleet::unknown_harness(&host.target);
                if dropped > 0 {
                    read.push_str(&format!(
                        " (+{dropped} from a harness this cctop does not know)"
                    ));
                }
                // A host that reads fine but runs an older cctop is the case the
                // table used to be silent about, so doctor names the version.
                let probe = host.probe();
                let theirs = match &probe {
                    cctop_core::fleet::Probe::Version(v) => format!(", cctop {v}"),
                    _ => String::new(),
                };
                let local = cctop_core::update::current_version();
                match cctop_core::fleet::skew(&probe, local) {
                    Some(cctop_core::fleet::Skew::Older(_)) => warn(
                        host.target.clone(),
                        format!("{read}{theirs}, older than this {local}"),
                        "update it there with `cctop --update`, or from a remote row's menu",
                    ),
                    Some(cctop_core::fleet::Skew::Newer(_)) => warn(
                        host.target.clone(),
                        format!("{read}{theirs}, newer than this {local}"),
                        "this machine's cctop is behind: run `cctop --update` here",
                    ),
                    _ if dropped > 0 => warn(
                        host.target.clone(),
                        format!("{read}{theirs}"),
                        "this machine's cctop does not know a harness that one runs: \
                         run `cctop --update` here",
                    ),
                    _ => ok(host.target.clone(), format!("{read}{theirs}")),
                }
            }
            cctop_core::fleet::Snapshot::Failed(why) => {
                fail(host.target.clone(), why.clone(), remote_hint(&why))
            }
        })
        .collect();
    Section {
        title: "Remote hosts",
        checks,
    }
}

/// The other machines on this machine's Cloudflare account.
///
/// The question this answers is the one the doctor was written for: "the
/// other machine never appeared". A machine that is missing is either not on
/// the account, or on it and unreadable, and the two need different fixes —
/// which is why the account's tunnels are listed rather than only the
/// siblings that answered.
///
/// No account, or an account whose tunnels cannot be listed, means there is
/// nothing to check and nothing to call: the first is a thing to set up, and
/// the second is said as it is.
fn fleet() -> Section {
    let mut checks = Vec::new();
    let (peers, skipped) = match cctop_core::peer::fleet() {
        Ok(found) => found,
        Err(cctop_core::peer::FleetError::NoAccount) => {
            checks.push(ok(
                "account",
                "not connected — no other machine can appear in this table",
            ));
            return Section {
                title: "Cloudflare fleet",
                checks,
            };
        }
        Err(cctop_core::peer::FleetError::List(why)) => {
            checks.push(fail(
                "account",
                why,
                "the account is connected but its tunnels could not be listed — \
                 check the API token's permissions",
            ));
            return Section {
                title: "Cloudflare fleet",
                checks,
            };
        }
    };

    checks.push(ok(
        "account",
        format!(
            "{} machine(s) on it, besides this one",
            peers.len() + skipped.len()
        ),
    ));

    for peer in &peers {
        let name = peer.machine.clone();
        match peer.poll() {
            cctop_core::fleet::Snapshot::Rows(rows) => {
                let dropped = cctop_core::fleet::unknown_harness(&name);
                let read = match dropped {
                    0 => format!("{} session(s)", rows.len()),
                    n => format!(
                        "{} session(s) (+{n} from a harness this cctop does not know)",
                        rows.len()
                    ),
                };
                let theirs = match peer.version() {
                    Some(v) => format!(", cctop {v}"),
                    None => String::new(),
                };
                checks.push(ok(name, format!("{read}{theirs}")));
            }
            // A machine that is asleep is a state, not a fault: it is what a
            // closed laptop looks like, and a doctor that failed on it could
            // not be used in a script to mean "is this installation sound".
            cctop_core::fleet::Snapshot::Failed(why) if is_asleep(&why) => {
                checks.push(warn(name, why.clone(), fleet_hint(&why)));
            }
            cctop_core::fleet::Snapshot::Failed(why) => {
                checks.push(fail(name, why.clone(), fleet_hint(&why)));
            }
        }
    }

    // A tunnel that names a cctop and could not be read is a machine that
    // never appears at all — not even as a dot in the footer, since nothing
    // ever heard of it. Naming it is the whole point of this section.
    for gone in &skipped {
        checks.push(fail(gone.name.clone(), gone.why.clone(), FLEET_FIX));
    }

    Section {
        title: "Cloudflare fleet",
        checks,
    }
}

/// Whether a machine on the account is asleep rather than broken.
///
/// The tunnel with no connector is what a closed laptop looks like from
/// here: the machine is fine, it is just not running cctop right now. That
/// is a state, and the doctor's rule is that a state is not a failure.
fn is_asleep(why: &str) -> bool {
    why.contains("no connector")
}

/// The fix to suggest for a machine on the account that did not answer.
fn fleet_hint(why: &str) -> &'static str {
    let lower = why.to_ascii_lowercase();
    if lower.contains("no connector") {
        return "its tunnel has no connector: cctop is not serving on that machine — \
                run `cctop serve --tunnel` there, or press B then t in its dashboard";
    }
    if lower.contains("403") || lower.contains("forbidden") {
        return "the tunnel token was refused: run `cctop tunnel setup --browser` \
                there again so both machines hold the same account";
    }
    if lower.contains("timed out") || lower.contains("could not reach") {
        return "its page did not answer: check that cctop is serving on that machine";
    }
    "run `cctop doctor` on that machine: it says what its own side is doing"
}

/// The fix for a tunnel that names a cctop and could not be read at all.
const FLEET_FIX: &str = "run `cctop tunnel setup --browser` on that machine, \
                         then `cctop tunnel remove` and set it up again if its \
                         tunnel is still misconfigured";

/// The fix to suggest for one host's failure.
///
/// Matched on ssh's own words rather than given one generic line, because the
/// generic line is wrong most of the time and a wrong suggestion costs more
/// than none: pointing someone at their `PATH` when the hostname did not
/// resolve sends them to edit a file that was never involved.
fn remote_hint(why: &str) -> &'static str {
    // First: the rest of the sentence says "no such file" of ssh, not cctop.
    if why.starts_with(cctop_core::fleet::NO_SSH) {
        return "there is no ssh client on this machine; install one (openssh-client)";
    }
    let lower = why.to_ascii_lowercase();
    if lower.contains("not found") || lower.contains("no such file") {
        return "a non-interactive ssh gets a different PATH than a login shell; \
                name the binary with --host host:/path/to/cctop";
    }
    if lower.contains("permission denied") || lower.contains("publickey") {
        return "ssh runs with BatchMode=yes, so a key that needs a passphrase \
                cannot be used; add it to an agent or use one without";
    }
    if lower.contains("resolve") || lower.contains("timed out") || lower.contains("refused") {
        return "cctop passes the target to ssh unchanged — if `ssh <host>` does not \
                work by hand, it will not work here either";
    }
    if lower.contains("host key") || lower.contains("known_hosts") {
        return "BatchMode=yes will not accept a new host key; \
                ssh to it once by hand first";
    }
    "run the same command by hand to see it in full: ssh <host> cctop --json"
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

/// Seconds since a file was last written, or `None` if it is not there.
fn cache_age_secs(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(modified.elapsed().ok()?.as_secs())
}

/// Prove the directory can be written, by writing.
///
/// A permissions check would be a guess: the directory may not exist yet, may
/// be on a read-only mount, or may be owned by the root that ran cctop once.
/// Creating and removing a file answers all three at once.
fn writable(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let probe = dir.join(format!(".cctop-doctor-{}", std::process::id()));
    std::fs::write(&probe, b"").map_err(|e| e.to_string())?;
    std::fs::remove_file(&probe).map_err(|e| e.to_string())
}

/// Bytes held by a directory, one level deep.
///
/// The cache is flat, so recursing would only add a way to spend a long time in
/// a directory someone has pointed at their home by mistake.
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Whether a shell startup file carries cctop's managed block.
///
/// Duplicated from [`cctop_core::alias`] rather than exported: that one is private
/// because nothing outside the module had a reason to ask, and the marker is
/// the stable part of the contract in any case.
fn alias_installed() -> bool {
    let home = &*config::HOME;
    let fish = home.join(".config/fish/conf.d/cctop.fish");
    if fish.is_file() {
        return true;
    }
    [".zshrc", ".bashrc"].iter().any(|name| {
        std::fs::read_to_string(home.join(name)).is_ok_and(|t| t.contains("# >>> cctop >>>"))
    })
}

fn is_root() -> bool {
    // SAFETY: `geteuid` reads a field of the calling process and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exit code is the whole contract for anything scripting this: zero
    /// means sound, and a warning is not unsound. A doctor that failed on "you
    /// have not installed the optional thing" could not be used in CI.
    #[test]
    fn only_a_real_problem_is_worth_a_non_zero_exit() {
        assert!(Level::Fail > Level::Warn);
        assert!(Level::Warn > Level::Ok);
    }

    /// A wrong suggestion costs more than none — it sends someone to edit a
    /// file that was never involved. Each of ssh's common refusals has a
    /// different cause and has to get its own.
    #[test]
    fn each_ssh_failure_gets_the_fix_that_matches_it() {
        let hint = |why: &str| remote_hint(why);
        assert!(hint("bash: cctop: command not found").contains("PATH"));
        assert!(hint("could not run ssh: No such file or directory").contains("ssh client"));
        assert!(hint("Permission denied (publickey).").contains("passphrase"));
        assert!(
            hint("ssh: Could not resolve hostname box: Name or service not known")
                .contains("by hand")
        );
        assert!(hint("Host key verification failed.").contains("host key"));
        // Anything unrecognised still says something actionable rather than
        // repeating the error back.
        assert!(hint("something new and strange").contains("ssh <host> cctop --json"));
    }

    #[test]
    fn a_missing_file_has_no_age_and_a_written_one_does() {
        let dir = std::env::temp_dir().join(format!("cctop-doctor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        assert!(cache_age_secs(&dir.join("absent")).is_none());

        let file = dir.join("present");
        std::fs::write(&file, b"x").expect("write");
        assert!(cache_age_secs(&file).is_some());

        // And the writability probe leaves nothing behind, which matters
        // because it runs against the user's real cache directory.
        assert!(writable(&dir).is_ok());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(dir_size(&dir), 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    /// An unwritable cache is the one storage fault worth failing on, so the
    /// probe has to actually report it rather than assume the happy path.
    #[test]
    fn an_unwritable_directory_is_reported() {
        // A path whose parent is a *file* cannot be created, on every platform,
        // which is the portable way to ask for a directory that will not work.
        let file = std::env::temp_dir().join(format!("cctop-doctor-file-{}", std::process::id()));
        std::fs::write(&file, b"x").expect("write");
        assert!(writable(&file.join("under-a-file")).is_err());
        std::fs::remove_file(&file).ok();
    }
}
