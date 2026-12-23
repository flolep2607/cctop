//! `cctop archive` once a day by itself, for whoever switches `auto_archive`
//! on.
//!
//! Every dashboard and every `cctop serve` has a thread for it ([`start`]),
//! which starts `cctop archive --daily` as a child when a run is due. The child
//! is what decides: under the lock that keeps two runs apart it looks again
//! whether one is due, so however many cctops there are, one runs a day. What
//! it did it leaves in a file beside the archive, for every cctop to show.
//!
//! It only ever copies conversations. `--daily` takes no `--move`, nor any
//! option but `--keep-images`, so no setting and no mistake in what starts it
//! can ask for one. Finished subagents go as they do by hand.
//!
//! The child ends with the cctop that started it, at whatever point it is at:
//! see the parent module for why that loses nothing. The next one goes on.

use super::*;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, Once};
use std::time::Instant;

/// What the settings page says under the switch, in full.
pub const NOTICE: &str = "Once a day while cctop runs, at low priority, this copies \
the conversations Claude Code deletes within 7 days, and leaves the originals alone. \
Finished subagents' transcripts are moved: the original is deleted once the archive has \
been read back and matches. Images in both lose some quality FOR GOOD: to keep them \
exactly, switch on archive_exact first. Starts 10 minutes after the last change to the \
settings.";

/// Free space it leaves: what the agents on this machine need comes first.
const RESERVE: u64 = 1 << 30;

/// Since the settings last changed. A run cannot be taken back, so whoever is
/// still choosing gets to finish.
const SETTLE: Duration = Duration::from_secs(600);

/// Between two looks at the settings, and at what the last run left.
const TICK: Duration = Duration::from_secs(60);

/// Between two runs this process starts, whatever came of the first: one that
/// cannot even write down that it failed must not be started every minute.
const RETRY: Duration = Duration::from_secs(3600);

/// How close to Claude Code's cleanup a conversation without a copy is a
/// warning. Copies are made from seven days on, so by then four have failed.
const WARN_WITHIN_MS: i64 = 3 * DAY_MS;

/// The last run, as it is kept beside the archive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    started_ms: i64,
    /// Not while it is going on, nor after it was stopped.
    finished: bool,
    /// Why it did nothing, or not all of it.
    stopped: Option<String>,
    /// That it was the disk. It is tried again as soon as there is room.
    low_disk: bool,
    archived: usize,
    copied: usize,
    saved: u64,
    /// What went wrong with single transcripts, and with how many.
    failed: BTreeMap<String, usize>,
    /// The conversations that were due and are not in the archive, and when
    /// Claude Code deletes them.
    at_risk: BTreeMap<PathBuf, i64>,
}

impl Run {
    /// Whether there are conversations about to be deleted that have no copy.
    fn unsaved(&self, now_ms: i64) -> usize {
        let soon = |at: &&i64| **at - now_ms <= WARN_WITHIN_MS;
        self.at_risk.values().filter(soon).count()
    }

    /// What is wrong, in the few words a footer has room for.
    pub fn alarm(&self, now_ms: i64) -> Option<String> {
        match self.unsaved(now_ms) {
            0 if self.low_disk => Some("archive skipped: disk nearly full".into()),
            0 if self.stopped.is_some() => Some("daily archive failed".into()),
            0 if !self.failed.is_empty() => Some("daily archive incomplete".into()),
            0 => None,
            n => Some(format!("{} not saved", plural(n, "conversation"))),
        }
    }

    /// The whole story, each line with whether it is bad news.
    pub fn lines(&self, now_ms: i64) -> Vec<(String, bool)> {
        let when = match (now_ms - self.started_ms).max(0) / 60_000 {
            minutes @ ..60 => format!("{} ago", plural(minutes as usize, "minute")),
            minutes @ ..2880 => format!("{} ago", plural(minutes as usize / 60, "hour")),
            minutes => format!("{} ago", plural(minutes as usize / 1440, "day")),
        };
        let mut lines = vec![match &self.stopped {
            _ if !self.finished => (format!("Last run: {when}, not finished yet."), false),
            Some(why) => (format!("Last run: {when}, stopped: {why}."), true),
            None => (
                format!(
                    "Last run: {when}, saved {}, {} archived, {} copied.",
                    compact_bytes(self.saved),
                    plural(self.archived, "transcript"),
                    plural(self.copied, "conversation"),
                ),
                false,
            ),
        }];
        for (why, n) in &self.failed {
            lines.push((format!("Not archived: {n}, {why}."), true));
        }
        let unsaved = self.unsaved(now_ms);
        if unsaved > 0 {
            lines.push((
                format!(
                    "Not saved: {} that Claude Code deletes within 3 days.",
                    plural(unsaved, "conversation")
                ),
                true,
            ));
            lines.push(("`cctop archive` lists them.".to_string(), true));
        }
        lines
    }
}

fn file(root: &Path) -> PathBuf {
    root.join("daily.json")
}

pub(super) fn read(root: &Path) -> Option<Run> {
    serde_json::from_slice(&std::fs::read(file(root)).ok()?).ok()
}

fn write(root: &Path, run: &Run) -> Result<(), String> {
    let text = serde_json::to_vec(run).map_err(|e| e.to_string())?;
    crate::util::write_atomic(&file(root), &text, true)
        .map_err(|e| format!("{}: {e}", root.display()))
}

/// Whether it is time. One that was stopped half-way is not a day's run, and a
/// clock that was put back does not make the next one wait for it.
fn due(last: Option<&Run>, now_ms: i64, roomy: impl FnOnce() -> bool) -> bool {
    last.is_none_or(|last| {
        !last.finished || (now_ms - last.started_ms).abs() >= DAY_MS || (last.low_disk && roomy())
    })
}

fn at_risk(roots: &[PathBuf], rules: &Rules) -> BTreeMap<PathBuf, i64> {
    let all = endangered(roots, rules);
    all.iter()
        .map(|t| (t.path.clone(), deleted_at_ms(t)))
        .collect()
}

// ---------------------------------------------------------------------------
// The child
// ---------------------------------------------------------------------------

/// What `--daily` does, given the words after it.
pub(super) fn daily_rules(words: &[&str]) -> Result<Rules, String> {
    let keep_images = match words {
        [] => false,
        ["--keep-images"] => true,
        _ => return Err("--daily takes no other option but --keep-images; see --help".into()),
    };
    Ok(Rules {
        conversations: Conversations::Copy,
        keep_images,
        reserve: RESERVE,
        ..Rules::new(None)
    })
}

/// Take one core and whatever nobody else wants of it.
pub(super) fn give_way() {
    crate::priority::lower_this_thread();
    // Fails only if there is a pool already, and nothing has run yet.
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build_global();
}

/// The day's run, if it is still to be done. Returns whether it was.
pub(super) fn run(
    roots: &[PathBuf],
    root: &Path,
    rules: &Rules,
    look: &mut dyn FnMut() -> Busy,
) -> Result<bool, String> {
    let Some(_lock) = run_lock(root)? else {
        return Ok(false);
    };
    let roomy = || room(root, rules, 0);
    // Whoever started this looked too, but without the lock.
    if !due(read(root).as_ref(), rules.now_ms, roomy) {
        return Ok(false);
    }
    let mut run = Run {
        started_ms: rules.now_ms,
        // From the start: if this is stopped, nobody else will say it.
        at_risk: at_risk(roots, rules),
        ..Run::default()
    };
    if roomy() {
        write(root, &run)?;
        match run_locked(roots, root, rules, look) {
            Ok((tally, packed)) => {
                run.archived = tally.files;
                run.copied = tally.copied;
                run.saved = tally.before.saturating_sub(tally.after);
                run.failed = tally.failed;
                for (_, outcome) in packed {
                    match outcome {
                        Ok((before, after)) => run.saved += before.saturating_sub(after),
                        Err(why) => *run.failed.entry(why).or_default() += 1,
                    }
                }
            }
            Err(why) => run.stopped = Some(why),
        }
    } else {
        run.low_disk = true;
        run.stopped = Some(format!(
            "the disk has less than {} free",
            compact_bytes(rules.reserve)
        ));
    }
    run.at_risk = at_risk(roots, rules);
    run.finished = true;
    write(root, &run)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// The cctop that starts it
// ---------------------------------------------------------------------------

static LAST: Mutex<Option<Arc<Run>>> = Mutex::new(None);

/// The last run any cctop here made, as of a minute ago. Nothing is read: this
/// is for whoever draws a screen.
pub fn last() -> Option<Arc<Run>> {
    LAST.lock().ok()?.clone()
}

/// The last run's story, read now: for a command.
pub fn lines() -> Vec<(String, bool)> {
    let run = read(&found::root_for(&crate::config::HOME));
    run.map_or(Vec::new(), |run| run.lines(crate::util::now_ms()))
}

/// Look every minute whether the day's run is due, for as long as this process
/// lives. All of it on a thread of its own, so nothing waits for it.
pub fn start() {
    static ONCE: Once = Once::new();
    if crate::under_test() {
        return;
    }
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            crate::priority::background();
            let root = found::root_for(&crate::config::HOME);
            let mut tried: Option<Instant> = None;
            loop {
                publish(&root);
                std::thread::sleep(TICK);
                let config = &crate::config::CONFIG_FILE;
                let Some(args) = wanted(config).filter(|_| settled(config)) else {
                    continue;
                };
                let roomy = || {
                    crate::migrate::receive::free_bytes(&root).is_some_and(|free| free >= RESERVE)
                };
                if tried.is_some_and(|at| at.elapsed() < RETRY)
                    || !due(read(&root).as_ref(), crate::util::now_ms(), roomy)
                {
                    continue;
                }
                tried = Some(Instant::now());
                // Switched off, or to exact images: not a moment longer.
                let still = || {
                    publish(&root);
                    wanted(config).as_ref() == Some(&args)
                };
                let ran = crate::mux::installed_exe()
                    .ok_or_else(|| "the cctop program is gone".to_string())
                    .and_then(|exe| supervise(&exe, &args, still));
                if let Err(why) = ran {
                    note_failure(&own_roots(), &root, why);
                }
            }
        });
    });
}

/// The arguments the settings ask for, if they ask for it at all.
fn wanted(config: &Path) -> Option<Vec<&'static str>> {
    let settings = Settings::load_from(config);
    if settings.auto_archive != Some(true) {
        return None;
    }
    let mut args = vec!["archive", "--daily"];
    if settings.archive_exact == Some(true) {
        args.push("--keep-images");
    }
    Some(args)
}

fn settled(config: &Path) -> bool {
    let changed = std::fs::metadata(config).and_then(|m| m.modified());
    changed.is_ok_and(|at| at.elapsed().is_ok_and(|ago| ago >= SETTLE))
}

/// Run `exe` to its end, or for as long as `still`. Fails if it did, in its own
/// last words. From a thread that stays: the child ends when that does.
fn supervise(exe: &Path, args: &[&str], still: impl Fn() -> bool) -> Result<(), String> {
    let mut command = Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    crate::sandbox::die_with_parent(&mut command);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if !still() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(if cfg!(test) { 10 } else { 2000 }));
    };
    if status.success() {
        return Ok(());
    }
    let mut said = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut said);
    }
    Err(match said.trim().lines().last() {
        Some(line) => line.trim_start_matches("cctop archive: ").to_string(),
        None => format!("it ended early ({status})"),
    })
}

/// Write down that a run failed which could not do so itself. It was the day's:
/// what kills one may well kill the next.
fn note_failure(roots: &[PathBuf], root: &Path, why: String) {
    let rules = Rules::new(None);
    let run = Run {
        started_ms: rules.now_ms,
        finished: true,
        stopped: Some(why),
        at_risk: at_risk(roots, &rules),
        ..Run::default()
    };
    if let Ok(Some(_lock)) = run_lock(root) {
        let _ = write(root, &run);
    }
    // Here at least, if the disk would not take it.
    if let Ok(mut last) = LAST.lock() {
        *last = Some(Arc::new(run));
    }
}

/// Have [`last`] say what is on disk, without the conversations that somebody
/// has copied since.
fn publish(root: &Path) {
    let Some(mut run) = read(root) else {
        return;
    };
    run.at_risk.retain(|path, _| path.exists() && !kept(path));
    if let Ok(mut last) = LAST.lock()
        && last
            .as_ref()
            .is_none_or(|l| l.started_ms <= run.started_ms && **l != run)
    {
        *last = Some(Arc::new(run));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    /// A second conversation, which Claude Code deletes first.
    fn two() -> (Home, PathBuf) {
        let home = home();
        let other = home.main.with_file_name(format!("{OTHER}.jsonl"));
        let earlier = written(&home.main) - Duration::from_secs(2 * 86_400);
        File::open(&other)
            .and_then(|f| f.set_modified(earlier))
            .unwrap();
        (home, other)
    }

    /// What `--daily` goes by, `days` from now.
    fn daily(days: i64) -> Rules {
        let clock = rules(days);
        Rules {
            // A minute more each day, for the same clock's sake.
            now_ms: clock.now_ms + days * 60_000,
            any_filesystem: true,
            // Whatever the disk these run on has left.
            reserve: 1,
            ..daily_rules(&[]).unwrap()
        }
    }

    fn go(home: &Home, rules: &Rules) -> bool {
        run(&home.roots, &home.root(), rules, &mut Busy::default).unwrap()
    }

    fn last_of(home: &Home) -> Run {
        read(&home.root()).expect("a run")
    }

    fn config(home: &Home, text: &str) -> PathBuf {
        let path = home.main.with_file_name("config.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn it_is_off_until_somebody_switches_it_on() {
        let home = lone();
        assert_eq!(wanted(Path::new("/nonexistent/config.toml")), None);
        for off in [
            "",
            "[settings]\nauto_archive = false\n",
            "[settings]\narchive_exact = true\n",
            "[settings]\nauto_archive = \"yes\"\n",
            "[settings]\nauto_archive = true\nbroken",
        ] {
            assert_eq!(wanted(&config(&home, off)), None, "{off}");
        }
        let on = config(&home, "[settings]\nauto_archive = true\n");
        assert_eq!(wanted(&on), Some(vec!["archive", "--daily"]));
        // Whoever is still choosing is not overtaken.
        assert!(!settled(&on));
        File::open(&on)
            .and_then(|f| f.set_modified(SystemTime::now() - SETTLE))
            .unwrap();
        assert!(settled(&on));
        // A slip in the one that keeps images must not cost them.
        for exact in ["true", "\"yes\""] {
            let text = format!("[settings]\nauto_archive = true\narchive_exact = {exact}\n");
            let args = wanted(&config(&home, &text)).unwrap();
            assert_eq!(args, ["archive", "--daily", "--keep-images"]);
            assert!(daily_rules(&args[2..]).unwrap().keep_images);
        }
    }

    #[test]
    fn nothing_can_make_it_move_a_conversation() {
        assert!(daily_rules(&[]).unwrap().conversations == Conversations::Copy);
        assert!(daily_rules(&["--keep-images"]).unwrap().conversations == Conversations::Copy);
        for more in [
            &["--move"][..],
            &["--conversations", "--move"],
            &["--keep-images", "--move"],
            &["--older-than", "1d"],
            &["--yes"],
        ] {
            assert!(daily_rules(more).is_err(), "{more:?}");
            let all: Vec<&str> = more.iter().chain(&["--daily"]).copied().collect();
            assert!(options(&all).is_err(), "{all:?}");
        }

        // A year of it, long after `--move` would have taken them.
        let (home, other) = two();
        let before: Vec<_> = [&home.main, &other]
            .map(|p| {
                (
                    std::fs::read(p).unwrap(),
                    Identity::of(&p.metadata().unwrap()),
                )
            })
            .into();
        for day in (0..365).step_by(5) {
            assert!(go(&home, &daily(day)));
        }
        for (path, (bytes, identity)) in [&home.main, &other].into_iter().zip(before) {
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            assert_eq!(Identity::of(&path.metadata().unwrap()), identity);
            assert!(found::archived(path));
        }
        // Finished subagents go as they do by hand.
        assert!(home.agents.iter().all(|a| !a.exists()));
    }

    #[test]
    fn two_cctops_make_one_run_a_day_and_never_two_at_once() {
        let home = lone();
        let (roots, root) = (home.roots.clone(), home.root());
        let meanwhile = std::rc::Rc::new(std::cell::Cell::new(None));
        let said = meanwhile.clone();
        when("renamed", move || {
            // Another one's, in the middle of this one.
            said.set(Some(run(&roots, &root, &daily(23), &mut Busy::default)));
        });
        assert!(go(&home, &daily(23)));
        assert_eq!(meanwhile.take(), Some(Ok(false)));

        assert!(!go(&home, &daily(23)), "after it, on the same day");
        assert!(go(&home, &daily(24)));

        // And started in the same instant, by cctops that both saw it was due.
        let ran = std::thread::scope(|s| {
            let both = [(); 2].map(|()| s.spawn(|| go(&home, &daily(25))));
            both.map(|t| usize::from(t.join().unwrap()))
        });
        assert_eq!(ran.iter().sum::<usize>(), 1);
    }

    #[test]
    fn a_day_is_a_day_whatever_the_clock_does() {
        let at = |started_ms| Run {
            started_ms,
            finished: true,
            ..Run::default()
        };
        let now = 100 * DAY_MS;
        let is = |last: &Run| due(Some(last), now, || panic!("the disk was not it"));
        assert!(due(None, now, || false));
        assert!(!is(&at(now - DAY_MS + 1)) && is(&at(now - DAY_MS)));
        // A second ahead is a clock being corrected, and a day is a wrong one.
        assert!(!is(&at(now + 1000)) && is(&at(now + DAY_MS)));
    }

    #[test]
    fn the_conversation_deleted_first_is_copied_first_and_the_next_run_goes_on() {
        let (home, other) = two();
        // By their names it would be the other way round.
        assert!(home.main < other);
        cut("renamed", || go(&home, &daily(27)));
        assert!(kept(&other) && !found::archived(&home.main));
        assert!(home.main.exists() && home.agents.iter().all(|a| a.exists()));

        // It was not a day's run, and what it left undone is known.
        let last = last_of(&home);
        assert!(!last.finished && last.at_risk.contains_key(&home.main));
        assert!(go(&home, &daily(27)));
        assert!(kept(&home.main) && last_of(&home).finished);
        assert_eq!(last_of(&home).copied, 1);
    }

    #[test]
    fn a_nearly_full_disk_is_left_alone_and_says_so() {
        let home = lone();
        let full = Rules {
            reserve: u64::MAX,
            ..daily(28)
        };
        assert!(go(&home, &full));
        assert_eq!(found_in(&home), 0);
        assert!(home.agents.iter().all(|a| a.exists()));
        let last = last_of(&home);
        assert_eq!(
            last.lines(full.now_ms)[0].0,
            "Last run: 0 minutes ago, stopped: the disk has less than 17179869184.0G free."
        );
        assert_eq!(
            last.alarm(full.now_ms),
            Some("1 conversation not saved".into())
        );
        assert_eq!(
            last.alarm(full.now_ms - 5 * DAY_MS),
            Some("archive skipped: disk nearly full".into())
        );
        // Still full: not again today. Room again: at once.
        assert!(!go(&home, &full));
        assert!(go(&home, &daily(28)));
        assert!(kept(&home.main));
        assert_eq!(last_of(&home).alarm(full.now_ms), None);

        // It fills up while it is at it, as far as the largest go.
        let home = lone();
        let at = written(&home.main);
        std::fs::remove_dir_all(home.main.with_extension("")).unwrap();
        let main = File::options().write(true).open(&home.main).unwrap();
        // A hole, which takes no space itself. Unreadable, so that this fails
        // and does not go on for hours if it is not left alone.
        main.set_len(1 << 43).unwrap();
        main.set_permissions(std::fs::Permissions::from_mode(0o000))
            .unwrap();
        main.set_modified(at).unwrap();
        assert!(go(&home, &daily(28)));
        assert!(!last_of(&home).low_disk);
        assert_eq!(last_of(&home).failed, BTreeMap::from([(NO_ROOM.into(), 1)]));
        assert_eq!(found_in(&home), 0);
    }

    fn found_in(home: &Home) -> usize {
        crate::config::rglob(&home.root(), found::ZST).len()
    }

    #[test]
    fn a_failure_is_written_down_and_a_conversation_about_to_go_is_a_warning() {
        let home = lone();
        // A file where its directory should be: nothing of it can be written.
        let place = found::single(&home.main).unwrap();
        make_dirs(place.parent().unwrap().parent().unwrap()).unwrap();
        std::fs::write(place.parent().unwrap(), "").unwrap();

        assert!(go(&home, &daily(24)));
        let last = last_of(&home);
        assert!(last.finished && last.copied == 0);
        // The three subagents and the conversation.
        assert_eq!(last.failed.values().sum::<usize>(), 4, "{last:?}");
        let now = daily(24).now_ms;
        assert_eq!(last.alarm(now), Some("daily archive incomplete".into()));
        assert!(last.lines(now)[1].0.starts_with("Not archived: "));
        // Six days from its end, and then three, which no new run has to say.
        assert_eq!(last.unsaved(now), 0);
        let now = daily(27).now_ms;
        assert_eq!(last.alarm(now), Some("1 conversation not saved".into()));
        assert!(
            last.lines(now)
                .iter()
                .any(|(line, bad)| *bad && line.starts_with("Not saved: 1 conversation "))
        );
        assert!(home.main.exists());

        std::fs::remove_file(place.parent().unwrap()).unwrap();
        assert!(go(&home, &daily(25)));
        assert_eq!(last_of(&home).alarm(now), None);
        let line = &last_of(&home).lines(daily(25).now_ms)[0];
        assert!(line.0.contains("saved ") && line.0.contains("1 conversation copied"));
    }

    #[test]
    fn a_run_that_dies_is_noted_and_one_that_is_switched_off_stops() {
        let home = lone();
        let sh = |script: &str, still: &dyn Fn() -> bool| {
            supervise(Path::new("/bin/sh"), &["-c", script], still)
        };
        assert_eq!(sh("exit 0", &|| true), Ok(()));
        assert_eq!(
            sh("echo 'cctop archive: no such luck' >&2; exit 2", &|| true),
            Err("no such luck".into())
        );
        let started = Instant::now();
        assert_eq!(sh("exec sleep 90", &|| false), Ok(()));
        assert!(started.elapsed() < Duration::from_secs(60));
        let why = sh("kill -9 $$", &|| true).unwrap_err();
        assert!(why.starts_with("it ended early"), "{why}");

        note_failure(&home.roots, &home.root(), why);
        let last = last_of(&home);
        assert_eq!(
            last.alarm(last.started_ms),
            Some("daily archive failed".into())
        );
        assert!(!due(Some(&last), crate::util::now_ms(), || true));
        assert_eq!(super::last().as_deref(), Some(&last), "and shown");

        // Later ones are too, but for what somebody copies by hand meanwhile.
        go(&home, &daily(24));
        let place = found::single(&home.main).unwrap();
        std::fs::remove_file(place).unwrap();
        let mut run = last_of(&home);
        run.at_risk = at_risk(&home.roots, &daily(28));
        write(&home.root(), &run).unwrap();
        let shown = || {
            publish(&home.root());
            super::last().unwrap().unsaved(daily(28).now_ms)
        };
        assert_eq!(shown(), 1);
        let copy = with(Conversations::Copy, 28);
        run_all(&home.roots, &home.root(), &copy, &mut Busy::default).unwrap();
        assert_eq!(shown(), 0);
    }

    #[test]
    fn it_ends_with_the_cctop_that_started_it() {
        let home = lone();
        let pid = home.main.with_file_name("pid");
        let script = format!(
            "echo $$ > {0}.new; mv {0}.new {0}; exec sleep 90",
            pid.display()
        );
        // The thread stands in for the process: to the kernel it is what counts.
        let gone = std::thread::spawn(move || {
            supervise(Path::new("/bin/sh"), &["-c", &script], || {
                assert!(!pid.exists(), "{}", std::fs::read_to_string(&pid).unwrap());
                true
            })
        });
        let said = gone.join().unwrap_err();
        let pid: i32 = said.downcast::<String>().unwrap().trim().parse().unwrap();
        // It is this process's child still, and nobody has waited for it.
        let started = Instant::now();
        let mut status = 0;
        // SAFETY: a child of this process that nothing else waits for.
        while unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } != pid {
            assert!(started.elapsed() < Duration::from_secs(60), "it lives on");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(libc::WTERMSIG(status), libc::SIGTERM);
    }

    /// In a process of its own: the pool is the whole process's.
    #[test]
    fn it_takes_one_core_at_the_lowest_priority() {
        const CHILD: &str = "CCTOP_TEST_GIVE_WAY";
        if std::env::var_os(CHILD).is_none() {
            let ran = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "archive::auto::tests::it_takes_one_core_at_the_lowest_priority",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&ran.stdout);
            assert!(ran.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        give_way();
        assert_eq!(rayon::current_num_threads(), 1);
        // SAFETY: only asks. Zero is the calling thread.
        let nice = || unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) };
        assert!(nice() >= 10);
        assert!(rayon::scope(|_| nice()) >= 10, "where the work is done");
        // These tests may be run at a low priority themselves, but hardly at
        // the idle one for the disk.
        // SAFETY: as above.
        let disk = || unsafe { libc::syscall(libc::SYS_ioprio_get, 1, 0) } >> 13;
        assert_eq!((disk(), rayon::scope(|_| disk())), (3, 3));
    }
}
