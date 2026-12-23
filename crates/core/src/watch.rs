//! Watch the provider directories so a new session appears without waiting for
//! the next walk.
//!
//! Only *discovery* is event-driven. A transcript being appended to says nothing
//! this program doesn't already know — the fast tick re-reads the running rows
//! anyway, and their size and mtime tell it what changed for the cost of one
//! `stat`. What polling genuinely can't do cheaply is notice a session that did
//! not exist before, because that means walking every provider's directory tree.
//! So the walk becomes a safety net and this becomes the trigger.
//!
//! One walk per create would still be too few. A transcript is created before it
//! carries enough to build a session from — Claude writes the file at startup and
//! the model name only arrives with the first assistant message — so the walk the
//! create triggers finds nothing, and the appends that follow are the very events
//! this module ignores. Creates are therefore remembered until they turn into a
//! session, and the caller re-walks while any are outstanding.
//!
//! Watch failures are not errors: a provider directory may not exist, and on
//! Linux a recursive watch consumes one inotify watch per directory, which a
//! large enough tree can exhaust. Either way the periodic walk still runs, so the
//! only cost is that a new session takes until the next one to appear.

use crate::pricing::Provider;
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a created file stays worth re-walking for.
///
/// A transcript exists before it says anything a session can be built from —
/// Claude writes the file at startup and the first assistant message, which is
/// where the model name comes from, lands whenever the model answers. Until then
/// a walk finds nothing, so the create alone cannot be the last word.
const PENDING_FOR: Duration = Duration::from_secs(120);

/// Gap between walks while a created file has yet to become a session.
///
/// Short, because this is the window in which a session the user just started is
/// missing from the table; bounded, because the walk is the expensive one and a
/// file may sit there for a while before the model first answers.
pub const PENDING_WALK_INTERVAL: Duration = Duration::from_secs(3);

/// Cap on remembered creates, so a provider rewriting a directory in bulk cannot
/// grow this without bound.
const MAX_PENDING: usize = 256;

pub struct Watch {
    /// Dropping this stops the watch, so it is held for its lifetime alone.
    _watcher: notify::RecommendedWatcher,
    structural: Arc<AtomicBool>,
    /// Files seen created, with when — dropped once they turn into a session.
    pending: Arc<Mutex<HashMap<PathBuf, Instant>>>,
}

impl Watch {
    /// Begin watching every provider root that exists.
    ///
    /// `None` when no watcher could be created at all, which leaves the caller on
    /// its periodic walk.
    pub fn start() -> Option<Self> {
        let structural = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let mut watcher = watcher(Arc::clone(&structural), Arc::clone(&pending)).ok()?;

        let mut watching = 0usize;
        for (root, mode) in roots() {
            if watcher.watch(&root, mode).is_ok() {
                watching += 1;
            }
        }
        // Nothing watched means nothing will ever fire, and claiming otherwise
        // would let the caller stretch its walk interval for no reason.
        (watching > 0).then_some(Watch {
            _watcher: watcher,
            structural,
            pending,
        })
    }

    /// Whether a session file appeared or disappeared since the last call.
    ///
    /// Reading clears the flag: each structural change earns exactly one walk.
    pub fn took_structural_change(&self) -> bool {
        self.structural.swap(false, Ordering::Relaxed)
    }

    /// Whether some created file has still to turn into a session.
    ///
    /// One walk per create is not enough, because a transcript is created empty
    /// and only becomes summarizable once the model has spoken. So creates are
    /// remembered and this stays true until the caller reports the path
    /// discovered, the file goes away, or [`PENDING_FOR`] passes — after which
    /// the file is presumed to be something that will never be a session.
    pub fn awaiting_discovery(&self, discovered: impl Fn(&Path) -> bool) -> bool {
        let Ok(mut pending) = self.pending.lock() else {
            return false;
        };
        pending.retain(|path, at| at.elapsed() < PENDING_FOR && path.exists() && !discovered(path));
        !pending.is_empty()
    }
}

/// The watcher behind [`Watch`], raising `flag` and filling `noted`.
///
/// Only creates and removes are asked of the kernel: appends are deliberately
/// ignored (see the module note), and by default every open is an event too,
/// so cctop's own reading of the transcripts woke this thread, in this process
/// and in every other cctop, thousands of times a second.
fn watcher(
    flag: Arc<AtomicBool>,
    noted: Arc<Mutex<HashMap<PathBuf, Instant>>>,
) -> notify::Result<notify::RecommendedWatcher> {
    notify::RecommendedWatcher::new(
        move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res
                && matches!(event.kind, EventKind::Create(_) | EventKind::Remove(_))
                && !event.paths.iter().all(|p| is_noise(p))
            {
                flag.store(true, Ordering::Relaxed);
                note(&noted, &event);
            }
        },
        notify::Config::default()
            .with_event_kinds(notify::EventKindMask::CREATE | notify::EventKindMask::REMOVE),
    )
}

/// Remember created files and forget removed ones.
fn note(pending: &Mutex<HashMap<PathBuf, Instant>>, event: &notify::Event) {
    let Ok(mut pending) = pending.lock() else {
        return;
    };
    for path in event.paths.iter().filter(|p| !is_noise(p)) {
        crate::elog::event(
            "watch",
            match event.kind {
                EventKind::Create(_) => "create",
                _ => "remove",
            },
            serde_json::json!({ "path": path.display().to_string() }),
        );
        match event.kind {
            // Directories are containers; what gets summarized is the file that
            // lands inside one, which arrives as its own create.
            EventKind::Create(_) if path.is_file() && !listed_at_once(path) => {
                if pending.len() < MAX_PENDING {
                    pending.insert(path.clone(), Instant::now());
                }
            }
            _ => {
                pending.remove(path);
            }
        }
    }
}

/// Paths a create says nothing about.
///
/// Gemini's `tool-outputs/` sits inside the root that holds its chats and takes
/// one file per tool call, so a recursive watch there fires throughout every
/// turn — each event costing a walk that can only find the session it already
/// has. Its own discovery and the fingerprint both skip that directory for the
/// same reason, so the watch does too rather than paying for it.
fn is_noise(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "tool-outputs")
        || is_sqlite_sidecar(path)
        || is_claude_noise(path)
        || is_antigravity_noise(path)
        || is_vibe_noise(path)
}

/// What SQLite makes and unmakes beside a database, which is never a session.
///
/// Told by the extension, `x.db-wal`, not the name: a project directory is
/// named after its path, and `-home-u-journal` is one.
fn is_sqlite_sidecar(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["-wal", "-shm", "-journal"].iter().any(|s| e.ends_with(s)))
}

/// Anything under a Claude projects root but a project's directory and the
/// transcripts directly in it, `<slug>/<id>.jsonl`.
///
/// A working session fills `<slug>/<id>/` with subagents, workflow runs and
/// spilled tool results. None is ever a row's file, so each held a re-walk
/// open for [`PENDING_FOR`], and agents at work meant walks without end. A
/// subagent's figures still arrive with its parent's row, which is live.
///
/// Not Claude for Mac's roots, whose transcripts nest deeper.
fn is_claude_noise(path: &Path) -> bool {
    static ROOTS: std::sync::LazyLock<Vec<PathBuf>> =
        std::sync::LazyLock::new(crate::config::claude_projects_roots);
    ROOTS.iter().any(|root| {
        path.strip_prefix(root)
            .is_ok_and(|rest| match rest.components().count() {
                0 | 1 => false,
                2 => rest.extension().is_none_or(|e| e != "jsonl"),
                _ => true,
            })
    })
}

/// `path` below the Antigravity `brain/` directory it is in, if it is in one.
fn in_antigravity_brain(path: &Path) -> Option<&Path> {
    static ROOTS: std::sync::LazyLock<Vec<PathBuf>> =
        std::sync::LazyLock::new(crate::config::antigravity_brains);
    ROOTS.iter().find_map(|root| path.strip_prefix(root).ok())
}

/// Anything inside an Antigravity conversation but its logs.
///
/// `agy` creates a file for each step's output, message, task and log chunk.
/// The full log is let through beside the transcript because `agy` makes both
/// right after their directory, when the watch on it may be too late for the
/// first.
fn is_antigravity_noise(path: &Path) -> bool {
    in_antigravity_brain(path).is_some_and(|rest| {
        rest.components().count() > 1
            && !["transcript.jsonl", "transcript_full.jsonl"]
                .iter()
                .any(|log| rest.ends_with(Path::new(".system_generated/logs").join(log)))
    })
}

/// Whether a new file is a row as soon as it exists, so that the one walk its
/// create earns is enough. Antigravity's transcripts are; and a subagent's is
/// never a row, so waiting for it would walk for all of [`PENDING_FOR`].
fn listed_at_once(path: &Path) -> bool {
    in_antigravity_brain(path).is_some()
}

/// Anything inside a Vibe session but its `meta.json`.
///
/// Vibe's unified store is Gemini's case again: every step of a turn creates
/// chunks, a journal segment or a generation, none of which is ever a
/// session's file, so each would hold a re-walk open for [`PENDING_FOR`]. A
/// session arrives as its directory and its `meta.json`, which is all that is
/// let through.
fn is_vibe_noise(path: &Path) -> bool {
    static ROOTS: std::sync::LazyLock<Vec<PathBuf>> =
        std::sync::LazyLock::new(crate::config::vibe_sessions_roots);
    ROOTS.iter().any(|root| {
        let Ok(rest) = path.strip_prefix(root) else {
            return false;
        };
        // `session_*` is one level down, `unified/<id>` two.
        let session_depth = if rest.starts_with("unified") { 2 } else { 1 };
        let depth = rest.components().count();
        !(depth <= session_depth || depth == session_depth + 1 && path.ends_with("meta.json"))
    })
}

/// Every provider's session root that is present on this machine.
///
/// Built from [`Provider::ALL`] through [`provider_roots`], whose match has no
/// wildcard arm, so a new provider has to say what is watched for it — even if
/// the answer, as for Windsurf, is nothing.
fn roots() -> Vec<(PathBuf, RecursiveMode)> {
    let mut roots: Vec<_> = Provider::ALL
        .into_iter()
        .flat_map(|p| provider_roots(p).into_iter().map(move |r| (r, mode(p))))
        .collect();
    roots.retain(|(r, _)| r.is_dir());
    roots
}

/// OpenCode's root alone, and everybody else's tree.
///
/// Its databases are files in the root, while the directories beside them are
/// git snapshots and whole checkouts: thousands of watches, and a walk for
/// every file an agent wrote in one. A session it starts is a row in a
/// database that already exists, so its hook or the periodic walk is what
/// lists it, and until then its process has a row of its own.
fn mode(provider: Provider) -> RecursiveMode {
    match provider {
        Provider::OpenCode => RecursiveMode::NonRecursive,
        _ => RecursiveMode::Recursive,
    }
}

/// The directories in which a new `provider` session arrives as a create, in
/// every home being scanned, so a session another user starts shows up as
/// promptly as one of this user's does.
///
/// Windsurf is deliberately absent, and is the one provider the periodic walk
/// alone covers. Its sessions live inside a per-workspace sqlite database that
/// is rewritten in place, so a new conversation arrives as a *write* to a file
/// that already exists — never the create this module listens for — while the
/// journal and WAL files sqlite makes and unmakes on every commit would fire
/// creates and removes continuously. Watching it would cost walks all day and
/// still miss the event it was added for. The fingerprint, which reads writes
/// rather than creates, does cover it.
///
/// Devin is half the same case. Its `sessions.db` sits in the CLI directory
/// and churns exactly as Windsurf's does, so that directory is not watched; but
/// a session normally gets its own `transcripts/<id>.json`, whose creation is an
/// event worth having, so `transcripts/` alone is watched for it. A session with
/// no transcript is found by the fingerprint, which reads the database's writes.
fn provider_roots(provider: Provider) -> Vec<PathBuf> {
    use crate::config;
    match provider {
        Provider::Claude => {
            let mut roots = config::claude_projects_roots();
            roots.extend(config::claude_mac_roots(
                &config::CLAUDE_MAC_COWORK_ROOT,
                "local-agent-mode-sessions",
            ));
            roots.extend(config::claude_mac_roots(
                &config::CLAUDE_MAC_CODE_ROOT,
                "claude-code-sessions",
            ));
            roots
        }
        Provider::Codex => config::codex_sessions_roots(),
        Provider::Cursor => config::cursor_projects_roots(),
        Provider::Devin => config::devin_cli_dirs()
            .into_iter()
            .map(|cli| cli.join("transcripts"))
            .collect(),
        Provider::Gemini => config::gemini_chats_roots(),
        Provider::OpenCode => config::opencode_data_roots(),
        Provider::Pi => config::pi_sessions_roots(),
        Provider::Vibe => config::vibe_sessions_roots(),
        Provider::Windsurf => Vec::new(),
        // `brain/` alone: a new conversation arrives there as a directory,
        // while the summaries database beside it churns as Windsurf's does.
        Provider::Antigravity => config::antigravity_brains(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_wait::waits_for;

    /// A Vibe session is let through as its directory and its `meta.json`;
    /// what its store writes on every step is not, in either layout.
    #[test]
    fn only_a_vibe_sessions_own_files_are_news() {
        let root = &*crate::config::VIBE_SESSIONS_ROOT;
        for news in [
            "unified/abc",
            "unified/abc/meta.json",
            "session_20260515_1_x",
            "session_20260515_1_x/meta.json",
        ] {
            assert!(!is_noise(&root.join(news)), "{news} should be news");
        }
        for noise in [
            "unified/abc/chunks/f00.json",
            "unified/abc/journal/0000000000000300.jsonl",
            "unified/abc/generations/0000000000000299/manifest.json",
            "session_20260515_1_x/messages.jsonl",
            "active/abc.lock",
        ] {
            assert!(is_noise(&root.join(noise)), "{noise} should be noise");
        }
        assert!(!is_noise(Path::new("/elsewhere/chunks/f00.json")));
    }

    /// An `agy` conversation is news as its directory and its logs, never as
    /// what each step writes, and no file of it is waited for.
    #[test]
    fn only_an_antigravity_conversations_logs_are_news() {
        let root = &crate::config::antigravity_brains()[0];
        for news in [
            "abc",
            "abc/.system_generated/logs/transcript.jsonl",
            "abc/.system_generated/logs/transcript_full.jsonl",
        ] {
            assert!(!is_noise(&root.join(news)), "{news} should be news");
            assert!(listed_at_once(&root.join(news)));
        }
        for noise in [
            "abc/.system_generated",
            "abc/.system_generated/steps/9/output.txt",
            "abc/.system_generated/messages/1.json",
            "abc/.system_generated/logs/chunks/transcript/0.jsonl",
        ] {
            assert!(is_noise(&root.join(noise)), "{noise} should be noise");
        }
        assert!(!listed_at_once(Path::new("/elsewhere/transcript.jsonl")));
    }

    /// A new Claude session is let through as its project and its transcript;
    /// what a working one files under its own directory is not, and neither is
    /// what SQLite keeps beside a database.
    #[test]
    fn only_a_claude_transcript_is_news_among_a_sessions_files() {
        let root = &crate::config::claude_projects_roots()[0];
        for news in ["slug", "-home-u-journal", "slug/abc.jsonl"] {
            assert!(!is_noise(&root.join(news)), "{news} should be news");
        }
        for noise in [
            "slug/abc",
            "slug/abc/subagents/agent-x.jsonl",
            "slug/abc/subagents/workflows/run/agent-x.jsonl",
            "slug/abc/tool-results/x.txt",
            "slug/memory/x.md",
        ] {
            assert!(is_noise(&root.join(noise)), "{noise} should be noise");
        }
        assert!(is_noise(Path::new("/elsewhere/opencode.db-wal")));
        assert!(!is_noise(Path::new("/elsewhere/opencode.db")));
    }

    /// A new Antigravity conversation is let through as its directory and its
    /// transcript, and the steps of a running one are not.
    #[test]
    fn only_an_antigravity_transcript_is_news_among_a_conversations_files() {
        let root = &crate::config::antigravity_brains()[0];
        for news in ["id", "id/.system_generated/logs/transcript.jsonl"] {
            assert!(!is_noise(&root.join(news)), "{news} should be news");
        }
        for noise in ["id/.system_generated/steps/4", "id/plan.md"] {
            assert!(is_noise(&root.join(noise)), "{noise} should be noise");
        }
    }

    /// Only creates are asked of the kernel, so a directory made after the
    /// watch began has to be picked up by its own create, or a new project's
    /// first session would be missed.
    #[test]
    fn a_file_in_a_directory_made_later_still_arrives() {
        let dir = tempfile::tempdir().unwrap();
        let watch = watch_dir(dir.path());
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        assert!(waits_for(|| watch.took_structural_change()));
        let arrived = waits_for(|| {
            // Again each time: the watch on the new directory follows its
            // create by a moment, and a file made before it is not seen.
            let _ = std::fs::remove_file(project.join("new.jsonl"));
            std::fs::write(project.join("new.jsonl"), b"{}\n").unwrap();
            watch.awaiting_discovery(|_| false)
        });
        assert!(arrived, "a create in a new directory was not seen");
    }

    /// Devin is watched where a new session is a create — its `transcripts/`
    /// directories — and never at the CLI directory itself, whose `sessions.db`
    /// would fire a journal create and remove on every commit.
    #[test]
    fn devin_is_watched_at_its_transcripts_not_its_database() {
        let watched = provider_roots(Provider::Devin);
        let cli = crate::config::devin_cli_dirs();
        assert_eq!(watched.len(), cli.len());
        for (watched, cli) in watched.iter().zip(&cli) {
            assert_eq!(watched, &cli.join("transcripts"));
        }
    }

    /// A watch over `dir` alone, built the way [`Watch::start`] builds one.
    fn watch_dir(dir: &Path) -> Watch {
        let structural = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let mut watcher = watcher(Arc::clone(&structural), Arc::clone(&pending)).unwrap();
        watcher.watch(dir, RecursiveMode::Recursive).unwrap();
        Watch {
            _watcher: watcher,
            structural,
            pending,
        }
    }

    /// A create under a watched tree has to reach the flag, and reading it has to
    /// disarm it — otherwise every tick would trigger a full walk forever.
    #[test]
    fn a_created_file_arms_the_flag_once() {
        let dir = tempfile::tempdir().unwrap();
        let watch = watch_dir(dir.path());

        std::fs::write(dir.path().join("new-session.jsonl"), b"{}\n").unwrap();
        let armed = waits_for(|| watch.took_structural_change());

        assert!(armed, "a created file did not reach the flag");
        assert!(
            !watch.took_structural_change(),
            "reading the flag must disarm it"
        );
    }

    /// The walk a create earns runs while the transcript is still empty, so the
    /// create has to keep asking for walks until the file is a session — and stop
    /// the moment it is, or every tick would walk forever.
    #[test]
    fn a_create_keeps_asking_until_it_is_discovered() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let watch = watch_dir(&root);
        let transcript = root.join("new-session.jsonl");

        std::fs::write(&transcript, b"{}\n").unwrap();
        let waiting = waits_for(|| watch.awaiting_discovery(|_| false));

        assert!(waiting, "a created file was not remembered");
        assert!(
            watch.awaiting_discovery(|_| false),
            "an undiscovered create must survive being read"
        );
        assert!(
            !watch.awaiting_discovery(|path| path == transcript),
            "a discovered create must stop asking for walks"
        );
        assert!(
            !watch.awaiting_discovery(|_| false),
            "a discovered create must be forgotten, not re-armed"
        );
    }

    /// Gemini's chat root is watched for the sake of new sessions, and the tool
    /// output it writes beside them lands under the same tree — a file per tool
    /// call, all turn long. If those earned walks, watching Gemini would cost
    /// more than the discovery it accelerates.
    #[test]
    fn tool_output_does_not_earn_a_walk() {
        let dir = tempfile::tempdir().unwrap();
        // Canonicalised for the same reason as the test above: the path the
        // watcher reports is compared against one built here.
        let root = dir.path().canonicalize().unwrap();
        let watch = watch_dir(&root);
        let noise = root.join("tool-outputs");
        std::fs::create_dir(&noise).unwrap();
        let chat = root.join("session-1.json");

        std::fs::write(noise.join("call-1.json"), b"{}\n").unwrap();
        // The chat that follows has to still get through, which also gives the
        // watcher long enough to have delivered the noise had it been going to.
        std::fs::write(&chat, b"{}\n").unwrap();
        assert!(
            waits_for(|| watch.awaiting_discovery(|_| false)),
            "a created chat was not remembered"
        );
        assert!(
            !watch.awaiting_discovery(|path| path == chat),
            "a tool output kept asking for walks"
        );
    }

    /// A file that vanishes before it ever became a session must not hold the
    /// walk cadence open for the whole pending window.
    #[test]
    fn a_removed_create_stops_asking() {
        let dir = tempfile::tempdir().unwrap();
        let watch = watch_dir(dir.path());
        let transcript = dir.path().join("doomed.jsonl");

        std::fs::write(&transcript, b"{}\n").unwrap();
        assert!(
            waits_for(|| watch.awaiting_discovery(|_| false)),
            "a created file was not remembered"
        );

        std::fs::remove_file(&transcript).unwrap();
        assert!(
            !watch.awaiting_discovery(|_| false),
            "a file that no longer exists must not keep asking for walks"
        );
    }
}
