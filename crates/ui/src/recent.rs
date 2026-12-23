//! The launcher's `Start again` section: the last launches that worked, each
//! one key away from being made again.
//!
//! What a row says is what it starts. It names the permissions, the account,
//! the machine and the folder in full, and is refused — with why, on the row —
//! when any of them is gone or would now come out differently, rather than
//! started as something close. It cannot be started while part of it is off
//! screen, for the same reason.
//!
//! Starting one goes down the launcher's own road
//! ([`App::launch_selected`]) with the launcher aimed as it was, so there is
//! no second way for a launch to be put together.

use super::*;
use cctop_core::recent::{Place, RecentLaunch};
use cctop_core::remote_fs::RemoteFacts;
use cctop_core::remote_open::SHELL;
use location::{Answer, Ask, Conn};

/// One row of the section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recent {
    /// Its place in the section, from 0: the key that starts it is one more.
    /// Fixed while the launcher is open, whatever happens to the rows above.
    pub n: usize,
    pub launch: RecentLaunch,
    /// Why it cannot be started again.
    pub gone: Option<String>,
}

impl Recent {
    /// The settings after the agent's name: the permissions, and the rest.
    /// Nothing for a shell, which takes none.
    pub fn settings(&self) -> (String, String) {
        let r = &self.launch;
        if r.agent == SHELL {
            return Default::default();
        }
        let permissions = match r.options().map(|o| o.permissions) {
            Some(cctop_core::launch_opts::Permissions::Default) => {
                "agent's default permissions".to_string()
            }
            Some(p) => p.label().to_string(),
            None => r.permissions.clone(),
        };
        let account = match (&r.account, r.place) {
            (Some(name), _) => Some(format!("as {name}")),
            (None, Place::Here | Place::Sandbox) => None,
            (None, Place::Ssh | Place::Peer) => Some("as its own login".to_string()),
        };
        let rest: Vec<String> = r.model.iter().cloned().chain(account).collect();
        (permissions, rest.join(" · "))
    }

    /// Where it runs, and whose copy of the agent it is.
    pub fn at(&self) -> String {
        let r = &self.launch;
        let there = format!("{}:{}", r.host.as_deref().unwrap_or_default(), r.dir);
        match r.place {
            Place::Here => cctop_core::util::tildify(&r.dir),
            Place::Sandbox => format!("{there} (run from here, sandboxed)"),
            Place::Ssh => format!("{there} (its own, over ssh)"),
            Place::Peer => format!("{there} (its own, via tunnel)"),
        }
    }
}

/// A launch that has started and not yet shown it works: see
/// [`App::tick_recent`].
pub struct Unproven {
    pid: u32,
    rmux: Option<String>,
    since: Instant,
    /// Whether the other machine has been reached, for one that is not here.
    reached: bool,
    launch: RecentLaunch,
}

/// The launches on file. Not read under test, where the file is the whole
/// process's and other tests'.
fn on_file() -> Vec<RecentLaunch> {
    match cfg!(test) {
        true => Vec::new(),
        false => cctop_core::recent::load(),
    }
}

impl App {
    /// Read the section afresh, as the launcher opens. A snapshot from then
    /// on, so that a key means the row it is drawn beside.
    pub(super) fn load_recent(&mut self) {
        self.launch_recent = on_file();
        self.launch_recent.truncate(cctop_core::recent::SHOWN);
        self.recent_refused.clear();
        self.recent_wait = None;
        self.recent_drawn.borrow_mut().clear();
        let mut peers: Vec<String> = self
            .launch_recent
            .iter()
            .filter(|r| r.place == Place::Peer)
            .filter_map(|r| r.host.clone())
            .collect();
        if peers.is_empty() {
            return;
        }
        self.ssh_hosts = launch_cwd::ssh_hosts();
        self.peer_hosts = location::peer_hosts();
        // Asked as it is when the launcher is aimed at one: a sibling is
        // polled every few seconds anyway. An ssh host is not connected to
        // until its row is started, since that can cost a touch of a key.
        peers.sort();
        peers.dedup();
        for host in peers {
            // Aimed at already, so asked already.
            if self.launch_remote.as_ref().is_none_or(|t| t.host != host) {
                self.ask_peer_agents(&host);
            }
        }
    }

    /// The section's rows, for the launcher's list. None on a handoff, which
    /// has a brief to give and not a launch to repeat.
    pub(super) fn recent_choices(&self) -> Vec<tabs::Choice> {
        if self.pending_brief.is_some() {
            return Vec::new();
        }
        self.launch_recent
            .iter()
            .enumerate()
            .map(|(n, launch)| {
                tabs::Choice::Recent(Box::new(Recent {
                    n,
                    launch: launch.clone(),
                    gone: self
                        .recent_refused
                        .get(&n)
                        .cloned()
                        .or_else(|| self.recent_gone(launch)),
                }))
            })
            .collect()
    }

    /// The highlighted row's place in the section, when it is in it.
    pub(super) fn picked_recent(&self) -> Option<usize> {
        match self.launch_offer.get(self.launch_cursor) {
            Some(tabs::Choice::Recent(row)) => Some(row.n),
            _ => None,
        }
    }

    /// The line under the list while a row waits on its host.
    pub fn recent_note(&self) -> Option<(String, bool)> {
        let host = self.launch_recent.get(self.recent_wait?)?.host.as_ref()?;
        Some((format!("asking {host}… (any key stops it)"), false))
    }

    /// The account of this machine's `agent` would start under, by name.
    fn account_here(&self, agent: &str) -> Option<String> {
        let provider = Self::profile_provider(&[agent.to_string()])?;
        self.chosen_profile(provider)
            .or_else(|| {
                cctop_core::config::launchable_for(provider)
                    .first()
                    .copied()
            })
            .map(|p| p.name.clone())
    }

    /// Why `r` cannot be started again, as far as can be told without asking
    /// another machine.
    fn recent_gone(&self, r: &RecentLaunch) -> Option<String> {
        let host = r.host.as_deref().unwrap_or_default();
        let shell = r.agent == SHELL;
        let Some(options) = r.options() else {
            return Some("its permission setting is not one cctop knows".to_string());
        };
        if !shell && let Err(why) = options.flags(&r.agent) {
            return Some(why);
        }
        if r.place == Place::Here && !std::path::Path::new(&r.dir).is_dir() {
            return Some("that folder is gone".to_string());
        }
        match r.place {
            Place::Here | Place::Sandbox if shell => shell_here()
                .is_none()
                .then(|| "$SHELL is not set".to_string()),
            Place::Here | Place::Sandbox => {
                if r.place == Place::Sandbox && self.remote_has(host, &r.agent) {
                    return Some(format!("{host} has its own {} now", r.agent));
                }
                if !cctop_core::shim::is_command(&r.agent) {
                    return Some(format!("{} is not installed here", r.agent));
                }
                let names: Vec<String> = Self::profile_provider(std::slice::from_ref(&r.agent))
                    .map(cctop_core::config::launchable_for)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| p.name.clone())
                    .collect();
                account_gone(r, &names, "here")
            }
            Place::Ssh if shell => shell_here()
                .is_none()
                .then(|| "$SHELL is not set".to_string()),
            Place::Ssh => (self.remote_agents_known(host) && !self.remote_has(host, &r.agent))
                .then(|| format!("{} is not on {host} any more", r.agent)),
            Place::Peer => {
                let Some(peer) = self
                    .peer_hosts
                    .iter()
                    .find(|p| p.name == host && self.is_peer(host))
                else {
                    return Some(format!("{host} is not linked to this machine now"));
                };
                if peer.offline.is_some() {
                    return Some(format!("{host} is offline"));
                }
                if let Some(why) = self.peer_refuses(host) {
                    return Some(why);
                }
                if shell {
                    return None;
                }
                if let Some(Some(Ok(there))) = self.peer_agents.get(host)
                    && !there.names.contains(&r.agent)
                {
                    return Some(format!("{} is not on {host} any more", r.agent));
                }
                // One name leaves nothing to pick, and none is sent: it is
                // the launch with no account.
                let mut names = Self::profile_provider(std::slice::from_ref(&r.agent))
                    .map(|p| cctop_core::peer::accounts(host, p.as_str()))
                    .unwrap_or_default();
                if names.len() < 2 {
                    names.clear();
                }
                account_gone(r, &names, &format!("on {host}"))
            }
        }
    }

    /// Start the section's row `n`, or say why not. The launcher stays open
    /// until it does start: an ssh host is asked first whether what the row
    /// says is still so.
    pub(super) fn start_recent(&mut self, n: usize) {
        let Some(at) = self
            .launch_offer
            .iter()
            .position(|c| matches!(c, tabs::Choice::Recent(row) if row.n == n))
        else {
            return;
        };
        self.launch_cursor = at;
        self.needs_redraw = true;
        if !self.recent_drawn.borrow().contains(&n) {
            self.set_status("Press again to start it, once all of it is on screen");
            return;
        }
        // Asked again on every press: a host that was offline may be back.
        self.recent_refused.remove(&n);
        if let Some(r) = self.launch_recent.get(n)
            && matches!(r.place, Place::Ssh | Place::Sandbox)
            && let Some(host) = r.host.clone()
        {
            self.preconnect(&host, true);
        }
        self.advance_recent(n);
    }

    /// Take row `n` as far as what is known allows: refused, waiting on its
    /// host, or started.
    fn advance_recent(&mut self, n: usize) {
        let Some(r) = self.launch_recent.get(n).cloned() else {
            return;
        };
        if let Some(why) = self.recent_gone(&r) {
            return self.refuse_recent(n, why);
        }
        if !matches!(r.place, Place::Ssh | Place::Sandbox) {
            return self.start_again(&r, None);
        }
        let host = r.host.clone().unwrap_or_default();
        let shell = r.agent == SHELL;
        match self.ssh_states.get(&host).map(|s| s.conn.clone()) {
            Some(Conn::Offline(why)) => {
                // A host that only wants a password is one the tab can ask
                // for. Not for the host's own agent, which nobody can then
                // say is there.
                match why.contains("prompt") && (shell || r.place == Place::Sandbox) {
                    true => self.start_again(&r, None),
                    false => self.refuse_recent(n, format!("{host} offline: {why}")),
                }
            }
            Some(Conn::Ready { .. }) if shell || self.remote_agents_known(&host) => {
                self.recent_wait = Some(n);
                let _ = self
                    .tx
                    .send(worker::Request::Location(Ask::Check { host, path: r.dir }));
            }
            _ => self.recent_wait = Some(n),
        }
    }

    /// An answer from a host, for the row waiting on one.
    pub(super) fn recent_answered(&mut self, answer: &Answer) {
        let Some(n) = self.recent_wait else { return };
        let Some(r) = self.launch_recent.get(n).cloned() else {
            return;
        };
        let theirs = |host: &str| r.host.as_deref() == Some(host);
        match answer {
            Answer::Connected { host, .. } if theirs(host) => {
                self.recent_wait = None;
                self.advance_recent(n);
            }
            Answer::Agents { host, result } if theirs(host) => match result {
                // A shell needs no agents, and is past this already.
                _ if r.agent == SHELL => {}
                Ok(_) => {
                    self.recent_wait = None;
                    self.advance_recent(n);
                }
                Err(why) => self.refuse_recent(n, format!("{host} did not say what it has: {why}")),
            },
            Answer::Checked { host, path, result } if theirs(host) && *path == r.dir => {
                let usable = match result {
                    Err(why) => Err(format!("couldn't check on {host}: {why}")),
                    Ok(facts) if !facts.exists || !facts.is_dir => {
                        Err(format!("that folder is gone from {host}"))
                    }
                    // Only the sandbox mounts it; the others are told by the
                    // host itself what they may do there.
                    Ok(facts) if r.place == Place::Sandbox => {
                        cctop_core::remote_fs::verdict(facts).map(|_| facts.clone())
                    }
                    Ok(facts) => Ok(facts.clone()),
                };
                match usable {
                    Ok(facts) => self.start_again(&r, Some(facts)),
                    Err(why) => self.refuse_recent(n, why),
                }
            }
            _ => {}
        }
    }

    fn refuse_recent(&mut self, n: usize, why: String) {
        self.recent_wait = None;
        self.set_status(format!("Not started: {why}"));
        self.recent_refused.insert(n, why);
        self.refresh_launch_offer(false);
        self.needs_redraw = true;
    }

    /// Make the launch `r` again. What it needs set is set for this one alone:
    /// a row that ran in YOLO must not leave the next plain launch in it.
    fn start_again(&mut self, r: &RecentLaunch, facts: Option<RemoteFacts>) {
        let kept = (
            self.launch_options.clone(),
            self.launch_profile.clone(),
            self.launch_peer_picked.clone(),
        );
        self.recent_wait = None;
        if self.aim_again(r, facts) {
            self.mode = Mode::List;
            self.launch_selected();
        }
        (
            self.launch_options,
            self.launch_profile,
            self.launch_peer_picked,
        ) = kept;
    }

    /// Point the launcher where `r` went, with what it went with.
    fn aim_again(&mut self, r: &RecentLaunch, facts: Option<RemoteFacts>) -> bool {
        let (Some(options), Some(command)) = (
            r.options(),
            match (r.agent == SHELL, r.place) {
                (true, Place::Peer) => Some(SHELL.to_string()),
                (true, _) => shell_here(),
                (false, _) => Some(r.agent.clone()),
            },
        ) else {
            return false;
        };
        let argv = vec![command];
        self.launch_options.insert(
            location::agent_of(&argv),
            harness_opts::HarnessOptions {
                options,
                branch: None,
            },
        );
        self.launch_remote = r.host.clone().map(|host| location::RemoteTarget {
            unchecked: facts.is_none().then(|| format!("{host} checks it")),
            host,
            path: r.dir.clone(),
            resolved: facts.as_ref().and_then(|f| f.resolved.clone()),
            facts,
            problem: None,
            peer: r.place == Place::Peer,
        });
        if r.place == Place::Here {
            self.launch_cwd = Some(r.dir.clone().into());
        }
        if let (Some(provider), Some(name)) = (Self::profile_provider(&argv), &r.account) {
            match (&r.host, r.place) {
                (Some(host), Place::Peer) => {
                    self.launch_peer_picked
                        .insert((host.clone(), provider), name.clone());
                }
                _ => {
                    let Some(at) = cctop_core::config::launchable_for(provider)
                        .iter()
                        .position(|p| p.name == *name)
                    else {
                        return false;
                    };
                    self.launch_profile.insert(provider, at);
                }
            }
        }
        self.launch_offer = vec![tabs::Choice::Start(argv)];
        self.launch_cursor = 0;
        true
    }

    /// The launch the launcher is aimed at now, for the row `argv` under the
    /// cursor, started in `dir` when that is on this machine.
    pub(super) fn launch_record(
        &self,
        argv: &[String],
        dir: Option<&std::path::Path>,
    ) -> Option<RecentLaunch> {
        let agent = location::peer_agent(argv);
        let options = self.options_for(&location::agent_of(argv)).options;
        let (place, dir, account) = match &self.launch_remote {
            None => {
                let dir = match dir {
                    Some(dir) => dir.to_path_buf(),
                    None => std::env::current_dir().ok()?,
                };
                let dir = dir.to_str()?.to_string();
                (Place::Here, dir, self.account_here(&agent))
            }
            // The name that was on screen, though none may have been sent:
            // started again, it is asked for by that name.
            Some(t) if t.peer => (Place::Peer, t.path.clone(), self.launch_peer_account()),
            Some(t) if agent == SHELL || self.remote_has(&t.host, &agent) => {
                (Place::Ssh, t.path.clone(), None)
            }
            Some(t) => (Place::Sandbox, t.path.clone(), self.account_here(&agent)),
        };
        Some(RecentLaunch {
            place,
            host: self.launch_remote.as_ref().map(|t| t.host.clone()),
            dir,
            agent,
            account,
            model: options.model,
            permissions: options.permissions.word().to_string(),
            count: 0,
            last: 0,
        })
    }

    /// Hold `launch`, just started in the pane `pid` (or the rmux session
    /// `rmux`), until it has shown it works.
    pub(super) fn launched(
        &mut self,
        launch: Option<RecentLaunch>,
        pid: u32,
        rmux: Option<String>,
    ) {
        if let Some(launch) = launch {
            self.launch_unproven.push(Unproven {
                pid,
                rmux,
                since: Instant::now(),
                reached: false,
                launch,
            });
        }
    }

    /// Remember the launches that have worked: still running after the time
    /// within which an agent that cannot start has said so
    /// ([`tabs::QUICK_EXIT`]). One on another machine is counted from when it
    /// was reached: until then its tab is only a connection, which may be
    /// sitting at a password prompt.
    ///
    /// ponytail: a launch cctop is quit within that time of is not remembered.
    pub(super) fn tick_recent(&mut self) {
        for mut held in std::mem::take(&mut self.launch_unproven) {
            if held.since.elapsed() < tabs::QUICK_EXIT {
                self.launch_unproven.push(held);
                continue;
            }
            let Some(pid) = self
                .tabs
                .iter()
                .find_map(|tab| tab.running(held.pid, held.rmux.as_deref()))
            else {
                continue;
            };
            if held.launch.place != Place::Here && !held.reached {
                held.reached = self.reached(&held, pid);
                held.since = Instant::now();
                self.launch_unproven.push(held);
                continue;
            }
            cctop_core::recent::record(held.launch);
        }
    }

    /// Whether the launch `held`, running as `pid`, has got to its machine.
    fn reached(&self, held: &Unproven, pid: u32) -> bool {
        let r = &held.launch;
        match r.place {
            Place::Here => true,
            // Its connection is the one the launcher holds, so a host that is
            // up there has nothing left to ask.
            Place::Ssh => r
                .host
                .as_ref()
                .and_then(|host| self.ssh_states.get(host))
                .is_some_and(|s| matches!(s.conn, Conn::Ready { .. })),
            // The agent is started last, after what may have been asked.
            Place::Sandbox => has_child(pid, &r.agent),
            Place::Peer => held
                .rmux
                .as_deref()
                .and_then(cctop_core::link_health::read)
                .is_some_and(|s| s.state == cctop_core::link_health::State::Connected),
        }
    }
}

/// Whether the process `pid` has `agent` running directly under it: as a
/// program of its own, or as a script its interpreter was handed by path.
fn has_child(pid: u32, agent: &str) -> bool {
    // By thread, since a child is listed under the one that started it.
    let children: Vec<String> = std::fs::read_dir(format!("/proc/{pid}/task"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|thread| std::fs::read_to_string(thread.path().join("children")).ok())
        .collect();
    children.join(" ").split_whitespace().any(|child| {
        let line = std::fs::read(format!("/proc/{child}/cmdline")).unwrap_or_default();
        let line = String::from_utf8_lossy(&line).into_owned();
        line.split('\0')
            .take(2)
            // Not `sshfs box:/srv/claude`, whose folder is not the agent.
            .filter(|word| !word.contains(':'))
            .any(|word| word.rsplit('/').next() == Some(agent))
    })
}

/// This machine's login shell, as the launcher's own row starts it.
fn shell_here() -> Option<String> {
    std::env::var("SHELL").ok().filter(|s| !s.is_empty())
}

/// Why `r`'s account is not the one it would run as now, `names` being those
/// there are to pick from. An entry with none is refused where there is now a
/// choice: whichever was taken would be one its row does not say.
fn account_gone(r: &RecentLaunch, names: &[String], place: &str) -> Option<String> {
    match &r.account {
        Some(name) if !names.contains(name) => Some(format!("no account {name} {place} now")),
        None if !names.is_empty() => {
            Some(format!("it names no account, and there are some {place}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{key, test_app};
    use ratatui::crossterm::event::KeyCode;
    use std::sync::mpsc::{Receiver, channel};

    fn launch(place: Place, host: Option<&str>, agent: &str) -> RecentLaunch {
        RecentLaunch {
            place,
            host: host.map(str::to_string),
            dir: "/srv/api".into(),
            agent: agent.into(),
            account: None,
            model: None,
            permissions: "ask".into(),
            count: 1,
            last: 1,
        }
    }

    /// The launcher open on `list`, all of it on screen, with `box` a sibling
    /// that has claude.
    fn open(list: Vec<RecentLaunch>) -> (App, Receiver<worker::Request>) {
        let (tx, rx) = channel();
        let mut app = App::with_prefs(Plan::Retail, tx, UiPrefs::default());
        app.peer_hosts = vec![location::PeerHost {
            name: "box".into(),
            offline: None,
        }];
        app.peer_agents
            .insert("box".into(), Some(Ok(has(&["claude"]))));
        app.recent_drawn = std::cell::RefCell::new((0..list.len()).collect());
        app.launch_recent = list;
        app.launch_offer = app.recent_choices();
        app.mode = Mode::Launch;
        (app, rx)
    }

    fn has(names: &[&str]) -> cctop_core::peer::Agents {
        cctop_core::peer::Agents {
            names: names.iter().map(|n| n.to_string()).collect(),
            actions: true,
        }
    }

    fn asks(rx: &Receiver<worker::Request>) -> Vec<Ask> {
        rx.try_iter()
            .filter_map(|r| match r {
                worker::Request::Location(ask) => Some(ask),
                _ => None,
            })
            .collect()
    }

    fn gone(app: &App, n: usize) -> Option<String> {
        match &app.recent_choices()[n] {
            tabs::Choice::Recent(row) => row.gone.clone(),
            other => panic!("{other:?}"),
        }
    }

    /// What a row says is what the launch it makes is recorded as, whatever
    /// the launcher was last set to for that agent.
    #[test]
    fn a_row_is_started_with_its_own_settings_and_no_others() {
        cctop_core::peer::set_accounts("recent-box", "claude", &["default", "work"]);
        let plan = RecentLaunch {
            account: Some("work".into()),
            model: Some("opus".into()),
            permissions: "plan".into(),
            count: 0,
            last: 0,
            ..launch(Place::Peer, Some("recent-box"), "claude")
        };
        let own = RecentLaunch {
            count: 0,
            last: 0,
            ..launch(Place::Ssh, Some("devbox"), "codex")
        };
        for r in [plan, own] {
            let (mut app, _rx) = open(Vec::new());
            app.preconnect("devbox", false);
            app.ssh_states.get_mut("devbox").unwrap().agents = Some(vec!["codex".into()]);
            let yolo = harness_opts::HarnessOptions {
                options: cctop_core::launch_opts::Options {
                    model: None,
                    permissions: cctop_core::launch_opts::Permissions::Bypass,
                },
                branch: Some("feature".into()),
            };
            app.launch_options.insert(r.agent.clone(), yolo);
            assert!(app.aim_again(&r, None));
            assert_eq!(
                app.launch_record(std::slice::from_ref(&r.agent), None),
                Some(r.clone())
            );
            assert_eq!(app.options_for(&r.agent).branch, None);
        }
    }

    /// Starting a YOLO row leaves the launcher's own settings as they were.
    #[test]
    fn a_yolo_row_does_not_leave_the_next_launch_in_yolo() {
        let (mut app, _rx) = open(Vec::new());
        // No machine name, so it is refused before anything is started.
        let r = RecentLaunch {
            permissions: "bypass".into(),
            ..launch(Place::Peer, Some("-x"), "claude")
        };
        app.start_again(&r, None);
        assert!(app.tabs.is_empty());
        assert_eq!(app.options_for("claude"), Default::default());
    }

    /// Anything a row names that is no longer there is said on it.
    #[test]
    fn a_row_whose_parts_are_gone_says_which() {
        cctop_core::peer::set_accounts("box", "claude", &["default", "work"]);
        let as_work = |host: &str, agent: &str, account: Option<&str>| RecentLaunch {
            account: account.map(str::to_string),
            ..launch(Place::Peer, Some(host), agent)
        };
        let (mut app, _rx) = open(vec![
            as_work("box", "claude", Some("work")),
            as_work("box", "claude", Some("left")),
            as_work("box", "claude", None),
            as_work("box", "codex", None),
            as_work("other", "claude", Some("work")),
            RecentLaunch {
                dir: "/nonexistent/recent".into(),
                ..launch(Place::Here, None, "claude")
            },
            launch(Place::Sandbox, Some("devbox"), "claude"),
            launch(Place::Ssh, Some("devbox"), "codex"),
            RecentLaunch {
                permissions: "plan".into(),
                ..launch(Place::Peer, Some("box"), "codex")
            },
        ]);
        app.preconnect("devbox", false);
        app.ssh_states.get_mut("devbox").unwrap().agents = Some(vec!["claude".into()]);
        assert_eq!(gone(&app, 0), None);
        for (n, why) in [
            (1, "no account left"),
            (2, "names no account"),
            (3, "codex is not on box"),
            (4, "other is not linked"),
            (5, "folder is gone"),
            (6, "devbox has its own claude now"),
            (7, "codex is not on devbox"),
            (8, "no plan only mode"),
        ] {
            let said = gone(&app, n).unwrap_or_default();
            assert!(said.contains(why), "row {n}: {said:?}");
        }
        // Its key starts nothing, and says so.
        app.on_key(key(KeyCode::Char('2')));
        assert!(app.tabs.is_empty() && app.mode == Mode::Launch);

        app.peer_hosts[0].offline = Some("no answer".into());
        assert!(gone(&app, 0).unwrap().contains("offline"));
        app.peer_hosts[0].offline = None;
        let off = cctop_core::peer::Agents {
            actions: false,
            ..has(&["claude"])
        };
        app.peer_agents.insert("box".into(), Some(Ok(off)));
        assert!(gone(&app, 0).unwrap().contains("actions off"));
    }

    /// A row partly off screen is brought into view by its key, not started.
    #[test]
    fn a_row_that_was_not_drawn_whole_is_not_started() {
        let shell = launch(Place::Ssh, Some("devbox"), SHELL);
        let (mut app, rx) = open(vec![shell.clone(), shell]);
        *app.recent_drawn.borrow_mut() = vec![0];
        app.on_key(key(KeyCode::Char('2')));
        assert_eq!(app.launch_cursor, 1);
        assert_eq!(app.recent_wait, None);
        assert!(asks(&rx).is_empty());
    }

    /// An ssh row waits for its host, off the drawing thread, and starts only
    /// if the host still has the agent and the folder. Any other key calls it
    /// off.
    #[test]
    fn an_ssh_row_asks_its_host_before_it_starts() {
        let (mut app, rx) = open(vec![launch(Place::Ssh, Some("devbox"), "codex")]);
        let connected = || Answer::Connected {
            host: "devbox".into(),
            result: Ok("/home/me".into()),
        };
        app.on_key(key(KeyCode::Char('1')));
        assert_eq!(asks(&rx), [Ask::Connect("devbox".into())]);
        assert!(app.recent_note().is_some());
        app.got_location(connected());
        assert!(asks(&rx).contains(&Ask::Agents("devbox".into())));
        app.got_location(Answer::Agents {
            host: "devbox".into(),
            result: Ok(vec!["codex".into()]),
        });
        let check = Ask::Check {
            host: "devbox".into(),
            path: "/srv/api".into(),
        };
        assert_eq!(asks(&rx), std::slice::from_ref(&check));
        let missing = || Answer::Checked {
            host: "devbox".into(),
            path: "/srv/api".into(),
            result: Ok(RemoteFacts::default()),
        };
        app.got_location(missing());
        assert!(app.tabs.is_empty() && app.mode == Mode::Launch);
        assert!(
            gone(&app, 0)
                .unwrap()
                .contains("folder is gone from devbox")
        );

        // Pressed again, it is asked again; and a key in between calls it off.
        app.on_key(key(KeyCode::Char('1')));
        assert_eq!(asks(&rx), [check]);
        app.on_key(key(KeyCode::Down));
        app.got_location(missing());
        assert_eq!(gone(&app, 0), None, "nobody was waiting");

        app.ssh_states.get_mut("devbox").unwrap().conn = Conn::Offline("no route to host".into());
        app.advance_recent(0);
        assert!(gone(&app, 0).unwrap().contains("no route to host"));
    }

    /// Only a launch still running after an agent that cannot start would
    /// have ended is remembered, and one on a sibling only once its tunnel
    /// has been up.
    #[test]
    fn a_launch_is_remembered_once_it_has_worked() {
        let mut app = test_app();
        let pane = tabs::Pane::for_test("claude");
        let pid = pane.pid;
        app.tabs.push(tabs::Tab::new(pane));
        let Some(long_ago) = Instant::now().checked_sub(tabs::QUICK_EXIT) else {
            return;
        };
        let mut hold = |dir: &str, place, pid, since| {
            app.launch_unproven.push(Unproven {
                pid,
                rmux: None,
                since,
                reached: false,
                launch: RecentLaunch {
                    dir: dir.into(),
                    ..launch(place, (place != Place::Here).then_some("box"), "claude")
                },
            })
        };
        hold("/proven/works", Place::Here, pid, long_ago);
        hold("/proven/ended", Place::Here, pid + 1, long_ago);
        hold("/proven/young", Place::Here, pid, Instant::now());
        hold("/proven/unreached", Place::Peer, pid, long_ago);
        hold("/proven/asking", Place::Sandbox, pid, long_ago);
        hold("/proven/no-host", Place::Ssh, pid, long_ago);
        app.tick_recent();
        let kept: Vec<String> = cctop_core::recent::load()
            .into_iter()
            .map(|r| r.dir)
            .filter(|d| d.starts_with("/proven/"))
            .collect();
        assert_eq!(kept, ["/proven/works"]);
        assert_eq!(app.launch_unproven.len(), 4, "the rest are still waited on");
    }

    /// The agent under a sandbox is found among what that process started.
    #[test]
    fn an_agent_is_found_under_the_process_that_started_it() {
        // `cat` ends, and `sh` with it, when this end of its input is dropped.
        let mut sh = std::process::Command::new("sh")
            .args(["-c", "cat; :"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("sh");
        cctop_core::test_wait::wait_until(cctop_core::test_wait::PATIENCE, || {
            has_child(sh.id(), "cat").then_some(())
        })
        .expect("found");
        assert!(!has_child(sh.id(), "claude"));
        drop(sh.stdin.take());
        let _ = sh.wait();
    }
}
