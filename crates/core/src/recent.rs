//! What the New tab launcher started lately, so it can be started again with
//! one key.
//!
//! An entry holds everything that decides what the agent may do — where it
//! runs, as whom, on which model and with which permissions — because the
//! launcher shows an entry in full before it starts one. It holds nothing
//! else: no prompt, no token, no environment. An account is kept by name.
//!
//! In a file of its own rather than in `ui-prefs.json`: the dashboard saves
//! that one whole field by whole field, so of two dashboards each adding a
//! launch the later would drop the other's, and one field it cannot read
//! resets every preference. Here a launch is added to what is on disk at that
//! moment, under a lock, and an entry that does not read is skipped alone.

use crate::launch_opts::{Options, Permissions};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Launches remembered, at most.
///
/// ponytail: twenty, the least used one going first. The launcher shows
/// [`SHOWN`], and the rest are there so a place used often last month can
/// climb back.
pub const MAX: usize = 20;

/// How many of them the launcher shows.
pub const SHOWN: usize = 5;

/// A file bigger than this is not one cctop wrote: twenty entries at their
/// longest path stay well under it.
const MAX_FILE: u64 = 256 * 1024;

/// How long a launch waits for another cctop to finish writing the file. It
/// is waited on the thread that draws, and a launch not remembered costs less
/// than a frozen screen.
const PATIENCE: std::time::Duration = std::time::Duration::from_millis(50);

/// Which copy of the agent runs, and by what road.
///
/// Kept, not worked out again: a host that has since got its own `claude`
/// would run that one, under its own login and its own settings, where the
/// entry was this machine's in a sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// On this machine.
    Here,
    /// This machine's agent under `cctop sandbox`, its commands on the host.
    Sandbox,
    /// The host's own agent or shell, over ssh.
    Ssh,
    /// A sibling cctop's own, through its tunnel.
    Peer,
}

/// One launch, as it can be made again. A new worktree's branch is not part
/// of it: the launch that made the worktree spent it, and `dir` is the
/// worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentLaunch {
    pub place: Place,
    /// The machine it ran on; `None` exactly for [`Place::Here`].
    pub host: Option<String>,
    /// Absolute on this machine; as typed (`~/x`, `/srv/x`) on another.
    pub dir: String,
    /// The agent by name, or [`SHELL`](crate::remote_open::SHELL).
    pub agent: String,
    pub account: Option<String>,
    pub model: Option<String>,
    /// A [`Permissions::word`]. Not optional: an entry that does not say is
    /// damaged, and is dropped rather than read as some default.
    pub permissions: String,
    /// How many times, and when last (Unix seconds).
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub last: u64,
}

impl RecentLaunch {
    /// The settings it goes with; `None` for a word this cctop does not know.
    pub fn options(&self) -> Option<Options> {
        Options::from_words(self.model.as_deref(), Some(&self.permissions)).ok()
    }

    /// The same launch: everything but how often and when.
    fn same(&self, other: &RecentLaunch) -> bool {
        let plain = |r: &RecentLaunch| RecentLaunch {
            count: 0,
            last: 0,
            ..r.clone()
        };
        plain(self) == plain(other)
    }

    /// How often, discounted by how long ago: each use counts half as much a
    /// week later. A place used daily stays on top through a weekend, and one
    /// used ten times last quarter gives way to this morning's.
    fn weight(&self, now: u64) -> f64 {
        let weeks = now.saturating_sub(self.last) as f64 / (7.0 * 86_400.0);
        f64::from(self.count) * 0.5f64.powf(weeks)
    }

    /// Whether it is one cctop could have written: it goes on screen and into
    /// a command line, and the file is only a file.
    fn sound(&self) -> bool {
        let shell = self.agent == crate::remote_open::SHELL;
        let known = crate::alias::AGENTS
            .split_whitespace()
            .any(|a| a == self.agent);
        let placed = match (self.place, &self.host) {
            (Place::Here, None) => self.dir.starts_with('/'),
            (Place::Here, Some(_)) | (_, None) => false,
            (_, Some(host)) => crate::remote_launch::host_ok(host) && !self.dir.is_empty(),
        };
        let bare = self.account.is_none()
            && self.model.is_none()
            && Permissions::parse(&self.permissions) == Some(Permissions::Default);
        placed
            && (known || (shell && bare))
            && crate::remote_open::dir_ok(&self.dir)
            && self
                .account
                .as_deref()
                .is_none_or(crate::remote_open::account_ok)
            && self
                .model
                .as_deref()
                .is_none_or(|m| crate::launch_opts::model_ok(&self.agent, m))
            && self.options().is_some()
    }
}

/// The launches worth offering again, best first.
pub fn load() -> Vec<RecentLaunch> {
    load_from(
        &crate::config::RECENT_LAUNCHES_FILE,
        crate::util::now_secs(),
    )
}

/// Remember `launch`, which has just succeeded.
pub fn record(launch: RecentLaunch) {
    record_in(
        &crate::config::RECENT_LAUNCHES_FILE,
        launch,
        crate::util::now_secs(),
    );
}

fn load_from(path: &Path, now: u64) -> Vec<RecentLaunch> {
    let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE);
    let mut list: Vec<RecentLaunch> = small
        .then(|| std::fs::read(path).ok())
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<Vec<serde_json::Value>>(&bytes).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| serde_json::from_value::<RecentLaunch>(v).ok())
        .filter(RecentLaunch::sound)
        .collect();
    list.sort_by(|a, b| {
        b.weight(now)
            .total_cmp(&a.weight(now))
            .then(b.last.cmp(&a.last))
    });
    list.truncate(MAX);
    list
}

fn record_in(path: &Path, mut launch: RecentLaunch, now: u64) {
    if !launch.sound() {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Read and written under one lock, so two dashboards each add theirs.
    let Ok(_held) = crate::util::lock_within(&path.with_extension("lock"), PATIENCE) else {
        return;
    };
    let mut list = load_from(path, now);
    launch.count = match list.iter().position(|r| r.same(&launch)) {
        Some(at) => list.remove(at).count.saturating_add(1),
        None => 1,
    };
    launch.last = now;
    // Room made before it goes in: it would else be the lightest itself, and
    // a full list of old favourites would refuse every new place.
    list.truncate(MAX - 1);
    list.push(launch);
    if let Ok(text) = serde_json::to_vec(&list) {
        // Private: it names folders, machines and accounts.
        let _ = crate::util::write_atomic(path, &text, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;

    fn launch(dir: &str) -> RecentLaunch {
        RecentLaunch {
            place: Place::Here,
            host: None,
            dir: dir.into(),
            agent: "claude".into(),
            account: None,
            model: None,
            permissions: "ask".into(),
            count: 0,
            last: 0,
        }
    }

    fn dirs(path: &Path, now: u64) -> Vec<String> {
        load_from(path, now).into_iter().map(|r| r.dir).collect()
    }

    /// The same launch twice is one entry used twice; anything that changes
    /// what the agent may do, or as whom, is another.
    #[test]
    fn a_repeated_launch_is_counted_and_a_different_one_kept_apart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.json");
        record_in(&path, launch("/p"), 100);
        record_in(&path, launch("/p"), 200);
        let yolo = RecentLaunch {
            permissions: "bypass".into(),
            ..launch("/p")
        };
        let work = RecentLaunch {
            account: Some("work".into()),
            ..launch("/p")
        };
        record_in(&path, yolo, 300);
        record_in(&path, work, 300);
        let list = load_from(&path, 300);
        assert_eq!(list.len(), 3);
        let plain = list
            .iter()
            .find(|r| r.permissions == "ask" && r.account.is_none())
            .unwrap();
        assert_eq!((plain.count, plain.last), (2, 200));
    }

    /// Often beats once, until the often is weeks old.
    #[test]
    fn launches_rank_by_how_often_and_how_lately() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.json");
        let now = 100 * DAY;
        for _ in 0..3 {
            record_in(&path, launch("/often"), now - DAY);
        }
        record_in(&path, launch("/once"), now);
        assert_eq!(dirs(&path, now), ["/often", "/once"]);
        let later = now + 42 * DAY;
        record_in(&path, launch("/today"), later);
        assert_eq!(dirs(&path, later)[0], "/today");
    }

    /// The list stops at its cap, and the launch just made is never the one
    /// that goes.
    #[test]
    fn a_full_list_still_takes_a_new_launch() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.json");
        for i in 0..MAX {
            record_in(&path, launch(&format!("/fav{i}")), 1_000);
            record_in(&path, launch(&format!("/fav{i}")), 1_000);
        }
        record_in(&path, launch("/new"), 1_000);
        let kept = dirs(&path, 1_000);
        assert_eq!(kept.len(), MAX);
        assert!(kept.contains(&"/new".to_string()));
    }

    /// Two dashboards record at once, and both launches are there.
    #[test]
    fn launches_recorded_at_the_same_moment_are_all_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.json");
        std::thread::scope(|s| {
            for i in 0..4 {
                let path = &path;
                s.spawn(move || {
                    // Losing the wait for the lock is allowed; losing what
                    // another wrote is not. So each tries until it is in.
                    while !dirs(path, 5).contains(&format!("/p{i}")) {
                        record_in(path, launch(&format!("/p{i}")), 5);
                    }
                });
            }
        });
        assert_eq!(dirs(&path, 5).len(), 4);
    }

    /// A damaged file is an empty list and is written over by the next
    /// launch; a damaged entry goes alone. One whose permissions are missing
    /// or unknown is damaged: it is never read as some other setting.
    #[test]
    fn what_does_not_read_is_dropped_and_the_rest_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.json");
        for junk in ["", "{", "{\"a\":1}", "[1,null,{}]"] {
            std::fs::write(&path, junk).unwrap();
            assert!(load_from(&path, 1).is_empty(), "{junk}");
        }
        let good = serde_json::to_value(launch("/good")).unwrap();
        let with = |key: &str, value: serde_json::Value| {
            let mut v = good.clone();
            v[key] = value;
            v
        };
        let mut unsaid = good.clone();
        unsaid.as_object_mut().unwrap().remove("permissions");
        let list = serde_json::json!([
            unsaid,
            with("permissions", "whatever".into()),
            with("agent", "rm -rf".into()),
            with("agent", "shell\u{1b}[2J".into()),
            with("dir", "relative".into()),
            with("dir", "/a\nb".into()),
            with("place", "ssh".into()),
            with("host", "-oProxyCommand=x".into()),
            with("model", "--yolo".into()),
            with("account", "-x".into()),
            good,
        ]);
        std::fs::write(&path, list.to_string()).unwrap();
        assert_eq!(dirs(&path, 1), ["/good"]);
        record_in(&path, launch("/next"), 2);
        assert_eq!(dirs(&path, 2).len(), 2);
    }
}
