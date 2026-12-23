//! Where Codex keeps its rollouts, and what a rollout's head says about the
//! session. Reading the turns stays in cctop-core's `session::codex`.

use super::codex_line::Line;
use super::{Discovered, last_entry_ms, scan_first_lines, transcript_files};
use crate::time::parse_ts;
use crate::{Provider, paths};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Debug, Clone, Default)]
pub struct StaticParts {
    pub session_id: String,
    pub started_at: String,
    pub model: String,
    pub cwd: String,
    /// The session that spawned this one, for a subagent's rollout.
    pub parent: Option<String>,
    pub agent_nickname: String,
    /// Where the agent sits under its parent: `/root/<task name>`.
    pub agent_path: String,
}

/// Parent id -> the rollouts that named it, filled in as heads are read.
///
/// Nothing in a parent's own rollout or in the tree says which files are its
/// subagents'; only their heads do, and the walk reads every head anyway.
static SUBAGENTS: LazyLock<Mutex<HashMap<String, Vec<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static STATIC_CACHE: LazyLock<Mutex<HashMap<PathBuf, StaticParts>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn collect_static(path: &Path) -> StaticParts {
    if let Ok(cache) = STATIC_CACHE.lock()
        && let Some(hit) = cache.get(path)
    {
        return hit.clone();
    }

    let mut parts = StaticParts::default();
    if let Some(uuid) = rollout_id(path) {
        parts.session_id = uuid.to_string();
    }

    let mut done = false;
    let mut first_meta = true;
    scan_first_lines(path, 50, |bytes| {
        if done {
            return true;
        }
        let Some(item) = Line::parse(bytes) else {
            return false;
        };
        let payload = item.payload.get();
        match item.kind.get() {
            Some("session_meta") => {
                if let Some(p) = payload {
                    // The first only, here too: a subagent's second is its
                    // parent's.
                    if std::mem::take(&mut first_meta) {
                        let owned = |s: Option<&str>| s.unwrap_or_default().to_string();
                        parts.parent = p.parent_thread_id.get().map(str::to_string);
                        parts.agent_nickname = owned(p.agent_nickname.get());
                        parts.agent_path = owned(p.agent_path.get());
                    }
                    // A forked rollout carries a second session_meta naming the
                    // original session it was forked from. The filename UUID (or
                    // the first session_meta) is this file's own identity; later
                    // session_meta entries must not overwrite it.
                    if parts.session_id.is_empty()
                        && let Some(id) = p.id.get()
                    {
                        parts.session_id = id.to_string();
                    }
                    if parts.started_at.is_empty()
                        && let Some(ts) = p.timestamp.get().or_else(|| item.timestamp.get())
                    {
                        parts.started_at = ts.to_string();
                    }
                    if parts.cwd.is_empty()
                        && let Some(cwd) = p.cwd.get()
                    {
                        parts.cwd = cwd.to_string();
                    }
                }
            }
            Some("turn_context") => {
                if let Some(m) = payload.and_then(|p| p.model.get()) {
                    parts.model = m.to_string();
                }
            }
            _ => {}
        }
        done = !parts.session_id.is_empty()
            && !parts.started_at.is_empty()
            && !parts.model.is_empty()
            && !parts.cwd.is_empty();
        true
    });

    // Not before its metadata is written: a head kept too early would leave a
    // new subagent a row of its own for as long as this process runs.
    if !parts.session_id.is_empty()
        && !first_meta
        && let Ok(mut cache) = STATIC_CACHE.lock()
        && cache.insert(path.to_path_buf(), parts.clone()).is_none()
        && let Some(parent) = &parts.parent
        && let Ok(mut subagents) = SUBAGENTS.lock()
    {
        subagents
            .entry(parent.clone())
            .or_default()
            .push(path.to_path_buf());
    }
    parts
}

/// The session id a rollout's name carries.
fn rollout_id(path: &Path) -> Option<&str> {
    paths::trailing_uuid(path.file_stem()?.to_str()?)
}

/// The rollouts of every subagent under `main`, and of theirs, among the ones
/// whose heads have been read — which a walk does before anything asks. Empty
/// for any other harness's transcript.
pub fn subagent_rollouts(main: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let (Some(id), Ok(index)) = (rollout_id(main), SUBAGENTS.lock()) else {
        return files;
    };
    // Each id once: a rollout moved to the archive is known by both paths, and
    // nothing promises the links make a tree.
    let mut ids = vec![id.to_string()];
    let mut at = 0;
    while let Some(children) = ids.get(at).map(|id| index.get(id)) {
        for file in children.into_iter().flatten() {
            if let Some(id) = rollout_id(file)
                && !ids.iter().any(|seen| seen == id)
                && file.is_file()
            {
                ids.push(id.to_string());
                files.push(file.clone());
            }
        }
        at += 1;
    }
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    files
}

/// `files` without the subagents whose parent is among them. Those are folded
/// into the parent's row ([`subagent_rollouts`]); one whose parent is gone
/// keeps a row of its own, or its spend would be nowhere.
pub fn without_subagents(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let present: HashSet<String> = files
        .iter()
        .filter_map(|f| rollout_id(f).map(str::to_string))
        .collect();
    let own_row = |file: &PathBuf| {
        let parent = collect_static(file).parent;
        match (rollout_id(file), parent) {
            (Some(id), Some(parent)) => parent == id || !present.contains(&parent),
            _ => true,
        }
    };
    files.into_iter().filter(own_row).collect()
}

/// When a rollout line is a turn — a message, a tool call or its output, the
/// model's reasoning — its time in Unix milliseconds.
///
/// The event stream beside it (`token_count`, `turn_context`, the
/// `session_meta` a resume repeats) is bookkeeping, and so is a `developer`
/// or `system` message: Codex writes its own instructions in that shape.
pub fn turn_ms(bytes: &[u8]) -> Option<i64> {
    let item = Line::parse(bytes)?;
    if !item.kind.is("response_item") {
        return None;
    }
    let payload = item.payload.get()?;
    if payload.kind.is("message") && !(payload.role.is("user") || payload.role.is("assistant")) {
        return None;
    }
    parse_ts(item.timestamp.get()?).map(|d| d.timestamp_millis())
}

/// Every rollout file, newest first, subagents' included.
pub fn rollouts() -> Vec<PathBuf> {
    let mut files: Vec<_> = paths::codex_sessions_roots()
        .iter()
        .filter(|root| paths::dir_exists(root))
        .flat_map(|root| paths::rglob(root, ".jsonl"))
        .collect();
    // By filename, not full path: the rollout name carries the timestamp, and
    // sorting by path would order by whose home the file sits in first.
    files.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
    files.reverse();
    files
}

/// The session one rollout holds.
pub fn discover(path: PathBuf) -> Discovered {
    let statics = collect_static(&path);
    // A subagent writes to its own rollout while its parent's stands still.
    let files = transcript_files(&path);
    let mtime = files
        .iter()
        .map(|f| paths::file_mtime_ms(f))
        .max()
        .unwrap_or(0) as i64;
    let touched_at = chrono::DateTime::from_timestamp_millis(mtime)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| statics.started_at.clone());
    let last_active = files
        .iter()
        .filter_map(|f| last_entry_ms(f, turn_ms))
        .max()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| touched_at.clone());

    let mut s = Discovered::new(Provider::Codex, statics.session_id);
    s.started_at = statics.started_at;
    s.last_active = last_active;
    s.touched_at = touched_at;
    s.model = statics.model;
    s.label_source = statics.cwd;
    s.data_file = Some(path);
    s
}

/// All Codex rollout sessions, newest file first.
pub fn list() -> Vec<Discovered> {
    without_subagents(rollouts())
        .into_iter()
        .map(discover)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARENT: &str = "0a000000-0000-4000-8000-000000000001";
    const CHILD: &str = "0a000000-0000-4000-8000-000000000002";
    const GRANDCHILD: &str = "0a000000-0000-4000-8000-000000000003";
    const ORPHAN: &str = "0a000000-0000-4000-8000-000000000004";

    /// A subagent's rollout opens with its own metadata, naming its parent,
    /// and then its parent's, which names nobody. Both generations fold into
    /// the session; one whose parent is gone stays a row.
    #[test]
    fn subagents_are_folded_under_a_parent_that_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let write = |id: &str, parent: Option<&str>| {
            let path = dir
                .path()
                .join(format!("rollout-2026-08-20T03-18-17-{id}.jsonl"));
            let mut text = String::new();
            if let Some(parent) = parent {
                let meta = serde_json::json!({"type": "session_meta", "payload": {
                    "id": id, "cwd": "/w", "parent_thread_id": parent, "agent_nickname": "Hume",
                }});
                text = format!("{meta}\n");
            }
            let meta = serde_json::json!({"type": "session_meta", "payload": {
                "id": PARENT, "cwd": "/w",
            }});
            std::fs::write(&path, format!("{text}{meta}\n")).unwrap();
            path
        };
        let parent = write(PARENT, None);
        // Read once while its first line was still to come.
        let child = dir
            .path()
            .join(format!("rollout-2026-08-20T03-18-17-{CHILD}.jsonl"));
        std::fs::write(&child, "").unwrap();
        assert_eq!(collect_static(&child).parent, None);
        assert_eq!(write(CHILD, Some(PARENT)), child);
        let grandchild = write(GRANDCHILD, Some(CHILD));
        let orphan = write(ORPHAN, Some("0a000000-0000-4000-8000-000000000009"));

        let files = vec![
            orphan.clone(),
            grandchild.clone(),
            child.clone(),
            parent.clone(),
        ];
        assert_eq!(without_subagents(files), [orphan, parent.clone()]);
        assert_eq!(
            transcript_files(&parent),
            [parent.clone(), child.clone(), grandchild]
        );
        assert_eq!(collect_static(&child).agent_nickname, "Hume");
    }
}
