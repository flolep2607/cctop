//! Self-update against the project's GitHub releases.
//!
//! A downloaded binary has no package manager behind it, so without this it
//! stays on whatever version it was fetched at. Installs that *do* have a
//! package manager (`cargo install`, a distro package) must not be overwritten
//! behind the manager's back — that refusal is absolute and is checked before
//! anything else. A cargo *build output* (`target/<profile>/cctop`) is refused
//! on the same grounds: cargo's fingerprint sits beside the binary and would
//! go on reporting the swapped file as the build it produced, so the update
//! would land and `cargo build` would never put the real one back.
//!
//! For an install cctop does own, it updates itself as the interactive UI
//! starts, when the hourly check has *already* found a newer version. That is a
//! change of position: this module used to replace the binary only on an
//! explicit `--update`, on the grounds that a program should not swap itself out
//! from under someone. What moved the argument is where the swap happens. At
//! startup there is no pty open, no agent hosted and no pane to lose, so the new
//! binary can be exec'd in place of the old one and the session that follows is
//! simply the new version — which is not true of any later moment, and is why
//! this is a startup-only path and not a background one.
//!
//! It stays out of the way of everything else: no non-interactive mode reaches
//! it, the version it acts on is the cached one so nothing is waited for to
//! discover it, and every failure falls through to launching the version already
//! installed. `--no-auto-update` skips it for one run, and turning it off in the
//! UI's preferences skips it for good.

use crate::config;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

const RELEASES_URL: &str = "https://api.github.com/repos/flolep2607/cctop/releases/latest";
/// Every release, newest first, for the notes an update prints.
///
/// A page of thirty covers any jump anyone will make in practice — cctop has not
/// published thirty versions in the life of an install that still runs — and
/// asking for more would cost a second request to say the same thing.
const RELEASE_LIST_URL: &str = "https://api.github.com/repos/flolep2607/cctop/releases?per_page=30";
/// GitHub rejects API requests without one.
/// How long a release check stays good for.
///
/// An hour, which is far cheaper than it sounds: the check is one unauthenticated
/// call to GitHub's releases API, the cache file lives in `CACHE_DIR` and is
/// shared by every cctop on the machine, and unauthenticated GitHub allows 60
/// requests an hour per IP — so this spends about 2% of that budget. Hourly is
/// the difference between hearing about a release the day after it lands and
/// hearing about it while it is still the thing that was just fixed.
const CHECK_MAX_AGE_SECS: u64 = 60 * 60;

/// The version of the cctop binary, which `main` hands over before anything else.
///
/// Not this crate's `CARGO_PKG_VERSION`: since each internal crate carries its
/// own version (#137), cctop-core is usually behind the release. 0.32.1 shipped
/// with cctop-core 0.31.0, so a release read its own version as the previous one,
/// saw itself "out", and updated on every start, forever. The fallback is for
/// tests and for code that runs without `main` (a library caller), where there is
/// no binary to ask.
static VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Record the binary's version. Called once, first thing in `main`.
pub fn set_version(version: &'static str) {
    let _ = VERSION.set(version);
}

pub fn current_version() -> &'static str {
    VERSION.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// What cctop calls itself to GitHub and other services, which reject requests
/// without one: the binary's version, for the same reason as [`current_version`].
pub fn user_agent() -> String {
    format!("cctop/{}", current_version())
}

/// The commit this build was made from, or empty when the build could not tell
/// (see `commit` in `build.rs`). Beside the version because the build script
/// that knows it runs for this code, not for the help page that shows it.
pub fn current_commit() -> &'static str {
    env!("CCTOP_COMMIT")
}

/// The release archive built for the running platform.
///
/// Releases are cut for a fixed set of targets, so this maps to one of those
/// rather than reporting the exact triple the binary was compiled for: a
/// `linux-gnu` build is served the static musl archive, which runs anywhere.
fn asset_target() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
    /// The notes GitHub holds for the release. Absent on a release published
    /// without any, which is why this is not simply a `String`.
    #[serde(default)]
    body: Option<String>,
}

impl Release {
    /// The version this release is of, without the tag's `v`.
    fn version(&self) -> &str {
        self.tag_name.trim_start_matches('v')
    }
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Serialize, Deserialize)]
struct CheckCache {
    checked_at: u64,
    latest: String,
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .user_agent(user_agent())
        .build()
        .into()
}

/// GET a GitHub API URL and return its body, saying plainly when the answer was
/// the rate limit rather than leaving a bare `http status: 403`.
fn github_get(url: &str) -> Result<String> {
    let mut response = agent()
        .get(url)
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .context("could not reach GitHub")?;
    let status = response.status().as_u16();
    if status != 200 {
        let header = |name| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let remaining = header("x-ratelimit-remaining");
        let reset = header("x-ratelimit-reset").and_then(|r| r.parse().ok());
        anyhow::bail!(refusal(
            status,
            remaining.as_deref(),
            reset,
            crate::util::now_secs()
        ));
    }
    response
        .body_mut()
        .read_to_string()
        .context("could not read GitHub's response")
}

fn refusal(status: u16, remaining: Option<&str>, reset: Option<u64>, now: u64) -> String {
    if matches!(status, 403 | 429) && remaining == Some("0") {
        let wait = reset.map_or(String::new(), |r| {
            format!(
                " for about {} min",
                r.saturating_sub(now).div_ceil(60).max(1)
            )
        });
        return format!(
            "GitHub's API limit for this address is used up{wait}. \
             Try again then."
        );
    }
    format!("GitHub answered http status {status}")
}

/// Compare dotted numeric versions. Anything unparseable sorts as zero, so a
/// malformed tag can never masquerade as an upgrade.
pub(crate) fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            // Drop any pre-release or build suffix before comparing.
            .split(['-', '+'])
            .next()
            .unwrap_or_default()
            .split('.')
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    }
    let (a, b) = (parts(candidate), parts(current));
    let len = a.len().max(b.len());
    for i in 0..len {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

fn fetch_latest() -> Result<Release> {
    // When both fail, GitHub's reason is the one worth reading.
    let text =
        github_get(RELEASES_URL).or_else(|api| github_get(MIRROR_LATEST).map_err(|_| api))?;
    serde_json::from_str(&text).context("could not parse the release response")
}

/// GitHub's latest release as the release workflow last pushed it to a Worker
/// (`worker/` in the repository), asked only when the API itself refuses.
///
/// The API allows sixty unauthenticated calls an hour per address, and an
/// updater shares its address with everything else behind the same NAT; the
/// Worker never asks GitHub, so it has no such limit. GitHub stays first
/// because it is the source: the copy is only as fresh as its last push.
const MIRROR_LATEST: &str = "https://cctop-releases.ecorsiste.workers.dev/releases/latest";
/// [`RELEASE_LIST_URL`]'s page on the same Worker, cut to tag and notes, which
/// is all [`show_changes`] reads: the update that just hit the rate limit
/// would otherwise print a link instead of what it brought.
const MIRROR_LIST: &str = "https://cctop-releases.ecorsiste.workers.dev/releases";
/// Where the same Worker keeps each recent release's files, at
/// `<this>/<tag>/<asset name>`: a URL derived from what the release JSON
/// already names, so the copy of that JSON in KV can stay GitHub's own,
/// download links and all, and either copy of it leads to either copy of
/// the files.
const MIRROR_ASSETS: &str = "https://cctop-releases.ecorsiste.workers.dev/assets";

/// The ed25519 key the release workflow signs archives with, as base64 of its
/// 32 raw bytes; `tools/release-key.sh` makes the pair, puts the private half
/// in the `RELEASE_SIGNING_KEY` secret and prints this half.
///
/// Empty, nothing would be verified and the mirror's archives would never be
/// installed (see [`fetch_archive`]); set, as it has been since 2026-10-14,
/// the release workflow refuses to publish a release it cannot sign
/// with a key this source trusts, so no binary that carries a key is ever
/// offered a release without a signature.
const RELEASE_PUBLIC_KEY: &str = "2jAYv8fEMNScPRcA2tMDJKFADuDmvyW08dy2onhpHjQ=";

/// The second key every binary trusts, whose private half never goes near CI:
/// it is kept offline by a maintainer and signs nothing in the normal course.
///
/// It is there so the primary can be replaced. A binary refuses a release
/// signed by any key it does not carry, so with one key a primary that leaked
/// would stay trusted by every installed cctop for good, and one that was lost
/// would leave them unable to update at all. With two, the way out is a
/// release whose source trusts a new primary and this backup — and not the old
/// primary — signed with this backup (`tools/release-key.sh
/// --sign-with-backup`): every installed binary accepts it, and every binary
/// it installs has dropped the old key. A backup that is itself used is
/// replaced the same way, from the new primary, in the release after.
const RELEASE_BACKUP_KEY: &str = "koQR1/ymr3u5wDk+ub+pJiJhfZf1tB61pgo6IpDbMG0=";

/// Every key a release archive may be signed with: a signature by any one of
/// them is accepted (see [`verify`]).
const RELEASE_KEYS: [&str; 2] = [RELEASE_PUBLIC_KEY, RELEASE_BACKUP_KEY];

/// [`RELEASE_KEYS`] decoded, leaving out a placeholder; empty, nothing is
/// checked.
fn release_keys() -> Vec<Vec<u8>> {
    use base64::Engine;
    RELEASE_KEYS
        .iter()
        .filter(|key| !key.is_empty())
        .map(|key| {
            let key = base64::engine::general_purpose::STANDARD
                .decode(key)
                .expect("a release key is base64");
            assert_eq!(key.len(), 32, "a release key is an ed25519 key");
            key
        })
        .collect()
}

/// Newest published version, refreshed at most once an hour.
///
/// Returns the cached answer without touching the network when it is fresh, so
/// this is cheap to call on every start. Failures are silent: a monitor that
/// cannot reach GitHub should still run.
pub fn cached_latest_version() -> Option<String> {
    latest_checked(
        &config::CACHE_DIR.join("update-check.json"),
        asset_target(),
        fetch_latest,
    )
}

/// [`cached_latest_version`] with the cache file, the platform and the network
/// handed in, so a test can stand in for all three.
///
/// A release with nothing built for `target` is not an answer yet, and is
/// neither returned nor cached. The workflow publishes a release only once its
/// archives are attached, but v0.31.0 went out seven minutes before them, and
/// every cctop that looked in that window was told of a version it could not
/// fetch — then failed to, on screen, at startup. Caching that would have held
/// the half-made answer for the hour; leaving it uncached asks again next start.
fn latest_checked(
    path: &Path,
    target: Option<&str>,
    fetch: impl FnOnce() -> Result<Release>,
) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(path)
        && let Ok(cache) = serde_json::from_str::<CheckCache>(&text)
        && crate::util::now_secs().saturating_sub(cache.checked_at) < CHECK_MAX_AGE_SECS
    {
        return Some(cache.latest);
    }

    let release = fetch().ok()?;
    if let Some(target) = target
        && archive(&release, target).is_none()
    {
        return None;
    }
    let latest = release.version().to_string();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(&CheckCache {
        checked_at: crate::util::now_secs(),
        latest: latest.clone(),
    }) {
        let _ = std::fs::write(path, text);
    }
    Some(latest)
}

/// The release's archive for `target`, which is absent while the workflow is
/// still building it.
fn archive<'a>(release: &'a Release, target: &str) -> Option<&'a Asset> {
    release
        .assets
        .iter()
        // The checksum sidecars share the archive's prefix, so match on the
        // archive extensions rather than on the target alone.
        .find(|a| a.name.contains(target) && a.name.ends_with(".tar.gz"))
}

/// The newer version the last check found, however long ago that was, without
/// asking anyone.
///
/// Any age, because startup is the only caller and an hour-old answer is the
/// usual one there: someone who starts cctop once a day would never be updated
/// by a fresh one. An old answer costs nothing, since what is installed is
/// whatever is newest when it is fetched.
fn known_update(path: &Path) -> Option<String> {
    let cache: CheckCache = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    is_newer(&cache.latest, current_version()).then_some(cache.latest)
}

/// The newer version available, or `None` when already current.
pub fn available_update() -> Option<String> {
    let latest = cached_latest_version()?;
    is_newer(&latest, current_version()).then_some(latest)
}

/// Pull the `cctop` executable out of a release archive.
///
/// Only the executable is taken, and only by exact file name: an archive is
/// attacker-controlled input in the general case, and honouring arbitrary paths
/// inside one is how extraction escapes its destination directory.
fn unpack(archive: &[u8], into: &Path) -> Result<PathBuf> {
    let binary_name = "cctop";
    let out = into.join(binary_name);

    let decoder = flate2::read::GzDecoder::new(archive);
    let mut tar = tar::Archive::new(decoder);
    for entry in tar
        .entries()
        .context("release archive is not a valid tar")?
    {
        let mut entry = entry?;
        let is_binary = entry.path()?.file_name().is_some_and(|n| n == binary_name);
        if is_binary {
            let mut file = std::fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut file)?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?;
            return Ok(out);
        }
    }
    bail!("the release archive contains no {binary_name}")
}

/// The releases between the version being left behind and the one arriving.
///
/// Ascending, because the reader is walking forward in time: someone four
/// versions behind wants to read what happened in order, not newest-first the
/// way the API returns it. `from` is exclusive and `to` inclusive — the version
/// you were on is not news, and the one you just got is the whole point.
fn selected<'a>(releases: &'a [Release], from: &str, to: &str) -> Vec<&'a Release> {
    let mut picked: Vec<&Release> = releases
        .iter()
        .filter(|r| is_newer(r.version(), from))
        .filter(|r| !is_newer(r.version(), to))
        .collect();
    picked.sort_by(|a, b| match is_newer(a.version(), b.version()) {
        true => std::cmp::Ordering::Greater,
        false => std::cmp::Ordering::Less,
    });
    picked
}

/// `body` without its HTML comments.
///
/// GitHub's generated notes open with one — `<!-- Release notes generated
/// using configuration in .github/release.yml at v0.36.3 -->` — which the
/// release page hides and a terminal does not. While the notes were only the
/// generated list it was the first line and harmless; with a paragraph written
/// above it, it printed as a bullet of its own. An unclosed comment hides the
/// rest, as it would on the page.
fn without_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = match rest[start..].find("-->") {
            Some(end) => &rest[start + end + 3..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// A release body reduced to lines worth printing in a terminal.
///
/// GitHub's generated notes are markdown written for a web page: a `What's
/// Changed` heading, one bullet per pull request with its author and URL
/// trailing behind the title, and a compare link at the end. The title is the
/// part that says what changed; the rest is chrome that costs a terminal three
/// lines to say nothing. Prose bodies — a release that wrote its own notes —
/// come through as their own paragraphs, since there is nothing to strip.
fn bullets(body: &str) -> Vec<String> {
    let body = without_comments(body);
    let mut items: Vec<String> = Vec::new();
    let mut current: Option<String> = None;
    for line in body.lines().map(str::trim) {
        // A blank line ends whatever was being collected: it is the only thing
        // in markdown that reliably separates one thought from the next.
        if line.is_empty() {
            items.extend(current.take());
            continue;
        }
        // Headings and the trailing compare link: structure for a page that has
        // other things on it, and this listing is already under a version.
        if line.starts_with('#') || line.starts_with("**Full Changelog**") {
            items.extend(current.take());
            continue;
        }
        match line.starts_with(['*', '-', '•']) {
            true => {
                items.extend(current.take());
                current = Some(line.trim_start_matches(['*', '-', '•', ' ']).to_string());
            }
            // A line that is not a bullet continues the one before it. Release
            // prose is hard-wrapped in the commit it came from, so without this
            // a paragraph arrives as one bullet per line of the file it was
            // typed into.
            false => match current.as_mut() {
                Some(item) => {
                    item.push(' ');
                    item.push_str(line);
                }
                None => current = Some(line.to_string()),
            },
        }
    }
    items.extend(current);
    items
        .into_iter()
        // "…title by @someone in https://github.com/…/pull/6" — the attribution
        // is on the release page for anyone who wants it.
        .map(|item| {
            item.split(" by @")
                .next()
                .unwrap_or(&item)
                .trim()
                .to_string()
        })
        .map(|item| item.replace("**", ""))
        // "release 0.7.3: what it fixed" — the version is the heading this line
        // is printed under, so saying it again spends the width twice.
        .map(|item| strip_release_prefix(&item))
        .filter(|item| !item.is_empty())
        .collect()
}

/// `release 0.7.3: the rest`, or `0.7.0: the rest`, without the part the heading
/// above it already said.
///
/// Both shapes appear in this project's own history, because the line comes from
/// a pull request title and those were written for a list that had no version
/// beside them. Stripped only when what is left still says something: a note
/// whose whole text is the version has nothing else to give.
fn strip_release_prefix(item: &str) -> String {
    let candidate = item.strip_prefix("release ").unwrap_or(item);
    let Some((version, rest)) = candidate.split_once(": ") else {
        return item.to_string();
    };
    let numeric = !version.is_empty()
        && version
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == 'v');
    match numeric && !rest.trim().is_empty() {
        true => rest.trim().to_string(),
        false => item.to_string(),
    }
}

/// `text` broken into lines that fit `width`, for printing under an indent.
///
/// Release prose arrives as a paragraph once the lines it was typed on have been
/// joined back together, and a paragraph printed into a terminal that wraps it
/// itself loses the indent on every line but the first.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        // A word longer than the whole width goes on its own line rather than
        // being broken: a URL is more useful whole than tidy.
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Print what changed between `from` and `to`.
///
/// Best effort by design, and called only after the binary has already been
/// replaced: the update has succeeded by this point, and failing it over notes
/// that are a nicety would be absurd. When they cannot be had, the release page
/// is one line and one click away instead.
fn show_changes(from: &str, to: &str) -> bool {
    if !is_newer(to, from) {
        return false;
    }
    let notes = fetch_release_list().map(|list| {
        selected(&list, from, to)
            .into_iter()
            .map(|r| {
                (
                    r.version().to_string(),
                    bullets(r.body.as_deref().unwrap_or_default()),
                )
            })
            .collect::<Vec<_>>()
    });
    let Ok(notes) = notes else {
        println!("Release notes: {RELEASE_PAGE}");
        return false;
    };
    if notes.iter().all(|(_, lines)| lines.is_empty()) {
        println!("Release notes: {RELEASE_PAGE}");
        return false;
    }
    // The terminal's width less the deepest indent these lines are printed at.
    let room = crossterm::terminal::size()
        .map(|(cols, _)| usize::from(cols))
        .unwrap_or(80)
        .clamp(40, 100)
        .saturating_sub(6);
    println!();
    println!("What changed since {from}:");
    for (version, lines) in &notes {
        // A version whose release carried no notes still earns its heading:
        // silence about it would read as though the jump skipped it.
        println!();
        println!("  {version}");
        match lines.is_empty() {
            true => println!("    (no notes published)"),
            false => {
                for line in lines {
                    let mut wrapped = wrap(line, room).into_iter();
                    if let Some(first) = wrapped.next() {
                        println!("    - {first}");
                    }
                    // Hanging indent, so a wrapped item still reads as one.
                    for rest in wrapped {
                        println!("      {rest}");
                    }
                }
            }
        }
    }
    println!();
    println!("Full notes: {RELEASE_PAGE}");
    true
}

/// Where the notes live in full, for anything this cannot summarise.
const RELEASE_PAGE: &str = "https://github.com/flolep2607/cctop/releases";

fn fetch_release_list() -> Result<Vec<Release>> {
    let text =
        github_get(RELEASE_LIST_URL).or_else(|api| github_get(MIRROR_LIST).map_err(|_| api))?;
    serde_json::from_str(&text).context("could not parse the release list")
}

pub fn run(force: bool) -> Result<()> {
    let current = current_version();
    // Before the network and before `force`, because this is not a check that a
    // newer release or a determined user can settle: the objection is to cctop
    // replacing the file at all, and it holds whatever the versions say.
    if managed_by_cargo() {
        // A terminal means there is someone to ask, and asking beats a paragraph
        // explaining what they should have typed instead. A pipe or a script gets
        // the explanation, since nothing there can answer.
        if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            return Err(cargo_managed());
        }
        let Some(latest) = fetch_latest().ok().map(|r| r.version().to_string()) else {
            return Err(cargo_managed());
        };
        if !is_newer(&latest, current) && !force {
            println!("Already on the newest version ({current}).");
            return Ok(());
        }
        let mut prefs = crate::cache::UiPrefs::load();
        // Asked for outright, so a "not now" from some earlier launch is not an
        // answer to this one.
        prefs.declined_update = None;
        offer_cargo_upgrade(&latest, &mut prefs);
        return Ok(());
    }
    if built_by_cargo() {
        return Err(cargo_built());
    }
    let target =
        asset_target().ok_or_else(|| anyhow!("no release is published for this platform"))?;

    println!("Current version {current}; checking for updates…");
    let release = fetch_latest()?;
    let latest = release.tag_name.trim_start_matches('v');

    if !is_newer(latest, current) && !force {
        println!("Already on the newest version ({current}).");
        return Ok(());
    }
    if archive(&release, target).is_none() {
        println!("{}", not_ready(latest, target, current));
        return Ok(());
    }

    let exe = std::env::current_exe().ok();
    install(&release, target, current, staging_dir)?;
    if let Some(exe) = exe {
        record_install(latest, &exe);
    }
    Ok(())
}

/// What to say about a release whose archive for this platform is not up yet.
///
/// Not an error: the release is real and its binaries are minutes away, so the
/// honest answer is "soon", and the version already installed is fine until then.
fn not_ready(latest: &str, target: &str, current: &str) -> String {
    format!(
        "cctop {latest} is published, but its {target} binary is still being built; \
         staying on {current} — try again in a few minutes."
    )
}

/// Fetch the archive for `target` and put it in place of the running binary.
///
/// Shared by `--update` and the startup path, which differ only in how they
/// decided to be here — and in when they asked where the binary goes, which is
/// why `place` is handed in: `--update` asks now, the startup path has already
/// asked and passes the answer on rather than asking it a second time.
fn install(
    release: &Release,
    target: &str,
    current: &str,
    place: impl FnOnce() -> Result<Placement>,
) -> Result<bool> {
    let latest = release.version();
    let asset = archive(release, target)
        .ok_or_else(|| anyhow!("release {latest} has no archive for {target}"))?;

    // Claim the staging directory before downloading: whether the new binary can
    // be put in place is a permission question with an answer already available,
    // and finding out afterwards means having spent the download for nothing.
    // Root's placement is a directory only root can write, which the user agreed
    // to elevate for: the download still happens here, as them.
    let placement = place()?;

    println!("Downloading {}…", asset.name);
    let started = std::time::Instant::now();
    // Which source the archive came from, said once it has: the mirror is the
    // fast path, and an update that quietly fell back to GitHub is the only
    // sign the mirror is down.
    let served = std::cell::Cell::new("GitHub");
    let body = fetch_archive(release, asset, &release_keys(), &|url| {
        // The signature is a line of base64: no bar for that.
        match url.ends_with(SIGNATURE_SUFFIX) {
            true => fetch_small(url),
            false => {
                let body = download(url, DOWNLOAD_IDLE)?;
                served.set(match url.starts_with(MIRROR_ASSETS) {
                    true => "mirror",
                    false => "GitHub",
                });
                Ok(body)
            }
        }
    })?;
    println!(
        "✓ {} · {:.1}s{}",
        served.get(),
        started.elapsed().as_secs_f64(),
        match release_keys().is_empty() {
            true => "",
            false => " · signature ok",
        }
    );

    let staging = match placement {
        Placement::Beside(staging) => staging,
        Placement::ThroughSudo => {
            install_as_root(&body)?;
            crate::telemetry::record(crate::telemetry::Feature::Update);
            println!("Updated {current} -> {latest}.");
            return Ok(show_changes(current, latest));
        }
    };
    let new_binary = unpack(&body, staging.path())?;
    self_replace::self_replace(&new_binary).context("could not replace the running executable")?;
    crate::telemetry::record(crate::telemetry::Feature::Update);

    println!("Updated {current} -> {latest}.");
    // After the replace, so an install that worked is never held up by the
    // network call that only decorates it.
    Ok(show_changes(current, latest))
}

/// How long the archive may go without a byte arriving before the download
/// is given up on.
const DOWNLOAD_IDLE: std::time::Duration = std::time::Duration::from_secs(30);

/// The client for the archive itself.
///
/// Not [`agent`]: its fifteen seconds are for the whole call, which suits a
/// few kilobytes of release JSON and fails a several-megabyte archive on any
/// link slow enough to need more, however steadily it is arriving. So this
/// one bounds each step it can wait on — finding the host, connecting,
/// hearing the response start — and the body is bounded by silence rather
/// than by length: see [`read_with_progress`].
fn download_agent() -> ureq::Agent {
    let step = Some(std::time::Duration::from_secs(15));
    ureq::Agent::config_builder()
        .timeout_resolve(step)
        .timeout_connect(step)
        .timeout_send_request(step)
        .timeout_recv_response(Some(DOWNLOAD_IDLE))
        .user_agent(user_agent())
        .build()
        .into()
}

/// Fetch `url` whole, giving up only when nothing has arrived for `idle`.
fn download(url: &str, idle: std::time::Duration) -> Result<Vec<u8>> {
    let response = download_agent()
        .get(url)
        .call()
        .context("could not download the release archive")?;
    let total = response.body().content_length();
    read_with_progress(response.into_body().into_reader(), total, idle)
        .context("could not read the release archive")
}

/// A file of a few bytes, under [`agent`]'s overall deadline.
fn fetch_small(url: &str) -> Result<Vec<u8>> {
    let mut response = agent().get(url).call()?;
    Ok(response.body_mut().read_to_vec()?)
}

/// What a release archive's signature is called: the archive's name, plus this.
const SIGNATURE_SUFFIX: &str = ".sig";

/// The archive `asset` of `release`, from the mirror or else from GitHub,
/// checked against `keys` when there are any. `get` is the network.
///
/// The mirror ([`MIRROR_ASSETS`]) first, because it is the fast one: from New
/// Zealand GitHub's release downloads ran at half a megabyte a second where
/// the mirror, on Cloudflare's edge, served the same 18 MB archive in under a
/// second. GitHub when the mirror fails to serve a good copy for any reason —
/// down, not pushed yet, or a file that does not match its signature — since
/// GitHub is the source and the mirror only a copy of it.
///
/// Which one serves it does not decide whether it is trusted: the signature
/// does, checked the same way for both. The mirror is a Worker that anyone
/// holding its push token can write to, so a mirror file that fails the check
/// is passed over for GitHub's, and said so; GitHub's failing it is final, as
/// there is nowhere left to ask and an archive that does not match its
/// signature is not a network fault.
///
/// Without a key (the placeholder [`RELEASE_KEYS`], during rollout) GitHub's
/// archive is installed as it always was, on TLS alone, and the mirror is not
/// used at all: an unsigned file from it is exactly what the signature is
/// there to refuse.
fn fetch_archive(
    release: &Release,
    asset: &Asset,
    keys: &[Vec<u8>],
    get: &dyn Fn(&str) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let signature_name = format!("{}{SIGNATURE_SUFFIX}", asset.name);
    if keys.is_empty() {
        return get(&asset.browser_download_url);
    }
    let mirror = |name: &str| format!("{MIRROR_ASSETS}/{}/{name}", release.tag_name);
    let from_mirror = || -> Result<Vec<u8>> {
        let body = get(&mirror(&asset.name))?;
        let signature = get(&mirror(&signature_name))?;
        verify(keys, &body, &signature, "the mirror")?;
        Ok(body)
    };
    let mirror_failed = match from_mirror() {
        Ok(body) => return Ok(body),
        Err(mirror) => mirror,
    };
    eprintln!("The mirror did not serve it ({mirror_failed:#}); trying GitHub…");
    let from_github = || -> Result<Vec<u8>> {
        let body = get(&asset.browser_download_url)?;
        let signature = release
            .assets
            .iter()
            .find(|a| a.name == signature_name)
            .ok_or_else(|| anyhow!("release {} carries no signature", release.tag_name))?;
        let signature = get(&signature.browser_download_url)?;
        verify(keys, &body, &signature, "GitHub")?;
        Ok(body)
    };
    from_github().map_err(|github| {
        anyhow!("could not download the release archive: {github:#}; the mirror failed too: {mirror_failed:#}")
    })
}

/// Check `body` against `signature`, a line of base64 as the release workflow
/// writes it (`tools/sign-release.sh`): valid if any one of `keys` made it.
/// There is one signature per archive, not one per key, since only one key
/// signs a given release — the primary, or the backup when rotating.
fn verify(keys: &[Vec<u8>], body: &[u8], signature: &[u8], from: &str) -> Result<()> {
    use base64::Engine;
    let signature = base64::engine::general_purpose::STANDARD
        .decode(signature.trim_ascii())
        .ok();
    let valid = signature.is_some_and(|s| {
        keys.iter().any(|key| {
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
                .verify(body, &s)
                .is_ok()
        })
    });
    match valid {
        true => Ok(()),
        false => bail!(
            "the archive from {from} does not match its signature; not installing it. \
             Report it at https://github.com/flolep2607/cctop/issues"
        ),
    }
}

/// Read the whole archive, drawing a bar on stderr as it arrives, and fail
/// once `idle` passes without a byte.
///
/// A release is several megabytes, and over a slow link the line that says it
/// is downloading was all there was to look at for long enough to wonder
/// whether anything was happening. The bar is drawn only on a terminal: piped,
/// the carriage returns would be noise in a log.
///
/// The reads happen on a thread of their own because a blocking read has no
/// timeout of its own to give: the HTTP client offers one for the whole body
/// or none. Waiting on the thread's chunks is what lets silence be measured.
/// A read still blocked when the wait gives up is left behind, and goes with
/// the process.
fn read_with_progress(
    mut reader: impl Read + Send + 'static,
    total: Option<u64>,
    idle: std::time::Duration,
) -> std::io::Result<Vec<u8>> {
    use std::io::{IsTerminal, Write};
    use std::sync::mpsc::{RecvTimeoutError, sync_channel};
    let (tx, rx) = sync_channel::<std::io::Result<Vec<u8>>>(4);
    std::thread::spawn(move || {
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let read = match reader.read(&mut chunk) {
                Ok(0) => return,
                Ok(n) => Ok(chunk[..n].to_vec()),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => Err(e),
            };
            let failed = read.is_err();
            // The receiver is gone once the download was given up on.
            if tx.send(read).is_err() || failed {
                return;
            }
        }
    });

    let draw = std::io::stderr().is_terminal();
    let mut body = Vec::with_capacity(total.unwrap_or(0).min(64 << 20) as usize);
    let mut drawn = None;
    let finish = |drawn: &Option<String>| {
        if drawn.is_some() {
            eprintln!();
        }
    };
    loop {
        match rx.recv_timeout(idle) {
            Ok(Ok(bytes)) => body.extend_from_slice(&bytes),
            Ok(Err(e)) => {
                finish(&drawn);
                return Err(e);
            }
            // The reader returned at the end of the body.
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                finish(&drawn);
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!(
                        "nothing arrived for {}s, {} bytes in",
                        idle.as_secs(),
                        body.len()
                    ),
                ));
            }
        }
        if draw {
            let line = progress_line(body.len() as u64, total);
            // Redrawn only when it reads differently, not once per chunk.
            if drawn.as_ref() != Some(&line) {
                eprint!("\r{line}");
                let _ = std::io::stderr().flush();
                drawn = Some(line);
            }
        }
    }
    finish(&drawn);
    Ok(body)
}

/// `[██████░░░░░░░░░░░░░░]  31%  2.1/6.8 MB`, or just the megabytes so far
/// when the server did not say how many there are.
fn progress_line(done: u64, total: Option<u64>) -> String {
    const WIDTH: u64 = 30;
    let mb = |b: u64| b as f64 / 1_000_000.0;
    match total.filter(|&t| t > 0) {
        Some(total) => {
            let done = done.min(total);
            let filled = (done * WIDTH / total) as usize;
            format!(
                "[{}{}] {:>3}%  {:.1}/{:.1} MB",
                "█".repeat(filled),
                "░".repeat(WIDTH as usize - filled),
                done * 100 / total,
                mb(done),
                mb(total)
            )
        }
        None => format!("{:.1} MB", mb(done)),
    }
}

/// Set on the process that replaces this one, so the new binary knows it has
/// just arrived and does not go looking for another update.
///
/// The version comparison would stop it anyway — the cache names a release the
/// new binary now *is* — but a self-replacing program that re-execs itself is
/// one bad comparison away from doing it forever, and the guard costs a string.
const JUST_UPDATED: &str = "CCTOP_JUST_UPDATED";

/// Whether this process is the one that a startup update exec'd into.
pub fn just_updated() -> bool {
    std::env::var_os(JUST_UPDATED).is_some()
}

/// The version to update to at startup, if any.
///
/// Split out so the refusals are a thing that can be tested rather than a thing
/// that can be reordered. Whether cargo owns the binary is deliberately not one
/// of them: that decides *how* to update, not whether — see
/// [`offer_cargo_upgrade`].
fn wanted(enabled: bool, just_updated: bool, latest: Option<String>) -> Option<String> {
    if !enabled || just_updated {
        return None;
    }
    latest
}

/// How the new binary is started: the same arguments this run was given, plus
/// the marker that stops it updating again.
///
/// The arguments matter more than they look. A `cctop --host box --plan max` that
/// came back as a bare `cctop` would be a different program than the one asked
/// for, and the user would have no reason to connect the difference to an update
/// they never asked about.
fn relaunch_command(
    exe: std::path::PathBuf,
    args: Vec<std::ffi::OsString>,
) -> std::process::Command {
    let mut command = std::process::Command::new(exe);
    command.args(args).env(JUST_UPDATED, "1");
    command
}

/// Update before the UI opens, if the check already knows there is something to
/// update to.
///
/// Returns only when the run should continue as the version already installed —
/// on success it does not return at all, having exec'd the new binary in place
/// of this process. See the module docs for why startup is the one moment that
/// is safe to do that.
///
/// Every reason not to act is silent. This is a convenience on the way to
/// something the user actually asked for, and a paragraph about a release that
/// could not be fetched, printed before every launch, would be worse than the
/// old version they are about to keep using.
pub fn auto_at_startup(enabled: bool, prefs: &mut crate::cache::UiPrefs) {
    // The cached answer alone, never `available_update`: that one asks GitHub
    // when the answer has aged, and on a network that swallows packets it held
    // the first frame back for thirty seconds on every launch. The UI's own
    // thread refreshes the file for the next start.
    let known = known_update(&config::CACHE_DIR.join("update-check.json"));
    let Some(latest) = wanted(enabled, just_updated(), known) else {
        return;
    };
    // cargo's binary is cargo's to replace, so it is asked about rather than
    // taken.
    if managed_by_cargo() {
        offer_cargo_upgrade(&latest, prefs);
        return;
    }
    // A build output is cargo's in a quieter way than an install: no `cargo
    // install --list` to contradict, but a fingerprint beside the binary that
    // would go on reporting whatever was swapped in as the build it produced —
    // so the update would land and `cargo build` would never repair the tree.
    // Silent like the other refusals here: the release belongs in an install,
    // not a target directory.
    if built_by_cargo() {
        return;
    }
    let Some(target) = asset_target() else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let current = current_version();
    let marker = config::CACHE_DIR.join(INSTALLED_FILE);
    // The guard against doing this forever. Installing `latest` here once
    // already, and still being `current`, means the file at this path is not
    // what runs — so a second install would land exactly where the first did and
    // change nothing, at the cost of a download (and perhaps a sudo prompt) on
    // every launch. Said every time rather than once: it is a broken state, and
    // a line on each start is what gets it reported.
    if already_installed(read_installed(&marker), &latest, &exe) {
        note(&format!(
            "not installing {latest} again at {}: it was installed there, yet {current} is what started",
            exe.display()
        ));
        eprintln!(
            "cctop {latest} was already installed at {}, but {current} is what started; not \
             installing it again. `cctop --update` retries, and `cctop --version` shows which \
             one runs.",
            exe.display()
        );
        return;
    }
    let declined = prefs.declined_update.as_deref() == Some(latest.as_str());
    let recourse = recourse(
        is_root(),
        already_elevated(),
        crate::shim::is_command("sudo"),
        interactive(),
    );
    let placement = match startup_placement(
        dir,
        recourse,
        declined,
        || println!("cctop {latest} is out; updating from {current} before starting…"),
        || confirm(dir, &exe),
    ) {
        Startup::Update(placement) => placement,
        Startup::Skip => return,
        // Remembered against this version, as a "not now" to cargo is: the
        // question would otherwise come back on every launch until the next
        // release, and `--update` is still there to ask it on demand.
        Startup::Declined => {
            prefs.declined_update = Some(latest.clone());
            prefs.save();
            eprintln!("Left on {current}. `cctop --update` asks again whenever you want it.");
            return;
        }
    };
    let updated = fetch_latest().and_then(|release| {
        let version = release.version().to_string();
        if !is_newer(&version, current) {
            // The cache was stale in the direction that matters: it named a
            // release that has since been replaced by the very version running.
            return Ok(Fetched::Current);
        }
        if archive(&release, target).is_none() {
            return Ok(Fetched::NotReady(version));
        }
        install(&release, target, current, move || Ok(placement))
            .map(|notes| Fetched::Installed(version, notes))
    });
    let (installed, showed_notes) = match updated {
        Ok(Fetched::Installed(version, notes)) => (version, notes),
        Ok(Fetched::Current) => return,
        // Announced a line ago, so it is answered rather than left hanging —
        // but as the wait it is, not as a failure.
        Ok(Fetched::NotReady(version)) => {
            println!("{}", not_ready(&version, target, current));
            return;
        }
        Err(error) => {
            note(&format!("could not update to {latest}: {error:#}"));
            println!("Could not update just now; starting {current} instead.");
            return;
        }
    };
    record_install(&installed, &exe);
    warn_if_shadowed(&exe);
    // The UI is about to take the alternate screen, which puts everything above
    // on the other side of a curtain until cctop exits. Notes nobody gets to
    // read are not notes, and this is the one moment they are what the user is
    // looking at — so it costs them a keypress, once per release.
    if showed_notes {
        print!("Press Enter to start cctop… ");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    relaunch();
}

/// What the startup path's fetch came to.
enum Fetched {
    /// The release is the version already running: nothing to do.
    Current,
    /// Published, but not yet built for this platform.
    NotReady(String),
    /// Installed this version, and whether its notes were shown.
    Installed(String, bool),
}

/// Where the last install this machine made is recorded, in `CACHE_DIR`.
const INSTALLED_FILE: &str = "update-installed.json";

/// The last version installed, and over which binary.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Installed {
    version: String,
    exe: PathBuf,
}

fn read_installed(path: &Path) -> Option<Installed> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Remember that `version` now sits at `exe`, for [`already_installed`].
fn record_install(version: &str, exe: &Path) {
    note(&format!("installed {version} at {}", exe.display()));
    let path = config::CACHE_DIR.join(INSTALLED_FILE);
    let _ = std::fs::create_dir_all(&*config::CACHE_DIR);
    let installed = Installed {
        version: version.to_string(),
        exe: exe.to_path_buf(),
    };
    if let Ok(text) = serde_json::to_string(&installed) {
        let _ = std::fs::write(path, text);
    }
}

/// Whether `latest` was already put at `exe`, by this or an earlier run.
///
/// Only asked by a run that is older than `latest`, so a yes means that install
/// did not become what starts from that path. Keyed on the path as well as the
/// version: a second cctop elsewhere is a different file, still behind, and
/// updating it is the right thing to do.
fn already_installed(last: Option<Installed>, latest: &str, exe: &Path) -> bool {
    last.is_some_and(|last| last.version == latest && last.exe == exe)
}

/// Append one line to `CACHE_DIR/update.log`.
///
/// The update loop reported in #205 left nothing behind to say which step
/// repeated; this is that trail. Started over past 64 KiB rather than rotated:
/// it is for the last few updates, and a line is written only when one is
/// attempted.
fn note(line: &str) {
    use std::io::Write;
    let path = config::CACHE_DIR.join("update.log");
    let _ = std::fs::create_dir_all(&*config::CACHE_DIR);
    let full = std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(!full)
        .write(true)
        .truncate(full)
        .open(&path);
    if let Ok(mut file) = file {
        let _ = writeln!(
            file,
            "{} {} (pid {}): {line}",
            crate::util::now_secs(),
            current_version(),
            std::process::id()
        );
    }
}

/// The first `name` on `path`, the way a shell would find it.
fn first_on_path(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// The `cctop` a shell would run, when it is not the file just updated.
fn shadowing(exe: &Path, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let found = first_on_path("cctop", path)?;
    let same = match (found.canonicalize(), exe.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => found == exe,
    };
    (!same).then_some(found)
}

/// Say so when typing `cctop` would not run what was just updated.
///
/// Two installs — `~/.cargo/bin` and `/usr/local/bin`, say — update one at a
/// time, and the one left behind announces the same release again on its next
/// start. That reads as an update that will not stick, and one line here is what
/// turns it into the two installs it actually is.
fn warn_if_shadowed(exe: &Path) {
    if let Some(other) = shadowing(exe, &std::env::var_os("PATH").unwrap_or_default()) {
        note(&format!(
            "{} shadows {} on PATH",
            other.display(),
            exe.display()
        ));
        println!(
            "Note: `cctop` on your PATH is {}, which this update did not touch — {} is the one \
             that was updated.",
            other.display(),
            exe.display()
        );
    }
}

/// Offer to let cargo install the newer release, and do it if that is wanted.
///
/// The objection to swapping a cargo binary was never the file — `~/.cargo/bin`
/// is writable and the replacement would work — it was the bookkeeping: cargo
/// keeps a record of what it installed, and a file changed underneath it leaves
/// that record naming a version that is gone. `cargo install` is the thing that
/// keeps the record straight, so the refusal can become an offer.
///
/// Asked, not assumed, because unlike a downloaded archive this builds from
/// source: minutes of compiling, and someone who opened cctop to look at a
/// session should get to say no. A no is remembered against that version, or the
/// question would come back on every launch until the next release.
fn offer_cargo_upgrade(latest: &str, prefs: &mut crate::cache::UiPrefs) {
    if prefs.declined_update.as_deref() == Some(latest) {
        return;
    }
    // Nothing to offer without the tool that would do it: a cargo install whose
    // cargo has since gone is a real state, and a prompt for a command that
    // cannot run is worse than silence.
    if !crate::shim::is_command("cargo") {
        return;
    }
    let current = current_version();
    let binstall = has_binstall();
    let command = cargo_install_argv(latest, binstall).join(" ");
    eprintln!(
        "cctop {latest} is out, and cargo installed this one ({current}) — replacing the \
         binary here would leave `cargo install --list` naming a version that is gone."
    );
    let cost = match binstall {
        true => "It downloads the release binary.",
        false => "It builds from source.",
    };
    eprint!("Run `{command}`? {cost} [y] update / [n] not now: ");
    let _ = std::io::Write::flush(&mut std::io::stderr());

    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() {
        // No answer available: leave the question open rather than guessing.
        return;
    }
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        prefs.declined_update = Some(latest.to_string());
        prefs.save();
        eprintln!("Left on {current}. `cctop --update` asks again whenever you want it.");
        return;
    }

    match cargo_upgrade(latest, binstall) {
        Ok(()) => {
            println!("Updated {current} -> {latest}.");
            if show_changes(current, latest) {
                print!("Press Enter to start cctop… ");
                let _ = std::io::Write::flush(&mut std::io::stdout());
                let _ = std::io::stdin().read_line(&mut String::new());
            }
            relaunch();
        }
        // Left where it is on purpose: a build that failed is a thing to read,
        // and the version already installed still runs.
        Err(error) => eprintln!("cargo could not install {latest} ({error}); starting {current}."),
    }
}

/// Whether `cargo binstall` is there to do the upgrade.
///
/// Its record is cargo's own `.crates2.json`, so an install from `cargo install`
/// and one from `cargo binstall` look the same from here, and either can be
/// upgraded by either. Binstall wins when it is present because it fetches the
/// archive the release workflow already built — seconds against minutes, and
/// the same binary a downloaded install runs.
fn has_binstall() -> bool {
    crate::shim::is_command("cargo-binstall")
}

/// The command that replaces a cargo install, in its own words.
///
/// Pinned to the version being announced rather than left as "whatever is newest
/// now": that is the version the user was told about and agreed to. `--locked` so
/// the build is the one the release was tested with — binstall passes it on to
/// the `cargo install` it falls back to. `--no-confirm` because the question
/// binstall would ask has just been asked and answered.
fn cargo_install_argv(latest: &str, binstall: bool) -> Vec<String> {
    let argv: &[&str] = match binstall {
        true => &[
            "cargo",
            "binstall",
            "cctop",
            "--version",
            latest,
            "--locked",
            "--no-confirm",
        ],
        false => &["cargo", "install", "cctop", "--version", latest, "--locked"],
    };
    argv.iter().map(|part| part.to_string()).collect()
}

/// Run it, with cargo's own output left on screen: a build that takes minutes
/// has to look like it is doing something, and cargo already says so better than
/// anything here would.
fn cargo_upgrade(latest: &str, binstall: bool) -> Result<()> {
    let argv = cargo_install_argv(latest, binstall);
    let status = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .status()
        .context("could not run cargo")?;
    match status.success() {
        true => Ok(()),
        false => bail!("`{}` exited with {status}", argv.join(" ")),
    }
}

/// Start the new binary in place of this process.
///
/// Nothing of this run is worth keeping — the UI has not opened, no pty is held,
/// no agent has been hosted — so the cleanest thing is to become the new version
/// and let it start normally. Falls through to running the old image in memory if
/// even that fails, which is the same outcome as never having tried.
fn relaunch() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = on_disk(exe);
    let mut command = relaunch_command(exe.clone(), std::env::args_os().skip(1).collect());
    use std::os::unix::process::CommandExt;
    // Replaces this process outright, so there is no wrapper left holding a
    // terminal that two programs then both believe they own.
    let error = command.exec();
    note(&format!("could not exec {}: {error}", exe.display()));
    println!("Could not start the new version ({error}); continuing.");
}

/// The binary now at this one's path, when it is not this one: `--update`
/// (or a package manager) put a new file there while this cctop ran.
///
/// Replacing a running binary is always a rename over it — writing into it
/// fails with ETXTBSY — so the kernel names this process's image
/// `… (deleted)`, and a file at the plain path is the new one. A stat, so a
/// loop can ask every few seconds.
pub fn replaced() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if exe.exists() {
        return None;
    }
    let now = on_disk(exe.clone());
    (now != exe && now.is_file()).then_some(now)
}

/// The version `exe` says it is, by running `exe --version`, which every
/// release answers: `cctop 0.39.2`.
pub fn version_of(exe: &Path) -> Option<String> {
    let out = std::process::Command::new(exe)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let version = text.split_whitespace().nth(1)?;
    (out.status.success() && version.split('.').all(|n| n.parse::<u32>().is_ok()))
        .then(|| version.to_string())
}

/// The variable a switched-to cctop finds the tab it should show in: the
/// index the old one was on, counting the dashboard as 0.
pub const SWITCHED_TAB: &str = "CCTOP_SWITCHED_TAB";

/// Become the binary at `exe`, in this terminal, with this run's arguments:
/// the dashboard's "switch to the version just installed".
///
/// Called once the UI has shut down as it does on quit, so every tab's client
/// has been let go and the terminal is back to normal. Nothing an agent needs
/// is in this process — they live in the daemon — so the new cctop reattaches
/// them all the way a fresh start does, and puts the dashboard on `tab`.
/// Returns only on failure, with why.
pub fn switch_to(exe: &Path, tab: usize) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    let mut command = relaunch_command(exe.to_path_buf(), std::env::args_os().skip(1).collect());
    command.env(SWITCHED_TAB, tab.to_string());
    command.exec()
}

/// Have the binary now at this one's path — the new version, after an update —
/// bring the hooks in line with the form it writes.
///
/// Run as a child and waited for, so its lines land under the update's own.
/// Its stderr is dropped: a binary older than `--repair-hooks` (a downgrade by
/// hand) would answer with clap's usage error, which says nothing useful about
/// an update that worked. Its lines come on stdout for that reason.
pub fn repair_hooks_with_new_binary() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = std::process::Command::new(on_disk(exe))
        .arg("--repair-hooks")
        .env(JUST_UPDATED, "1")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// The path a binary was started from, now that it has been replaced.
///
/// `current_exe` reads `/proc/self/exe`, and once the update has renamed the new
/// file over the old one the kernel answers with the old inode's name plus
/// ` (deleted)` — a path with no file at it. Every startup update exec'd that,
/// failed, and carried on as the old version in memory, which then announced
/// the very release it had just installed: the update that seemed to happen
/// again and again in #205. The file at the path without the suffix is the new
/// binary, which is the one to start.
fn on_disk(exe: PathBuf) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    if exe.exists() {
        return exe;
    }
    match exe.as_os_str().as_bytes().strip_suffix(b" (deleted)") {
        Some(path) => PathBuf::from(std::ffi::OsStr::from_bytes(path)),
        None => exe,
    }
}

/// Where the new binary is put in place from.
enum Placement {
    /// A scratch directory beside the running binary, which this user can write.
    Beside(tempfile::TempDir),
    /// A directory only root can write, which the user agreed to elevate for.
    ThroughSudo,
}

/// What the startup path makes of the install directory.
enum Startup {
    Update(Placement),
    /// Nothing worth a download, and nothing asked.
    Skip,
    /// Asked whether to install as root, and told no.
    Declined,
}

/// Decide, before anything is downloaded, whether a startup update can land —
/// asking the root question here, once, if that is what it takes.
///
/// This is the only place the startup path probes the directory. It used to
/// probe with [`staging_dir`] as a silent "is it worth a download" check, but
/// that probe prompts on an unwritable directory, and [`install`] then called
/// it again and prompted a second time, throwing the first answer away. The
/// probe here never prompts by itself: a permission refusal becomes the one
/// question when [`recourse`] says there is someone to ask, and a skip
/// otherwise, and the answer is carried through to [`install`].
///
/// `announce` runs only when an update is going ahead or about to be asked
/// about, so the line naming the release sits above the question and is never
/// printed for a skip. `declined` is an earlier "no" to this same release.
fn startup_placement(
    dir: &Path,
    recourse: Recourse,
    declined: bool,
    announce: impl FnOnce(),
    ask: impl FnOnce() -> bool,
) -> Startup {
    match raw_stage_in(dir) {
        Ok(staging) => {
            announce();
            Startup::Update(Placement::Beside(staging))
        }
        Err(error)
            if error.kind() == std::io::ErrorKind::PermissionDenied
                && recourse == Recourse::Ask
                && !declined =>
        {
            announce();
            match ask() {
                true => Startup::Update(Placement::ThroughSudo),
                false => Startup::Declined,
            }
        }
        // Not writable with no one to ask, already asked, or broken in a way
        // sudo would not fix: every reason not to act is silent here.
        Err(_) => Startup::Skip,
    }
}

/// How to retry with the privileges the replacement needs.
const ELEVATE: &str = "re-run it as `sudo cctop --update`";

/// A scratch directory beside the running binary, to stage the replacement in.
///
/// Replacing an executable is a rename and a rename cannot cross a filesystem
/// boundary, so this has to sit next to the current binary rather than in a temp
/// dir — which makes it a permission question wherever that binary lives.
fn staging_dir() -> Result<Placement> {
    let exe = std::env::current_exe().context("could not locate the running executable")?;
    let dir = exe
        .parent()
        .ok_or_else(|| anyhow!("the running executable has no parent directory"))?;
    match raw_stage_in(dir) {
        Ok(staged) => Ok(Placement::Beside(staged)),
        // The one failure the user can do something about without going back to
        // the shell, so it is worth handling rather than only reporting.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => match elevate(dir) {
            Some(failed) => Err(failed),
            None => Ok(Placement::ThroughSudo),
        },
        Err(error) => Err(anyhow::Error::new(error)
            .context(format!("could not stage an update in {}", dir.display()))),
    }
}

/// The attempt itself, with the io error kept intact: whether this failed
/// because of permissions is the question the whole path above turns on, and an
/// error already wrapped in prose can no longer answer it.
fn raw_stage_in(dir: &Path) -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(".cctop-update-")
        .tempdir_in(dir)
}

/// What to say when the install directory cannot be written and cctop has no
/// way to change that from here.
///
/// The documented install puts cctop in /usr/local/bin with sudo, so a
/// user-owned process being unable to replace it is the ordinary case, not an
/// exotic one. Saying so beats reporting a bare EACCES.
fn unwritable(dir: &Path) -> anyhow::Error {
    anyhow!(
        "{} is not writable by this user, so the new binary cannot replace the old one: {ELEVATE}. \
         If a package manager installed cctop, update it with that instead.",
        dir.display()
    )
}

/// What to say when even root cannot write there.
///
/// Root and still refused is not a permission problem anyone can grant their way
/// out of, so this must not mention sudo: pointing at it would only send the user
/// round the same loop a second time.
fn read_only(dir: &Path) -> anyhow::Error {
    anyhow!(
        "{} is not writable even as root, so the new binary cannot replace the old one — \
         the filesystem is mounted read-only, or the binary is immutable. \
         If a package manager installed cctop, update it with that instead.",
        dir.display()
    )
}

/// Where cargo puts the binaries it installs.
///
/// `CARGO_HOME` when it is set, because a user who moved it did so precisely so
/// that this is not `~/.cargo`, and the default otherwise.
fn cargo_bin() -> Option<PathBuf> {
    let home = match std::env::var_os("CARGO_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => dirs::home_dir()?.join(".cargo"),
    };
    Some(home.join("bin"))
}

/// Whether `exe` is a file cargo installed into `bin`.
///
/// Both sides are resolved before they are compared. `~/.cargo/bin` is on `PATH`
/// through a symlink often enough — a home directory that is one, a toolchain
/// managed somewhere else and linked back — that comparing the paths as written
/// would answer "no" for an install that cargo plainly owns. Resolution failing
/// is itself an answer: a path that cannot be resolved is not one cargo is
/// managing, and guessing "yes" would refuse an update nobody could then perform.
fn under(exe: &Path, bin: &Path) -> bool {
    let (Ok(exe), Ok(bin)) = (exe.canonicalize(), bin.canonicalize()) else {
        return false;
    };
    exe.parent() == Some(bin.as_path())
}

/// Whether cargo, rather than a download, owns the running executable.
fn managed_by_cargo() -> bool {
    let (Ok(exe), Some(bin)) = (std::env::current_exe(), cargo_bin()) else {
        return false;
    };
    under(&exe, &bin)
}

/// Whether the running executable is a cargo build output.
pub fn built_by_cargo() -> bool {
    std::env::current_exe()
        .map(|exe| is_build_output(&exe))
        .unwrap_or(false)
}

/// Whether `exe` sits in a cargo profile directory.
///
/// The markers are what cargo leaves beside every binary it builds —
/// `.fingerprint` always, `deps/` for anything with a dependency — rather than
/// the directory's name, because `CARGO_TARGET_DIR` and per-target layouts can
/// rename every part of the path. An install and a downloaded archive sit next
/// to neither.
fn is_build_output(exe: &Path) -> bool {
    let Ok(exe) = exe.canonicalize() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    dir.join(".fingerprint").is_dir() || dir.join("deps").is_dir()
}

/// What to say to a user whose cctop came from `cargo install`.
///
/// This is the case the permission check cannot catch, and the reason it needs
/// catching separately: `~/.cargo/bin` *is* writable, so nothing would refuse and
/// the replacement would simply happen. What breaks is not the binary but the
/// bookkeeping — cargo keeps its own record of what it installed, and a file
/// swapped underneath it leaves that record describing a version that is no
/// longer there.
fn cargo_managed() -> anyhow::Error {
    anyhow!(
        "cctop was installed by cargo, so replacing the binary here would put it out of step \
         with what cargo has recorded: `cargo install --list` would go on reporting {}, and the \
         next `cargo install-update` would undo the update. Run `cargo install cctop --force` \
         instead, or `cargo binstall cctop` to fetch the release rather than compile it.",
        current_version()
    )
}

/// What to say to a user whose cctop is a build output rather than an install.
///
/// Same shape as [`cargo_managed`], for bookkeeping that is quieter: the
/// directory *is* writable and the replacement would work, but the fingerprint
/// beside the binary would go on calling it the build it produced — `cargo
/// build` would report it fresh and never rebuild it, which is a swapped file
/// nobody can see. The release belongs somewhere cargo does not keep books on.
fn cargo_built() -> anyhow::Error {
    anyhow!(
        "this cctop is a cargo build output, not an install — replacing it would leave cargo's \
         fingerprint describing a binary that is no longer there, and `cargo build` would report \
         it fresh and never put it back. `cargo install cctop --force` puts the release on PATH."
    )
}

/// What cctop can offer a user whose install directory it cannot write to.
///
/// Kept as a decision separate from acting on it, because the interesting part
/// is the table of cases and none of it is testable once it has re-executed the
/// process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recourse {
    /// Ask on the terminal, and re-run under sudo if the user agrees.
    Ask,
    /// Nothing to offer: report the failure and the manual fix.
    Explain,
    /// Already privileged, so the permission error is about the filesystem
    /// rather than about who is asking.
    Privileged,
}

/// Which of those applies, from facts the caller has already gathered.
///
/// `elevated` is the recursion guard, and it is deliberately wider than "am I
/// root": the child cctop re-runs under sudo must never be able to prompt and
/// elevate again, and a `sudo -u someone-else` that is not root would otherwise
/// slip past the root check and start the loop.
///
/// `interactive` covers CI, pipelines and hooks. Elevating unattended is not a
/// thing cctop may do — an unanswerable prompt on a detached stderr is a hang at
/// best, and a silent privilege escalation at worst — so those keep exactly the
/// behaviour they had before any of this existed.
fn recourse(root: bool, elevated: bool, sudo: bool, interactive: bool) -> Recourse {
    match (root, elevated, sudo && interactive) {
        (true, _, _) => Recourse::Privileged,
        (false, false, true) => Recourse::Ask,
        _ => Recourse::Explain,
    }
}

/// Whether cctop is already running as root.
fn is_root() -> bool {
    // Safe: geteuid reads a process property and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// Whether this process was itself started through sudo.
///
/// sudo puts `SUDO_USER` in the environment it hands the command, and unlike the
/// euid it survives a target user who is not root. Together with [`is_root`] it
/// is what stops the elevated child from offering to elevate again.
fn already_elevated() -> bool {
    std::env::var_os("SUDO_USER").is_some()
}

/// Handle an install directory this process cannot write into, elevating if the
/// user asks for it.
///
/// Returns the error to fail with. On the one path where it does not fail it
/// does not return at all: cctop hands the terminal to sudo, waits for the
/// privileged run to finish, and exits with whatever that run made of it — there
/// is nothing sensible left for this process to do afterwards, since the update
/// it was asked for has either already happened or already been reported.
fn elevate(dir: &Path) -> Option<anyhow::Error> {
    match recourse(
        is_root(),
        already_elevated(),
        crate::shim::is_command("sudo"),
        interactive(),
    ) {
        Recourse::Privileged => return Some(read_only(dir)),
        Recourse::Explain => return Some(unwritable(dir)),
        Recourse::Ask => {}
    }

    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(_) => return Some(unwritable(dir)),
    };
    if !confirm(dir, &exe) {
        return Some(anyhow!(
            "Not updated: {} is not writable by this user. \
             If a package manager installed cctop, update it with that instead.",
            dir.display()
        ));
    }
    // Agreed: the caller downloads as this user and hands only the install to
    // root — see [`install_as_root`].
    None
}

/// Install a downloaded release through sudo, without root touching the network.
///
/// The whole update used to re-run under sudo, download included — and sudo
/// resets the environment, proxy variables with it, so on a network that only
/// reaches GitHub through a proxy the user's own run got through and the root
/// one failed to resolve github.com at all. Now the user's process, which has
/// the network, downloads and unpacks into a directory only it can write,
/// hashes the binary, and asks root only to check that hash and move the file
/// into place: `sudo cctop --install-update <path> <sha256>`. The hash is what
/// stops anything else running as the user from swapping the file between the
/// two steps and having root install the swap.
fn install_as_root(archive: &[u8]) -> Result<()> {
    let private = tempfile::Builder::new()
        .prefix("cctop-update-")
        .tempdir()
        .context("could not make a private directory to download into")?;
    let new_binary = unpack(archive, private.path())?;
    let digest = sha256_of(&new_binary)?;
    let exe = std::env::current_exe().context("could not locate the running executable")?;
    let argv = sudo_install_argv(&exe, &new_binary, &digest);
    // Inherited stdio: sudo asks for a password on the terminal.
    let status = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .status()
        .map_err(|error| anyhow!("could not run sudo ({error}): {ELEVATE}."))?;
    match status.success() {
        true => Ok(()),
        // The root half has already said what went wrong.
        false => Err(anyhow!("the update was not installed")),
    }
}

/// The command that installs `staged` as root, checked against `digest`.
///
/// The resolved path from `current_exe`, never argv[0]: sudo resets `PATH`, and
/// the binary to replace is the one at *this* path. `--` so a path beginning
/// with a dash is never read as an option of sudo's.
fn sudo_install_argv(exe: &Path, staged: &Path, digest: &str) -> Vec<String> {
    vec![
        "sudo".to_string(),
        "--".to_string(),
        exe.to_string_lossy().into_owned(),
        "--install-update".to_string(),
        staged.to_string_lossy().into_owned(),
        digest.to_string(),
    ]
}

/// The file's SHA-256, as lowercase hex.
fn sha256_of(path: &Path) -> Result<String> {
    use sha2::Digest;
    let bytes =
        std::fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
    Ok(sha2::Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The root half of an update: put `staged` in place of the running binary,
/// if it is the file the user's half hashed. No network, no release lookup —
/// everything that needed either was done by the user, who has both.
pub fn install_staged(staged: &str, digest: &str) -> Result<()> {
    let staged = Path::new(staged);
    let found = sha256_of(staged)?;
    if !found.eq_ignore_ascii_case(digest) {
        bail!(
            "not installed: {} changed after it was downloaded (expected sha256 {digest}, found {found})",
            staged.display()
        );
    }
    let exe = std::env::current_exe().context("could not locate the running executable")?;
    let dir = exe
        .parent()
        .ok_or_else(|| anyhow!("the running executable has no parent directory"))?;
    // Beside the binary, because replacing it is a rename and a rename cannot
    // cross filesystems — and the user's private directory is in /tmp.
    let staging = raw_stage_in(dir).map_err(|_| read_only(dir))?;
    let local = staging.path().join("cctop");
    std::fs::copy(staged, &local).context("could not copy the update into place")?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o755))?;
    // Checked again on the copy this process made, which is what gets installed.
    if !sha256_of(&local)?.eq_ignore_ascii_case(digest) {
        bail!(
            "not installed: the copy of {} does not match what was downloaded",
            staged.display()
        );
    }
    self_replace::self_replace(&local).context("could not replace the running executable")?;
    Ok(())
}

/// Whether there is a user at the other end to answer a question.
///
/// stdin because the answer has to come from somewhere, and stderr because that
/// is where the question goes — stdout is left alone so `--update` stays usable
/// in a pipeline, which is also a place this must never prompt.
fn interactive() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Ask before running anything as root.
///
/// Explicit consent, defaulting to no: this re-runs a binary with full
/// privileges, and a user who typed `--update` asked to be updated, not to hand
/// root to whatever cctop decides to do next. Anything but a plain yes is a no,
/// including a closed stdin.
fn confirm(dir: &Path, exe: &Path) -> bool {
    use std::io::Write;

    let mut err = std::io::stderr();
    let _ = write!(
        err,
        "{} is not writable by this user.\nRe-run as root to replace {}? [y/N] ",
        dir.display(),
        exe.display()
    );
    let _ = err.flush();

    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_download_bar_fills_with_the_bytes() {
        assert_eq!(
            progress_line(0, Some(4_000_000)),
            format!("[{}]   0%  0.0/4.0 MB", "░".repeat(30))
        );
        assert_eq!(
            progress_line(2_000_000, Some(4_000_000)),
            format!("[{}{}]  50%  2.0/4.0 MB", "█".repeat(15), "░".repeat(15))
        );
        assert_eq!(
            progress_line(4_000_000, Some(4_000_000)),
            format!("[{}] 100%  4.0/4.0 MB", "█".repeat(30))
        );
        // No length from the server: what has arrived, and no bar to lie with.
        assert_eq!(progress_line(1_500_000, None), "1.5 MB");
        assert_eq!(progress_line(1_500_000, Some(0)), "1.5 MB");
    }

    /// A local server that answers one request with `body`, written in
    /// `chunks` pieces `gap` apart, after `stall` of silence halfway through.
    fn trickle(
        body: Vec<u8>,
        chunks: usize,
        gap: std::time::Duration,
        stall: std::time::Duration,
    ) -> String {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!(
            "http://{}/archive.tar.gz",
            listener.local_addr().expect("addr")
        );
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            // The request is read only as far as its end, which is all a
            // server owes a GET before answering.
            let mut seen = Vec::new();
            let mut byte = [0u8; 1];
            while !seen.ends_with(b"\r\n\r\n") {
                match stream.read(&mut byte) {
                    Ok(1) => seen.push(byte[0]),
                    _ => return,
                }
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let size = body.len().div_ceil(chunks);
            for (i, piece) in body.chunks(size).enumerate() {
                if i == chunks / 2 {
                    std::thread::sleep(stall);
                }
                if stream
                    .write_all(piece)
                    .and_then(|()| stream.flush())
                    .is_err()
                {
                    return;
                }
                std::thread::sleep(gap);
            }
        });
        url
    }

    #[test]
    fn a_download_reads_every_byte() {
        let data: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        let read = read_with_progress(
            std::io::Cursor::new(data.clone()),
            Some(data.len() as u64),
            std::time::Duration::from_secs(5),
        )
        .expect("read");
        assert_eq!(read, data);
    }

    /// A download that keeps arriving is never cut off for taking long:
    /// this one takes over twice its idle limit, a piece at a time, and still
    /// completes.
    #[test]
    fn a_slow_download_that_keeps_arriving_completes() {
        let data: Vec<u8> = (0..50_000u32).map(|i| (i * 7) as u8).collect();
        // Thirty times the gap between pieces, so a busy machine running the
        // suite does not read a late piece as silence.
        let idle = std::time::Duration::from_millis(1500);
        let url = trickle(
            data.clone(),
            70,
            std::time::Duration::from_millis(50),
            std::time::Duration::ZERO,
        );
        let started = std::time::Instant::now();
        let read = download(&url, idle).expect("a steady download completes");
        assert_eq!(read, data);
        assert!(
            started.elapsed() > idle * 2,
            "the trickle was meant to outlast the idle limit twice over"
        );
    }

    /// A download that stops arriving is given up on once the silence
    /// passes the limit, rather than waiting forever.
    #[test]
    fn a_download_that_goes_silent_fails() {
        let data = vec![1u8; 10_000];
        let idle = std::time::Duration::from_millis(300);
        let url = trickle(
            data,
            4,
            std::time::Duration::ZERO,
            std::time::Duration::from_secs(3),
        );
        let started = std::time::Instant::now();
        let error = download(&url, idle).expect_err("silence ends the download");
        assert!(
            format!("{error:#}").contains("nothing arrived"),
            "{error:#}"
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
    }

    /// The archive's client has no limit on the whole call: that is what
    /// failed a steady download on a slow link.
    #[test]
    fn the_archive_client_has_no_overall_deadline() {
        let timeouts = download_agent().config().timeouts();
        assert_eq!(timeouts.global, None);
        assert_eq!(timeouts.recv_body, None);
        assert!(timeouts.connect.is_some());
    }
    use super::*;

    /// The version the updater compares with releases is the one `main` hands
    /// over, not this crate's: cctop-core trails the release, and reading its own
    /// version made 0.32.1 think it was 0.31.0 and update on every start.
    #[test]
    fn the_running_version_is_the_one_main_sets() {
        set_version("9.9.9-test");
        assert_eq!(current_version(), "9.9.9-test");
        assert_eq!(user_agent(), "cctop/9.9.9-test");
    }

    /// A spent rate limit is named, with how long it lasts; any other refusal
    /// is not mistaken for one.
    #[test]
    fn a_spent_rate_limit_says_so_and_for_how_long() {
        let spent = refusal(403, Some("0"), Some(1_000 + 7 * 60), 1_000);
        assert!(
            spent.contains("limit") && spent.contains("about 7 min"),
            "{spent}"
        );
        assert!(refusal(429, Some("0"), None, 0).contains("used up."));
        assert_eq!(
            refusal(403, Some("12"), None, 0),
            "GitHub answered http status 403"
        );
        assert_eq!(
            refusal(500, None, None, 0),
            "GitHub answered http status 500"
        );
    }

    /// The two things that stop a startup update before anything is looked at.
    /// Who owns the binary is not one of them — that decides which of the two
    /// routes is taken, not whether either runs.
    #[test]
    fn a_startup_update_gives_way_to_every_reason_not_to() {
        let latest = || Some("0.9.0".to_string());
        assert_eq!(wanted(true, false, latest()), latest());

        // Asked not to, for this run or for good.
        assert_eq!(wanted(false, false, latest()), None);
        // Already the product of one update: never twice in a chain.
        assert_eq!(wanted(true, true, latest()), None);
        // Nothing to update to, which is the ordinary case.
        assert_eq!(wanted(true, false, None), None);
    }

    /// A binary cargo built is as much cargo's as one it installed: the
    /// fingerprint beside it would go on calling whatever was swapped in the
    /// build it produced, so `cargo build` would report the file fresh and
    /// never rebuild it. The markers are the directories cargo fills, not the
    /// path's spelling — `CARGO_TARGET_DIR` renames all of it.
    #[test]
    fn a_cargo_build_output_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("cctop");
        std::fs::write(&exe, b"#!/bin/sh\n").unwrap();
        assert!(
            !is_build_output(&exe),
            "a bare binary is not a build output"
        );

        std::fs::create_dir(dir.path().join(".fingerprint")).unwrap();
        assert!(
            is_build_output(&exe),
            "a fingerprint is cargo's own bookkeeping"
        );
    }

    /// A cargo install is never replaced by hand, and the command that does
    /// replace it names the version the user was actually told about.
    #[test]
    fn a_cargo_install_is_upgraded_by_cargo_and_pinned_to_what_was_offered() {
        assert_eq!(
            cargo_install_argv("0.9.0", false).join(" "),
            "cargo install cctop --version 0.9.0 --locked"
        );
        assert_eq!(
            cargo_install_argv("0.9.0", true).join(" "),
            "cargo binstall cctop --version 0.9.0 --locked --no-confirm"
        );
    }

    /// "Not now" has to mean not now — but only about the version it was said
    /// to, or the next release would go unmentioned as well.
    #[test]
    fn a_declined_version_is_not_asked_about_again() {
        let mut prefs = crate::cache::UiPrefs {
            declined_update: Some("0.9.0".into()),
            ..Default::default()
        };

        // Nothing is printed and nothing is run for the version already
        // declined: reaching the prompt would need stdin, which a test has no
        // business answering.
        assert_eq!(prefs.declined_update.as_deref(), Some("0.9.0"));
        offer_cargo_upgrade("0.9.0", &mut prefs);
        assert_eq!(
            prefs.declined_update.as_deref(),
            Some("0.9.0"),
            "the decline was disturbed by a version it already covered"
        );
    }

    /// The relaunch has to be the same program, or an update silently changes
    /// what the user ran.
    #[test]
    fn the_new_binary_is_started_the_way_this_one_was() {
        let args = ["--host", "box", "--plan", "max"]
            .iter()
            .map(std::ffi::OsString::from)
            .collect();
        let command = relaunch_command("/usr/local/bin/cctop".into(), args);
        let passed: Vec<_> = command.get_args().collect();
        assert_eq!(passed, ["--host", "box", "--plan", "max"]);
        // And the marker, so the version that arrives does not go looking again.
        let marked = command
            .get_envs()
            .any(|(k, v)| k == JUST_UPDATED && v == Some(std::ffi::OsStr::new("1")));
        assert!(marked, "the new process could update itself again");
    }

    /// A GitHub release, as the API sends it, with archives for `targets`.
    fn published(tag: &str, targets: &[&str]) -> Result<Release> {
        let assets: Vec<_> = targets
            .iter()
            .flat_map(|t| {
                [
                    format!("cctop-{t}.tar.gz"),
                    format!("cctop-{t}.tar.gz.sha256"),
                ]
            })
            .map(|name| {
                serde_json::json!({
                    "name": name,
                    "browser_download_url": format!("http://127.0.0.1:9/{name}"),
                })
            })
            .collect();
        let json = serde_json::json!({ "tag_name": tag, "assets": assets, "body": null });
        Ok(serde_json::from_value(json)?)
    }

    /// v0.31.0 was visible as the latest release for seven minutes before its
    /// binaries were attached. A check in that window must not name it: it
    /// would be announced, fetched, found empty and reported as a failure at
    /// every start — and cached, for the hour.
    #[test]
    fn a_release_without_this_platforms_archive_is_not_news_yet() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("update-check.json");
        let target = "x86_64-unknown-linux-musl";

        let bare = latest_checked(&cache, Some(target), || published("v0.32.0", &[]));
        assert_eq!(bare, None, "a release with no binaries was offered");
        assert!(!cache.exists(), "the half-made release was cached");

        // Built for the other architecture only: still nothing for this one.
        let other = || published("v0.32.0", &["aarch64-unknown-linux-musl"]);
        assert_eq!(latest_checked(&cache, Some(target), other), None);

        let ready = latest_checked(&cache, Some(target), || {
            published("v0.32.0", &[target, "aarch64-unknown-linux-musl"])
        });
        assert_eq!(ready.as_deref(), Some("0.32.0"));
        // And cached: the next start answers without asking GitHub at all.
        let cached = latest_checked(&cache, Some(target), || panic!("fetched again"));
        assert_eq!(cached.as_deref(), Some("0.32.0"));
    }

    /// Startup acts on what the last check found, days old or not: asking again
    /// there is what held the first frame back on a dead network.
    #[test]
    fn startup_takes_an_old_check_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("update-check.json");
        assert_eq!(known_update(&cache), None, "no check yet is no update");
        std::fs::write(&cache, r#"{"checked_at":1,"latest":"9999.0.0"}"#).unwrap();
        assert_eq!(known_update(&cache).as_deref(), Some("9999.0.0"));
        std::fs::write(&cache, r#"{"checked_at":1,"latest":"0.0.1"}"#).unwrap();
        assert_eq!(known_update(&cache), None);
    }

    /// Every URL a stand-in network was asked for, in order.
    type Asked = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    /// A signed release as the workflow publishes it, the network that serves
    /// it, and the public half of the key it was signed with. `github` and
    /// `mirror` say whether each source answers at all.
    fn signed(
        archive_body: &'static [u8],
        signed_body: &[u8],
        github: bool,
        mirror: bool,
    ) -> (
        Release,
        Vec<u8>,
        impl Fn(&str) -> Result<Vec<u8>> + use<>,
        Asked,
    ) {
        use base64::Engine;
        use ring::signature::KeyPair;
        let pair = ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let signature = base64::engine::general_purpose::STANDARD
            .encode(pair.sign(signed_body))
            .into_bytes();
        let target = "x86_64-unknown-linux-musl";
        let mut release = published("v0.40.0", &[target]).unwrap();
        release.assets.push(Asset {
            name: format!("cctop-{target}.tar.gz.sig"),
            browser_download_url: format!("http://127.0.0.1:9/cctop-{target}.tar.gz.sig"),
        });
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = asked.clone();
        let get = move |url: &str| -> Result<Vec<u8>> {
            log.borrow_mut().push(url.to_string());
            let up = match url.starts_with(MIRROR_ASSETS) {
                true => mirror,
                false => github,
            };
            match (up, url.ends_with(SIGNATURE_SUFFIX)) {
                (false, _) => bail!("http status 503"),
                (true, true) => Ok(signature.clone()),
                (true, false) => Ok(archive_body.to_vec()),
            }
        };
        (release, pair.public_key().as_ref().to_vec(), get, asked)
    }

    /// The mirror up: the archive comes from it, at the URL derived from the
    /// release's tag and the asset's name, and GitHub is never asked.
    #[test]
    fn the_mirror_is_asked_first() {
        for github in [true, false] {
            let (release, key, get, asked) = signed(b"archive", b"archive", github, true);
            let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
            let body = fetch_archive(&release, asset, std::slice::from_ref(&key), &get)
                .expect("mirror serves it");
            assert_eq!(body, b"archive");
            assert_eq!(
                *asked.borrow(),
                [
                    format!("{MIRROR_ASSETS}/v0.40.0/cctop-x86_64-unknown-linux-musl.tar.gz"),
                    format!("{MIRROR_ASSETS}/v0.40.0/cctop-x86_64-unknown-linux-musl.tar.gz.sig"),
                ]
            );
        }
    }

    /// The mirror down: GitHub serves it, checked against its signature the
    /// same way — and refused when it does not match, with nowhere left to ask.
    #[test]
    fn a_mirror_outage_downloads_from_github_and_checks_it_too() {
        let (release, key, get, _) = signed(b"archive", b"archive", true, false);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        assert_eq!(
            fetch_archive(&release, asset, std::slice::from_ref(&key), &get).unwrap(),
            b"archive"
        );

        let (release, key, get, _) = signed(b"swapped", b"archive", true, false);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        let error = fetch_archive(&release, asset, std::slice::from_ref(&key), &get).unwrap_err();
        assert!(format!("{error:#}").contains("does not match its signature"));
    }

    /// What a leaked push token could put on the mirror: an archive that is
    /// not the one the key signed, or one with no signature beside it. Never
    /// installed: GitHub's good copy is, when GitHub answers.
    #[test]
    fn the_mirror_is_refused_a_bad_or_missing_signature() {
        let (release, key, get, _) = signed(b"swapped", b"archive", false, true);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        let error = fetch_archive(&release, asset, std::slice::from_ref(&key), &get).unwrap_err();
        assert!(
            format!("{error:#}").contains("does not match its signature"),
            "{error:#}"
        );

        let (release, key, get, _) = signed(b"archive", b"archive", false, true);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        let unsigned = move |url: &str| match url.ends_with(SIGNATURE_SUFFIX) {
            true => Ok(b"not a signature".to_vec()),
            false => get(url),
        };
        assert!(fetch_archive(&release, asset, std::slice::from_ref(&key), &unsigned).is_err());
        let missing = |url: &str| match url.ends_with(SIGNATURE_SUFFIX) {
            true => bail!("http status 404"),
            false => Ok(b"archive".to_vec()),
        };
        assert!(fetch_archive(&release, asset, std::slice::from_ref(&key), &missing).is_err());

        // A tampered mirror with GitHub up: GitHub's signed archive wins.
        let (release, key, good, _) = signed(b"archive", b"archive", true, true);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        let tampered = move |url: &str| match url.starts_with(MIRROR_ASSETS)
            && !url.ends_with(SIGNATURE_SUFFIX)
        {
            true => Ok(b"swapped".to_vec()),
            false => good(url),
        };
        assert_eq!(
            fetch_archive(&release, asset, std::slice::from_ref(&key), &tampered).unwrap(),
            b"archive"
        );
    }

    /// Before the key exists, GitHub's archive installs on TLS alone, and the
    /// mirror — which nothing could check — is not used at all.
    #[test]
    fn without_a_key_github_still_updates_and_the_mirror_is_not_used() {
        let (release, _, get, _) = signed(b"archive", b"other", true, true);
        let asset = archive(&release, "x86_64-unknown-linux-musl").unwrap();
        assert_eq!(
            fetch_archive(&release, asset, &[], &get).unwrap(),
            b"archive"
        );

        let (release, _, get, asked_down) = signed(b"archive", b"archive", false, true);
        assert!(fetch_archive(&release, asset, &[], &get).is_err());
        assert!(
            asked_down
                .borrow()
                .iter()
                .all(|u| !u.starts_with(MIRROR_ASSETS))
        );
    }

    /// What `tools/sign-release.sh` writes is what [`verify`] reads: this
    /// signature was made by `openssl pkeyutl -sign -rawin` and base64'd as
    /// the script does, and the key is `tools/release-key.sh`'s output for the
    /// same throwaway pair.
    #[test]
    fn an_openssl_signature_verifies() {
        use base64::Engine;
        let key = base64::engine::general_purpose::STANDARD
            .decode("wEYVgvyAla9mJiMA9bdsAnEk5Tk/sppE3lZYGay4XCA=")
            .unwrap();
        let signature = b"J2MUNPetewdRNp7NFIoJMscJgrwZSQfaXSoW/J3BRrNXjxhLMXRvE7EGwv9lRaWiXiBUXpWKixGce0RzmmMpDQ==\n";
        let keys = [key];
        verify(&keys, b"a cctop release archive", signature, "GitHub").expect("verifies");
        assert!(verify(&keys, b"a cctop release archivE", signature, "GitHub").is_err());
    }

    /// The keys compiled in decode, so a pasted key that is not one fails
    /// here and not on someone's update.
    #[test]
    fn the_release_keys_are_ed25519_keys_or_absent() {
        for key in release_keys() {
            assert_eq!(key.len(), 32);
        }
    }

    /// A signature by either trusted key is accepted, and one by a key outside
    /// the set is refused; with no keys at all, `verify` accepts nothing.
    #[test]
    fn the_primary_or_the_backup_verifies_and_no_other_key() {
        use base64::Engine;
        use ring::signature::KeyPair;
        let pair =
            |seed| ring::signature::Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
        let (primary, backup, stranger) = (pair(1), pair(2), pair(3));
        let keys = [
            primary.public_key().as_ref().to_vec(),
            backup.public_key().as_ref().to_vec(),
        ];
        let body = b"a cctop release archive";
        let signed_by = |pair: &ring::signature::Ed25519KeyPair| {
            base64::engine::general_purpose::STANDARD
                .encode(pair.sign(body))
                .into_bytes()
        };
        verify(&keys, body, &signed_by(&primary), "GitHub").expect("the primary verifies");
        verify(&keys, body, &signed_by(&backup), "GitHub").expect("the backup verifies");
        let error = verify(&keys, body, &signed_by(&stranger), "GitHub").unwrap_err();
        assert!(format!("{error:#}").contains("does not match its signature"));
        assert!(verify(&[], body, &signed_by(&primary), "GitHub").is_err());
    }

    /// The backup compiled in is the public half of the key kept offline:
    /// this signature was made with that key by `openssl pkeyutl -sign
    /// -rawin`, as `tools/release-key.sh --sign-with-backup` would make it.
    /// A pasted half of some other key would leave the backup unable to sign
    /// anything a binary accepts, which is the one day it is needed.
    #[test]
    fn the_compiled_in_backup_verifies_its_offline_key() {
        let signature = b"6DwS4LArUf4L5Dd9Wf8HSCp+PPBTfNiE+ggtYxLrRkO+bbnDzAgzx99UiB8LoiFhOHiBJeGq9yI1QUceUpPiBg==";
        let keys = release_keys();
        verify(&keys, b"a cctop release archive", signature, "GitHub").expect("verifies");
        let primary_only = &keys[..1];
        assert!(
            verify(
                primary_only,
                b"a cctop release archive",
                signature,
                "GitHub"
            )
            .is_err()
        );
    }

    /// The archive is told apart from its checksum sidecar, which shares its
    /// name up to the extension.
    #[test]
    fn the_archive_is_the_tarball_and_not_its_checksum() {
        let target = "x86_64-unknown-linux-musl";
        let release = published("v0.32.0", &[target]).unwrap();
        let found = archive(&release, target).map(|a| a.name.as_str());
        assert_eq!(found, Some("cctop-x86_64-unknown-linux-musl.tar.gz"));
        assert!(!not_ready("0.32.0", target, "0.31.0").contains("Could not"));
    }

    /// The relaunch that never happened: once the update has renamed the new
    /// binary over the old, `/proc/self/exe` names the old inode with
    /// ` (deleted)` on the end, and exec'ing that fails. Reproduced on a real
    /// process whose file is swapped under it, the way `self_replace` does.
    #[test]
    fn the_relaunch_starts_the_file_now_at_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("cctop");
        std::fs::copy("/bin/sleep", &exe).unwrap();
        let mut child = std::process::Command::new(&exe).arg("5").spawn().unwrap();
        // spawn returns once the vfork parent is released, which the kernel
        // does before the child's new mm is installed: for a moment its
        // /proc exe still names this test binary.
        let proc_exe = format!("/proc/{}/exe", child.id());
        crate::test_wait::eventually_true("the child to exec", || {
            std::fs::read_link(&proc_exe).is_ok_and(|p| p == exe)
        });

        let staged = dir.path().join("cctop.new");
        std::fs::copy("/bin/sleep", &staged).unwrap();
        std::fs::rename(&staged, &exe).unwrap();
        let seen = std::fs::read_link(&proc_exe).unwrap();
        let _ = child.kill();
        let _ = child.wait();

        assert!(
            !seen.exists(),
            "the kernel named a file that exists: {}",
            seen.display()
        );
        assert_eq!(on_disk(seen), exe);
        // A path that is fine is left alone.
        assert_eq!(on_disk(exe.clone()), exe);
    }

    /// The hard stop: the same version is never installed over the same file
    /// twice in a row, whatever made the first one not take.
    #[test]
    fn a_version_installed_at_a_path_is_not_installed_there_again() {
        let exe = Path::new("/usr/local/bin/cctop");
        let last = |version: &str, at: &str| {
            Some(Installed {
                version: version.into(),
                exe: at.into(),
            })
        };
        assert!(already_installed(
            last("0.32.0", "/usr/local/bin/cctop"),
            "0.32.0",
            exe
        ));
        // A newer release is a new install.
        assert!(!already_installed(
            last("0.31.0", "/usr/local/bin/cctop"),
            "0.32.0",
            exe
        ));
        // Another copy of cctop is behind on its own account.
        assert!(!already_installed(
            last("0.32.0", "/home/me/.local/bin/cctop"),
            "0.32.0",
            exe
        ));
        assert!(!already_installed(None, "0.32.0", exe));
    }

    /// Two installs on PATH: the update went to one, the shell runs the other.
    #[test]
    fn an_install_shadowed_on_path_is_named() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let (first, second) = (root.path().join("a"), root.path().join("b"));
        for dir in [&first, &second] {
            std::fs::create_dir(dir).unwrap();
            let bin = dir.join("cctop");
            std::fs::write(&bin, b"").unwrap();
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = std::env::join_paths([&first, &second]).unwrap();
        assert_eq!(
            shadowing(&second.join("cctop"), &path),
            Some(first.join("cctop"))
        );
        assert_eq!(shadowing(&first.join("cctop"), &path), None);
    }

    /// Nothing to report when nothing moved, which is what `--update --force`
    /// on the newest version does.
    #[test]
    fn there_are_no_notes_for_a_version_that_did_not_change() {
        assert!(!show_changes("0.7.5", "0.7.5"));
        assert!(!show_changes("0.7.5", "0.7.4"));
    }

    fn release(tag: &str, body: &str) -> Release {
        Release {
            tag_name: tag.to_string(),
            assets: Vec::new(),
            body: Some(body.to_string()),
        }
    }

    /// What an update prints is the versions strictly after the one being left
    /// and up to the one arriving. The version you were already running is not
    /// news, and a release newer than what you got has not arrived yet — it can
    /// be in the list, since the check and the download are separate requests
    /// and a release can land between them.
    #[test]
    fn the_notes_cover_the_versions_actually_crossed() {
        let list = [
            release("v0.7.4", "later"),
            release("v0.7.3", "third"),
            release("v0.7.2", "second"),
            release("v0.7.1", "first"),
            release("v0.7.0", "already had this"),
        ];
        let picked: Vec<&str> = selected(&list, "0.7.0", "0.7.3")
            .iter()
            .map(|r| r.version())
            .collect();
        // Ascending: someone three versions behind reads forward in time.
        assert_eq!(picked, ["0.7.1", "0.7.2", "0.7.3"]);

        // One step is the ordinary case, and the boundaries hold there too.
        let picked: Vec<&str> = selected(&list, "0.7.2", "0.7.3")
            .iter()
            .map(|r| r.version())
            .collect();
        assert_eq!(picked, ["0.7.3"]);
    }

    /// A line that opens by naming its own version says it twice: the version is
    /// the heading it is printed under. Both spellings appear in this project's
    /// own releases.
    #[test]
    fn a_bullet_does_not_repeat_the_version_above_it() {
        assert_eq!(
            bullets("* release 0.7.3: the signals stop getting lost"),
            ["the signals stop getting lost"]
        );
        assert_eq!(
            bullets("* 0.7.0: shared tabs, and a report"),
            ["shared tabs, and a report"]
        );
        // Nothing left over means nothing to strip.
        assert_eq!(bullets("* release 0.7.3"), ["release 0.7.3"]);
        // And a colon after something that is not a version is just a colon.
        assert_eq!(
            bullets("* fix: the login hint for a named account"),
            ["fix: the login hint for a named account"]
        );
    }

    /// The real body of a real release, which is markdown written for a web
    /// page. What survives is the sentence that says what changed.
    #[test]
    fn a_generated_release_body_becomes_one_line() {
        let body = "## What's Changed\n\
             * Fix the login hint for a named account, and add a run skill that \
             drives the TUI by @flolep2607 in https://github.com/flolep2607/cctop/pull/5\n\
             \n\n**Full Changelog**: https://github.com/flolep2607/cctop/compare/v0.7.1...v0.7.2";
        assert_eq!(
            bullets(body),
            ["Fix the login hint for a named account, and add a run skill that drives the TUI"]
        );
    }

    /// A release that wrote its own notes keeps them: there is no chrome to
    /// strip, and throwing away prose because it is not a bullet would lose the
    /// only bodies worth reading.
    #[test]
    fn a_hand_written_release_body_survives_intact() {
        let body = "A patch, because every line of it fixes something.\n\n                    - **Handoff** briefs travel in the argv now\n                    - Bells reach the tab bar";
        assert_eq!(
            bullets(body),
            [
                "A patch, because every line of it fixes something.",
                "Handoff briefs travel in the argv now",
                "Bells reach the tab bar",
            ]
        );
    }

    /// A release with no notes at all must not be silently skipped — a version
    /// missing from the list reads as though the jump went around it.
    /// The comment GitHub's generated notes open with is the page's, not the
    /// reader's: under a written paragraph it printed as a bullet.
    #[test]
    fn the_generated_notes_comment_is_not_a_note() {
        let body = "Remote tabs grow up.\n\n\
             <!-- Release notes generated using configuration in .github/release.yml at v0.36.3 -->\n\n\
             ## What's Changed\n\
             * Remote tabs reconnect by @flolep2607 in https://github.com/flolep2607/cctop/pull/288\n";
        assert_eq!(
            bullets(body),
            ["Remote tabs grow up.", "Remote tabs reconnect"]
        );
        assert_eq!(without_comments("a <!-- b\nc --> d <!-- e"), "a  d ");
    }

    #[test]
    fn a_release_with_no_notes_is_still_a_release() {
        let empty = Release {
            tag_name: "v0.7.3".into(),
            assets: Vec::new(),
            body: None,
        };
        assert!(bullets(empty.body.as_deref().unwrap_or_default()).is_empty());
        assert_eq!(selected(&[empty], "0.7.2", "0.7.3").len(), 1);
    }

    /// A cargo install is the case the permission check cannot see, because the
    /// directory it would test is writable. Only the executable's location
    /// separates it from a downloaded binary.
    #[test]
    fn cargo_owns_only_what_sits_directly_in_its_bin() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let exe = bin.join("cctop");
        std::fs::write(&exe, b"").unwrap();
        assert!(under(&exe, &bin));

        // A directory below it is not cargo's: nothing cargo installs lands
        // there, so a binary there is somebody else's to replace.
        let nested = bin.join("vendor");
        std::fs::create_dir(&nested).unwrap();
        let deep = nested.join("cctop");
        std::fs::write(&deep, b"").unwrap();
        assert!(!under(&deep, &bin));

        // The ordinary install, which must stay updatable.
        let elsewhere = home.path().join("cctop");
        std::fs::write(&elsewhere, b"").unwrap();
        assert!(!under(&elsewhere, &bin));
    }

    /// Regression: `~/.cargo/bin` reaches `PATH` through a symlink often enough
    /// that comparing the paths as written would call a cargo install a download
    /// and overwrite it.
    #[test]
    fn a_symlinked_cargo_bin_is_still_cargo() {
        let home = tempfile::tempdir().unwrap();
        let real = home.path().join("real-bin");
        std::fs::create_dir(&real).unwrap();
        let exe = real.join("cctop");
        std::fs::write(&exe, b"").unwrap();

        let linked = home.path().join("bin");
        std::os::unix::fs::symlink(&real, &linked).unwrap();
        assert!(under(&exe, &linked), "the link and its target disagreed");
    }

    /// A path that cannot be resolved is not one cargo is managing. Answering
    /// "yes" here would refuse an update that nothing could then perform.
    #[test]
    fn an_unresolvable_path_is_not_a_cargo_install() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        assert!(!under(&bin.join("cctop"), &bin));
    }

    /// The message has to name the command that does work, not only refuse.
    #[test]
    fn the_cargo_message_names_the_command_that_replaces_it() {
        let error = cargo_managed().to_string();
        assert!(
            error.contains("cargo install cctop --force"),
            "got: {error}"
        );
        assert!(error.contains(current_version()), "got: {error}");
    }

    /// The failure every user of the documented install hits, and the one place
    /// the message has to name `sudo` rather than report a bare EACCES.
    ///
    /// Two halves, because the live path between them re-executes the process:
    /// an install directory the user cannot write to really does fail with
    /// `PermissionDenied` — which is what routes it to [`elevate`] — and the
    /// message [`elevate`] falls back to when it has nothing to offer names both
    /// the directory and the command that would work.
    #[test]
    fn an_unwritable_install_directory_names_the_fix() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        let kind = match raw_stage_in(dir.path()) {
            Err(error) => error.kind(),
            // Running as root, where the mode bits don't apply.
            Ok(_) => return,
        };
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(kind, std::io::ErrorKind::PermissionDenied);

        let error = format!("{:#}", unwritable(dir.path()));
        assert!(error.contains("sudo cctop --update"), "got: {error}");
        assert!(error.contains("package manager"), "got: {error}");
        assert!(
            error.contains(&dir.path().display().to_string()),
            "got: {error}"
        );
    }

    /// A startup update into a directory only root can write asks once, and the
    /// answer is the whole decision: a yes goes on to install through sudo with
    /// nothing left to ask, a no starts the version already here. It used to ask
    /// once to decide whether to download and again to install, and threw the
    /// first answer away. `ask` stands in for the terminal, so it is counted
    /// rather than answered, and nothing here runs sudo.
    #[test]
    fn a_startup_update_asks_about_root_at_most_once() {
        use std::cell::Cell;
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        // Running as root, where the mode bits don't apply.
        if raw_stage_in(dir.path()).is_ok() {
            return;
        }
        let run = |recourse, declined, answer| {
            let (asked, announced) = (Cell::new(0), Cell::new(0));
            let outcome = startup_placement(
                dir.path(),
                recourse,
                declined,
                || announced.set(announced.get() + 1),
                || {
                    asked.set(asked.get() + 1);
                    answer
                },
            );
            (outcome, asked.get(), announced.get())
        };

        let (outcome, asked, announced) = run(Recourse::Ask, false, true);
        assert!(matches!(outcome, Startup::Update(Placement::ThroughSudo)));
        assert_eq!((asked, announced), (1, 1));

        let (outcome, asked, _) = run(Recourse::Ask, false, false);
        assert!(matches!(outcome, Startup::Declined));
        assert_eq!(asked, 1);

        // Said no to this release before: not asked again on the next launch.
        let (outcome, asked, announced) = run(Recourse::Ask, true, true);
        assert!(matches!(outcome, Startup::Skip));
        assert_eq!((asked, announced), (0, 0));

        // No one to ask, or root already: a silent skip, as before.
        for recourse in [Recourse::Explain, Recourse::Privileged] {
            let (outcome, asked, announced) = run(recourse, false, true);
            assert!(matches!(outcome, Startup::Skip));
            assert_eq!((asked, announced), (0, 0));
        }
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();

        // Writable: staged beside the binary, with no question at all.
        let (outcome, asked, announced) = run(Recourse::Ask, false, true);
        assert!(matches!(outcome, Startup::Update(Placement::Beside(_))));
        assert_eq!((asked, announced), (0, 1));
    }

    /// Elevating is something the user asks for, never something that happens
    /// to them. Every case here is a case where cctop must *not* run sudo.
    #[test]
    fn sudo_is_only_ever_offered_to_someone_who_can_answer() {
        // The offer, and the only combination that produces it.
        assert_eq!(recourse(false, false, true, true), Recourse::Ask);

        // No sudo to run, and no terminal to ask on: CI, a pipeline, a hook.
        // Both keep the message the user has always got.
        assert_eq!(recourse(false, false, false, true), Recourse::Explain);
        assert_eq!(recourse(false, false, true, false), Recourse::Explain);
        assert_eq!(recourse(false, false, false, false), Recourse::Explain);

        // The recursion guard: the child cctop started under sudo finds the same
        // unwritable directory, and must not offer to elevate a second time —
        // whether or not sudo made it root.
        assert_eq!(recourse(false, true, true, true), Recourse::Explain);
        assert_eq!(recourse(true, true, true, true), Recourse::Privileged);

        // Root already, so the refusal is the filesystem's and not a question of
        // who is asking.
        assert_eq!(recourse(true, false, true, true), Recourse::Privileged);
    }

    /// What gets run as root has to be this binary at this path, since that is
    /// the file being replaced — and sudo's `secure_path` means a bare `cctop`
    /// is not a way to name it.
    #[test]
    fn the_elevated_command_names_the_running_binary_by_path() {
        let argv = sudo_install_argv(
            Path::new("/usr/local/bin/cctop"),
            Path::new("/tmp/cctop-update-x/cctop"),
            "ab12",
        );
        assert_eq!(
            argv,
            [
                "sudo",
                "--",
                "/usr/local/bin/cctop",
                "--install-update",
                "/tmp/cctop-update-x/cctop",
                "ab12"
            ]
        );
        // And never `--update`: that would make root download, and root may
        // have no route to GitHub that the user's proxy settings gave them.
        assert!(!argv.iter().any(|a| a == "--update"));
    }

    /// The root half installs only the file the user's half hashed.
    #[test]
    fn a_staged_binary_that_changed_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let staged = dir.path().join("cctop");
        std::fs::write(&staged, b"the downloaded release").expect("write");
        let digest = sha256_of(&staged).expect("hash");
        assert_eq!(digest.len(), 64);
        // Swapped between the two halves.
        std::fs::write(&staged, b"something else").expect("write");
        let error = format!(
            "{:#}",
            install_staged(staged.to_str().expect("utf-8"), &digest).unwrap_err()
        );
        assert!(
            error.contains("changed after it was downloaded"),
            "got: {error}"
        );
    }

    /// Root has no fix to suggest, so it must not send the user back to sudo —
    /// and it still has to name the one thing that might explain it.
    #[test]
    fn a_root_failure_does_not_point_at_sudo() {
        let error = format!("{:#}", read_only(Path::new("/usr/local/bin")));
        assert!(!error.contains("sudo"), "got: {error}");
        assert!(error.contains("/usr/local/bin"), "got: {error}");
        assert!(error.contains("read-only"), "got: {error}");
        assert!(error.contains("package manager"), "got: {error}");
    }

    #[test]
    fn version_ordering_only_moves_forward() {
        assert!(is_newer("0.1.8", "0.1.7"));
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.7", "0.1.7"));
        assert!(!is_newer("0.1.6", "0.1.7"));
        // Differing lengths compare on the shared prefix, then on the extra parts.
        assert!(is_newer("0.1.7.1", "0.1.7"));
        assert!(!is_newer("0.1.7", "0.1.7.1"));
        // A pre-release of the current version is not an upgrade.
        assert!(!is_newer("0.1.7-rc1", "0.1.7"));
        // Garbage must never read as newer.
        assert!(!is_newer("not-a-version", "0.1.7"));
        assert!(!is_newer("", "0.1.7"));
    }

    #[test]
    fn every_released_target_is_reachable() {
        // The running platform must map to a published asset, or `--update`
        // could never work on the machines CI builds for.
        if matches!(std::env::consts::ARCH, "x86_64" | "aarch64") {
            assert!(asset_target().is_some(), "no asset for this platform");
        }
    }

    #[test]
    fn unpack_takes_only_the_executable_from_a_tarball() {
        let mut tar = tar::Builder::new(Vec::new());
        let payload = b"#!/bin/sh\necho hi\n";
        // A decoy that must be ignored, and the binary under a nested path: the
        // destination comes from the staging directory, never from the archive.
        for name in ["README.md", "dist/nested/cctop"] {
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header.clone(), name, &payload[..])
                .unwrap();
        }
        let raw = tar.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &raw).unwrap();
        let archive = gz.finish().unwrap();

        let dir = tempfile::tempdir().unwrap();
        let out = unpack(&archive, dir.path()).unwrap();

        // Flat in the staging directory, ignoring the archive's own path.
        assert_eq!(out, dir.path().join("cctop"));
        assert_eq!(std::fs::read(&out).unwrap(), payload);
        assert!(!dir.path().join("dist").exists());
        assert!(!dir.path().join("README.md").exists());
    }

    #[test]
    fn unpack_reports_an_archive_without_the_binary() {
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(3);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, "README.md", &b"hi\n"[..])
            .unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &tar.into_inner().unwrap()).unwrap();
        let archive = gz.finish().unwrap();

        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(&archive, dir.path()).is_err());
    }
}
