//! `cctop archive`: finished subagents' transcripts, and conversations that
//! Claude Code is about to delete, compressed.
//!
//! Subagents are most of what Claude Code leaves on disk, and nothing needs
//! them once they are done: their conversation resumes without them. So they
//! go into cctop's own archive and cctop reads them from there
//! ([`cctop_discovery::archive`], which also says where things are). They come
//! back byte for byte but for their images, which become lossy WebP unless
//! `--keep-images` was given ([`images`]). A
//! conversation Claude Code has since deleted leaves its subagents behind in
//! the archive; those are packed together, harder, and still count and are
//! still found.
//!
//! # Conversations
//!
//! Claude Code deletes a conversation `cleanupPeriodDays` after its last write,
//! with everything in its directory. With `--conversations` one that is a week
//! from that is copied here first and the original left where it is ([`keep`]):
//! `claude --resume` works for as long as it would have, and what the archive
//! has is found once Claude Code has deleted its own. A copy is about a sixth
//! of the size and is a second one for a week, so moving the original instead
//! saves next to nothing; `--move` does it, for whoever keeps conversations for
//! years. A conversation's archive stays when it is restored, and only
//! `cctop archive delete` removes it: Claude Code deletes a restored one again
//! in time.
//!
//! # Every day
//!
//! With `auto_archive` on, a running cctop starts `cctop archive --daily` once a
//! day: [`auto`].
//!
//! # Why every step is there
//!
//! The archive becomes the only copy, so an original is deleted last, after
//! everything that could make that wrong has been ruled out:
//!
//! 1. The original is opened without following links, and what it is recorded.
//! 2. It is compressed into a temporary, and that is fsynced.
//! 3. The temporary is decompressed again and compared with the original.
//! 4. It is renamed into place and the directories fsynced, so a power cut
//!    after the delete cannot take the archive too.
//! 5. A kernel write lease is taken on the original, which is refused while
//!    any process on this machine has it open.
//! 6. The processes are looked at again: a session resumed since step 1 is a
//!    session running now.
//! 7. The lease is still whole and the path still names the same unchanged
//!    file. Then it is deleted.
//!
//! A failure anywhere leaves the original where it was and takes the new
//! archive away; a crash leaves the original, or both, and the next run
//! finishes. What is left open is a file replaced between the last check and
//! the delete, and a Claude Code in a container this cannot see into.

use crate::session::{self, Session};
use crate::util::{plural, tildify};
use cctop_discovery::archive::{self as found, Index, Member};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::NamedTempFile;

/// For the tests of what resumes a session.
#[cfg(any(test, feature = "test-support"))]
pub use cctop_discovery::archive::{add_test_home, single};

pub mod auto;
mod images;

/// Why a row whose conversation is gone cannot be resumed.
pub const LEFTOVER: &str =
    "Nothing to resume — the conversation is gone, and these are its archived subagents";

pub const HELP: &str = "\
cctop archive — compress the transcripts of finished subagents, and keep
conversations that Claude Code would delete

USAGE:
  cctop archive [--yes] [--conversations [--move]] [--older-than 30d]
                [--keep-images]
  cctop archive restore [ID | --all]
  cctop archive delete ID [--yes]

Without --yes nothing is written: it says what would be archived, what would
be saved, and what else is taking space under ~/.claude.

A Claude Code subagent's transcript qualifies a day after its last write once
its session is closed, or after three days if the session is still running and
the subagent is done. It moves to ~/.local/share/cctop/archive, about a sixth
of the size, and is deleted from ~/.claude only once the archive has been read
back and matches. cctop goes on counting, searching and showing it, and puts it
back when you resume its session from cctop.

Claude Code deletes a conversation 30 days after its last write, or after
cleanupPeriodDays in its settings. --conversations copies one into the archive
in the last 7 of those days, subagents and all, and leaves the original for
Claude Code to delete: `claude --resume` works until then, and afterwards cctop
still counts, searches and shows it, and puts it back when you resume it there.
Run it at least once a week, or give --older-than to copy them sooner. Or switch
on auto_archive in cctop's settings, which copies them, and archives finished
subagents, once a day while a cctop dashboard or `cctop serve` is running.

Images in a transcript are turned into WebP, which loses some of their quality
for good: restoring brings back everything else exactly, and the WebP.
--keep-images keeps them as they are, and takes more space.

When Claude Code deletes a conversation, its archived subagents stay. Once they
are older than cleanupPeriodDays they are packed together into one .tar.zst.
Nothing deletes a pack but `cctop archive delete`.

OPTIONS:
  --yes             Do it.
  --conversations   Also copy the conversations Claude Code deletes within 7
                    days.
  --move            With --conversations: move them instead, 14 days after
                    their last write, once nothing has them open. Saves space
                    if cleanupPeriodDays is long. `claude --resume` does not
                    find a moved one until it is restored, and
                    `claude --continue` may start a new conversation.
  --older-than AGE  Use this age instead of all of those: 30d, 2w. At least 1d.
  --keep-images     Keep images exactly as they are.
  --daily           What auto_archive runs: like --yes --conversations, but only
                    once a day, at low priority, and not when the disk is
                    nearly full. Takes no other option but --keep-images.

COMMANDS:
  restore           With no ID, list what is archived. ID is a session's id, a
                    unique prefix of one, or a subagent's id. Never overwrites
                    a file: one that differs is written beside it, as
                    NAME.jsonl.archived. A conversation's archive stays, so it
                    is safe when Claude Code deletes it again.
  delete            Delete a session's archives, for good.

Without cctop: zstd -d FILE.zst, or tar --zstd -xf FILE.tar.zst.
";

const README: &str = "\
These are transcripts of Claude Code's conversations and their subagents, put
here by `cctop archive`. They are or will be the ONLY copies: do not delete this
directory to free space. Their images were made smaller, as WebP, unless it was run with
--keep-images; the rest is exactly as it was.

  cctop archive restore            lists them
  cctop archive restore ID         puts a session's back
  cctop archive delete ID          deletes a session's for good

Each file is at the path it came from. Without cctop, `zstd -d FILE.zst`
recovers one transcript, and `tar --zstd -xf FILE.tar.zst` a conversation's.
";

/// A size, `compact_bytes` being blank for none.
fn compact_bytes(bytes: u64) -> String {
    match bytes {
        0 => "0B".into(),
        bytes => crate::util::compact_bytes(bytes),
    }
}

const DAY_MS: i64 = 86_400_000;

/// Linux's own number for it, which the libc crate leaves out for x86_64.
const F_SETSIG: libc::c_int = 10;

/// zstd's level for one transcript: 83% saved at 40 MB/s. 19 saves 0.4 points
/// more at 1 MB/s.
const LEVEL: i32 = 9;

/// And for a pack, which is written once and kept for good.
const PACK_LEVEL: i32 = 19;

/// Files archived between two looks at the processes. A look costs tens of
/// milliseconds, and each file waits for one with its lease held.
const BATCH: usize = 64;

/// What Claude Code keeps a transcript for when its settings do not say.
const DEFAULT_CLEANUP_DAYS: i64 = 30;

/// How long before Claude Code deletes a conversation it is copied. A week, so
/// that running this once a week misses none.
const KEEP_WITHIN_MS: i64 = 7 * DAY_MS;

/// How long after its last write a conversation is moved, if they are to be.
const MOVE_AFTER_MS: i64 = 14 * DAY_MS;

/// Where the filesystem keeps its promises about rename, fsync and leases.
/// ext4, xfs, btrfs, f2fs, zfs.
const FILESYSTEMS: [i64; 5] = [0xEF53, 0x5846_5342, 0x9123_683E, 0xF2F5_2010, 0x2FC1_2FC1];

/// What to do with conversations themselves.
#[derive(Clone, Copy, PartialEq)]
enum Conversations {
    Leave,
    Copy,
    Move,
}

/// How old is old enough, and as of when.
#[derive(Clone, Copy)]
struct Rules {
    now_ms: i64,
    older_than_ms: Option<i64>,
    conversations: Conversations,
    closed_ms: i64,
    running_ms: i64,
    keep_images: bool,
    /// How much of the disk to leave free: a transcript that could go below
    /// that waits. Nothing, for somebody who is there to see it fill up.
    reserve: u64,
    /// Tests run wherever the temporary directory is.
    any_filesystem: bool,
}

impl Rules {
    fn new(older_than_ms: Option<i64>) -> Rules {
        Rules {
            now_ms: crate::util::now_ms(),
            older_than_ms,
            conversations: Conversations::Leave,
            closed_ms: older_than_ms.unwrap_or(DAY_MS),
            running_ms: older_than_ms.unwrap_or(3 * DAY_MS),
            keep_images: false,
            reserve: 0,
            any_filesystem: false,
        }
    }
}

// ---------------------------------------------------------------------------
// What is running
// ---------------------------------------------------------------------------

/// The sessions an archive must assume somebody is in.
#[derive(Default, Clone)]
struct Busy {
    ids: HashSet<String>,
    /// Project directories with a Claude Code process whose session is not
    /// known for sure: any of the sessions there could be it.
    projects: HashSet<String>,
    /// One whose directory is not known either.
    anywhere: bool,
}

impl Busy {
    /// Whether the session `id` in `project` is running, or why it is not
    /// known.
    fn running(&self, project: &str, id: &str) -> Result<bool, &'static str> {
        if self.ids.contains(id) {
            return Ok(true);
        }
        if self.anywhere || self.projects.contains(project) {
            return Err("beside a Claude Code cctop cannot match to a session");
        }
        Ok(false)
    }
}

/// Look at every process and at what Claude Code says about its own.
fn look(collector: &mut crate::proc::Collector) -> Busy {
    collector.set_hook_claims(crate::hook::load_claims());
    let mut sessions = session::claude::list_sessions();
    // A process in the directory of a deleted conversation is not in that one.
    sessions.retain(|s| !s.only_archived());
    collector.collect(&sessions);
    let mut busy = Busy::default();
    let mut unsure = |cwd: &str| match cwd.is_empty() {
        true => busy.anywhere = true,
        false => {
            busy.projects
                .insert(crate::convert::project_slug(Path::new(cwd)));
        }
    };
    for a in collector.attributions() {
        let Some(id) = a.key.strip_prefix("claude:") else {
            continue;
        };
        if let Some(orphan) = collector.orphans().get(&a.key) {
            unsure(&orphan.cwd);
            continue;
        }
        // Matched by directory alone, it may be in another session there.
        if a.rule.starts_with("no id on the command line") {
            unsure(&a.matched);
        }
        busy.ids.insert(id.to_string());
        busy.ids.insert(a.matched.clone());
    }
    for root in crate::config::claude_projects_roots() {
        if let Some(config) = root.parent() {
            busy.ids.extend(elsewhere(&config.join("sessions")));
        }
    }
    busy
}

/// The sessions a Claude Code in another pid namespace, or on another machine
/// that shares this home, has said it is in since this one booted. No process
/// scan here can see it.
fn elsewhere(registry: &Path) -> Vec<String> {
    let machine = std::fs::read_to_string("/etc/machine-id").unwrap_or_default();
    let namespace = std::fs::read_link("/proc/self/ns/pid").unwrap_or_default();
    let here = format!("linux:{}:{}", machine.trim(), namespace.display());
    let boot_ms = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("btime ")?.parse().ok())
        })
        .unwrap_or(0i64)
        * 1000;
    crate::config::list_dir(registry)
        .iter()
        .filter(|name| name.ends_with(".json"))
        .filter_map(|name| {
            let text = std::fs::read(registry.join(name)).ok()?;
            let entry: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let domain = entry.get("pidDomain")?.as_str()?;
            let updated = entry.get("updatedAt")?.as_i64()?;
            (domain != here && updated >= boot_ms)
                .then(|| Some(entry.get("sessionId")?.as_str()?.to_string()))?
        })
        .collect()
}

// ---------------------------------------------------------------------------
// What qualifies
// ---------------------------------------------------------------------------

/// Enough about a file to know it for the same one, unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

impl Identity {
    fn of(meta: &std::fs::Metadata) -> Identity {
        Identity {
            dev: meta.dev(),
            ino: meta.ino(),
            size: meta.size(),
            mtime: (meta.mtime(), meta.mtime_nsec()),
            ctime: (meta.ctime(), meta.ctime_nsec()),
        }
    }

    /// When it was last touched at all. The ctime too, which nothing can set
    /// back: it is what keeps a transcript just restored, with the mtime it
    /// always had, from being archived again on the next run.
    fn touched_ms(&self) -> i64 {
        self.mtime.0.max(self.ctime.0) * 1000
    }
}

/// A conversation's or a subagent's transcript, by its resolved path.
#[derive(Debug, Clone)]
struct Transcript {
    path: PathBuf,
    /// The projects root it is under.
    root: PathBuf,
    project: String,
    id: String,
    main: PathBuf,
    identity: Identity,
    /// Whether its session was running when this was decided on.
    running: bool,
    /// Whether the original is to stay.
    copy: bool,
}

impl Transcript {
    fn is_conversation(&self) -> bool {
        self.path == self.main
    }

    fn written_ms(&self) -> i64 {
        self.identity.mtime.0 * 1000
    }
}

/// This user's projects roots. Another user's transcripts are only ever read.
fn own_roots() -> Vec<PathBuf> {
    let mut roots = crate::config::claude_projects_roots();
    roots.retain(|root| crate::config::owner_of(root).is_none());
    roots
}

/// Every transcript that is a file of its own under `roots`, a session's
/// subagents together and then its conversation. Last, so that a run which stops
/// half-way has only done what it does without `--conversations`.
fn transcripts(roots: &[PathBuf]) -> Vec<Transcript> {
    // By path, since a project's directory can be a link to another's.
    let mut all = BTreeMap::new();
    for root in roots {
        for project in crate::config::list_dir(root) {
            let Ok(dir) = std::fs::canonicalize(root.join(&project)) else {
                continue;
            };
            let ids: BTreeSet<String> = crate::config::list_dir(&dir)
                .iter()
                .map(|name| name.strip_suffix(".jsonl").unwrap_or(name).to_string())
                .filter(|id| crate::config::is_full_uuid(id))
                .collect();
            for id in ids {
                let main = dir.join(format!("{id}.jsonl"));
                for path in &session::transcript_files(&main) {
                    let Ok(meta) = std::fs::symlink_metadata(path) else {
                        continue; // Archived already.
                    };
                    all.insert(
                        path.clone(),
                        Transcript {
                            path: path.clone(),
                            root: root.clone(),
                            project: project.clone(),
                            id: id.clone(),
                            main: main.clone(),
                            identity: Identity::of(&meta),
                            running: false,
                            copy: false,
                        },
                    );
                }
            }
        }
    }
    all.into_values().collect()
}

// musl's `f_type` is unsigned and glibc's is not.
#[allow(clippy::unnecessary_cast)]
fn filesystem_ok(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stat = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the path is NUL-terminated and `stat` is only read once filled.
    unsafe {
        libc::statfs(path.as_ptr(), stat.as_mut_ptr()) == 0
            && FILESYSTEMS.contains(&(stat.assume_init().f_type as i64))
    }
}

/// Subagents a running session has had the result of, by session.
#[derive(Default)]
struct Finished(HashMap<PathBuf, HashSet<String>>);

impl Finished {
    fn has(&mut self, t: &Transcript) -> bool {
        let done = self.0.entry(t.main.clone()).or_insert_with(|| {
            session::claude::extract(&t.main)
                .subagents
                .into_iter()
                .filter(|sub| sub.status == session::SubagentStatus::Done)
                .map(|sub| sub.agent_id)
                .collect()
        });
        t.path
            .file_stem()
            .is_some_and(|stem| done.contains(&*stem.to_string_lossy()))
    }
}

/// What Claude Code keeps about its background jobs, by projects root. A
/// conversation one of them mentions may be wanted again with nobody in it.
#[derive(Default)]
struct Jobs(HashMap<PathBuf, String>);

impl Jobs {
    fn mention(&mut self, t: &Transcript) -> bool {
        let text = self.0.entry(t.root.clone()).or_insert_with(|| {
            let jobs = t.root.with_file_name("jobs");
            let files = crate::config::rglob(&jobs, "");
            let read = |f: &PathBuf| {
                let named = f.to_string_lossy().into_owned();
                named + &String::from_utf8_lossy(&std::fs::read(f).unwrap_or_default())
            };
            files.iter().map(read).collect()
        });
        text.contains(&t.id)
    }
}

/// When Claude Code deletes the conversation `t`.
fn deleted_at_ms(t: &Transcript) -> i64 {
    t.written_ms()
        .saturating_add(cleanup_days(&t.root).0.saturating_mul(DAY_MS))
}

/// Whether the conversation `t` is old enough to be copied. By its mtime alone:
/// that is what Claude Code goes by.
fn copy_due(t: &Transcript, rules: &Rules) -> bool {
    match rules.older_than_ms {
        Some(age) => rules.now_ms - t.written_ms() >= age,
        None => deleted_at_ms(t) - rules.now_ms <= KEEP_WITHIN_MS,
    }
}

/// Whether the archive already has the file at `path` as it is now. By the
/// mtime, which the archive keeps.
fn kept(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| found::modified(path) == Some(at))
}

/// Why `t`, whose original would stay, is not to be copied. None of the reasons
/// not to delete a file apply: a session that is running loses its transcript to
/// Claude Code's cleanup like any other.
fn not_copied(t: &Transcript) -> Option<&'static str> {
    if std::fs::canonicalize(&t.path).ok().as_ref() != Some(&t.path) {
        return Some("behind a symlink");
    }
    kept(&t.path).then_some("copied already")
}

/// Why `t` is not to be archived now, if there is a reason. `whole` if its
/// conversation is going too, which takes the small files along.
fn refusal(
    t: &mut Transcript,
    rules: &Rules,
    busy: &Busy,
    finished: &mut Finished,
    jobs: &mut Jobs,
    whole: bool,
) -> Option<&'static str> {
    let Ok(meta) = std::fs::symlink_metadata(&t.path) else {
        return Some("gone");
    };
    // The whole path, not only its last step: a linked `subagents/` leads to
    // somewhere the archive could not name once the link is gone.
    if !meta.is_file() || std::fs::canonicalize(&t.path).ok().as_ref() != Some(&t.path) {
        return Some("behind a symlink");
    }
    if meta.nlink() > 1 {
        return Some("hard-linked");
    }
    // SAFETY: geteuid cannot fail.
    if meta.uid() != unsafe { libc::geteuid() } {
        return Some("another user's");
    }
    // One block either way.
    if meta.len() <= 4096 && !whole {
        return Some("too small to be worth it");
    }
    let running = match busy.running(&t.project, &t.id) {
        Ok(running) => running,
        Err(why) => return Some(why),
    };
    t.running = running;
    if t.is_conversation() && (running || jobs.mention(t)) {
        return Some("a conversation in use");
    }
    let limit = match running {
        _ if t.is_conversation() => rules.older_than_ms.unwrap_or(MOVE_AFTER_MS),
        true => rules.running_ms,
        false => rules.closed_ms,
    };
    if rules.now_ms - Identity::of(&meta).touched_ms() < limit {
        return Some("too recent");
    }
    if !rules.any_filesystem && !filesystem_ok(&t.path) {
        return Some("on a filesystem cctop does not trust with the only copy");
    }
    if running && !finished.has(t) {
        return Some("not finished, in a session that is running");
    }
    None
}

// ---------------------------------------------------------------------------
// Files and directories that have to survive a power cut
// ---------------------------------------------------------------------------

/// `dir` and whatever of its parents is missing, owner-only, each one's entry
/// on disk before anything is put in it.
fn make_dirs(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let parent = dir.parent().ok_or(io::ErrorKind::NotFound)?;
    make_dirs(parent)?;
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    sync_dir(parent)
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

/// Whether `bytes` more fit on the archive's disk with the reserve untouched.
fn room(root: &Path, rules: &Rules, bytes: u64) -> bool {
    rules.reserve == 0
        || crate::migrate::receive::free_bytes(root)
            .is_some_and(|free| free >= rules.reserve.saturating_add(bytes))
}

const NO_ROOM: &str = "not enough free disk space";

fn parent(path: &Path) -> io::Result<&Path> {
    path.parent().ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// Remove `path`, and the directories in the archive that leaves empty.
fn remove(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)?;
    let root = found::root_for(path);
    for dir in path.ancestors().skip(1) {
        if dir == root || !dir.starts_with(&root) || std::fs::remove_dir(dir).is_err() {
            break;
        }
    }
    Ok(())
}

/// A temporary in the archive, named so the next run can clear it away if this
/// one is killed.
const TEMPORARY: &str = ".cctop-";

fn temporary(dir: &Path) -> io::Result<NamedTempFile> {
    tempfile::Builder::new()
        .prefix(TEMPORARY)
        .suffix(".tmp")
        .tempfile_in(dir)
}

/// Remove what a cctop that was killed was in the middle of writing below
/// `dir`. For whoever holds the lock that says nobody is writing there now.
fn clear_unfinished(dir: &Path) {
    for file in crate::config::rglob(dir, ".tmp") {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with(TEMPORARY) {
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// Everything that goes through is hashed and counted.
struct Hashing<T> {
    inner: T,
    hash: Sha256,
    len: u64,
}

impl<T> Hashing<T> {
    fn new(inner: T) -> Self {
        Hashing {
            inner,
            hash: Sha256::new(),
            len: 0,
        }
    }

    fn done(self) -> (String, u64) {
        (format!("{:x}", self.hash.finalize()), self.len)
    }
}

impl<T: Read> Read for Hashing<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hash.update(&buf[..n]);
        self.len += n as u64;
        Ok(n)
    }
}

/// What a reader holds, as its hash and length.
fn digest(from: impl Read) -> io::Result<(String, u64)> {
    let mut from = Hashing::new(from);
    io::copy(&mut from, &mut io::sink())?;
    Ok(from.done())
}

/// Whether the archive and the file at `path` both exist and disagree.
fn conflicts(path: &Path) -> io::Result<bool> {
    match found::open_archived(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        archived => Ok(!images::same(archived?, File::open(path)?, true)?),
    }
}

/// Serializes the moments the archive and the originals change places, so a
/// resume from another cctop cannot restore a file this one is deleting.
fn lock(root: &Path) -> Result<File, String> {
    let patience = Duration::from_millis(if cfg!(test) { 100 } else { 10_000 });
    crate::util::lock_within(&root.join(".lock"), patience)
        .map_err(|e| format!("another cctop is using the archive: {e}"))
}

/// Where the tests cut the power, or change something behind this one's back.
#[cfg(not(test))]
fn reached(_: &str) {}
#[cfg(test)]
use tests::reached;

// ---------------------------------------------------------------------------
// Archiving
// ---------------------------------------------------------------------------

/// A transcript compressed and read back, waiting to take the original's place.
struct Ready<'a> {
    t: &'a Transcript,
    source: File,
    temporary: NamedTempFile,
    place: PathBuf,
    /// Images that are WebP in it and were not in the original.
    images: usize,
}

/// Steps 1 to 3.
fn compress(t: &Transcript, keep_images: bool) -> io::Result<Ready<'_>> {
    let source = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&t.path)?;
    let meta = source.metadata()?;
    if Identity::of(&meta) != t.identity {
        return Err(io::Error::other("it changed"));
    }
    let place = found::single(&t.path).ok_or(io::ErrorKind::NotFound)?;
    let dir = parent(&place)?;
    make_dirs(dir)?;
    let mut temporary = temporary(dir)?;
    let changed = match keep_images {
        true => Vec::new(),
        false => smaller_images(&source)?,
    };
    write_zst(&source, meta.len(), &changed, temporary.as_file_mut())?;
    let file = temporary.as_file();
    file.set_permissions(std::fs::Permissions::from_mode(meta.mode() & 0o777))?;
    file.set_modified(meta.modified()?)?;
    file.sync_all()?;
    reached("written");
    verify(temporary.path(), &source)?;
    Ok(Ready {
        t,
        source,
        temporary,
        place,
        images: changed.iter().map(|line| line.images).sum(),
    })
}

/// A line that goes into the archive with smaller images than it had.
struct Changed {
    /// Where the line is in the original.
    at: u64,
    len: u64,
    new: String,
    images: usize,
}

/// Found before anything is written, because the archive's header says how long
/// it is. Only these lines are held in memory.
fn smaller_images(mut source: &File) -> io::Result<Vec<Changed>> {
    source.rewind()?;
    let mut source = io::BufReader::new(source);
    let (mut line, mut at, mut changed) = (Vec::new(), 0, Vec::new());
    loop {
        line.clear();
        let len = source.read_until(b'\n', &mut line)? as u64;
        if len == 0 {
            return Ok(changed);
        }
        if let Some((new, images)) = images::converted(&line) {
            changed.push(Changed {
                at,
                len,
                new,
                images,
            });
        }
        at += len;
    }
}

/// Compress `from`, which is `size` bytes long, into `to`, with the lines in
/// `changed` as they are to be.
fn write_zst(mut from: &File, size: u64, changed: &[Changed], to: &mut File) -> io::Result<()> {
    let mut encoder = zstd::Encoder::new(to, LEVEL)?;
    encoder.include_checksum(true)?;
    // Written into the header, which is where the size of an archived
    // transcript is read from; zstd fails the frame if it turns out wrong.
    let now = changed.iter().map(|line| line.new.len() as u64);
    let was = changed.iter().map(|line| line.len);
    encoder.set_pledged_src_size(Some(size + now.sum::<u64>() - was.sum::<u64>()))?;
    let mut at = 0;
    for line in changed {
        from.seek(SeekFrom::Start(at))?;
        io::copy(&mut from.take(line.at - at), &mut encoder)?;
        encoder.write_all(line.new.as_bytes())?;
        at = line.at + line.len;
    }
    from.seek(SeekFrom::Start(at))?;
    io::copy(&mut from, &mut encoder)?;
    encoder.finish()?;
    Ok(())
}

fn verify(archive: &Path, mut source: &File) -> io::Result<()> {
    source.rewind()?;
    match images::same(zstd::Decoder::new(File::open(archive)?)?, source, false)? {
        true => Ok(()),
        false => Err(io::Error::other("the archive did not read back the same")),
    }
}

/// A write lease: the kernel's word that nobody else has the file open, taken
/// back the moment somebody tries.
struct Lease<'a>(&'a File);

impl<'a> Lease<'a> {
    fn take(file: &'a File) -> io::Result<Lease<'a>> {
        // The default signal for a broken lease kills the process. SIGURG is
        // ignored unless asked for, and `whole` is how this one finds out.
        // SAFETY: both calls are on a descriptor `file` keeps open.
        let taken = unsafe {
            libc::fcntl(file.as_raw_fd(), F_SETSIG, libc::SIGURG) == 0
                && libc::fcntl(file.as_raw_fd(), libc::F_SETLEASE, libc::F_WRLCK) == 0
        };
        match taken {
            true => Ok(Lease(file)),
            false => Err(io::Error::last_os_error()),
        }
    }

    fn whole(&self) -> bool {
        // SAFETY: as above.
        unsafe { libc::fcntl(self.0.as_raw_fd(), libc::F_GETLEASE) == libc::F_WRLCK }
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { libc::fcntl(self.0.as_raw_fd(), libc::F_SETLEASE, libc::F_UNLCK) };
    }
}

/// What a run did.
#[derive(Debug, Default)]
struct Tally {
    files: usize,
    before: u64,
    after: u64,
    /// Images that are WebP now.
    images: usize,
    /// Conversations whose original stayed, and what they take in the archive
    /// with their subagents.
    copied: usize,
    copies: u64,
    /// Transcripts left where they were, by why.
    left: BTreeMap<String, usize>,
    /// Those of them that something went wrong with.
    failed: BTreeMap<String, usize>,
}

impl Tally {
    fn left(&mut self, why: impl ToString) {
        *self.left.entry(why.to_string()).or_default() += 1;
    }

    fn failed(&mut self, why: impl ToString) {
        *self.failed.entry(why.to_string()).or_default() += 1;
        self.left(why);
    }
}

/// Archive one session's `batch`.
fn archive(
    batch: &[Transcript],
    keep_images: bool,
    look: &mut dyn FnMut() -> Busy,
    tally: &mut Tally,
) {
    let ready: Vec<_> = batch.par_iter().map(|t| compress(t, keep_images)).collect();
    let mut compressed = Vec::new();
    for ready in ready {
        match ready {
            Ok(ready) => compressed.push(ready),
            Err(why) => tally.failed(why),
        }
    }
    let Some(first) = compressed.first() else {
        return;
    };
    let _lock = match lock(&found::root_for(&first.t.path)) {
        Ok(lock) => lock,
        Err(why) => return compressed.iter().for_each(|_| tally.failed(&why)),
    };

    let mut placed = Vec::new();
    for ready in compressed {
        match put_in_place(ready) {
            Ok(ready) => placed.push(ready),
            Err(why) => tally.failed(why),
        }
    }

    // Step 5. Whoever has it open is reading or writing it: next time.
    let mut held = Vec::new();
    for (t, source, place, images) in &placed {
        match Lease::take(source) {
            Ok(lease) => held.push((*t, lease, place, *images)),
            Err(_) => {
                undo(t, place);
                tally.left("open in another program");
            }
        }
    }
    reached("leased");
    if held.is_empty() {
        return;
    }
    // Step 6. Nothing from here on may read an original: this process's own
    // open would wait on its own lease. Listing the sessions does not, as long
    // as their files are what the first look already read.
    let busy = look();
    let mut dirs: BTreeMap<PathBuf, SystemTime> = BTreeMap::new();
    for (t, lease, place, images) in held {
        if let Some(dir) = t.path.parent()
            && let Ok(modified) = std::fs::metadata(dir).and_then(|m| m.modified())
        {
            dirs.entry(dir.to_path_buf()).or_insert(modified);
        }
        // Step 7, and nothing between it and the delete.
        let unchanged =
            || std::fs::symlink_metadata(&t.path).is_ok_and(|now| Identity::of(&now) == t.identity);
        let refused = match busy.running(&t.project, &t.id) {
            Err(why) => Some(why),
            Ok(running) if running != t.running => Some("resumed meanwhile"),
            // Every other reason not to is about a file that is not this one.
            Ok(_) => (!lease.whole() || !unchanged()).then_some("changed meanwhile"),
        };
        if let Some(why) = refused {
            undo(t, place);
            tally.left(why);
            continue;
        }
        if let Err(why) = std::fs::remove_file(&t.path) {
            undo(t, place);
            tally.failed(why);
            continue;
        }
        reached("deleted");
        tally.files += 1;
        tally.images += images;
        tally.before += t.identity.size;
        tally.after += std::fs::metadata(place).map_or(0, |m| m.len());
    }
    // The session's cached figures are stamped with these, and are still right.
    for (dir, modified) in dirs {
        let _ = File::open(dir).and_then(|dir| dir.set_modified(modified));
    }
}

/// Step 4, for a caller that holds the lock: what is in the archive now may not
/// be what was when the run was planned.
fn put_in_place(ready: Ready<'_>) -> Result<(&Transcript, File, PathBuf, usize), String> {
    let Ready {
        t,
        source,
        temporary,
        place,
        images,
    } = ready;
    match conflicts(&t.path) {
        Ok(false) => {}
        Ok(true) => return Err("in conflict with the archive".into()),
        Err(why) => return Err(why.to_string()),
    }
    if t.is_conversation() {
        keep_row(&t.path);
    }
    temporary.persist(&place).map_err(|e| e.error.to_string())?;
    reached("renamed");
    if let Err(why) = parent(&place).and_then(sync_dir) {
        undo(t, &place);
        return Err(why.to_string());
    }
    if !t.is_conversation() {
        keep_sidecar(&t.path);
    }
    Ok((t, source, place, images))
}

/// Archive one session's `batch` and leave the originals where they are, for
/// Claude Code to delete.
///
/// Steps 1 to 4 and no more: nothing here is ever the only copy, so who has the
/// file open does not matter. One that was written to after it was read has
/// another mtime than its archive, which the next run sees.
fn keep(batch: &[Transcript], keep_images: bool, tally: &mut Tally) {
    for t in batch {
        let put = compress(t, keep_images)
            .map_err(|e| e.to_string())
            .and_then(|ready| {
                let _lock = lock(&found::root_for(&t.path))?;
                put_in_place(ready)
            });
        match put {
            Ok((_, _, place, images)) => {
                tally.copied += usize::from(t.is_conversation());
                tally.images += images;
                tally.copies += std::fs::metadata(place).map_or(0, |m| m.len());
            }
            Err(why) => tally.failed(why),
        }
    }
}

/// Take a new archive away again, its original being where it always was. If it
/// is not — somebody deleted it meanwhile — the archive is the last copy, and
/// deleting that is not this function's to decide. Nor is a conversation's
/// ever: it is a good copy, and may have replaced one that Claude Code's cleanup
/// was the reason for.
fn undo(t: &Transcript, place: &Path) {
    if !t.is_conversation() && std::fs::symlink_metadata(&t.path).is_ok() {
        let _ = remove(place);
        if let Some(sidecar) = found::single(&t.path.with_extension("meta.json")) {
            let _ = remove(&sidecar);
        }
    }
}

/// Copy the small file that says what a subagent was asked and by which call.
/// The original stays: Claude Code still reads it. The copy is for after the
/// conversation is gone, and doing without one costs a label.
fn keep_sidecar(transcript: &Path) {
    let sidecar = transcript.with_extension("meta.json");
    let _ = (|| {
        let source = File::open(&sidecar)?;
        let meta = source.metadata()?;
        let place = found::single(&sidecar).ok_or(io::ErrorKind::NotFound)?;
        let mut temporary = temporary(parent(&place)?)?;
        write_zst(&source, meta.len(), &[], temporary.as_file_mut())?;
        temporary.as_file().set_modified(meta.modified()?)?;
        temporary.as_file().sync_all()?;
        temporary.persist(&place)?;
        io::Result::Ok(())
    })();
}

/// Write down what the row of the conversation at `main` takes from its end:
/// see [`found::Row`]. Doing without costs a title.
fn keep_row(main: &Path) {
    let summary = cctop_discovery::session::claude::summarize(main);
    if let (Some(place), Some(row)) = (found::row_of(main), summary) {
        let row = found::Row {
            title: row.title,
            last_active: row.last_active,
        };
        let text = serde_json::to_vec(&row).unwrap_or_default();
        let _ = crate::util::write_atomic(&place, &text, true);
    }
}

// ---------------------------------------------------------------------------
// Packing what a deleted conversation leaves
// ---------------------------------------------------------------------------

/// `cleanupPeriodDays`, and whether the settings say it.
fn cleanup_days(root: &Path) -> (i64, bool) {
    let said = root
        .parent()
        .and_then(|config| std::fs::read(config.join("settings.json")).ok())
        .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
        .and_then(|settings| settings.get("cleanupPeriodDays")?.as_i64());
    (said.unwrap_or(DEFAULT_CLEANUP_DAYS).max(1), said.is_some())
}

/// Every file of the session in `dir` that the archive holds: its transcripts,
/// after the sidecars they have. Sidecars first because a reader goes through
/// the transcripts and then asks for all the sidecars, and the front of a pack
/// is the part that is cheap to go back to.
fn archived_files(dir: &Path) -> Vec<PathBuf> {
    let transcripts = found::transcripts(dir);
    let mut files: Vec<PathBuf> = transcripts
        .iter()
        .map(|t| t.with_extension("meta.json"))
        .filter(|sidecar| found::archived(sidecar))
        .collect();
    files.extend(transcripts);
    files
}

/// Those of `files` that have an archive of their own, not only a place in a
/// pack.
fn singles(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter_map(|f| found::single(f))
        .filter(|single| single.is_file())
        .collect()
}

/// The sessions under `root` whose conversation is gone and whose archives are
/// due to be packed.
fn due(root: &Path, rules: &Rules, busy: &Busy) -> Vec<PathBuf> {
    // A projects folder with no conversation in it at all is one that is not
    // mounted, or was moved: that says nothing about what was deleted.
    let any = crate::config::list_dir(root).iter().any(|project| {
        crate::config::list_dir(&root.join(project))
            .iter()
            .any(|f| {
                f.strip_suffix(".jsonl")
                    .is_some_and(crate::config::is_full_uuid)
            })
    });
    if !any {
        return Vec::new();
    }
    let limit = cleanup_days(root).0 * DAY_MS;
    found::leftovers(root)
        .into_iter()
        .map(|main| main.with_extension(""))
        .filter(|dir| {
            let name = |p: Option<&Path>| {
                p.and_then(Path::file_name)
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            let files = archived_files(dir);
            let singles = singles(&files);
            !singles.is_empty()
                && busy.running(&name(dir.parent()), &name(Some(dir))) == Ok(false)
                // A transcript that is back where it was belongs to somebody.
                && !files.iter().any(|f| f.extension().is_some_and(|e| e == "jsonl") && f.exists())
                && singles.iter().all(|single| {
                    std::fs::metadata(single)
                        .is_ok_and(|m| rules.now_ms - Identity::of(&m).touched_ms() >= limit)
                })
        })
        .collect()
}

/// A tar member's header, whole: more than one block when the name is long.
fn header(name: &Path, size: u64, mode: u32, mtime_ns: u64) -> io::Result<Vec<u8>> {
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(mode);
    header.set_mtime(mtime_ns / 1_000_000_000);
    let mut tar = tar::Builder::new(Vec::new());
    tar.append_data(&mut header, name, io::empty())?;
    let mut bytes = tar.into_inner()?;
    bytes.truncate(bytes.len() - 1024); // The end of an archive, which this is not.
    Ok(bytes)
}

fn pad(to: &mut impl Write, size: u64) -> io::Result<()> {
    io::copy(&mut io::repeat(0).take(found::padded(size) - size), to).map(|_| ())
}

fn mtime_ns(modified: SystemTime) -> u64 {
    modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(0))
}

/// Pack every archived file of the session in `dir`, a pack it already has
/// included, and delete what the pack replaces. Returns the bytes it took
/// before and takes now.
fn pack(dir: &Path) -> Result<(u64, u64), String> {
    let err = |e: io::Error| e.to_string();
    let id = Path::new(dir.file_name().ok_or("no session")?);
    let place = found::pack_of(dir).ok_or("no session")?;
    let files = archived_files(dir);
    let singles = singles(&files);
    let state = |p: &PathBuf| std::fs::metadata(p).ok().map(|m| Identity::of(&m));
    let replaced: Vec<_> = singles.iter().map(state).collect();
    let mut before: u64 = replaced.iter().flatten().map(|i| i.size).sum();
    if let Ok(old) = std::fs::metadata(&place) {
        before += old.len();
        agrees(dir, &place).map_err(err)?;
    }

    let mut members = Vec::new();
    let mut end = 0;
    for file in &files {
        let relative = file.strip_prefix(dir).map_err(|e| e.to_string())?;
        let (sha256, size) = found::open_archived(file).and_then(digest).map_err(err)?;
        let mode = found::single(file)
            .and_then(|s| std::fs::metadata(s).ok())
            .map_or(0o600, |m| m.mode() & 0o777);
        let mtime_ns = found::modified(file).map_or(0, mtime_ns);
        let at = end
            + header(&id.join(relative), size, mode, mtime_ns)
                .map_err(err)?
                .len() as u64;
        end = at + found::padded(size);
        members.push(Member {
            path: relative.to_string_lossy().into_owned(),
            size,
            mtime_ns,
            mode,
            sha256,
            at,
        });
    }

    let folder = parent(&place).map_err(err)?;
    let mut temporary = temporary(folder).map_err(err)?;
    write_pack(dir, id, &members, end, temporary.as_file_mut()).map_err(err)?;
    temporary.as_file().sync_all().map_err(err)?;
    reached("pack written");
    verify_pack(temporary.path(), id, &members).map_err(err)?;
    reached("pack verified");

    let _lock = lock(&found::root_for(dir))?;
    if dir.with_extension("jsonl").exists() || singles.iter().map(state).ne(replaced) {
        return Err("it changed meanwhile".into());
    }
    let after = temporary.as_file().metadata().map_err(err)?.len();
    temporary.persist(&place).map_err(|e| err(e.error))?;
    sync_dir(folder).map_err(err)?;
    reached("packed");
    for single in &singles {
        let _ = remove(single);
        reached("half replaced");
    }
    Ok((before, after))
}

/// Fail unless every transcript archived again since `pack` was made still
/// starts with its packed copy: only then can the pack be let go of.
fn agrees(dir: &Path, pack: &Path) -> io::Result<()> {
    for member in &found::index(pack)?.members {
        let Some(single) = found::single(&dir.join(&member.path)).filter(|s| s.is_file()) else {
            continue;
        };
        let newer = zstd::Decoder::new(File::open(single)?)?;
        let older = found::open_member(pack, &member.path)?;
        if !images::same(older, newer, true)? {
            let why = format!("{} differs from its packed copy", member.path);
            return Err(io::Error::other(why));
        }
    }
    Ok(())
}

fn write_pack(
    dir: &Path,
    id: &Path,
    members: &[Member],
    end: u64,
    to: &mut File,
) -> io::Result<()> {
    use zstd::zstd_safe::CParameter;
    let index = serde_json::to_vec(members)?;
    let size = index.len() as u64;
    let head = header(Path::new(found::INDEX), size, 0o600, 0)?;
    let mut out = zstd::Encoder::new(to, PACK_LEVEL)?;
    out.include_checksum(true)?;
    out.set_parameter(CParameter::WindowLog(found::WINDOW_LOG))?;
    out.set_parameter(CParameter::EnableLongDistanceMatching(true))?;
    out.set_pledged_src_size(Some(head.len() as u64 + found::padded(size) + end + 1024))?;
    out.write_all(&head)?;
    out.write_all(&index)?;
    pad(&mut out, size)?;
    for m in members {
        out.write_all(&header(&id.join(&m.path), m.size, m.mode, m.mtime_ns)?)?;
        io::copy(&mut found::open_archived(&dir.join(&m.path))?, &mut out)?;
        pad(&mut out, m.size)?;
    }
    out.write_all(&[0; 1024])?;
    out.finish()?;
    Ok(())
}

/// Read a pack back the way `tar` would, not the way cctop does, and hold every
/// member against what it was made from — and its place against the index, which
/// is what cctop will read it by.
fn verify_pack(pack: &Path, id: &Path, members: &[Member]) -> io::Result<()> {
    let bad = || io::Error::other("the pack did not read back the same");
    let index: std::sync::Arc<Index> = found::index(pack)?;
    let mut tar = tar::Archive::new(zstd::Decoder::new(File::open(pack)?)?);
    let mut entries = tar.entries()?.skip(1);
    for m in members {
        let mut entry = entries.next().ok_or_else(bad)??;
        let right = entry.path()? == id.join(&m.path)
            && entry.raw_file_position() == index.base + m.at
            && digest(&mut entry)? == (m.sha256.clone(), m.size);
        if !right {
            return Err(bad());
        }
    }
    if entries.next().is_some() || index.members.len() != members.len() {
        return Err(bad());
    }
    drop(entries);
    // To the end, where the checksum of the whole is.
    io::copy(&mut tar.into_inner(), &mut io::sink())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Restoring
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct Restored {
    back: usize,
    /// Where the archived copy went, for each file that had a different one in
    /// its place.
    beside: Vec<PathBuf>,
    failed: Vec<String>,
}

/// Write what the archive has of `path` to `target`, which must not exist.
fn write_back(path: &Path, target: &Path, modified: Option<SystemTime>) -> io::Result<()> {
    let single = found::single(path).ok_or(io::ErrorKind::NotFound)?;
    let (expected, mode, hash) = match std::fs::metadata(&single) {
        // Its own checksum is checked as it is read.
        Ok(meta) => (found::content_size(&single)?, meta.mode() & 0o777, None),
        Err(_) => {
            let member = found::member(path).ok_or(io::ErrorKind::NotFound)?;
            (member.size, member.mode, Some(member.sha256))
        }
    };
    let dir = parent(target)?;
    make_dirs(dir)?;
    let mut temporary = temporary(dir)?;
    let mut from = Hashing::new(found::open_archived(path)?);
    io::copy(&mut from, temporary.as_file_mut())?;
    let (sha256, len) = from.done();
    if len != expected || hash.is_some_and(|hash| hash != sha256) {
        return Err(io::Error::other("the archive is damaged"));
    }
    let file = temporary.as_file();
    file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    if let Some(modified) = modified {
        file.set_modified(modified)?;
    }
    file.sync_all()?;
    reached("restoring");
    temporary.persist_noclobber(target).map_err(|e| e.error)?;
    sync_dir(dir)
}

/// Put `path` back. `Some` when another file is in its place, with where the
/// archived one went instead.
fn put_back(path: &Path, orphan: bool) -> io::Result<Option<PathBuf>> {
    if path.exists() {
        if images::same(found::open_archived(path)?, File::open(path)?, true)? {
            return Ok(None);
        }
        let mut name = path.as_os_str().to_owned();
        name.push(".archived");
        let beside = PathBuf::from(name);
        // A conversation's archive stays, so this may have been done before.
        if File::open(&beside)
            .and_then(|there| images::same(found::open_archived(path)?, there, false))
            .unwrap_or(false)
        {
            return Ok(Some(beside));
        }
        write_back(path, &beside, found::modified(path))?;
        return Ok(Some(beside));
    }
    // With its conversation gone, Claude Code's own cleanup is what would find
    // an old file here, and this is now the only copy.
    let modified = found::modified(path).filter(|_| !orphan);
    write_back(path, path, modified).map(|()| None)
}

/// Restore the session in `dir`, or only its subagent `agent`.
fn restore(dir: &Path, agent: Option<&str>) -> Restored {
    restore_with(dir, agent, agent.is_none())
}

/// The same, with its `conversation` or without.
fn restore_with(dir: &Path, agent: Option<&str>, conversation: bool) -> Restored {
    let mut done = Restored::default();
    let _lock = match lock(&found::root_for(dir)) {
        Ok(lock) => lock,
        Err(why) => {
            done.failed.push(why);
            return done;
        }
    };
    clear_unfinished(dir);
    let main = dir.with_extension("jsonl");
    let orphan = !main.exists();
    let pack = found::pack_of(dir).filter(|p| p.is_file());
    // A conversation's archive stays, subagents and all: Claude Code will
    // delete what is put back again in time.
    let stays = found::archived(&main);
    match pack.as_ref().map(|pack| agrees(dir, pack)) {
        // The conversation does without its subagents, below.
        Some(Err(why)) => done.failed.push(why.to_string()),
        _ => restore_subagents(
            dir,
            agent,
            orphan,
            pack.filter(|_| !stays),
            stays,
            &mut done,
        ),
    }
    // Last, so one that is there has what could be put back of its subagents.
    if conversation && stays {
        match put_back(&main, true) {
            Ok(beside) => {
                done.back += usize::from(orphan);
                done.beside.extend(beside);
            }
            Err(why) => done.failed.push(format!("the conversation: {why}")),
        }
    }
    done
}

fn restore_subagents(
    dir: &Path,
    agent: Option<&str>,
    orphan: bool,
    pack: Option<PathBuf>,
    stays: bool,
    done: &mut Restored,
) {
    for path in archived_files(dir) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let stem = name.split('.').next().unwrap_or_default();
        if agent.is_some_and(|agent| agent != stem) {
            continue;
        }
        let sidecar = !name.ends_with(".jsonl");
        // The sidecar was only ever copied, so one that is there is the one.
        let put = match sidecar && path.exists() {
            true => Ok(None),
            false => put_back(&path, orphan),
        };
        reached("restored");
        match put {
            Ok(beside) => {
                done.back += usize::from(!sidecar);
                done.beside.extend(beside);
                if let Some(single) = found::single(&path).filter(|s| s.is_file() && !stays)
                    && let Err(why) = remove(&single)
                {
                    done.failed.push(format!("{}: {why}", single.display()));
                }
            }
            Err(why) => done.failed.push(format!("{name}: {why}")),
        }
    }
    if agent.is_none()
        && done.failed.is_empty()
        && let Some(pack) = pack
        && let Err(why) = remove(&pack)
    {
        done.failed.push(format!("{}: {why}", pack.display()));
    }
}

/// Put a session back before it is resumed: its conversation, without which
/// there is nothing to resume, and its subagents, so the agent can go on with
/// one.
///
/// `Err` is why it must not be resumed. `Some` is what to tell the person, who
/// gets their session either way: it does not need its subagents to open.
pub fn restore_for_resume(session: &Session) -> Result<Option<String>, String> {
    let theirs = session.remote.is_some() || session.owner.is_some();
    let Some(main) = session.data_file.as_ref().filter(|_| !theirs) else {
        return Ok(None);
    };
    if session.provider != crate::pricing::Provider::Claude {
        return Ok(None);
    }
    let id = &session.session_id;
    // The copy says otherwise than the file, and which of them is the
    // conversation is not cctop's to pick. An unreadable one says nothing.
    if main.exists() && found::archived(main) && !kept(main) && conflicts(main).unwrap_or(false) {
        return Err(format!(
            "its archived copy holds something else than its transcript. `cctop archive restore \
             {id}` puts that beside it, and `cctop archive delete {id}` drops it"
        ));
    }
    let dir = main.with_extension("");
    if main.exists() && found::transcripts(&dir).is_empty() {
        return Ok(None);
    }
    let done = restore_with(&dir, None, !main.exists());
    if !main.exists() {
        let why = match done.failed.last() {
            Some(why) => why.as_str(),
            None => "its transcript is gone",
        };
        return Err(format!("it could not be restored from the archive: {why}"));
    }
    let n = done.failed.len() + done.beside.len();
    Ok((n > 0).then(|| {
        format!(
            "{} not restored — `cctop archive restore {id}` says why",
            plural(n, "archived subagent"),
        )
    }))
}

/// Delete whatever the archive holds of the session in `dir`.
pub fn forget(dir: &Path) -> io::Result<()> {
    let root = found::root_for(dir);
    if !root.is_dir() {
        return Ok(());
    }
    // A run may be putting this very session's originals away.
    let _lock = lock(&root).map_err(io::Error::other)?;
    let gone = |removed: io::Result<()>| match removed {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    };
    if let Some(pack) = found::pack_of(dir) {
        gone(remove(&pack))?;
    }
    for file in archived_files(dir) {
        if let Some(single) = found::single(&file) {
            gone(remove(&single))?;
        }
    }
    let main = dir.with_extension("jsonl");
    for file in [found::row_of(&main), found::single(&main)] {
        gone(file.map_or(Ok(()), |file| remove(&file)))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------

/// `cctop archive`.
pub fn run(argv: &[String]) -> i32 {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    if words.iter().any(|w| matches!(*w, "-h" | "--help")) {
        print!("{HELP}");
        return 0;
    }
    let root = found::root_for(&crate::config::HOME);
    let answer = match words[..] {
        ["restore"] => {
            list(&root);
            Ok(())
        }
        ["restore", "--all"] => restore_ids(&root, None),
        ["restore", id] if !id.starts_with('-') => restore_ids(&root, Some(id)),
        ["delete", id] | ["delete", id, "--yes"] | ["delete", "--yes", id]
            if !id.starts_with('-') =>
        {
            delete(&root, id, words.contains(&"--yes"))
        }
        ["--daily", ref rest @ ..] => auto::daily_rules(rest).and_then(|rules| {
            auto::give_way();
            let mut collector = crate::proc::Collector::new();
            auto::run(&own_roots(), &root, &rules, &mut || look(&mut collector)).map(|_| ())
        }),
        _ => options(&words).and_then(|(yes, rules)| {
            let roots = own_roots();
            let mut collector = crate::proc::Collector::new();
            let mut look = || look(&mut collector);
            match yes {
                false => dry_run(&roots, &root, &rules, &look()),
                true => archive_all(&roots, &root, &rules, &mut look),
            }
        }),
    };
    match answer {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("cctop archive: {why}");
            2
        }
    }
}

fn options(words: &[&str]) -> Result<(bool, Rules), String> {
    let (mut yes, mut keep_images, mut older_than) = (false, false, None);
    let (mut conversations, mut moved) = (false, false);
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "--yes" => yes = true,
            "--keep-images" => keep_images = true,
            "--conversations" => conversations = true,
            "--move" => moved = true,
            "--older-than" => {
                older_than = Some(age(words.next().copied().unwrap_or_default())?);
            }
            other => return Err(format!("unknown argument {other}; see --help")),
        }
    }
    let mut rules = Rules::new(older_than);
    rules.keep_images = keep_images;
    rules.conversations = match (conversations, moved) {
        (true, false) => Conversations::Copy,
        (true, true) => Conversations::Move,
        (false, true) => return Err("--move is for --conversations; see --help".into()),
        (false, false) => Conversations::Leave,
    };
    Ok((yes, rules))
}

/// `30d`, `2w`, or a bare number of days.
fn age(text: &str) -> Result<i64, String> {
    let (number, unit) = match text.strip_suffix('w') {
        Some(weeks) => (weeks, 7),
        None => (text.strip_suffix('d').unwrap_or(text), 1),
    };
    number
        .parse::<i64>()
        .ok()
        .and_then(|n| n.checked_mul(unit * DAY_MS))
        .filter(|ms| *ms >= DAY_MS)
        .ok_or_else(|| "--older-than takes an age of at least a day, like 30d or 2w".into())
}

/// One session's archives, for the listing and for finding one by its id.
#[derive(Default)]
struct Held {
    transcripts: BTreeSet<String>,
    conversation: bool,
    bytes: u64,
    packed: bool,
}

impl Held {
    fn count(&self) -> usize {
        self.transcripts.len() + usize::from(self.conversation)
    }
}

/// Everything in the archive, by the directory each session had. Read off the
/// archive itself, so it needs neither the conversation nor an environment
/// that still points at it.
fn held(root: &Path) -> BTreeMap<PathBuf, Held> {
    let mut all: BTreeMap<PathBuf, Held> = BTreeMap::new();
    for file in crate::config::rglob(root, found::ZST) {
        let Ok(relative) = file.strip_prefix(root) else {
            continue;
        };
        let original = Path::new("/").join(relative).to_string_lossy().into_owned();
        let bytes = std::fs::metadata(&file).map_or(0, |m| m.len());
        let dir = match original.strip_suffix(found::PACK) {
            Some(dir) => PathBuf::from(dir),
            None => match found::session_of(Path::new(original.trim_end_matches(found::ZST))) {
                Some(dir) => dir.to_path_buf(),
                None => continue,
            },
        };
        let entry = all.entry(dir.clone()).or_default();
        entry.bytes += bytes;
        entry.conversation |= found::single(&dir.with_extension("jsonl")).as_ref() == Some(&file);
        entry.packed |= original.ends_with(found::PACK);
        if entry.transcripts.is_empty() {
            entry.transcripts = found::transcripts(&dir)
                .iter()
                .filter_map(|t| Some(t.file_stem()?.to_string_lossy().into_owned()))
                .collect();
        }
    }
    all
}

fn list(root: &Path) {
    let all = held(root);
    if all.is_empty() {
        println!("Nothing is archived.");
    }
    for (dir, held) in &all {
        let gone = match (dir.with_extension("jsonl").exists(), held.conversation) {
            (true, false) => "",
            (true, true) => "  conversation copied",
            (false, true) => "  conversation archived",
            (false, false) => "  conversation gone",
        };
        println!(
            "{}  {:>4} {:>9}  {}{gone}",
            dir.file_name().unwrap_or_default().to_string_lossy(),
            held.count(),
            compact_bytes(held.bytes),
            tildify(&dir.parent().unwrap_or(dir).to_string_lossy()),
        );
    }
}

/// The session `id` names, and the one subagent of it if it names that.
fn named(root: &Path, id: &str) -> Result<(PathBuf, Held, Option<String>), String> {
    let mut all = held(root);
    let name = |dir: &PathBuf| {
        dir.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let mut agent = None;
    let mut hits: Vec<PathBuf> = all
        .keys()
        .filter(|d| name(d).starts_with(id))
        .cloned()
        .collect();
    if hits.is_empty() {
        let of = |held: &Held| {
            held.transcripts
                .iter()
                .find(|t| *t == id || t.strip_prefix("agent-") == Some(id))
                .cloned()
        };
        agent = all.values().find_map(of);
        hits = all
            .iter()
            .filter(|(_, h)| of(h).is_some())
            .map(|(d, _)| d.clone())
            .collect();
    }
    match hits.as_slice() {
        [one] => Ok((one.clone(), all.remove(one).unwrap_or_default(), agent)),
        [] => Err(format!(
            "nothing archived is called {id}; `cctop archive restore` lists it"
        )),
        many => Err(format!(
            "{} archived sessions match {id}; give more of the id",
            many.len()
        )),
    }
}

fn restore_ids(root: &Path, id: Option<&str>) -> Result<(), String> {
    let sessions: Vec<(PathBuf, Option<String>)> = match id {
        Some(id) => named(root, id).map(|(dir, _, agent)| vec![(dir, agent)])?,
        None => held(root).into_keys().map(|dir| (dir, None)).collect(),
    };
    let mut all = Restored::default();
    for (dir, agent) in sessions {
        let one = restore(&dir, agent.as_deref());
        all.back += one.back;
        all.beside.extend(one.beside);
        all.failed.extend(one.failed);
    }
    println!("Restored {}.", plural(all.back, "transcript"));
    for path in &all.beside {
        println!(
            "There was a different file already, so this is beside it: {}",
            path.display()
        );
    }
    match all.failed.is_empty() {
        true => Ok(()),
        false => Err(format!("still in the archive: {}", all.failed.join("; "))),
    }
}

fn delete(root: &Path, id: &str, yes: bool) -> Result<(), String> {
    let (dir, held, agent) = named(root, id)?;
    if let Some(agent) = agent {
        return Err(format!(
            "{agent} is one subagent of {}; only a whole session's archive can be deleted",
            dir.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    let what = format!(
        "{} of session {} ({})",
        plural(held.count(), "transcript"),
        dir.file_name().unwrap_or_default().to_string_lossy(),
        compact_bytes(held.bytes)
    );
    if !yes {
        // Subagents may still be there too, but nobody checked which.
        let only = match held.conversation && dir.with_extension("jsonl").exists() {
            true => "The conversation is still in ~/.claude; its subagents may not be",
            false => "They are the only copies",
        };
        println!("Would delete {what}. {only}. Add --yes to do it.");
        return Ok(());
    }
    forget(&dir).map_err(|e| e.to_string())?;
    println!("Deleted {what}.");
    Ok(())
}

/// What qualifies under `roots`, and why the rest does not.
fn plan(
    roots: &[PathBuf],
    rules: &Rules,
    busy: &Busy,
) -> (Vec<Transcript>, BTreeMap<&'static str, usize>) {
    let (mut finished, mut jobs) = (Finished::default(), Jobs::default());
    let mut left = BTreeMap::new();
    let mut ready = Vec::new();
    for session in transcripts(roots).chunk_by(|a, b| a.main == b.main) {
        let conversation = session.last().filter(|t| t.is_conversation());
        let conversation = conversation.filter(|_| rules.conversations != Conversations::Leave);
        let stays = conversation.map(|t| match rules.conversations {
            Conversations::Move => {
                refusal(&mut t.clone(), rules, busy, &mut finished, &mut jobs, true)
            }
            _ => Some("a conversation that is not due yet"),
        });
        let moved = stays == Some(None);
        // Also one that was to be moved and cannot be: Claude Code's cleanup
        // does not wait for it.
        let copied = !moved && conversation.is_some_and(|t| copy_due(t, rules));
        for mut t in session.iter().cloned() {
            let why = match t.is_conversation() {
                true if stays.is_none() => continue,
                true => stays.flatten(),
                false => refusal(&mut t, rules, busy, &mut finished, &mut jobs, moved),
            };
            // What cannot go with its conversation, or need not, is copied: it
            // is deleted with it.
            t.copy = why.is_some() && (moved || copied);
            match why.filter(|_| !t.copy).or(match t.copy {
                true => not_copied(&t),
                false => None,
            }) {
                None => ready.push(t),
                Some(why) => *left.entry(why).or_default() += 1,
            }
        }
    }
    (ready, left)
}

/// The conversations Claude Code deletes within a week that the archive does not
/// have as they are now, the next one first.
fn endangered(roots: &[PathBuf], rules: &Rules) -> Vec<Transcript> {
    let soon = Rules {
        older_than_ms: None,
        ..*rules
    };
    let mut all = transcripts(roots);
    all.retain(|t| t.is_conversation() && copy_due(t, &soon) && !kept(&t.path));
    all.sort_by_key(deleted_at_ms);
    all
}

/// Say which conversations will be gone in a week.
fn warn_endangered(roots: &[PathBuf], rules: &Rules) {
    const SHOWN: usize = 10;
    let all = endangered(roots, rules);
    if all.is_empty() {
        return;
    }
    println!(
        "\nClaude Code deletes {} within 7 days, and the archive does not have {}:",
        plural(all.len(), "conversation"),
        match all.len() {
            1 => "it",
            _ => "them",
        }
    );
    for t in all.iter().take(SHOWN) {
        let when = match (deleted_at_ms(t) - rules.now_ms) / DAY_MS {
            ..1 => "within a day".to_string(),
            days => format!("in {}", plural(days as usize, "day")),
        };
        println!("  {}  {when:>12}  {}", t.id, t.project);
    }
    if all.len() > SHOWN {
        println!("  and {} more", all.len() - SHOWN);
    }
    println!("`cctop archive --yes --conversations` copies them.");
}

fn print_left<T: std::fmt::Display>(left: &BTreeMap<T, usize>) {
    for (why, n) in left {
        println!("  {n:>6}  left alone: {why}");
    }
}

fn dry_run(roots: &[PathBuf], root: &Path, rules: &Rules, busy: &Busy) -> Result<(), String> {
    let (ready, left) = plan(roots, rules, busy);
    let sum = |of: &dyn Fn(&&Transcript) -> bool| {
        let sizes: Vec<u64> = ready.iter().filter(of).map(|t| t.identity.size).collect();
        (sizes.len(), sizes.iter().sum::<u64>())
    };
    let (n, bytes) = sum(&|t| !t.copy && !t.is_conversation());
    println!(
        "{} of finished subagents to archive, {}: about {} saved.",
        plural(n, "transcript"),
        compact_bytes(bytes),
        compact_bytes(bytes / 100 * 83),
    );
    let (n, bytes) = sum(&|t| !t.copy && t.is_conversation());
    if n > 0 {
        println!(
            "{} to move, {}: about {} saved.",
            plural(n, "conversation"),
            compact_bytes(bytes),
            compact_bytes(bytes / 100 * 83),
        );
    }
    let (n, _) = sum(&|t| t.copy && t.is_conversation());
    let (_, bytes) = sum(&|t| t.copy);
    if bytes > 0 {
        println!(
            "{} to copy, with subagents {}: about {} for the copies. The originals stay.",
            plural(n, "conversation"),
            compact_bytes(bytes),
            compact_bytes(bytes / 100 * 17),
        );
    }
    if !rules.keep_images {
        println!(
            "Their images become WebP, which loses some quality for good. --keep-images keeps\n\
             them exactly, and saves less."
        );
    }
    print_left(&left);
    warn_endangered(roots, rules);

    let both: Vec<PathBuf> = transcripts(roots)
        .into_iter()
        .map(|t| t.path)
        .filter(|path| !kept(path) && conflicts(path).unwrap_or(true))
        .collect();
    if !both.is_empty() {
        println!("\nThe archive holds something else than the file for these. Both are kept:");
        both.iter().for_each(|p| println!("  {}", p.display()));
    }

    let held = held(root);
    let (packs, singles): (Vec<_>, Vec<_>) = held.values().partition(|h| h.packed);
    let sum = |held: &[&Held]| {
        let n = held.iter().map(|h| h.count()).sum();
        let bytes = held.iter().map(|h| h.bytes).sum();
        (plural(n, "transcript"), compact_bytes(bytes))
    };
    if !held.is_empty() {
        let (n, bytes) = sum(&singles);
        println!("\nArchived already: {n}, taking {bytes}.");
        let (n, bytes) = sum(&packs);
        println!(
            "Packed, their conversation gone: {n} in {}, taking {bytes}.\n\
             Nothing deletes a pack but `cctop archive delete ID`.",
            plural(packs.len(), "pack")
        );
        let due: usize = roots.iter().map(|r| due(r, rules, busy).len()).sum();
        if due > 0 {
            println!("{} more to pack.", plural(due, "conversation"));
        }
    }
    for file in crate::config::rglob(root, found::PACK) {
        if let Err(why) = found::index(&file) {
            println!("Cannot be read: {} ({why})", file.display());
        }
    }

    for root in roots {
        let (days, said) = cleanup_days(root);
        let config = root.parent().unwrap_or(root);
        println!(
            "\n{}: Claude Code deletes conversations after {days} days ({}).",
            tildify(&config.to_string_lossy()),
            match said {
                true => "cleanupPeriodDays",
                false => "its default; cleanupPeriodDays is not set",
            }
        );
        for (bytes, dir) in largest(config) {
            println!(
                "  {:>9}  {}",
                compact_bytes(bytes),
                tildify(&dir.to_string_lossy())
            );
        }
    }
    let old = |files: Vec<PathBuf>| {
        let sizes: Vec<u64> = files
            .iter()
            .filter_map(|f| std::fs::metadata(f).ok())
            .filter(|m| rules.now_ms - Identity::of(m).mtime.0 * 1000 >= 30 * DAY_MS)
            .map(|m| m.len())
            .collect();
        (
            plural(sizes.len(), "conversation"),
            compact_bytes(sizes.iter().sum()),
        )
    };
    let (cli, cli_bytes) = old(cctop_discovery::session::claude::transcripts());
    let desktop = session::claude::list_mac_sessions();
    let (app, app_bytes) = old(desktop
        .into_iter()
        .filter_map(|s| s.found.data_file)
        .collect());
    println!("\nOver 30 days old: {cli} ({cli_bytes}), and in Claude Desktop {app} ({app_bytes}).");
    let flags = match rules.conversations {
        Conversations::Leave => "",
        Conversations::Copy => " --conversations",
        Conversations::Move => " --conversations --move",
    };
    let settings = crate::settings::Settings::load();
    println!(
        "\nEvery day by itself (auto_archive in the settings): {}.",
        match settings.auto_archive == Some(true) {
            true => "on",
            false => "off",
        }
    );
    auto::lines()
        .iter()
        .for_each(|(line, _)| println!("  {line}"));
    println!("\nNothing was changed. `cctop archive --yes{flags}` does it.");
    Ok(())
}

/// The five largest directories directly under `dir`.
fn largest(dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut sizes: Vec<(u64, PathBuf)> = crate::config::list_dir(dir)
        .iter()
        .map(|name| dir.join(name))
        .filter(|path| std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()))
        .map(|path| {
            let files = crate::config::rglob(&path, "");
            let size = |f: &PathBuf| std::fs::symlink_metadata(f).map_or(0, |m| m.len());
            (files.iter().map(size).sum(), path)
        })
        .collect();
    sizes.sort_by(|a, b| b.cmp(a));
    sizes.truncate(5);
    sizes
}

fn archive_all(
    roots: &[PathBuf],
    root: &Path,
    rules: &Rules,
    look: &mut dyn FnMut() -> Busy,
) -> Result<(), String> {
    // SAFETY: nice only changes this process's own priority.
    unsafe {
        libc::nice(10);
    }
    let (tally, packed) = run_all(roots, root, rules, look)?;
    println!(
        "Archived {}: {} is now {}.",
        plural(tally.files, "transcript"),
        compact_bytes(tally.before),
        compact_bytes(tally.after)
    );
    if tally.images > 0 {
        println!(
            "{} became WebP and lost some quality for good. Everything else is kept exactly.",
            plural(tally.images, "image")
        );
    }
    if tally.copied > 0 {
        println!(
            "Copied {}, taking {} with subagents. The originals stay until Claude Code\n\
             deletes them.",
            plural(tally.copied, "conversation"),
            compact_bytes(tally.copies)
        );
    }
    print_left(&tally.left);
    for (dir, outcome) in &packed {
        let id = dir.file_name().unwrap_or_default().to_string_lossy();
        match outcome {
            Ok((before, after)) => println!(
                "Packed {id}, whose conversation is gone: {} is now {}.",
                compact_bytes(*before),
                compact_bytes(*after)
            ),
            Err(why) => println!("Not packed: {id}: {why}"),
        }
    }
    warn_endangered(roots, rules);
    if crate::settings::Settings::load().auto_archive != Some(true) {
        println!("\nauto_archive in cctop's settings (,) does this once a day, never with --move.");
    }
    Ok(())
}

type Packed = Vec<(PathBuf, Result<(u64, u64), String>)>;

fn run_all(
    roots: &[PathBuf],
    root: &Path,
    rules: &Rules,
    look: &mut dyn FnMut() -> Busy,
) -> Result<(Tally, Packed), String> {
    let _run = run_lock(root)?.ok_or("another `cctop archive` is running")?;
    run_locked(roots, root, rules, look)
}

/// The lock that says a run is going on, or `None` if one is.
fn run_lock(root: &Path) -> Result<Option<File>, String> {
    let write = |e: io::Error| format!("{}: {e}", root.display());
    make_dirs(root).map_err(write)?;
    // The tests start programs, and one that is just starting holds what this
    // process had open.
    let patience = Duration::from_millis(if cfg!(test) { 100 } else { 0 });
    match crate::util::lock_within(&root.join(".run.lock"), patience) {
        Ok(lock) => Ok(Some(lock)),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(write(e)),
    }
}

/// A run, for whoever holds [`run_lock`].
fn run_locked(
    roots: &[PathBuf],
    root: &Path,
    rules: &Rules,
    look: &mut dyn FnMut() -> Busy,
) -> Result<(Tally, Packed), String> {
    if !rules.any_filesystem && !filesystem_ok(root) {
        return Err(format!(
            "{} is on a filesystem cctop does not trust with the only copy",
            root.display()
        ));
    }
    let readme = root.join("README");
    let first = !readme.exists();
    crate::util::write_atomic(&readme, README.as_bytes(), true)
        .map_err(|e| format!("{}: {e}", root.display()))?;
    if first {
        println!(
            "Archives go to {}. They are the only copies: keep that directory, and back it up\n\
             if you back up ~/.claude. A cctop older than this one does not read them: restart\n\
             any that is running.\n",
            tildify(&root.to_string_lossy())
        );
    }
    clear_unfinished(root);

    let busy = look();
    let (ready, left) = plan(roots, rules, &busy);
    let mut tally = Tally::default();
    for (why, n) in left {
        tally.left.insert(why.to_string(), n);
    }
    // A session at a time, so what one look at the processes answers for is
    // little and recent. First the conversations Claude Code deletes soonest: a
    // run can be stopped at any moment, and the rest can wait for the next.
    let mut sessions: Vec<_> = ready.chunk_by(|a, b| a.main == b.main).collect();
    sessions.sort_by_cached_key(|session| {
        let copied = session.iter().find(|t| t.copy);
        copied.map_or(i64::MAX, |t| match std::fs::metadata(&t.main) {
            Ok(main) => Identity::of(&main)
                .mtime
                .0
                .saturating_mul(1000)
                .saturating_add(cleanup_days(&t.root).0.saturating_mul(DAY_MS)),
            Err(_) => i64::MAX,
        })
    });
    let fits = |batch: &[Transcript], tally: &mut Tally| {
        // Images kept exactly do not shrink, so a transcript may need its size.
        let fits = room(root, rules, batch.iter().map(|t| t.identity.size).sum());
        if !fits {
            batch.iter().for_each(|_| tally.failed(NO_ROOM));
        }
        fits
    };
    for session in sessions {
        let (copied, moved): (Vec<_>, Vec<_>) = session.iter().cloned().partition(|t| t.copy);
        // The copies first: they are what a run that is stopped must have done.
        if fits(&copied, &mut tally) {
            keep(&copied, rules.keep_images, &mut tally);
        }
        for batch in moved.chunks(BATCH) {
            if fits(batch, &mut tally) {
                archive(batch, rules.keep_images, look, &mut tally);
            }
        }
    }
    let due: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| due(root, rules, &busy))
        .collect();
    let packed = due
        .into_iter()
        .map(|dir| match room(root, rules, 0) {
            true => (dir.clone(), pack(&dir)),
            false => (dir, Err(NO_ROOM.into())),
        })
        .collect();
    Ok((tally, packed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    type Hook = (&'static str, Box<dyn FnOnce()>);

    thread_local! {
        static HOOK: Cell<Option<Hook>> = const { Cell::new(None) };
    }

    pub(super) fn reached(at: &str) {
        match HOOK.take() {
            Some((wanted, act)) if wanted == at => act(),
            hook => HOOK.set(hook),
        }
    }

    pub(super) fn when(at: &'static str, act: impl FnOnce() + 'static) {
        HOOK.set(Some((at, Box::new(act))));
    }

    /// Do `act`, with the power cut `at` a point it has to get to.
    pub(super) fn cut<T>(at: &'static str, act: impl FnOnce() -> T) {
        when(at, move || panic!("power cut: {at}"));
        assert!(catch_unwind(AssertUnwindSafe(act)).is_err(), "{at}");
    }

    /// The one temporary below `dir`, with a byte of it changed.
    fn damage_temporary(dir: &Path) {
        let half = crate::config::rglob(dir, ".tmp");
        assert_eq!(half.len(), 1);
        let mut bytes = std::fs::read(&half[0]).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        std::fs::write(&half[0], bytes).unwrap();
    }

    pub(super) const ID: &str = "11111111-2222-4333-8444-555555555555";
    pub(super) const OTHER: &str = "99999999-2222-4333-8444-555555555555";

    pub(super) struct Home {
        dir: tempfile::TempDir,
        pub(super) roots: Vec<PathBuf>,
        pub(super) main: PathBuf,
        pub(super) agents: Vec<PathBuf>,
    }

    pub(super) fn turn(id: &str, text: &str) -> String {
        format!(
            r#"{{"type":"assistant","cwd":"/w","timestamp":"2026-08-05T10:00:00.000Z","requestId":"{id}","message":{{"id":"m_{id}","role":"assistant","model":"claude-opus-5","content":[{{"type":"text","text":"{text}"}}],"usage":{{"input_tokens":1000,"output_tokens":50}}}}}}"#
        ) + "\n"
    }

    /// A home with one conversation that ran two agents and a workflow's one,
    /// and a second conversation beside it.
    pub(super) fn home() -> Home {
        let dir = tempfile::tempdir().expect("tempdir");
        // Resolved, as the archive's own paths are.
        let home = std::fs::canonicalize(dir.path()).expect("canonical");
        found::add_test_home(&home);
        let root = home.join(".claude/projects");
        let project = root.join("-w");
        let subagents = project.join(ID).join("subagents");
        let run = subagents.join("workflows/wf_1");
        std::fs::create_dir_all(&run).expect("dirs");
        std::fs::write(project.join(format!("{OTHER}.jsonl")), turn("o", "other")).expect("other");
        let main = project.join(format!("{ID}.jsonl"));
        let call = |id: &str| {
            format!(
                r#"{{"type":"assistant","timestamp":"2026-08-05T09:00:00.000Z","requestId":"p{id}","message":{{"id":"mp{id}","role":"assistant","model":"claude-opus-5","content":[{{"type":"tool_use","id":"toolu_{id}","name":"Agent","input":{{"description":"job {id}","subagent_type":"x","prompt":"go"}}}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}
{{"type":"user","timestamp":"2026-08-05T11:00:00.000Z","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"toolu_{id}","content":"ok"}}]}}}}
"#
            )
        };
        std::fs::write(&main, call("a") + &call("b")).expect("main");
        let agents = vec![
            subagents.join("agent-a.jsonl"),
            subagents.join("agent-b.jsonl"),
            run.join("agent-c.jsonl"),
        ];
        for (n, (path, name)) in agents.iter().zip(["a", "b", "c"]).enumerate() {
            let filler = "marmalade ".repeat(600);
            std::fs::write(path, turn(name, &format!("needle-{name} {filler}"))).expect("agent");
            std::fs::write(
                path.with_extension("meta.json"),
                format!(
                    r#"{{"agentType":"x","description":"job {name}","toolUseId":"toolu_{name}"}}"#
                ),
            )
            .expect("sidecar");
            let at = SystemTime::UNIX_EPOCH + Duration::new(1_780_000_000 + n as u64, 123_456_789);
            File::open(path)
                .and_then(|f| f.set_modified(at))
                .expect("mtime");
        }
        Home {
            roots: vec![root],
            main,
            agents,
            dir,
        }
    }

    impl Home {
        fn session(&self) -> PathBuf {
            self.main.with_extension("")
        }

        pub(super) fn root(&self) -> PathBuf {
            found::root_for(&self.main)
        }

        /// A run, `days` from now: a ctime cannot be set back, so the clock is
        /// what moves.
        fn run_as(
            &self,
            days: i64,
            look: &mut dyn FnMut() -> Busy,
        ) -> Result<(Tally, Packed), String> {
            run_all(&self.roots, &self.root(), &rules(days), look)
        }

        fn run(&self, days: i64) -> (Tally, Packed) {
            self.run_as(days, &mut Busy::default).expect("a run")
        }

        pub(super) fn bytes(&self) -> Vec<Vec<u8>> {
            let read = |path: &PathBuf| {
                let mut bytes = Vec::new();
                found::open(path)?.read_to_end(&mut bytes)?;
                io::Result::Ok(bytes)
            };
            self.agents
                .iter()
                .map(|p| read(p).expect("readable"))
                .collect()
        }

        fn data(&self) -> serde_json::Value {
            let mut data = session::claude::extract(&self.main);
            assert_eq!(data.error, None);
            data.finalize();
            serde_json::to_value(&data).expect("json")
        }

        fn row(&self) -> Session {
            let mut row = Session::new(crate::pricing::Provider::Claude, ID.into());
            row.data_file = Some(self.main.clone());
            row.leftover = found::is_leftover(&self.main);
            row.subagents = session::claude::extract(&self.main).subagents;
            row
        }

        fn finds(&self, text: &str) -> bool {
            session::search::find(&session::search::Target::of(&self.row()), text).is_some()
        }

        /// Every regular file in the archive that holds something.
        fn archived(&self) -> Vec<PathBuf> {
            crate::config::rglob(&self.root(), found::ZST)
        }
    }

    pub(super) fn rules(days: i64) -> Rules {
        let mut rules = Rules::new(None);
        // And an hour: the clock of a virtual machine is set back by a second
        // now and then, which would make a day a little less.
        rules.now_ms += days * DAY_MS + 3_600_000;
        rules.any_filesystem = true;
        rules
    }

    fn running() -> Busy {
        Busy {
            ids: HashSet::from([ID.to_string()]),
            ..Busy::default()
        }
    }

    #[test]
    fn an_archived_subagent_reads_as_it_did_and_comes_back_byte_for_byte() {
        let home = home();
        let (bytes, data) = (home.bytes(), home.data());
        let files = session::transcript_files(&home.main);
        let tail = |path: &PathBuf| cctop_discovery::session::read_tail(path, 100).unwrap();
        let tails: Vec<_> = files.iter().map(tail).collect();
        let stamps: Vec<_> = files.iter().map(|f| crate::chat::stamp_of(f)).collect();
        let folder = std::fs::metadata(home.agents[0].parent().unwrap())
            .unwrap()
            .modified()
            .unwrap();

        let (tally, _) = home.run(2);
        assert_eq!(tally.files, 3, "{tally:?}");
        assert!(tally.after < tally.before);
        assert!(home.agents.iter().all(|a| !a.exists()));
        assert!(home.main.exists());

        assert_eq!(home.bytes(), bytes);
        assert_eq!(home.data(), data);
        assert_eq!(session::transcript_files(&home.main), files);
        assert_eq!(files.iter().map(tail).collect::<Vec<_>>(), tails);
        assert_eq!(
            files
                .iter()
                .map(|f| crate::chat::stamp_of(f))
                .collect::<Vec<_>>(),
            stamps
        );
        assert_eq!(
            std::fs::metadata(home.agents[0].parent().unwrap())
                .unwrap()
                .modified()
                .unwrap(),
            folder
        );
        assert!(home.finds("needle-c"), "search reads the archive");
        let chat = crate::chat::build_agent(&home.row(), "agent-a", None).expect("a chat");
        assert!(chat.turns.iter().any(|t| t.text.contains("needle-a")));
        assert!(!home.row().leftover);

        assert_eq!(restore_for_resume(&home.row()), Ok(None));
        for ((path, bytes), n) in home.agents.iter().zip(&bytes).zip(0..) {
            assert_eq!(&std::fs::read(path).expect("back"), bytes);
            let at = SystemTime::UNIX_EPOCH + Duration::new(1_780_000_000 + n, 123_456_789);
            assert_eq!(std::fs::metadata(path).unwrap().modified().unwrap(), at);
        }
        assert_eq!(home.archived(), Vec::<PathBuf>::new());
        // Restored a moment ago, whatever its mtime says.
        assert_eq!(home.run(0).0.files, 0);
    }

    #[test]
    fn images_become_webp_and_nothing_else_changes_unless_they_are_to_be_kept() {
        let png = images::tests::picture(image::ImageFormat::Png);
        let with_image = |home: &Home| {
            let line = images::tests::line(&png, "image/png");
            let mut agent = std::fs::OpenOptions::new()
                .append(true)
                .open(&home.agents[0])
                .unwrap();
            agent
                .write_all((line + &turn("z", "after")).as_bytes())
                .unwrap();
        };
        let home = home();
        with_image(&home);
        let before = home.bytes();
        let mut keep = rules(2);
        keep.keep_images = true;
        let (tally, _) = run_all(&home.roots, &home.root(), &keep, &mut Busy::default).unwrap();
        assert_eq!((tally.files, tally.images), (3, 0));
        assert_eq!(home.bytes(), before);
        restore(&home.session(), None);
        assert_eq!(home.bytes(), before);

        let data = home.data();
        // A run killed once the archive was there: the two differ by their
        // images, which is no conflict, and the next one finishes.
        cut("renamed", || home.run(2));
        assert!(found::archived(&home.agents[0]) && !conflicts(&home.agents[0]).unwrap());
        assert_eq!(home.bytes(), before);
        let (tally, _) = home.run(2);
        assert_eq!((tally.files, tally.images), (3, 2), "{tally:?}");
        let after = home.bytes();
        assert_eq!(after[1..], before[1..]);
        assert!(after[0].len() < before[0].len());
        assert!(images::same(&after[0][..], &before[0][..], false).unwrap());
        assert_eq!(home.data(), data);

        // Restored as WebP, and not made worse by going round again.
        restore(&home.session(), None);
        assert_eq!(home.bytes(), after);
        assert_eq!(home.run(2).0.images, 0);
        assert_eq!(home.bytes(), after);
    }

    /// The kernel refusing a write part-way, as a full disk does: this test run
    /// again in a process that may not write a file past a few KB.
    #[test]
    fn a_disk_that_fills_up_loses_nothing() {
        const CHILD: &str = "CCTOP_TEST_DISK_FULL";
        if std::env::var_os(CHILD).is_none() {
            let ran = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "archive::tests::a_disk_that_fills_up_loses_nothing",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&ran.stdout);
            assert!(ran.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        let full = |at: libc::rlim_t| {
            let limit = libc::rlimit {
                rlim_cur: at,
                rlim_max: libc::RLIM_INFINITY,
            };
            // SAFETY: only this process, which runs only this test.
            unsafe {
                libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
            }
        };
        let home = home();
        // Nothing zstd can do about it, so the archives are over the limit.
        for (n, agent) in home.agents.iter().enumerate() {
            let noise: String = (0..2000u32)
                .map(|i| {
                    format!(
                        "{:x}",
                        Sha256::digest((n as u32 * 10_000 + i).to_le_bytes())
                    )
                })
                .collect();
            std::fs::write(agent, turn(&format!("f{n}"), &noise)).unwrap();
        }
        let bytes = home.bytes();
        full(20_000);
        let (tally, _) = home.run(2);
        assert_eq!(tally.files, 0, "{tally:?}");
        assert!(home.agents.iter().all(|a| a.exists()));
        assert_eq!(home.archived(), Vec::<PathBuf>::new());
        full(libc::RLIM_INFINITY);
        assert_eq!(home.run(2).0.files, 3);

        // No room to put them back, nor for a pack.
        full(20_000);
        assert_eq!(restore(&home.session(), None).failed.len(), 3);
        assert_eq!(home.bytes(), bytes);
        std::fs::remove_file(&home.main).unwrap();
        std::fs::remove_dir_all(home.session()).unwrap();
        let (_, packed) = home.run(31);
        assert!(matches!(packed.as_slice(), [(_, Err(_))]), "{packed:?}");
        full(libc::RLIM_INFINITY);
        assert_eq!(home.bytes(), bytes);
        assert!(!found::pack_of(&home.session()).unwrap().exists());
        assert!(matches!(home.run(31).1.as_slice(), [(_, Ok(_))]));
        assert_eq!(home.bytes(), bytes);
    }

    #[test]
    fn what_may_still_be_in_use_is_left_alone() {
        let home = home();
        let why = |t: Tally| (t.files, t.left.into_keys().collect::<Vec<_>>());
        assert_eq!(why(home.run(0).0), (0, vec!["too recent".to_string()]));

        // Two days are not three, and the workflow's agent has no result.
        let (files, _) = why(home.run_as(2, &mut running).unwrap().0);
        assert_eq!(files, 0);

        let beside = Busy {
            projects: HashSet::from(["-w".to_string()]),
            ..Busy::default()
        };
        assert_eq!(why(home.run_as(9, &mut || beside.clone()).unwrap().0).0, 0);

        // Resumed between the plan and the delete, or perhaps resumed.
        for then in [running(), beside] {
            let mut looks = 0;
            let mut resumed = || {
                looks += 1;
                match looks {
                    1 => Busy::default(),
                    _ => then.clone(),
                }
            };
            assert_eq!(home.run_as(2, &mut resumed).unwrap().0.files, 0);
        }
        assert_eq!(
            home.archived(),
            Vec::<PathBuf>::new(),
            "nothing is left behind"
        );

        // Links of either kind.
        let real = home.dir.path().join("real.jsonl");
        std::fs::rename(&home.agents[0], &real).unwrap();
        std::os::unix::fs::symlink(&real, &home.agents[0]).unwrap();
        std::fs::hard_link(&home.agents[1], home.dir.path().join("second")).unwrap();
        let (files, left) = why(home.run(2).0);
        assert_eq!(
            (files, left),
            (1, vec!["behind a symlink".into(), "hard-linked".into()])
        );
        assert!(real.exists() && home.agents[1].exists());
    }

    #[test]
    fn a_finished_subagent_of_a_running_session_goes_after_three_days() {
        let home = home();
        // The two whose calls have a result; the third's sidecar names a call
        // the conversation never made.
        assert_eq!(home.run_as(4, &mut running).unwrap().0.files, 2);
        assert!(home.agents[2].exists());
    }

    #[test]
    fn a_file_another_program_has_open_stays() {
        let home = home();
        let mut reader = std::process::Command::new("sleep")
            .arg("60")
            .stdin(File::open(&home.agents[0]).unwrap())
            .spawn()
            .unwrap();
        let (tally, _) = home.run(2);
        let _ = reader.kill();
        let _ = reader.wait();
        assert_eq!(tally.files, 2);
        assert_eq!(tally.left.get("open in another program"), Some(&1));
        assert!(home.agents[0].exists() && !found::archived(&home.agents[0]));
    }

    #[test]
    fn a_file_that_changed_since_it_was_looked_at_stays() {
        for replace in [false, true] {
            let home = home();
            let agent = home.agents[0].clone();
            // The second look comes with the lease held and the archive placed.
            let mut looks = 0;
            let mut meddle = || {
                looks += 1;
                if looks == 2 && replace {
                    // Not read from the original: opening it would wait for
                    // the lease this thread holds.
                    let new = agent.with_extension("new");
                    std::fs::write(&new, turn("n", "replaced")).unwrap();
                    std::fs::rename(&new, &agent).unwrap();
                } else if looks == 2 {
                    let mode = std::fs::Permissions::from_mode(0o640);
                    std::fs::set_permissions(&agent, mode).unwrap();
                }
                Busy::default()
            };
            let (tally, _) = home.run_as(2, &mut meddle).unwrap();
            assert_eq!(tally.left.get("changed meanwhile"), Some(&1), "{tally:?}");
            assert!(agent.exists() && !found::archived(&agent));
        }
    }

    /// The write an agent makes in the moment between the archive being right
    /// and the original being deleted.
    #[test]
    fn a_write_that_arrives_last_is_not_lost() {
        let home = home();
        let agent = home.agents[0].clone();
        let mut looks = 0;
        let mut writer = None;
        let mut look = || {
            looks += 1;
            if looks == 2 {
                let agent = agent.clone();
                writer = Some(std::thread::spawn(move || {
                    // Held here by the kernel until the lease is given up.
                    let mut file = std::fs::OpenOptions::new().append(true).open(agent)?;
                    file.write_all(turn("late", "one more thing").as_bytes())
                }));
                std::thread::sleep(Duration::from_millis(300));
            }
            Busy::default()
        };
        let (tally, _) = home.run_as(2, &mut look).unwrap();
        writer.unwrap().join().unwrap().unwrap();
        assert_eq!(tally.left.get("changed meanwhile"), Some(&1), "{tally:?}");
        let text = std::fs::read_to_string(&agent).unwrap();
        assert!(text.contains("needle-a") && text.contains("one more thing"));
        assert!(!found::archived(&agent));
    }

    #[test]
    fn a_power_cut_at_any_step_loses_nothing_and_the_next_run_finishes() {
        for at in ["renamed", "leased", "deleted"] {
            let home = home();
            let (bytes, data) = (home.bytes(), home.data());
            cut(at, || home.run(2));
            assert_eq!(home.bytes(), bytes, "{at}");
            assert_eq!(home.data(), data, "{at}: nothing is counted twice");
            // Killed while writing, it leaves this as well.
            let half = home.root().join(".cctop-x.tmp");
            std::fs::write(&half, "half").unwrap();
            home.run(2);
            assert!(!half.exists());
            assert!(home.agents.iter().all(|a| !a.exists()), "{at}");
            assert_eq!(home.bytes(), bytes, "{at}");

            cut("restored", || restore(&home.session(), None));
            assert_eq!(home.bytes(), bytes);
            let half = home.session().join("subagents/.cctop-x.tmp");
            std::fs::write(&half, "half").unwrap();
            let done = restore(&home.session(), None);
            assert!(!half.exists());
            assert!(done.failed.is_empty() && done.beside.is_empty(), "{done:?}");
            assert!(home.agents.iter().all(|a| a.exists()));
            assert_eq!(home.archived(), Vec::<PathBuf>::new());
        }
    }

    #[test]
    fn a_damaged_archive_is_never_taken_for_the_original() {
        let home = home();
        let t = &transcripts(&home.roots)[0];
        let ready = compress(t, false).expect("compressed");
        let path = ready.temporary.path().to_path_buf();
        let original = File::open(&t.path).unwrap();
        assert!(verify(&path, &original).is_ok());
        let mut bytes = std::fs::read(&path).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        std::fs::write(&path, &bytes).unwrap();
        assert!(verify(&path, &original).is_err());
        drop((ready, original));
        let root = home.root();
        when("written", move || damage_temporary(&root));
        assert!(compress(t, false).is_err());
        assert!(HOOK.take().is_none());
        // Nor is one the file has gone on from since it was chosen.
        let mut older = t.clone();
        older.identity.size -= 1;
        assert!(compress(&older, false).is_err());

        home.run(2);
        let single = found::single(&t.path).unwrap();
        std::fs::write(&single, &bytes).unwrap();
        let done = restore(&home.session(), None);
        assert_eq!((done.back, done.failed.len()), (2, 1));
        assert!(single.exists() && !t.path.exists());
    }

    #[test]
    fn a_failed_write_keeps_the_original() {
        // SAFETY: geteuid cannot fail. Root can write anywhere.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let home = home();
        let folder = found::single(&home.agents[0])
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        make_dirs(&folder).unwrap();
        let mode =
            |m| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o500);
        let (tally, _) = home.run(2);
        mode(0o700);
        assert_eq!(tally.files, 0, "{tally:?}");
        assert!(home.agents.iter().all(|a| a.exists()));
    }

    #[test]
    fn two_different_copies_are_both_kept() {
        let home = home();
        home.run(2);
        // Claude Code wrote a file of the same name, starting differently.
        std::fs::write(&home.agents[0], turn("z", &"new ".repeat(2000))).unwrap();
        let (tally, _) = home.run(2);
        assert_eq!(tally.left.get("in conflict with the archive"), Some(&1));
        assert!(home.finds("new"), "the plain file is the one that is read");

        let done = restore(&home.session(), None);
        let beside = home.agents[0].with_extension("jsonl.archived");
        assert_eq!(done.beside, std::slice::from_ref(&beside));
        assert!(
            std::fs::read_to_string(&beside)
                .unwrap()
                .contains("needle-a")
        );
        assert!(
            std::fs::read_to_string(&home.agents[0])
                .unwrap()
                .contains("new")
        );
        assert_eq!(home.archived(), Vec::<PathBuf>::new());
    }

    #[test]
    fn one_that_went_on_after_a_restore_replaces_its_older_archive() {
        let home = home();
        home.run(2);
        let older = found::single(&home.agents[0]).unwrap();
        let kept = std::fs::read(&older).unwrap();
        restore(&home.session(), None);
        make_dirs(older.parent().unwrap()).unwrap();
        std::fs::write(&older, kept).unwrap();
        let mut agent = std::fs::OpenOptions::new()
            .append(true)
            .open(&home.agents[0])
            .unwrap();
        agent
            .write_all(turn("more", "and more").as_bytes())
            .unwrap();
        drop(agent);
        let bytes = home.bytes();
        assert_eq!(home.run(2).0.files, 3);
        assert_eq!(home.bytes(), bytes);
    }

    #[test]
    fn a_second_run_is_refused() {
        let home = home();
        make_dirs(&home.root()).unwrap();
        let _first =
            crate::util::lock_within(&home.root().join(".run.lock"), Duration::ZERO).unwrap();
        assert!(
            home.run_as(2, &mut Busy::default)
                .unwrap_err()
                .contains("another")
        );
        assert!(home.agents.iter().all(|a| a.exists()));
    }

    #[test]
    fn a_deleted_conversations_subagents_are_packed_and_still_count() {
        let home = home();
        let bytes = home.bytes();
        home.run(2);
        std::fs::remove_dir_all(home.session()).unwrap();
        assert_eq!(found::leftovers(&home.roots[0]), Vec::<PathBuf>::new());
        std::fs::remove_file(&home.main).unwrap();
        assert_eq!(
            found::leftovers(&home.roots[0]),
            std::slice::from_ref(&home.main)
        );
        let single = home.data();
        let cost = single["costs"]["total"].as_f64().unwrap();
        assert!(cost > 0.0, "{single}");
        assert_eq!(single["subagents"].as_array().unwrap().len(), 3);

        // Not before cleanupPeriodDays, 30 unless the settings say otherwise.
        assert!(home.run(29).1.is_empty());
        // Killed with the pack in place and the single archives still there,
        // and again with some of them gone.
        for at in ["packed", "half replaced"] {
            cut(at, || home.run(31));
            assert_eq!(home.data(), single, "nothing is counted twice");
            assert_eq!(home.bytes(), bytes);
        }
        let (_, packed) = home.run(31);
        assert!(matches!(packed.as_slice(), [(_, Ok(_))]), "{packed:?}");
        let pack = found::pack_of(&home.session()).unwrap();
        assert_eq!(home.archived(), std::slice::from_ref(&pack));

        assert_eq!(home.bytes(), bytes);
        assert_eq!(home.data(), single);
        let row = home.row();
        assert!(row.leftover && row.resume_argv().is_none());
        assert_eq!(crate::actions::resume(&row).unwrap_err().1, LEFTOVER);
        assert!(home.finds("needle-c"));
        assert!(
            crate::chat::build(&row, None)
                .turns
                .iter()
                .any(|t| t.text.contains("needle-b"))
        );
        assert!(
            crate::embed::index::chunks_of(&home.main)
                .concat()
                .contains("needle-a")
        );
        assert!(crate::embed::index::Fingerprint::of(&home.main).is_some());
        let recalled = crate::recall::recall(std::slice::from_ref(&row), "needle-c", 8, None);
        assert_eq!(recalled.passages.len(), 1);
        assert!(crate::chat::stamp_of(&home.main).is_some());
        // Not packed again every day.
        assert!(home.run(90).1.is_empty());

        // The tools anybody has can read it.
        let mut tar = tar::Archive::new(zstd::Decoder::new(File::open(&pack).unwrap()).unwrap());
        let names: Vec<String> = tar
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().display().to_string())
            .collect();
        assert_eq!(names[0], found::INDEX);
        assert!(
            names.contains(&format!("{ID}/subagents/workflows/wf_1/agent-c.jsonl")),
            "{names:?}"
        );

        // By a prefix of its id, with no conversation to find it by.
        assert!(delete(&home.root(), "1111", false).is_ok() && pack.exists());
        restore_ids(&home.root(), Some("1111")).unwrap();
        for (path, bytes) in home.agents.iter().zip(&bytes) {
            assert_eq!(&std::fs::read(path).unwrap(), bytes);
            let age = std::fs::metadata(path)
                .unwrap()
                .modified()
                .unwrap()
                .elapsed()
                .unwrap();
            assert!(
                age < Duration::from_secs(600),
                "Claude Code would delete it as old"
            );
        }
        assert!(home.agents[0].with_extension("meta.json").exists());
        assert!(!pack.exists());

        home.run(2);
        // Not from under a run that is moving files.
        let held = lock(&home.root()).unwrap();
        assert!(delete(&home.root(), ID, true).is_err());
        drop(held);
        delete(&home.root(), ID, true).unwrap();
        assert_eq!(home.archived(), Vec::<PathBuf>::new());
        assert_eq!(found::leftovers(&home.roots[0]), Vec::<PathBuf>::new());
    }

    #[test]
    fn single_archives_go_only_once_the_pack_is_right_and_still_theirs() {
        let home = home();
        home.run(2);
        let bytes = home.bytes();
        std::fs::remove_file(&home.main).unwrap();
        std::fs::remove_dir_all(home.session()).unwrap();
        let kept = home.archived();
        let refused = |why: &str| {
            let (_, packed) = home.run(31);
            assert!(
                matches!(packed.as_slice(), [(_, Err(_))]),
                "{why}: {packed:?}"
            );
            assert_eq!(home.archived(), kept, "{why}");
            assert_eq!(home.bytes(), bytes, "{why}");
        };
        let root = home.root();
        when("pack written", move || damage_temporary(&root));
        refused("damaged");
        let main = home.main.clone();
        when("pack verified", move || {
            std::fs::write(main, turn("m", "it is back")).unwrap()
        });
        refused("the conversation came back");
        std::fs::remove_file(&home.main).unwrap();
        let one = kept[0].clone();
        when("pack verified", move || {
            // The same bytes, put there by somebody else.
            std::fs::write(&one, std::fs::read(&one).unwrap()).unwrap()
        });
        refused("a single archive was written again");

        // One archived again that is not what was packed under its name.
        assert!(home.run(31).1[0].1.is_ok());
        let single = found::single(&home.agents[0]).unwrap();
        make_dirs(single.parent().unwrap()).unwrap();
        let other = zstd::bulk::compress(turn("x", "other").as_bytes(), 3).unwrap();
        std::fs::write(&single, other).unwrap();
        assert!(home.run(62).1[0].1.is_err());
        assert!(single.exists());
        assert!(!restore(&home.session(), None).failed.is_empty());
        std::fs::remove_file(&single).unwrap();
        assert_eq!(home.bytes(), bytes);
    }

    #[test]
    fn a_restore_never_overwrites_a_file_that_appears_meanwhile() {
        let home = home();
        home.run(2);
        let agent = home.agents[0].clone();
        when("restoring", {
            let agent = agent.clone();
            move || std::fs::write(agent, "claude's").unwrap()
        });
        let done = restore(&home.session(), Some("agent-a"));
        assert_eq!(done.failed.len(), 1, "{done:?}");
        assert_eq!(std::fs::read_to_string(&agent).unwrap(), "claude's");
        assert!(found::archived(&agent));
    }

    #[test]
    fn a_projects_folder_with_no_conversations_says_nothing_about_what_was_deleted() {
        let home = home();
        home.run(2);
        std::fs::rename(
            home.dir.path().join(".claude"),
            home.dir.path().join("elsewhere"),
        )
        .unwrap();
        assert!(home.run(400).1.is_empty());
        assert!(found::archived(&home.agents[0]));
    }

    #[test]
    fn a_damaged_pack_is_kept_and_not_restored_from() {
        let home = home();
        home.run(2);
        std::fs::remove_file(&home.main).unwrap();
        std::fs::remove_dir_all(home.session()).unwrap();
        let (id, singles) = (Path::new(ID), archived_files(&home.session()));
        home.run(31);
        let pack = found::pack_of(&home.session()).unwrap();
        let bytes = std::fs::read(&pack).unwrap();
        // One member that is not what it was made from is enough to refuse it.
        let members = found::index(&pack).unwrap().members.clone();
        assert_eq!(members.len(), singles.len());
        assert!(verify_pack(&pack, id, &members).is_ok());
        for n in 0..members.len() {
            let mut other = members.clone();
            other[n].sha256 = "0".repeat(64);
            assert!(verify_pack(&pack, id, &other).is_err());
        }
        assert!(verify_pack(&pack, id, &members[1..]).is_err());
        // Whatever part of it goes bad, nothing wrong comes out of it.
        let plain = home.bytes();
        for at in (0..bytes.len()).step_by(bytes.len() / 40) {
            let mut bad = bytes.clone();
            bad[at] ^= 0x04;
            // Gone if the last one was only wrong where no file is.
            make_dirs(pack.parent().unwrap()).unwrap();
            std::fs::write(&pack, &bad).unwrap();
            restore(&home.session(), None);
            for (path, plain) in home.agents.iter().zip(&plain) {
                assert!(std::fs::read(path).map_or(true, |b| b == *plain), "{at}");
                let _ = std::fs::remove_file(path);
            }
        }
        make_dirs(pack.parent().unwrap()).unwrap();
        std::fs::write(&pack, &bytes[..bytes.len() - 40]).unwrap();
        let done = restore(&home.session(), None);
        assert!(!done.failed.is_empty(), "{done:?}");
        assert!(pack.exists());
    }

    #[test]
    fn a_session_claude_says_is_running_elsewhere_counts_as_running() {
        let dir = tempfile::tempdir().unwrap();
        let entry = |name: &str, domain: &str, at: i64| {
            let text =
                format!(r#"{{"sessionId":"{name}","pidDomain":"{domain}","updatedAt":{at}}}"#);
            std::fs::write(dir.path().join(format!("{name}.json")), text).unwrap();
        };
        entry("live", "linux:other:pid:[1]", crate::util::now_ms());
        entry("stale", "linux:other:pid:[1]", 1);
        assert_eq!(elsewhere(dir.path()), ["live"]);
        assert!(!filesystem_ok(Path::new("/proc")));
    }

    #[test]
    fn an_age_is_days_or_weeks_and_at_least_one() {
        assert_eq!(age("30d"), Ok(30 * DAY_MS));
        assert_eq!(age("30"), Ok(30 * DAY_MS));
        assert_eq!(age("2w"), Ok(14 * DAY_MS));
        for bad in ["0d", "", "12h", "-3d", "9999999999999999d"] {
            assert!(age(bad).is_err(), "{bad}");
        }
    }

    /// [`home`] with the one conversation.
    pub(super) fn lone() -> Home {
        let home = home();
        std::fs::remove_file(home.main.with_file_name(format!("{OTHER}.jsonl"))).unwrap();
        home
    }

    pub(super) fn with(conversations: Conversations, days: i64) -> Rules {
        let mut rules = rules(days);
        rules.conversations = conversations;
        rules
    }

    impl Home {
        fn go(&self, rules: &Rules, look: &mut dyn FnMut() -> Busy) -> Tally {
            run_all(&self.roots, &self.root(), rules, look)
                .expect("a run")
                .0
        }

        fn copy(&self, days: i64) -> Tally {
            self.go(&with(Conversations::Copy, days), &mut Busy::default)
        }

        fn move_all(&self, days: i64) -> Tally {
            self.go(&with(Conversations::Move, days), &mut Busy::default)
        }

        /// What Claude Code's cleanup does to a conversation: see the docs.
        pub(super) fn claude_deletes(&self) {
            std::fs::remove_file(&self.main).unwrap();
            let _ = std::fs::remove_dir_all(self.session());
        }

        pub(super) fn main_bytes(&self) -> Vec<u8> {
            let mut bytes = Vec::new();
            found::open(&self.main)
                .and_then(|mut f| f.read_to_end(&mut bytes))
                .expect("the conversation");
            bytes
        }

        /// The row the list has for the conversation, and that there is one.
        fn listed(&self) -> serde_json::Value {
            let rows = session::claude::rows_under(&self.roots);
            let mut rows: Vec<_> = rows.iter().filter(|r| r.session_id == ID).collect();
            assert_eq!(rows.len(), 1);
            let row = rows.remove(0);
            assert_eq!(row.archived, !self.main.exists());
            assert!(!row.leftover);
            serde_json::json!([
                row.title,
                row.model,
                row.started_at,
                row.last_active,
                row.label_source,
                row.data_file
            ])
        }
    }

    pub(super) fn append(path: &Path, text: &str) {
        let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    pub(super) fn written(path: &Path) -> SystemTime {
        std::fs::metadata(path).unwrap().modified().unwrap()
    }

    #[test]
    fn a_conversation_outlives_claudes_cleanup_as_the_same_row_and_the_same_cost() {
        let home = lone();
        append(&home.main, &turn("q", "needle-main"));
        append(
            &home.main,
            "{\"type\":\"custom-title\",\"customTitle\":\"Marmalade\",\"sessionId\":\"x\"}\n",
        );
        // Deleted with its conversation like the others, and not worth moving.
        std::fs::write(&home.agents[1], turn("b", "needle-b")).unwrap();
        let (bytes, main, data) = (home.bytes(), home.main_bytes(), home.data());
        let row = home.listed();
        assert_eq!(row[0], "Marmalade");
        let at = written(&home.main);

        // Not before the last week, and then without touching the original.
        assert_eq!(home.copy(22).copied, 0);
        assert!(!found::archived(&home.main));
        let tally = home.copy(23);
        assert_eq!((tally.copied, tally.files), (1, 0), "{tally:?}");
        assert!(home.main.exists() && written(&home.main) == at);
        assert!(home.agents[1].exists() && found::archived(&home.agents[1]));
        assert_eq!((home.listed(), home.data()), (row.clone(), data.clone()));
        // Once is enough.
        assert_eq!(home.copy(24).copied, 0);

        home.claude_deletes();
        assert_eq!((home.listed(), home.data()), (row.clone(), data.clone()));
        assert_eq!(
            (home.bytes(), home.main_bytes()),
            (bytes.clone(), main.clone())
        );
        assert!(home.finds("needle-main") && home.finds("needle-c"));
        let session = home.row();
        assert!(!session.leftover && session.resume_argv().is_some());
        let chat = crate::chat::build(&session, None);
        assert!(chat.turns.iter().any(|t| t.text.contains("needle-main")));
        assert!(crate::chat::stamp_of(&home.main).is_some());
        let recalled =
            crate::recall::recall(std::slice::from_ref(&session), "needle-main", 8, None);
        assert_eq!(recalled.passages.len(), 1);
        // It is a conversation and not what one left behind.
        assert!(found::leftovers(&home.roots[0]).is_empty());
        assert!(home.run(400).1.is_empty());

        assert_eq!(restore_for_resume(&session), Ok(None));
        assert_eq!(std::fs::read(&home.main).unwrap(), main);
        assert_eq!(home.bytes(), bytes);
        assert!(home.agents.iter().all(|a| a.exists()));
        for path in home.agents.iter().chain([&home.main]) {
            let age = written(path).elapsed().unwrap();
            assert!(
                age < Duration::from_secs(600),
                "Claude Code deletes old ones"
            );
        }
        assert_eq!(home.listed(), row);
        // It will be deleted again, so what the archive has of it stays.
        assert!(found::archived(&home.main));
        assert!(home.agents.iter().all(|a| found::archived(a)));
        let mut session = home.row();
        session.archived = false;
        session::claude::delete(&session).unwrap();
        assert_eq!(home.archived(), Vec::<PathBuf>::new());
        assert!(found::conversations(&home.roots[0]).is_empty());
    }

    #[test]
    fn a_conversation_that_went_on_is_copied_again() {
        let home = lone();
        home.copy(23);
        append(&home.main, &turn("later", "more"));
        assert!(!kept(&home.main));
        // The prefix is no conflict, and resuming takes no copy away.
        assert_eq!(restore_for_resume(&home.row()), Ok(None));
        assert!(found::archived(&home.main));
        assert_eq!(endangered(&home.roots, &rules(24)).len(), 1);
        let bytes = home.main_bytes();
        assert_eq!(home.copy(24).copied, 1);
        assert!(endangered(&home.roots, &rules(24)).is_empty());
        home.claude_deletes();
        assert_eq!(home.main_bytes(), bytes);
    }

    /// Whatever stops a file from being deleted does not stop Claude Code.
    #[test]
    fn a_conversation_in_use_is_copied_all_the_same_but_never_moved() {
        for mode in [Conversations::Copy, Conversations::Move] {
            let home = lone();
            let open = File::open(&home.main).unwrap();
            let tally = home.go(&with(mode, 23), &mut running);
            assert_eq!(tally.copied, 1, "{tally:?}");
            assert!(home.main.exists() && found::archived(&home.main));
            drop(open);
        }
        // Its own settings say when. And a file only just put there, with the
        // date it had, is deleted by its date.
        let home = home();
        let settings = home.dir.path().join(".claude/settings.json");
        std::fs::write(&settings, r#"{"cleanupPeriodDays":365}"#).unwrap();
        assert_eq!(home.copy(300).copied, 0);
        File::open(&home.main)
            .and_then(|f| f.set_modified(SystemTime::now() - Duration::from_secs(360 * 86_400)))
            .unwrap();
        assert_eq!(endangered(&home.roots, &rules(0))[0].id, ID);
        assert_eq!(home.copy(0).copied, 1);
        // Or the person does.
        let mut soon = with(Conversations::Copy, 2);
        soon.older_than_ms = Some(DAY_MS);
        assert_eq!(
            home.go(&soon, &mut Busy::default).copied,
            1,
            "the other one"
        );
    }

    #[test]
    fn moving_takes_only_what_nobody_can_want_and_puts_it_back_to_resume() {
        let home = lone();
        std::fs::write(&home.agents[1], turn("b", "needle-b")).unwrap();
        File::open(&home.agents[1])
            .and_then(|f| f.set_modified(written(&home.agents[0])))
            .unwrap();
        let (row, data, main) = (home.listed(), home.data(), home.main_bytes());
        assert!(main.len() < 4096, "small ones go too");
        assert_eq!(home.move_all(13).files, 2, "the subagents worth it");
        let tally = home.go(&with(Conversations::Move, 15), &mut running);
        assert_eq!(tally.files, 0);
        assert_eq!(tally.left.get("a conversation in use"), Some(&1));
        let jobs = home.dir.path().join(".claude/jobs");
        std::fs::create_dir_all(&jobs).unwrap();
        std::fs::write(jobs.join("state.json"), format!("{{\"session\":\"{ID}\"}}")).unwrap();
        home.move_all(15);
        assert!(home.main.exists());
        std::fs::remove_dir_all(&jobs).unwrap();
        // Open somewhere, or resumed since it was looked at: nothing is lost,
        // and what was copied is a copy.
        home.go(&with(Conversations::Copy, 23), &mut Busy::default);
        let mut reader = std::process::Command::new("sleep")
            .arg("60")
            .stdin(File::open(&home.main).unwrap())
            .spawn()
            .unwrap();
        home.move_all(15);
        let _ = reader.kill();
        let _ = reader.wait();
        assert!(home.main.exists());
        assert!(
            found::archived(&home.main),
            "the copy it had is still there"
        );
        let mut looks = 0;
        home.go(&with(Conversations::Move, 15), &mut || {
            looks += 1;
            match looks {
                1 => Busy::default(),
                _ => running(),
            }
        });
        assert!(home.main.exists());

        for at in ["renamed", "leased", "deleted"] {
            cut(at, || home.move_all(15));
            assert_eq!(
                (home.listed(), home.data()),
                (row.clone(), data.clone()),
                "{at}"
            );
            assert_eq!(home.main_bytes(), main);
            restore(&home.session(), None);
        }
        home.move_all(15);
        assert!(!home.main.exists() && !home.agents[1].exists());
        assert_eq!((home.listed(), home.data()), (row, data));
        assert_eq!(restore_for_resume(&home.row()), Ok(None));
        assert_eq!(std::fs::read(&home.main).unwrap(), main);
        // Not moved again at once.
        home.move_all(1);
        assert!(home.main.exists());
    }

    #[test]
    fn a_conversation_that_cannot_be_put_back_is_not_resumed() {
        let home = lone();
        home.copy(23);
        home.claude_deletes();
        let single = found::single(&home.main).unwrap();
        let good = std::fs::read(&single).unwrap();
        let mut bad = good.clone();
        let last = bad.len() - 6;
        bad[last] ^= 0xff;
        std::fs::write(&single, bad).unwrap();
        let mut row = home.row();
        row.archived = true;
        let why = restore_for_resume(&row).unwrap_err();
        assert!(why.contains("could not be restored"), "{why}");
        assert!(!home.main.exists() && single.exists());
        if crate::shim::is_command("claude") {
            let (code, said) = crate::actions::resume(&row).unwrap_err();
            assert_eq!((code, said), (409, why));
        }
        // Another cctop holding the archive is a reason too.
        std::fs::write(&single, &good).unwrap();
        let held = lock(&home.root()).unwrap();
        assert!(
            restore_for_resume(&row)
                .unwrap_err()
                .contains("another cctop")
        );
        drop(held);

        // A subagent that cannot is not.
        let home = lone();
        home.copy(23);
        home.claude_deletes();
        let row = home.row();
        let agent = found::single(&home.agents[0]).unwrap();
        std::fs::write(&agent, "not zstd").unwrap();
        let said = restore_for_resume(&row).unwrap().unwrap();
        assert!(said.contains("1 archived subagent not restored"), "{said}");
        assert!(home.main.exists());
    }

    #[test]
    fn a_conversation_that_differs_from_its_archive_is_kept_twice_and_not_resumed() {
        let home = lone();
        home.copy(23);
        let archived = home.main_bytes();
        std::fs::write(&home.main, turn("z", "something else")).unwrap();
        let tally = home.copy(23);
        assert_eq!(tally.left.get("in conflict with the archive"), Some(&1));
        assert!(
            restore_for_resume(&home.row())
                .unwrap_err()
                .contains("delete")
        );
        // Still said to be unsaved, which it is.
        assert_eq!(endangered(&home.roots, &rules(23)).len(), 1);
        let beside = home.main.with_extension("jsonl.archived");
        for _ in 0..2 {
            let done = restore(&home.session(), None);
            assert_eq!(done.beside, std::slice::from_ref(&beside), "{done:?}");
            assert!(done.failed.is_empty());
            assert_eq!(std::fs::read(&beside).unwrap(), archived);
        }
        assert!(home.finds("something else"));
        // Deleting the archive settles it.
        delete(&home.root(), ID, true).unwrap();
        assert_eq!(restore_for_resume(&home.row()), Ok(None));
        assert_eq!(home.copy(23).copied, 1);
    }

    #[test]
    fn a_power_cut_while_copying_leaves_the_original_and_one_row() {
        for at in ["written", "renamed"] {
            let home = lone();
            let (row, data) = (home.listed(), home.data());
            cut(at, || home.copy(23));
            assert!(home.main.exists());
            assert_eq!(
                (home.listed(), home.data()),
                (row.clone(), data.clone()),
                "{at}"
            );
            home.copy(23);
            home.claude_deletes();
            assert_eq!((home.listed(), home.data()), (row, data), "{at}");

            // And while putting it back: its own transcript comes last.
            cut("restored", || restore(&home.session(), None));
            assert!(!home.main.exists());
            assert_eq!(restore_for_resume(&home.row()), Ok(None));
            assert!(home.main.exists() && home.agents.iter().all(|a| a.exists()));
        }
        // One that did not read back is not kept.
        let home = lone();
        let root = home.root();
        when("written", move || damage_temporary(&root));
        home.copy(23);
        let archived = found::conversations(&home.roots[0]);
        assert!(home.main.exists() && archived.is_empty());
        assert_eq!(endangered(&home.roots, &rules(23)).len(), 1);
    }

    #[test]
    fn a_pack_goes_back_to_its_conversation() {
        let home = home();
        let (main, bytes) = (home.main_bytes(), home.bytes());
        home.run(2);
        home.claude_deletes();
        home.run(31);
        let pack = found::pack_of(&home.session()).unwrap();
        assert!(pack.exists());
        // Somebody had a backup of it.
        std::fs::write(&home.main, &main).unwrap();
        let (row, data) = (home.listed(), home.data());
        assert_eq!(home.copy(23).copied, 2);
        std::fs::remove_file(&home.main).unwrap();
        assert_eq!((home.listed(), home.data()), (row, data));
        assert_eq!(restore_for_resume(&home.row()), Ok(None));
        assert_eq!((home.main_bytes(), home.bytes()), (main, bytes));
        assert!(home.agents.iter().all(|a| a.exists()) && pack.exists());
    }

    #[test]
    fn an_archived_conversation_is_forked_and_converted_and_says_why_it_does_not_move() {
        let home = lone();
        append(
            &home.main,
            "{\"type\":\"user\",\"uuid\":\"u1\",\"cwd\":\"/w\",\"sessionId\":\"x\",\"timestamp\":\"2026-08-05T12:00:00.000Z\",\"message\":{\"role\":\"user\",\"content\":\"needle-asked\"}}\n",
        );
        home.copy(23);
        let to = home.dir.path().join("other");
        let fork = |n: &str| {
            let config = to.join(n);
            let text = std::fs::read_to_string(&home.main)
                .or_else(|_| found::read_to_string(&home.main))
                .unwrap();
            // The id a fork replaces is the transcript's own.
            assert!(text.contains("needle-asked"));
            let id = crate::handoff::fork(&home.main, &config).unwrap();
            std::fs::read_to_string(config.join(format!("projects/-w/{id}.jsonl")))
                .unwrap()
                .replace(&id, "ID")
        };
        let convert = |n: &str| {
            let codex = crate::pricing::Provider::Codex;
            let claude = crate::pricing::Provider::Claude;
            let written = crate::convert::convert(claude, &home.main, codex, &to.join(n)).unwrap();
            let text = std::fs::read_to_string(written.path).unwrap();
            assert!(text.contains("needle-asked"));
            text.lines().count()
        };
        let before = (fork("a"), convert("b"));
        home.claude_deletes();
        assert_eq!((fork("c"), convert("d")), before);

        let mut row = home.row();
        row.archived = true;
        let why = crate::migrate::movable(&row).unwrap_err();
        assert!(why.contains("cctop archive restore"), "{why}");
    }

    #[test]
    fn a_conversations_images_become_webp_unless_they_are_to_be_kept() {
        for keep_images in [true, false] {
            let home = lone();
            let png = images::tests::picture(image::ImageFormat::Png);
            append(&home.main, &images::tests::line(&png, "image/png"));
            let before = home.main_bytes();
            let mut rules = with(Conversations::Copy, 23);
            rules.keep_images = keep_images;
            let tally = home.go(&rules, &mut Busy::default);
            assert_eq!(tally.images, if keep_images { 0 } else { 2 });
            // The original is as it was, and the two are one conversation.
            assert_eq!(std::fs::read(&home.main).unwrap(), before);
            assert_eq!(restore_for_resume(&home.row()), Ok(None));
            home.claude_deletes();
            assert_eq!(home.main_bytes() == before, keep_images);
            assert!(images::same(&home.main_bytes()[..], &before[..], false).unwrap());
        }
    }

    #[test]
    fn the_options_say_what_happens_to_conversations() {
        let mode = |words: &[&str]| options(words).map(|(yes, rules)| (yes, rules.conversations));
        assert!(matches!(mode(&["--yes"]), Ok((true, Conversations::Leave))));
        assert!(matches!(
            mode(&["--conversations"]),
            Ok((false, Conversations::Copy))
        ));
        assert!(matches!(
            mode(&["--yes", "--conversations", "--move"]),
            Ok((true, Conversations::Move))
        ));
        assert!(mode(&["--move"]).is_err());
    }
}
