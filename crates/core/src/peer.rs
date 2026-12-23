//! The other cctops on this Cloudflare account, found and read with no host
//! list.
//!
//! Every machine that ran `cctop tunnel setup` against one account has a
//! tunnel there named `cctop-<machine>`, at a hostname of its own. So the
//! account already *is* the list: this lists its `cctop-*` tunnels, reads each
//! one's page hostname off its ingress, and polls that page's `/api/sessions`
//! over the public URL — the same document `--host` reads over ssh, parsed by
//! the same [`fleet::parse`], merged as the same [`Remote`](crate::session::Remote)
//! rows. Every [`ACCOUNTS_EVERY`] it also asks `/api/accounts`, signed the
//! same way: the names of the accounts that machine can start an agent
//! under, which the launcher offers for an agent started there
//! ([`accounts`]).
//!
//! # How one cctop proves itself to another
//!
//! Being on the same account is the trust; a request needs proof of it, and
//! the tunnel token gives that for free. Each machine holds its own tunnel's
//! token ([`Account::token`](crate::tunnel::Account)), a secret; any API token
//! on the account — a browser login's included — can fetch any tunnel's token
//! (`GET /accounts/<acct>/cfd_tunnel/<id>/token`). So a caller fetches its
//! sibling's token once and signs each request with it:
//!
//! ```text
//! Authorization: cctop-peer <unix secs>.<hex HMAC-SHA256(token, secs + method + path)>
//! ```
//!
//! and the sibling checks it against its own token, within [`SKEW_SECS`]. Nobody
//! off the account can get that token, so a valid signature means "same
//! account". A rotated token invalidates the cached one: the refusal that
//! follows refetches it once ([`Peer::send`]).
//!
//! The path signed is the decoded path without its query, which is what the
//! receiver's request parser hands it; the query rides inside the TLS that
//! Cloudflare's edge terminates, as the token links' own query does.
//!
//! A signature is worth a full link on the far side — what the hub relays for
//! the web page (the server's `/api/peer/<machine>/…`) includes the actions,
//! and the hub decides who may ask for those. It is never handed a
//! token, so it cannot outlive the request it signed.
//!
//! ponytail: one thread polls every sibling in turn. A sibling that is up but
//! slow delays the others by up to [`HTTP_TIMEOUT`]; a thread per sibling is
//! the upgrade when an account holds enough machines for that to show.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::fd::AsRawFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::cloudflare::{Api, Auth};
use crate::fleet::{self, Snapshot};

/// The `Authorization` scheme a sibling signs with.
pub const SCHEME: &str = "cctop-peer";

/// How far a signature's clock may be from the receiver's, either way. Wide
/// enough for two machines' clocks that NTP keeps roughly right, narrow
/// enough that a captured header is soon worth nothing.
pub const SKEW_SECS: u64 = 60;

/// How long a request to a sibling may take, whole. A poll is a memory read
/// over there; a forwarded conversation is a transcript parse, which is the
/// slow end this is sized for.
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// The most one answer may hold once unpacked.
const ANSWER_LIMIT: u64 = 64 * 1024 * 1024;

/// How often the account's tunnels are listed again. Machines join and leave
/// on a scale of days; a sibling's tunnel going up or down is read off the
/// same listing, so this also bounds how stale an offline dot can be.
const REDISCOVER: Duration = Duration::from_secs(120);

/// Why a sibling whose tunnel the account lists with no connector did not
/// answer.
const OFFLINE: &str = "offline — its tunnel has no connector";

/// The prefix `cctop tunnel setup` names every machine's tunnel with.
const TUNNEL_PREFIX: &str = "cctop-";

/// The machine a tunnel's name names: the name less the prefix every one of
/// them carries.
///
/// The name on the account is `cctop-<machine>`, and the machine is what the
/// table shows — so a name read off the account is put through here before
/// it is shown.
pub fn machine_of(tunnel: &str) -> &str {
    tunnel.strip_prefix(TUNNEL_PREFIX).unwrap_or(tunnel)
}

/// Sign a request to a sibling whose tunnel token is `secret`: the whole
/// `Authorization` value.
pub fn sign(secret: &str, ts: u64, method: &str, path: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let tag = ring::hmac::sign(&key, format!("{ts}{method}{path}").as_bytes());
    let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    format!("{SCHEME} {ts}.{hex}")
}

/// What [`verify`] makes of a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    /// Made by whoever holds the secret, within [`SKEW_SECS`]. The only one
    /// that lets anything in.
    Good,
    /// Made with the secret, but this many seconds from the receiver's clock.
    /// Refused like a bad one; told apart so the refusal can name the clocks
    /// rather than a token that is right.
    Skewed(u64),
    Bad,
}

/// Whether `header` is a signature of `method` and `path` by whoever holds
/// `secret`, made within [`SKEW_SECS`] of `now`. An empty secret — a serve not
/// on the account's tunnel — accepts nothing.
pub fn verify(secret: &str, header: &str, method: &str, path: &str, now: u64) -> Signature {
    if secret.is_empty() {
        return Signature::Bad;
    }
    let Some((ts, mac)) = header
        .strip_prefix(SCHEME)
        .and_then(|rest| rest.strip_prefix(' '))
        .and_then(|rest| rest.trim().split_once('.'))
    else {
        return Signature::Bad;
    };
    let Ok(ts) = ts.parse::<u64>() else {
        return Signature::Bad;
    };
    if mac.len() != 64 {
        return Signature::Bad;
    }
    let Some(mac) = (0..mac.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(mac.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()
    else {
        return Signature::Bad;
    };
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    // `verify` compares in constant time, so the tag cannot be guessed a byte
    // at a time from how long a refusal took.
    if ring::hmac::verify(&key, format!("{ts}{method}{path}").as_bytes(), &mac).is_err() {
        return Signature::Bad;
    }
    // Only once the tag has checked out, so a stranger learns nothing of this
    // machine's clock.
    match now.abs_diff(ts) {
        0..=SKEW_SECS => Signature::Good,
        off => Signature::Skewed(off),
    }
}

/// Seconds since the epoch, the clock a signature is stamped with.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What a sibling answered.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
    /// What its [`VERSION_HEADER`] said, when it sent one.
    pub version: Option<String>,
}

/// The response header a sibling's `/api/sessions` answer names its cctop
/// version in.
///
/// A header on the poll rather than a call to `/api/config`, which already
/// says the version: the poll is made every few seconds anyway, so the
/// version rides along for nothing, and is never staler than the rows it came
/// with — a sibling updated in place is seen at its next poll, with no second
/// cadence to keep. Nor is it put in the body, a bare array that every older
/// cctop reading a newer one would fail to parse if it became an object.
///
/// A sibling from before this header sends none, and that is read as not
/// known rather than as old: nothing is shown for it, as for an ssh host
/// whose `--version` could not be read (see [`fleet::skew`]).
pub const VERSION_HEADER: &str = "Cctop-Version";

/// Where a sibling's token comes from: the account's API, or — in a test — a
/// fixed string.
enum Source {
    Api {
        api: Arc<Api>,
        account_id: String,
        tunnel_id: String,
    },
    #[cfg(any(test, feature = "test-support"))]
    Fixed,
}

/// Another cctop on the account.
pub struct Peer {
    /// Its tunnel's name less `cctop-`: what the HOST column shows and what
    /// `/api/peer/<machine>/` names.
    pub machine: String,
    /// The origin its page answers on, `https://<hostname>`.
    pub url: String,
    /// Whether its tunnel had a connector at the last listing. Nothing
    /// answers on a tunnel without one, so a poll of it says so instead of
    /// waiting on the edge's error page.
    up: bool,
    source: Source,
    /// Its tunnel token, fetched on first use and kept until a refusal says
    /// it changed.
    token: Mutex<Option<String>>,
    /// Why the last poll failed, or `None` when it answered — for a page's
    /// offline dot, whoever is serving it.
    last_error: Mutex<Option<String>>,
    /// The cctop version its last answered poll named, if it named one.
    version: Mutex<Option<String>>,
}

impl Peer {
    /// A sibling at `url` that signs with `secret`, for a test.
    #[cfg(any(test, feature = "test-support"))]
    pub fn fixed(machine: &str, url: &str, secret: &str) -> Peer {
        Peer {
            machine: machine.to_string(),
            url: url.trim_end_matches('/').to_string(),
            up: true,
            source: Source::Fixed,
            token: Mutex::new(Some(secret.to_string())),
            last_error: Mutex::new(None),
            version: Mutex::new(None),
        }
    }

    /// This sibling as one whose last poll failed with `why` — what a page's
    /// offline dot, and [`crate::reach`], read — for a test.
    #[cfg(any(test, feature = "test-support"))]
    pub fn failing(self, why: &str) -> Peer {
        *self.last_error.lock().expect("fresh") = Some(why.to_string());
        self
    }

    /// The tunnel token to sign with: the cached one, or a fresh fetch.
    fn secret(&self, fresh: bool) -> Result<String, String> {
        if !fresh && let Some(token) = self.token.lock().ok().and_then(|t| t.clone()) {
            return Ok(token);
        }
        let token = match &self.source {
            Source::Api {
                api,
                account_id,
                tunnel_id,
            } => api
                .tunnel_token(account_id, tunnel_id)
                .map_err(|e| format!("could not fetch its tunnel token: {e}"))?,
            #[cfg(any(test, feature = "test-support"))]
            Source::Fixed => return self.secret(false),
        };
        if let Ok(mut slot) = self.token.lock() {
            *slot = Some(token.clone());
        }
        Ok(token)
    }

    /// Send one request, signed, and return what came back — any status.
    ///
    /// A 403 with a token that was cached is retried once with a fresh one:
    /// that is what a rotated tunnel token looks like from here. Not a 401,
    /// which is a sibling saying the token is right and the clocks are not
    /// ([`Signature::Skewed`]) — a fresh token would be refused the same way.
    pub fn send(
        &self,
        method: &str,
        path: &str,
        query: &str,
        body: Option<&[u8]>,
    ) -> Result<Answer, String> {
        let cached = self.token.lock().is_ok_and(|t| t.is_some());
        let answer = self.attempt(&self.secret(false)?, method, path, query, body)?;
        if cached && answer.status == 403 && self.can_refetch() {
            return self.attempt(&self.secret(true)?, method, path, query, body);
        }
        Ok(answer)
    }

    fn can_refetch(&self) -> bool {
        matches!(self.source, Source::Api { .. })
    }

    fn attempt(
        &self,
        secret: &str,
        method: &str,
        path: &str,
        query: &str,
        body: Option<&[u8]>,
    ) -> Result<Answer, String> {
        static AGENT: std::sync::LazyLock<ureq::Agent> = std::sync::LazyLock::new(|| {
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(HTTP_TIMEOUT))
                // Every status is an answer to pass on: the page shows the
                // sibling's own refusal, not a transport error about it.
                .http_status_as_error(false)
                .build();
            ureq::Agent::with_parts(
                config,
                ureq::unversioned::transport::DefaultConnector::default(),
                Remembering::default(),
            )
        });
        let url = match query {
            "" => format!("{}{}", self.url, encode_path(path)),
            q => format!("{}{}?{q}", self.url, encode_path(path)),
        };
        let auth = sign(secret, now(), method, path);
        let sent = match (method, body) {
            ("POST", body) => AGENT
                .post(&url)
                .header("Authorization", &auth)
                .content_type("application/json")
                .send(body.unwrap_or_default()),
            _ => AGENT.get(&url).header("Authorization", &auth).call(),
        };
        let mut response = sent.map_err(|e| format!("could not reach {} ({e})", self.url))?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        let version = response
            .headers()
            .get(VERSION_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(fleet::parse_version);
        // The limit is on the unpacked bytes (ureq 3.5.2, the oldest taken), or
        // a few compressed megabytes could still fill this machine's memory.
        let body = response
            .body_mut()
            .with_config()
            .limit(ANSWER_LIMIT)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => {
                    format!("{} answered with too much to read", self.url)
                }
                e => format!("{} stopped answering midway ({e})", self.url),
            })?;
        Ok(Answer {
            status,
            content_type,
            body,
            version,
        })
    }

    /// Read this sibling's sessions once — and its account names, when the
    /// ones held are older than [`ACCOUNTS_EVERY`].
    pub fn poll(&self) -> Snapshot {
        let snapshot = self.read();
        if let Ok(mut last) = self.last_error.lock() {
            *last = match &snapshot {
                Snapshot::Rows(_) => None,
                Snapshot::Failed(why) => Some(why.clone()),
            };
        }
        if matches!(snapshot, Snapshot::Rows(_)) && accounts_stale(&self.machine) {
            self.ask_accounts();
        }
        snapshot
    }

    /// Ask this sibling which accounts it can start each harness under, and
    /// hold the answer for [`accounts`].
    ///
    /// A sibling older than `/api/accounts` answers "no such page", which is
    /// held as no accounts: the launcher then offers none, and launches there
    /// go out with no account, which that sibling understands. Any other
    /// failure keeps what was held, and is asked again after
    /// [`ACCOUNTS_EVERY`] like a success.
    pub fn ask_accounts(&self) {
        let fresh = match self.send("GET", "/api/accounts", "", None) {
            Ok(answer) if answer.status == 200 => serde_json::from_slice(&answer.body)
                .ok()
                .map(|named: BTreeMap<String, Vec<String>>| sane_accounts(named)),
            Ok(answer) if answer.status == 404 => Some(BTreeMap::new()),
            _ => None,
        };
        if let Ok(mut held) = ACCOUNTS.lock() {
            let entry = held
                .entry(self.machine.clone())
                .or_insert_with(|| Accounts {
                    at: Instant::now(),
                    by_agent: BTreeMap::new(),
                });
            entry.at = Instant::now();
            if let Some(fresh) = fresh {
                entry.by_agent = fresh;
            }
        }
    }

    /// Ask this sibling which agents it has, on the route its own page and the
    /// web launcher ask, `/api/agents` — or why it did not say.
    ///
    /// Blocks for up to [`HTTP_TIMEOUT`], so never on the thread that draws.
    pub fn ask_agents(&self) -> Result<Agents, String> {
        let answer = self.send("GET", "/api/agents", "", None)?;
        match answer.status {
            200 => serde_json::from_slice::<serde_json::Value>(&answer.body)
                .ok()
                .as_ref()
                .and_then(sane_agents)
                .ok_or_else(|| "its answer does not read".to_string()),
            404 => Err("its cctop is too old to say".to_string()),
            // It goes on screen, and is another machine's text.
            _ => Err(refusal(&answer).replace(char::is_control, " ")),
        }
    }

    /// Asked even when the account's listing says the tunnel is down: that
    /// listing is refreshed only every [`REDISCOVER`], and Cloudflare's own
    /// status trails a connector coming back. Trusting it kept a machine that
    /// was back shown as offline for minutes. The listing only explains a
    /// failure — a sibling whose tunnel has no connector answers with the
    /// edge's error page, which says much less.
    fn read(&self) -> Snapshot {
        let snapshot = self.ask_sessions();
        match snapshot {
            Snapshot::Failed(_) if !self.up => Snapshot::Failed(OFFLINE.into()),
            snapshot => snapshot,
        }
    }

    /// `GET path?query`, signed: the body of a 200, or why there is none —
    /// the tunnel's lack of a connector, when the listing says it has none, as
    /// [`read`](Self::read) puts it.
    pub fn get(&self, path: &str, query: &str) -> Result<String, String> {
        let offline = |why: String| match self.up {
            true => why,
            false => OFFLINE.into(),
        };
        let answer = self.send("GET", path, query, None).map_err(offline)?;
        match answer.status {
            200 => String::from_utf8(answer.body).map_err(|_| "its answer was not UTF-8".into()),
            _ => Err(offline(refusal(&answer))),
        }
    }

    /// Which cctop this sibling runs, as its last answered poll said —
    /// `None` before one, and for a sibling too old to say. See
    /// [`VERSION_HEADER`].
    pub fn version(&self) -> Option<String> {
        self.version.lock().ok()?.clone()
    }

    fn ask_sessions(&self) -> Snapshot {
        let answer = match self.send("GET", "/api/sessions", "", None) {
            Ok(answer) if answer.status == 200 => answer,
            Ok(answer) => return Snapshot::Failed(refusal(&answer)),
            Err(why) => return Snapshot::Failed(why),
        };
        if let Ok(mut held) = self.version.lock() {
            *held = answer.version;
        }
        match String::from_utf8(answer.body) {
            Ok(json) => match fleet::parse(&self.machine, &json) {
                Ok(rows) => Snapshot::Rows(rows),
                Err(why) => Snapshot::Failed(why),
            },
            Err(_) => Snapshot::Failed("its answer was not UTF-8".into()),
        }
    }

    /// Open a WebSocket to `path` on this sibling, signed, carrying the
    /// browser's handshake headers that make it one — and nothing else of the
    /// browser's: its cookie is this machine's credential, not the sibling's.
    /// [`RESUME_HEADER`](crate::ws::RESUME_HEADER) goes too, for a tab coming
    /// back to its terminal; it means nothing to the rmux sockets a browser's
    /// handshake is relayed to.
    ///
    /// The `Origin` is the sibling's own, which is the frontend its share was
    /// minted for when the hub asked for the terminal ([`relayed_link`]).
    pub fn socket(
        &self,
        path: &str,
        query: &str,
        headers: &[(String, String)],
    ) -> Result<Upstream, String> {
        let (tls, rest) = match self.url.split_once("://") {
            Some(("https", rest)) => (true, rest),
            Some(("http", rest)) => (false, rest),
            _ => return Err(format!("{} is not an http origin", self.url)),
        };
        let host = rest.split('/').next().unwrap_or(rest);
        let mut head = format!(
            "GET {}{} HTTP/1.1\r\nHost: {host}\r\nOrigin: {}\r\nAuthorization: {}\r\n",
            encode_path(path),
            match query {
                "" => String::new(),
                q => format!("?{q}"),
            },
            self.url,
            sign(&self.secret(false)?, now(), "GET", path),
        );
        for (name, value) in headers {
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("sec-websocket-")
                || lower == "upgrade"
                || lower == "connection"
                || name.eq_ignore_ascii_case(crate::ws::RESUME_HEADER)
            {
                head.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        head.push_str("\r\n");
        let mut upstream = Upstream::connect(host, tls)?;
        upstream
            .write_all(head.as_bytes())
            .map_err(|e| format!("could not reach {} ({e})", self.url))?;
        Ok(upstream)
    }
}

/// A refusal in the sibling's own words when it gave some.
pub(crate) fn refusal(answer: &Answer) -> String {
    let said = String::from_utf8_lossy(&answer.body);
    let said = said.lines().next().unwrap_or("").trim();
    match said.is_empty() || answer.content_type.starts_with("text/html") {
        true => format!("answered HTTP {}", answer.status),
        false => format!("answered {}", said.chars().take(200).collect::<String>()),
    }
}

/// `path` with everything a URL path cannot carry as-is escaped.
fn encode_path(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The terminal link a sibling handed back, with its socket pointed at the
/// hub's relay instead: `e=wss://<sibling>/rmux-ws/…` becomes
/// `e=wss://<page host>/api/peer/<machine>/rmux-ws/…`, `ws` for a page on
/// plain http. Everything else in the link — the share's keys — is the
/// sibling's, untouched. `None` when the link has no socket shaped like that.
pub fn relayed_link(url: &str, sibling: &str, page_origin: &str, machine: &str) -> Option<String> {
    let (base, fragment) = url.split_once('#')?;
    let sibling_host = sibling.split_once("://")?.1;
    let (scheme, page_host) = match page_origin.split_once("://")? {
        ("https", rest) => ("wss", rest.split('/').next()?),
        ("http", rest) => ("ws", rest.split('/').next()?),
        _ => return None,
    };
    let mut moved = false;
    let params: Vec<String> = fragment
        .split('&')
        .map(|param| {
            let rest = param
                .strip_prefix("e=wss://")
                .or_else(|| param.strip_prefix("e=ws://"))
                .and_then(|r| r.strip_prefix(sibling_host))
                .and_then(|r| r.strip_prefix("/rmux-ws/"));
            match rest {
                Some(rest) => {
                    moved = true;
                    format!("e={scheme}://{page_host}/api/peer/{machine}/rmux-ws/{rest}")
                }
                None => param.to_string(),
            }
        })
        .collect();
    moved.then(|| format!("{base}#{}", params.join("&")))
}

/// How long one address may take to accept a connection.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// A TCP connection to `address`, each of its addresses tried in turn under
/// [`CONNECT_TIMEOUT`]. A plain `connect` waits out the kernel's SYN retries,
/// two minutes and more, on a network that dropped packets rather than
/// refusing — longer than a tab spends trying to get back at all.
fn connect_tcp(address: &str) -> std::io::Result<TcpStream> {
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "no address");
    for addr in resolve(address)? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Resolve `address`, remembering the last good answer and falling back to it
/// when a lookup fails.
///
/// `getaddrinfo` returns a *temporary* failure — `EAI_AGAIN`, "temporary
/// failure in name resolution" — often enough on some stacks (WSL2's in
/// particular) that a peer polled every few seconds would blink out over a
/// one-second hiccup that no choice of upstream resolver prevents. A sibling is
/// reached by a stable hostname — a Cloudflare tunnel's anycast address, which
/// does not move — so the last resolution is a safe thing to reuse while the
/// resolver is briefly unavailable.
///
/// ponytail: the cache never expires and is never evicted. A stale entry would
/// only ever be used *during* a lookup outage; the next lookup that succeeds
/// overwrites it, and if the cached address has genuinely moved the connect to
/// it fails and the poll re-resolves, so it self-corrects the moment DNS is
/// back. There are as many entries as there are siblings, which is a handful.
fn resolve(address: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
    use std::net::ToSocketAddrs;
    resolve_with(
        address,
        address.to_socket_addrs().map(Iterator::collect),
        &LAST_GOOD,
    )
}

/// The last good answer for each `host:port`, shared by [`resolve`] and
/// [`Remembering`].
static LAST_GOOD: Mutex<BTreeMap<String, Vec<std::net::SocketAddr>>> = Mutex::new(BTreeMap::new());

/// [`resolve`] for the polls and the forwarded requests, which go through ureq:
/// its own lookup, under its own timeout, with the same fallback.
///
/// ureq keeps this trait under `unversioned`, outside its semver promise, so a
/// ureq update may ask for a change here.
#[derive(Debug, Default)]
struct Remembering(ureq::unversioned::resolver::DefaultResolver);

impl ureq::unversioned::resolver::Resolver for Remembering {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        use ureq::unversioned::resolver::DefaultResolver;
        let looked_up = self.0.resolve(uri, config, timeout);
        let Some(address) = uri
            .scheme()
            .zip(uri.authority())
            .and_then(|(scheme, authority)| DefaultResolver::host_and_port(scheme, authority))
        else {
            return looked_up;
        };
        let mut out = self.empty();
        // What an answer holds; pushing past it panics, and [`resolve`] remembers
        // a lookup whole.
        for addr in resolve_with(&address, looked_up.map(|a| a.to_vec()), &LAST_GOOD)?
            .into_iter()
            .take(16)
        {
            out.push(addr);
        }
        Ok(out)
    }
}

/// The cache decision behind [`resolve`], with the lookup and the store handed
/// in so it can be exercised without the system resolver.
fn resolve_with<E>(
    address: &str,
    looked_up: Result<Vec<std::net::SocketAddr>, E>,
    cache: &Mutex<BTreeMap<String, Vec<std::net::SocketAddr>>>,
) -> Result<Vec<std::net::SocketAddr>, E> {
    match looked_up {
        Ok(addrs) => {
            // An empty answer is not worth remembering, and must not shadow a
            // real one already cached for this host.
            if !addrs.is_empty()
                && let Ok(mut cache) = cache.lock()
            {
                cache.insert(address.to_string(), addrs.clone());
            }
            Ok(addrs)
        }
        Err(e) => match cache.lock().ok().and_then(|c| c.get(address).cloned()) {
            Some(addrs) => Ok(addrs),
            None => Err(e),
        },
    }
}

/// A connection to a sibling: plain TCP for an `http://` one (a test's), TLS
/// for every real one.
pub enum Upstream {
    Plain(TcpStream),
    Tls(Box<rustls::ClientConnection>, TcpStream),
}

impl Upstream {
    fn connect(host: &str, tls: bool) -> Result<Upstream, String> {
        let address = match (host.contains(':'), tls) {
            (true, _) => host.to_string(),
            (false, true) => format!("{host}:443"),
            (false, false) => format!("{host}:80"),
        };
        let stream = connect_tcp(&address).map_err(|e| format!("could not reach {host} ({e})"))?;
        // Keys and keepalives are a few bytes each, and Nagle would hold
        // each one back behind the last one's ack.
        let _ = stream.set_nodelay(true);
        if !tls {
            return Ok(Upstream::Plain(stream));
        }
        static CONFIG: std::sync::LazyLock<Option<Arc<rustls::ClientConfig>>> =
            std::sync::LazyLock::new(|| {
                let roots = rustls::RootCertStore {
                    roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
                };
                let config = rustls::ClientConfig::builder_with_provider(
                    cctop_tunnel::crypto_provider().into(),
                )
                .with_safe_default_protocol_versions()
                .ok()?
                .with_root_certificates(roots)
                .with_no_client_auth();
                Some(Arc::new(config))
            });
        let config = CONFIG.clone().ok_or("TLS could not be set up")?;
        let name = rustls::pki_types::ServerName::try_from(
            host.split(':').next().unwrap_or(host).to_string(),
        )
        .map_err(|_| format!("{host} is not a name TLS can check"))?;
        let conn = rustls::ClientConnection::new(config, name).map_err(|e| e.to_string())?;
        Ok(Upstream::Tls(Box::new(conn), stream))
    }

    /// The socket underneath, for a caller that polls it alongside its own.
    pub fn socket(&self) -> &TcpStream {
        match self {
            Upstream::Plain(s) | Upstream::Tls(_, s) => s,
        }
    }

    /// Write `data`, and for TLS whatever records are owed — the handshake's
    /// first flight included, since rustls holds plaintext written before the
    /// handshake until it is done.
    pub fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        match self {
            Upstream::Plain(s) => s.write_all(data),
            Upstream::Tls(conn, s) => {
                conn.writer().write_all(data)?;
                flush(conn, s)
            }
        }
    }

    /// After the socket polled readable: append what it carried to `out`, and
    /// say whether the far side is still open. One read of the socket, so it
    /// never blocks past what `poll` promised.
    pub fn read_ready(&mut self, out: &mut Vec<u8>) -> std::io::Result<bool> {
        let mut buf = [0u8; 16 * 1024];
        match self {
            Upstream::Plain(s) => {
                let n = s.read(&mut buf)?;
                out.extend_from_slice(&buf[..n]);
                Ok(n > 0)
            }
            Upstream::Tls(conn, s) => {
                if conn.read_tls(s)? == 0 {
                    return Ok(false);
                }
                conn.process_new_packets()
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
                loop {
                    match conn.reader().read(&mut buf) {
                        Ok(0) => return Ok(false),
                        Ok(n) => out.extend_from_slice(&buf[..n]),
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(e) => return Err(e),
                    }
                }
                // The handshake's replies, and the plaintext held behind it.
                flush(conn, s)?;
                Ok(true)
            }
        }
    }

    /// Pump bytes between `client` and this connection until either side
    /// closes. One thread and `poll(2)` rather than a thread per direction,
    /// because a TLS connection is one state machine that both directions
    /// drive and cannot be split in two.
    pub fn pump(mut self, client: &mut TcpStream) {
        // A terminal sits quiet for minutes; the request deadlines that guard
        // every other route would cut it off mid-session.
        let _ = client.set_read_timeout(None);
        let _ = client.set_write_timeout(None);
        let mut buf = [0u8; 16 * 1024];
        let mut out = Vec::new();
        loop {
            let mut fds = [
                libc::pollfd {
                    fd: client.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.socket().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: two valid pollfds on fds both owned for this call.
            if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            if fds[0].revents != 0 {
                match client.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        if self.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            if fds[1].revents != 0 {
                out.clear();
                let open = self.read_ready(&mut out);
                if client.write_all(&out).is_err() || !matches!(open, Ok(true)) {
                    break;
                }
            }
        }
        let _ = client.shutdown(std::net::Shutdown::Both);
        let _ = self.socket().shutdown(std::net::Shutdown::Both);
    }
}

fn flush(conn: &mut rustls::ClientConnection, s: &mut TcpStream) -> std::io::Result<()> {
    while conn.wants_write() {
        conn.write_tls(s)?;
    }
    Ok(())
}

/// How often a sibling's account names are asked for again. Accounts are
/// added on a scale of days, and one added over there shows up here within
/// this — the same bound as [`REDISCOVER`] puts on a new machine.
const ACCOUNTS_EVERY: Duration = REDISCOVER;

/// One sibling's account names, per harness, and when they were asked for.
struct Accounts {
    at: Instant,
    by_agent: BTreeMap<String, Vec<String>>,
}

/// Every sibling's account names, by machine — kept apart from [`KNOWN`],
/// whose peers are made anew at every listing, so the names outlive one.
static ACCOUNTS: Mutex<BTreeMap<String, Accounts>> = Mutex::new(BTreeMap::new());

/// What another machine said its accounts are, cut down to what this one
/// will offer: a harness an account means something to, and names that
/// [`account_ok`](crate::remote_open::account_ok) passes, each once and a
/// screenful at most. The names go on screen and into a route.
fn sane_accounts(named: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    named
        .into_iter()
        .filter(|(agent, _)| {
            crate::pricing::Provider::parse(agent)
                .and_then(crate::config::profile_env)
                .is_some()
        })
        .map(|(agent, names)| {
            let mut kept: Vec<String> = Vec::new();
            for name in names {
                if crate::remote_open::account_ok(&name) && !kept.contains(&name) {
                    kept.push(name);
                }
            }
            kept.truncate(32);
            (agent, kept)
        })
        .collect()
}

/// What a sibling said it can start: see [`Peer::ask_agents`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agents {
    pub names: Vec<String>,
    /// Whether it starts anything at all: a `cctop serve` with actions off
    /// lists its agents and refuses every launch.
    pub actions: bool,
}

/// The agents in another machine's `/api/agents` answer: the ones this cctop
/// knows by name, each once and in its own order, whatever else was said.
/// `None` when there is no list in it.
fn sane_agents(said: &serde_json::Value) -> Option<Agents> {
    let there = said["agents"].as_array()?;
    Some(Agents {
        names: crate::alias::AGENTS
            .split_whitespace()
            .filter(|known| there.iter().any(|a| a.as_str() == Some(known)))
            .map(str::to_string)
            .collect(),
        actions: said["actions"].as_bool() != Some(false),
    })
}

fn accounts_stale(machine: &str) -> bool {
    ACCOUNTS.lock().is_ok_and(|held| {
        held.get(machine)
            .is_none_or(|a| a.at.elapsed() >= ACCOUNTS_EVERY)
    })
}

/// The accounts the sibling `machine` can start `agent` under, in its own
/// launcher's order, as of the last time it was asked — empty when it has
/// not said, or is too old to.
pub fn accounts(machine: &str, agent: &str) -> Vec<String> {
    ACCOUNTS
        .lock()
        .ok()
        .and_then(|held| held.get(machine)?.by_agent.get(agent).cloned())
        .unwrap_or_default()
}

/// Stand `names` in as what `machine` said its `agent` accounts are — for a
/// test of whoever offers them.
#[cfg(any(test, feature = "test-support"))]
pub fn set_accounts(machine: &str, agent: &str, names: &[&str]) {
    if let Ok(mut held) = ACCOUNTS.lock() {
        let entry = held.entry(machine.to_string()).or_insert_with(|| Accounts {
            at: Instant::now(),
            by_agent: BTreeMap::new(),
        });
        entry.by_agent.insert(
            agent.to_string(),
            names.iter().map(|n| n.to_string()).collect(),
        );
    }
}

/// The siblings found at the last listing, for whoever has to reach one by
/// name — the hub's relay — whichever thread found them.
static KNOWN: Mutex<Vec<Arc<Peer>>> = Mutex::new(Vec::new());

/// The sibling called `machine`, if the last listing had one.
pub fn find(machine: &str) -> Option<Arc<Peer>> {
    KNOWN
        .lock()
        .ok()?
        .iter()
        .find(|p| p.machine == machine)
        .cloned()
}

/// Every sibling the last listing found, by name, with why its last poll
/// failed when it did — what the launcher offers as places to start an agent.
pub fn known() -> Vec<(String, Option<String>)> {
    KNOWN
        .lock()
        .map(|known| {
            known
                .iter()
                .map(|p| {
                    let why = p.last_error.lock().ok().and_then(|e| e.clone());
                    (p.machine.clone(), why)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Every sibling whose last poll failed, and why: the offline dots.
pub fn offline() -> Vec<(String, String)> {
    KNOWN
        .lock()
        .map(|known| {
            known
                .iter()
                .filter_map(|p| {
                    let why = p.last_error.lock().ok()?.clone()?;
                    Some((p.machine.clone(), why))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Stand `peers` in as the known siblings — for a test of whoever reaches one
/// by name.
#[cfg(any(test, feature = "test-support"))]
pub fn set_known(peers: Vec<Arc<Peer>>) {
    if let Ok(mut known) = KNOWN.lock() {
        *known = peers;
    }
}

/// Stand `skipped` in as the tunnels the last listing could not read — for a
/// test of whoever names them.
#[cfg(any(test, feature = "test-support"))]
pub fn set_skipped(skipped: Vec<Skipped>) {
    if let Ok(mut held) = SKIPPED.lock() {
        *held = skipped;
    }
}

/// Add `peer` to the known siblings, in place of one by the same name — for
/// a test that shares the process's list with others running beside it.
#[cfg(any(test, feature = "test-support"))]
pub fn add_known(peer: Arc<Peer>) {
    if let Ok(mut known) = KNOWN.lock() {
        known.retain(|p| p.machine != peer.machine);
        known.push(peer);
    }
}

/// A sibling's serve on loopback, for the tests of whoever asks one.
#[cfg(any(test, feature = "test-support"))]
pub mod fake {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// The tunnel token the fake signs are checked against. Made up.
    pub const SECRET: &str = "made-up-tunnel-token";

    /// Answer every `GET` signed with [`SECRET`] with `status` and `body`,
    /// refuse an unsigned one with 401, and record each request's target.
    /// Returns the origin to hand [`Peer::fixed`](super::Peer::fixed).
    pub fn sibling(status: u16, body: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
        sibling_at(status, body, None)
    }

    /// [`sibling`], answering as cctop `version` in the
    /// [`VERSION_HEADER`](super::VERSION_HEADER) — or, with `None`, as one
    /// from before the header.
    pub fn sibling_at(
        status: u16,
        body: &'static str,
        version: Option<&'static str>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let target = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_string();
                let path = target.split('?').next().unwrap_or_default().to_string();
                let mut signed = false;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':')
                        && name.eq_ignore_ascii_case("authorization")
                    {
                        signed = super::verify(SECRET, value.trim(), "GET", &path, super::now())
                            == super::Signature::Good;
                    }
                }
                log.lock().unwrap().push(target);
                let (status, body) = match signed {
                    true => (status, body),
                    false => (401, "unsigned"),
                };
                let mut stream = reader.into_inner();
                let said = version
                    .map(|v| format!("{}: {v}\r\n", super::VERSION_HEADER))
                    .unwrap_or_default();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{said}Connection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, seen)
    }
}

/// A tunnel on the account that names a cctop but cannot be read as one.
///
/// The account's tunnels *are* the list of machines, so a tunnel that is named
/// for a cctop and then left out is a machine that never appears in the table
/// — with nothing on screen to say so, which is the one thing a missing
/// machine must not be. So each of them is kept, with the reason, and
/// [`skipped`] and `cctop doctor` name them.
///
/// A tunnel that is not named for a cctop is not one: an account may carry
/// tunnels for anything at all, and listing those here would fill the report
/// with machines that do not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The tunnel's name, as the account lists it.
    pub name: String,
    /// Why this one is not a machine here.
    pub why: String,
}

/// The account's other cctops: every `cctop-*` tunnel but this machine's own,
/// at the hostname its ingress lists first — or at that one's `-link`
/// sibling when it has one, since that is the hostname outside Cloudflare
/// Access when Access fronts the page, and a server has nobody to log in.
///
/// A tunnel whose ingress cannot be read is left out rather than failing the
/// rest: one machine's oddity is not every machine's. It is *named*, though,
/// in the second half of the answer — see [`Skipped`].
///
/// ponytail: a sibling whose page is behind Access with public token links
/// off has no hostname outside Access, and its poll fails at the edge with
/// the login page — shown as offline, with that reason.
fn discover(
    api: &Arc<Api>,
    account_id: &str,
    own_tunnel: Option<&str>,
    held: &[Arc<Peer>],
) -> Result<(Vec<Arc<Peer>>, Vec<Skipped>), crate::cloudflare::Error> {
    let mut found = Vec::new();
    let mut skipped = Vec::new();
    for tunnel in api.tunnels(account_id)? {
        let Some(machine) = tunnel.name.strip_prefix(TUNNEL_PREFIX) else {
            continue;
        };
        if Some(tunnel.id.as_str()) == own_tunnel {
            continue;
        }
        if machine.is_empty() {
            skipped.push(Skipped {
                name: tunnel.name.clone(),
                why: "its name is `cctop-` with no machine name after it".into(),
            });
            continue;
        }
        let known = held.iter().find(
            |p| matches!(&p.source, Source::Api { tunnel_id, .. } if *tunnel_id == tunnel.id),
        );
        let hosts = match api.ingress_hostnames(account_id, &tunnel.id) {
            Ok(hosts) => hosts,
            // One failed call is not a machine leaving: the hostname it had
            // two minutes ago is all but certainly the one it still has, and
            // its own poll says so if not.
            Err(_) if let Some(known) = known => {
                found.push(Arc::clone(known));
                continue;
            }
            Err(why) => {
                skipped.push(Skipped {
                    name: tunnel.name.clone(),
                    why: format!("its ingress could not be read: {why}"),
                });
                continue;
            }
        };
        let Some(page) = hosts.first() else {
            skipped.push(Skipped {
                name: tunnel.name.clone(),
                why: "its ingress names no hostname".into(),
            });
            continue;
        };
        let link = crate::cloudflare::link_hostname(page);
        let host = match hosts.contains(&link) {
            true => link,
            false => page.clone(),
        };
        // A token already fetched for this tunnel is kept across listings:
        // fetching it again every listing would be a call per sibling per
        // listing for an answer that only changes when someone rotates it.
        // What its last poll said is kept too, or an offline machine would
        // look well from here until it is polled again.
        let kept = |slot: fn(&Peer) -> &Mutex<Option<String>>| {
            Mutex::new(known.and_then(|p| slot(p).lock().ok()?.clone()))
        };
        found.push(Arc::new(Peer {
            machine: machine.to_string(),
            url: format!("https://{host}"),
            up: tunnel.up,
            source: Source::Api {
                api: Arc::clone(api),
                account_id: account_id.to_string(),
                tunnel_id: tunnel.id.clone(),
            },
            token: kept(|p| &p.token),
            last_error: kept(|p| &p.last_error),
            version: kept(|p| &p.version),
        }));
    }
    Ok((found, skipped))
}

/// What it takes to list the account's tunnels: the API, the account, and
/// this machine's own tunnel to leave out. `None` with no account, with one
/// connected by tunnel token alone (no API token to list with), and in a test,
/// which must never reach a real account.
fn account_api() -> Option<(Arc<Api>, String, Option<String>)> {
    if crate::under_test() {
        return None;
    }
    let account = crate::tunnel::account()?;
    let (Some(api_token), Some(account_id)) = (account.api_token.clone(), account.account_id)
    else {
        return None;
    };
    // The tunnel to leave out: this machine's own, so it does not read itself
    // as a sibling. The token's own copy first, since it is what the tunnel
    // is running, and the account's recorded id as the fallback — a token
    // that cannot be decoded would otherwise leave this machine in its own
    // table, under its own name, as though it were somewhere else.
    let own = cctop_tunnel::cloudflare::Credentials::from_token(&account.token)
        .ok()
        .map(|c| c.tunnel_id.to_string())
        .or_else(|| account.tunnel_id.clone());
    let auth = match account.login {
        true => Auth::Login(api_token),
        false => Auth::Pasted(api_token),
    };
    Some((Arc::new(Api::with(&auth)), account_id, own))
}

/// The sibling called `machine`, listing the account to find it when this
/// process has not — which is the case for anything but a dashboard or a
/// server: the bridge a remote tab runs ([`crate::remote_open`]) is a process
/// of its own, started long after the listing that showed the row.
pub fn lookup(machine: &str) -> Result<Arc<Peer>, String> {
    if let Some(peer) = find(machine) {
        return Ok(peer);
    }
    let (api, account_id, own) = account_api().ok_or(
        "this machine has no Cloudflare account to find its siblings with — `cctop tunnel setup`",
    )?;
    discover(&api, &account_id, own.as_deref(), &[])
        .map_err(|e| format!("could not list the account's machines: {e}"))?
        .0
        .into_iter()
        .find(|p| p.machine == machine)
        .ok_or_else(|| format!("no machine called {machine} on this Cloudflare account"))
}

/// The tunnels on the account that name a cctop and could not be read as one,
/// with the reason for each.
///
/// Held from the last listing, so the dashboard, a server and `cctop doctor`
/// can all say the same thing about a machine that never appears.
static SKIPPED: Mutex<Vec<Skipped>> = Mutex::new(Vec::new());

/// The tunnels on the account that name a cctop and could not be read as one.
pub fn skipped() -> Vec<Skipped> {
    SKIPPED.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Why the account's machines could not be listed.
///
/// Two, and they need different fixes: a machine that cannot be found
/// because there is no account is a thing to set up, and one that cannot be
/// found because the account's tunnels could not be read is a thing to fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FleetError {
    /// This machine has no Cloudflare account to find its siblings with.
    NoAccount,
    /// The account is there, but its tunnels could not be listed.
    List(String),
}

impl std::fmt::Display for FleetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FleetError::NoAccount => f.write_str(
                "this machine has no Cloudflare account to find its siblings with — \
                 `cctop tunnel setup --browser`",
            ),
            FleetError::List(why) => {
                write!(f, "could not list the account's machines: {why}")
            }
        }
    }
}

/// The account's machines, as one listing: the siblings that can be read and
/// the tunnels that name a cctop but could not be read as one.
///
/// For `cctop doctor`, which is the one place that can afford to make the
/// round trip — a dashboard polls on its own cadence and says nothing.
pub fn fleet() -> Result<(Vec<Arc<Peer>>, Vec<Skipped>), FleetError> {
    let (api, account_id, own) = account_api().ok_or(FleetError::NoAccount)?;
    discover(&api, &account_id, own.as_deref(), &[]).map_err(|e| FleetError::List(e.to_string()))
}

/// The machines of `held` that a new listing shows have left the account.
///
/// One still on it that could only not be read this time joins `found` as it
/// was: it goes on being polled where it last answered, so its rows are kept
/// fresh or known to be stale, and a later listing can still say it has gone.
fn departed(held: &[Arc<Peer>], found: &mut Vec<Arc<Peer>>, skipped: &[Skipped]) -> Vec<String> {
    let mut gone = Vec::new();
    for peer in held {
        if found.iter().any(|f| f.machine == peer.machine) {
            continue;
        }
        match skipped.iter().any(|s| machine_of(&s.name) == peer.machine) {
            true => found.push(Arc::clone(peer)),
            false => gone.push(peer.machine.clone()),
        }
    }
    gone
}

/// Find and poll this account's other cctops on a thread of their own, for as
/// long as `report` keeps returning `true`, handing it each sibling's
/// snapshot as it lands. A sibling that leaves the account is reported once
/// more, as `None`, so its rows are not kept as those of one that is down.
///
/// `false` when there is nothing to find them with — no account, or one
/// connected by tunnel token alone, which holds no API token to list
/// anything — and in a test, which must never reach a real account. Once per
/// process: the dashboard and a server inside it share one poller.
pub fn spawn(mut report: impl FnMut(&str, Option<Snapshot>) -> bool + Send + 'static) -> bool {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some((api, account_id, own)) = account_api() else {
        return false;
    };
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return false;
    }
    std::thread::Builder::new()
        .name("cctop-peers".into())
        .spawn(move || {
            // Parsing every sibling's rows is the table's refresh, not anyone's
            // work. It starts nothing that outlives a request.
            crate::priority::background();
            let mut listed: Option<Instant> = None;
            loop {
                if listed.is_none_or(|at| at.elapsed() >= REDISCOVER) {
                    let held = KNOWN.lock().map(|k| k.clone()).unwrap_or_default();
                    match discover(&api, &account_id, own.as_deref(), &held) {
                        Ok((mut found, skipped)) => {
                            for machine in departed(&held, &mut found, &skipped) {
                                if !report(&machine, None) {
                                    return;
                                }
                            }
                            if let Ok(mut known) = KNOWN.lock() {
                                *known = found;
                            }
                            // A tunnel that names a cctop and cannot be read is
                            // a machine that never appears; keeping the reason
                            // is what lets anything say so.
                            if let Ok(mut held) = SKIPPED.lock() {
                                *held = skipped;
                            }
                        }
                        Err(why) => crate::elog::event(
                            "peer",
                            "discover",
                            serde_json::json!({"failed": why.to_string()}),
                        ),
                    }
                    listed = Some(Instant::now());
                }
                let peers = KNOWN.lock().map(|k| k.clone()).unwrap_or_default();
                for peer in peers {
                    if !report(&peer.machine, Some(peer.poll())) {
                        return;
                    }
                }
                std::thread::sleep(fleet::POLL);
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "eyJhIjoi-made-up-tunnel-token";

    #[test]
    fn a_transient_lookup_failure_reuses_the_last_good_address() {
        let cache = Mutex::new(BTreeMap::new());
        let addr: std::net::SocketAddr = "1.2.3.4:443".parse().unwrap();
        let fail = || std::io::Error::other("temporary failure");

        // A good lookup is remembered.
        assert_eq!(
            resolve_with::<std::io::Error>("peer:443", Ok(vec![addr]), &cache).unwrap(),
            vec![addr]
        );
        // A later failure for the same host reuses it rather than failing.
        assert_eq!(
            resolve_with("peer:443", Err(fail()), &cache).unwrap(),
            vec![addr]
        );
        // A host never resolved has nothing to fall back to.
        assert!(resolve_with("other:443", Err(fail()), &cache).is_err());
        // An empty answer is not cached, so it cannot shadow the good one.
        assert!(
            resolve_with::<std::io::Error>("peer:443", Ok(vec![]), &cache)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            resolve_with("peer:443", Err(fail()), &cache).unwrap(),
            vec![addr]
        );
    }

    /// The table is megabytes a poll, so it is asked for compressed: ureq asks
    /// only when its `gzip` feature is on.
    #[test]
    fn a_poll_asks_for_a_compressed_table() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 4096];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf).unwrap() {
                    0 => break,
                    n => head.extend_from_slice(&buf[..n]),
                }
            }
            String::from_utf8_lossy(&head).to_lowercase()
        });
        let _ = Peer::fixed("packed", &url, SECRET).poll();
        let head = asked.join().unwrap();
        assert!(head.contains("accept-encoding: gzip"), "{head}");
    }

    /// A small compressed body that unpacks past the limit is refused rather
    /// than held.
    #[test]
    fn an_answer_is_bounded_once_unpacked() {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::copy(&mut std::io::repeat(b' ').take(ANSWER_LIMIT + 1), &mut gz).unwrap();
        let packed = gz.finish().unwrap();
        assert!((packed.len() as u64) < ANSWER_LIMIT / 8);

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0u8; 4096]);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n",
                packed.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            // The reader may hang up once it has seen enough.
            let _ = stream.write_all(&packed);
        });
        let answer = Peer::fixed("bomb", &url, SECRET).send("GET", "/api/sessions", "", None);
        served.join().unwrap();
        let why = answer.expect_err("refused");
        assert!(why.contains("too much"), "{why}");
    }

    /// The poll goes through ureq, not [`connect_tcp`], and has to survive the
    /// same hiccup. `.invalid` never resolves, so only the remembered address
    /// can answer.
    #[test]
    fn a_poll_survives_a_failed_lookup() {
        let (url, _) = fake::sibling(200, "[]");
        let addr: std::net::SocketAddr = url["http://".len()..].parse().unwrap();
        let host = format!("cctop-hiccup.invalid:{}", addr.port());
        let peer = Peer::fixed("hiccup", &format!("http://{host}"), fake::SECRET);
        assert!(matches!(peer.poll(), Snapshot::Failed(_)));
        LAST_GOOD.lock().unwrap().insert(host, vec![addr]);
        assert!(matches!(peer.poll(), Snapshot::Rows(_)));
    }

    /// A renamed tunnel's old name goes; one whose ingress Cloudflare would
    /// not read this minute is a machine still there — and still held, so the
    /// listing it is missing from can say it went.
    #[test]
    fn only_a_machine_off_the_account_is_reported_gone() {
        let peer = |name: &str| Arc::new(Peer::fixed(name, "http://127.0.0.1:1", SECRET));
        let held = [peer("kept"), peer("renamed"), peer("unread")];
        let skipped = [Skipped {
            name: format!("{TUNNEL_PREFIX}unread"),
            why: "its ingress could not be read".into(),
        }];
        let mut second = vec![peer("kept"), peer("new")];
        assert_eq!(departed(&held, &mut second, &skipped), ["renamed"]);
        assert!(second.iter().any(|p| Arc::ptr_eq(p, &held[2])));

        let mut third = vec![peer("kept"), peer("new")];
        assert_eq!(departed(&second, &mut third, &[]), ["unread"]);
        assert_eq!(third.len(), 2);
    }

    #[test]
    fn a_signature_checks_out_only_for_what_it_signed() {
        let verify = |secret: &str, header: &str, method: &str, path: &str, now| {
            super::verify(secret, header, method, path, now) == Signature::Good
        };
        let header = sign(SECRET, 1_000, "GET", "/api/sessions");
        assert!(header.starts_with("cctop-peer 1000."));
        assert!(verify(SECRET, &header, "GET", "/api/sessions", 1_000));
        // Another path, method, or token is another signature.
        assert!(!verify(SECRET, &header, "GET", "/api/config", 1_000));
        assert!(!verify(SECRET, &header, "POST", "/api/sessions", 1_000));
        assert!(!verify(
            "eyJhIjoi-another",
            &header,
            "GET",
            "/api/sessions",
            1_000
        ));
        // A serve with no tunnel token takes no signature at all — not even
        // one made with the empty string.
        let empty = sign("", 1_000, "GET", "/api/sessions");
        assert!(!verify("", &empty, "GET", "/api/sessions", 1_000));
        for junk in [
            "",
            "cctop-peer",
            "cctop-peer 1000",
            "Bearer x",
            "cctop-peer x.y",
        ] {
            assert!(!verify(SECRET, junk, "GET", "/", 1_000), "{junk}");
        }
    }

    /// A sibling's account names are held per machine, cut to the harnesses
    /// an account means something to and to names fit for a route; one too
    /// old to have `/api/accounts` has none, and one that fails keeps what it
    /// had.
    #[test]
    fn a_siblings_accounts_are_asked_for_and_held_per_machine() {
        let (url, seen) = fake::sibling(
            200,
            r#"{"claude":["default","work","-x","a b","work"],"codex":["default"],"devin":["x"]}"#,
        );
        let peer = Peer::fixed("acct-new", &url, fake::SECRET);
        peer.ask_accounts();
        assert_eq!(accounts("acct-new", "claude"), ["default", "work"]);
        assert_eq!(accounts("acct-new", "codex"), ["default"]);
        assert!(accounts("acct-new", "devin").is_empty());
        assert_eq!(seen.lock().unwrap().as_slice(), ["/api/accounts"]);
        assert!(!accounts_stale("acct-new"), "asked just now");

        let (url, _) = fake::sibling(404, "404 Not Found: no such page");
        let old = Peer::fixed("acct-old", &url, fake::SECRET);
        set_accounts("acct-old", "claude", &["stale"]);
        old.ask_accounts();
        assert!(accounts("acct-old", "claude").is_empty(), "too old: none");

        let (url, _) = fake::sibling(500, "busy");
        let flaky = Peer::fixed("acct-flaky", &url, fake::SECRET);
        set_accounts("acct-flaky", "claude", &["default", "work"]);
        flaky.ask_accounts();
        assert_eq!(accounts("acct-flaky", "claude"), ["default", "work"]);
        assert!(accounts("acct-never", "claude").is_empty());
    }

    /// A sibling's agents are read off its `/api/agents`, cut to the names
    /// this cctop knows; one that did not say is never one that has none.
    #[test]
    fn a_siblings_agents_are_cut_to_the_known_ones() {
        let ask = |status, body| {
            let (url, seen) = fake::sibling(status, body);
            let said = Peer::fixed("agents", &url, fake::SECRET).ask_agents();
            assert_eq!(seen.lock().unwrap().as_slice(), ["/api/agents"]);
            said
        };
        let said = ask(
            200,
            r#"{"actions":true,"agents":["opencode","rm -rf","codex",7,"codex","\u001b[2J"]}"#,
        )
        .unwrap();
        assert!(said.actions);
        let mut names = said.names;
        names.sort();
        assert_eq!(names, ["codex", "opencode"]);
        let off = ask(200, r#"{"actions":false,"agents":[]}"#).unwrap();
        assert!(!off.actions && off.names.is_empty());
        let old = ask(404, "404 Not Found: no such page").unwrap_err();
        assert!(old.contains("too old"), "{old}");
        assert!(ask(500, "busy").is_err());
        assert!(ask(200, r#"{"agents":"claude"}"#).is_err());
    }

    /// A sibling's version is read off its poll's answer, and one too old to
    /// send it is not known rather than taken for old.
    #[test]
    fn a_siblings_version_rides_on_its_poll() {
        let (url, _) = fake::sibling_at(200, "[]", Some("0.40.1"));
        let peer = Peer::fixed("versioned", &url, fake::SECRET);
        assert_eq!(peer.version(), None, "nothing before a poll");
        assert!(matches!(peer.poll(), Snapshot::Rows(_)));
        assert_eq!(peer.version().as_deref(), Some("0.40.1"));

        let (url, _) = fake::sibling_at(200, "[]", None);
        let old = Peer::fixed("unversioned", &url, fake::SECRET);
        assert!(matches!(old.poll(), Snapshot::Rows(_)));
        assert_eq!(old.version(), None);
    }

    #[test]
    fn a_signature_is_good_for_a_minute_either_way() {
        let header = sign(SECRET, 1_000, "GET", "/api/sessions");
        let at = |secret, now| verify(secret, &header, "GET", "/api/sessions", now);
        assert_eq!(at(SECRET, 1_060), Signature::Good);
        assert_eq!(at(SECRET, 940), Signature::Good);
        assert_eq!(at(SECRET, 1_061), Signature::Skewed(61));
        assert_eq!(at(SECRET, 939), Signature::Skewed(61));
        // Whoever does not hold the secret is not told about the clock.
        assert_eq!(at("eyJhIjoi-another", 1_061), Signature::Bad);
    }

    /// A listing in which Cloudflare fails to say one tunnel's hostname keeps
    /// the machine as it was, and one that succeeds does not forget what the
    /// last poll said of it.
    #[test]
    fn a_failed_ingress_read_keeps_a_sibling_already_known() {
        use crate::cloudflare::fake::{api as fake_api, ok};
        use serde_json::json;
        let listed = || ok(json!([{"id": "t-box", "name": "cctop-box", "status": "healthy"}]));
        let (good, _seen) = fake_api(move |_method, path, _body| match path {
            p if p.ends_with("/configurations") => {
                ok(json!({"config": {"ingress": [{"hostname": "cctop-box.example.test"}]}}))
            }
            _ => listed(),
        });
        let (flaky, _seen) = fake_api(move |_method, path, _body| match path {
            p if p.ends_with("/configurations") => (
                502,
                json!({"success": false, "errors": [{"code": 1, "message": "try again"}]}),
            ),
            _ => listed(),
        });
        let list = |base: &str, held: &[Arc<Peer>]| {
            let api = Arc::new(Api::fake(base, "made-up-api-token"));
            discover(&api, "acct1", None, held).expect("lists")
        };
        let (first, _) = list(&good, &[]);
        *first[0].last_error.lock().unwrap() = Some("asleep".into());
        *first[0].version.lock().unwrap() = Some("0.42.0".into());

        let (kept, skipped) = list(&flaky, &first);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(kept[0].url, "https://cctop-box.example.test");

        let (again, _) = list(&good, &kept);
        assert_eq!(
            again[0].last_error.lock().unwrap().as_deref(),
            Some("asleep")
        );
        assert_eq!(again[0].version().as_deref(), Some("0.42.0"));
    }

    #[test]
    fn a_terminal_link_moves_its_socket_to_the_hubs_relay() {
        let url =
            "https://box.example.test/term/#e=wss://box.example.test/rmux-ws/4123/s/abc&k=key";
        assert_eq!(
            relayed_link(
                url,
                "https://box.example.test",
                "https://hub.example.test",
                "box"
            )
            .as_deref(),
            Some(
                "https://box.example.test/term/#e=wss://hub.example.test/api/peer/box/rmux-ws/4123/s/abc&k=key"
            )
        );
        // A hub page on plain http gets a plain socket.
        assert_eq!(
            relayed_link(
                url,
                "https://box.example.test",
                "http://127.0.0.1:7777",
                "box"
            )
            .as_deref(),
            Some(
                "https://box.example.test/term/#e=ws://127.0.0.1:7777/api/peer/box/rmux-ws/4123/s/abc&k=key"
            )
        );
        // A socket somewhere else is not the sibling's to relay.
        let elsewhere = "https://x/term/#e=wss://other.example.test/rmux-ws/1/s&k=key";
        assert_eq!(
            relayed_link(elsewhere, "https://box.example.test", "https://hub", "box"),
            None
        );
    }

    /// The TLS pump end to end against a real host: the request written
    /// before the handshake has to go out after it, and the answer has to
    /// come back through `poll`. Needs the network, so run by hand:
    /// `cargo test -p cctop-core peer::tests::the_tls_pump -- --ignored`.
    #[test]
    #[ignore]
    fn the_tls_pump_carries_a_whole_exchange() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut reader = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut client, _) = listener.accept().unwrap();
        let mut upstream = Upstream::connect("example.com", true).expect("connects");
        upstream
            .write_all(b"GET / HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n")
            .unwrap();
        let pump = std::thread::spawn(move || upstream.pump(&mut client));
        let mut got = String::new();
        let _ = reader.read_to_string(&mut got);
        pump.join().unwrap();
        assert!(got.starts_with("HTTP/1.1 200"), "{got}");
        assert!(got.contains("</html>"), "the whole body came through");
    }

    #[test]
    fn discovery_finds_the_other_cctop_tunnels_and_their_page_hostnames() {
        use crate::cloudflare::fake::{api as fake_api, ok};
        use serde_json::json;
        let (base, _seen) = fake_api(|_method, path, _body| match path {
            p if p.starts_with("/accounts/acct1/cfd_tunnel?") => ok(json!([
                {"id": "t-own", "name": "cctop-here", "status": "healthy"},
                {"id": "t-box", "name": "cctop-box", "status": "healthy"},
                {"id": "t-old", "name": "cctop-old", "status": "down"},
                {"id": "t-gated", "name": "cctop-gated", "status": "degraded"},
                {"id": "t-media", "name": "media-stack", "status": "healthy"},
            ])),
            "/accounts/acct1/cfd_tunnel/t-box/configurations" => ok(json!({"config": {"ingress": [
                {"hostname": "cctop-box.example.test"},
                {"hostname": "cctop-box-share.example.test"},
                {"service": "http_status:404"},
            ]}})),
            "/accounts/acct1/cfd_tunnel/t-old/configurations" => ok(json!({"config": {"ingress": [
                {"hostname": "cctop-old.example.test"},
            ]}})),
            "/accounts/acct1/cfd_tunnel/t-gated/configurations" => {
                ok(json!({"config": {"ingress": [
                    {"hostname": "cctop-gated.example.test"},
                    {"hostname": "cctop-gated-share.example.test"},
                    {"hostname": "cctop-gated-link.example.test"},
                ]}}))
            }
            _ => (
                404,
                json!({"success": false, "errors": [{"code": 7003, "message": "no route"}]}),
            ),
        });
        let api = Arc::new(Api::fake(&base, "made-up-api-token"));
        let (found, skipped) = discover(&api, "acct1", Some("t-own"), &[]).expect("lists");
        let seen: Vec<(&str, &str, bool)> = found
            .iter()
            .map(|p| (p.machine.as_str(), p.url.as_str(), p.up))
            .collect();
        assert_eq!(
            seen,
            [
                ("box", "https://cctop-box.example.test", true),
                ("old", "https://cctop-old.example.test", false),
                // Access fronts its page, so the hostname outside it.
                ("gated", "https://cctop-gated-link.example.test", true),
            ]
        );
        // A tunnel with no connector is offline without a request being made.
        assert!(matches!(found[1].poll(), Snapshot::Failed(why) if why.starts_with("offline")));
        // The tunnel that is not a cctop's is not a machine, and is not named
        // as one that could not be read.
        assert!(
            skipped.is_empty(),
            "a tunnel that is not named for a cctop is not a missing machine: {skipped:?}"
        );
    }

    /// A tunnel that names a cctop and cannot be read is a machine that never
    /// appears in the table, and nothing on screen says so. The reason is
    /// kept, so the doctor can name it.
    #[test]
    fn a_tunnel_that_names_a_cctop_and_cannot_be_read_is_named_with_its_reason() {
        use crate::cloudflare::fake::{api as fake_api, ok};
        use serde_json::json;
        let (base, _seen) = fake_api(|_method, path, _body| match path {
            p if p.starts_with("/accounts/acct1/cfd_tunnel?") => ok(json!([
                {"id": "t-own", "name": "cctop-here", "status": "healthy"},
                // Named for a machine, with an ingress that names nothing.
                {"id": "t-bare", "name": "cctop-bare", "status": "healthy"},
                // Named for a machine, with an ingress that cannot be read.
                {"id": "t-broken", "name": "cctop-broken", "status": "healthy"},
                // Named for a machine, with no ingress at all.
                {"id": "t-gone", "name": "cctop-gone", "status": "healthy"},
                // Not a cctop's tunnel at all: not a missing machine.
                {"id": "t-media", "name": "media-stack", "status": "healthy"},
            ])),
            "/accounts/acct1/cfd_tunnel/t-bare/configurations" => {
                ok(json!({"config": {"ingress": [{"service": "http_status:404"}]}}))
            }
            "/accounts/acct1/cfd_tunnel/t-broken/configurations" => (
                403,
                json!({"success": false, "errors": [{"code": 9109, "message": "not allowed"}]}),
            ),
            _ => (
                404,
                json!({"success": false, "errors": [{"code": 7003, "message": "no route"}]}),
            ),
        });
        let api = Arc::new(Api::fake(&base, "made-up-api-token"));
        let (found, skipped) = discover(&api, "acct1", Some("t-own"), &[]).expect("lists");
        assert!(
            found.is_empty(),
            "none of them could be read: {:?}",
            found.iter().map(|p| &p.machine).collect::<Vec<_>>()
        );
        let named: Vec<(&str, &str)> = skipped
            .iter()
            .map(|s| (s.name.as_str(), s.why.as_str()))
            .collect();
        assert_eq!(named.len(), 3, "{named:?}");
        assert!(
            named
                .iter()
                .any(|(n, why)| *n == "cctop-bare" && why.contains("names no hostname")),
            "{named:?}"
        );
        assert!(
            named
                .iter()
                .any(|(n, why)| *n == "cctop-broken" && why.contains("could not be read")),
            "{named:?}"
        );
        assert!(
            named
                .iter()
                .any(|(n, why)| *n == "cctop-gone" && why.contains("could not be read")),
            "{named:?}"
        );
        // The tunnel that is nobody's cctop is not in the list at all.
        assert!(!named.iter().any(|(n, _)| *n == "media-stack"), "{named:?}");
    }
}
