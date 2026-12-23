//! Account-level usage limits, read from each provider's usage endpoint.

use crate::config;
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const HTTP_TIMEOUT: Duration = Duration::from_secs(5);

/// Baseline gap between usage checks of one account.
///
/// Quota moves slowly, and the endpoints throttle aggressively — a 30s poll was
/// enough to earn a sustained 429 with a ~15 minute `retry-after`. When a
/// provider asks for longer, `retry_delay_secs` honours that instead.
pub const INTERVAL_SECS: u64 = 300;

/// One rate-limit window.
#[derive(Debug, Clone, Serialize)]
pub struct Window {
    pub label: &'static str,
    pub pct: u32,
    /// Fixed length of this window, when the provider documents one.
    pub duration: Option<Duration>,
    /// Reset time as a Unix timestamp in seconds.
    pub resets_at: Option<i64>,
}

/// A [`Window`] as the usage cache holds it. Read through this because a
/// derived `Deserialize` of a `&'static str` could only borrow from input that
/// lives forever, which a file read is not.
#[derive(Deserialize)]
struct StoredWindow {
    label: String,
    pct: u32,
    duration: Option<Duration>,
    resets_at: Option<i64>,
}

impl<'de> Deserialize<'de> for Window {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = StoredWindow::deserialize(d)?;
        Ok(Window {
            // Back to the `&'static str` the fetchers would have produced.
            label: intern(&w.label),
            pct: w.pct,
            duration: w.duration,
            resets_at: w.resets_at,
        })
    }
}

/// `label` as a `&'static str`, leaked once per distinct label.
///
/// A label is mostly "5h" or "7d", but the server names its scoped meters
/// ("7d Fable"), and every poll and cache read would otherwise build one.
/// ponytail: leaks one string per distinct meter name the server ever sends,
/// a handful; make `Window::label` a `Cow` if that stops being true.
fn intern(label: &str) -> &'static str {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    match label {
        "5h" => "5h",
        "7d" => "7d",
        "cr" => "cr",
        _ => {
            let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = seen.iter().find(|s| **s == label) {
                return s;
            }
            let s: &'static str = Box::leak(label.to_owned().into_boxed_str());
            seen.push(s);
            s
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderQuota {
    pub plan: Option<String>,
    pub windows: Vec<Window>,
    pub limit_reached: bool,
}

/// Why a provider's usage figures are or aren't available.
///
/// The reasons are worth distinguishing: an expired sign-in needs the user to do
/// something, a rate-limit resolves on its own, and "not signed in" is neither.
/// Collapsing them all into one message tells the user nothing actionable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum ProviderStatus {
    #[default]
    Pending,
    Ok(ProviderQuota),
    /// Credential is an API key, so usage is billed rather than capped.
    ApiBilling,
    NotSignedIn,
    /// Sign-in expired; the user must re-authenticate.
    Expired,
    /// The usage endpoint will not give this credential its limits.
    ///
    /// A 403 rather than a 401: the credential authenticated and was refused
    /// the read. A `claude setup-token` token is documented as able to make
    /// model requests and nothing else, so for a token account this is the
    /// normal state and not a fault — it is what an account that works but
    /// cannot be measured looks like, and it must not read as "expired",
    /// which says the account cannot be used at all.
    NoLimits,
    /// Throttled. `retry_at` is a Unix timestamp when known.
    RateLimited {
        retry_at: Option<i64>,
    },
    Unavailable(String),
}

#[derive(Debug, Clone)]
pub struct Quota {
    pub fetched: bool,
    /// One entry per Claude profile, in the order
    /// [`config::profiles_for`] lists them.
    ///
    /// A profile is an account with its own subscription and its own limits, so
    /// one figure cannot stand for all of them. It used to: the poller read
    /// whichever credentials `$CLAUDE_CONFIG_DIR` named and put that on every
    /// pane, so a tab running as somebody's work login showed their personal
    /// account's usage — wrong in the direction that matters, since the number
    /// is consulted to decide whether there is room to keep working.
    pub claude: Vec<ProfileQuota>,
    /// One entry per Codex profile, for the same reason: a second
    /// subscription exists because the first one runs out of window, so the
    /// figure that decides whether there is room to keep working has to be the
    /// one belonging to the account the pane is running as.
    pub codex: Vec<ProfileQuota>,
}

/// One account's limits, and which profile they belong to.
#[derive(Debug, Clone)]
pub struct ProfileQuota {
    pub profile: String,
    pub status: ProviderStatus,
    /// Carried so the panel can name the right repair for a sign-in that has
    /// gone: `claude login` fixes a directory's credentials and does nothing at
    /// all for a token in cctop's config, which only `--add-account` replaces.
    pub source: config::AccountSource,
}

/// Every profile of `provider`'s, pending — so a panel can say it is checking
/// rather than claiming an account has no limits before it has looked.
fn pending_for(provider: crate::pricing::Provider) -> Vec<ProfileQuota> {
    config::accounts_for(provider)
        .iter()
        .map(|p| ProfileQuota {
            profile: p.name.clone(),
            status: ProviderStatus::Pending,
            source: p.source,
        })
        .collect()
}

impl Default for Quota {
    fn default() -> Self {
        Quota {
            fetched: false,
            claude: pending_for(crate::pricing::Provider::Claude),
            codex: pending_for(crate::pricing::Provider::Codex),
        }
    }
}

impl Quota {
    /// The limits for `profile`, or the default profile's when a pane does not
    /// name one — which is every pane started before there was a choice to make.
    pub fn claude_for(&self, profile: Option<&str>) -> Option<&ProviderStatus> {
        Self::lookup(&self.claude, profile)
    }

    /// The same, for Codex.
    pub fn codex_for(&self, profile: Option<&str>) -> Option<&ProviderStatus> {
        Self::lookup(&self.codex, profile)
    }

    fn lookup<'a>(qs: &'a [ProfileQuota], profile: Option<&str>) -> Option<&'a ProviderStatus> {
        match profile {
            Some(name) => qs.iter().find(|q| q.profile == name).map(|q| &q.status),
            None => qs.first().map(|q| &q.status),
        }
    }
}

/// How long a credential the usage endpoint refused waits to be asked again.
///
/// Six hours rather than never: an endpoint that starts serving tokens one day
/// should show up the same day, without anyone re-adding the account.
const NO_LIMITS_RECHECK_SECS: u64 = 6 * 60 * 60;

/// How the outcome of a fetch should pace the next one.
impl ProviderStatus {
    /// Seconds to wait before polling this provider again.
    pub fn retry_delay_secs(&self, default: u64) -> u64 {
        match self {
            // Honour the server's own backoff, with a small margin. Ignoring it
            // is what got us throttled in the first place.
            ProviderStatus::RateLimited { retry_at: Some(at) } => {
                let remaining = at - chrono::Utc::now().timestamp();
                (remaining.max(0) as u64 + 15).max(default)
            }
            ProviderStatus::RateLimited { retry_at: None } => default.max(900),
            // Nothing will change until the user acts, so stop hammering.
            ProviderStatus::Expired | ProviderStatus::NotSignedIn => 900,
            ProviderStatus::ApiBilling => 3600,
            // A refusal is a property of the credential, which does not change
            // until the account is re-added — and that is a new token, a new
            // cache key, and so asked at once anyway. Every retry before then
            // spends a request from the token's own budget to learn nothing.
            ProviderStatus::NoLimits => NO_LIMITS_RECHECK_SECS,
            _ => default,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Account {
    pub email: Option<String>,
    pub organization: Option<String>,
}

// ---------------------------------------------------------------------------
// Credentials
// ---------------------------------------------------------------------------

enum Credential {
    OAuth(String),
    ApiKey,
    None,
}

/// API keys and OAuth access tokens both start with `sk-ant-`, so the longer
/// `sk-ant-api` prefix is what distinguishes them. Getting this wrong would
/// report subscription accounts as API-billed.
fn is_api_key(token: &str) -> bool {
    token.starts_with("sk-ant-api")
}

/// Pull an access token out of the stored credential blob.
///
/// Current Claude Code stores JSON; very old builds stored a bare token string.
fn extract_claude_token(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(s) {
        Ok(v) => {
            let oauth = v.get("claudeAiOauth");
            for path in [
                oauth.and_then(|o| o.get("accessToken")),
                oauth.and_then(|o| o.get("access_token")),
                v.get("accessToken"),
                v.get("access_token"),
            ] {
                if let Some(t) = path.and_then(Value::as_str) {
                    return Some(t.to_string());
                }
            }
            None
        }
        Err(_) => Some(s.to_string()),
    }
}

fn read_claude_credential_in(profile: &config::Profile, is_default: bool) -> Credential {
    // Claude Code prefers this variable over anything it has stored, so a
    // session started with it spends an account cctop would otherwise never
    // read. One variable is one value per machine, though — the same argument
    // that keeps the keychain and `~/.claude.json` to the default profile below
    // — so it answers for that profile alone rather than being reported as
    // every profile's usage.
    if is_default && let Ok(tok) = std::env::var("CLAUDE_CODE_OAUTH_TOKEN") {
        let tok = tok.trim();
        if !tok.is_empty() {
            return classify(tok);
        }
    }

    // A token the user typed in beats one that was discovered: it is the only
    // way to say "poll this account, not whatever is in that directory", and a
    // silently-ignored token is worse than none.
    if let Some(tok) = stored_token(&profile.name) {
        return classify(&tok);
    }

    // `~/.claude.json` is the account file Claude Code writes beside its config
    // directory, and there is only one of it — so it answers for the default
    // profile alone. A named profile has to prove itself from its own
    // credentials or count as signed out.
    let mut candidates = vec![profile.dir.join(".credentials.json")];
    if is_default {
        candidates.push(config::HOME.join(".claude.json"));
    }
    for path in candidates {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        // ~/.claude.json carries a different shape.
        if let Ok(v) = serde_json::from_str::<Value>(&text)
            && v.get("oauthAccount").is_some()
        {
            if v.get("primaryApiKey")
                .and_then(Value::as_str)
                .is_some_and(is_api_key)
            {
                return Credential::ApiKey;
            }
            let tok = v
                .get("oauthAccount")
                .and_then(|o| o.get("accessToken").or_else(|| o.get("access_token")))
                .and_then(Value::as_str);
            if let Some(tok) = tok {
                return if is_api_key(tok) {
                    Credential::ApiKey
                } else {
                    Credential::OAuth(tok.to_string())
                };
            }
            // No token under `oauthAccount` — fall through to the generic
            // extraction below rather than skipping the file entirely.
        }
        if let Some(tok) = extract_claude_token(&text) {
            return if is_api_key(&tok) {
                Credential::ApiKey
            } else {
                Credential::OAuth(tok)
            };
        }
    }
    Credential::None
}

fn classify(token: &str) -> Credential {
    if is_api_key(token) {
        Credential::ApiKey
    } else {
        Credential::OAuth(token.to_string())
    }
}

/// The token stored for `profile`, if any: sealed in `secrets.enc`, or still in
/// plain text in the config when that will not open (see [`crate::secrets`]).
///
/// Keyed by profile name so it reads as the same list of accounts everything
/// else shows — `accounts.work.token` is the token for the `work` profile, the
/// one the PROFILE column and the limits panel already call `work`.
fn stored_token(profile: &str) -> Option<String> {
    crate::secrets::get(&crate::secrets::account_token_key(profile))
}

/// Add one or more Claude accounts, starting with `first`.
///
/// On a terminal this walks the user through it: pick a full login or a token,
/// sign in as the right account, let cctop run `claude auth login` or `claude
/// setup-token`, see that it works, and go again for the next one. The browser
/// step is the one people get wrong — both commands authorise whichever
/// claude.ai login the browser already has, so a second account run straight
/// after the first silently signs in as the first again.
///
/// Piped, it reads a single token from stdin and stores it, as it always has:
/// `cctop --add-account work < token.txt` is a script's way in. A full login
/// needs a browser and a person at it, so a script is not offered one.
pub fn add_account(first: &str) -> anyhow::Result<()> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        let token = read_line()?;
        if token.is_empty() {
            anyhow::bail!("no token given; nothing written");
        }
        return store_token(first, &token);
    }
    let mut name = first.to_string();
    for n in 1.. {
        let again = if n > 1 {
            " — not the one\n     you just added: sign out, or use a private window"
        } else {
            ""
        };
        // Checked here and not for a piped token, which has always been taken
        // as named: a full login's name becomes a directory under $HOME, and
        // `cctop as <name>` has to survive a shell.
        if !valid_account_name(&name) {
            eprintln!(
                "! '{name}' will not do: an account name is letters, digits, - _ and . only."
            );
        } else {
            match ask_kind(&name)? {
                Choice::Login => add_login(&name, again)?,
                Choice::Token => add_token(&name, again)?,
                Choice::Skip => eprintln!("Nothing added for '{name}'."),
            }
        }
        eprint!("\nAdd another account? Name it, or press Enter to finish: ");
        name = read_line()?;
        if name.is_empty() {
            break;
        }
    }
    eprintln!(
        "Switch accounts in the launcher with `p`, or from a shell with\n\
         \x20 cctop as <name> claude"
    );
    Ok(())
}

/// Which kind of account the walkthrough makes: the two the TUI's `+ account`
/// popup offers, for the same reason — each keeps something the other gives up.
#[derive(Debug, PartialEq, Eq)]
enum Choice {
    /// `claude auth login` into `~/.claude-<name>`.
    Login,
    /// `claude setup-token`, kept in cctop's config.
    Token,
    /// Neither, for now: an empty answer, which is also what a closed stdin
    /// reads as, so it must not be asked again forever.
    Skip,
}

/// An answer to [`ask_kind`], or `None` for one that is neither and wants
/// asking again.
fn parse_choice(answer: &str) -> Option<Choice> {
    match answer.trim().to_ascii_lowercase().as_str() {
        "" => Some(Choice::Skip),
        "f" | "full" | "full login" | "login" => Some(Choice::Login),
        "t" | "token" => Some(Choice::Token),
        _ => None,
    }
}

/// Ask which kind `name` is, in the popup's words, since the tradeoff is the
/// whole of the choice.
fn ask_kind(name: &str) -> anyhow::Result<Choice> {
    eprintln!(
        "\nAdding Claude account '{name}'. Which kind?\n\
         \x20 [f] full login  its own ~/.claude-{name}, everything works\n\
         \x20 [t] token       shares ~/.claude history, but no Remote Control\n\
         \x20                 or claude.ai connectors"
    );
    loop {
        eprint!("f or t (Enter to skip it): ");
        let answer = read_line()?;
        match parse_choice(&answer) {
            Some(choice) => return Ok(choice),
            None => eprintln!("! '{answer}' is neither."),
        }
    }
}

/// How a full login went.
#[derive(Debug, PartialEq, Eq)]
enum Login {
    /// The directory had credentials before anything ran, so nothing did.
    Already,
    Landed,
    /// The command ran and left no credentials behind.
    Missed,
}

/// Log `dir` in with `run`, unless it already is.
///
/// Refusing an account that is already logged in, rather than logging in
/// again, is the point: a second `auth login` into the same directory replaces
/// its credentials with whichever account the browser holds now, which is
/// usually not the one the directory was named for. `run` is the command, so a
/// test can stand in for the browser.
fn log_in(
    dir: &Path,
    again: &str,
    run: impl FnOnce(&Path) -> std::io::Result<std::process::ExitStatus>,
) -> anyhow::Result<Login> {
    if login_landed(dir) {
        return Ok(Login::Already);
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| anyhow::anyhow!("could not create {}: {e}", dir.display()))?;
    eprintln!(
        "  1. In your browser, be signed in to claude.ai as that account{again}.\n\
         \x20 2. cctop runs `claude auth login` for {}: approve it in the browser.",
        crate::util::tildify(&dir.to_string_lossy())
    );
    match run(dir) {
        Ok(status) if !status.success() => {
            eprintln!("! `claude auth login` exited with {status}.")
        }
        Ok(_) => {}
        Err(e) => eprintln!("! Could not run `claude auth login` ({e})."),
    }
    // Judged by what it left behind rather than how it exited: the
    // credentials file is the account, and nothing else says so afterwards.
    Ok(if login_landed(dir) {
        Login::Landed
    } else {
        Login::Missed
    })
}

/// The full-login half of the walkthrough.
fn add_login(name: &str, again: &str) -> anyhow::Result<()> {
    // `--add-account` alone names `default`, and `~/.claude-default` would be
    // discovered as a second account of that name beside `~/.claude`.
    if name == "default" {
        eprintln!(
            "! `default` is ~/.claude itself; log that in with `claude auth login`,\n\
             \x20 or name this account something else."
        );
        return Ok(());
    }
    let dir = config::claude_login_dir(name);
    let shown = crate::util::tildify(&dir.to_string_lossy());
    // The terminal inherited rather than captured: the command prints the
    // sign-in link for when no browser opens, and can ask for a code back.
    let outcome = log_in(&dir, again, |dir| {
        std::process::Command::new("claude")
            .args(["auth", "login", "--claudeai"])
            .env("CLAUDE_CONFIG_DIR", dir)
            .status()
    })?;
    match outcome {
        Login::Already => {
            eprintln!("{shown} is already logged in — it is in the launcher as {name}.")
        }
        Login::Missed => eprintln!(
            "! `claude auth login` ended without logging in; nothing was added for '{name}'."
        ),
        Login::Landed => {
            eprintln!("Logged in: {shown} is account '{name}', with a history of its own.");
            eprintln!("  Checking it against the usage endpoint…");
            let profile = config::Profile {
                provider: crate::pricing::Provider::Claude,
                name: name.to_string(),
                dir,
                source: config::AccountSource::Directory,
            };
            eprintln!("  {}", describe(&fetch_claude(&profile)));
        }
    }
    Ok(())
}

/// The token half of the walkthrough.
fn add_token(name: &str, again: &str) -> anyhow::Result<()> {
    eprintln!(
        "  1. In your browser, be signed in to claude.ai as that account{again}.\n\
         \x20 2. cctop runs `claude setup-token`: approve it in the browser, and it\n\
         \x20    prints a token that lasts a year.\n\
         \x20 3. Paste that token back here."
    );
    eprint!("Press Enter to run `claude setup-token`, or paste a token you already have: ");
    let mut token = read_line()?;
    if token.is_empty() {
        match std::process::Command::new("claude")
            .arg("setup-token")
            .status()
        {
            Ok(status) if !status.success() => {
                eprintln!("! `claude setup-token` exited with {status}.")
            }
            Ok(_) => {}
            Err(e) => eprintln!("! Could not run `claude setup-token` ({e}); run it yourself."),
        }
        eprint!("\nPaste the token it printed: ");
        token = read_line()?;
    }
    if token.is_empty() {
        eprintln!("No token given; nothing written for '{name}'.");
    } else {
        store_token(name, &token)?;
        eprintln!("  Checking it against the usage endpoint…");
        // The panel folds a 401 into "no limits for a token"; here, with the
        // token just pasted, the difference is still worth a line, since a
        // clipped paste is the likeliest cause of one.
        let mut raw = None;
        let folded = cached(&token, || {
            let status = claude_usage(&token);
            raw = Some(status.clone());
            for_source(config::AccountSource::Token, status)
        });
        eprintln!("  {}", describe_token(raw.as_ref().unwrap_or(&folded)));
    }
    Ok(())
}

fn read_line() -> anyhow::Result<String> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

/// One line on what the usage endpoint said about a freshly stored token.
fn describe(status: &ProviderStatus) -> String {
    match status {
        ProviderStatus::Ok(q) => {
            let windows: Vec<String> = q
                .windows
                .iter()
                .map(|w| format!("{} {}%", w.label, w.pct))
                .collect();
            format!("✓ Works — {}", windows.join(", "))
        }
        ProviderStatus::Expired => {
            "! Refused as expired or invalid. Check the whole token was pasted, then run this again.".into()
        }
        ProviderStatus::RateLimited { .. } => {
            "· Stored; the usage endpoint is rate-limiting, so it is unchecked for now.".into()
        }
        ProviderStatus::ApiBilling => "· That is an API key: billed per use, with no limits to show.".into(),
        ProviderStatus::NoLimits => {
            "· Its limits cannot be read with this credential, so the panel will not show them.".into()
        }
        other => format!("· Stored, but could not check it: {other:?}"),
    }
}

/// The same line for a pasted `claude setup-token` token, which the usage
/// endpoint may refuse while the token works fine for sessions.
fn describe_token(status: &ProviderStatus) -> String {
    match status {
        ProviderStatus::NoLimits => {
            "· Stored. Limits cannot be read with a token, so the panel will say \"no limits for a token\".".into()
        }
        ProviderStatus::Expired => {
            "· Stored, but the usage endpoint did not accept it (401). That may only mean a token \
             cannot read limits; if sessions with it fail too, check the whole token was pasted \
             and run this again."
                .into()
        }
        other => describe(other),
    }
}

/// Store `token` as `profile`'s, saying on stderr what that means.
fn store_token(profile: &str, token: &str) -> anyhow::Result<()> {
    save_token(profile, token)?;
    eprintln!(
        "Stored a token for profile '{profile}', encrypted, in {}.",
        crate::secrets::Store::current().enc.display()
    );

    if !is_api_key(token) && !token.starts_with("sk-ant-oat") {
        eprintln!("! That does not look like a `claude setup-token` token.");
    }
    // A name with no `~/.claude-<name>` behind it is the ordinary case for a
    // token, not a mistake: it is an account whose sessions live in the one
    // `~/.claude` with everything else. Say which of the two happened, because
    // it decides whether the account will ever label a row.
    if config::profile_named(crate::pricing::Provider::Claude, profile).is_none() {
        eprintln!(
            "  No `~/.claude-{profile}` directory, so this is a token-only account: its\n\
             \x20 limits get a column of their own, and its sessions stay in ~/.claude\n\
             \x20 with the rest. Start one with `cctop as {profile} claude`."
        );
    }
    Ok(())
}

/// Store `token` as `profile`'s, sealed in `secrets.enc` rather than in the
/// config, printing nothing — the TUI calls this with the terminal in raw
/// mode, where a stray line is garbage on the dashboard.
///
/// The config is not written: an account's name is the key it is stored
/// under, and [`config::refresh_launchable`] finds it there.
pub fn save_token(profile: &str, token: &str) -> anyhow::Result<()> {
    crate::secrets::set(&crate::secrets::account_token_key(profile), token.trim())?;
    // Launchable at once, and polled at once, rather than after a restart and
    // after the next interval: the account was added to be used.
    config::refresh_launchable();
    NUDGE.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// Whether `claude auth login` under `dir` finished: it leaves its credentials
/// there, and nothing else says so once the process has gone.
///
/// Makes the account launchable and polled at once when it did, the way
/// [`save_token`] does for a token.
pub fn login_landed(dir: &Path) -> bool {
    if !dir.join(".credentials.json").is_file() {
        return false;
    }
    config::refresh_launchable();
    NUDGE.store(true, std::sync::atomic::Ordering::Relaxed);
    true
}

/// Set when an account has just been added, so the poller asks about it now
/// rather than at its next interval. The usage cache answers for every other
/// account, so this costs one request: the new one's.
pub static NUDGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A name an account can go by: the TOML key, the launcher entry, and the
/// argument to `cctop as`, so nothing a shell or a table header would trip on.
pub fn valid_account_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The token `claude setup-token` printed, read off its screen.
///
/// The TUI runs `setup-token` in a terminal of its own rather than asking for a
/// paste, so this is how the token gets back. Too short to be whole means it is
/// not there yet — the screen is read on every tick, including mid-draw.
pub fn token_on_screen(screen: &vt100::Screen) -> Option<String> {
    let token = run_on_screen(screen, "sk-ant-oat", |c| {
        c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
    })?;
    (token.len() >= 60).then_some(token)
}

/// The sign-in link `setup-token` prints for when no browser opened — the
/// usual case over ssh or under WSL.
pub fn link_on_screen(screen: &vt100::Screen) -> Option<String> {
    run_on_screen(screen, "https://", |c| !c.is_whitespace())
}

/// The first run of `ok` characters starting with `prefix`, joined across the
/// rows it was wrapped onto.
///
/// Whoever drew it may have wrapped it — the terminal, or the program, which
/// breaks a long word with a real newline at the width it was given. Both look
/// the same from here: a run that reaches the right edge, carried on at the
/// start of the next row. One column of slack, since some renderers leave the
/// last one empty.
fn run_on_screen(
    screen: &vt100::Screen,
    prefix: &str,
    ok: impl Fn(char) -> bool,
) -> Option<String> {
    let (_, width) = screen.size();
    let rows: Vec<String> = screen.rows(0, width).collect();
    let (first, at) = rows
        .iter()
        .enumerate()
        .find_map(|(i, row)| row.find(prefix).map(|at| (i, at)))?;
    let mut out: String = rows[first][at..].chars().take_while(|c| ok(*c)).collect();
    // Columns, not chars: a wide character before the run takes two of them,
    // and counting it as one ended the run a row early.
    let mut end = util::cells(&rows[first][..at]) + util::cells(&out);
    for row in &rows[first + 1..] {
        if end + 1 < width as usize {
            break;
        }
        let trimmed = row.trim_start();
        let more: String = trimmed.chars().take_while(|c| ok(*c)).collect();
        if more.is_empty() {
            break;
        }
        // The indent is spaces, so its bytes are its columns.
        end = row.len() - trimmed.len() + util::cells(&more);
        out.push_str(&more);
    }
    Some(out)
}

/// `cctop as <account> <agent> [args…]`: run the agent spending a stored token
/// account's subscription.
///
/// This is how a token account is launched at all. The launcher cannot put the
/// token in the argv it hands rmux — that is readable by every `ps` on the
/// machine — so it puts this command there instead, naming the account, and
/// the token travels only in the child's environment, which is the owner's
/// alone to read.
pub fn run_as(args: &[String]) -> anyhow::Result<i32> {
    use std::os::unix::process::CommandExt;
    let [name, command, rest @ ..] = args else {
        anyhow::bail!("usage: cctop as <account> <agent> [args…]");
    };
    let mut cmd = std::process::Command::new(command);
    cmd.args(rest);
    // A full login is its directory, and pointing Claude Code at it is all
    // there is to launching under it — the credentials are already in there.
    if stored_token(name).is_none()
        && let Some(account) = config::accounts_for(crate::pricing::Provider::Claude)
            .into_iter()
            .find(|p| p.name == *name && p.source == config::AccountSource::Directory)
    {
        cmd.env("CLAUDE_CONFIG_DIR", &account.dir);
        return Err(anyhow::anyhow!("could not run {command}: {}", cmd.exec()));
    }
    let Some(token) = stored_token(name) else {
        // The likelier story when the sealed file will not open: the account
        // is there, and its token cannot be read.
        if let Some(problem) = crate::secrets::problem() {
            anyhow::bail!("no token for '{name}'. {problem}");
        }
        anyhow::bail!("no account named '{name}'; add one with `+ account` in cctop");
    };
    cmd.env("CLAUDE_CODE_OAUTH_TOKEN", token)
        // Claude Code prefers either of these to the OAuth token, so one left
        // in the shell would quietly bill an API key instead of the account
        // that was asked for.
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN");
    Err(anyhow::anyhow!("could not run {command}: {}", cmd.exec()))
}

/// Which token account the Claude process `pid` is running under, if any.
///
/// A token account keeps its transcripts in the default directory — that is
/// the point of it — so the path a session was read out of says `default` for
/// every one of them. The process knows better: `cctop as` handed it the token
/// in its environment, and `/proc/<pid>/environ` is readable by the user who
/// owns the process and nobody else. Compared here and dropped; the token is
/// never returned, logged or put anywhere.
///
/// `None` for a process that has ended, one that is not ours, and one that
/// carries no token or a token cctop does not hold — which is the right answer
/// for each, since none of them names an account this machine can launch.
pub fn token_account_of(pid: u32) -> Option<String> {
    let environ = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    token_account_in(&environ, &crate::secrets::all())
}

/// [`token_account_of`], on an environment block and the stored secrets.
fn token_account_in(environ: &[u8], secrets: &crate::secrets::Secrets) -> Option<String> {
    let token = environ
        .split(|b| *b == 0)
        .find_map(|var| var.strip_prefix(b"CLAUDE_CODE_OAUTH_TOKEN="))
        .and_then(|v| std::str::from_utf8(v).ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())?;
    crate::secrets::account_tokens(secrets)
        .find(|(_, held)| held.trim() == token)
        .map(|(name, _)| name.to_string())
}

/// Parse `text` as the TOML of `path`, or say where it broke.
///
/// A refusal says the path, the line and column, and what the parser
/// wanted — and never what the line held. `toml_edit`'s own `Display`
/// prints the offending source under the caret, and this is the file the
/// Cloudflare tunnel token and the API token live in: a parse error is
/// most likely *about* a secret, half-quoted or unquoted. `message()`
/// carries the grammar instead — `expected \`=\`` — which names no value.
/// The one message that quotes something the file said is `duplicate key`,
/// which names the key: a table header is an identifier rather than a
/// value, but a pasted token is a token whether it stands in a value or a
/// key, so that name goes too. The span still gives the position, so the
/// line a person must open is pointed at without its contents being
/// repeated.
pub(crate) fn parse_toml(path: &Path, text: &str) -> anyhow::Result<toml_edit::DocumentMut> {
    text.parse::<toml_edit::DocumentMut>()
        .map_err(|e: toml_edit::TomlError| {
            let where_ = match e.span() {
                Some(span) => {
                    let at = span.start.min(text.len());
                    let line = text[..at].matches('\n').count() + 1;
                    let column = at - text[..at].rfind('\n').map_or(0, |nl| nl + 1) + 1;
                    format!(" at line {line}, column {column}")
                }
                None => String::new(),
            };
            // The key a duplicate was found on: everything the parser puts in
            // backticks that is a name rather than punctuation.
            let what = e
                .message()
                .lines()
                .map(|line| match line.split_once("duplicate key `") {
                    Some((head, rest)) => format!("{head}duplicate key `<key>`{}", {
                        let close = rest.find('`').unwrap_or(rest.len());
                        &rest[close..]
                    }),
                    None => line.to_string(),
                })
                .collect::<Vec<_>>()
                .join("\n");
            anyhow::anyhow!(
                "{} is not valid TOML{where_} ({what}); fix it first",
                path.display(),
            )
        })
}

fn read_codex_token_in(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("auth.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    v.get("tokens")
        .and_then(|t| t.get("access_token"))
        .or_else(|| v.get("access_token"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

// ---------------------------------------------------------------------------
// Account identity
// ---------------------------------------------------------------------------

pub fn claude_account() -> Option<Account> {
    let text = std::fs::read_to_string(config::HOME.join(".claude.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let oa = v.get("oauthAccount")?;
    Some(Account {
        email: oa
            .get("emailAddress")
            .and_then(Value::as_str)
            .map(str::to_string),
        organization: oa
            .get("organizationName")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Decode the identity claims from a JWT payload without verifying it.
///
/// This only reads the local token to display who is signed in; it is never
/// used as an authorization decision, so signature verification isn't relevant.
fn jwt_claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = util::b64_decode(payload)?;
    serde_json::from_slice(&bytes).ok()
}

pub fn codex_account() -> Option<Account> {
    let text = std::fs::read_to_string(config::CODEX_HOME.join("auth.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let id_token = v.get("tokens")?.get("id_token")?.as_str()?;
    let claims = jwt_claims(id_token)?;
    Some(Account {
        email: claims
            .get("email")
            .and_then(Value::as_str)
            .map(str::to_string),
        organization: None,
    })
}

// ---------------------------------------------------------------------------
// Fetching
// ---------------------------------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        // ureq treats non-2xx as `Err` by default, which would route 429 and 401
        // into the generic transport-error arm and lose the distinction between
        // "throttled" and "signed out". We want to inspect the status ourselves.
        .http_status_as_error(false)
        .build()
        .into()
}

/// Outcome of a usage request, keeping the status so the UI can explain itself.
enum Fetched {
    Body(Value),
    Failed(ProviderStatus),
}

fn get_json(req: ureq::RequestBuilder<ureq::typestate::WithoutBody>) -> Fetched {
    let mut resp = match req.call() {
        Ok(r) => r,
        Err(e) => return Fetched::Failed(ProviderStatus::Unavailable(short_error(&e))),
    };
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let code = resp.status().as_u16();
    if let Some(failed) = refusal(code, retry_after.as_deref(), chrono::Utc::now().timestamp()) {
        return Fetched::Failed(failed);
    }
    match resp.body_mut().read_to_string() {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(v) => Fetched::Body(v),
            Err(_) => Fetched::Failed(ProviderStatus::Unavailable("bad response".into())),
        },
        Err(e) => Fetched::Failed(ProviderStatus::Unavailable(short_error(&e))),
    }
}

/// What a non-success answer from a usage endpoint means, or `None` for a
/// success. Pure, so the mapping is tested without a network.
///
/// 401 and 403 used to be one answer, "expired". They are not the same thing:
/// 401 is a credential that did not authenticate, 403 one that did and was
/// refused this read — which is every `claude setup-token` token, since those
/// are scoped to model requests. Folding them sent people to re-add accounts
/// that were working.
fn refusal(code: u16, retry_after: Option<&str>, now: i64) -> Option<ProviderStatus> {
    match code {
        200..=299 => None,
        // `retry-after` is seconds-from-now; store it as an absolute instant so
        // the UI can count down without knowing when the request happened.
        429 => Some(ProviderStatus::RateLimited {
            retry_at: retry_after
                .and_then(|v| v.trim().parse::<i64>().ok())
                .map(|secs| now + secs),
        }),
        401 => Some(ProviderStatus::Expired),
        403 => Some(ProviderStatus::NoLimits),
        _ => Some(ProviderStatus::Unavailable(format!("HTTP {code}"))),
    }
}

/// Keep transport errors to something that fits on one line, without discarding
/// the informative tail (a bare "http status" says nothing).
fn short_error(e: &impl std::fmt::Display) -> String {
    let text = e.to_string();
    let one_line = text.lines().next().unwrap_or(&text).trim();
    crate::util::truncate(one_line, 40)
}

/// Accept numeric epochs (seconds or milliseconds) and RFC 3339 timestamps.
///
/// Claude's OAuth endpoint uses the latter while Codex uses the former.
fn as_epoch_secs(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => {
            let n = n.as_f64()?;
            Some(if n > 1e12 {
                (n / 1000.0) as i64
            } else {
                n as i64
            })
        }
        Value::String(timestamp) => util::parse_ts(timestamp).map(|dt| dt.timestamp()),
        _ => None,
    }
}

/// One account's last answer, and when it may be asked again.
#[derive(Serialize, Deserialize)]
struct Cached {
    due: i64,
    status: ProviderStatus,
}

/// The usage for `token`, from the cache while it is fresh, else from `fetch`.
///
/// Every cctop polled on its own — the TUI in one terminal, another in a
/// second, `serve` — so running three asked three times as often as one, and
/// earned the 429 the interval exists to avoid. The file makes the interval
/// per account rather than per process: whoever is due first pays for the
/// request, and everyone else reads its answer until the account is due again.
/// A throttled answer is kept until its own `retry-after`, so no cctop on the
/// machine asks early on that account's behalf.
///
/// Keyed by a hash of the token rather than the account's name: a fresh login
/// or a replaced token is then a miss, not fifteen minutes of "expired", and
/// the token itself is not written to a directory `--clear-cache` treats as
/// disposable.
///
/// ponytail: the lock is held around the file and not around the request, so
/// two processes due in the same instant both fetch — one extra request per
/// interval at worst. It is held at all because that is the difference between
/// an extra request and a lost entry: the re-read below has to be a snapshot of
/// a file nobody is rewriting, or the writer that finishes second publishes a
/// map that never saw the first one's account. That price was documented in
/// requests and paid in entries, which with several accounts converges on
/// nothing being cached at all — the 429 storm the interval exists to prevent.
fn cached(token: &str, fetch: impl FnOnce() -> ProviderStatus) -> ProviderStatus {
    cached_in(
        &config::CACHE_DIR.join("usage.json"),
        token,
        chrono::Utc::now().timestamp(),
        fetch,
    )
}

fn cached_in(
    path: &Path,
    token: &str,
    now: i64,
    fetch: impl FnOnce() -> ProviderStatus,
) -> ProviderStatus {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    token.hash(&mut hasher);
    let key = format!("{:016x}", hasher.finish());
    // Entry by entry, so one this build cannot read — a status a newer cctop
    // added — costs that account a request and not every account its entry.
    let read = || -> std::collections::HashMap<String, Cached> {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| {
                serde_json::from_slice::<std::collections::HashMap<String, Value>>(&bytes).ok()
            })
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?)))
            .collect()
    };
    if let Some(hit) = read().remove(&key)
        && now < hit.due
    {
        return hit.status;
    }
    let status = fetch();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Some(_held) = Writer::take(path, LOCK_PATIENCE) else {
        // Another cctop on the machine is rewriting the file, and it has the
        // same directory. Standing aside loses this answer for one interval,
        // which is a request; writing anyway would lose the account that
        // process just stored.
        return status;
    };
    // Read here rather than above: the request took a while, another cctop may
    // have stored its own accounts in the meantime, and this is the first read
    // taken while nobody else can be writing one.
    let mut all = read();
    // A day past due is a token nobody polls any more.
    all.retain(|_, c| c.due > now - 86_400);
    all.insert(
        key,
        Cached {
            due: now + status.retry_delay_secs(INTERVAL_SECS) as i64,
            status: status.clone(),
        },
    );
    // Best effort: a cache that cannot be written costs a request, not an answer.
    if let Ok(json) = serde_json::to_vec(&all) {
        let _ = crate::util::write_atomic(path, &json, false);
    }
    status
}

/// How long a writer waits for the file to be free before deciding it is not
/// worth having.
///
/// As long as the request it is storing was allowed to take. A writer that
/// gives up loses its account's entry, which costs that account a request on
/// the next poll — so the wait is worth up to what that request costs, and the
/// caller is a poller thread that was already prepared to wait that long on the
/// network. It used to be 200ms, on the reasoning that the holder only does a
/// small read and write; but six accounts released together queue behind one
/// another, and on a loaded machine (or WSL's slower filesystem) one holder
/// descheduled mid-write outlasted it. The writer then stood aside and its entry
/// was lost: `accounts_stored_at_the_same_time_all_survive` failed 8 runs in
/// 200 that way on an idle machine.
///
/// It stays bounded rather than blocking because the holder may be a cctop
/// that is itself wedged — stopped with ^Z mid-write, say — and the lock is
/// still only held for the read and the write, never across a request: a poll
/// of the provider takes seconds, and holding across that would serialise every
/// account on the machine behind the slowest one.
const LOCK_PATIENCE: Duration = HTTP_TIMEOUT;

/// An exclusive `flock` on the usage cache, released when this is dropped — or
/// when the process is, since the kernel releases a lock on the last close of
/// its descriptor.
struct Writer {
    _held: std::fs::File,
}

impl Writer {
    /// Take the lock on `path`'s cache, or `None` if it is still held after
    /// `patience`. Never blocks on it: the holder may be a cctop that is itself
    /// wedged, and a quota figure is not worth waiting for anything for.
    fn take(path: &Path, patience: Duration) -> Option<Writer> {
        let lock = path.with_extension("json.lock");
        crate::util::lock_within(&lock, patience)
            .ok()
            .map(|file| Writer { _held: file })
    }
}

pub fn fetch_claude(profile: &config::Profile) -> ProviderStatus {
    // A token account shares the default directory but is not the default
    // account: it was named precisely to be a second one, so the keychain and
    // the environment variable — both of which hold exactly one account, the
    // one the harness would use unasked — must not answer for it.
    let is_default = profile.source == config::AccountSource::Directory
        && config::profiles_for(crate::pricing::Provider::Claude)
            .first()
            .is_some_and(|first| first.dir == profile.dir);
    let token = match read_claude_credential_in(profile, is_default) {
        Credential::ApiKey => return ProviderStatus::ApiBilling,
        Credential::None => return ProviderStatus::NotSignedIn,
        Credential::OAuth(t) => t,
    };
    let status = cached(&token, || for_source(profile.source, claude_usage(&token)));
    // Folded again on the way out for an answer cached before the fold
    // existed: an older cctop stored a token's refusal as `Expired`.
    for_source(profile.source, status)
}

/// What a usage answer means for an account added as `source`.
///
/// For a token account a refusal of either kind is "no limits for a token",
/// not "expired". Such a token can only make model requests, and the usage
/// endpoint is not one; whether a 401 there means the token is dead or only
/// that it may not read limits cannot be told without spending a model
/// request, and an "expired" that is wrong tells someone their working
/// account is unusable. A dead token announces itself in the session that
/// uses it.
fn for_source(source: config::AccountSource, status: ProviderStatus) -> ProviderStatus {
    match (source, status) {
        (config::AccountSource::Token, ProviderStatus::Expired) => ProviderStatus::NoLimits,
        (_, status) => status,
    }
}

/// What Claude's usage endpoint says about `token`, asked now.
fn claude_usage(token: &str) -> ProviderStatus {
    let data = match get_json(
        agent()
            .get("https://api.anthropic.com/api/oauth/usage")
            .header("Authorization", &format!("Bearer {token}"))
            .header("anthropic-beta", "oauth-2025-04-20"),
    ) {
        Fetched::Body(v) => v,
        Fetched::Failed(status) => return status,
    };
    claude_quota(&data)
}

const FIVE_HOURS: Duration = Duration::from_secs(5 * 60 * 60);
const SEVEN_DAYS: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Claude's usage body, read into windows.
///
/// `limits[]` first: it is the server's own list of meters, and it carries
/// the ones the fixed fields do not — a weekly limit scoped to one model or
/// one surface, which is the limit that runs out first when someone lives on
/// that model. A body without it (a server that predates it) still has
/// `five_hour` and `seven_day`.
fn claude_quota(data: &Value) -> ProviderStatus {
    let mut q = ProviderQuota {
        plan: data
            .get("rate_limit_tier")
            .and_then(Value::as_str)
            .map(str::to_string),
        ..Default::default()
    };
    for row in data
        .get("limits")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(kind), Some(pct)) = (
            row.get("kind").and_then(Value::as_str),
            row.get("percent").and_then(Value::as_f64),
        ) else {
            continue;
        };
        let scope = row.get("scope").and_then(|s| {
            ["model", "surface"]
                .iter()
                .find_map(|k| s.get(k)?.get("display_name")?.as_str())
        });
        let weekly = row.get("group").and_then(Value::as_str) == Some("weekly");
        let (label, duration) = match (kind, scope) {
            ("session", _) => ("5h", Some(FIVE_HOURS)),
            ("weekly_all", _) => ("7d", Some(SEVEN_DAYS)),
            // A meter this build has no name for still shows, under the
            // server's own words, rather than vanishing until a release.
            (_, Some(name)) if weekly => (intern(&format!("7d {name}")), Some(SEVEN_DAYS)),
            (kind, Some(name)) => (intern(&format!("{kind} {name}")), None),
            (kind, None) => (intern(kind), weekly.then_some(SEVEN_DAYS)),
        };
        q.windows.push(Window {
            label,
            pct: pct.round() as u32,
            duration,
            resets_at: as_epoch_secs(row.get("resets_at")),
        });
    }
    // A scoped weekly meter is shown only while it is ahead of the weekly
    // total, which is when it is the limit that runs out first. Below that it
    // says nothing the 7d bar does not, and the panel gives an account about
    // 37 columns: a third bar at 0% pushes the other two's resets off it.
    let all_week = q.windows.iter().find(|w| w.label == "7d").map(|w| w.pct);
    q.windows.retain(|w| {
        !(w.duration == Some(SEVEN_DAYS) && w.label != "7d")
            || all_week.is_none_or(|all| w.pct > all)
    });
    if !q.windows.is_empty() {
        return ProviderStatus::Ok(q);
    }
    for (key, label, duration) in [
        ("five_hour", "5h", FIVE_HOURS),
        ("seven_day", "7d", SEVEN_DAYS),
    ] {
        if let Some(w) = data.get(key)
            && let Some(util) = w.get("utilization").and_then(Value::as_f64)
        {
            q.windows.push(Window {
                label,
                pct: util.round() as u32,
                duration: Some(duration),
                resets_at: as_epoch_secs(w.get("resets_at")),
            });
        }
    }
    if q.windows.is_empty() {
        return ProviderStatus::Unavailable("no windows reported".into());
    }
    ProviderStatus::Ok(q)
}

pub fn fetch_codex(profile: &config::Profile) -> ProviderStatus {
    let Some(token) = read_codex_token_in(&profile.dir) else {
        return ProviderStatus::NotSignedIn;
    };
    cached(&token, || codex_usage(&token))
}

/// What Codex's usage endpoint says about `token`, asked now.
fn codex_usage(token: &str) -> ProviderStatus {
    let data = match get_json(
        agent()
            .get("https://chatgpt.com/backend-api/wham/usage")
            .header("Authorization", &format!("Bearer {token}")),
    ) {
        Fetched::Body(v) => v,
        Fetched::Failed(status) => return status,
    };
    codex_quota(&data)
}

/// One of Codex's windows, or `None` where the plan has none.
///
/// Which length sits in which slot is the plan's business: the primary has
/// been five hours, a week and thirty days, so each window is labelled by the
/// length it states. Five hours is only for a response that states none.
fn codex_window(w: &Value, label: Option<&'static str>) -> Option<Window> {
    if !w.is_object() {
        return None;
    }
    let secs = w
        .get("limit_window_seconds")
        .and_then(Value::as_u64)
        .filter(|s| *s > 0)
        .unwrap_or(5 * 3600);
    let label = label.unwrap_or_else(|| {
        intern(&match secs {
            86_400.. => format!("{}d", (secs + 43_200) / 86_400),
            _ => format!("{}h", ((secs + 1800) / 3600).max(1)),
        })
    });
    Some(Window {
        label,
        pct: w
            .get("used_percent")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .round() as u32,
        duration: Some(Duration::from_secs(secs)),
        resets_at: as_epoch_secs(w.get("reset_at")),
    })
}

/// The windows and plan in a usage response.
fn codex_quota(data: &Value) -> ProviderStatus {
    let Some(rl) = data.get("rate_limit") else {
        return ProviderStatus::Unavailable("no rate_limit in response".into());
    };

    let mut q = ProviderQuota {
        plan: data
            .get("plan_type")
            .and_then(Value::as_str)
            .map(str::to_string),
        limit_reached: rl
            .get("limit_reached")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        ..Default::default()
    };

    for key in ["primary_window", "secondary_window"] {
        q.windows
            .extend(rl.get(key).and_then(|w| codex_window(w, None)));
    }
    if let Some(crl) = data.get("code_review_rate_limit")
        && let Some(w) = crl
            .get("primary_window")
            .and_then(|w| codex_window(w, Some("cr")))
    {
        q.windows.push(w);
        if crl.get("limit_reached").and_then(Value::as_bool) == Some(true) {
            q.limit_reached = true;
        }
    }
    if q.windows.is_empty() {
        return ProviderStatus::Unavailable("no windows reported".into());
    }
    ProviderStatus::Ok(q)
}

#[cfg(test)]
mod tests {

    /// A parse failure names the file, the line and the column, and never the
    /// line's contents: `config.toml` is where the tunnel and API tokens live,
    /// so the line that fails to parse is the one most likely to hold one.
    #[test]
    fn a_malformed_config_is_named_by_position_not_by_its_line() {
        use super::parse_toml;
        let secret = "sk-ant-oat01-0123456789abcdef";
        let path = std::path::Path::new("/home/x/.config/cctop/config.toml");
        let text = format!("[accounts.work]\ntoken = {secret}\n");
        let why = parse_toml(path, &text).unwrap_err().to_string();
        assert!(why.contains(&path.display().to_string()), "{why}");
        assert!(why.contains("line 2"), "{why}");
        assert!(!why.contains(secret), "{why} repeated the token");
        // Nor any fragment of the line it broke on.
        assert!(!why.contains("oat01"), "{why} quoted the line");
        // The one message that quotes the file — `duplicate key` — is held to
        // the same rule: a token pasted as a *table name* is a token too.
        let twice = format!("[{secret}]\n[accounts]\nx = 1\n[{secret}]\ny = 2\n");
        let why = parse_toml(path, &twice).unwrap_err().to_string();
        assert!(why.contains("duplicate key"), "{why}");
        assert!(!why.contains(secret), "{why} repeated the token");
        assert!(!why.contains("oat01"), "{why} quoted a key");
        // A clean file parses, and the message still says what went wrong.
        let ok = "[accounts]\n[accounts.work]\ntoken = \"x\"\n";
        assert!(parse_toml(path, ok).is_ok());
    }

    /// A token account's sessions live in the default directory, so only the
    /// process can say which subscription it is spending — and a handoff that
    /// could not tell would offer the session its own account back.
    #[test]
    fn a_process_names_its_token_account_by_the_token_it_holds() {
        use super::token_account_in;
        let config: crate::secrets::Secrets = [
            ("accounts.work.token", "sk-ant-oat01-work"),
            ("accounts.spare.token", "sk-ant-oat01-spare"),
            ("tunnel.token", "sk-ant-oat01-other"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let config = &config;
        let env = b"HOME=/home/x\0CLAUDE_CODE_OAUTH_TOKEN=sk-ant-oat01-spare\0TERM=xterm\0";
        assert_eq!(token_account_in(env, config).as_deref(), Some("spare"));
        // A token cctop does not hold names no account it could launch.
        let stranger = b"CLAUDE_CODE_OAUTH_TOKEN=sk-ant-oat01-other\0";
        assert_eq!(token_account_in(stranger, config), None);
        assert_eq!(token_account_in(b"HOME=/home/x\0", config), None);
    }

    /// The walkthrough's question takes the popup's keys and the words they
    /// stand for, and an empty answer — a closed stdin reads as one — skips
    /// rather than asking forever.
    #[test]
    fn the_kind_of_account_is_asked_in_the_popups_terms() {
        use super::{Choice, parse_choice};
        assert_eq!(parse_choice("f"), Some(Choice::Login));
        assert_eq!(parse_choice(" Full Login "), Some(Choice::Login));
        assert_eq!(parse_choice("T"), Some(Choice::Token));
        assert_eq!(parse_choice("token"), Some(Choice::Token));
        assert_eq!(parse_choice(""), Some(Choice::Skip));
        assert_eq!(parse_choice("yes"), None);
    }

    /// Logging a directory in again would swap its credentials for whichever
    /// account the browser holds now, so one already logged in is left alone —
    /// and the command is never run to find that out.
    #[test]
    fn a_full_login_is_not_run_over_one_that_already_landed() {
        use super::{Login, log_in};
        use std::os::unix::process::ExitStatusExt;
        let home = tempfile::tempdir().expect("tempdir");
        let ok = || Ok(std::process::ExitStatus::from_raw(0));

        let done = home.path().join(".claude-done");
        std::fs::create_dir_all(&done).unwrap();
        std::fs::write(done.join(".credentials.json"), "{}").unwrap();
        let outcome = log_in(&done, "", |_| {
            panic!("ran a login over a logged-in account")
        });
        assert_eq!(outcome.unwrap(), Login::Already);

        // Made if missing, and judged by what the command left behind rather
        // than by how it exited.
        let fresh = home.path().join(".claude-fresh");
        let outcome = log_in(&fresh, "", |dir| {
            std::fs::write(dir.join(".credentials.json"), "{}")?;
            ok()
        });
        assert_eq!(outcome.unwrap(), Login::Landed);

        let abandoned = home.path().join(".claude-abandoned");
        assert_eq!(log_in(&abandoned, "", |_| ok()).unwrap(), Login::Missed);
        assert!(abandoned.is_dir());
    }

    /// A login is done when its credentials are on disk, and not before: the
    /// directory is made first, so its existence says nothing.
    #[test]
    fn a_login_has_landed_once_its_credentials_are_written() {
        let dir = std::env::temp_dir().join(format!("cctop-login-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!super::login_landed(&dir));
        std::fs::write(dir.join(".credentials.json"), "{}").unwrap();
        assert!(super::login_landed(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The bug this closes: one figure stood for every account, so a pane
    /// running as somebody's work login showed their personal usage. The number
    /// is read to decide whether there is room to keep working, so being wrong
    /// about which account it describes is worse than showing nothing.
    #[test]
    fn each_profile_reports_its_own_limits() {
        let of = |profile: &str, pct: u32| ProfileQuota {
            profile: profile.to_string(),
            source: config::AccountSource::Directory,
            status: ProviderStatus::Ok(ProviderQuota {
                plan: None,
                windows: vec![Window {
                    label: "5h",
                    pct,
                    duration: None,
                    resets_at: None,
                }],
                limit_reached: false,
            }),
        };
        let quota = Quota {
            fetched: true,
            claude: vec![of("default", 10), of("work", 90)],
            codex: vec![of("default", 30), of("work", 60)],
        };
        let pct = |status: Option<&ProviderStatus>| match status {
            Some(ProviderStatus::Ok(q)) => q.windows.first().map(|w| w.pct),
            _ => None,
        };

        assert_eq!(pct(quota.claude_for(Some("work"))), Some(90));
        assert_eq!(pct(quota.claude_for(Some("default"))), Some(10));
        // A pane started before there was a choice to make gets the default.
        assert_eq!(pct(quota.claude_for(None)), Some(10));
        // A profile that has since gone reports nothing rather than somebody
        // else's remaining budget.
        assert!(quota.claude_for(Some("deleted")).is_none());

        // Codex splits the same way, and the two harnesses do not answer for
        // each other: `work` names a different subscription in each.
        assert_eq!(pct(quota.codex_for(Some("work"))), Some(60));
        assert_eq!(pct(quota.codex_for(None)), Some(30));
        assert!(quota.codex_for(Some("deleted")).is_none());
    }
    use super::*;

    /// Regression: the status arms below are only reachable because the agent is
    /// built with `http_status_as_error(false)`.
    #[test]
    fn rate_limit_backoff_honours_retry_after() {
        let at = chrono::Utc::now().timestamp() + 600;
        let s = ProviderStatus::RateLimited { retry_at: Some(at) };
        let delay = s.retry_delay_secs(300);
        assert!((600..=630).contains(&delay), "got {delay}");

        // With no hint, wait well past the default rather than hammering.
        let s = ProviderStatus::RateLimited { retry_at: None };
        assert!(s.retry_delay_secs(300) >= 900);
    }

    #[test]
    fn dead_credentials_stop_being_polled_hard() {
        assert_eq!(ProviderStatus::Expired.retry_delay_secs(300), 900);
        assert_eq!(ProviderStatus::NotSignedIn.retry_delay_secs(300), 900);
        // A healthy provider keeps the baseline cadence.
        assert_eq!(
            ProviderStatus::Ok(ProviderQuota::default()).retry_delay_secs(300),
            300
        );
    }

    /// 401 and 403 are different answers: one is a credential that did not
    /// authenticate, the other one that may not read limits — every
    /// `claude setup-token` token.
    #[test]
    fn a_refusal_is_not_an_expiry() {
        let now = 1_000;
        assert!(refusal(200, None, now).is_none());
        assert!(matches!(
            refusal(401, None, now),
            Some(ProviderStatus::Expired)
        ));
        assert!(matches!(
            refusal(403, None, now),
            Some(ProviderStatus::NoLimits)
        ));
        assert!(matches!(
            refusal(429, Some(" 60 "), now),
            Some(ProviderStatus::RateLimited {
                retry_at: Some(1_060)
            })
        ));
        assert!(matches!(
            refusal(429, None, now),
            Some(ProviderStatus::RateLimited { retry_at: None })
        ));
        assert!(matches!(
            refusal(503, None, now),
            Some(ProviderStatus::Unavailable(ref why)) if why == "HTTP 503"
        ));
    }

    /// A token account is never "expired": the usage endpoint cannot tell a
    /// dead token from one that may not read limits. A login keeps the
    /// distinction, since `claude login` does fix its 401.
    #[test]
    fn a_token_account_reads_a_refusal_as_no_limits() {
        use config::AccountSource::{Directory, Token};
        for status in [ProviderStatus::Expired, ProviderStatus::NoLimits] {
            assert!(matches!(
                for_source(Token, status),
                ProviderStatus::NoLimits
            ));
        }
        assert!(matches!(
            for_source(Directory, ProviderStatus::Expired),
            ProviderStatus::Expired
        ));
        assert!(matches!(
            for_source(Token, ProviderStatus::RateLimited { retry_at: None }),
            ProviderStatus::RateLimited { .. }
        ));
        // And it is asked rarely, since asking again learns nothing and
        // spends the token's own request budget.
        assert!(
            ProviderStatus::NoLimits.retry_delay_secs(300)
                >= ProviderStatus::Expired.retry_delay_secs(300)
        );
    }

    /// The walkthrough's line for a token says it was stored and never that it
    /// is expired when it merely cannot read limits.
    #[test]
    fn a_stored_token_without_limits_is_not_called_expired() {
        let line = describe_token(&ProviderStatus::NoLimits);
        assert!(line.contains("Stored") && line.contains("no limits for a token"));
        assert!(!line.to_lowercase().contains("expired"), "{line}");
        let line = describe(&ProviderStatus::NoLimits);
        assert!(!line.to_lowercase().contains("expired"), "{line}");
        // A 401 on a paste is still worth naming, as a possible clipped paste,
        // but not as a verdict.
        let line = describe_token(&ProviderStatus::Expired);
        assert!(line.contains("Stored") && line.contains("401"), "{line}");
    }

    /// A cached `Expired` is an answer like any other: when it falls due, a
    /// throttled or a good answer replaces it, rather than it sticking.
    #[test]
    fn a_cached_expiry_gives_way_to_the_next_answer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let t0 = chrono::Utc::now().timestamp();
        cached_in(&path, "tok-x", t0, || ProviderStatus::Expired);
        let due = t0 + ProviderStatus::Expired.retry_delay_secs(INTERVAL_SECS) as i64;
        let throttled = cached_in(&path, "tok-x", due, || ProviderStatus::RateLimited {
            retry_at: None,
        });
        assert!(matches!(throttled, ProviderStatus::RateLimited { .. }));
        // And still throttled when read back, not the old expiry.
        let again = cached_in(&path, "tok-x", due + 1, || ProviderStatus::Expired);
        assert!(
            matches!(again, ProviderStatus::RateLimited { .. }),
            "{again:?}"
        );

        let later = due + 10_000;
        let ok = cached_in(&path, "tok-x", later, || {
            ProviderStatus::Ok(ProviderQuota::default())
        });
        assert!(matches!(ok, ProviderStatus::Ok(_)));
    }

    /// A usage cache written by another build still loads: an entry this one
    /// cannot read costs that account one request, not every account its entry.
    #[test]
    fn an_unreadable_cache_entry_costs_only_itself() {
        use std::hash::{Hash, Hasher};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let t0 = chrono::Utc::now().timestamp();
        let key = |token: &str| {
            let mut hasher = std::hash::DefaultHasher::new();
            token.hash(&mut hasher);
            format!("{:016x}", hasher.finish())
        };
        let file = serde_json::json!({
            key("tok-old"): {"due": t0 + 900, "status": "Expired"},
            key("tok-new"): {"due": t0 + 900, "status": "SomethingLater"},
        });
        std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let asked = std::cell::Cell::new(0);
        let fetch = || {
            asked.set(asked.get() + 1);
            ProviderStatus::NoLimits
        };
        // The old-format entry is served from the file.
        assert!(matches!(
            cached_in(&path, "tok-old", t0, fetch),
            ProviderStatus::Expired
        ));
        assert_eq!(asked.get(), 0);
        // The unknown one is asked for again.
        assert!(matches!(
            cached_in(&path, "tok-new", t0, fetch),
            ProviderStatus::NoLimits
        ));
        assert_eq!(asked.get(), 1);
    }

    /// The request is made once per account per interval, however many
    /// cctops ask, and a new token is never answered with an old one's figures.
    #[test]
    fn usage_is_asked_once_per_account_until_due() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let asked = std::cell::Cell::new(0);
        let fetch = || {
            asked.set(asked.get() + 1);
            ProviderStatus::Ok(ProviderQuota {
                plan: None,
                windows: vec![Window {
                    label: "5h",
                    pct: 42,
                    duration: None,
                    resets_at: None,
                }],
                limit_reached: false,
            })
        };
        // Now, because `retry_delay_secs` counts a retry-after from the clock.
        let t0 = chrono::Utc::now().timestamp();
        let first = cached_in(&path, "tok-a", t0, fetch);
        let again = cached_in(&path, "tok-a", t0 + 60, fetch);
        assert_eq!(asked.get(), 1);
        // Read back from disk, label and all.
        let ProviderStatus::Ok(q) = again else {
            panic!("got {again:?}")
        };
        assert_eq!((q.windows[0].label, q.windows[0].pct), ("5h", 42));
        assert!(matches!(first, ProviderStatus::Ok(_)));

        // Another account is its own entry.
        cached_in(&path, "tok-b", t0 + 60, fetch);
        assert_eq!(asked.get(), 2);
        // And once due, the first is asked again.
        cached_in(&path, "tok-a", t0 + INTERVAL_SECS as i64, fetch);
        assert_eq!(asked.get(), 3);

        // A throttled answer holds until its own retry-after, past the interval.
        let retry_at = t0 + 2_000;
        cached_in(&path, "tok-c", t0, || ProviderStatus::RateLimited {
            retry_at: Some(retry_at),
        });
        cached_in(&path, "tok-c", t0 + INTERVAL_SECS as i64 + 1, fetch);
        assert_eq!(asked.get(), 3);
    }

    /// The file is read, changed and written whole, so two writers that both
    /// got that far without knowing about each other do not merge: the second
    /// one to rename publishes a map it read before the first one's entry was
    /// in it. Every account but one is then uncached and asked for again on
    /// every interval, which is the 429 the interval exists to avoid.
    ///
    /// This is the cost the `ponytail:` note above used to price in requests and
    /// was paying in entries.
    #[test]
    fn accounts_stored_at_the_same_time_all_survive() {
        use std::sync::{Arc, Barrier};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let t0 = chrono::Utc::now().timestamp();
        let accounts = 6;

        // Every writer is released from its fetch at the same instant, so they
        // all reach the read-modify-write together — the interleaving that
        // loses entries, rather than three comfortable turns of a lock file.
        let together = Arc::new(Barrier::new(accounts));
        let writers: Vec<_> = (0..accounts)
            .map(|n| {
                let path = path.clone();
                let together = Arc::clone(&together);
                std::thread::spawn(move || {
                    cached_in(&path, &format!("tok-{n}"), t0, || {
                        together.wait();
                        ProviderStatus::Ok(ProviderQuota::default())
                    })
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("each writer returns");
        }

        // Every account is cached, which is the only thing the file is for.
        for n in 0..accounts {
            let again = cached_in(&path, &format!("tok-{n}"), t0 + 60, || {
                panic!("tok-{n} was dropped from the file by another writer");
            });
            assert!(matches!(again, ProviderStatus::Ok(_)), "tok-{n}: {again:?}");
        }
    }

    /// A writer outwaits a holder that is slow rather than wedged. The holder
    /// here keeps the lock for longer than the old 200ms patience, which is what
    /// a descheduled writer on a loaded machine looked like to the others: they
    /// stood aside, and their accounts were never stored.
    #[test]
    fn a_slow_writer_is_waited_for_not_written_off() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let t0 = chrono::Utc::now().timestamp();
        let held = Writer::take(&path, Duration::ZERO).expect("the lock is free");
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            drop(held);
        });
        cached_in(&path, "tok-a", t0, || {
            ProviderStatus::Ok(ProviderQuota::default())
        });
        release.join().unwrap();
        let again = cached_in(&path, "tok-a", t0 + 60, || {
            panic!("tok-a was not stored while another writer held the lock");
        });
        assert!(matches!(again, ProviderStatus::Ok(_)), "{again:?}");
    }

    /// The temporary file is named for the writer, not fixed, so two cctops
    /// writing the same cache cannot land on one inode. What is left behind is
    /// the cache and its lock, and nothing half-written.
    #[test]
    fn a_stored_cache_leaves_no_temporary_file_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage.json");
        let t0 = chrono::Utc::now().timestamp();
        cached_in(&path, "tok-a", t0, || {
            ProviderStatus::Ok(ProviderQuota::default())
        });
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, vec!["usage.json", "usage.json.lock"]);
    }

    /// The token comes back whole however the screen wrapped it: by the
    /// terminal, or by the program breaking it with a newline of its own.
    #[test]
    fn a_wrapped_token_is_read_back_whole() {
        let token = format!("sk-ant-oat01-{}", "Ab9_-".repeat(20));
        let mut parser = vt100::Parser::new(10, 40, 0);
        parser.process(format!("Your token:\r\n\r\n{token}\r\n\r\nStore it.").as_bytes());
        assert_eq!(token_on_screen(parser.screen()).as_deref(), Some(&*token));

        let mut parser = vt100::Parser::new(10, 40, 0);
        let (a, rest) = token.split_at(40);
        let (b, c) = rest.split_at(40);
        parser.process(format!("{a}\r\n{b}\r\n{c}\r\n\r\nhttps://x.y/z").as_bytes());
        assert_eq!(token_on_screen(parser.screen()).as_deref(), Some(&*token));
        assert_eq!(
            link_on_screen(parser.screen()).as_deref(),
            Some("https://x.y/z")
        );

        // Half drawn is not a token.
        let mut parser = vt100::Parser::new(10, 40, 0);
        parser.process(b"sk-ant-oat01-abc");
        assert_eq!(token_on_screen(parser.screen()), None);
    }

    #[test]
    fn short_error_keeps_the_informative_part() {
        assert_eq!(short_error(&"http status: 429"), "http status: 429");
    }

    #[test]
    fn a_token_account_is_saved_sealed_and_not_into_the_config() {
        let dir = tempfile::tempdir().unwrap();
        let _store = crate::secrets::claim_test_dir(dir.path());
        let store = crate::secrets::Store::current();
        std::fs::create_dir_all(store.config.parent().unwrap()).unwrap();
        std::fs::write(&store.config, "# mine\n[settings]\nread_screen = true\n").unwrap();
        save_token("work", "sk-ant-oat01-made-up-work\n").unwrap();

        assert_eq!(
            stored_token("work").as_deref(),
            Some("sk-ant-oat01-made-up-work")
        );
        // Another profile's token is never handed out as this one's.
        assert_eq!(stored_token("default"), None);
        assert_eq!(
            std::fs::read_to_string(&store.config).unwrap(),
            "# mine\n[settings]\nread_screen = true\n"
        );
        assert!(!String::from_utf8_lossy(&std::fs::read(&store.enc).unwrap()).contains("made-up"));
        assert_eq!(config::token_account_names(), ["work"]);
    }

    #[test]
    fn oauth_tokens_are_not_mistaken_for_api_keys() {
        assert!(is_api_key("sk-ant-api03-abc"));
        assert!(!is_api_key("sk-ant-oat01-abc"));
    }

    #[test]
    fn token_extraction_handles_both_shapes() {
        let json = r#"{"claudeAiOauth":{"accessToken":"sk-ant-oat01-xyz"}}"#;
        assert_eq!(
            extract_claude_token(json).as_deref(),
            Some("sk-ant-oat01-xyz")
        );
        // Legacy bare-string form.
        assert_eq!(
            extract_claude_token("  sk-ant-oat01-bare  ").as_deref(),
            Some("sk-ant-oat01-bare")
        );
        assert_eq!(extract_claude_token("   "), None);
    }

    #[test]
    fn epoch_normalises_seconds_and_millis() {
        assert_eq!(
            as_epoch_secs(Some(&serde_json::json!(1782705509))),
            Some(1782705509)
        );
        assert_eq!(
            as_epoch_secs(Some(&serde_json::json!(1782705509000i64))),
            Some(1782705509)
        );
        assert_eq!(as_epoch_secs(None), None);
    }

    #[test]
    fn epoch_accepts_claude_rfc3339_reset_times() {
        assert_eq!(
            as_epoch_secs(Some(&serde_json::json!("2026-08-06T12:34:56Z"))),
            Some(1_786_019_696)
        );
    }

    #[test]
    fn jwt_payload_decoding() {
        // {"email":"a@b.com"} base64url, unpadded.
        let token = format!(
            "h.{}.sig",
            util::b64_encode(br#"{"email":"a@b.com"}"#).replace('=', "")
        );
        let claims = jwt_claims(&token).unwrap();
        assert_eq!(claims["email"], "a@b.com");
    }

    #[test]
    fn base64_roundtrip() {
        for case in ["", "a", "ab", "abc", "hello world!", "\u{1F600}"] {
            let enc = util::b64_encode(case.as_bytes());
            assert_eq!(util::b64_decode(&enc).unwrap(), case.as_bytes());
        }
    }

    /// The server's `limits[]` is read over the fixed fields, so a weekly
    /// limit scoped to one model shows — and survives the cache under its
    /// name. Trimmed from a real reply of 2026-11-24.
    #[test]
    fn a_model_scoped_weekly_limit_is_read_from_limits() {
        let body: Value = serde_json::from_str(
            r#"{
              "five_hour": {"utilization": 2.0, "resets_at": "2026-11-24T06:50:00.299426+00:00"},
              "seven_day": {"utilization": 17.0, "resets_at": "2026-11-28T17:00:00.299446+00:00"},
              "limits": [
                {"kind": "session", "group": "session", "percent": 2,
                 "resets_at": "2026-11-24T06:50:00.299426+00:00", "scope": null},
                {"kind": "weekly_all", "group": "weekly", "percent": 17,
                 "resets_at": "2026-11-28T17:00:00.299446+00:00", "scope": null},
                {"kind": "weekly_scoped", "group": "weekly", "percent": 40,
                 "resets_at": "2026-11-28T17:00:00+00:00",
                 "scope": {"model": {"id": null, "display_name": "Fable"}, "surface": null}}
              ]
            }"#,
        )
        .unwrap();
        let ProviderStatus::Ok(q) = claude_quota(&body) else {
            panic!("not read");
        };
        let got: Vec<_> = q.windows.iter().map(|w| (w.label, w.pct)).collect();
        assert_eq!(got, [("5h", 2), ("7d", 17), ("7d Fable", 40)]);
        assert_eq!(q.windows[2].duration, Some(SEVEN_DAYS));

        let stored = serde_json::to_string(&q.windows[2]).unwrap();
        let back: Window = serde_json::from_str(&stored).unwrap();
        assert_eq!(back.label, "7d Fable");

        // Behind the weekly total it is not the binding limit, and is left
        // out of a panel that has no room for it.
        let mut behind = body.clone();
        behind["limits"][2]["percent"] = 0.into();
        let ProviderStatus::Ok(q) = claude_quota(&behind) else {
            panic!("not read");
        };
        assert_eq!(q.windows.len(), 2);

        // A server that predates `limits[]` still gives its two windows.
        let mut old = body;
        old.as_object_mut().unwrap().remove("limits");
        let ProviderStatus::Ok(q) = claude_quota(&old) else {
            panic!("not read");
        };
        let got: Vec<_> = q.windows.iter().map(|w| (w.label, w.pct)).collect();
        assert_eq!(got, [("5h", 2), ("7d", 17)]);
    }

    /// Codex's plans differ in which windows they have: each is named and paced
    /// by the length it states, and a second one is a quota of its own.
    #[test]
    fn codex_windows_are_labelled_by_their_own_length() {
        use serde_json::json;
        let window = |secs: u64| json!({"used_percent": 12.4, "limit_window_seconds": secs, "reset_at": 1_790_000_000});
        let read = |body: Value| {
            let ProviderStatus::Ok(q) = codex_quota(&body) else {
                panic!("not read");
            };
            q.windows
                .iter()
                .map(|w| (w.label, w.duration.unwrap().as_secs()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            read(json!({
                "rate_limit": {"primary_window": window(18_000), "secondary_window": window(604_800)},
                "code_review_rate_limit": {"primary_window": window(604_800)},
            })),
            [("5h", 18_000), ("7d", 604_800), ("cr", 604_800)]
        );
        assert_eq!(
            read(
                json!({"rate_limit": {"primary_window": window(2_592_000), "secondary_window": null}})
            ),
            [("30d", 2_592_000)]
        );
        assert_eq!(
            read(json!({"rate_limit": {"primary_window": {"used_percent": 1}}})),
            [("5h", 18_000)]
        );
    }
}
