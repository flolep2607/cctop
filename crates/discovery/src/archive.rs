//! Reading the transcripts `cctop archive` compressed.
//!
//! cctop keeps naming a transcript by the path its agent wrote it to, archived
//! or not: a reader opens that path through [`open`], and when the file is no
//! longer there the archive answers for it. So cost, search and the
//! conversation view need not know which transcripts are archived. This half
//! only reads; cctop-core's `archive` is the one that writes.
//!
//! Under `<the owner's home>/.local/share/cctop/archive`, at the original's own
//! resolved path, there are three forms:
//!
//! - `<session>.jsonl.zst`, a conversation, with `<session>.row.json` for what
//!   its row takes from its end. The original may still be there: this one is
//!   for when Claude Code deletes it.
//! - `<session>/subagents/agent-x.jsonl.zst`, one transcript, while its
//!   conversation exists, here or in the archive.
//! - `<session>.tar.zst`, every transcript of a conversation that is gone, in
//!   one tar so that what they have in common is stored once.
//!
//! The home is the owner's and not `$XDG_DATA_HOME`, because these can be the
//! only copies: a variable set in one shell and not in the next must not hide
//! them.

use crate::paths;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where the archives are, below the home of whoever owns the transcripts.
const ROOT: &str = ".local/share/cctop/archive";

/// What a transcript's archive adds to its name, and a conversation's pack.
pub const ZST: &str = ".zst";
pub const PACK: &str = ".tar.zst";

/// The first member of a pack, which says what the others are and where.
pub const INDEX: &str = "cctop-index.json";

/// The widest window a pack is written with, and so the memory one reader of
/// it holds: 2^25 bytes, 32 MB. Within what `zstd -d` accepts without a flag.
pub const WINDOW_LOG: u32 = 25;

/// Directories a test asked to be treated as homes, so its archives land in
/// its own directory and not in the developer's.
static TEST_HOMES: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());

/// Treat `dir` as somebody's home from now on. For tests.
pub fn add_test_home(dir: &Path) {
    if let Ok(mut homes) = TEST_HOMES.write() {
        homes.push(dir.to_path_buf());
    }
}

/// The archive directory of whoever's home `path` is in.
pub fn root_for(path: &Path) -> PathBuf {
    if let Ok(homes) = TEST_HOMES.read()
        && let Some(home) = homes.iter().find(|home| path.starts_with(home))
    {
        return home.join(ROOT);
    }
    paths::OTHER_HOMES
        .iter()
        .find(|other| path.starts_with(&other.home))
        .map_or(&*paths::HOME, |other| &other.home)
        .join(ROOT)
}

/// `path` with its symlinks followed, as far as it still exists: Claude Code
/// may have removed the session's directory, or the whole project's.
fn resolve(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|dir| {
            let real = std::fs::canonicalize(dir).ok()?;
            Some(match path.strip_prefix(dir) {
                Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
                _ => real,
            })
        })
        .unwrap_or_else(|| path.to_path_buf())
}

/// Where the archives of what is in `dir` are, for a project's directory or
/// the projects root.
///
/// ponytail: remembered for the life of the process, since every walk asks it
/// for every session. A `~/.claude` symlinked somewhere else meanwhile is seen
/// at the next start.
fn mirror(dir: &Path) -> PathBuf {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, PathBuf>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Ok(known) = KNOWN.lock()
        && let Some(found) = known.get(dir)
    {
        return found.clone();
    }
    let real = resolve(dir);
    let found = root_for(dir).join(real.strip_prefix("/").unwrap_or(&real));
    if let Ok(mut known) = KNOWN.lock() {
        known.insert(dir.to_path_buf(), found.clone());
    }
    found
}

/// The directory of the session whose conversation `path` is, if it is one.
fn conversation(path: &Path) -> Option<&Path> {
    let dir = Path::new(path.to_str()?.strip_suffix(".jsonl")?);
    is_session(dir).then_some(dir)
}

/// A subagent file's session directory, and its path below that. `None` for
/// every other file, which with [`conversation`] is what keeps a missing Codex
/// rollout from being looked for here.
fn split(path: &Path) -> Option<(&Path, &Path)> {
    let session = path
        .ancestors()
        .filter(|dir| dir.file_name().is_some_and(|n| n == "subagents"))
        .filter_map(Path::parent)
        .find(|dir| is_session(dir))?;
    Some((session, path.strip_prefix(session).ok()?))
}

fn is_session(dir: &Path) -> bool {
    dir.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(paths::is_full_uuid)
}

fn with_suffix(path: PathBuf, suffix: &str) -> PathBuf {
    let mut name = path.into_os_string();
    name.push(suffix);
    name.into()
}

/// Where the archives of the session in `dir` are, one file each.
fn session_mirror(dir: &Path) -> Option<PathBuf> {
    Some(mirror(dir.parent()?).join(dir.file_name()?))
}

/// Where `path`'s own archive is or would be.
pub fn single(path: &Path) -> Option<PathBuf> {
    if let Some(dir) = conversation(path) {
        return Some(with_suffix(session_mirror(dir)?, ".jsonl.zst"));
    }
    let (session, member) = split(path)?;
    Some(with_suffix(session_mirror(session)?.join(member), ZST))
}

/// The directory of the session `path` is the conversation or a subagent's file
/// of.
pub fn session_of(path: &Path) -> Option<&Path> {
    conversation(path).or_else(|| split(path).map(|(session, _)| session))
}

/// What a conversation's row takes from the end of its transcript, kept beside
/// the archive: its end is only reached by decompressing all of it, which every
/// start of cctop would do for every conversation there ever was.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Row {
    pub title: Option<String>,
    pub last_active: String,
}

/// Where the [`Row`] of the conversation at `main` is or would be.
pub fn row_of(main: &Path) -> Option<PathBuf> {
    Some(with_suffix(
        session_mirror(conversation(main)?)?,
        ".row.json",
    ))
}

/// The [`Row`] kept for `main`. Without one a row has a plainer title.
pub fn row(main: &Path) -> Option<Row> {
    serde_json::from_slice(&std::fs::read(row_of(main)?).ok()?).ok()
}

/// Where the pack of the session in `dir` is or would be.
pub fn pack_of(dir: &Path) -> Option<PathBuf> {
    Some(with_suffix(session_mirror(dir)?, PACK))
}

/// One file in a pack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    /// Below the session's directory: `subagents/agent-x.jsonl`.
    pub path: String,
    pub size: u64,
    pub mtime_ns: u64,
    pub mode: u32,
    pub sha256: String,
    /// Where its bytes start in the uncompressed tar, counted from the end of
    /// the index, whose own length is not known until this is.
    pub at: u64,
}

impl Member {
    pub fn mtime(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_nanos(self.mtime_ns)
    }
}

/// What a pack says is in it.
#[derive(Debug)]
pub struct Index {
    pub members: Vec<Member>,
    /// Where the index ends in the uncompressed tar.
    pub base: u64,
}

type Decoder = zstd::Decoder<'static, BufReader<File>>;

fn decoder(path: &Path) -> io::Result<Decoder> {
    zstd::Decoder::new(File::open(path)?)
}

/// Which version of a file was read, so a pack rewritten meanwhile is noticed.
type Stamp = (SystemTime, u64);

fn stamp(path: &Path) -> io::Result<Stamp> {
    let meta = std::fs::metadata(path)?;
    Ok((meta.modified()?, meta.len()))
}

/// The index of the pack at `path`. It is the first thing in the file, so this
/// decompresses one block of it, once per version of the pack.
pub fn index(path: &Path) -> io::Result<Arc<Index>> {
    type Known = HashMap<PathBuf, (Stamp, Arc<Index>)>;
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let now = stamp(path)?;
    if let Ok(known) = KNOWN.lock()
        && let Some((then, index)) = known.get(path)
        && *then == now
    {
        return Ok(index.clone());
    }
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
    let mut archive = tar::Archive::new(decoder(path)?);
    let mut first = archive
        .entries()?
        .next()
        .ok_or_else(|| bad("the pack is empty"))??;
    if first.path()? != Path::new(INDEX) {
        return Err(bad("the pack has no index"));
    }
    let mut text = Vec::new();
    first.read_to_end(&mut text)?;
    let members: Vec<Member> = serde_json::from_slice(&text)?;
    // These become paths, to read and to restore to.
    let below = |m: &Member| {
        let mut parts = Path::new(&m.path).components();
        parts.next() == Some(Component::Normal("subagents".as_ref()))
            && parts.all(|part| matches!(part, Component::Normal(_)))
    };
    if !members.iter().all(below) {
        return Err(bad("the pack names files outside its session"));
    }
    let index = Arc::new(Index {
        members,
        base: first.raw_file_position() + padded(text.len() as u64),
    });
    if let Ok(mut known) = KNOWN.lock() {
        known.insert(path.to_path_buf(), (now, index.clone()));
    }
    Ok(index)
}

/// A tar member's size on tape: whole blocks of 512.
pub fn padded(size: u64) -> u64 {
    size.next_multiple_of(512)
}

/// A pack part-way through being read.
struct Cursor {
    pack: PathBuf,
    stamp: Stamp,
    at: u64,
    stream: Decoder,
}

thread_local! {
    /// Where the last member read from a pack on this thread ended.
    ///
    /// A tar has no way to its middle but through its beginning, and a session
    /// is read member by member: starting over for each would decompress a pack
    /// of three hundred agents a hundred and fifty times over. Per thread,
    /// because sessions are parsed in parallel and one slot would have them
    /// evict each other. Dropped after the last member, so what stays behind is
    /// one window for a thread that stopped half-way.
    static CURSOR: RefCell<Option<Cursor>> = const { RefCell::new(None) };
}

struct MemberReader {
    cursor: Option<Cursor>,
    left: u64,
    last: bool,
}

impl Read for MemberReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(cursor) = self.cursor.as_mut() else {
            return Ok(0);
        };
        let want = buf
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        if want == 0 {
            return Ok(0);
        }
        let n = cursor.stream.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        cursor.at += n as u64;
        self.left -= n as u64;
        Ok(n)
    }
}

impl Drop for MemberReader {
    fn drop(&mut self) {
        if self.left == 0 && !self.last {
            let cursor = self.cursor.take();
            let _ = CURSOR.try_with(|slot| slot.replace(cursor));
        }
    }
}

/// Read the member called `name` out of `pack`.
pub fn open_member(pack: &Path, name: &str) -> io::Result<impl Read + use<>> {
    let index = index(pack)?;
    let n = index
        .members
        .iter()
        .position(|m| m.path == name)
        .ok_or(io::ErrorKind::NotFound)?;
    let start = index.base + index.members[n].at;
    let stamp = stamp(pack)?;
    let kept = CURSOR
        .with(RefCell::take)
        .filter(|c| c.pack == pack && c.stamp == stamp && c.at <= start);
    let mut cursor = match kept {
        Some(cursor) => cursor,
        None => Cursor {
            pack: pack.to_path_buf(),
            stamp,
            at: 0,
            stream: decoder(pack)?,
        },
    };
    let skip = start - cursor.at;
    if io::copy(&mut (&mut cursor.stream).take(skip), &mut io::sink())? != skip {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    cursor.at = start;
    Ok(MemberReader {
        cursor: Some(cursor),
        left: index.members[n].size,
        last: n + 1 == index.members.len(),
    })
}

/// The pack `path` would be in, and its name there.
fn in_pack(path: &Path) -> Option<(PathBuf, &str)> {
    let (session, member) = split(path)?;
    Some((pack_of(session)?, member.to_str()?))
}

/// What `path`'s pack says about it, if it is in one.
pub fn member(path: &Path) -> Option<Member> {
    let (pack, name) = in_pack(path)?;
    let index = index(&pack).ok()?;
    index.members.iter().find(|m| m.path == name).cloned()
}

/// Whether the archive has `path`, whether or not the file itself is still
/// there.
pub fn archived(path: &Path) -> bool {
    single(path).is_some_and(|s| s.is_file()) || member(path).is_some()
}

/// Read what the archive has of `path`, whether or not the file itself is
/// still there.
pub fn open_archived(path: &Path) -> io::Result<Box<dyn Read>> {
    let single = single(path).ok_or(io::ErrorKind::NotFound)?;
    match decoder(&single) {
        Ok(stream) => return Ok(Box::new(stream)),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        Err(_) => {}
    }
    let (pack, name) = in_pack(path).ok_or(io::ErrorKind::NotFound)?;
    Ok(Box::new(open_member(&pack, name)?))
}

/// Open the file at `path` for reading, from the archive if it was archived.
///
/// The file itself first, always: with both there, it is the one its agent
/// writes to.
pub fn open(path: &Path) -> io::Result<Box<dyn Read>> {
    let gone = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    match File::open(path) {
        Err(e) if gone(&e) => {}
        opened => return Ok(Box::new(opened?)),
    }
    match open_archived(path) {
        // A restore puts the file back before it takes the archive away, so
        // one that finished between the two looks above is found by a third.
        Err(e) if gone(&e) => Ok(Box::new(File::open(path)?)),
        opened => opened,
    }
}

/// [`std::fs::read_to_string`], through [`open`].
pub fn read_to_string(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    open(path)?.read_to_string(&mut text)?;
    Ok(text)
}

/// The size a zstd file says it decompresses to.
pub fn content_size(path: &Path) -> io::Result<u64> {
    // The longest a frame header gets.
    let mut head = Vec::with_capacity(18);
    File::open(path)?.take(18).read_to_end(&mut head)?;
    zstd::zstd_safe::get_frame_content_size(&head)
        .ok()
        .flatten()
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// When the archived original of `path` was last written. The archive keeps it,
/// so a cache keyed on it survives the archiving.
pub fn modified(path: &Path) -> Option<SystemTime> {
    if let Ok(meta) = std::fs::metadata(single(path)?) {
        return meta.modified().ok();
    }
    Some(member(path)?.mtime())
}

/// The mtime and size of the file at `path`, or of the one the archive holds.
pub fn stat(path: &Path) -> Option<(SystemTime, u64)> {
    if let Ok(meta) = std::fs::metadata(path) {
        return Some((meta.modified().ok()?, meta.len()));
    }
    let size = match content_size(&single(path)?) {
        Ok(size) => size,
        Err(_) => member(path)?.size,
    };
    Some((modified(path)?, size))
}

/// The archived transcripts of the session in `dir`, by the paths they had.
pub fn transcripts(dir: &Path) -> Vec<PathBuf> {
    if !is_session(dir) {
        return Vec::new();
    }
    let Some(mirror) = session_mirror(dir) else {
        return Vec::new();
    };
    let mut found = BTreeSet::new();
    let mut take = |below: PathBuf| {
        for name in paths::list_dir(&mirror.join(&below)) {
            if let Some(name) = name.strip_suffix(ZST).filter(|n| n.ends_with(".jsonl")) {
                found.insert(dir.join(&below).join(name));
            }
        }
    };
    let workflows = Path::new("subagents").join("workflows");
    take("subagents".into());
    for run in paths::list_dir(&mirror.join(&workflows)) {
        take(workflows.join(run));
    }
    // ponytail: a pack that cannot be read is no transcripts here rather than
    // an error; the dry run of `cctop archive` is what names it.
    if let Some(index) = pack_of(dir).and_then(|pack| index(&pack).ok()) {
        let transcripts = index.members.iter().filter(|m| m.path.ends_with(".jsonl"));
        found.extend(transcripts.map(|m| dir.join(&m.path)));
    }
    found.into_iter().collect()
}

/// Whether the conversation at `main` is only in the archive.
pub fn is_archived(main: &Path) -> bool {
    !main.exists() && conversation(main).is_some() && archived(main)
}

/// Whether the conversation at `main` is gone, from the archive too, and its
/// subagents are archived.
pub fn is_leftover(main: &Path) -> bool {
    !main.exists() && !archived(main) && !transcripts(&main.with_extension("")).is_empty()
}

/// Every conversation under a projects root that the archive has something of,
/// by the path its transcript had.
fn known(root: &Path) -> BTreeSet<PathBuf> {
    let archived = mirror(root);
    let mut mains = BTreeSet::new();
    for project in paths::list_dir(&archived) {
        for entry in paths::list_dir(&archived.join(&project)) {
            let id = [PACK, ".jsonl.zst"]
                .iter()
                .find_map(|end| entry.strip_suffix(end))
                .unwrap_or(&entry);
            if paths::is_full_uuid(id) {
                mains.insert(root.join(&project).join(format!("{id}.jsonl")));
            }
        }
    }
    mains
}

/// Those that are only in the archive.
pub fn conversations(root: &Path) -> Vec<PathBuf> {
    let mut mains = known(root);
    mains.retain(|main| is_archived(main));
    mains.into_iter().collect()
}

/// Those of which only subagents are left, in the archive: [`is_leftover`].
pub fn leftovers(root: &Path) -> Vec<PathBuf> {
    let mut mains = known(root);
    mains.retain(|main| is_leftover(main));
    mains.into_iter().collect()
}
