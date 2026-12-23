//! What every worktree still holds, and the three things that can be done
//! about it: remove it, link it back to git, delete its build output.
//!
//! Agents make worktrees, finish, and leave: nothing committed, or nothing
//! pushed, or everything landed and a folder of build output behind. git knows
//! which is which for one worktree at a time; this asks it for all of them, in
//! the repositories sessions have used.
//!
//! # Removing one must lose nothing
//!
//! [`State::Safe`] is the only state [`remove`] acts on, and it is what is left
//! when everything else has been ruled out, so an error, a timeout or an odd
//! answer lands on a state that keeps the folder. [`remove`] works the state
//! out again itself rather than trusting the row it was asked from, and then
//! hands the folder to `git worktree remove` without `--force`, which makes its
//! own check of tracked and untracked files. What git does *not* check, and
//! deletes without a word, is checked here: ignored files, changes hidden by
//! `skip-worktree`, a rebase half done, a process working inside.
//!
//! The branch is always kept, so a wrong "merged" would still lose no commit.
//!
//! # Merged is a question about content
//!
//! A squash or a rebase lands the work under new commit ids, and git calls the
//! branch unmerged forever. `git cherry` compares patches instead: every commit
//! of the branch has its twin on the default branch (a rebase), or the whole
//! branch as one patch does (a squash). A twin that was edited while landing
//! has another patch and reads "not merged", which is the safe way to be wrong.
//!
//! # A broken link
//!
//! A linked worktree is two pointers: its `.git` file names a record in the
//! repository, and the record names the folder. Moving the repository breaks
//! both; `git worktree prune`, which `git gc` runs, then deletes the record,
//! and `git worktree list` no longer knows the folder. So folders are also
//! looked for where sessions worked and beside the worktrees git does know.
//!
//! ponytail: a process of another user, or one that hides its `/proc` entry, is
//! not seen; blocking on every root daemon would block always.

use crate::changes::git;
use crate::pull_request::run;
use crate::session::{Session, SubagentStatus};
use crate::worktree::{locate, pointer, repo_dir};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

/// How long one question to git may take before its answer is "do not know".
const QUICK: Duration = Duration::from_secs(20);
/// For what writes: a removal deletes a tree, a repair hashes one.
const SLOW: Duration = Duration::from_secs(300);
/// git processes at once. The work is mostly theirs, and mostly disk.
const THREADS: usize = 6;

/// What a worktree is, worst first: the order they are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    InUse,
    Broken,
    /// Something could not be asked, or somebody locked it.
    Unclear,
    Uncommitted,
    Unpushed,
    Unmerged,
    /// The repository's own checkout, with nothing left in it: never removed.
    Main,
    Safe,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::InUse => "in use",
            State::Broken => "broken link",
            State::Unclear => "unclear",
            State::Uncommitted => "not committed",
            State::Unpushed => "not pushed",
            State::Unmerged => "not merged",
            State::Main => "main checkout",
            State::Safe => "safe to remove",
        }
    }
}

/// How a broken link would be mended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repair {
    /// The repository still has the record: `git worktree repair`.
    Relink,
    /// The record was pruned: make a new one, on this branch.
    Record { branch: String },
}

/// One worktree.
#[derive(Debug, Clone)]
pub struct Row {
    pub path: PathBuf,
    /// Its repository's common git directory; `None` for a broken link whose
    /// repository cannot be told.
    pub common: Option<PathBuf>,
    pub branch: Option<String>,
    pub state: State,
    /// Why it is in that state, in a sentence.
    pub why: String,
    /// Files changed or untracked.
    pub changed: usize,
    /// Commits on no remote; zero without a remote, and once merged.
    pub unpushed: usize,
    /// Commits the default branch lacks; zero once merged, however it was.
    pub unmerged: usize,
    /// Ignored build directories, relative to `path`.
    pub build: Vec<PathBuf>,
    pub repair: Option<Repair>,
    /// The last session that worked there, by [`Session::key`].
    pub agent: Option<String>,
    pub agent_running: bool,
    /// Unix seconds.
    pub touched: Option<i64>,
}

impl Row {
    fn new(path: &Path) -> Row {
        Row {
            path: path.to_path_buf(),
            common: None,
            branch: None,
            state: State::Unclear,
            why: String::new(),
            changed: 0,
            unpushed: 0,
            unmerged: 0,
            build: Vec::new(),
            repair: None,
            agent: None,
            agent_running: false,
            touched: None,
        }
    }

    /// The repository's name.
    pub fn repo(&self) -> String {
        self.common
            .as_deref()
            .and_then(|c| repo_dir(c).file_name().map(|n| n.to_string_lossy().into()))
            .unwrap_or_default()
    }

    /// Whether a finished session left work here that only this machine has.
    pub fn left_behind(&self) -> bool {
        self.agent.is_some() && !self.agent_running && self.changed + self.unpushed > 0
    }
}

/// Where a session worked: what matching one to a worktree takes.
#[derive(Debug, Clone)]
pub struct Worked {
    pub key: String,
    pub dir: PathBuf,
    pub writes: Vec<PathBuf>,
    pub running: bool,
    pub last: i64,
    /// Its own transcript and its subagents', and whether each is still being
    /// written.
    pub transcripts: Vec<(PathBuf, bool)>,
}

/// A directory a session, or one of its subagents, was in.
struct Seat {
    dir: PathBuf,
    at: i64,
    running: bool,
}

impl Worked {
    /// Everywhere the session is known to have been.
    ///
    /// Its own directory is only where it started. An agent handed a worktree
    /// is most often a subagent of a session in the main checkout: no process
    /// stays in the folder between two commands, and the row's directory never
    /// names it. Its transcript does.
    fn seats(&self) -> Vec<Seat> {
        let mut seats = vec![Seat {
            dir: self.dir.clone(),
            at: self.last,
            running: self.running,
        }];
        for (file, running) in &self.transcripts {
            let at = (crate::config::file_mtime_ms(file) / 1000) as i64;
            seats.extend(visited(file).into_iter().map(|dir| Seat {
                dir: real(&dir),
                at,
                running: *running,
            }));
        }
        seats
    }
}

/// How much of a transcript's end is read for where its agent was.
const TAIL: u64 = 64 * 1024;

/// The directories the end of a transcript puts its agent in: the one recorded
/// with each entry, and those it moved to in a command.
///
// ponytail: whole paths without spaces, in the last 64 KB. A session that went
// by relative paths, or left long ago, is not matched and the row names none.
fn visited(transcript: &Path) -> Vec<PathBuf> {
    type Read = (Option<std::time::SystemTime>, Vec<PathBuf>);
    static SEEN: LazyLock<Mutex<HashMap<PathBuf, Read>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let lock = || SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let stamp = cctop_discovery::archive::stat(transcript).map(|(modified, _)| modified);
    if let Some((at, dirs)) = lock().get(transcript)
        && *at == stamp
    {
        return dirs.clone();
    }
    let text = cctop_discovery::session::read_tail(transcript, TAIL).unwrap_or_default();
    let mut dirs = BTreeSet::new();
    for mark in ["\"cwd\":\"/", "cd /"] {
        for (i, _) in text.match_indices(mark) {
            let path = &text[i + mark.len() - 1..];
            let end = path.find(|c: char| c.is_whitespace() || "\"'\\;&|)".contains(c));
            dirs.insert(PathBuf::from(&path[..end.unwrap_or(path.len())]));
        }
    }
    let dirs: Vec<PathBuf> = dirs.into_iter().collect();
    lock().insert(transcript.to_path_buf(), (stamp, dirs.clone()));
    dirs
}

/// The sessions whose directories are this machine's and this user's.
///
/// Not a sandboxed one: its directory is another machine's, mounted here.
pub fn worked(sessions: &[Session]) -> Vec<Worked> {
    sessions
        .iter()
        .filter(|s| s.remote.is_none() && s.owner.is_none() && s.sandbox.is_none())
        .filter(|s| !s.leftover)
        .filter(|s| s.label_source.starts_with('/'))
        .map(|s| Worked {
            key: s.key(),
            dir: real(Path::new(&s.label_source)),
            writes: s.recent_writes.iter().map(PathBuf::from).collect(),
            running: s.is_running(),
            last: crate::util::parse_ts(&s.last_active).map_or(0, |t| t.timestamp()),
            transcripts: transcripts(s),
        })
        .collect()
}

fn transcripts(s: &Session) -> Vec<(PathBuf, bool)> {
    // Some harnesses keep every session in one database.
    let lines = |f: &&PathBuf| f.extension().is_some_and(|e| e == "jsonl");
    let Some(main) = s.data_file.as_ref().filter(lines) else {
        return Vec::new();
    };
    let dir = crate::session::subagents_dir(main);
    let agents = s.subagents.iter().filter(|a| !a.ghost).map(|a| {
        let running = s.is_running() && a.status == SubagentStatus::Running;
        (dir.join(&a.agent_id).with_extension("jsonl"), running)
    });
    std::iter::once((main.clone(), s.is_running()))
        .chain(agents)
        .collect()
}

/// `path` with its symlinks resolved, or as it is when it is not there: git
/// and the kernel answer with resolved paths, a session with the one it was
/// started by.
fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// One entry of `git worktree list`.
#[derive(Debug, Clone, Default)]
struct Listed {
    path: PathBuf,
    head: Option<String>,
    branch: Option<String>,
    bare: bool,
    locked: Option<String>,
}

/// Every worktree the repository has a record of, its main one first.
fn listed(common: &Path) -> Result<Vec<Listed>, String> {
    let out = run(git(common).args(["worktree", "list", "--porcelain"]), QUICK)?;
    let mut all: Vec<Listed> = Vec::new();
    for line in out.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        if word == "worktree" {
            all.push(Listed {
                path: real(Path::new(rest)),
                ..Listed::default()
            });
            continue;
        }
        let Some(at) = all.last_mut() else { continue };
        match word {
            "HEAD" if rest.bytes().any(|b| b != b'0') => at.head = Some(rest.to_string()),
            "branch" => {
                at.branch = Some(rest.strip_prefix("refs/heads/").unwrap_or(rest).to_string());
            }
            "bare" => at.bare = true,
            "locked" => at.locked = Some(rest.to_string()),
            _ => {}
        }
    }
    let main = all.first_mut().ok_or("git listed no worktrees")?;
    // A submodule's repository is inside another's, and git lists that place
    // for its main worktree instead of the checkout.
    if main.path == common && !main.bare {
        let top = run(git(common).args(["rev-parse", "--show-toplevel"]), QUICK)?;
        main.path = real(Path::new(top.trim_end_matches('\n')));
    }
    Ok(all)
}

/// Whether `root`'s own `.git` file leads to a record of `common`, and that
/// record leads back.
fn linked(root: &Path, common: &Path) -> bool {
    let Some(record) = pointer(root) else {
        return false;
    };
    record.join("HEAD").is_file()
        && locate(root).is_some_and(|(c, _)| real(&c) == common)
        && std::fs::read_to_string(record.join("gitdir"))
            .is_ok_and(|back| real(Path::new(back.trim())) == real(&root.join(".git")))
}

/// What the repository measures its branches against.
struct Against {
    /// The default branch, remote and local, as `(ref, commit)`.
    defaults: Vec<(String, String)>,
    has_remote: bool,
}

fn against(common: &Path) -> Result<Against, String> {
    let mut names = crate::insight::ship::default_refs(common)?;
    // "HEAD" is that function's word for having found none. The branch the main
    // checkout is on stands in for it, but only a branch: a commit nothing
    // names is no place for work to have landed.
    names.retain(|n| n != "HEAD");
    if names.is_empty()
        && let Ok(head) = run(git(common).args(["symbolic-ref", "-q", "HEAD"]), QUICK)
    {
        names.push(head.trim().to_string());
    }
    let mut defaults = Vec::new();
    for name in names {
        let commit = format!("{name}^{{commit}}");
        // A branch with no commit yet is nothing to be merged into.
        if let Ok(sha) = run(
            git(common).args(["rev-parse", "--verify", "-q", &commit]),
            QUICK,
        ) {
            defaults.push((name, sha.trim().to_string()));
        }
    }
    let remote = run(
        git(common).args(["for-each-ref", "--count=1", "refs/remotes"]),
        QUICK,
    )?;
    Ok(Against {
        defaults,
        has_remote: !remote.trim().is_empty(),
    })
}

/// `git rev-list --count` with `args`.
fn count(common: &Path, args: &[&str]) -> Result<usize, String> {
    let out = run(git(common).args(["rev-list", "--count"]).args(args), QUICK)?;
    out.trim()
        .parse()
        .map_err(|_| "git counted no commits".to_string())
}

/// Answers to [`landed`], by branch commit and default branch commit: both
/// name fixed content, so an answer never goes stale.
static LANDED: LazyLock<Mutex<HashMap<(String, String), bool>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether `head`'s work is on `target` under other commit ids. Any failure is
/// "no", and is not remembered.
fn landed(common: &Path, head: &str, target: &str) -> bool {
    let key = (head.to_string(), target.to_string());
    let lock = || LANDED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(&known) = lock().get(&key) {
        return known;
    }
    let Ok(answer) = by_patch(common, head, target) else {
        return false;
    };
    lock().insert(key, answer);
    answer
}

/// [`landed`], asked of git.
///
// ponytail: patches are compared as git compares them, ignoring whitespace, so
// a branch that landed with other indentation reads as merged. The branch is
// kept either way.
fn by_patch(common: &Path, head: &str, target: &str) -> Result<bool, String> {
    let twins = |out: String| !out.trim().is_empty() && out.lines().all(|l| l.starts_with("- "));
    // `git cherry` leaves merge commits out without saying so, and a merge can
    // carry work of its own: with one in the range only the whole counts.
    if count(common, &["--merges", head, "--not", target])? == 0
        && twins(run(git(common).args(["cherry", target, head]), QUICK)?)
    {
        return Ok(true);
    }
    // The whole branch as one commit, which is what a squash made of it. It is
    // written to a scratch object store: a look at a repository adds nothing
    // to it.
    let base = run(git(common).args(["merge-base", target, head]), QUICK)?;
    let base = base.trim();
    let scratch = tempfile::tempdir().map_err(|e| e.to_string())?;
    let aside = || {
        let mut cmd = git(common);
        cmd.env("GIT_OBJECT_DIRECTORY", scratch.path())
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", common.join("objects"));
        for who in ["AUTHOR", "COMMITTER"] {
            cmd.env(format!("GIT_{who}_NAME"), "cctop")
                .env(format!("GIT_{who}_EMAIL"), "cctop@localhost");
        }
        cmd
    };
    let tree = format!("{head}^{{tree}}");
    let squash = run(
        aside().args(["commit-tree", &tree, "-p", base, "-m", "squash"]),
        QUICK,
    )?;
    Ok(twins(run(
        aside().args(["cherry", target, squash.trim()]),
        QUICK,
    )?))
}

/// What `git status` found.
#[derive(Default)]
struct Status {
    changed: Vec<String>,
    /// Relative, a directory ending in `/`.
    ignored: Vec<String>,
}

/// Every option that could make git leave something out is spelled here,
/// rather than left to the configuration.
fn status(root: &Path) -> Result<Status, String> {
    let out = run(
        git(root).args([
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignored=matching",
            "--ignore-submodules=none",
        ]),
        QUICK,
    )?;
    let mut status = Status::default();
    for entry in out.split('\0').filter(|e| !e.is_empty()) {
        match entry.strip_prefix("!! ") {
            Some(path) => status.ignored.push(path.to_string()),
            None => status
                .changed
                .push(entry.get(3..).unwrap_or(entry).to_string()),
        }
    }
    Ok(status)
}

fn is_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

/// Whether the ignored directory `rel` is build output: cargo's `target`, or
/// anything whose tool marked it as a cache.
fn is_build(root: &Path, rel: &str) -> bool {
    const SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
    let dir = root.join(rel);
    rel.ends_with('/')
        && is_dir(&dir)
        && (dir.file_name().is_some_and(|n| n == "target")
            || std::fs::read(dir.join("CACHEDIR.TAG")).is_ok_and(|t| t.starts_with(SIGNATURE)))
}

/// Whether an ignored path can go with its worktree: anything a command makes
/// again. Everything else — an `.env`, a database, a note — is somebody's.
fn can_go(root: &Path, rel: &str) -> bool {
    let path = root.join(rel);
    let made = path
        .file_name()
        .is_some_and(|n| n == "node_modules" || n == "__pycache__" || n == "target");
    is_build(root, rel) || (made && (is_dir(&path) || path.is_symlink()))
}

/// What a clean `git status` can be hiding in `root`.
fn hidden(root: &Path, status: &Status) -> Result<Option<String>, String> {
    if let Some(odd) = status.ignored.iter().find(|rel| !can_go(root, rel)) {
        return Ok(Some(format!("{odd} is ignored by git and only here")));
    }
    // A file marked `skip-worktree` or `assume-unchanged` never shows as
    // changed. One that is not on disk is a sparse checkout's, and no work.
    let out = run(git(root).args(["ls-files", "-v", "-z"]), QUICK)?;
    Ok(out
        .split('\0')
        .filter_map(|e| e.split_once(' '))
        .filter(|(tag, _)| *tag == "S" || tag.chars().all(|c| c.is_ascii_lowercase()))
        .find(|(_, rel)| root.join(rel).symlink_metadata().is_ok())
        .map(|(_, rel)| format!("git was told to ignore changes to {rel}")))
}

/// What git operation was left half done, or is running now.
fn midway(record: &Path) -> Option<&'static str> {
    [
        ("rebase-merge", "a rebase is half done"),
        ("rebase-apply", "a rebase is half done"),
        ("MERGE_HEAD", "a merge is half done"),
        ("CHERRY_PICK_HEAD", "a cherry-pick is half done"),
        ("REVERT_HEAD", "a revert is half done"),
        ("BISECT_LOG", "a bisect is half done"),
        ("index.lock", "git is working in it"),
    ]
    .into_iter()
    .find(|(name, _)| record.join(name).exists())
    .map(|(_, what)| what)
}

/// Everything about one worktree but who is in it.
fn inspect(common: &Path, w: &Listed, main: bool, against: &Result<Against, String>) -> Row {
    let mut row = Row::new(&w.path);
    row.common = Some(common.to_path_buf());
    row.branch = w.branch.clone();
    if let Err(why) = judge(&mut row, common, w, main, against) {
        row.state = State::Unclear;
        row.why = format!("git could not say: {why}");
    }
    row
}

fn judge(
    row: &mut Row,
    common: &Path,
    w: &Listed,
    main: bool,
    against: &Result<Against, String>,
) -> Result<(), String> {
    let root = &w.path;
    let record = match main {
        true => common.to_path_buf(),
        false => pointer(root).ok_or("it has no link to git")?,
    };
    let status = status(root)?;
    row.touched = status
        .changed
        .iter()
        .take(100)
        .map(|rel| root.join(rel))
        .chain([record.join("logs/HEAD")])
        .filter_map(|p| mtime(&p))
        .max();
    row.changed = status.changed.len();
    row.build = status
        .ignored
        .iter()
        .filter(|rel| is_build(root, rel))
        .map(PathBuf::from)
        .collect();
    if row.changed > 0 {
        row.state = State::Uncommitted;
        row.why = format!("{} not committed", crate::util::plural(row.changed, "file"));
    }

    let against = against.as_ref().map_err(String::clone)?;
    let head = w.head.as_deref().ok_or("nothing is committed yet")?;
    let own = w.branch.as_ref().map(|b| format!("refs/heads/{b}"));
    let is_default = against
        .defaults
        .iter()
        .any(|(r, _)| Some(r) == own.as_ref());
    // A branch is not merged for being reachable from itself.
    let others: Vec<&str> = against
        .defaults
        .iter()
        .filter(|(r, _)| Some(r) != own.as_ref())
        .map(|(_, sha)| sha.as_str())
        .collect();
    let lacking = count(common, &[&[head, "--not"], &others[..]].concat())?;
    let unpushed = match against.has_remote {
        true => count(common, &[head, "--not", "--remotes"])?,
        false => 0,
    };
    let merged = (!others.is_empty() && lacking == 0)
        // The default branch itself has nowhere to be merged, only pushed.
        || (is_default && unpushed == 0)
        // Without a branch the commits go with the folder, so there only the
        // commits themselves will do.
        || (w.branch.is_some() && others.iter().any(|t| landed(common, head, t)));
    if !merged {
        row.unpushed = unpushed;
        row.unmerged = lacking;
    }

    if row.changed > 0 {
        return Ok(());
    }
    (row.state, row.why) = if let Some(what) = midway(&record) {
        (State::Uncommitted, what.to_string())
    } else if row.unpushed > 0 {
        let commits = crate::util::plural(row.unpushed, "commit");
        (State::Unpushed, format!("{commits} on no remote"))
    } else if !merged {
        let commits = crate::util::plural(row.unmerged, "commit");
        let why = format!("{commits} the default branch does not have");
        (State::Unmerged, why)
    } else if main {
        (State::Main, "nothing left in it".to_string())
    } else if let Some(what) = hidden(root, &status)? {
        (State::Uncommitted, what)
    } else if let Some(reason) = &w.locked {
        let why = match reason.as_str() {
            "" => "it is locked".to_string(),
            reason => format!("it is locked: {reason}"),
        };
        (State::Unclear, why)
    } else {
        let why = match w.branch {
            Some(_) => "clean, and its work is in the default branch",
            None => "clean, on a commit of the default branch",
        };
        (State::Safe, why.to_string())
    };
    Ok(())
}

fn mtime(path: &Path) -> Option<i64> {
    use std::os::unix::fs::MetadataExt;
    path.symlink_metadata().ok().map(|m| m.mtime())
}

/// The working directory of every process that shows one, with its name.
///
/// Not git's own: this module runs one in every worktree it looks at, and so
/// does any other cctop. [`occupied`], which decides, counts those too.
fn cwds() -> Result<Vec<(String, PathBuf)>, String> {
    let all = std::fs::read_dir("/proc").map_err(|e| format!("/proc: {e}"))?;
    Ok(all
        .flatten()
        .filter_map(|p| {
            let cwd = std::fs::read_link(p.path().join("cwd")).ok()?;
            let name = std::fs::read_to_string(p.path().join("comm")).ok()?;
            (name.trim() != "git").then(|| (name.trim().to_string(), cwd))
        })
        .collect())
}

/// What is at work in `root`, or why that cannot be told; `None` is nothing.
/// The `nested` worktrees inside it are not it.
///
/// Open files and the running program as well as working directories: a build
/// started from elsewhere holds its target directory by those alone.
fn occupied(root: &Path, nested: &[&Path], live: &[Worked]) -> Option<String> {
    let inside = |p: &Path| p.starts_with(root) && !nested.iter().any(|n| p.starts_with(n));
    let running = live.iter().filter(|w| w.running);
    if running
        .flat_map(Worked::seats)
        .any(|s| s.running && inside(&s.dir))
    {
        return Some("an agent is running in it".into());
    }
    let all = match std::fs::read_dir("/proc") {
        Ok(all) => all,
        Err(e) => return Some(format!("cctop cannot tell who is in it: {e}")),
    };
    for process in all.flatten() {
        let at = process.path();
        let name = process.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let files = std::fs::read_dir(at.join("fd"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path());
        if [at.join("cwd"), at.join("exe")]
            .into_iter()
            .chain(files)
            .filter_map(|link| std::fs::read_link(link).ok())
            .any(|p| inside(&p))
        {
            let comm = std::fs::read_to_string(at.join("comm")).unwrap_or_default();
            return Some(format!("{} (pid {pid}) is using it", comm.trim()));
        }
    }
    None
}

/// Whether another filesystem is mounted at or under `dir`: deleting through
/// one would delete from wherever it leads.
fn mounted(mountinfo: &str, dir: &Path) -> bool {
    crate::remote_fs::parse_mountinfo(mountinfo)
        .iter()
        .any(|m| m.point.starts_with(dir))
}

fn holds_a_mount(dir: &Path) -> bool {
    std::fs::read_to_string("/proc/self/mountinfo").map_or(true, |t| mounted(&t, dir))
}

/// Every worktree of the repositories in `sessions`, worst first. `only` keeps
/// to the repository that directory is in.
///
/// About a second for two dozen: call it off the thread that draws.
pub fn survey(sessions: &[Worked], only: Option<&Path>) -> Vec<Row> {
    // Before any git starts, so none of ours is in the answer.
    let cwds = cwds();
    let common_of = |dir: &Path| {
        let common = real(&locate(dir)?.0);
        common.join("HEAD").is_file().then_some(common)
    };
    let only = only.map(|dir| common_of(&real(dir)));

    // The folders sessions worked in: the repositories they are in, and the
    // links that lead nowhere.
    let mut commons: BTreeSet<PathBuf> = BTreeSet::new();
    let mut loose: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    let dirs: BTreeSet<&Path> = sessions.iter().map(|w| w.dir.as_path()).collect();
    commons.extend(only.clone().flatten());
    for dir in dirs {
        commons.extend(common_of(dir));
        if let Some(root) = dir.ancestors().find(|d| d.join(".git").exists())
            && is_linked(root)
        {
            loose.entry(root.to_path_buf()).or_default();
            // A folder git has forgotten can still name its repository.
            commons.extend(named_common(root));
        }
    }
    if let Some(only) = &only {
        commons.retain(|c| Some(c) == only.as_ref());
    }

    let look = || {
        let repos: Vec<_> = commons
            .into_par_iter()
            .filter_map(|c| {
                let all = listed(&c).ok()?;
                Some((against(&c), c, all))
            })
            .collect();
        let mut known: HashSet<PathBuf> = HashSet::new();
        let mut jobs = Vec::new();
        for (against, common, all) in &repos {
            for (i, w) in all.iter().enumerate() {
                let main = i == 0;
                // A bare repository has no checkout of its own, and a record
                // whose folder is gone has nothing to say.
                if w.bare || !w.path.is_dir() {
                    continue;
                }
                if main || linked(&w.path, common) {
                    known.insert(w.path.clone());
                    jobs.push((common, w, main, against));
                } else {
                    loose
                        .entry(w.path.clone())
                        .or_default()
                        .insert(common.clone());
                }
            }
            for (root, common) in beside(common, all) {
                loose.entry(root).or_default().insert(common);
            }
        }
        // Read first, so the rows below know about every one of them.
        loose.retain(|root, _| !known.contains(root));
        let mut rows: Vec<Row> = jobs
            .into_par_iter()
            .map(|(common, w, main, against)| inspect(common, w, main, against))
            .collect();
        rows.extend(loose.iter().filter_map(|(root, near)| {
            broken(
                root,
                near,
                &repos.iter().map(|r| (&*r.1, &*r.2)).collect::<Vec<_>>(),
            )
        }));
        rows
    };
    // A pool of its own, gone with the call: its threads take the priority of
    // the one that asked, and nothing else waits behind git.
    let mut rows = match rayon::ThreadPoolBuilder::new().num_threads(THREADS).build() {
        Ok(pool) => pool.install(look),
        Err(_) => return Vec::new(),
    };
    if let Some(only) = &only {
        rows.retain(|r| r.common == *only);
    }
    place(&mut rows, sessions, &cwds);
    rows.sort_by(|a, b| {
        (a.state, std::cmp::Reverse(a.touched), &a.path).cmp(&(
            b.state,
            std::cmp::Reverse(b.touched),
            &b.path,
        ))
    });
    rows
}

/// Whether `root` holds a linked worktree's `.git` file, as against a checkout
/// of its own or a submodule, whose link leads to `modules/` instead.
fn is_linked(root: &Path) -> bool {
    pointer(root)
        .and_then(|p| Some(p.parent()?.file_name()? == "worktrees"))
        .unwrap_or(false)
}

/// The repository `root`'s link names, if there is one there.
fn named_common(root: &Path) -> Option<PathBuf> {
    let record = pointer(root)?;
    let common = record.parent()?.parent()?;
    common.join("HEAD").is_file().then(|| real(common))
}

/// Linked worktrees sitting beside the ones the repository knows, or where
/// cctop and Claude Code put them.
///
// ponytail: one level, so a folder named after a branch with a slash is found
// only through a session that worked in it.
fn beside(common: &Path, all: &[Listed]) -> Vec<(PathBuf, PathBuf)> {
    let mut parents: BTreeSet<PathBuf> = all
        .iter()
        .skip(1)
        .filter_map(|w| w.path.parent().map(Path::to_path_buf))
        .collect();
    parents.insert(repo_dir(common).join(".claude/worktrees"));
    parents
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|e| real(&e.path()))
        .filter(|root| is_linked(root))
        .map(|root| (root, common.to_path_buf()))
        .collect()
}

/// The row for a folder whose link does not lead both ways, or `None` for one
/// that turns out to be a repository's nobody asked about.
///
/// `near` is where it was found: which repository it belongs to when the link
/// names one that has gone.
fn broken(root: &Path, near: &BTreeSet<PathBuf>, repos: &[(&Path, &[Listed])]) -> Option<Row> {
    let named = named_common(root);
    if let Some(c) = &named
        && linked(root, c)
    {
        return None;
    }
    let mut row = Row::new(root);
    row.state = State::Broken;
    row.touched = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| mtime(&e.path()))
        .max();
    let candidates: Vec<(&Path, Result<Repair, String>)> = repos
        .iter()
        .filter(|(c, _)| match &named {
            Some(named) => c == named,
            None => near.contains(*c) || root.starts_with(repo_dir(c)),
        })
        .map(|(c, all)| (*c, plan(root, c, all)))
        .collect();
    let mut able = candidates.iter().filter(|(_, p)| p.is_ok());
    match (able.next(), able.next()) {
        (Some((common, Ok(plan))), None) => {
            row.common = Some(common.to_path_buf());
            row.why = match plan {
                Repair::Relink => "its link to git broke; git still has its record".into(),
                Repair::Record { branch } => {
                    row.branch = Some(branch.clone());
                    format!("its link to git broke; its branch {branch} is still there")
                }
            };
            row.repair = Some(plan.clone());
        }
        (Some(_), Some(_)) => {
            row.why = "its link to git broke, and more than one repository could own it".into();
        }
        _ => {
            if let [(common, Err(why))] = &candidates[..] {
                row.common = Some(common.to_path_buf());
                row.why = format!("its link to git broke, and {why}");
            } else {
                row.why = "its link to git broke, and its repository is gone".into();
            }
        }
    }
    Some(row)
}

/// How `root` would be linked to `common` again, or what stops it.
fn plan(root: &Path, common: &Path, all: &[Listed]) -> Result<Repair, String> {
    let same = |a: &Path, b: &Path| real(a) == real(b);
    if all.iter().skip(1).filter(|w| w.path == root).count() == 1 {
        return Ok(Repair::Relink);
    }
    let link = pointer(root).ok_or("it does not say which record was its own")?;
    let id = link.file_name().ok_or("its link names no record")?;
    let record = common.join("worktrees").join(id);
    if record.join("HEAD").is_file() {
        let back = std::fs::read_to_string(record.join("gitdir")).unwrap_or_default();
        let back = Path::new(back.trim());
        // The record is this folder's unless another folder answers to it.
        let taken = back.parent().is_some_and(|other| {
            !same(other, root) && pointer(other).is_some_and(|p| same(&p, &record))
        });
        return match taken {
            true => Err("its record now belongs to another folder".into()),
            false => Ok(Repair::Relink),
        };
    }
    // The record is what knew the branch. What is left is the names it is
    // given: `add_worktree`'s folder is the branch, Claude Code's branch is
    // `worktree-` and the folder.
    let id = id.to_string_lossy();
    let mut names = vec![id.to_string(), format!("worktree-{id}")];
    if let Ok(rel) = root.strip_prefix(repo_dir(common).join(".claude/worktrees")) {
        names.push(rel.to_string_lossy().into_owned());
        names.push(format!("worktree-{}", rel.display()));
    }
    names.sort();
    names.dedup();
    names.retain(|n| {
        let head = format!("refs/heads/{n}");
        run(
            git(common).args(["show-ref", "--verify", "--quiet", &head]),
            QUICK,
        )
        .is_ok()
    });
    if let [name] = &names[..]
        && all.iter().any(|w| w.branch.as_ref() == Some(name))
    {
        return Err(format!("its branch {name} is checked out elsewhere"));
    }
    match &names[..] {
        [name] => Ok(Repair::Record {
            branch: name.clone(),
        }),
        [] => Err("no branch is left with its name".into()),
        many => Err(format!("its branch could be {}", many.join(" or "))),
    }
}

/// Say who is in each row and who worked there last.
fn place(rows: &mut [Row], sessions: &[Worked], cwds: &Result<Vec<(String, PathBuf)>, String>) {
    // The deepest one holding a path: a worktree under `.claude/worktrees` is
    // inside the main checkout too, and what happens in it is not there.
    let roots: Vec<PathBuf> = rows.iter().map(|r| r.path.clone()).collect();
    let holding = |p: &Path| {
        (0..roots.len())
            .filter(|&i| p.starts_with(&roots[i]))
            .max_by_key(|&i| roots[i].components().count())
    };
    // Being in the folder says more than having written there, so a session that
    // was comes first however long ago.
    let mut last: HashMap<usize, (bool, i64, &Worked)> = HashMap::new();
    let mut busy: HashMap<usize, String> = HashMap::new();
    for w in sessions {
        let mut ranks = Vec::new();
        for seat in w.seats() {
            let Some(i) = holding(&seat.dir) else {
                continue;
            };
            ranks.push((i, (true, seat.at, w)));
            if seat.running {
                busy.insert(i, "an agent is running in it".into());
            }
        }
        let wrote = w.writes.iter().filter_map(|p| holding(p));
        ranks.extend(wrote.map(|i| (i, (false, w.last, w))));
        for (i, rank) in ranks {
            let best = last.entry(i).or_insert(rank);
            if (rank.0, rank.1) > (best.0, best.1) {
                *best = rank;
            }
        }
    }
    for (name, cwd) in cwds.iter().flatten() {
        if let Some(i) = holding(cwd) {
            busy.entry(i)
                .or_insert_with(|| format!("{name} is open in it"));
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        if let Some((_, at, w)) = last.get(&i) {
            row.agent = Some(w.key.clone());
            row.agent_running = w.running;
            row.touched = row.touched.max(Some(*at));
        }
        if row.state == State::Broken {
            continue;
        }
        if let Some(who) = busy.remove(&i) {
            row.why = match row.state {
                State::Safe | State::Main => who,
                _ => format!("{who}; {}", row.why),
            };
            row.state = State::InUse;
        } else if let (State::Safe, Err(why)) = (row.state, cwds) {
            row.state = State::Unclear;
            row.why = format!("cctop cannot tell who is in it: {why}");
        }
    }
}

/// Bytes on disk under `root`, leaving out the worktrees in `skip`: what
/// removing it would give back.
///
// ponytail: a file with two names is counted twice; cargo's hard links make
// that a few percent of a target directory.
pub fn size(root: &Path, skip: &[PathBuf]) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let mut total = 0;
    let mut left = vec![root.to_path_buf()];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            // `DirEntry::metadata` does not follow a symlink.
            let Ok(meta) = entry.metadata() else { continue };
            total += meta.blocks() * 512;
            if meta.is_dir() && !skip.contains(&entry.path()) {
                left.push(entry.path());
            }
        }
    }
    total
}

/// The other worktrees registered inside `root`.
fn nested<'a>(root: &Path, all: &'a [Listed]) -> Vec<&'a Path> {
    all.iter()
        .map(|w| w.path.as_path())
        .filter(|p| *p != root && p.starts_with(root))
        .collect()
}

/// `root` as its repository lists it now.
fn find<'a>(root: &Path, common: &Path, all: &'a [Listed]) -> Result<(&'a Listed, bool), String> {
    let at = all
        .iter()
        .position(|w| w.path == root && !w.bare)
        .ok_or("git no longer lists it")?;
    if at > 0 && !linked(root, common) {
        return Err("its link to git is broken".into());
    }
    Ok((&all[at], at == 0))
}

/// Remove a worktree that has nothing left to lose, keeping its branch.
///
/// Everything is asked again here, whatever the caller's row said: an agent
/// can have started, or a file been written, since it was drawn.
pub fn remove(root: &Path, common: &Path, live: &[Worked]) -> Result<String, String> {
    let all = listed(common)?;
    let (w, main) = find(root, common, &all)?;
    let row = inspect(common, w, main, &against(common));
    if row.state != State::Safe {
        return Err(row.why);
    }
    if !nested(root, &all).is_empty() {
        return Err("another worktree is inside it".into());
    }
    if holds_a_mount(root) {
        return Err("another filesystem is mounted in it".into());
    }
    if let Some(who) = occupied(root, &[], live) {
        return Err(who);
    }
    run(git(common).args(["worktree", "remove"]).arg(root), SLOW)?;
    Ok(match row.branch {
        Some(branch) => format!("Removed {}; branch {branch} is kept", root.display()),
        None => format!("Removed {}", root.display()),
    })
}

/// Delete a worktree's build output and nothing else.
pub fn delete_build(root: &Path, common: &Path, live: &[Worked]) -> Result<String, String> {
    let all = listed(common)?;
    find(root, common, &all)?;
    let status = status(root)?;
    let dirs: Vec<PathBuf> = status
        .ignored
        .iter()
        .filter(|rel| is_build(root, rel))
        .map(|rel| root.join(rel).components().collect())
        .collect();
    if dirs.is_empty() {
        return Err("it has no build output".into());
    }
    let inner = nested(root, &all);
    for dir in &dirs {
        // The path is the folder itself: no symlink on the way leads it out.
        if std::fs::canonicalize(dir).ok().as_ref() != Some(dir) {
            return Err(format!("{} is not where it seems", dir.display()));
        }
        if holds_a_mount(dir) || inner.iter().any(|n| n.starts_with(dir)) {
            return Err(format!("{} holds more than build output", dir.display()));
        }
    }
    if let Some(who) = occupied(root, &inner, live) {
        return Err(who);
    }
    let mut freed = 0;
    for dir in &dirs {
        freed += size(dir, &[]);
        // Unlinks a symlink it meets rather than following it.
        std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(format!(
        "Deleted {} of build output",
        match freed {
            0 => "0B".to_string(),
            n => crate::util::compact_bytes(n),
        }
    ))
}

/// What says a file is the one it was: a write, a rename over it or a chmod
/// each change the inode or its change time, which nothing can set back.
type Print = BTreeMap<PathBuf, (u64, u64, i64, i64, u32)>;

fn fingerprint(root: &Path) -> Result<Print, String> {
    use std::os::unix::fs::MetadataExt;
    let mut all = Print::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(dir) = left.pop() {
        let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
        for entry in std::fs::read_dir(&dir).map_err(fail)? {
            let entry = entry.map_err(fail)?;
            let path = entry.path();
            if dir == root && entry.file_name() == ".git" {
                continue;
            }
            let m = entry.metadata().map_err(fail)?;
            // A directory's own times move with its entries, which are here.
            all.insert(
                path.clone(),
                match m.is_dir() {
                    true => (m.ino(), 0, 0, 0, m.mode()),
                    false => (m.ino(), m.size(), m.ctime(), m.ctime_nsec(), m.mode()),
                },
            );
            if m.is_dir() {
                left.push(path);
            }
        }
    }
    Ok(all)
}

/// Link a folder back to its repository, without touching a file in it.
pub fn repair(root: &Path, common: &Path) -> Result<String, String> {
    let all = listed(common)?;
    if linked(root, common) && all.iter().any(|w| w.path == root) {
        return Err("its link to git is not broken".into());
    }
    let plan = plan(root, common, &all)?;
    // `git worktree repair` looks at every record, not only the one it is
    // given, and points each folder back at this repository. In a copied
    // repository the records still name the original's folders, and it would
    // take them over; two records of one folder would fight over it.
    let mut seen = HashSet::new();
    if let Some(twice) = all.iter().find(|w| !seen.insert(&w.path)) {
        return Err(format!("git has two records of {}", twice.path.display()));
    }
    let listed = all.iter().skip(1).map(|w| w.path.as_path());
    if let Some(other) = listed
        .chain([root])
        .find(|p| named_common(p).is_some_and(|c| c != common))
    {
        let other = other.display();
        return Err(format!("{other} belongs to another copy of the repository"));
    }
    let before = fingerprint(root)?;
    let branch = match &plan {
        Repair::Relink => {
            relink(root, common)?;
            None
        }
        Repair::Record { branch } => {
            record(root, common, branch)?;
            Some(branch)
        }
    };
    let after = fingerprint(root)?;
    let differs = before
        .iter()
        .find(|(p, print)| after.get(*p) != Some(print))
        .or_else(|| after.iter().find(|(p, _)| !before.contains_key(*p)));
    if let Some((path, _)) = differs {
        return Err(format!(
            "linked again, but {} changed meanwhile: something else is writing there",
            path.display()
        ));
    }
    Ok(match branch {
        Some(branch) => format!("Linked {} again, on {branch}", root.display()),
        None => format!("Linked {} again", root.display()),
    })
}

/// git without the repository's hooks: one would run in the folder being
/// mended, and could change it. And with whole paths in the links, whatever
/// the configuration, because [`record`] moves one.
fn quiet_git(dir: &Path) -> std::process::Command {
    let mut cmd = git(dir);
    cmd.args(["-c", "core.hooksPath=/dev/null"])
        .args(["-c", "worktree.useRelativePaths=false"]);
    cmd
}

/// `git worktree repair`, judged by the link rather than by its exit code: it
/// fails for any record it could not mend, this one or not.
fn relink(root: &Path, common: &Path) -> Result<(), String> {
    let said = run(
        quiet_git(common).args(["worktree", "repair"]).arg(root),
        SLOW,
    );
    match (linked(root, common), said) {
        (true, _) => Ok(()),
        (false, Err(why)) => Err(why),
        (false, Ok(_)) => Err("git worktree repair left it broken".into()),
    }
}

/// Give `root` a new record on `branch`.
///
/// git only makes a record together with a folder, so it makes one elsewhere,
/// empty, and the link is moved over.
fn record(root: &Path, common: &Path, branch: &str) -> Result<(), String> {
    let old = std::fs::read(root.join(".git")).map_err(|e| e.to_string())?;
    let name = root.file_name().ok_or("it has no name")?;
    let scratch = tempfile::tempdir().map_err(|e| e.to_string())?;
    let stand_in = scratch.path().join(name);
    run(
        quiet_git(common)
            .args(["worktree", "add", "--quiet", "--no-checkout"])
            .arg(&stand_in)
            .arg(branch),
        SLOW,
    )?;
    let moved = std::fs::read(stand_in.join(".git"))
        .and_then(|link| crate::util::write_atomic(&root.join(".git"), &link, false))
        .map_err(|e| e.to_string())
        .and_then(|()| relink(root, common));
    if let Err(why) = moved {
        // As it was. The record is the one just made, and only it is dropped:
        // `git worktree prune` would take every other broken folder's too.
        let _ = crate::util::write_atomic(&root.join(".git"), &old, false);
        if let Some(made) = pointer(&stand_in)
            && made.parent() == Some(&common.join("worktrees"))
        {
            let _ = std::fs::remove_dir_all(made);
        }
        return Err(why);
    }
    // The new record has an empty index, by which every file is deleted. A
    // mixed reset fills it from the branch and writes no file.
    run(quiet_git(root).args(["reset", "--quiet"]), SLOW)
        .map(drop)
        .map_err(|e| format!("linked again, but git reset failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    /// git as the test types it, away from the config of whoever runs it: the
    /// global and system files are off for all of [`git`] under test.
    fn g(dir: &Path, args: &[&str]) -> String {
        run(
            git(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "protocol.file.allow=always"])
                .args(args),
            QUICK,
        )
        .unwrap_or_else(|e| panic!("{args:?}: {e}"))
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }

    fn commit(dir: &Path, file: &str, text: &str) {
        write(&dir.join(file), text);
        g(dir, &["add", "-f", file]);
        g(dir, &["commit", "-q", "-m", file]);
    }

    /// A repository on `main` with `a.txt` and a `.gitignore`, pushed to an
    /// `origin` beside it when asked for.
    struct Repo {
        tmp: tempfile::TempDir,
        root: PathBuf,
    }

    impl Repo {
        fn new(origin: bool) -> Repo {
            let tmp = tempfile::tempdir().expect("tempdir");
            let home = real(tmp.path());
            let root = home.join("repo");
            std::fs::create_dir(&root).expect("dir");
            g(&root, &["init", "-q", "-b", "main"]);
            write(&root.join(".gitignore"), "target\n.env\ncache/\n.claude/\n");
            commit(&root, "a.txt", "one\ntwo\nthree\n");
            commit(&root, ".gitignore", "target\n.env\ncache/\n.claude/\n");
            if origin {
                g(&home, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
                let origin = home.join("origin.git");
                g(
                    &root,
                    &["remote", "add", "origin", &origin.to_string_lossy()],
                );
                g(&root, &["push", "-q", "-u", "origin", "main"]);
            }
            Repo { tmp, root }
        }

        fn common(&self) -> PathBuf {
            self.root.join(".git")
        }

        fn wt(&self, name: &str) -> PathBuf {
            crate::worktree::add_worktree(&self.root, &self.root, name).expect("worktree")
        }

        fn rows(&self) -> Vec<Row> {
            survey(&[session("s", &self.root, false)], None)
        }

        fn row(&self, path: &Path) -> Row {
            let rows = self.rows();
            rows.iter()
                .find(|r| r.path == path)
                .unwrap_or_else(|| panic!("{} is not in {rows:#?}", path.display()))
                .clone()
        }

        fn remove(&self, path: &Path) -> Result<String, String> {
            remove(path, &self.common(), &[])
        }
    }

    fn session(key: &str, dir: &Path, running: bool) -> Worked {
        Worked {
            key: key.into(),
            dir: dir.to_path_buf(),
            writes: Vec::new(),
            running,
            last: 1,
            transcripts: Vec::new(),
        }
    }

    /// A process that is there until dropped.
    struct Sleeper(Child);

    impl Sleeper {
        fn new(cwd: &Path, stdin: Stdio) -> Sleeper {
            let mut cmd = Command::new("sleep");
            cmd.arg("60").current_dir(cwd).stdin(stdin);
            Sleeper(cmd.spawn().expect("sleep"))
        }
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn each_state_is_told_apart_and_listed_worst_first() {
        let repo = Repo::new(true);
        let safe = repo.wt("safe");
        let changed = repo.wt("changed");
        write(&changed.join("new.txt"), "x");
        write(&changed.join("a.txt"), "x");
        let local = repo.wt("local");
        commit(&local, "b.txt", "b");
        let pushed = repo.wt("pushed");
        commit(&pushed, "c.txt", "c");
        g(&pushed, &["push", "-q", "origin", "pushed"]);
        let busy = repo.wt("busy");
        let _shell = Sleeper::new(&busy, Stdio::null());
        let locked = repo.wt("locked");
        g(&repo.root, &["worktree", "lock", &locked.to_string_lossy()]);
        let lost = repo.wt("lost");
        std::fs::remove_dir_all(repo.common().join("worktrees/lost")).expect("record");

        let rows = repo.rows();
        let got: Vec<(&Path, State)> = rows.iter().map(|r| (&*r.path, r.state)).collect();
        assert_eq!(
            got,
            [
                (&*busy, State::InUse),
                (&*lost, State::Broken),
                (&*locked, State::Unclear),
                (&*changed, State::Uncommitted),
                (&*local, State::Unpushed),
                (&*pushed, State::Unmerged),
                (&*repo.root, State::Main),
                (&*safe, State::Safe),
            ],
            "{rows:#?}"
        );
        assert_eq!(rows[3].changed, 2);
        assert_eq!((rows[4].unpushed, rows[4].unmerged), (1, 1));
        assert_eq!((rows[5].unpushed, rows[5].unmerged), (0, 1));
        assert_eq!(rows[7].branch.as_deref(), Some("safe"));
        assert_eq!(rows[7].repo(), "repo");
    }

    /// No remote, and a default branch no convention names: the main
    /// checkout's branch is what work is merged into.
    #[test]
    fn a_repository_without_a_remote_or_a_known_default_branch_works() {
        let repo = Repo::new(false);
        g(&repo.root, &["branch", "-m", "main", "trunk"]);
        let safe = repo.wt("safe");
        let work = repo.wt("work");
        commit(&work, "b.txt", "b");
        assert_eq!(repo.row(&safe).state, State::Safe);
        let row = repo.row(&work);
        assert_eq!((row.state, row.unpushed), (State::Unmerged, 0), "{row:?}");
        assert_eq!(repo.row(&repo.root).state, State::Main);

        g(&repo.root, &["checkout", "-q", "--detach"]);
        let row = repo.row(&safe);
        assert_eq!(row.state, State::Unmerged, "no default branch: {row:?}");
    }

    /// The default branch checked out in a worktree is not "merged" for being
    /// reachable from itself.
    #[test]
    fn a_default_branch_ahead_of_its_remote_is_not_pushed() {
        let repo = Repo::new(true);
        g(&repo.root, &["checkout", "-q", "-b", "other"]);
        let main = repo.wt("main");
        assert_eq!(repo.row(&main).state, State::Safe);
        commit(&main, "b.txt", "b");
        assert_eq!(repo.row(&main).state, State::Unpushed);
    }

    #[test]
    fn a_squash_or_a_rebase_onto_the_default_branch_is_merged() {
        let repo = Repo::new(true);
        let work = |name: &str| {
            let wt = repo.wt(name);
            commit(&wt, &format!("{name}-1"), "1\n");
            commit(&wt, &format!("{name}-2"), "2\n");
            wt
        };
        let (squashed, rebased, half) = (work("squashed"), work("rebased"), work("half"));
        let mixed = work("mixed");
        // Main moves on, so nothing below is a fast-forward.
        commit(&repo.root, "elsewhere", "x\n");
        // A branch that merged main into itself: `git cherry` skips the merge,
        // so only the squash can answer for it.
        g(&mixed, &["merge", "-q", "-m", "catch up", "main"]);
        for branch in ["squashed", "mixed"] {
            g(&repo.root, &["merge", "-q", "--squash", branch]);
            g(&repo.root, &["commit", "-q", "-m", branch]);
        }
        g(&repo.root, &["cherry-pick", "rebased~1", "rebased"]);
        g(&repo.root, &["cherry-pick", "half~1"]);
        // And the landed files are edited again, which must not unmerge them.
        commit(&repo.root, "squashed-1", "changed since\n");

        for wt in [&squashed, &rebased, &mixed] {
            let row = repo.row(wt);
            assert_eq!(row.state, State::Safe, "{row:?}");
            assert_eq!((row.unpushed, row.unmerged), (0, 0), "nothing is left");
        }
        let row = repo.row(&half);
        assert_eq!(row.state, State::Unpushed, "one of two landed: {row:?}");
        repo.remove(&half)
            .expect_err("half its work is nowhere else");
        assert!(half.exists());

        repo.remove(&squashed).expect("squashed");
        assert!(!squashed.exists());
        g(
            &repo.root,
            &["rev-parse", "--verify", "refs/heads/squashed"],
        );
    }

    /// A merge commit can hold work no single commit does, and `git cherry`
    /// does not mention it.
    #[test]
    fn work_done_in_a_merge_commit_is_not_lost_sight_of() {
        let repo = Repo::new(false);
        let wt = repo.wt("evil");
        commit(&wt, "b.txt", "b\n");
        commit(&repo.root, "c.txt", "c\n");
        g(&wt, &["merge", "-q", "--no-commit", "main"]);
        write(&wt.join("only-here.txt"), "x\n");
        g(&wt, &["add", "."]);
        g(&wt, &["commit", "-q", "-m", "merge"]);
        g(&repo.root, &["cherry-pick", "evil~1"]);
        assert_eq!(repo.row(&wt).state, State::Unmerged);
    }

    /// Looking for a squash writes a commit; not into the repository.
    #[test]
    fn asking_whether_work_landed_writes_nothing_to_the_repository() {
        let repo = Repo::new(false);
        let wt = repo.wt("work");
        commit(&wt, "b.txt", "b\n");
        let before = fingerprint(&repo.common().join("objects")).expect("objects");
        assert_eq!(repo.row(&wt).state, State::Unmerged);
        let after = fingerprint(&repo.common().join("objects")).expect("objects");
        assert_eq!(before, after);
    }

    /// Every reason to keep a folder, each on a worktree that is safe to
    /// remove until it happens.
    #[test]
    fn remove_refuses_whatever_would_be_lost() {
        type Harm = fn(&Repo, &Path);
        let harms: [(&str, Harm); 14] = [
            ("untracked", |_, wt| write(&wt.join("new"), "x")),
            ("modified", |_, wt| write(&wt.join("a.txt"), "x")),
            ("staged", |_, wt| {
                write(&wt.join("a.txt"), "x");
                g(wt, &["add", "a.txt"]);
            }),
            // Git is told not to mention untracked files, and must not be heard.
            ("quiet-config", |repo, wt| {
                g(&repo.root, &["config", "status.showUntrackedFiles", "no"]);
                write(&wt.join("new"), "x");
            }),
            ("committed", |_, wt| commit(wt, "b.txt", "b")),
            ("env", |_, wt| write(&wt.join(".env"), "KEY=1")),
            // An ignored directory nothing marks as a cache.
            ("ignored-dir", |_, wt| write(&wt.join("cache/data.db"), "x")),
            ("skip-worktree", |_, wt| {
                g(wt, &["update-index", "--skip-worktree", "a.txt"]);
                write(&wt.join("a.txt"), "x");
            }),
            ("assume-unchanged", |_, wt| {
                g(wt, &["update-index", "--assume-unchanged", "a.txt"]);
                write(&wt.join("a.txt"), "x");
            }),
            ("bisect", |_, wt| drop(g(wt, &["bisect", "start"]))),
            ("locked", |_, wt| {
                g(wt, &["worktree", "lock", &wt.to_string_lossy()]);
            }),
            // Commits no branch holds go with the folder, squashed or not.
            ("detached", |repo, wt| {
                g(wt, &["checkout", "-q", "--detach"]);
                commit(wt, "b.txt", "b\n");
                commit(&repo.root, "z.txt", "z\n");
                let head = g(wt, &["rev-parse", "HEAD"]);
                g(&repo.root, &["cherry-pick", head.trim()]);
            }),
            // Under build output, where git's own check does not look.
            ("worktree-inside", |repo, wt| {
                let inner = wt.join("target/inner").to_string_lossy().into_owned();
                g(
                    &repo.root,
                    &["worktree", "add", "-q", "-b", "inner", &inner],
                );
            }),
            // Any error is a no.
            ("git-error", |repo, _| {
                let index = repo.common().join("worktrees/git-error/index");
                std::fs::write(index, "not an index").expect("write");
            }),
        ];
        for (name, harm) in harms {
            let repo = Repo::new(false);
            let wt = repo.wt(name);
            assert_eq!(repo.row(&wt).state, State::Safe, "{name}, before");
            harm(&repo, &wt);
            let before = fingerprint(&wt).expect("files");
            let refused = repo.remove(&wt);
            assert!(refused.is_err(), "{name}: {refused:?}");
            assert_eq!(fingerprint(&wt).expect("files"), before, "{name}");
            if name == "quiet-config" {
                assert_eq!(repo.row(&wt).changed, 1, "seen all the same");
            }
            if name != "worktree-inside" {
                assert_ne!(repo.row(&wt).state, State::Safe, "{name}, after");
            }
        }
    }

    #[test]
    fn remove_refuses_the_main_checkout_and_anything_in_use() {
        let repo = Repo::new(false);
        let wt = repo.wt("wt");
        repo.remove(&repo.root).expect_err("the main checkout");
        let gone = remove(&wt, &repo.common(), &[session("s", &wt.join("sub"), true)]);
        assert!(gone.expect_err("an agent").contains("agent is running"));

        std::fs::create_dir(wt.join("target")).expect("dir");
        let shell = Sleeper::new(&wt.join("target"), Stdio::null());
        let who = repo.remove(&wt).expect_err("a process works in it");
        assert!(who.contains("sleep"), "{who}");
        drop(shell);

        // Working elsewhere, with a file of it open.
        let file = std::fs::File::create(wt.join("target/log")).expect("file");
        let reader = Sleeper::new(repo.tmp.path(), file.into());
        repo.remove(&wt)
            .expect_err("a process has a file of it open");
        assert!(wt.exists());
        drop(reader);

        repo.remove(&wt)
            .expect("nobody is left, and target is no loss");
        assert!(!wt.exists());
    }

    /// What is deleted with a worktree is a link, never what it leads to.
    #[test]
    fn remove_does_not_follow_a_link_out() {
        let repo = Repo::new(false);
        let wt = repo.wt("wt");
        let outside = repo.tmp.path().join("shared-target");
        write(&outside.join("keep"), "x");
        std::os::unix::fs::symlink(&outside, wt.join("target")).expect("symlink");
        repo.remove(&wt).expect("a link to a target is no loss");
        assert!(outside.join("keep").exists());
    }

    /// Uncommitted, untracked and ignored: what a repair must not touch, and
    /// must leave git able to see.
    fn mess(wt: &Path) {
        write(&wt.join("a.txt"), "edited\n");
        write(&wt.join("notes/new.txt"), "untracked\n");
        write(&wt.join(".env"), "KEY=1\n");
        std::fs::remove_file(wt.join(".gitignore")).expect("delete one");
    }

    /// A hook that would write into the folder, if one ran.
    fn meddling_hook(repo: &Path) {
        use std::os::unix::fs::PermissionsExt;
        for name in ["post-checkout", "post-index-change"] {
            let hook = repo.join(".git/hooks").join(name);
            write(&hook, "#!/bin/sh\necho x > a.txt\n");
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("mode");
        }
    }

    fn repaired_untouched(root: &Path, wt: &Path) -> Row {
        let s = [session("s", root, false)];
        let row = |rows: Vec<Row>| rows.into_iter().find(|r| r.path == wt).expect("listed");
        let broken = row(survey(&s, None));
        assert_eq!(broken.state, State::Broken, "{broken:?}");
        let common = broken.common.clone().expect("its repository");
        remove(wt, &common, &[]).expect_err("a broken link is never removed");
        let (files, text) = (fingerprint(wt).expect("files"), contents(wt));
        repair(wt, &common).expect("repaired");
        assert_eq!(fingerprint(wt).expect("files"), files);
        assert_eq!(contents(wt), text);
        let after = row(survey(&s, None));
        assert_eq!(after.state, State::Uncommitted, "{after:?}");
        // With no `.gitignore` left, the `.env` is one more new file.
        assert_eq!(after.changed, 4, "one edit, two new, one deleted");
        broken
    }

    fn contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let files = fingerprint(dir).expect("files");
        let files = files.into_keys().filter(|p| p.is_file());
        files
            .map(|p| (p.clone(), std::fs::read(p).expect("read")))
            .collect()
    }

    #[test]
    fn a_moved_repository_is_linked_to_its_worktrees_again() {
        let repo = Repo::new(false);
        mess(&repo.wt("work"));
        repo.wt("other");
        let moved = real(repo.tmp.path()).join("moved");
        std::fs::rename(&repo.root, &moved).expect("move");
        meddling_hook(&moved);
        let wt = moved.join(".claude/worktrees/work");
        let broken = repaired_untouched(&moved, &wt);
        assert_eq!(broken.repair, Some(Repair::Relink));
        assert_eq!(g(&wt, &["branch", "--show-current"]).trim(), "work");
    }

    #[test]
    fn a_pruned_worktree_gets_a_record_on_its_branch() {
        // By the folder's name, and by the name Claude Code gives the branch.
        for (folder, branch) in [("work", "work"), ("agent", "worktree-agent")] {
            let repo = Repo::new(false);
            let wt = repo.root.join(".claude/worktrees").join(folder);
            let at = wt.to_string_lossy().into_owned();
            g(&repo.root, &["worktree", "add", "-q", "-b", branch, &at]);
            mess(&wt);
            std::fs::remove_dir_all(repo.common().join("worktrees")).expect("prune");
            meddling_hook(&repo.root);
            let broken = repaired_untouched(&repo.root, &wt);
            let record = Repair::Record {
                branch: branch.into(),
            };
            assert_eq!(broken.repair, Some(record));
            assert_eq!(g(&wt, &["branch", "--show-current"]).trim(), branch);
            let known = listed(&repo.common()).expect("list");
            assert_eq!(known.len(), 2, "the stand-in left no record: {known:?}");
        }
    }

    /// Found by the session that worked there, with nothing beside it.
    #[test]
    fn a_broken_folder_is_found_by_its_session() {
        let repo = Repo::new(false);
        let away = real(repo.tmp.path()).join("away/work");
        let at = away.to_string_lossy().into_owned();
        g(&repo.root, &["worktree", "add", "-q", "-b", "work", &at]);
        std::fs::remove_dir_all(repo.common().join("worktrees")).expect("prune");
        let rows = survey(&[session("s", &away, false)], None);
        let row = rows.iter().find(|r| r.path == away).expect("found");
        assert_eq!(row.state, State::Broken);
        assert_eq!(row.agent.as_deref(), Some("s"));
        assert!(row.repair.is_some(), "{row:?}");
    }

    #[test]
    fn a_link_with_no_sure_owner_is_shown_and_not_repaired() {
        let repo = Repo::new(false);
        let wt = repo.wt("work");
        std::fs::remove_dir_all(repo.common().join("worktrees")).expect("prune");
        g(&repo.root, &["branch", "worktree-work"]);
        let row = repo.row(&wt);
        assert!(row.why.contains("work or worktree-work"), "{row:?}");
        assert_eq!(row.repair, None);
        repair(&wt, &repo.common()).expect_err("either branch would be a guess");
        g(&repo.root, &["branch", "-D", "worktree-work"]);
        g(&repo.root, &["checkout", "-q", "work"]);
        assert_eq!(repo.row(&wt).repair, None, "its branch is in use");
    }

    /// `git worktree repair` in a copy of a repository would point the
    /// original's worktrees at the copy.
    #[test]
    fn repair_in_a_copied_repository_leaves_the_original_alone() {
        let repo = Repo::new(false);
        let wt = repo.wt("work");
        let lost = repo.wt("lost");
        let copy = real(repo.tmp.path()).join("copy");
        let copied = Command::new("cp")
            .arg("-a")
            .args([&repo.root, &copy])
            .status();
        assert!(copied.expect("cp").success());
        std::fs::remove_dir_all(copy.join(".git/worktrees/lost")).expect("prune");
        let lost_copy = copy.join(".claude/worktrees/lost");
        write(
            &lost_copy.join(".git"),
            &format!("gitdir: {}/.git/worktrees/lost\n", copy.display()),
        );
        let link = std::fs::read(wt.join(".git")).expect("link");
        repair(&lost_copy, &copy.join(".git")).expect_err("records of the original's folders");
        assert_eq!(std::fs::read(wt.join(".git")).expect("link"), link);
        assert_eq!(repo.row(&wt).state, State::Safe);
        assert_eq!(repo.row(&lost).state, State::Safe);
    }

    #[test]
    fn delete_build_takes_build_output_and_nothing_else() {
        let repo = Repo::new(false);
        let wt = repo.wt("wt");
        let outside = repo.tmp.path().join("outside");
        write(&outside.join("keep"), "x");
        let tag = "Signature: 8a477f597d28d172789f06886806bc55\n";
        write(&wt.join("target/debug/bin"), "x");
        std::os::unix::fs::symlink(&outside, wt.join("target/out")).expect("symlink");
        write(&wt.join("cache/CACHEDIR.TAG"), tag);
        // None of these is ignored build output: a tracked file in a target, a
        // link by that name, a tagged directory git would show, a secret.
        commit(&wt, "sub/target/tracked", "x");
        std::fs::create_dir(wt.join("linked")).expect("dir");
        std::os::unix::fs::symlink(&outside, wt.join("linked/target")).expect("symlink");
        write(&wt.join("mine/CACHEDIR.TAG"), tag);
        write(&wt.join(".env"), "x");
        write(&wt.join("a.txt"), "edited");

        let builder = Sleeper::new(&wt, Stdio::null());
        delete_build(&wt, &repo.common(), &[]).expect_err("a process uses it");
        assert!(wt.join("target/debug/bin").exists());
        drop(builder);

        delete_build(&wt, &repo.common(), &[]).expect("deleted");
        assert!(!wt.join("target").exists());
        assert!(!wt.join("cache").exists());
        for kept in [
            "sub/target/tracked",
            "linked/target/keep",
            "mine",
            ".env",
            "a.txt",
        ] {
            assert!(wt.join(kept).exists(), "{kept}");
        }
        assert!(outside.join("keep").exists());
        delete_build(&wt, &repo.common(), &[]).expect_err("nothing left to delete");
    }

    /// The main checkout holds the others; an agent in one of those is not in
    /// the way of the main one's own build.
    #[test]
    fn a_nested_worktree_is_not_the_checkout_around_it() {
        let repo = Repo::new(false);
        let wt = repo.wt("wt");
        write(&repo.root.join("target/bin"), "x");
        let _agent = Sleeper::new(&wt, Stdio::null());
        assert_eq!(repo.row(&repo.root).state, State::Main);
        assert_eq!(repo.row(&wt).state, State::InUse);
        delete_build(&repo.root, &repo.common(), &[]).expect("not in use");
        assert!(wt.join("a.txt").exists());
        let skip = [wt.clone()];
        assert!(size(&repo.root, &skip) < size(&repo.root, &[]));
    }

    #[test]
    fn a_mount_below_a_directory_is_seen() {
        let info = "36 25 0:32 / /w/target/far rw - fuse.sshfs host: rw\n";
        assert!(mounted(info, Path::new("/w/target")));
        assert!(!mounted(info, Path::new("/w/tar")));
    }

    /// The agent is the last session to work *in* the folder, or failing one,
    /// the last to write there; and it left work only once it has stopped.
    #[test]
    fn the_agent_is_the_session_that_worked_there_last() {
        let repo = Repo::new(true);
        let (a, b) = (repo.wt("a"), repo.wt("b"));
        write(&a.join("new"), "x");
        write(&b.join("new"), "x");
        let mut lead = session("lead", &repo.root, true);
        lead.writes = vec![a.join("new"), b.join("new")];
        lead.last = 30;
        let mut old = session("old", &a, false);
        old.last = 10;
        let mut new = session("new", &a.join("src"), false);
        new.last = 20;
        let rows = survey(&[lead, old, new], None);
        let of = |p: &Path| rows.iter().find(|r| r.path == p).expect("listed");
        assert_eq!(of(&a).agent.as_deref(), Some("new"));
        assert!(of(&a).left_behind());
        assert_eq!(of(&b).agent.as_deref(), Some("lead"));
        assert!(!of(&b).left_behind(), "it is still at work");
        assert_eq!(of(&repo.root).state, State::InUse);
    }

    /// A subagent sent to a worktree from the main checkout: the folder has no
    /// process between two commands, and only the transcript says who is there.
    #[test]
    fn a_subagent_in_a_worktree_is_found_by_its_transcript() {
        let repo = Repo::new(false);
        let (cwd, moved, other) = (repo.wt("cwd"), repo.wt("moved"), repo.wt("moved-too"));
        let mut lead = session("lead", &repo.root, true);
        let mut add = |name: &str, line: String, running| {
            let file = repo.tmp.path().join(name);
            write(&file, &line);
            lead.transcripts.push((file, running));
        };
        add(
            "a.jsonl",
            format!(r#"{{"cwd":"{}/src"}}"#, cwd.display()),
            true,
        );
        let command = format!(r#"{{"command":"cd {} && ls"}}"#, moved.display());
        add("b.jsonl", command, false);
        let lead = [lead];
        let rows = survey(&lead, None);
        let of = |p: &Path| rows.iter().find(|r| r.path == p).expect("listed");
        assert_eq!(of(&cwd).state, State::InUse);
        assert_eq!(of(&cwd).agent.as_deref(), Some("lead"));
        assert_eq!(of(&moved).state, State::Safe, "that one has finished");
        assert_eq!(of(&moved).agent.as_deref(), Some("lead"));
        assert_eq!(of(&other).agent, None, "a longer name is another folder");
        remove(&cwd, &repo.common(), &lead).expect_err("its agent is between two commands");
        assert!(cwd.exists());
        remove(&moved, &repo.common(), &lead).expect("nobody is in it");
    }

    #[test]
    fn a_submodule_is_listed_where_it_is_checked_out() {
        let (outer, inner) = (Repo::new(false), Repo::new(false));
        let from = inner.root.to_string_lossy().into_owned();
        g(&outer.root, &["submodule", "add", "-q", &from, "sub"]);
        let sub = outer.root.join("sub");
        let rows = survey(&[session("s", &sub, false)], None);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((&rows[0].path, rows[0].state), (&sub, State::Main));
    }

    #[test]
    fn a_survey_of_one_repository_leaves_the_others_out() {
        let (one, two) = (Repo::new(false), Repo::new(false));
        let s = [
            session("1", &one.root, false),
            session("2", &two.root, false),
        ];
        assert_eq!(survey(&s, None).len(), 2);
        let rows = survey(&s, Some(&two.root));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, two.root);
        assert!(survey(&s, Some(one.tmp.path())).is_empty(), "no repository");
    }
}
