//! Starting an agent, resuming one, and attaching to one already running.
//!
//! All three end in the same place — a pane in a tab — and differ only in what
//! they decide first: whether the multiplexer owns the process, whether a
//! session id is being resumed, and whether the user must be asked to install
//! rmux before any of it can happen. Keeping them together is what stops those
//! decisions from being made three slightly different ways.

use super::*;

/// Everything [`App::open_tab`] needs beyond the command itself.
///
/// A struct rather than six more parameters: they had already outgrown a
/// readable call, and at a call site `verb: "Attached to"` says what the
/// fifth positional string never did.
struct NewTab<'a> {
    cwd: Option<std::path::PathBuf>,
    /// The thing being opened, as a status message would name it.
    what: &'a str,
    own: tabs::Own,
    /// What happened, for the status line: resumed, reattached, attached.
    verb: &'a str,
    /// The session this pane resumes, when it resumes one.
    resumed: Option<String>,
    /// What to call the tab, when the command would call it badly.
    ///
    /// A launch is its command — a `claude` tab is called `claude`, which is
    /// both true and short. A *resume* is not: its command carries the session
    /// id, and `claude --resume 4ebf1ab4-2ef8-4fb2-a7d5-d445b5026dc9` is 45
    /// characters of tab bar whose only variable part is a uuid nobody reads.
    /// The caller that knows which session this is passes its name instead.
    label: Option<String>,
    /// The account this pane runs as, when it is one cctop chose — so the pane
    /// border reports that account's limits rather than the default's.
    profile: Option<String>,
    /// How the tab reaches another machine, when it is opened on one.
    transport: Option<cctop_core::reach::Transport>,
}

/// How much of a session's name a resumed tab's label carries.
///
/// The bar elides labels itself once it is crowded, but only then — with two
/// tabs open there is room for a whole title, and a title can be a sentence.
/// This is the point past which a tab name stops identifying the session and
/// starts being its own paragraph.
pub(super) const TAB_LABEL_CHARS: usize = 24;

/// How long a freshly launched agent is given before a handoff brief is typed
/// at it.
///
/// Only reached by a harness that takes no opening prompt on its command line —
/// everything in [`handoff::opening_argv`](cctop_core::handoff::opening_argv) is
/// handed the brief as an argument instead, because no delay is long enough to
/// win that race reliably. Too short and the line is lost; too long and the user
/// is left looking at an idle agent wondering whether the handoff worked.
const HANDOFF_SETTLE: Duration = Duration::from_secs(3);

/// How long a restart asked for mid-turn waits for the key to be pressed again.
///
/// Long enough to read the status line that asks, short enough that a press
/// much later is a new request, and is asked about again.
pub(super) const RESTART_ARM: Duration = Duration::from_secs(4);

/// What became of one restart: a single one says it, a bulk one counts it.
///
/// Each variant carries the tab's name, or the whole sentence where the reason
/// is more than which tab it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Restart {
    Done(String),
    /// Mid-turn, and left running.
    Working(String),
    /// No session row claims the agent yet, so there is nothing to resume.
    NoSession(String),
    /// Refused before anything was stopped.
    Declined(String),
    /// Stopped, or tried to be, and then something went wrong.
    Failed(String),
}

impl Restart {
    /// The status line for a restart asked for on its own.
    pub(super) fn sentence(&self) -> String {
        match self {
            Restart::Done(label) => format!("Restarted {label}"),
            Restart::Working(label) => {
                format!("{label} is mid-turn — Alt+Shift+R again to restart it anyway")
            }
            Restart::NoSession(label) => {
                format!("No session found for {label} yet — nothing to resume it onto")
            }
            Restart::Declined(why) | Restart::Failed(why) => why.clone(),
        }
    }
}

/// The command that resumes `session`, under the account its transcript lives
/// in, and that account.
///
/// Under that account and not whatever the launcher last chose. For Codex this
/// is the difference between resuming and not: a session id under
/// `~/.codex-work` does not exist under `~/.codex`, so `codex resume <id>` would
/// start a blank session and report nothing wrong. The row already knows which
/// account it came from — `Session::profile` is stamped from the transcript
/// path.
fn resume_under_profile(
    session: &Session,
) -> Option<(Vec<String>, Option<&'static cctop_core::config::Profile>)> {
    let argv = session.resume_argv()?;
    let profile = session
        .profile
        .as_deref()
        .and_then(|name| cctop_core::config::profile_named(session.provider, name));
    let argv = match profile {
        Some(profile) => cctop_core::config::argv_under_profile(argv, profile),
        None => argv,
    };
    Some((argv, profile))
}

impl App {
    /// Open the launcher, remembering where the pick should go and which
    /// directory it should start in.
    pub fn launch_prompt(&mut self, into: LaunchInto) {
        if matches!(into, LaunchInto::Split { .. }) && self.active_tab().is_none() {
            self.set_status("Nothing to split — open a tab first");
            return;
        }
        self.launch_into = into;
        self.launch_cursor = 0;
        // A split lands next to an agent already working somewhere; a fresh tab
        // starts where cctop itself was invoked. The selected dashboard row is
        // for inspecting or resuming that session, not an implicit cwd switch.
        self.launch_cwd = match into {
            LaunchInto::Split { .. } => self.launch_cwd.clone(),
            LaunchInto::Tab => self.launch_root.clone(),
        };
        // A host goes the same way: a split stays beside its tab's work, which
        // may be on a host; a fresh tab starts on this machine.
        if into == LaunchInto::Tab {
            self.launch_remote = self.selected_remote_project();
        }
        // What is offered depends on the machine: a row on another one offers
        // what that machine has, which may be an agent this one lacks, and
        // starts the ones both have there. A `--host` may never have been
        // asked, so it is now; the offer is rebuilt when it says.
        if let Some(target) = self.launch_remote.as_ref().filter(|t| !t.peer) {
            let host = target.host.clone();
            self.preconnect(&host, true);
        }
        if let Some(target) = self.launch_remote.as_ref().filter(|t| t.peer) {
            let host = target.host.clone();
            self.ask_peer_agents(&host);
        }
        self.load_recent();
        self.launch_offer.clear();
        self.refresh_launch_offer(true);
        if self.launch_offer.is_empty() {
            self.set_status("No agent found in PATH, and $SHELL is not set");
            return;
        }
        self.mode = Mode::Launch;
    }

    /// Rebuild the launcher's offer for the location it is aimed at, keeping
    /// the cursor on the same command.
    ///
    /// What is offered depends on the machine: an ssh host's own agents are
    /// started there, and a host that has one this machine does not is the
    /// only way to start it at all. The list arrives after the launcher opens
    /// — a connect and a round trip later — so it is rebuilt when it does.
    /// The cursor follows what it was on rather than its index, since the rows
    /// before it can have changed: a list that reshuffles under a cursor makes
    /// Enter start something other than the row highlighted.
    ///
    /// `reseed` drops a cursor that has no row any more to the first one; a
    /// rebuild from an answer keeps it, because an agent that went missing
    /// from the host should not move the cursor off what the user picked.
    pub(super) fn refresh_launch_offer(&mut self, reseed: bool) {
        // A handoff's list is (agent, account) pairs, not what is installed:
        // rebuilding it from the machine would throw the handoff away. Its
        // rows are a handed-over session's whole point, and `c` only detours
        // through the location field on the way back to them.
        if self
            .launch_offer
            .iter()
            .any(|c| matches!(c, tabs::Choice::Handoff(_)))
        {
            return;
        }
        let (also, here) = match &self.launch_remote {
            None => (Vec::new(), true),
            Some(target) if target.peer => match self.peer_agents.get(&target.host) {
                Some(Some(Ok(there))) => (there.names.clone(), false),
                // Not known: this machine's, with a line saying whose they
                // are ([`App::peer_note`]).
                _ => (Vec::new(), true),
            },
            Some(target) => (self.remote_agents(&target.host).to_vec(), true),
        };
        let mut offer = tabs::choices(&self.open_rmux(), &also, here);
        if offer.is_empty() {
            return;
        }
        offer.extend(self.recent_choices());
        let was = self.launch_offer.get(self.launch_cursor).map(|c| c.label());
        self.launch_offer = offer;
        self.launch_cursor = match self
            .launch_offer
            .iter()
            .position(|c| Some(c.label()) == was)
        {
            Some(at) => at,
            None if reseed => 0,
            None => self.launch_cursor.min(self.launch_offer.len() - 1),
        };
    }

    /// Where a new agent goes when the launcher is opened on a remote row:
    /// that row's project, on its machine, as `host:path`.
    ///
    /// The one place the selected row does move the launch. A local row is
    /// for inspecting or resuming, and this machine's own directory is the
    /// sensible default. A remote row is the reverse: what you are looking at
    /// is another machine, and an agent beside it is the likelier want — and
    /// one keystroke in the directory field puts it back here.
    ///
    /// An ssh `--host` starts its own agent when it has said it has one, and
    /// `cctop sandbox` here otherwise; a sibling on the
    /// Cloudflare account starts the agent itself, over its tunnel, with no
    /// ssh route needed. Taken unchecked either way, as an offline host is,
    /// and checked in the tab — by the sandbox, or by the sibling.
    fn selected_remote_project(&self) -> Option<location::RemoteTarget> {
        let session = self.selected_session()?;
        let host = &session.remote.as_ref()?.host;
        let peer = match self.reach_of(host).ok()? {
            cctop_core::reach::Reach::Ssh(_) => false,
            cctop_core::reach::Reach::Peer(_) => true,
        };
        let path = match session.label_source.trim() {
            "" => "~".to_string(),
            path => path.to_string(),
        };
        Some(location::RemoteTarget {
            host: host.clone(),
            path,
            resolved: None,
            facts: None,
            problem: None,
            unchecked: Some("the selected row's project".to_string()),
            peer,
        })
    }

    /// Write the selected session's context brief and offer it to a new agent.
    ///
    /// This is the cross-harness counterpart to `R`. Resuming puts the *same*
    /// harness back on the *same* transcript; a handoff carries what the session
    /// was doing across to a different agent entirely, which is the one thing no
    /// harness can do for itself — each one can only read its own transcripts.
    ///
    /// The brief is written before the launcher opens so a failure to write it
    /// is reported instead of starting an agent that then has nothing to read.
    pub(super) fn handoff_selected(&mut self) {
        let Some(session) = self.selected_session().cloned() else {
            return;
        };
        // As for `R`: root would start the new agent as root in their directory.
        if let Some(owner) = &session.owner {
            return self.set_status(cctop_core::inject::not_theirs(owner));
        }
        // Where it can go, asked before anything is written: every (agent,
        // account) pair on this machine but the one the session is on. The
        // page's menu is the same list, so the two pickers never disagree
        // about where a session may be sent.
        let targets = cctop_core::handoff::targets(&session);
        if targets.is_empty() {
            self.set_status(
                "Nowhere to hand this session — no other agent or account on this machine",
            );
            return;
        }
        // The panels already hold the selected session's extraction; a brief
        // built while the row is still loading, or while a subagent row owns the
        // panels, falls back to the header alone rather than to another
        // session's data.
        let data = match self.panel_key == session.key() {
            true => self.panel_data.as_ref(),
            false => None,
        };
        let brief = cctop_core::handoff::build(&session, data);
        let path = match cctop_core::handoff::write(&brief) {
            Ok(path) => path,
            Err(error) => {
                self.set_status(format!("Could not write the handoff brief: {error}"));
                return;
            }
        };
        self.pending_brief = Some(path);
        // The transcript behind that brief, when the session it describes is one
        // another agent can be resumed onto directly. Which agent can is not
        // known until one is picked, so what is held here is the file and the
        // harness it is in — see `fork_pending`.
        self.pending_fork = self.handover_target(&session);
        self.open_handoff(targets);
        // The receiving agent belongs in the directory the work is in, not in
        // `launch_root`, which is where *cctop* was invoked and right for a
        // bare new tab. Here it is only the field's starting value, and `c`
        // still changes it.
        self.launch_cwd = session.work_dir().or_else(|| self.launch_root.clone());
        self.launch_remote = None;
        self.set_status(format!(
            "Handing off {} — pick who takes it",
            brief.summary()
        ));
    }

    /// Open the launcher on a handoff's targets rather than on everything it
    /// could start.
    ///
    /// The ordinary launcher would offer agents still running — reattaching to
    /// one hands it nothing — and the shell, which would be typed a paragraph;
    /// and it picks an account with `p`, which cannot leave out the one the
    /// session is already on. Each line here is an (agent, account) pair, so the
    /// account is chosen where the agent is and the session's own is absent.
    pub(super) fn open_handoff(&mut self, targets: Vec<cctop_core::handoff::Target>) {
        self.launch_offer = targets.into_iter().map(tabs::Choice::Handoff).collect();
        self.launch_into = LaunchInto::Tab;
        self.launch_cursor = 0;
        self.mode = Mode::Launch;
    }

    /// Ask for the branch `F` should fork into a worktree.
    pub(super) fn worktree_prompt(&mut self) {
        match self.fork_point() {
            Ok((base, repo)) => {
                self.worktree_base = base;
                self.worktree_repo = repo;
                self.worktree_input.clear();
                self.mode = Mode::NewWorktree;
            }
            Err(why) => self.set_status(why),
        }
    }

    /// Create the worktree the prompt named, then open the launcher in it.
    ///
    /// The launcher rather than a fixed agent: which harness gets the new
    /// branch is the one thing `F` cannot guess, and the launcher already
    /// knows profiles, rmux naming and `c` to change the directory after all.
    pub(super) fn worktree_create(&mut self) {
        self.mode = Mode::List;
        let branch = self.worktree_input.trim().to_string();
        if branch.is_empty() {
            return;
        }
        let path = match add_worktree(&self.worktree_base, &self.worktree_repo, &branch) {
            Ok(path) => path,
            Err(why) => {
                self.set_status(format!("Could not add worktree: {why}"));
                return;
            }
        };
        self.launch_prompt(LaunchInto::Tab);
        if self.mode == Mode::Launch {
            self.launch_cwd = Some(path);
            self.launch_remote = None;
            self.set_status(format!("Worktree {branch} ready — pick an agent"));
        }
    }

    /// Deliver a brief to the agent it was launched for, once that agent has had
    /// long enough to start reading its keyboard.
    pub(super) fn tick_handoff(&mut self) {
        let Some((pid, line, due)) = self.handoff_send.clone() else {
            return;
        };
        if Instant::now() < due {
            return;
        }
        self.handoff_send = None;
        match cctop_core::inject::send_line(pid, &line) {
            Ok(()) => self.set_status("Handed the brief over"),
            // The brief is on disk either way, so the failure is recoverable by
            // hand — say where it is rather than only that this did not work.
            Err(error) => self.set_status(format!("Could not hand the brief over: {error}")),
        }
    }

    /// Reopen the selected session in a tab of its own.
    ///
    /// This is the one way into a session cctop did not start. `a` shows an
    /// agent's live terminal, but only for the agents cctop hosts — there is no
    /// pty to borrow otherwise. Resuming instead starts a *new* agent and hands
    /// it the transcript, which is what the harnesses themselves offer and works
    /// whether the session ended an hour ago or is running in another window.
    pub(super) fn resume_selected(&mut self) {
        // On another machine, resuming is that machine's to do.
        if self.selected_is_remote() {
            return self.open_remote_selected();
        }
        let Some(session) = self.selected_session() else {
            return;
        };
        // Root's resume would start an agent as root in that user's directory,
        // writing to their transcript, and leave root-owned files behind there.
        if let Some(owner) = &session.owner {
            return self.set_status(cctop_core::inject::not_theirs(owner));
        }
        // Moved to another machine and running there: a resume here would be
        // a second agent on one conversation.
        if let Some(moved) = cctop_core::migrate::moved_to(session.provider, &session.session_id) {
            return self.set_status(format!(
                "Not resumed: {}",
                cctop_core::migrate::moved_refusal(&moved)
            ));
        }
        // Checked before `resume_argv` so the refusal names the real reason:
        // the row exists because a process does, and its `_pid_` id names no
        // conversation a harness could reopen.
        if session.process_only() {
            self.set_status("Nothing to resume — no transcript claims this process");
            return;
        }
        if session.leftover {
            self.set_status(cctop_core::archive::LEFTOVER);
            return;
        }
        if let Some(why) = session.archived_refusal() {
            return self.set_status(format!("Not resumed: {why}"));
        }
        let Some(argv) = session.resume_argv() else {
            self.set_status(format!(
                "{} sessions cannot be resumed from a shell",
                session.provider.as_str()
            ));
            return;
        };
        if !cctop_core::shim::is_command(&argv[0]) {
            self.set_status(format!("{} is not installed on this machine", argv[0]));
            return;
        }
        // Two agents appending to one transcript is not something any of the
        // harnesses coordinate, so the running case asks first.
        if session.is_running() {
            self.mode = Mode::ResumeConfirm;
            return;
        }
        self.resume_now();
    }

    /// Resume the selected session, having decided that it should be.
    pub(super) fn resume_now(&mut self) {
        let Some(session) = self.selected_session() else {
            return;
        };
        let Some((argv, profile)) = resume_under_profile(session) else {
            return;
        };
        // The transcript is full of paths relative to where the agent ran, so a
        // resumed session belongs in the same directory.
        let cwd = session.work_dir();
        let what = format!("{} · {}", session.display_label(), argv[0]);
        // What the tab is called: the agent, then which session it is. The
        // command cannot say the second half without spelling out a uuid, and
        // the uuid is the half nobody reads.
        let label = format!(
            "{} · {}",
            argv[0],
            cctop_core::util::truncate(session.display_label(), TAB_LABEL_CHARS)
        );
        // Named after the session, so resuming it a second time reattaches to
        // the agent already doing it rather than starting a rival.
        let rmux =
            cctop_core::rmux::name_for_session(session.provider.as_str(), &session.session_id);

        // Already on screen: switch to it. rmux would attach a second client to
        // the same agent, which works but leaves two panes fighting over one
        // window's size for no reason.
        //
        // Asked of `resumed` as well as of `rmux`, because without rmux
        // installed every pane's `rmux` is `None` and the question would answer
        // "no" every time — putting a second agent on one transcript, which is
        // the thing `ResumeConfirm` exists to warn about and which would happen
        // here with no warning at all, the session having already stopped.
        if let Some(at) = self.tabs.iter().position(|tab| {
            // `sessions`, not just the panes: the tab may be one this cctop has
            // no client on — another cctop's, or one it detached from itself —
            // and resuming into a second agent is exactly what this guards.
            tab.sessions().any(|name| name == rmux)
                || tab
                    .panes
                    .iter()
                    .any(|p| p.resumed.as_deref() == Some(&rmux))
        }) {
            self.go_to_tab(at + 1);
            self.set_status(format!("Already open: {what}"));
            return;
        }

        let own = tabs::Own::Mux(rmux.clone());
        // Reattaching is not resuming: the agent was never gone, so saying
        // "resumed" would misdescribe what just happened.
        let verb = match &own {
            tabs::Own::Mux(name) if cctop_core::rmux::exists(name) => "Reattached to",
            _ => "Resumed",
        };
        let warning = match verb {
            "Resumed" => match cctop_core::archive::restore_for_resume(session) {
                Ok(warning) => warning,
                Err(why) => return self.set_status(format!("Not resumed: {why}")),
            },
            _ => None,
        };
        self.open_tab(
            &argv,
            NewTab {
                cwd,
                what: &what,
                own,
                verb,
                resumed: Some(rmux),
                label: Some(label),
                profile: profile.map(|p| p.name.clone()),
                transport: None,
            },
        );
        if let Some(warning) = warning {
            self.set_status(warning);
        }
    }

    /// Stop the focused pane's agent and resume its session in the same place.
    ///
    /// For the agent that has updated itself and now asks to be restarted —
    /// Claude Code installs an update in the background and then says
    /// `Restart to update`, which from inside a pane meant closing the tab,
    /// finding the row, and resuming it by hand. The new agent is the same
    /// command `R` would run, so it is whatever version is now installed, on
    /// the same transcript, in the same directory, under the same account.
    ///
    /// In place rather than in a new tab: the pane keeps its slot in the split,
    /// its tab keeps its place in the bar, its name and its colour. A restart
    /// is not a different piece of work, so nothing on screen should say it is.
    ///
    /// On the dashboard there is no focused pane, and the key means the
    /// selected row's tab instead — the same restart, reached from the table.
    pub(super) fn restart_pane(&mut self) {
        let Some(at) = self.tab.checked_sub(1) else {
            self.restart_selected();
            return;
        };
        let Some(pane) = self.tabs.get(at).map(|tab| tab.focus) else {
            return;
        };
        let outcome = self.restart_at(at, pane, true);
        self.set_status(outcome.sentence());
    }

    /// Restart the selected session's agent in the tab it is already running
    /// in, without going to that tab.
    ///
    /// Only an agent already in a tab here: one running in some other terminal
    /// has no slot to be restarted *into*, and `R` is the key that gives it one.
    pub(super) fn restart_selected(&mut self) {
        if self.on_subagent() {
            self.set_status("Restart the session, not one of its subagents");
            return;
        }
        let Some(session) = self.selected_session() else {
            return;
        };
        if let Some(why) = App::remote_refusal(session) {
            self.set_status(why);
            return;
        }
        let label = session.display_label().to_string();
        let Some((at, pane)) = session.root_pid().and_then(|pid| self.tab_running(pid)) else {
            self.set_status(format!(
                "{label} is not running in a tab here — R resumes it in one"
            ));
            return;
        };
        let outcome = self.restart_at(at, pane, true);
        self.set_status(outcome.sentence());
    }

    /// The tab, and the pane in it, that the agent running as `pid` is in.
    ///
    /// A pane matches on [`agent`](tabs::Pane::agent), which is what every
    /// session row's process is keyed by; a tab standing for a session no
    /// client of ours is on matches on the pid the sweep read off rmux, and
    /// answers pane `0`, the slot [`Tab::attach`](tabs::Tab::attach) would put
    /// it in. Both halves, as [`open_view`](Self::open_view) asks them, because
    /// on the dashboard nearly every rmux-backed tab is the second kind.
    /// The tab here that already has `s` open, if one does: for a row of this
    /// machine, a tab holding its agent's process or named for resuming it;
    /// for a remote row, the tab `R` would have opened on it.
    ///
    /// The question `a`, `R` and a remote open each ask before opening a
    /// second window on one agent, asked of a row so the table can draw the
    /// answer before a key is pressed.
    pub(crate) fn tab_of(&self, s: &cctop_core::session::Session) -> Option<usize> {
        let named = |name: &str| {
            self.tabs.iter().position(|tab| {
                tab.sessions().any(|open| open == name)
                    || tab.panes.iter().any(|p| p.resumed.as_deref() == Some(name))
            })
        };
        let provider = s.provider.as_str();
        if let Some(remote) = &s.remote {
            return named(&cctop_core::remote_open::tab_name(
                &remote.host,
                provider,
                &s.session_id,
            ));
        }
        let by_pid = s.root_pid().and_then(|pid| {
            self.tab_running(pid).map(|(at, _)| at).or_else(|| {
                self.tabs.iter().position(|tab| {
                    tab.panes.iter().any(|p| p.pid == pid)
                        || tab.extra.iter().any(|e| e.pid == Some(pid))
                })
            })
        });
        by_pid.or_else(|| named(&cctop_core::rmux::name_for_session(provider, &s.session_id)))
    }

    pub(super) fn tab_running(&self, pid: u32) -> Option<(usize, usize)> {
        self.tabs.iter().enumerate().find_map(|(at, tab)| {
            if let Some(pane) = tab.panes.iter().position(|pane| pane.agent() == pid) {
                return Some((at, pane));
            }
            tab.shared
                .as_ref()
                .is_some_and(|shared| shared.pid == Some(pid))
                .then_some((at, 0))
        })
    }

    /// Restart every agent in a tab here that can be restarted without losing
    /// anything — the other half of `Restart to update`, for the morning after
    /// `claude update` when every open tab is asking.
    ///
    /// An agent mid-turn is left alone rather than asked about. One at a time
    /// the second press is a cheap question; across a dozen tabs it would be a
    /// dozen of them, and the answer is the same every time: let the turn
    /// finish, then press it again. Shells, editors and windows onto agents
    /// cctop did not start are not what this is for, and are passed over
    /// without a word — the count reports only what could have been restarted
    /// and was not.
    ///
    /// Tabs standing for a session no client of ours is on are restarted too,
    /// and stay that way: see [`App::restart_at`]. Leaving them out was the
    /// other design, and it would have made this key restart almost nothing —
    /// every single-pane rmux tab gives its client up the moment you switch
    /// away from it, so from the dashboard they are the common case.
    pub(super) fn restart_all(&mut self) {
        // Collected by pid before anything is touched: a restart that fails can
        // drop its tab, which moves every index after it, and a pid is the one
        // name for an agent that a restart cannot collide with — the new agent
        // has a different one.
        let mut agents: Vec<u32> = Vec::new();
        let mut fresh = 0;
        for tab in &self.tabs {
            if let Some(shared) = tab.shared.as_ref().filter(|_| tab.detached()) {
                match (shared.is_agent(), shared.pid) {
                    (true, Some(pid)) => agents.push(pid),
                    // Too new for rmux to have said who the agent is, and so
                    // too new to have written anything to resume.
                    (true, None) => fresh += 1,
                    (false, _) => {}
                }
                continue;
            }
            agents.extend(
                tab.panes
                    .iter()
                    .filter(|pane| pane.owns_agent() && pane.is_agent())
                    .map(tabs::Pane::agent),
            );
        }

        let (mut done, mut working, mut declined) = (0, 0, 0);
        let mut failed: Vec<String> = Vec::new();
        for pid in agents {
            let Some((at, pane)) = self.tab_running(pid) else {
                continue;
            };
            match self.restart_at(at, pane, false) {
                Restart::Done(_) => done += 1,
                Restart::Working(_) => working += 1,
                Restart::NoSession(_) => fresh += 1,
                Restart::Declined(_) => declined += 1,
                Restart::Failed(why) => failed.push(why),
            }
        }
        if done + working + fresh + declined + failed.len() == 0 {
            self.set_status("No agent tabs to restart");
            return;
        }
        let tabs = |n: usize| if n == 1 { "tab" } else { "tabs" };
        let mut said = match done {
            0 => "Restarted nothing".to_string(),
            n => format!("Restarted {n} {}", tabs(n)),
        };
        let skipped: Vec<String> = [
            (working, "mid-turn"),
            (fresh, "with no session yet"),
            (declined, "that cannot be resumed"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, why)| format!("{n} {why}"))
        .collect();
        if !skipped.is_empty() {
            said.push_str(&format!(", skipped {}", skipped.join(", ")));
        }
        // The first failure in full, since it is usually why the rest failed
        // too — rmux gone, or the harness no longer on the PATH.
        if let Some(first) = failed.first() {
            said.push_str(&format!("; {} failed: {first}", failed.len()));
        }
        self.set_status(said);
    }

    /// End the agent in pane `pane` of tab `at` and resume its session in the
    /// same slot, or say why not.
    ///
    /// The one restart every route shares — the key inside a pane, the row
    /// menu, and the key that does every tab at once — so that none of them
    /// has its own idea of when an agent may be stopped.
    ///
    /// `ask` is whether an agent mid-turn gets the second-press question. With
    /// it the first request arms [`restart_arm`](App::restart_arm) and the
    /// second goes ahead; without it a working agent is only reported, which is
    /// what a bulk restart wants — it has nobody to ask.
    ///
    /// A tab standing for a session with no client of ours on it (see
    /// [`Tab::detached`](tabs::Tab::detached)) is restarted without one: the
    /// old session is killed and the new one started detached, with the name,
    /// colour and account the tab had written onto it. Attaching first would
    /// have been shorter, and would leave this cctop holding a client on a tab
    /// nobody here is looking at — the one thing
    /// [`go_to_tab`](App::go_to_tab) is careful never to do, because every
    /// other cctop showing that tab then fights it over the window's size.
    pub(super) fn restart_at(&mut self, at: usize, pane: usize, ask: bool) -> Restart {
        let Some(tab) = self.tabs.get(at) else {
            return Restart::Declined("That tab has closed".into());
        };
        // What the restart needs to know, from whichever of the two a tab is.
        let detached = tab.detached();
        let (owned, agent, label, on_rmux) = match (&tab.shared, tab.panes.get(pane)) {
            (Some(shared), _) if detached => {
                let Some(pid) = shared.pid else {
                    return Restart::NoSession(shared.label.clone());
                };
                // Every such tab is a cctop-owned rmux session, which any
                // cctop may end — Alt+w on one does exactly that.
                (true, pid, shared.label.clone(), true)
            }
            (_, Some(pane)) => (
                pane.owns_agent(),
                pane.agent(),
                pane.label.clone(),
                pane.rmux.is_some(),
            ),
            _ => return Restart::Declined("That pane has closed".into()),
        };
        // A window onto an agent started elsewhere: cctop can neither end it
        // nor put the new one where the old one was.
        if !owned {
            return Restart::Declined(format!("{label} is not cctop's to restart"));
        }
        // The row is found by the agent's pid, which is what every session's
        // process list is keyed by. A fresh agent that has not written a
        // transcript yet has no row, and nothing to resume either — and nor
        // does a row that exists only because the process does, whose `_pid_`
        // id would be handed to `--resume` as if it named a conversation.
        let Some(session) = self
            .sessions
            .iter()
            .find(|session| session.root_pid() == Some(agent) && !session.process_only())
            .cloned()
        else {
            return Restart::NoSession(label);
        };
        // `claude --resume` would bring it back on this machine, with its Bash
        // calls landing here instead of on the host — the one mistake a
        // sandbox exists to prevent.
        if let Some(sandbox) = &session.sandbox {
            return Restart::Declined(format!(
                "{label} works on {} through cctop sandbox, which a restart would leave behind",
                cctop_core::sandbox::host_of(sandbox)
            ));
        }
        let Some((argv, profile)) = resume_under_profile(&session) else {
            return Restart::Declined(format!(
                "{} sessions cannot be resumed from a shell",
                session.provider.as_str()
            ));
        };
        if !cctop_core::shim::is_command(&argv[0]) {
            return Restart::Declined(format!("{} is not installed on this machine", argv[0]));
        }
        // Mid-turn, a restart throws the turn away. Asked once through the
        // status line and answered by asking again; see `restart_arm`.
        if self.pane_signal(agent).is_some_and(|s| s.is_working()) {
            let armed = ask
                && self
                    .restart_arm
                    .take()
                    .is_some_and(|(pid, at)| pid == agent && at.elapsed() < RESTART_ARM);
            if !armed {
                if ask {
                    self.restart_arm = Some((agent, Instant::now()));
                }
                return Restart::Working(label);
            }
        }

        // Subagents that could not be put back are still in the archive, and
        // the restart is the one that was asked for without them.
        if let Err(why) = cctop_core::archive::restore_for_resume(&session) {
            return Restart::Declined(why);
        }
        let resumed =
            cctop_core::rmux::name_for_session(session.provider.as_str(), &session.session_id);
        let cwd = session.work_dir();
        let profile = profile.map(|p| p.name.clone());
        if detached {
            return self.restart_detached(at, &argv, cwd.as_deref(), resumed, label, profile);
        }

        // The old agent goes first, and completely: under rmux the new session
        // may carry the very name the old one had (a pane opened with `R`), and
        // `attach_or_create` finding it still there would reattach to the agent
        // being replaced. `kill` and dropping a hosted pty both wait for it.
        let tab = &mut self.tabs[at];
        let focus = tab.focus;
        let old = tab.panes.remove(pane);
        let stopped = old.kill_agent();
        drop(old);
        if let Err(error) = stopped {
            // Put back nothing: the pane is gone either way, and a tab left
            // standing with no pane would draw as an agent that exited.
            self.drop_empty_tabs();
            return Restart::Failed(format!("Could not stop {label}: {error}"));
        }

        // Where it lives stays what it was: a pane on cctop's own pty was put
        // there on purpose.
        let own = match on_rmux {
            true => tabs::Own::Mux(resumed.clone()),
            false => tabs::Own::Cctop,
        };
        let mut new = match tabs::Pane::launch(&argv, cwd.as_deref(), own) {
            Ok(new) => new,
            Err(error) => {
                self.drop_empty_tabs();
                return Restart::Failed(format!(
                    "Stopped {label}, but could not start it again: {error}"
                ));
            }
        };
        new.resumed = Some(resumed);
        new.profile = profile;
        new.label = label.clone();
        let tab = &mut self.tabs[at];
        let pane = pane.min(tab.panes.len());
        tab.panes.insert(pane, new);
        // Where it was, which is on the new pane if it was on the old one: a
        // restart from the dashboard must not move a split's keyboard.
        tab.focus = focus.min(tab.panes.len() - 1);
        // A new rmux session knows nothing of the old one's options, and the
        // colour and the bar position live there for every other cctop to read.
        let color = tab.color;
        if on_rmux {
            tab.recolor(color);
            self.save_tab_order();
        }
        // Marked here rather than by each caller, so the key, the row menu and
        // the bulk restart all get the same sweep on the tab that took it.
        self.tabs[at].restarted = Some(Instant::now());
        Restart::Done(label)
    }

    /// The half of [`App::restart_at`] for a tab with no pane: swap the rmux
    /// session it stands for, and stay detached.
    ///
    /// Everything a pane would have written onto its session once it found its
    /// agent — the name, the account, the colour, the place in the bar — is
    /// written here instead, because there is no pane to do it, and every
    /// cctop, this one included the next time it attaches, reads the tab back
    /// off the session.
    fn restart_detached(
        &mut self,
        at: usize,
        argv: &[String],
        cwd: Option<&std::path::Path>,
        resumed: String,
        label: String,
        profile: Option<String>,
    ) -> Restart {
        let Some(old) = self.tabs[at].shared.clone() else {
            return Restart::Declined("That tab has closed".into());
        };
        if let Err(error) = cctop_core::rmux::kill(&old.name) {
            return Restart::Failed(format!("Could not stop {label}: {error}"));
        }
        if let Err(error) = cctop_core::rmux::start_detached(argv, &resumed, cwd) {
            // The session is gone and nothing replaced it; the next sweep
            // retires the tab, as it does for any agent that ended.
            return Restart::Failed(format!(
                "Stopped {label}, but could not start it again: {error}"
            ));
        }
        cctop_core::rmux::set_label(&resumed, &label);
        if let Some(profile) = &profile {
            cctop_core::rmux::set_profile(&resumed, profile);
        }
        let tab = &mut self.tabs[at];
        tab.shared = Some(tabs::Shared {
            pid: cctop_core::rmux::agent_pid(&resumed),
            name: resumed,
            label: label.clone(),
            // Nothing has been read off the new session yet; the next sweep
            // fills both, as it does for a tab that has just been detached.
            activity: None,
            state: None,
            profile,
            // A restart is of a session on this machine.
            transport: None,
        });
        let color = tab.color;
        tab.recolor(color);
        self.save_tab_order();
        self.tabs[at].restarted = Some(Instant::now());
        Restart::Done(label)
    }

    /// Open `config.toml` in `$VISUAL` / `$EDITOR` in a tab of its own, the
    /// commented reference appended first when the file has none.
    pub(super) fn edit_settings(&mut self) {
        let Some(path) = self.settings_file.clone() else {
            return;
        };
        if let Err(e) = cctop_core::settings::ensure_template(&path) {
            self.set_status(format!("Could not write the config file: {e}"));
            return;
        }
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .ok()
            .filter(|e| !e.trim().is_empty())
            .unwrap_or_else(|| "vi".into());
        // Split on whitespace the way a shell would for `code --wait`, which
        // is as much of a shell as an editor variable is ever relied on for.
        let mut argv: Vec<String> = editor.split_whitespace().map(String::from).collect();
        argv.push(path.display().to_string());
        self.mode = Mode::List;
        self.open_tab(
            &argv,
            NewTab {
                cwd: None,
                what: "the config file",
                own: tabs::Own::Cctop,
                verb: "Opened",
                resumed: None,
                label: Some("settings".into()),
                profile: None,
                transport: None,
            },
        );
    }

    /// A tab of cctop's own running `argv`, titled `label`: a command run for
    /// the person, like the update the footer's button starts.
    pub(super) fn open_command_tab(&mut self, argv: &[String], what: &str, label: &str) {
        self.open_tab(
            argv,
            NewTab {
                cwd: None,
                what,
                own: tabs::Own::Cctop,
                verb: "Started",
                resumed: None,
                label: Some(label.into()),
                profile: None,
                transport: None,
            },
        );
    }

    /// Start `argv` in a new tab, reporting what happened either way.
    ///
    /// `resumed` names the session the tab is going back to, when it is going
    /// back to one — what the next resume of it looks itself up by.
    fn open_tab(&mut self, argv: &[String], tab: NewTab<'_>) {
        let NewTab {
            cwd,
            what,
            own,
            verb,
            resumed,
            label,
            profile,
            transport,
        } = tab;
        let mut pane = match tabs::Pane::launch(argv, cwd.as_deref(), own) {
            Ok(pane) => pane,
            Err(error) => {
                self.set_status(format!("Could not start {what}: {error}"));
                return;
            }
        };
        cctop_core::telemetry::record(cctop_core::telemetry::Feature::Workspace);
        pane.resumed = resumed;
        pane.profile = profile;
        pane.transport = transport;
        if let Some(label) = label {
            pane.label = label;
        }
        // Worth saying once per tab: it changes what quitting cctop means.
        let kept = match pane.outlives_cctop() {
            true => " — it will outlive cctop",
            false => "",
        };
        self.tabs.push(tabs::Tab::new(pane));
        self.go_to_tab(self.tabs.len());
        let where_ = cwd
            .map(|dir| format!(" in {}", cctop_core::util::tildify(&dir.to_string_lossy())))
            .unwrap_or_default();
        self.set_status(format!("{verb} {what}{where_}{kept}"));
    }

    /// A tab whose pane runs `argv`, a transport to another machine, in the
    /// local rmux session `name`. See [`App::open_remote_selected`].
    pub(super) fn open_remote_tab(
        &mut self,
        argv: &[String],
        what: &str,
        name: String,
        label: String,
        transport: cctop_core::reach::Transport,
    ) {
        self.open_tab(
            argv,
            NewTab {
                cwd: None,
                what,
                own: tabs::Own::Mux(name.clone()),
                verb: "Opened",
                resumed: Some(name),
                label: Some(label),
                // The account is the far machine's business.
                profile: None,
                transport: Some(transport),
            },
        );
    }

    /// The rmux sessions this cctop already has a pane onto.
    pub fn open_rmux(&self) -> Vec<String> {
        self.tabs
            .iter()
            .flat_map(tabs::Tab::sessions)
            .map(str::to_string)
            .collect()
    }

    /// What the launcher is offering.
    pub fn launch_choices(&self) -> &[tabs::Choice] {
        &self.launch_offer
    }

    /// The transcript behind the pending brief, when the session it describes is
    /// one some agent can be resumed onto.
    ///
    /// `None` for a session with no transcript on this disk — a remote row, or
    /// one Claude for Mac keeps in a directory of its own — and for any harness
    /// cctop cannot read a conversation out of. Set rather than asked about
    /// here, because which *receiving* agent can use it is not known until one
    /// is picked.
    fn handover_target(&mut self, session: &Session) -> Option<std::path::PathBuf> {
        let transcript = session.data_file.as_deref();
        match transcript {
            Some(path) if cctop_core::convert::convertible_session(session) => {
                self.pending_provider = session.provider;
                Some(path.to_path_buf())
            }
            // A Claude-to-Claude fork does not read the transcript at all, so a
            // session `convertible_session` rejects can still be copied whole.
            _ => cctop_core::handoff::forkable(session).map(std::path::Path::to_path_buf),
        }
    }

    /// The argv that resumes a new agent onto a copy of the session being
    /// handed over, when that is possible and `argv` is the agent that can read
    /// it.
    ///
    /// Three cases, in the order they are worth trying. Between two Claudes the
    /// transcript is *copied*, so nothing is lost; between two harnesses that
    /// keep a file of JSON lines it is *converted*, which carries the
    /// conversation and drops the sending harness's own accounting — see
    /// [`cctop_core::convert`]. Everything else gets the brief, which is the only
    /// form that agent can read.
    ///
    /// The copy lands in the *receiving* account's directory, which is not
    /// always the sending one's: handing a personal session to a work login has
    /// to put the transcript where that login will look for it.
    ///
    /// A failure to copy or convert is reported and answered with `None`, which
    /// puts the launch back on the brief — the handoff still happens, with less
    /// of the conversation in it.
    pub(super) fn fork_pending(
        &mut self,
        argv: &[String],
        account: Option<&'static cctop_core::config::Profile>,
    ) -> Option<Vec<String>> {
        let transcript = self.pending_fork.clone()?;
        // `argv` may carry an `env VAR=value` prefix when a profile was chosen,
        // so the command is read off it by name rather than taken as argv[0].
        let target = cctop_core::pricing::Provider::parse(cctop_core::handoff::command_of(argv)?)?;
        match target {
            // Claude to Claude: a byte-for-byte copy, so it is tried first and
            // keeps everything a conversion drops.
            Provider::Claude if self.pending_provider == Provider::Claude => {
                let config_dir = Self::store_of(target, account);
                match cctop_core::handoff::fork(&transcript, &config_dir) {
                    Ok(id) => Some(Self::resume_argv(target, &id, account)),
                    Err(error) => {
                        self.set_status(format!("Could not copy the transcript: {error}"));
                        None
                    }
                }
            }
            // Codex to Codex: only ever a change of account, since a handoff
            // never offers the session's own — and the other login reads the
            // rollout as written once it is in that login's store.
            Provider::Codex if self.pending_provider == Provider::Codex => {
                let home = Self::store_of(target, account);
                match cctop_core::handoff::fork_codex(&transcript, &home) {
                    Ok(id) => Some(Self::resume_argv(target, &id, account)),
                    Err(error) => {
                        self.set_status(format!("Could not copy the rollout: {error}"));
                        None
                    }
                }
            }
            _ if cctop_core::convert::convertible(self.pending_provider, target) => {
                let home = Self::store_of(target, account);
                let written =
                    cctop_core::convert::convert(self.pending_provider, &transcript, target, &home);
                match written {
                    Some(written) => {
                        self.set_status(format!(
                            "Converted the conversation for {} as session {}",
                            target.as_str(),
                            written.session_id
                        ));
                        Some(Self::resume_argv(target, &written.session_id, account))
                    }
                    None => {
                        self.set_status("Could not convert the transcript".to_string());
                        None
                    }
                }
            }
            _ => None,
        }
    }

    /// The store `target` keeps its sessions in, under `account` where one was
    /// picked.
    ///
    /// A copied or converted session is written for whoever resumes it, so the
    /// account picked is the one to write into — the same reason
    /// [`cctop_core::handoff::fork`] takes the receiving profile rather than the
    /// conventional directory.
    fn store_of(
        target: Provider,
        account: Option<&'static cctop_core::config::Profile>,
    ) -> std::path::PathBuf {
        match account {
            Some(profile) => profile.dir.clone(),
            None => match target {
                Provider::Claude => cctop_core::config::CLAUDE_CONFIG_DIR.clone(),
                _ => cctop_core::config::CODEX_HOME.clone(),
            },
        }
    }

    /// The argv that resumes `target` on `id`, under `account`.
    fn resume_argv(
        target: Provider,
        id: &str,
        account: Option<&'static cctop_core::config::Profile>,
    ) -> Vec<String> {
        let argv = match target {
            Provider::Codex => vec!["codex".to_string(), "resume".to_string(), id.to_string()],
            _ => vec!["claude".to_string(), "--resume".to_string(), id.to_string()],
        };
        match account {
            Some(profile) => cctop_core::config::argv_under_profile(argv, profile),
            None => argv,
        }
    }

    /// Whether the launcher's pick has a place of its own: an agent already
    /// running somewhere, or a launch to be made again where it was.
    ///
    /// Reattaching lands wherever that agent already is, so a directory typed
    /// for it would be accepted and then ignored — which is worse than the key
    /// not being offered.
    pub(super) fn launch_is_placed(&self) -> bool {
        matches!(
            self.launch_offer.get(self.launch_cursor),
            Some(tabs::Choice::Waiting(_) | tabs::Choice::Recent(_))
        )
    }

    /// Start the launcher's pick.
    pub fn launch_selected(&mut self) {
        let Some(choice) = self.launch_offer.get(self.launch_cursor).cloned() else {
            return;
        };
        // Started by [`App::start_recent`], which comes back here with the
        // launch it stands for once that is known to be what its row says.
        if let tabs::Choice::Recent(_) = choice {
            return;
        }
        // A remote location takes another road entirely: the agent runs here
        // under `cctop sandbox`, or the shell over ssh. Reattaching ignores it.
        if let Some(target) = self.launch_remote.clone()
            && !matches!(choice, tabs::Choice::Waiting(_))
        {
            self.launch_remote_choice(&choice, &target);
            return;
        }
        let mut cwd = self.launch_cwd.clone();
        // The harness's options, settled before anything is started: flags it
        // does not take, or a worktree git will not make, stop the launch here
        // with the reason rather than start it some other way.
        let mut options_said = String::new();
        if let tabs::Choice::Start(argv) = &choice {
            let agent = location::agent_of(argv);
            if let Err(why) = self.with_options(argv.clone()) {
                self.set_status(why);
                return;
            }
            options_said = self.options_for(&agent).options.summary();
            match self.make_launch_worktree(&agent) {
                Ok(Some(path)) => cwd = Some(path),
                Ok(None) => {}
                Err(why) => {
                    self.set_status(format!("Could not add worktree: {why}"));
                    return;
                }
            }
        }
        // Read off the choice rather than the argv below, which by then carries
        // the `env VAR=value` prefix a profile is passed through.
        let starting = match &choice {
            tabs::Choice::Start(argv) => Self::profile_provider(argv),
            tabs::Choice::Handoff(target) => cctop_core::pricing::Provider::parse(&target.agent),
            tabs::Choice::Waiting(_) | tabs::Choice::Recent(_) => None,
        };
        // The account a fresh agent starts under: the one `p` picked for a bare
        // launch, the one on the line for a handoff, which names it outright.
        let account = match &choice {
            tabs::Choice::Start(argv) => {
                Self::profile_provider(argv).and_then(|p| self.chosen_profile(p))
            }
            tabs::Choice::Handoff(target) => target.profile(),
            tabs::Choice::Waiting(_) | tabs::Choice::Recent(_) => None,
        };
        let (argv, own) = match &choice {
            // Reattaching: the agent chose its own command long ago, and the
            // argv here only names the tab.
            tabs::Choice::Waiting(agent) => (
                vec![choice.label()],
                tabs::Own::MuxExisting(agent.name.clone()),
            ),
            // A fresh agent has no identity to be idempotent about — two
            // `claude` tabs are two agents — so this takes the next free name
            // rather than a derived one.
            tabs::Choice::Start(argv) => {
                let own = tabs::Own::Mux(cctop_core::rmux::free_name(&tabs::label_of(argv)));
                // Checked above, so the flags are there to be had.
                let flagged = self
                    .with_options(argv.clone())
                    .unwrap_or_else(|_| argv.clone());
                (self.with_profile(flagged), own)
            }
            tabs::Choice::Handoff(target) => {
                let own = tabs::Own::Mux(cctop_core::rmux::free_name(&target.agent));
                (target.argv(vec![target.agent.clone()]), own)
            }
            tabs::Choice::Recent(_) => return,
        };
        // The offer is a snapshot, and an agent can finish in the time the modal
        // is up. Attaching to a session that has gone spawns a client that exits
        // at once — a tab that flickers and vanishes, where the truth is simply
        // that the agent ended while being looked at.
        if let tabs::Choice::Waiting(agent) = &choice
            && !cctop_core::rmux::exists(&agent.name)
        {
            self.set_status(format!("{} has ended", choice.label()));
            return;
        }

        // A handoff goes to an agent that is starting fresh. Reattaching lands
        // in a conversation already under way, where a "read this and continue"
        // line would interrupt whatever it is doing mid-turn.
        let fresh = !matches!(choice, tabs::Choice::Waiting(_));
        // Where the receiving agent can read the transcript itself, the
        // conversation is handed over rather than a summary of it: copied
        // between two Claudes, converted between Claude and Codex. Everything
        // else gets the brief, which is the only form it can read.
        let forked = fresh.then(|| self.fork_pending(&argv, account)).flatten();
        let carrying_conversation = forked.is_some();
        let argv = forked.unwrap_or(argv);
        // Only where the fork did not happen: an agent that cannot read the
        // transcript, or one whose copy could not be written.
        let brief = match fresh && !carrying_conversation {
            true => self.pending_brief.clone(),
            false => None,
        };
        let line = brief.as_deref().map(cctop_core::handoff::prompt_for);
        // Handed over in the argv wherever the harness takes an opening prompt;
        // `opening_argv` says why that is not the same as typing it.
        let opening = line
            .as_deref()
            .and_then(|line| cctop_core::handoff::opening_argv(&argv, line));
        let argv = &argv;
        let mut pane =
            match tabs::Pane::launch(opening.as_ref().unwrap_or(argv), cwd.as_deref(), own) {
                Ok(pane) => pane,
                Err(error) => {
                    self.set_status(format!("Could not start {}: {error}", tabs::label_of(argv)));
                    return;
                }
            };
        // The profile is only knowable here: it reached the agent as an
        // environment variable, which nothing downstream can read back. A fresh
        // agent takes the account the launcher was showing; one being reattached
        // takes the one it was started under, which the sweep read back off its
        // rmux session.
        pane.profile = match &choice {
            tabs::Choice::Start(_) => self.launch_profile().map(|p| p.name.clone()),
            tabs::Choice::Handoff(target) => target.account.clone(),
            tabs::Choice::Waiting(agent) => agent.profile.clone(),
            tabs::Choice::Recent(_) => None,
        };
        // The tab is named after the agent, not after the brief it was handed:
        // `Pane::launch` names it from the argv it was given, and that argv now
        // ends in a paragraph — or, for a fork, in the uuid of the copy, which
        // is the half of a resume nobody reads.
        if let tabs::Choice::Start(bare) = &choice {
            // Named for the agent, not for its flags: `claude --model opus
            // --permission-mode plan` is a tab bar's worth of plumbing.
            pane.label = tabs::label_of(bare);
        } else if opening.is_some() {
            pane.label = tabs::label_of(argv);
        } else if carrying_conversation {
            // The agent the copy was resumed in, which a conversion makes a
            // different harness from the one handed over.
            pane.label = cctop_core::handoff::command_of(argv)
                .unwrap_or("claude")
                .to_string();
        }
        let label = pane.label.clone();
        let mut carried = "";
        if carrying_conversation {
            // Both are spent: the copy is what the agent is reading, and the
            // brief that was written alongside it has no reader left.
            self.pending_fork = None;
            self.pending_brief = None;
            carried = " with the conversation";
        }
        if let Some(line) = line {
            self.pending_brief = None;
            match opening.is_some() {
                // Already in the agent's argv — there is nothing left to send,
                // and the agent opens on the brief instead of on an empty prompt.
                true => carried = " with the brief",
                // No prompt argument to use, so it goes the old way: typed once
                // the agent has had long enough to be listening.
                false => {
                    self.handoff_send = Some((pane.pid, line, Instant::now() + HANDOFF_SETTLE));
                }
            }
        }
        let kept = match pane.outlives_cctop() {
            true => " — it will outlive cctop",
            false => "",
        };
        if let tabs::Choice::Start(bare) = &choice {
            let record = self.launch_record(bare, cwd.as_deref());
            self.launched(record, pane.pid, pane.rmux.clone());
        }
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
        // Reattaching is not starting, and it does not land in the launcher's
        // directory: the agent has been working somewhere since before any of
        // this and stays there. Saying "Started ... in ~/here" would be wrong
        // twice over.
        self.set_status(match &choice {
            tabs::Choice::Waiting(agent) => {
                let at = agent
                    .cwd
                    .as_ref()
                    .map(|dir| format!(" in {}", cctop_core::util::tildify(&dir.to_string_lossy())))
                    .unwrap_or_default();
                format!("Reattached to {label}{at} — it was never gone")
            }
            _ => {
                let where_ = cwd
                    .map(|dir| format!(" in {}", cctop_core::util::tildify(&dir.to_string_lossy())))
                    .unwrap_or_default();
                // Only for a fresh Codex, and only where its hooks are waiting
                // to be trusted. A reattached one is deliberately left out: it
                // has been running since before whatever is installed now, so
                // the answer for it is a restart rather than a keystroke.
                let trust = match starting {
                    Some(Provider::Codex) => self.codex_trust_hint(
                        cctop_core::hook::codex_hooks_installed(self.hook_project().as_deref()),
                    ),
                    _ => "",
                };
                let with = match options_said.is_empty() {
                    true => String::new(),
                    false => format!(" ({options_said})"),
                };
                format!("Started {label}{with}{where_}{carried}{kept}{trust}")
            }
        });
    }

    /// Put the selected agent's own terminal on screen, in a tab of its own.
    ///
    /// Two ways in, because there are two ways an agent's terminal can belong to
    /// cctop. A shim holding a pty has a copy of the output to give away; an agent
    /// handed to rmux has none, and is reached by becoming another of its clients
    /// instead. Either way this only *looks* at the agent — closing the pane
    /// detaches from it and never ends it.
    pub(super) fn attach_selected(&mut self) {
        // Attaching to an agent on another machine is the same open as `R`:
        // the far side attaches when it can and resumes when it cannot.
        if self.selected_is_remote() {
            return self.open_remote_selected();
        }
        let Some(session) = self.selected_session() else {
            return;
        };
        // An attached pane is a keyboard on the agent, and root's would reach
        // another user's through their `cctop run` socket as readily as its own.
        if let Some(owner) = &session.owner {
            return self.set_status(cctop_core::inject::not_theirs(owner));
        }
        let label = format!("{} · {}", session.abbrev_label, session.model);
        let title = session.display_label().to_string();
        // How a resume names this same session. Recorded on the pane below so
        // that `R` afterwards finds the agent already on screen instead of
        // starting a second one on one transcript — `a` and `R` reach the same
        // agent by different routes, and only this makes them agree.
        let resumed =
            cctop_core::rmux::name_for_session(session.provider.as_str(), &session.session_id);
        let Some(pid) = session.root_pid() else {
            self.set_status("Selected session has no local process");
            return;
        };
        if self.open_view(pid, label.clone()) {
            return;
        }
        // Started by cctop and then handed to rmux. Without this the message
        // below would say cctop did not start an agent cctop started, and send
        // the user to relaunch something that is already running.
        if let Some(name) = cctop_core::rmux::holding(pid) {
            // A second client onto one session leaves the two panes arguing over
            // one window's size, so an agent already on screen is switched to.
            if let Some(at) = self
                .tabs
                .iter()
                .position(|tab| tab.sessions().any(|open| open == name))
            {
                self.go_to_tab(at + 1);
                self.set_status(format!("Already open: {label}"));
                return;
            }
            self.open_tab(
                &[title],
                NewTab {
                    cwd: None,
                    what: &label,
                    own: tabs::Own::MuxExisting(name),
                    verb: "Attached to",
                    resumed: Some(resumed),
                    // Already a bare agent name, so the command names it right.
                    label: None,
                    // Somebody else started it; its account is whatever they
                    // chose, which the rmux session name does not record.
                    profile: None,
                    transport: None,
                },
            );
            return;
        }
        self.set_status(
            "Only sessions started by cctop can be attached — start them as `cctop claude`",
        );
    }

    /// Go back to the agent this cctop launched.
    ///
    /// Without this, F12 would be a one-way door: a freshly started agent has
    /// written no transcript yet, so it has no row in the table to press `a` on.
    pub(super) fn attach_hosted(&mut self) {
        let Some((pid, label)) = self.hosted.clone() else {
            self.set_status("No agent was launched by this cctop — start one as `cctop claude`");
            return;
        };
        if !self.open_view(pid, label) {
            self.set_status("The agent's terminal is gone");
        }
    }
}

pub(super) use cctop_core::worktree::{add_worktree, git_in};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_app;

    /// Regression: the "already open" guard asked only about `rmux`, which was
    /// `None` on every pane when rmux was not installed — so `R` on a session
    /// already resumed in a tab started a second agent on the one transcript,
    /// and being stopped, it did so without even the confirmation.
    /// A window onto an agent cctop did not start is refused, and left open:
    /// ending an agent somebody else is responsible for is not a restart.
    #[test]
    fn a_pane_cctop_does_not_own_is_not_restarted() {
        let (mut child, pid) = cctop_core::shim::test_session(&["sh", "-c", "sleep 30"], (80, 24));
        let pane = tabs::Pane::view_of(pid, "claude".into()).expect("attach");
        let mut app = test_app();
        app.tabs.push(tabs::Tab::new(pane));
        app.tab = 1;

        app.restart_pane();

        assert_eq!(app.tabs[0].panes.len(), 1, "the view was closed");
        let status = app.status().expect("nothing was said").to_owned();
        assert!(status.contains("not cctop's"), "{status}");
        assert!(child.try_wait().unwrap().is_none(), "the agent was ended");

        let _ = child.kill();
        let _ = child.wait();
        let _ = cctop_core::shim::socket_path(pid).map(std::fs::remove_file);
    }

    /// An agent with no session row yet has nothing to resume onto, so it is
    /// left running rather than stopped and never replaced.
    #[test]
    fn an_agent_with_no_session_is_left_running() {
        let argv: Vec<String> = ["sh", "-c", "sleep 30"].map(String::from).to_vec();
        let pane = tabs::Pane::launch(&argv, None, tabs::Own::Cctop).expect("launch");
        let mut app = test_app();
        app.tabs.push(tabs::Tab::new(pane));
        app.tab = 1;

        app.restart_pane();

        assert_eq!(app.tabs[0].panes.len(), 1, "the pane was dropped");
        let status = app.status().expect("nothing was said").to_owned();
        assert!(status.contains("No session found"), "{status}");
    }

    /// A pane that runs something named `claude`, so it counts as an agent,
    /// without running Claude: a symlink to `sleep` under that name. A link
    /// rather than a script, because a script just written can still be open
    /// for writing in a thread forking next door, and exec then fails with
    /// ETXTBSY one run in a hundred.
    fn fake_agent(dir: &std::path::Path) -> tabs::Pane {
        let claude = dir.join("claude");
        std::os::unix::fs::symlink("/bin/sleep", &claude).expect("link");
        let argv = vec![claude.display().to_string(), "30".to_string()];
        let pane = tabs::Pane::launch(&argv, None, tabs::Own::Cctop).expect("launch");
        assert!(pane.is_agent(), "{} is not taken for an agent", pane.label);
        pane
    }

    /// A tab standing for a rmux session nobody here is attached to.
    fn detached(name: &str, pid: u32) -> tabs::Tab {
        tabs::Tab::for_agent(&cctop_core::rmux::Running {
            name: name.to_string(),
            pid: Some(pid),
            cwd: None,
            attached: false,
            activity: None,
            label: None,
            profile: None,
            order: None,
            state: None,
            color: None,
            tab: None,
            pane: None,
            axis: None,
            transport: None,
            parent: None,
            window: None,
        })
    }

    /// The bulk restart stops nothing it cannot resume, and says what it left:
    /// an agent with no session yet is counted, while a shell — in a pane or
    /// behind a detached tab — is not what the key is for and goes unmentioned.
    #[test]
    fn restarting_every_tab_skips_what_has_no_session_and_says_so() {
        let dir = tempfile::tempdir().expect("tempdir");
        let agent = fake_agent(dir.path());
        let shell_argv: Vec<String> = ["sh", "-c", "sleep 30"].map(String::from).to_vec();
        let shell = tabs::Pane::launch(&shell_argv, None, tabs::Own::Cctop).expect("launch");
        let pids = [agent.pid, shell.pid];

        let mut app = test_app();
        app.tabs.push(tabs::Tab::new(agent));
        app.tabs.push(tabs::Tab::new(shell));
        // Pids nothing is running as, and no session claims.
        app.tabs.push(detached("cctop-claude-gone", u32::MAX - 1));
        app.tabs.push(detached("cctop-zsh", u32::MAX - 2));

        app.restart_all();

        let status = app.status().expect("nothing was said").to_owned();
        assert_eq!(status, "Restarted nothing, skipped 2 with no session yet");
        assert_eq!(app.tabs.len(), 4, "a tab was closed");
        for (tab, pid) in app.tabs.iter().zip(pids) {
            assert_eq!(tab.panes.len(), 1, "a pane was dropped");
            assert_eq!(tab.panes[0].pid, pid, "a pane was replaced");
        }
        assert!(app.tabs[2].detached() && app.tabs[3].detached());
    }

    /// With no agent in any tab there is nothing to count, and the key says so
    /// rather than reporting that it restarted nothing out of nothing.
    #[test]
    fn restarting_every_tab_with_none_open_says_there_are_none() {
        let mut app = test_app();
        app.restart_all();
        let status = app.status().expect("nothing was said").to_owned();
        assert_eq!(status, "No agent tabs to restart");
    }

    /// The menu entry is for an agent already in a tab here — anywhere else
    /// there is no slot to restart it into, and `R` is the key that makes one.
    #[test]
    fn restart_from_the_menu_needs_the_agent_in_a_tab_here() {
        let argv: Vec<String> = ["sh", "-c", "sleep 30"].map(String::from).to_vec();
        let pane = tabs::Pane::launch(&argv, None, tabs::Own::Cctop).expect("launch");
        let in_tab = pane.agent();

        let mut app = test_app();
        app.tabs.push(tabs::Tab::new(pane));
        let mut row = crate::tests::session("abc", true, "/repo");
        row.process.as_mut().unwrap().process_list = vec![cctop_core::proc::ProcEntry {
            pid: u32::MAX - 1,
            is_root: true,
            ghost: false,
            cpu: 0.0,
            memory: 0,
            args: String::new(),
        }];
        app.sessions = vec![row];
        app.refilter();
        app.selected = 0;

        let restart = |app: &App| {
            menu::items(app)
                .into_iter()
                .find(|i| i.action == menu::Action::Restart)
                .expect("the menu always carries a Restart entry")
        };
        assert_eq!(
            restart(&app).blocked.as_deref(),
            Some("it is not running in a tab here")
        );
        app.restart_selected();
        let status = app.status().expect("nothing was said").to_owned();
        assert!(status.contains("not running in a tab here"), "{status}");
        assert_eq!(app.tabs[0].panes.len(), 1, "the unrelated pane was touched");

        // The same row, once its agent is the one in the tab.
        app.sessions[0].process.as_mut().unwrap().process_list[0].pid = in_tab;
        assert!(restart(&app).enabled(), "{:?}", restart(&app).blocked);
    }

    /// `claude --resume` on a transcript that is not there would open a tab
    /// that says so and closes, and the archive would never be mentioned.
    #[test]
    fn an_archived_conversation_that_cannot_be_restored_opens_no_tab() {
        use cctop_core::archive;
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        archive::add_test_home(&home);
        let id = "11111111-2222-4333-8444-555555555555";
        let main = home.join(format!(".claude/projects/-w/{id}.jsonl"));
        let single = archive::single(&main).unwrap();
        std::fs::create_dir_all(single.parent().unwrap()).unwrap();
        std::fs::write(&single, "not an archive").unwrap();

        let mut app = test_app();
        let mut session = cctop_core::session::Session::new(Provider::Claude, id.into());
        session.data_file = Some(main);
        session.archived = true;
        app.sessions = vec![session];
        app.visible = vec![Row::Session(0)];
        app.selected = 0;
        // What `y` copies works outside cctop too.
        app.bottom_tab = 0;
        app.copy_selection();
        let copied = app.status().expect("copied").to_owned();
        assert!(copied.contains("cctop archive restore 1111"), "{copied}");
        assert_eq!(
            crate::columns::render_cell(
                crate::columns::ColumnId::Status,
                &app.sessions[0],
                &chrono::Utc::now()
            ),
            "◌"
        );

        app.resume_now();
        assert!(app.tabs.is_empty());
        let status = app.status().expect("nothing was said");
        assert!(
            status.contains("Not resumed: it could not be restored"),
            "{status}"
        );
        assert!(single.exists());
    }

    #[test]
    fn resuming_a_session_already_in_a_tab_goes_to_that_tab() {
        let (mut child, pid) = cctop_core::shim::test_session(&["sh", "-c", "sleep 30"], (80, 24));
        let mut pane = tabs::Pane::view_of(pid, "claude".into()).expect("attach");
        // What a resumed tab records regardless of who carries the agent. The
        // pane has no rmux, standing in for a machine without it.
        pane.resumed = Some(cctop_core::rmux::name_for_session("claude", "abc"));
        assert!(pane.rmux.is_none());

        let mut app = test_app();
        app.sessions.push(cctop_core::session::Session::new(
            Provider::Claude,
            "abc".into(),
        ));
        app.visible = vec![Row::Session(0)];
        app.selected = 0;
        app.tabs.push(tabs::Tab::new(pane));
        app.tab = 0;

        app.resume_now();

        assert_eq!(
            app.tabs.len(),
            1,
            "a second agent was put on one transcript"
        );
        assert_eq!(app.tab, 1, "the tab already holding it was not shown");
        let status = app.status().expect("nothing was said").to_owned();
        assert!(status.contains("Already open"), "{status}");

        let _ = child.kill();
        let _ = child.wait();
        let _ = cctop_core::shim::socket_path(pid).map(std::fs::remove_file);
    }

    /// was about to start.
    #[test]
    fn the_launcher_keeps_its_cursor_on_screen() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        // More choices than a short terminal can hold at once.
        app.launch_offer = (0..20)
            .map(|i| tabs::Choice::Start(vec![format!("agent-{i}")]))
            .collect();
        app.mode = Mode::Launch;
        let (cols, rows) = (80u16, 14u16);
        let mut terminal = Terminal::new(TestBackend::new(cols, rows)).expect("backend");

        // Every choice, including the ones far past the bottom of the window.
        for cursor in 0..app.launch_offer.len() {
            app.launch_cursor = cursor;
            let mut layout = render::Layout::default();
            terminal
                .draw(|frame| layout = render::draw(frame, &mut app))
                .expect("draw");

            let row = layout
                .launch_rows
                .iter()
                .find(|(_, i)| *i == cursor)
                .map(|(row, _)| *row);
            let row = row.unwrap_or_else(|| panic!("choice {cursor} was not drawn"));
            assert!(row < rows, "choice {cursor} drawn off screen at row {row}");

            // Drawn, and drawn as the selection: the highlight is the only thing
            // saying which of twenty agents Enter starts.
            let buffer = terminal.backend().buffer().clone();
            let label = format!("agent-{cursor}");
            let line: String = (0..cols).map(|x| buffer[(x, row)].symbol()).collect();
            assert!(
                line.contains(&label),
                "row {row} is not choice {cursor}: {line:?}"
            );

            // And what is under the list stays under it, never scrolled away.
            let text: String = (0..rows)
                .map(|y| {
                    (0..cols)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect();
            assert!(text.contains("Enter start"), "the keys scrolled off");
            assert!(
                text.contains("this directory") || text.contains(" in "),
                "where it would run scrolled off"
            );
        }
    }
}
