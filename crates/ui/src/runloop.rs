//! Process entry, terminal setup, and the loop that turns events into redraws.
//!
//! This is the only part of the UI that owns the terminal itself and the
//! threads feeding it — quota, fleet hosts, the release check. `App` is state
//! plus the methods that change it; nothing in it knows about `crossterm`,
//! panics, or how often a walk is due. Keeping the loop here means the state
//! can be built and driven by a test without a terminal anywhere near it.

use super::worker::{Response, spawn_worker};
use super::*;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, Event,
};
use ratatui::crossterm::execute;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use cctop_core::quota::INTERVAL_SECS as QUOTA_INTERVAL_SECS;

/// How often the poller wakes to see whether any provider is due.
const QUOTA_TICK: Duration = Duration::from_secs(10);

/// Gap between full directory walks.
///
/// Only a walk can notice a session that didn't exist before, and it costs one
/// `stat` per transcript ever recorded — thousands of them, nearly all belonging
/// to sessions that ended long ago. A filesystem watch reports creations and
/// removals as they happen, so this is the safety net for whatever the watch
/// misses (or for when no watch could be established at all) rather than the way
/// new sessions are normally found. `r` still forces one immediately.
const FULL_WALK_INTERVAL: Duration = Duration::from_secs(60);

/// Choose the palette for this run, on the thread that will draw, and tell the
/// agents cctop hosts which one it is.
///
/// Public because `cctop claude` hosts its agent before [`run`] starts, and
/// that agent's first question about the terminal's colours can arrive before
/// `run` would have chosen anything: it would be told dark under a light theme.
/// So the binary calls this first, and `run` skips it when it has been done.
///
/// Before `ratatui::init`, because `auto` asks the terminal for its background
/// and reads the answer off stdin, which nothing else may be reading yet.
/// Hosting an agent does not read stdin — the shim's input pump is `cctop
/// run`'s, not `host`'s — so choosing this before the agent starts is as safe
/// as choosing it in `run` was.
pub fn choose_palette() {
    let settings = cctop_core::settings::Settings::load();
    theme::init_from_env(settings.theme.as_deref());
    theme::tell_hosted_agents();
    // Here too, for the same agent: `pane_size` sizes it before the first
    // frame, and has to know which side the bar will take room from.
    crate::render::set_tab_bar(crate::render::TabBar::from_name(
        settings.tab_bar.as_deref(),
    ));
}

/// Run the UI. `hosted` is an agent cctop launched for this session, which it
/// shows attached and outlives by nothing: when the agent exits, so does cctop,
/// so `cctop claude` gets you back to your shell the way `claude` would.
///
/// The three flags the UI reads are taken one by one rather than as the
/// command line they came from: the parser is the binary's, above the UI. So is
/// `start_server`, which is how the table is served to a browser from here.
pub fn run(
    plan: cctop_core::pricing::Plan,
    delay: f64,
    hosts: &[String],
    hosted: Option<cctop_core::shim::Hosted>,
    start_server: crate::StartServer,
) -> anyhow::Result<i32> {
    // Before anything draws, and once: the palette is read by every widget and
    // must not change under them mid-run. Usually already done by the caller,
    // which has to choose it before hosting an agent — see `choose_palette`.
    if !theme::chosen() {
        choose_palette();
    }

    let (req_tx, req_rx) = channel::<Request>();
    let (res_tx, res_rx) = channel::<Response>();
    let worker = spawn_worker(plan, req_rx, res_tx.clone());

    // Pricing and quota are network-bound; keep both off the UI thread.
    {
        let tx = res_tx.clone();
        std::thread::spawn(move || {
            cctop_core::pricing::refresh_pricing_blocking();
            let _ = tx.send(Response::PricingReady);
        });
    }
    spawn_quota_poller(res_tx.clone());
    let outage_recheck = std::sync::Arc::default();
    super::outage::spawn_poller(res_tx.clone(), std::sync::Arc::clone(&outage_recheck));
    let hosts = cctop_core::fleet::Host::collect(hosts);
    for host in &hosts {
        spawn_host_poller(host.clone(), res_tx.clone());
    }
    // The other cctops on the Cloudflare account, found rather than named,
    // arriving as the same `Remote` responses an ssh host's poller sends.
    {
        let tx = res_tx.clone();
        let mut told: HashMap<String, String> = HashMap::new();
        let hosts = hosts.clone();
        cctop_core::peer::spawn(move |machine, snapshot| {
            // Its rows are already coming over ssh.
            if hosts.iter().any(|h| h.is_sibling(machine)) {
                return true;
            }
            let Some(snapshot) = snapshot else {
                told.remove(machine);
                let host = machine.to_string();
                return tx.send(Response::RemoteGone { host }).is_ok();
            };
            let answered = matches!(snapshot, cctop_core::fleet::Snapshot::Rows(_));
            if tx
                .send(Response::Remote {
                    host: machine.to_string(),
                    snapshot,
                })
                .is_err()
            {
                return false;
            }
            // The version came with the rows (`peer::VERSION_HEADER`), so it
            // costs no round trip of its own, and goes the way an ssh host's
            // probe does — once per version, not once per poll. A sibling
            // too old to name one sends nothing here: not known is not
            // older, and gets no marker.
            if let Some(version) = answered
                .then(|| cctop_core::peer::find(machine))
                .flatten()
                .and_then(|peer| peer.version())
                && told.get(machine) != Some(&version)
            {
                told.insert(machine.to_string(), version.clone());
                let _ = tx.send(Response::RemoteVersion {
                    host: machine.to_string(),
                    probe: cctop_core::fleet::Probe::Version(version),
                });
            }
            true
        });
    }

    // One cached check per day, off the UI thread. Only ever reports: replacing
    // the binary stays behind an explicit `--update`. A build output is told
    // nothing at all — the hint's whole call to action is `--update`, which
    // refuses on a file cargo is keeping books on.
    if !cctop_core::update::built_by_cargo() {
        std::thread::spawn(move || {
            if let Some(version) = cctop_core::update::available_update() {
                let _ = res_tx.send(Response::UpdateAvailable(version));
            }
        });
    }

    let mut app = App::new(plan, req_tx.clone());
    // The flag the panel sets to ask the poller for a recheck now.
    app.outage.recheck = outage_recheck;
    app.refresh_secs = delay;
    app.start_server = Some(start_server);
    // With nothing to put in it, HOST is a column of one repeated word. Hidden
    // through the same mechanism the user has, so `$CCTOP_COLUMNS_HIDE` and this
    // cannot disagree about what is on screen.
    if hosts.is_empty() {
        app.hidden_columns.push(ColumnId::Host);
        app.host_auto_hidden = true;
    }
    // The conversations and serves that reach back to a remote row ask the
    // `Host`, not the row — the row only knows the machine's name.
    app.remote_hosts = hosts;
    // A serve the last run left on comes back the same way, with the same
    // kind of link. Set only after the hosts above, since the server is handed
    // them; stopping on purpose is what clears the memory.
    app.resume_serving();
    // And PROFILE, which most machines have exactly one of. A column repeating
    // `default` down every row is a column that answers nothing.
    if cctop_core::config::profile_count() <= 1 {
        app.hidden_columns.push(ColumnId::Profile);
    }
    // Ahead of the first walk, so the first table already attributes processes
    // by what the agents said rather than by the guess that stands in when
    // nothing has.
    if !app.reports.claims.is_empty() {
        let _ = req_tx.send(Request::HookClaims(app.reports.claims.clone()));
    }
    let _ = req_tx.send(Request::Refresh);

    // Tabs backed by rmux outlive cctop. Reattach them before the first frame
    // so reopening the dashboard restores the workspace rather than making the
    // user find and reopen every surviving agent through the launcher.
    app.restore_running_tabs();
    app.land_after_switch();

    // Attach before the first frame: the agent cctop was asked to launch is the
    // reason it is running, so it should be on screen and not behind a keypress.
    // Its own session row appears later, once it has written a transcript.
    let mut hosted = hosted;
    if let Some(hosted) = hosted.as_ref() {
        app.hosted = Some((hosted.pid, hosted.label.clone()));
        app.attach_hosted();
    }

    // `ratatui::init` installs a hook that leaves the alt screen and raw mode on
    // panic, but it knows nothing about the mouse capture enabled below, nor does
    // its restore path make the cursor visible again. Without this, a panic can
    // leave the user's shell receiving mouse escape sequences or with no cursor.
    //
    // Ours replaces ratatui's rather than running before it, because the hook is
    // the whole process's and ratatui's restores the terminal whichever thread
    // panicked: a parser tripping over one transcript on a background thread
    // dropped the dashboard's screen while the dashboard went on drawing — and
    // so did a panic that was caught and dealt with. Only this thread's ends
    // cctop, so only this thread's gives the terminal back; any other is
    // recorded, and not printed over the screen.
    let previous_hook = std::panic::take_hook();
    let mut terminal = ratatui::init();
    let ui_thread = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().id() == ui_thread {
            restore_terminal();
            previous_hook(info);
        } else {
            cctop_core::telemetry::record_panic(info);
            cctop_core::elog::event(
                "panic",
                "background",
                serde_json::json!({ "said": info.to_string() }),
            );
        }
    }));
    // Light mode has to own the terminal's default colours. A Reset cell
    // (Clear, unstyled help text, a column with no hue of its own) otherwise
    // punches through to whatever the emulator was — dark ink on a dark
    // ground, which is how white mode used to look like nothing.
    if theme::variant() == theme::Variant::Light {
        let _ = execute!(
            std::io::stdout(),
            ratatui::crossterm::style::SetColors(ratatui::crossterm::style::Colors::new(
                ratatui::crossterm::style::Color::Black,
                ratatui::crossterm::style::Color::White,
            )),
        );
    }
    quit_on_signals();
    let _ = execute!(std::io::stdout(), crossterm::style::Print(MOUSE_ON));
    // Bracketed paste, so a paste arrives as one `Event::Paste` instead of as
    // one `Event::Key` per character. Without it there is no way to tell a paste
    // from typing, and the newlines in a pasted message reach the agent as the
    // Enter that submits it — a five-line paste asking five questions.
    let _ = execute!(std::io::stdout(), EnableBracketedPaste);
    // Ask the terminal to tell Shift+Enter apart from Enter, which it otherwise
    // cannot: both are a carriage return, and a terminal has no other way to
    // send the difference. An agent in a pane wants that difference badly —
    // Shift+Enter is how you write a second line of a prompt without submitting
    // the first — and until cctop asks for it, the keypress reaches cctop as a
    // plain Enter and the distinction is lost before any pane could carry it.
    //
    // Only the disambiguating flag, and only where the terminal says it can:
    // the richer flags report key releases and repeats, which would double
    // every keystroke cctop already handles. Terminals without the protocol are
    // left alone, and there Shift+Enter stays what it has always been.
    if crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false) {
        let _ = execute!(
            std::io::stdout(),
            event::PushKeyboardEnhancementFlags(
                event::KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
            )
        );
    }

    // Established before the loop so the first tick already has it; `None` just
    // means discovery falls back to the periodic walk.
    let watch = cctop_core::watch::Watch::start();
    app.listener = cctop_core::hook::Listener::start();
    // Shim sockets left by a cctop that died on a signal. Off the first
    // frame's path: it is a connect per file, and there were hundreds.
    std::thread::spawn(cctop_core::shim::sweep);
    app.yolo = cctop_core::yolo::Auto::new(true);
    // Hooks are brought in line with this binary at every start — a cctop
    // that was moved or deleted, events an older one did not know, entries in
    // an older one's form — on a thread of its own, so the first frame never
    // waits on reading five agents' config files. What it fixed, or could not,
    // arrives as a toast when it is done; see `App::tick_hook_repair`.
    let project = app.hook_project();
    app.start_hook_repair(move || cctop_core::hook::repair(project.as_deref()));
    // Once per launch: the Cost panel's "today" reading $0.00 for work done
    // this morning is the symptom, and nothing on it says the clock is why.
    if let Some(why) = cctop_core::util::unzoned_over_ssh() {
        app.set_status(why);
    }

    let result = event_loop(
        &mut app,
        &mut terminal,
        &res_rx,
        &req_tx,
        watch.as_ref(),
        hosted.as_mut(),
    );

    // Before the terminal is restored, so the agent's hangup does not race the
    // screen being handed back. Clearing the tabs only ends the panes; a
    // rmux-backed one is a client, and the agent behind it is left running —
    // which is the point, and so worth saying out loud on the way out.
    let had_tabs = !app.open_rmux().is_empty();
    app.tabs.clear();
    drop(hosted);

    // Asked after the clients are gone, and asked of rmux rather than of the
    // tabs: an agent left running by an earlier cctop is just as reachable as
    // one from this run, and the line below is the only thing that tells anyone
    // they are there at all.
    let left_running = match had_tabs {
        true => cctop_core::rmux::sessions(),
        // Nothing here ever touched rmux, so nothing here is owed an account of
        // what is in it.
        false => Vec::new(),
    };

    restore_terminal();
    // Here rather than at the end: it shows the cursor again and prints if it
    // cannot, and the terminal may close during the wait below.
    drop(terminal);

    // An agent a move left stopped — quit mid-move, or a far side that could
    // not say whether it kept a copy — stays stopped: continuing it here could
    // make two agents writing one conversation. Said, so it is not a mystery.
    if let Some((pid, machine)) = cctop_core::migrate::send::in_flight() {
        eprintln!(
            "A move to {machine} did not finish. {}",
            cctop_core::migrate::send::left_stopped(pid, &machine)
        );
    }

    // After the restore, so it lands on the terminal the user is handed back
    // rather than inside the alternate screen that is about to be torn down.
    if !left_running.is_empty() {
        println!(
            "{} still running in rmux; `cctop` then `t` to get back to {}.",
            cctop_core::util::plural(left_running.len(), "agent"),
            if left_running.len() == 1 {
                "it"
            } else {
                "them"
            },
        );
    }

    // Before the wait, which Ctrl+C may end.
    app.save_prefs();
    let _ = req_tx.send(Request::Shutdown);
    // The worker persists newly extracted transcript data while shutting down.
    // Joining it matters: returning from main immediately would otherwise kill
    // the detached thread mid-save, forcing every launch to parse all sessions
    // from scratch again.
    //
    // Within reason: the save is a cache, and behind a slow request — a cold
    // first walk of a big history, say — the shell's prompt would wait for all
    // of it with nothing on screen to say why.
    wait_for_worker(&worker, &res_rx, &app.tx, WORKER_GRACE);
    // The ssh masters the directory field started, unless a sandbox still holds
    // a lease on one. A tab that is plain ssh holds none, and needs none: a
    // master let go of finishes the sessions it carries before it exits.
    cctop_core::ssh_master::release_all();
    // For whatever main still has to say.
    forget_dead_terminal();
    result
}

/// How long quitting waits for the worker to finish and save.
const WORKER_GRACE: Duration = Duration::from_secs(3);

/// Wait for the worker to end: up to `grace`, and past it for as long as a
/// delete, a stop or a send the person confirmed is still behind other work.
/// Only the cache save may be given up on.
fn wait_for_worker(
    worker: &std::thread::JoinHandle<()>,
    answers: &Receiver<Response>,
    asked: &super::worker::ToWorker,
    grace: Duration,
) {
    let quitting = Instant::now();
    let mut said = false;
    while !worker.is_finished() {
        if let Ok(answer) = answers.recv_timeout(Duration::from_millis(5)) {
            asked.answered(&answer);
        }
        if quitting.elapsed() < grace {
            continue;
        }
        let left = asked.unanswered();
        if left == 0 {
            break;
        }
        if !std::mem::replace(&mut said, true) {
            use std::io::Write;
            // The loop that read the flag has ended, so without this Ctrl+C
            // would do nothing here.
            // SAFETY: restores the default action.
            unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) };
            // Not `eprintln!`, which panics if the terminal has gone.
            let _ = writeln!(
                std::io::stderr(),
                "Finishing {} you asked for (delete, stop or send) before quitting; Ctrl+C gives up on it.",
                cctop_core::util::plural(left, "action"),
            );
        }
    }
}

/// Undo every terminal mode the TUI may have changed.
///
/// Mouse tracking, asked for by hand rather than through crossterm's
/// `EnableMouseCapture`.
///
/// The difference is `?1003h`, which crossterm turns on and this does not. That
/// is *any-motion* tracking: the terminal reports a bare hover, one sequence per
/// cell the pointer crosses, with no button held. cctop has never used one —
/// `on_mouse` drops movement, and switching tabs on a hover would drag you out
/// of the agent you are typing into — so the whole stream was noise.
///
/// Noise with a cost, though. A hover report is `\x1b[<35;79;14M`, and a reader
/// that takes it across two reads loses the `\x1b[` and keeps the rest, which
/// lands in whatever is being typed into as the literal text `<35;79;14M`. That
/// needs a machine lagging enough to split a read mid-sequence and a pointer
/// moving through it — which is exactly when it was reported. Presses, drags and
/// the wheel are all still asked for, so nothing cctop reads is lost; there is
/// simply no longer a report for every pixel of hover to be torn in half.
///
/// `?1000h` presses and releases, `?1002h` drags, `?1006h` the SGR encoding that
/// can name a column past 223.
///
/// `?1003l` first, turning any-motion *off*: asking only for the modes above
/// leaves one already on exactly as it was, and a program that ran in this
/// terminal before cctop — an agent in fullscreen, a cctop that died — can have
/// left it on. The hover stream it keeps sending is what gets torn.
const MOUSE_ON: &str = "\x1b[?1003l\x1b[?1000h\x1b[?1002h\x1b[?1006h";

/// Set by a SIGTERM, SIGHUP, SIGINT or SIGQUIT, and read by the loop as a quit.
static SIGNALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn on_quit_signal(_: libc::c_int) {
    SIGNALLED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Turn the signals that would end cctop on the spot into a quit.
///
/// Left to their defaults, a `kill`, a closed ssh window or a service manager
/// stopping cctop ends it mid-frame, and the shell is handed back in raw mode
/// on the alternate screen with mouse reporting on — a terminal that looks
/// dead until `reset`. Through the loop instead, they take the same way out a
/// typed quit does: panes ended, then [`restore_terminal`].
///
/// A flag rather than the restore itself, because almost nothing is safe to do
/// inside a handler and an atomic store is. The loop wakes at least once per
/// `idle_wait` to see it; glibc's `signal` restarts the interrupted `poll`, so
/// the read in progress is not turned into an error on the way.
fn quit_on_signals() {
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT] {
        // SAFETY: the handler only performs an atomic store.
        unsafe {
            libc::signal(
                signal,
                on_quit_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
    }
}

/// Wait up to `wait` for input on the terminal at `fd`, and say whether it is
/// still there: `false` once its other end has closed.
///
/// A closed ssh window sends SIGHUP, but only to the session the terminal
/// controls, and a program a multiplexer started directly in a pane need not
/// be in it — zellij closing a pane takes the pty away and tells cctop
/// nothing. crossterm cannot be the one to notice: once the terminal hangs up,
/// every read is an end of file or EIO, and its read loop retries those for
/// ever, timeout or not. So `event::poll` never returns, the loop never gets
/// to see a SIGTERM either, and cctop runs flat out until it is killed — one
/// did for nineteen days on a shared server, still holding the account
/// tunnel, so every newer cctop there got a quick tunnel instead. Asked here
/// first, the hangup is in `poll`'s answer, and crossterm is only called once
/// there is something real for it to read.
fn terminal_waits(fd: libc::c_int, wait: Duration) -> bool {
    let mut probe = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let millis = libc::c_int::try_from(wait.as_millis()).unwrap_or(libc::c_int::MAX);
    // SAFETY: one valid pollfd for the length of the call.
    let ready = unsafe { libc::poll(&mut probe, 1, millis) };
    !(ready > 0 && probe.revents & (libc::POLLHUP | libc::POLLNVAL) != 0)
}

/// Point whichever standard descriptors are a terminal that has gone at
/// /dev/null, for the way out.
///
/// ratatui reports a cursor it could not show with `eprintln!`, as others on
/// the way out say things — onto that same dead terminal, where the write
/// fails, and a failed `eprintln!` panics, inside the panic hook that restores
/// again. cctop would end in an abort instead of quitting. Written to
/// /dev/null, every one of those writes succeeds at doing nothing.
///
/// Each asked for itself: standard input may be a pipe that has ended, with
/// the terminal still there on the other two, or standard error a file.
fn forget_dead_terminal() {
    let Ok(null) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/null")
    else {
        return;
    };
    use std::os::fd::AsRawFd;
    for fd in [libc::STDIN_FILENO, libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if !terminal_waits(fd, Duration::ZERO) {
            // SAFETY: `null` is open; dup2 replaces the second.
            unsafe { libc::dup2(null.as_raw_fd(), fd) };
        }
    }
}

/// `ratatui::restore` intentionally only disables raw mode and leaves the
/// alternate screen; it does not restore cursor visibility. Keep this separate
/// so regular exits, input errors, and panics all use the same cleanup path.
///
/// The terminal may have gone by now, with nothing since the loop to notice.
fn restore_terminal() {
    forget_dead_terminal();
    // Popped unconditionally: a push that never happened pops nothing, and a
    // terminal left in the protocol would report keys to the user's shell in a
    // form it does not read.
    let _ = execute!(std::io::stdout(), event::PopKeyboardEnhancementFlags);
    let _ = execute!(std::io::stdout(), DisableBracketedPaste);
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    let _ = execute!(std::io::stdout(), Show);
    let _ = execute!(std::io::stdout(), ratatui::crossterm::style::ResetColor);
    // Not `ratatui::restore`, which prints a failure: see `forget_dead_terminal`.
    let _ = ratatui::try_restore();
    // Send Show once more after leaving the alternate screen. Some terminals
    // scope cursor state to the active screen buffer.
    let _ = execute!(std::io::stdout(), Show);
}

/// Read one machine on a timer until cctop exits.
///
/// A thread rather than a slot in the worker's queue: an ssh round trip can
/// take seconds or hang until its timeout, and the worker is what answers the
/// keyboard's refresh. One wedged host must cost only itself.
fn spawn_host_poller(host: cctop_core::fleet::Host, tx: Sender<Response>) {
    std::thread::spawn(move || {
        let mut handshake = cctop_core::fleet::Handshake::default();
        loop {
            let snapshot = host.poll();
            // Asked of the snapshot before it is sent away, and the probe sent
            // after it: the rows are the news, and the version is a footnote
            // that can wait the one extra round trip it costs.
            let ask = handshake.after(&snapshot);
            if tx
                .send(Response::Remote {
                    host: host.target.clone(),
                    snapshot,
                })
                .is_err()
            {
                // The UI has gone; so should this.
                return;
            }
            let probe = match ask {
                cctop_core::fleet::Ask::Nothing => None,
                cctop_core::fleet::Ask::Probe => Some(host.probe()),
                cctop_core::fleet::Ask::Missing => Some(cctop_core::fleet::Probe::Missing),
            };
            if let Some(probe) = probe {
                let _ = tx.send(Response::RemoteVersion {
                    host: host.target.clone(),
                    probe,
                });
            }
            std::thread::sleep(cctop_core::fleet::POLL);
        }
    });
}

/// Write every window of every account into the burn log.
///
/// Returns whether anything new was stored. Only `Ok` statuses carry windows;
/// a signed-out or throttled account has nothing to record, and recording a
/// zero for it would look exactly like an account that used none of its
/// allowance.
fn record_burn(log: &mut cctop_core::burn::Log, quota: &Quota) -> bool {
    let at = cctop_core::util::now_ms() / 1000;
    let mut stored = false;
    for (provider, profiles) in [("claude", &quota.claude), ("codex", &quota.codex)] {
        for profile in profiles {
            let cctop_core::quota::ProviderStatus::Ok(q) = &profile.status else {
                continue;
            };
            for window in &q.windows {
                stored |= log.record(
                    cctop_core::burn::key(provider, &profile.profile, window.label),
                    cctop_core::burn::Sample {
                        at,
                        pct: window.pct,
                        resets_at: window.resets_at,
                        plan: q.plan.clone(),
                    },
                );
            }
        }
    }
    stored
}

fn spawn_quota_poller(tx: Sender<Response>) {
    std::thread::spawn(move || {
        let mut quota = Quota::default();
        let (mut claude_due, mut codex_due) = (Instant::now(), Instant::now());
        // Every reading of every window passes through here, which is the only
        // place that is true — so it is where they get written down. A window
        // that resets takes its own history with it, and nothing else in cctop
        // sees a figure before that happens.
        let mut burn = cctop_core::burn::Log::load();

        loop {
            let now = Instant::now();
            let mut changed = false;

            // Each provider is paced by its own last outcome: a throttled one
            // backs off without stalling the other.
            // An account just added is asked about now; the cache answers
            // for the others, so this is one request.
            if now >= claude_due
                || cctop_core::quota::NUDGE.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                // Each profile is its own account with its own limits, so each
                // is asked separately — and paced separately, by the usage
                // cache, which answers for any account that is not due yet.
                quota.claude = cctop_core::config::accounts_for(Provider::Claude)
                    .iter()
                    .map(|profile| cctop_core::quota::ProfileQuota {
                        profile: profile.name.clone(),
                        status: cctop_core::quota::fetch_claude(profile),
                        source: profile.source,
                    })
                    .collect();
                // Woken for whichever account is due soonest. The cache holds
                // the rest, so a throttled one is not asked early on behalf of
                // another, and a healthy one is not left waiting on it.
                let delay = quota
                    .claude
                    .iter()
                    .map(|q| q.status.retry_delay_secs(QUOTA_INTERVAL_SECS))
                    .min()
                    .unwrap_or(QUOTA_INTERVAL_SECS);
                claude_due = now + Duration::from_secs(delay);
                changed = true;
            }
            if now >= codex_due {
                // Per account for the same reason as Claude's, and paced the
                // same way.
                quota.codex = cctop_core::config::accounts_for(Provider::Codex)
                    .iter()
                    .map(|profile| cctop_core::quota::ProfileQuota {
                        profile: profile.name.clone(),
                        status: cctop_core::quota::fetch_codex(profile),
                        source: profile.source,
                    })
                    .collect();
                let delay = quota
                    .codex
                    .iter()
                    .map(|q| q.status.retry_delay_secs(QUOTA_INTERVAL_SECS))
                    .min()
                    .unwrap_or(QUOTA_INTERVAL_SECS);
                codex_due = now + Duration::from_secs(delay);
                changed = true;
            }

            if changed {
                quota.fetched = true;
                // Only written when a reading actually said something new, so an
                // idle account does not rewrite the file every five minutes for
                // nothing.
                if record_burn(&mut burn, &quota) {
                    burn.save();
                }
                if tx.send(Response::Quota(Box::new(quota.clone()))).is_err() {
                    break;
                }
            }
            std::thread::sleep(QUOTA_TICK);
        }
    });
}

fn event_loop(
    app: &mut App,
    terminal: &mut ratatui::DefaultTerminal,
    res_rx: &Receiver<Response>,
    req_tx: &Sender<Request>,
    watch: Option<&cctop_core::watch::Watch>,
    mut hosted: Option<&mut cctop_core::shim::Hosted>,
) -> anyhow::Result<i32> {
    let mut last_refresh = Instant::now();
    let mut last_full_walk = Instant::now();
    let mut layout = render::Layout::default();
    let mut refresh_in_flight = true;
    // What the tab bar last looked like, while something on it was asking.
    let mut last_bar: Vec<ratatui::style::Style> = Vec::new();
    let mut last_bar_at = Instant::now();
    // Asked once: a terminal that has hung up stops answering as one.
    // SAFETY: isatty only inspects the descriptor.
    let stdin_is_tty = unsafe { libc::isatty(libc::STDIN_FILENO) } == 1;

    loop {
        // Drain everything the workers have produced.
        // Whether any of it changed the table, which is also the question
        // "does the page need telling" — see the feed below the loop.
        let mut annotated_rows_changed = false;
        // Only a refresh can move a session between busy and waiting, so the
        // notifier is fed here rather than once per loop iteration — that would
        // rebuild its map five times a second over rows that hadn't moved.
        let mut rows_changed = false;
        loop {
            let answer = res_rx.try_recv();
            if let Ok(answer) = &answer {
                app.tx.answered(answer);
            }
            match answer {
                Ok(Response::Discovered(sessions)) => {
                    app.adopt_local(sessions);
                    app.loaded = true;
                    app.stats = cctop_core::loader::compute_stats(&app.sessions);
                    app.refilter();
                    rows_changed = true;
                }
                Ok(Response::Annotated(session)) => {
                    // Match on the key's two fields rather than on `key()`: that
                    // formats a String per candidate, so a scan over thousands of
                    // rows allocated thousands of times — per arriving row, on the
                    // thread that also has to answer the keyboard.
                    // `remote.is_none()` is part of the identity, not a
                    // nicety: the worker only ever reports local rows, and a
                    // remote session that happened to share an id would be
                    // overwritten by one from this machine.
                    let found = app.sessions.iter_mut().find(|s| {
                        s.remote.is_none()
                            && s.provider == session.provider
                            && s.session_id == session.session_id
                    });
                    if let Some(existing) = found {
                        *existing = *session;
                    } else {
                        app.sessions.push(*session);
                    }
                    annotated_rows_changed = true;
                }
                Ok(Response::Sessions(payload)) => {
                    let (sessions, stats) = *payload;
                    app.adopt_local(sessions);
                    app.loaded = true;
                    app.adopt_stats(stats);
                    app.push_history();
                    app.refilter();
                    cctop_core::elog::event(
                        "scan",
                        "refresh",
                        serde_json::json!({"sessions": app.sessions.len(), "kind": "full"}),
                    );
                    refresh_in_flight = false;
                    annotated_rows_changed = false;
                    rows_changed = true;
                }
                Ok(Response::LiveRows(payload)) => {
                    let (rows, stats) = *payload;
                    for row in rows {
                        let found = app.sessions.iter_mut().find(|s| {
                            s.remote.is_none()
                                && s.provider == row.provider
                                && s.session_id == row.session_id
                        });
                        match found {
                            Some(existing) => *existing = row,
                            // A session that started since the last full walk.
                            None => app.sessions.push(row),
                        }
                    }
                    app.adopt_stats(stats);
                    app.loaded = true;
                    app.push_history();
                    app.refilter();
                    cctop_core::elog::event(
                        "scan",
                        "refresh",
                        serde_json::json!({"sessions": app.sessions.len(), "kind": "live"}),
                    );
                    refresh_in_flight = false;
                    rows_changed = true;
                }
                Ok(Response::Data(key, data)) => {
                    // Discard results for a session the user has already left.
                    if key == app.panel_key {
                        // The one place the cache is copied rather than shared,
                        // and deliberately so. `App::panel_data` is a plain
                        // `SessionData` because every panel reads it that way,
                        // and the panel is the reader that actually wants the
                        // fields that make an extraction large — the tool
                        // history and the context series. The row path reads
                        // fifteen scalars and shares; this is one session, on
                        // selection, and it is where the copy belongs.
                        app.panel_data = Some(Arc::unwrap_or_clone(data));
                        app.panel_unread = None;
                        app.needs_redraw = true;
                    }
                }
                Ok(Response::DataUnread(key, why)) => {
                    if key == app.panel_key {
                        app.panel_unread = Some(why);
                        app.needs_redraw = true;
                    }
                }
                Ok(Response::Clipboard { pane, text }) => app.got_clipboard(pane, text),
                Ok(Response::FileDiff {
                    path,
                    result,
                    colours,
                }) => app.got_file_diff(path, result, colours),
                Ok(Response::Changes { key, result }) => app.got_changes(key, result),
                Ok(Response::Sidebar { key, answer }) => app.got_sidebar(key, answer),
                Ok(Response::Schedules { said, rows }) => {
                    app.schedules = rows;
                    if let Some(said) = said {
                        app.set_status(said);
                    }
                    app.needs_redraw = true;
                }
                Ok(Response::AwayDetails(details)) => app.got_away_details(details),
                Ok(Response::Worktrees(rows)) => app.got_worktrees(rows),
                Ok(Response::WorktreeSize { path, bytes }) => app.got_worktree_size(path, bytes),
                Ok(Response::WorktreeDone(result)) => app.got_worktree_done(result),
                Ok(Response::PullRequest(event)) => app.got_pull_request(event),
                Ok(Response::Move(event)) => app.got_move(event),
                Ok(Response::Checkpoints { key, result }) => app.got_checkpoints(key, result),
                Ok(Response::Rewound { key, result }) => app.got_rewound(key, result),
                Ok(Response::Quota(q)) => {
                    // Before the new reading replaces the old: the notifier's
                    // edge is between the two, so it has to see this one first.
                    for text in app.notify.observe_quota(&q) {
                        app.announce_quota_freed(&text);
                    }
                    app.quota = *q;
                    // The poller has just written whatever this reading added,
                    // so this is the one moment the log is known to have moved.
                    app.burn = cctop_core::burn::Log::load();
                    app.needs_redraw = true;
                }
                Ok(Response::ProviderStatus(page, status)) => {
                    app.outage.status.set(page, *status);
                    // Handed to a served page now rather than at the next
                    // refresh, so the browser and the footer change together.
                    app.feed_serving();
                    app.needs_redraw = true;
                }
                Ok(Response::Location(answer)) => app.got_location(answer),
                Ok(Response::Repos(repos)) => {
                    // Kept, not offered: see `App::got_repos`. Rebuilding the
                    // list here would move the highlight under a cursor that is
                    // already in the field.
                    app.got_repos(repos);
                }
                Ok(Response::UpdateAvailable(version)) => {
                    app.update_available = Some(version);
                    app.needs_redraw = true;
                }
                Ok(Response::PricingReady) => {
                    // Cached costs were computed without rates; recompute them.
                    let _ = req_tx.send(Request::Refresh);
                    refresh_in_flight = true;
                }
                Ok(Response::Terminated {
                    session_key,
                    result,
                }) => match result {
                    Ok(stopped) => {
                        app.set_status(match stopped {
                            cctop_core::proc::Stopped::Signalled => {
                                "Termination signal sent".to_string()
                            }
                            cctop_core::proc::Stopped::AlreadyExited => {
                                format!("{session_key} had already exited")
                            }
                        });
                        let _ = req_tx.send(Request::Refresh);
                        refresh_in_flight = true;
                    }
                    Err(error) => {
                        app.set_status(format!("Could not stop {session_key}: {error}"));
                    }
                },
                Ok(Response::Deleted {
                    session_key,
                    result,
                }) => {
                    app.deleting.remove(&session_key);
                    match result {
                        Ok(()) => {
                            app.sessions.retain(|session| session.key() != session_key);
                            app.marked.remove(&session_key);
                            app.stats = cctop_core::loader::compute_stats(&app.sessions);
                            app.refilter();
                            app.set_status("Deleted session");
                        }
                        Err(error) => {
                            app.set_status(format!("Could not delete {session_key}: {error}"))
                        }
                    }
                }
                Ok(Response::KeysSent { tag, result }) => app.keys_sent(tag, result),
                Ok(Response::Remote { host, snapshot }) => {
                    // The account's own listing is read here rather than on a
                    // timer of its own: a machine that names a cctop and
                    // cannot be read has to be said once, and this is the
                    // beat it is said on.
                    app.refresh_unreadable_machines();
                    match snapshot {
                        cctop_core::fleet::Snapshot::Rows(rows) => {
                            if !rows.is_empty() && std::mem::take(&mut app.host_auto_hidden) {
                                app.hidden_columns.retain(|c| *c != ColumnId::Host);
                            }
                            app.remote_down_told.remove(&host);
                            app.remote_errors.remove(&host);
                            app.remote_read_at.insert(host.clone(), Instant::now());
                            app.remotes.insert(host, rows);
                        }
                        // The last good snapshot is kept rather than blanked: a
                        // dropped ssh connection has not stopped those agents,
                        // and an empty machine is a stronger claim than a stale
                        // one. The footer says the reading is old.
                        cctop_core::fleet::Snapshot::Failed(why) => {
                            // Said once, because the reason for a machine
                            // being down is otherwise never on screen: a
                            // machine with no rows has no row to open, and
                            // the footer's dot says that it is down without
                            // saying why.
                            if app.remote_down_told.insert(host.clone()) {
                                app.set_status(format!("{host} is not answering: {why}"));
                            }
                            app.remote_errors.insert(host, why);
                        }
                    }
                    app.merge_remotes();
                    rows_changed = true;
                }
                Ok(Response::RemoteGone { host }) => {
                    app.forget_machine(&host);
                    rows_changed = true;
                }
                Ok(Response::RemoteVersion { host, probe }) => {
                    app.got_remote_version(host, probe);
                    // The HOST cell's marker rides on the rows, which are
                    // stamped as they are merged back in.
                    app.merge_remotes();
                    rows_changed = true;
                }
                Ok(Response::RemoteUpdated { host, result }) => app.remote_updated(host, result),
                Ok(Response::Scanned { query, hits }) => app.scanned(query, hits),
                Ok(Response::Recalled(answer)) => app.recalled(*answer),
                Ok(Response::Insight(text)) => {
                    app.insight = Some(text);
                    app.insight_scroll = 0;
                }
                Ok(Response::Wrapped(year)) => app.got_wrapped(year),
                Ok(Response::Chat {
                    key,
                    agent,
                    before,
                    result,
                }) => app.got_chat(key, agent, before, result),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        // A permission prompt whose grace has run out is news, and nothing is
        // going to send an event to say so — the event that would have spared
        // us is the one that did not arrive.
        rows_changed |= app.promote_matured_prompts();
        if annotated_rows_changed || rows_changed {
            // Extraction rebuilds each subagent from its transcript, which
            // cannot know what a hook already reported, so the hook's answer is
            // reapplied to every batch of rows that replaces them. The same
            // goes for the permission mode, which no transcript records at all.
            app.apply_finished_agents();
            app.apply_reports();
            // After the hooks, because a row's liveness is what decides whether
            // it can still race anyone, and cheap enough to redo wholesale:
            // it compares paths already in memory and reads no transcript.
            app.collisions = cctop_core::collide::apply(&mut app.sessions);
            app.title_launched_tabs();
            app.hear_ultracode();
        }
        // Before the bells: a YOLO prompt answered here is one nobody needs
        // ringing for. Unthrottled when the rows just moved, since that is
        // when a prompt goes up; on a slow clock otherwise, for a switch that
        // was flipped by another cctop while nothing here changed.
        rows_changed |= app.tick_yolo(annotated_rows_changed || rows_changed);
        if annotated_rows_changed {
            // A burst can contain hundreds of rows. Recompute and sort once
            // after draining it rather than once per transcript.
            app.stats = cctop_core::loader::compute_stats(&app.sessions);
            app.refilter();
        }
        if rows_changed {
            app.check_bells();
            app.tick_worktrees();
        }
        // After everything this pass could have queued a bell for — the rows
        // above, a quota window freed while draining — so a moment that
        // brought several kinds of news rings once and says all of them.
        app.notify.ring_pending();
        // The page gets what the table has, and only when it changed. This is
        // also what wakes a browser: its event stream is parked on the version
        // this bumps, so a page updates when the table does rather than on a
        // clock of its own.
        if rows_changed || annotated_rows_changed {
            app.feed_serving();
        }

        app.sync_panel_data();
        app.sync_changes();
        app.sync_sidebar();
        app.tick_scan();
        app.tick_recall();

        // Every tab, not just the visible one: an agent whose output nobody
        // reads eventually blocks on writing it.
        let mut drawn = false;
        for tab in &mut app.tabs {
            drawn |= tab.pump();
        }
        let mut panes = app.tabs.iter_mut().flat_map(|tab| &mut tab.panes);
        if panes.any(|pane| pane.view.take_refused()) {
            app.set_status("The agent is not reading its input, so some of it was dropped");
        }
        drawn |= app.pump_preview();
        // After the pump, so the verdict is about what was just drawn. A row
        // that the screen moves is restamped here rather than on the next walk,
        // and everything a moved row feeds is told the same way it is above: a
        // permission prompt is worth the bell the frame it appears.
        if app.read_screens() {
            app.apply_reports();
            app.tick_yolo(true);
            app.check_bells();
            app.notify.ring_pending();
            app.feed_serving();
            app.needs_redraw = true;
        }
        // An agent that said what it wanted says it once, to the person who
        // just looked: the tab colour is the alarm, this is the message. Here
        // rather than on the keypress that focused the pane — a bell arriving
        // while you are already on it has also been seen, and a tab you switch
        // away from must keep its bell rather than have it cleared by the tick.
        if let Some(note) = app.focused_pane().and_then(tabs::Pane::answer_bell) {
            app.set_status(note);
        }
        let mut saved = Vec::new();
        let mut died = Vec::new();
        let closed = app
            .tabs
            .iter_mut()
            .fold(false, |any, tab| tab.reap(&mut saved, &mut died) | any);
        for (path, finished) in &saved {
            app.set_status(cctop_core::cast::stopped_message(path, finished));
        }
        // On the status line as well as the pane, because the pane is only
        // seen from its own tab and an agent that dies in another is news.
        for note in died {
            app.set_status(note);
        }
        if closed {
            app.drop_empty_tabs();
        }
        app.pump_add_account();
        // After the reap, so a tab this cctop has just lost is not immediately
        // re-added by a listing taken before its session went.
        app.sync_shared_tabs();
        if drawn || closed {
            app.needs_redraw = true;
        }

        // Hook events arrive whenever an agent hits one, which is not on any
        // tick of ours, so they are drained here alongside everything else.
        if let Some(events) = app.listener.as_ref().map(cctop_core::hook::Listener::drain) {
            let (changed, lifecycle) = app.apply_hooks(events);
            app.needs_redraw |= changed;
            // A session that has just begun or ended is a row to find or forget
            // now. Waiting for the next poll would leave an agent the user just
            // started missing from the table for as long as the interval, which
            // is precisely the moment they are looking for it.
            if lifecycle && !refresh_in_flight {
                let _ = req_tx.send(Request::Refresh);
                refresh_in_flight = true;
                last_refresh = Instant::now();
            }
        }

        // After the rows and the hooks have both had their say this pass, and
        // after any key that moved where you are looking.
        app.needs_redraw |= app.observe_seen();

        // A brief for a just-launched agent comes due on a timer rather than an
        // event, so the loop is the only thing that can notice.
        app.tick_handoff();
        app.tick_recent();
        app.tick_torn();

        // The same is true of a tunnel being registered: the answer arrives on
        // a channel nothing polls but this, and until it does the corner has a
        // spinner to turn.
        app.needs_redraw |= app.tick_share();
        app.tick_minting();
        app.needs_redraw |= app.tick_address();
        app.needs_redraw |= app.tick_tunnel();
        // A remote tab's link is written by its bridge, another process, so
        // the corner only learns of it by reading — at most once a second.
        app.needs_redraw |= app.tick_link();
        // Another process replaces the binary; only a look notices.
        app.needs_redraw |= app.tick_installed();
        app.needs_redraw |= app.tick_available();
        // The footer's own line refreshes on its own clock, and its command
        // answers on a channel nothing polls but this.
        app.needs_redraw |= app.footer_extra.tick();
        app.needs_redraw |= app.tick_archived();
        app.needs_redraw |= app.tick_hook_repair();
        // The insight report's spinner turns on the same terms, and so do
        // the conversation view's and the empty table's during the first scan.
        let scanning = !app.loaded && app.tab == 0;
        app.needs_redraw |=
            app.insight_loading() || app.chat_loading() || app.recall_loading() || scanning;
        // The recap's spinner, and its headline numbers counting up.
        app.needs_redraw |= app.wrapped_animating();

        // A pulsing tab is the one thing on screen that changes with no event
        // behind it, so the loop has to ask for the frame itself — but only
        // when the bar actually looks different, not on every poll. That one
        // test covers the pulse in truecolor, where nearly every wake moves
        // it, the pulse snapped to 256 colours, where only a few a breath do,
        // and the blink it falls back to, which flips twice a period.
        //
        // Asked at most once a frame: inside a tab the loop wakes every 16ms
        // for the keyboard's sake, and a truecolor pulse sampled that often
        // would be sixty frames a second of a bar nobody reads at that rate.
        if last_bar_at.elapsed() >= effects::frame_for(app.tab) {
            last_bar_at = Instant::now();
            let bar = match app.any_attention() {
                true => render::bar_styles(app),
                false => Vec::new(),
            };
            if bar != last_bar {
                app.needs_redraw = true;
                last_bar = bar;
            }
            // A restart sweep is drawn over the bar rather than in its
            // styles, so it asks for every frame of its short life outright.
            if (1..=app.tabs.len()).any(|i| app.restart_flash(i).is_some()) {
                app.needs_redraw = true;
            }
        }

        // Toasts go on their own clocks, and a frame is owed when one goes.
        app.needs_redraw |= app.toasts.expire(Instant::now());

        // A pasted image's corner preview expires on the same terms, a touch
        // longer — it is the confirmation that *that* image went.
        if let Some(preview) = &app.paste_preview
            && preview.at.elapsed() > Duration::from_secs(5)
        {
            app.paste_preview = None;
            app.needs_redraw = true;
        }

        // The party is on no clock but its own.
        app.needs_redraw |= app.raving() || app.reeling() || app.tripping();

        // A pane taking its rmux window back draws two sizes in a row; the
        // second is only asked for on a frame, so it needs frames to happen.
        if app.tabs.iter().any(|t| t.panes.iter().any(|p| p.fitting())) {
            app.needs_redraw = true;
        }
        if app.needs_redraw {
            terminal.draw(|frame| {
                layout = render::draw(frame, app);
                // Last, so it sees every cell however it was coloured.
                theme::pin_indexed(frame.buffer_mut(), &layout.passthrough);
            })?;
            app.needs_redraw = false;
        }

        // Wait for input, but never past the next scheduled refresh. The
        // interval is read live so +/- changes apply on the very next poll.
        let refresh_every = Duration::from_secs_f64(app.refresh_secs);
        // Attached, the same wait is what stands between a keystroke and seeing
        // it echoed, so it drops to a frame's worth.
        let idle_wait = match app.tab {
            0 => Duration::from_millis(200),
            _ => Duration::from_millis(16),
        };
        // A count-up is motion, not a spinner, and wants motion's frame rate.
        let idle_wait = match app.wrapped_animating() {
            true => idle_wait.min(effects::FRAME),
            false => idle_wait,
        };
        // A spinner that advances five times a second reads as a stutter. While
        // one is turning the loop wakes at its frame rate instead.
        let idle_wait = match app.share_opening.is_some()
            || app.insight_loading()
            || app.chat_loading()
            || app.recall_loading()
            || scanning
        {
            true => idle_wait.min(Duration::from_millis(100)),
            false => idle_wait,
        };
        // Anything in the bar moving wants frames at its own rate, and gets
        // them only while it moves: once the last tab stops asking and the
        // last sweep is done, the wait is back to what it was, and the
        // dashboard is back to five wakes a second.
        let sweeping = (1..=app.tabs.len()).any(|i| app.restart_flash(i).is_some());
        let idle_wait = match (
            sweeping || app.raving() || app.reeling() || app.tripping(),
            app.animating(),
        ) {
            (true, _) => idle_wait.min(effects::FRAME),
            (false, true) => idle_wait.min(effects::frame_for(app.tab)),
            (false, false) => idle_wait,
        };
        let wait = next_wait(
            refresh_every,
            last_refresh.elapsed(),
            refresh_in_flight,
            idle_wait,
        );
        // crossterm reads standard input when it is a terminal; anything else
        // and it opened /dev/tty, which there is no descriptor here to watch.
        match stdin_is_tty {
            true if !terminal_waits(libc::STDIN_FILENO, wait) => {
                forget_dead_terminal();
                break;
            }
            true => {}
            false => {
                event::poll(wait)?;
            }
        }
        // Everything ready, not one event: a read can parse into several, and
        // what crossterm keeps back is invisible to the poll above. A resize
        // arrives this way too, through crossterm's own signal pipe, so it
        // waits at most one `wait` for the next turn.
        while !app.should_quit && event::poll(Duration::ZERO)? {
            let event = event::read()?;
            cctop_core::elog::tui(&event);
            match event {
                Event::Key(key) => app.on_key(key),
                Event::Paste(text) => app.on_paste(&text),
                Event::Mouse(m) => app.on_mouse(m, &layout),
                Event::Resize(_, _) => app.needs_redraw = true,
                _ => {}
            }
        }

        // The agent cctop was launched to run has finished, so cctop has nothing
        // left to do either: hand its exit code back and get out of the way.
        if let Some(hosted) = hosted.as_mut()
            && let Some(code) = hosted.finished()
        {
            return Ok(code);
        }

        if app.should_quit || SIGNALLED.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }

        // Only one refresh in flight: a scan slower than the interval must not
        // queue up behind itself.
        let refresh_every = Duration::from_secs_f64(app.refresh_secs);
        if last_refresh.elapsed() >= refresh_every && !refresh_in_flight {
            last_refresh = Instant::now();
            refresh_in_flight = true;
            // Walking every provider directory is what scales with the number of
            // sessions ever created, while what the user watches scales with the
            // number running now. So the fast tick updates the running rows and
            // the walk — the only thing that can notice a *new* session — runs on
            // its own slower cadence.
            let watched_change =
                watch.is_some_and(cctop_core::watch::Watch::took_structural_change);
            // A transcript is created before it is summarizable — the model name
            // only arrives with the first assistant message — so the walk the
            // create earned can find nothing. Keep walking, at a cadence between
            // the fast tick and the safety net, until the file becomes a session.
            let awaiting = !watched_change
                && last_full_walk.elapsed() >= cctop_core::watch::PENDING_WALK_INTERVAL
                && watch.is_some_and(|w| {
                    w.awaiting_discovery(|path| app.sessions.iter().any(|s| s.accounts_for(path)))
                });
            let full_due =
                watched_change || awaiting || last_full_walk.elapsed() >= FULL_WALK_INTERVAL;
            if full_due {
                last_full_walk = Instant::now();
            }
            let _ = req_tx.send(if full_due {
                Request::Refresh
            } else {
                Request::RefreshLive
            });
        }
    }
    // Quit was pressed rather than the agent exiting, so there is no exit code
    // to inherit.
    Ok(0)
}

/// How long the loop may sleep: until the next refresh is due, or `idle`.
///
/// A refresh still out is not due however late it is, since no second one is
/// sent behind it. Counting it as due made this zero, and the drawing thread
/// spun a whole core against the walk it was waiting for.
fn next_wait(every: Duration, since: Duration, in_flight: bool, idle: Duration) -> Duration {
    match in_flight {
        true => idle,
        false => every.saturating_sub(since).min(idle),
    }
}

#[cfg(test)]
mod tests {
    use super::super::worker::{Request, Response, ToWorker};
    use super::{next_wait, terminal_waits, wait_for_worker};
    use std::time::{Duration, Instant};

    /// Regression: quitting while the worker was busy dropped a stop or a
    /// delete that was still in its queue.
    #[test]
    fn quitting_waits_past_the_grace_for_a_stop_but_not_for_the_cache() {
        let (tx, requests) = std::sync::mpsc::channel();
        let (responses, answers) = std::sync::mpsc::channel();
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        let asked = ToWorker::from(tx);
        asked
            .send(Request::Terminate {
                session_key: "a".into(),
                pid: 0,
            })
            .unwrap();
        let worker = std::thread::spawn(move || {
            // Busy well past the grace, then the stop, then a save without end.
            std::thread::sleep(Duration::from_millis(100));
            drop(requests);
            let _ = responses.send(Response::Terminated {
                session_key: "a".into(),
                result: Err("a test".into()),
            });
            let _ = finished.recv();
        });
        wait_for_worker(&worker, &answers, &asked, Duration::ZERO);
        assert_eq!(asked.unanswered(), 0);
        assert!(!worker.is_finished(), "waited for the save as well");
        drop(finish);
        worker.join().unwrap();
    }

    /// A refresh that outlasts the interval leaves the loop asleep, not
    /// spinning until it lands.
    #[test]
    fn an_overdue_refresh_still_running_is_not_spun_on() {
        let (every, idle) = (Duration::from_secs(2), Duration::from_millis(200));
        let late = Duration::from_secs(5);
        assert_eq!(next_wait(every, late, true, idle), idle);
        assert_eq!(next_wait(every, late, false, idle), Duration::ZERO);
        let nearly = Duration::from_millis(1950);
        assert_eq!(
            next_wait(every, nearly, false, idle),
            Duration::from_millis(50)
        );
    }

    /// A pty whose other end closes reads as gone, at once and with no signal
    /// sent — the closed pane — and one still open is waited on.
    #[test]
    fn a_terminal_whose_other_end_closed_is_gone() {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: both out-pointers are valid; the rest may be null.
        let opened = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_eq!(opened, 0);
        assert!(terminal_waits(slave, Duration::from_millis(10)));
        // SAFETY: openpty handed us both fds and nothing else owns them.
        unsafe { libc::close(master) };
        let asked = Instant::now();
        assert!(!terminal_waits(slave, Duration::from_secs(5)));
        assert!(asked.elapsed() < Duration::from_secs(1));
        // SAFETY: as above, and the master is already closed.
        unsafe { libc::close(slave) };
    }
}
