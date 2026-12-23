//! Handing a tab's agent to rmux, so it outlives the cctop that started it.
//!
//! A pane normally runs its agent on a pty [`shim::host`](crate::shim::host)
//! owns, which means the agent's life is cctop's life: quit, and the agent goes
//! with it. That is the wrong bargain for a coding session. Nothing about
//! watching sessions should require staying in the monitor.
//!
//! So the agent runs in a session of cctop's own rmux daemon ([`crate::mux`]),
//! and the pane runs `cctop mux attach` instead of the agent. What cctop hosts
//! is then only an rmux *client* — closing the pane detaches, quitting cctop
//! detaches, and the agent notices neither. Everything else is unchanged: it is
//! still a process on a pty cctop can draw and type into, so
//! [`attach`](crate::attach) and the pane machinery need to know nothing about
//! any of this.
//!
//! Reattaching falls out of the same command. `--create` attaches to the
//! session if it exists and creates it otherwise, so reopening a tab is the same
//! call as opening it, and the agent is found exactly where it was left —
//! scrollback and all.
//!
//! Every question here goes to that one daemon, over its protocol. Nothing in
//! this module runs an `rmux` binary, and nothing reaches the user's own rmux.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Prefix on every rmux session cctop creates.
///
/// A namespace, so `cctop-*` is unambiguously ours and a user's own sessions are
/// never adopted, reattached to, or killed by anything here.
const PREFIX: &str = "cctop";

/// How long one exchange with the daemon may take before cctop gives up.
///
/// Not the SDK's own 5s default. Shares used to be minted with a tunnel rmux
/// raised itself, which answered only once an ssh session to localhost.run was
/// up, and at 5s the page was told "could not open that terminal" while the
/// daemon went on to finish a share nobody was waiting for any more. The daemon
/// no longer dials anything for cctop (see [`share_link_with`]), so a mint is
/// quick again; the ceiling stays generous because a daemon busy with a dozen
/// agents is slow to answer, and giving up early costs more than waiting.
const DAEMON_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

/// Run one piece of SDK work against cctop's daemon and wait for it.
///
/// The SDK is async and cctop is not. Everything here is one short exchange
/// with a daemon on a unix socket, so a current-thread runtime built for the
/// call is the whole of what "async" needs to mean at this boundary — no
/// runtime is kept, and nothing above this function learns that one existed.
///
/// Always to the socket [`crate::mux::socket`] computes, and only ever
/// `connect`: what is asked here is a share of a session, which needs the
/// daemon holding it, and the SDK's own start path would look for an `rmux`
/// on PATH to run.
///
/// `socket` is the daemon's holding the session asked about, from
/// [`crate::mux::route`].
fn on_daemon<T, F, Fut>(socket: PathBuf, work: F) -> Result<T, String>
where
    F: FnOnce(rmux_sdk::Rmux) -> Fut,
    Fut: std::future::Future<Output = rmux_sdk::Result<T>>,
{
    let endpoint = rmux_sdk::RmuxEndpoint::UnixSocket(socket);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("could not start a runtime for rmux: {error}"))?;
    runtime.block_on(async move {
        let rmux = rmux_sdk::Rmux::builder()
            .endpoint(endpoint)
            .default_timeout(DAEMON_DEADLINE)
            .connect()
            .await
            .map_err(|error| format!("{error}"))?;
        work(rmux).await.map_err(|error| format!("{error}"))
    })
}

/// The command a tab's pane runs to sit on the session called `name`, creating
/// it with `argv` in it if it is not there yet.
///
/// The working directory is for a session being created, and is not used for
/// one being attached to, which is the behaviour wanted in both cases: a new
/// agent starts in its project, and an existing one is not moved.
pub fn attach_or_create(argv: &[String], name: &str, cwd: Option<&Path>) -> Vec<String> {
    crate::mux::attach_argv(name, Some((argv, cwd)))
}

/// Create the session before the client that attaches to it.
///
/// So the daemon is started, and the agent put in it, by this cctop rather
/// than by the pane's client: the daemon is then this process's child, and a
/// launch that fails here leaves the client's `--create` to try again and say
/// why in the pane. Best effort for that reason, and a session that already
/// exists is left alone: it is someone's running agent.
pub fn prepare(argv: &[String], name: &str, cwd: Option<&Path>) {
    let _ = start_detached(argv, name, cwd);
}

/// Start `argv` in a new session called `name` with no client on it at all.
///
/// For a tab this cctop stands for without watching — see
/// `ui::tabs::Shared` — whose agent is being replaced, and for an agent started
/// from the browser. The session is born with cctop's options, which are the
/// daemon's defaults (see `mux::defaults`). Starts the daemon if none is
/// running. A session of that name already there is success.
pub fn start_detached(argv: &[String], name: &str, cwd: Option<&Path>) -> Result<(), String> {
    start_detached_with(argv, name, cwd, &[])
}

/// [`start_detached`], with `env` (as `VAR=value`) added to what the agent is
/// started with.
///
/// Through the session's own environment rather than an `env VAR=value`
/// prefix on the argv: a prefix is what an account launch already puts there
/// ([`argv_under_profile`](crate::config::argv_under_profile)), and two of
/// them stacked is an argv the tab's label no longer reads its agent out of.
pub fn start_detached_with(
    argv: &[String],
    name: &str,
    cwd: Option<&Path>,
    env: &[String],
) -> Result<(), String> {
    crate::elog::event(
        "rmux",
        "prepare",
        serde_json::json!({ "session": name, "cmd": argv.join(" ") }),
    );
    if exists(name) {
        // A session whose agent died and was kept to say so (see
        // [`mux::REMAIN_ON_EXIT`](crate::mux::REMAIN_ON_EXIT)) is not someone's
        // running agent. Resuming the same conversation reuses its name, and
        // attaching to the corpse would show the old failure instead of
        // starting anything.
        if !ended_one(name) {
            return Ok(());
        }
        let _ = kill(name);
    }
    let mut environment = launch_env(argv);
    environment.extend(env.iter().cloned());
    crate::mux::new_session(name, cwd, environment, &launch_argv(argv))
}

/// The command that attaches to an existing session and nothing else.
///
/// Distinct from [`attach_or_create`] so that picking an agent from the
/// launcher which has since ended reports that, rather than silently creating
/// an empty session wearing its name.
pub fn attach(name: &str) -> Vec<String> {
    crate::mux::attach_argv(name, None)
}

/// One browser share of a multiplexer session.
#[derive(Clone)]
pub struct Share {
    /// The link that can type into the agent. A shell credential, and named
    /// that way so nothing here hands it out by accident.
    ///
    /// An `Option` because rmux mints one per role and a `--spectator-only`
    /// share has none — [`web_share`] refuses that rather than reaching for the
    /// read-only link, which is a different thing wearing the same shape.
    pub operator: Option<String>,
    /// The pairing code the browser asks for after the link, absent under
    /// `--no-pin`. Useless without the link and useless on its own, which is why
    /// it is safe to put on the status line while the link goes to the clipboard.
    pub pin: Option<String>,
    /// The public hostname the link reaches the terminal through, when it
    /// leaves this machine on a tunnel of cctop's. Safe to draw: it opens
    /// nothing without the link's token.
    pub host: Option<String>,
    /// Whether that hostname is on the account's own domain, where the user
    /// can choose it, rather than one a quick tunnel was handed.
    pub own_domain: bool,
}

/// Open `name`'s terminal to a browser.
///
/// `public` is an origin that reaches the daemon's share listener from off
/// this machine, which rmux writes into the link's fragment as the endpoint
/// the browser opens its socket to. Without one the endpoint is this
/// machine's loopback: correct, and reachable only from a browser already on
/// it. [`share_link_with`] decides which, and where `public` comes from.
///
/// Asked over the daemon's own IPC rather than by running `rmux web-share` and
/// reading its output. That is not a tidiness: the CLI prints the operator link
/// on stderr and the spectator link on stdout, the two are the same shape, and
/// the *stream* is the only thing telling them apart. Handing out input to a
/// live coding agent should not rest on which file descriptor a line arrived
/// on, and here it does not — the two links are separate fields.
///
/// `frontend` is where the link opens: `share.rmux.io` when `None`, or the
/// share hostname itself when the account tunnel's share front serves the app
/// there (see [`Road`]).
fn web_share(name: &str, frontend: Option<&str>, public: Option<&str>) -> Result<Share, String> {
    share_with(name, false, frontend, public)
}

/// cctop's quick tunnel to each daemon's share listener, by the port it
/// carries — a daemon that restarted listens somewhere else, and the tunnel to
/// the old port is dropped rather than handed out.
///
/// Not the tunnel `cctop serve --tunnel` holds, though both come from the same
/// client. That one lands on cctop's own server, where every route — the
/// socket relay included — wants the page's token, and a link opened cold on
/// `share.rmux.io` has never seen that token. Putting it in the share link
/// would hand whoever gets the link the whole dashboard. So a share with no
/// page of cctop's around it gets a road to rmux's listener, whose own token,
/// PIN and encryption are the whole of its door: the account tunnel's
/// `-share` hostname when this process holds that tunnel
/// ([`crate::tunnel::share_origin`]), where a front with no route but rmux's
/// app and its socket relays it, and this quick tunnel otherwise, straight to
/// the listener.
///
/// One for each daemon, however many sessions are shared: the listener is one
/// per daemon and tells shares apart by the token in the fragment. Held until
/// cctop exits, which is when the shares it handed out stop answering.
static PUBLIC: std::sync::Mutex<BTreeMap<u16, crate::tunnel::Tunnel>> =
    std::sync::Mutex::new(BTreeMap::new());

/// Let go of a quick share tunnel once the edge has refused it for good, so
/// the next share opens another, and forget the shares minted on it: they
/// would be handed out again with a hostname that no longer answers.
///
/// A tunnel being registered right now holds the lock and is no dead one, so
/// this does not wait for it.
fn drop_dead_road() {
    let Ok(mut held) = PUBLIC.try_lock() else {
        return;
    };
    let before = held.len();
    held.retain(|_, tunnel| tunnel.alive());
    if held.len() != before {
        crate::tunnel::shares_lost();
    }
}

/// The way a share minted for the world reaches the daemon.
struct Road {
    /// The public origin of the daemon's share listener.
    origin: String,
    /// Where the link opens, when not `share.rmux.io`: the share hostname
    /// itself, whose front serves rmux's app beside the socket. Only the
    /// account tunnel's has one; a quick tunnel lands on rmux's listener,
    /// which serves no app.
    frontend: Option<String>,
}

/// The public road to the daemon's share listener: the account tunnel's
/// share hostname when this process holds one, else a quick tunnel, started
/// if none is up. An error where the edge cannot be reached, which leaves the
/// caller a loopback share.
///
/// Blocking for as long as a quick registration takes — a few seconds — and
/// with the lock held, so two pages asking at once register one tunnel, not
/// two.
///
/// `address` is an agent's own hostname on the account's domain, used in
/// place of the default share hostname when the account tunnel is held.
fn public_origin(name: &str, address: Option<&str>) -> Result<Road, String> {
    let (socket, _) = crate::mux::route(name)?;
    let port = on_daemon(socket, |rmux| async move { rmux.web_config().await })?.port;
    // Before the quick tunnel, even one already up: links it carried keep
    // working until cctop exits, and new ones take the stable hostname.
    let held = match address {
        Some(host) => crate::tunnel::share_origin_at(port, host),
        None => crate::tunnel::share_origin(port),
    };
    if let Some(origin) = held {
        return Ok(Road {
            frontend: Some(format!("{origin}/")),
            origin,
        });
    }
    let quick = |origin: &str| Road {
        origin: origin.to_string(),
        frontend: None,
    };
    let mut held = PUBLIC.lock().map_err(|_| "the share tunnel is poisoned")?;
    if let Some(tunnel) = held.get(&port) {
        return Ok(quick(&tunnel.url));
    }
    // Another daemon's links stay up; those of one that has gone cannot.
    held.retain(|at, _| crate::tunnel::answers(*at));
    // A quick one even when an account is connected: the account's hostname
    // is the page's, and this listener is not the page.
    let tunnel = crate::tunnel::start(port, crate::tunnel::Want::Quick, None).map_err(|e| e.why)?;
    let road = quick(&tunnel.url);
    held.insert(port, tunnel);
    Ok(road)
}

/// The share for `name`, minted on the first ask and reused after it.
///
/// Reused because a share is not free. rmux keeps one per mint — `rmux
/// web-share list` grows a row each time — and when rmux raised its own tunnel
/// per share, a page reopened five times hit the relay's per-address rate
/// limit and came back untunnelled. One share per session per cctop is also
/// the honest number: it is one terminal, and every link minted for it opens
/// the same one.
///
/// Keyed by whether it is the embedded flavour, because that is a different
/// link and not a different terminal — see [`web_share_embedded`].
///
/// Whether the link reaches off this machine is the `bool`; see
/// [`share_link_with`] for which road it takes.
///
/// Held for the life of the process. If the session it belongs to ends, the
/// share ends with it and the cached link stops answering — which is correct,
/// since there is no terminal left for it to reach either.
pub fn share_link(
    name: &str,
    embedded: bool,
    frontend: Option<&str>,
) -> Result<(Share, bool), String> {
    share_link_with(name, embedded, frontend, false)
}

/// How long a minted share is kept and handed out again. Well inside the
/// share's own lifetime ([`SHARE_TTL`]), so a link is never served after the
/// daemon has expired it. A loopback link handed out because the way out was
/// down is not kept at all: see [`worth_keeping`].
const SHARE_REUSE: std::time::Duration = std::time::Duration::from_secs(20 * 60);

/// How long rmux keeps a share cctop minted, stated rather than left to the
/// daemon's default so [`SHARE_REUSE`] can be measured against it.
///
/// Days, because a link is opened and left open: six hours cut off a terminal
/// someone had kept in a tab since the morning. Not forever, which rmux would
/// allow by leaving the TTL unset: a share is minted every [`SHARE_REUSE`] the
/// page is in use and each stays a live way into the terminal until it
/// expires, so without a bound they pile up for as long as the session runs.
const SHARE_TTL: std::time::Duration = std::time::Duration::from_secs(3 * 24 * 60 * 60);

/// [`share_link`], with `fresh` to mint a new share even when one is held —
/// what a page asks for when the link it was given would not connect.
pub fn share_link_with(
    name: &str,
    embedded: bool,
    frontend: Option<&str>,
    fresh: bool,
) -> Result<(Share, bool), String> {
    share_link_on(name, embedded, frontend, None, fresh)
}

/// `W`'s share for `name`, going out on `address` — the agent's own hostname
/// on the account's domain ([`crate::tunnel::Account::share_host_for`]) — when
/// the account tunnel is held, and as [`share_link`] otherwise. `fresh` as
/// for [`share_link_with`]; a renamed agent needs no `fresh`, since the
/// address is part of what a held share is kept under.
pub fn share_link_at(
    name: &str,
    address: Option<&str>,
    fresh: bool,
) -> Result<(Share, bool), String> {
    share_link_on(name, false, None, address, fresh)
}

/// Whether a minted share is the one to hand out again: it leaves this
/// machine, or the page asking (`page`, its origin) is on this machine and
/// wanted no more. Any other loopback share stands in for a tunnel that would
/// not open, and the next ask should try that again.
fn worth_keeping(tunnelled: bool, page: Option<&str>) -> bool {
    tunnelled || page.is_some_and(is_loopback_url)
}

fn share_link_on(
    name: &str,
    embedded: bool,
    frontend: Option<&str>,
    address: Option<&str>,
    fresh: bool,
) -> Result<(Share, bool), String> {
    /// A share, whether its endpoint is reachable off this machine, when it
    /// was minted, and the account tunnel's generation then — a share on the
    /// `-share` hostname dies with the serve that held the tunnel, and one
    /// minted on a quick tunnel before it came up is better re-minted on it.
    type Reachable = (Share, bool, std::time::Instant, u64);
    /// Session, flavour, the frontend it opens in — a link minted for one
    /// origin's copy of the app does not open on another's — and the address
    /// it goes out on, so a renamed agent gets a share on its new name.
    type Key = (String, bool, Option<String>, Option<String>);
    static CACHE: std::sync::Mutex<Option<HashMap<Key, Reachable>>> = std::sync::Mutex::new(None);
    let key = (
        name.to_string(),
        embedded,
        frontend.map(str::to_string),
        address.map(str::to_string),
    );
    drop_dead_road();
    if !fresh
        && let Ok(cache) = CACHE.lock()
        && let Some((share, tunnelled, at, generation)) = cache.as_ref().and_then(|c| c.get(&key))
        && at.elapsed() < SHARE_REUSE
        && *generation == crate::tunnel::share_generation()
    {
        return Ok((share.clone(), *tunnelled));
    }
    let generation = crate::tunnel::share_generation();
    // `road` is the frontend the road out serves, if it serves one. A
    // framed share keeps the page's own copy when it has one — that is the
    // page doing the framing — and a `W` link opens where its socket is.
    let mint = |public: Option<&str>, road: Option<&str>| match embedded {
        true => web_share_embedded(name, frontend.or(road), public),
        false => web_share(name, road, public),
    };
    // Every share goes out through a Cloudflare tunnel of cctop's — the
    // account's `-share` hostname or a quick one — or stays on loopback. rmux encrypts terminal traffic end to end between
    // the browser and the daemon — ChaCha20-Poly1305 under keys from an
    // X25519 + ML-KEM handshake, the link's token mixed in — so whoever carries
    // the socket carries ciphertext, and the choice of carrier is about
    // whether it works, not about who can read it.
    //
    // It used to be localhost.run, raised by rmux per share, because a
    // WebSocket through cctop's quick tunnel came back 404. That was the
    // tunnel client dropping the upgrade (see `build_request_head` in
    // `cctop-tunnel`'s proxy), not Cloudflare, and with it fixed the
    // second way out of the machine was only a second thing to drop: its ssh
    // sessions were behind most of the refused frames and slow enough to time
    // the mint out.
    //
    // A share that opens in cctop's own page rides the road that page came
    // by — loopback, the LAN, `--tunnel`'s trycloudflare host — as a loopback
    // share with its endpoint rewritten to cctop's relay at the page's origin
    // (see [`relay_link`]); a page on this machine connects to loopback
    // direct. Anything else — `W` in the dashboard, a page whose origin could
    // not be read — gets the tunnel to rmux's listener in [`public_origin`].
    //
    // Loopback is the fallback, not a failure: a machine with no way out still
    // has a terminal worth opening from a browser on it, and the `bool` says
    // which came back so nobody is handed a link that silently only works from
    // one desk.
    let made = match frontend.filter(|_| embedded) {
        Some(origin) => {
            let share = mint(None, None)?;
            match is_loopback_url(origin) {
                true => (share, false),
                false => match share
                    .operator
                    .as_deref()
                    .and_then(|url| relay_link(url, origin))
                {
                    Some(relayed) => (
                        Share {
                            operator: Some(relayed),
                            ..share
                        },
                        true,
                    ),
                    // An endpoint not shaped as expected: straight to rmux's
                    // listener instead of through the page's relay.
                    None => tunnelled(name, mint, address)?,
                },
            }
        }
        None => tunnelled(name, mint, address)?,
    };
    if worth_keeping(made.1, frontend.filter(|_| embedded))
        && let Ok(mut cache) = CACHE.lock()
    {
        cache.get_or_insert_with(HashMap::new).insert(
            key,
            (
                made.0.clone(),
                made.1,
                std::time::Instant::now(),
                generation,
            ),
        );
    }
    Ok(made)
}

/// A share through [`public_origin`]'s tunnel, or on loopback where there is
/// no tunnel to be had — and which of the two, as the `bool`.
///
/// The tunnel's error is kept for when loopback fails too, since then it is
/// the more likely of the two to say what is wrong.
fn tunnelled(
    name: &str,
    mint: impl Fn(Option<&str>, Option<&str>) -> Result<Share, String>,
    address: Option<&str>,
) -> Result<(Share, bool), String> {
    match public_origin(name, address) {
        Ok(road) => {
            let share = mint(Some(&road.origin), road.frontend.as_deref())?;
            Ok((
                Share {
                    host: Some(road.origin.trim_start_matches("https://").to_string()),
                    own_domain: road.frontend.is_some(),
                    ..share
                },
                true,
            ))
        }
        Err(why) => Ok((mint(None, None).map_err(|_| why)?, false)),
    }
}

/// The loopback ports cctop has relayed a share's socket to. The relay route
/// forwards only to these: a relay that would forward to any local port is a
/// way into every service on this machine that trusts localhost.
static RELAYED: std::sync::Mutex<Option<std::collections::HashSet<u16>>> =
    std::sync::Mutex::new(None);

/// Whether the relay may forward to `port` — one a share of cctop's named.
pub fn relayable(port: u16) -> bool {
    RELAYED
        .lock()
        .ok()
        .and_then(|set| set.as_ref().map(|s| s.contains(&port)))
        .unwrap_or(false)
}

/// A share link whose socket goes through cctop's relay instead of straight
/// to the daemon's loopback endpoint, for a page that is not on this machine.
///
/// The link's fragment carries `e=ws://127.0.0.1:<port>/<path>`, which a
/// browser elsewhere cannot reach. It becomes `e=wss://<page host>/rmux-ws/
/// <port>/<path>` — `ws` for a page served over plain http — and the port is
/// recorded so the relay will forward to it. `None` for an endpoint that is
/// not a loopback one, which is then left for the caller to deal with.
fn relay_link(url: &str, origin: &str) -> Option<String> {
    let (base, fragment) = url.split_once('#')?;
    let (scheme, host) = match origin.split_once("://")? {
        ("https", rest) => ("wss", rest.split('/').next()?),
        ("http", rest) => ("ws", rest.split('/').next()?),
        _ => return None,
    };
    let mut port_seen = None;
    let params: Vec<String> = fragment
        .split('&')
        .map(|param| match param.strip_prefix("e=") {
            Some(endpoint) => {
                let rest = endpoint
                    .strip_prefix("ws://127.0.0.1:")
                    .or_else(|| endpoint.strip_prefix("ws://localhost:"));
                match rest.and_then(|r| r.split_once('/')) {
                    Some((port, path)) if port.parse::<u16>().is_ok() => {
                        port_seen = port.parse::<u16>().ok();
                        format!("e={scheme}://{host}/rmux-ws/{port}/{path}")
                    }
                    _ => param.to_string(),
                }
            }
            None => param.to_string(),
        })
        .collect();
    let port = port_seen?;
    if let Ok(mut set) = RELAYED.lock() {
        set.get_or_insert_with(Default::default).insert(port);
    }
    Some(format!("{base}#{}", params.join("&")))
}

/// Whether `url` is served from this machine's loopback — `127.0.0.1`,
/// `localhost`, `::1` — where a browser opening it is on this machine too.
fn is_loopback_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = rest.split('/').next().unwrap_or_default();
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    host == "localhost" || host == "::1" || host.starts_with("127.")
}

/// The same share, minted to live inside cctop's own page.
///
/// Four differences, all of them because the frame is not a browser tab:
///
/// - **No navigation bar and no disclaimer toast.** rmux draws both for a link
///   somebody was sent cold. Here the surrounding page is cctop's, the reader
///   arrived through it, and a second chrome inside the frame is chrome twice.
/// - **Operator only.** A spectator link nobody will ever use is a credential
///   minted for nothing.
/// - **No pairing code.** The PIN exists to protect a link that travelled on
///   its own — over chat, over mail — from being opened by whoever ended up
///   holding it. This one never travels: it is minted per request, behind the
///   page's token, and delivered into a frame's `src`. Anyone who can reach
///   that fetch can already mint another, so a PIN in the way of the reader
///   would be friction guarding a door that is already open behind it.
/// - **A dark palette**, which is the page's.
///
/// The road out is the one thing it does not change: `public` means what it
/// does for [`web_share`].
///
/// The consequence, stated once because it is the whole of the security model:
/// **whoever holds the page link can type into this agent's terminal**, not
/// merely prompt it. That is a shell, and it is why this is behind the same
/// `--no-actions` switch as everything else that acts.
///
/// `frontend` is where the app the link opens in is served, when that is not
/// `share.rmux.io` — cctop's own copy, at the origin the page asking was
/// reached on (see [`cctop_serve`]'s `term` module). rmux mints the link for
/// that frontend and names the daemon's endpoint in it, and the daemon accepts
/// the app from there; a link minted for `share.rmux.io` and opened elsewhere
/// is refused.
fn web_share_embedded(
    name: &str,
    frontend: Option<&str>,
    public: Option<&str>,
) -> Result<Share, String> {
    share_with(name, true, frontend, public)
}

fn share_with(
    name: &str,
    embedded: bool,
    frontend: Option<&str>,
    public: Option<&str>,
) -> Result<Share, String> {
    let (socket, name) = crate::mux::route(name)?;
    let frontend = frontend.map(str::to_string);
    let public = public.map(str::to_string);
    on_daemon(socket, move |rmux| async move {
        let session = rmux
            .session(rmux_sdk::SessionName::new(name.clone())?)
            .await?;
        let mut builder = session.share();
        if let Some(public) = public {
            builder = builder.tunnel_url(public);
        }
        if let Some(frontend) = &frontend {
            builder = builder.frontend_url(frontend.clone());
        }
        // Stated, not left to the daemon: the reuse window is measured against it.
        builder = builder.ttl(SHARE_TTL);
        if embedded {
            builder = builder
                // Several browsers on one agent at once — the workspace tile,
                // its session page, a popped-out window. With one operator
                // allowed, whichever connected second was refused.
                .max_operators(8)
                .operator_only()
                .no_navbar()
                .no_disclaimer()
                .no_pin()
                .dark_theme();
        }
        let handle = builder.await?;
        if embedded {
            retire_superseded(&rmux, &name, frontend.as_deref(), handle.id()).await;
        }
        Ok(Share {
            operator: handle.operator_url().map(str::to_string),
            pin: handle.operator_pairing_code().map(str::to_string),
            host: None,
            own_domain: false,
        })
    })
    .and_then(|share| match share.operator {
        // `--spectator-only` is a share this cannot return: there is no
        // operator link in it, and the read-only one is not a substitute.
        None => Err("the share came back without an operator link".to_string()),
        Some(_) => Ok(share),
    })
}

/// Stops the embedded share this one replaces, if nobody is on it.
///
/// A page in use is handed a new share every [`SHARE_REUSE`], and each lives
/// [`SHARE_TTL`] unless stopped: a day of a workspace open would leave dozens
/// of live ways into the terminal. The one replaced is stopped only when it has
/// no one connected — a tab still attached to it keeps it, which is the reason
/// the TTL is days — and only for embedded shares, which cctop's own page holds
/// and asks again for when one will not connect. A `W` link may sit unopened in
/// a chat somewhere, so it is left to expire.
///
/// ponytail: remembered by this process alone, so shares minted before a
/// restart, or replaced while still in use, are left to [`SHARE_TTL`].
async fn retire_superseded(
    rmux: &rmux_sdk::Rmux,
    name: &str,
    frontend: Option<&str>,
    minted: &str,
) {
    type Last = HashMap<(String, Option<String>), String>;
    static LAST: std::sync::Mutex<Option<Last>> = std::sync::Mutex::new(None);
    let key = (name.to_string(), frontend.map(str::to_string));
    let previous = match LAST.lock() {
        Ok(mut last) => last
            .get_or_insert_with(HashMap::new)
            .insert(key, minted.to_string()),
        Err(_) => return,
    };
    let Some(previous) = previous.filter(|id| id != minted) else {
        return;
    };
    // Failures are ignored: the new share is what was asked for, and an old
    // one left standing still expires.
    if let Ok(old) = rmux.web_share_by_id(&previous).await
        && let Ok(now) = old.summary().await
        && now.active_operators == 0
        && now.active_spectators == 0
    {
        let _ = old.stop().await;
    }
}

/// A rmux session name for a session being resumed.
///
/// Derived from the session's identity rather than allocated, which is what
/// makes resuming idempotent: pressing `R` twice finds the same rmux session and
/// reattaches to it, instead of starting a second agent on one transcript.
///
/// The whole id goes in, never a prefix of it. Names built from a prefix were
/// not unique: a Codex id is `rollout-<timestamp>-<uuid>`, so the first 24
/// characters end mid-timestamp at the minute — two Codex sessions started in
/// the same minute mapped to one rmux name, and resuming the second reattached
/// to the first while cctop reported it had opened the one asked for. Nothing
/// here can know where a provider keeps the distinguishing part of its id, so
/// the only safe answer is to keep all of it. rmux imposes no length limit worth
/// respecting — a 76-character name works — and the launcher already shortens
/// what it shows.
pub fn name_for_session(provider: &str, session_id: &str) -> String {
    // rmux reads `.` and `:` as address syntax, so neither can survive in a name.
    let id: String = session_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    sanitize(&format!("{PREFIX}-{provider}-{id}"))
}

/// A free rmux session name for a freshly launched agent.
///
/// Unlike a resume there is nothing to be idempotent about — two `claude` tabs
/// are two agents — so this counts up until it finds a name nobody is using.
pub fn free_name(label: &str) -> String {
    let base = sanitize(&format!("{PREFIX}-{label}"));
    if !exists(&base) {
        return base;
    }
    // Bounded: past a hundred live rmux sessions of one name, reusing the last
    // is a better failure than looping. `new-session -A` then attaches to it,
    // which is odd but harmless — and nobody has a hundred of these.
    (2..100)
        .map(|n| format!("{base}-{n}"))
        .find(|name| !exists(name))
        .unwrap_or(base)
}

/// Reduce a label to what rmux accepts in a session name.
fn sanitize(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| match c {
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            _ => '-',
        })
        .collect();
    // Collapse the runs the mapping above creates, so `claude --resume` does not
    // become `claude---resume`.
    let mut out = String::with_capacity(cleaned.len());
    for c in cleaned.chars() {
        if c == '-' && out.ends_with('-') {
            continue;
        }
        out.push(c);
    }
    out.trim_matches('-').to_string()
}

/// Whether a rmux session by this name is alive.
pub fn exists(name: &str) -> bool {
    crate::mux::has_session(name)
}

/// End a session, taking the agent inside it with it.
///
/// By exact name: the protocol's session target is a name, not a prefix, so
/// killing `cctop-claude` never takes `cctop-claude-2` with it.
///
/// A session that is already gone counts as ended, not as a failure: that is
/// what was asked for, and a restart or a close of an agent that exited on its
/// own should simply carry on. Only an error with the session still standing
/// is one.
pub fn kill(name: &str) -> Result<(), String> {
    let killed = gone_counts_as_ended(crate::mux::kill_session(name), || exists(name));
    crate::elog::event(
        "rmux",
        "kill",
        serde_json::json!({ "session": name, "ok": killed.is_ok() }),
    );
    killed
}

/// [`kill`]'s verdict: a failed kill is still an end if the session is not
/// there afterwards. Asked only on failure, so a kill that worked costs nothing
/// more.
fn gone_counts_as_ended(
    killed: Result<(), String>,
    still_there: impl FnOnce() -> bool,
) -> Result<(), String> {
    match killed {
        Err(_) if !still_there() => Ok(()),
        other => other,
    }
}

/// Set one of the `@cctop_*` options on a session. Best effort, like
/// everything it records: a record that failed to save is a tab that falls
/// back to what it would have shown without it.
fn record(name: &str, option: &str, value: &str) {
    let _ = crate::mux::set_session_option(name, option, value);
}

/// What the agent is started with beyond its argv, as `VAR=value` pairs.
pub fn launch_env(argv: &[String]) -> Vec<String> {
    // OpenCode reads its instructions from files, so the nudge is one, kept
    // beside the notes; asked for only when it is handed the tool it names.
    let nudge = plan_nudge().then(opencode_nudge_file).flatten();
    let mcp = mcp_launch()
        .then(crate::mux::installed_exe)
        .flatten()
        .and_then(|exe| crate::opencode::mcp_env(argv, &exe.to_string_lossy(), nudge.as_deref()));
    crate::opencode::launch_env(argv)
        .into_iter()
        .chain(mcp)
        .map(|(var, value)| format!("{var}={value}"))
        .collect()
}

/// What an agent cctop starts is given on its command line, beyond what it
/// was asked to run: Claude's fullscreen interface, and cctop's own MCP
/// server for the harnesses that take one there.
pub fn launch_argv(argv: &[String]) -> Vec<String> {
    // The installed path, never `/proc/self/exe`: the agent runs the server,
    // and in the agent that path is the agent. After `--update` it is the new
    // cctop at the old path; with nothing there, the server is left out.
    let mcp = mcp_launch()
        .then(crate::mux::installed_exe)
        .flatten()
        .map(|exe| exe.to_string_lossy().into_owned());
    launch_argv_with(argv, mcp.as_deref(), plan_nudge())
}

/// Whether agents are handed cctop's MCP server — see
/// [`Settings::mcp_launch`](crate::settings::Settings::mcp_launch).
fn mcp_launch() -> bool {
    !crate::under_test() && crate::settings::Settings::load().mcp_launch != Some(false)
}

/// Whether agents are asked to keep a plan — see
/// [`Settings::plan_nudge`](crate::settings::Settings::plan_nudge).
fn plan_nudge() -> bool {
    !crate::under_test() && crate::settings::Settings::load().plan_nudge != Some(false)
}

/// The line Claude Code is given, to keep its task list for the sidebar.
pub const NUDGE_CLAUDE: &str = "This session runs in cctop, which shows your task list \
    beside you. For work with more than one step, keep it in your task tool and update each \
    task's status as you go.";

/// The line Codex is given, to keep its plan for the sidebar.
pub const NUDGE_CODEX: &str = "This session runs in cctop, which shows your plan beside \
    you. For work with more than one step, keep it with update_plan and update each step's \
    status as you go.";

/// The line a harness without a to-do tool is given: cctop's `set_plan`.
pub const NUDGE_MCP: &str = "This session runs in cctop, which shows your plan beside you. \
    For work with more than one step, publish it with cctop's set_plan tool and send it again \
    whenever a step's status changes.";

/// The file holding [`NUDGE_MCP`] for OpenCode, written when it is missing or
/// stale; `None` when it cannot be.
fn opencode_nudge_file() -> Option<String> {
    let path = crate::config::data_base()
        .join("cctop")
        .join("plan-nudge.md");
    let current = std::fs::read_to_string(&path).ok();
    if current.as_deref() != Some(NUDGE_MCP) {
        crate::util::write_atomic(&path, NUDGE_MCP.as_bytes(), false).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

/// [`launch_argv`], with the binary that serves MCP handed in, or `None`
/// when it is not to be offered.
///
/// Claude is asked for its fullscreen interface. A tab is a screen of its
/// own, and the fullscreen renderer is the one that owns a screen: it scrolls
/// its transcript inside the pane, takes the mouse, and redraws in place,
/// where the default one prints into scrollback that a pane does not keep
/// and repaints the tail on every resize. `--settings` holds it for that
/// session alone, above the user's own file and below managed policy, so an
/// organisation that pins the interface still wins. An argv that already
/// passes `--settings` is the person's own choice and left alone, since a
/// second one would be a guess at how the two merge.
///
/// cctop's MCP server goes in for the session only, beside whatever servers
/// the person has configured: Claude's `--mcp-config` adds to them rather than
/// replacing them, and Codex's `-c` overrides one key of its config. Claude's
/// flag takes any number of values, so it goes last, where there is nothing
/// after it to swallow; a prompt written after it would have been read as a
/// second config. Codex's `-c` is a global option and goes before any
/// subcommand.
///
/// With `nudge`, the agent is also asked to keep a plan the sidebar can show:
/// Claude in its own system prompt, appended to rather than replaced, and
/// Codex in its developer instructions — each to use its own to-do tool. An
/// argv that already sets either is the person's own and left alone.
/// ponytail: Devin, Pi and Vibe are not asked; none takes instructions for one
/// session on its command line or in its environment.
pub fn launch_argv_with(argv: &[String], mcp: Option<&str>, nudge: bool) -> Vec<String> {
    let harness = argv.len() - crate::config::without_launch_prefix(argv).len();
    let Some(argv0) = argv.get(harness) else {
        return argv.to_vec();
    };
    let mut out = argv.to_vec();
    if crate::proc::is_claude_argv0(argv0) {
        let settled = argv
            .iter()
            .any(|a| a == "--settings" || a.starts_with("--settings="));
        if !settled {
            out.splice(
                harness + 1..harness + 1,
                [
                    "--settings".to_string(),
                    r#"{"tui":"fullscreen"}"#.to_string(),
                ],
            );
        }
        let prompted = argv
            .iter()
            .any(|a| a.starts_with("--system-prompt") || a.starts_with("--append-system-prompt"));
        if nudge && !prompted {
            out.splice(
                harness + 1..harness + 1,
                [
                    "--append-system-prompt".to_string(),
                    NUDGE_CLAUDE.to_string(),
                ],
            );
        }
        if let Some(exe) = mcp {
            let config = serde_json::json!({
                "mcpServers": { "cctop": { "command": exe, "args": ["--mcp"] } }
            });
            out.extend(["--mcp-config".to_string(), config.to_string()]);
        }
    } else if crate::proc::command_stem(argv0) == "codex" {
        // TOML values: a JSON string is a valid TOML basic string.
        if let Some(exe) = mcp {
            let command = serde_json::Value::from(exe).to_string();
            out.splice(
                harness + 1..harness + 1,
                [
                    "-c".to_string(),
                    format!("mcp_servers.cctop.command={command}"),
                    "-c".to_string(),
                    r#"mcp_servers.cctop.args=["--mcp"]"#.to_string(),
                ],
            );
        }
        let instructed = argv.iter().any(|a| a.starts_with("developer_instructions"));
        if nudge && !instructed {
            let text = serde_json::Value::from(NUDGE_CODEX).to_string();
            out.splice(
                harness + 1..harness + 1,
                ["-c".to_string(), format!("developer_instructions={text}")],
            );
        }
    } else if mcp.is_some() {
        // OpenCode takes the server in its environment: see [`launch_env`].
        out = crate::opencode::own_server(argv);
    }
    out
}

/// Record on the session itself what this tab is called.
///
/// The session is the only thing every cctop can see, so it is the only place a
/// tab's name can live if the tabs are to look the same in all of them. Without
/// it a cctop that did not start the agent has nothing to go on but the session
/// name — `cctop-claude-32cca860` for a launch, a sanitised uuid for a resume —
/// and the same agent would be called two different things on two screens.
///
/// Best effort, like every other option set here: a tab named after its session
/// is worse than one named properly, and better than a launch that failed.
pub fn set_label(name: &str, label: &str) {
    record(name, "@cctop_label", label);
}

/// Record which account the agent in `name` was started under.
///
/// The same trick as [`set_label`], for the same reason: the profile reached the
/// agent as an environment variable, and nothing outside the process can read
/// one back. Without it written down here, the answer lives only in the `Pane`
/// that chose it — and a pane is traded for a `Shared` on every tab switch, so
/// the account a border reports would fall back to whichever one cctop itself
/// would have used. The default profile writes nothing: unset is what it means.
pub fn set_profile(name: &str, profile: &str) {
    record(name, "@cctop_profile", profile);
}

/// Record that the tab in `name` is a transport to another machine, and which.
///
/// The same trick as [`set_label`]: the label names the machine, but a rename
/// can take that away, and nothing in it ever said how the tab gets there.
/// Written once, when the tab is opened; a local tab writes nothing, and unset
/// is what local means.
pub fn set_transport(name: &str, transport: crate::reach::Transport) {
    record(name, "@cctop_transport", transport.as_str());
}

/// What the agent in a session last reported about itself, recorded on the
/// session by whichever cctop heard it say so.
///
/// The point of writing it down at all is that the hooks are delivered live,
/// over a socket, to whoever happens to be listening — so a cctop that was not
/// running when the event fired never learns it, and a cctop that restarts
/// forgets everything it knew. The session outlives both, so it is the one
/// place the answer can wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// What was reported.
    pub signal: crate::hook::Signal,
    /// When, in unix seconds. Wall clock rather than an `Instant`, because the
    /// process that wrote it is not the one that reads it.
    pub at: u64,
}

impl State {
    /// Whether this can still be true. The same rule a live report is held to —
    /// see [`Signal::is_current_after`](crate::hook::Signal::is_current_after) —
    /// measured against the clock the two processes share.
    pub fn is_current(&self, now: u64) -> bool {
        let elapsed = std::time::Duration::from_secs(now.saturating_sub(self.at));
        self.signal.is_current_after(elapsed)
    }

    /// How the option is spelled: the signal's own word, then when it was
    /// written. Both halves matter — a state with no time on it cannot be aged
    /// out, and a stale `working` believed forever is what the age exists to
    /// prevent.
    fn encode(signal: crate::hook::Signal, at: u64) -> String {
        format!("{}@{at}", signal.label())
    }

    fn decode(text: &str) -> Option<State> {
        let (word, at) = text.rsplit_once('@')?;
        Some(State {
            signal: crate::hook::Signal::from_label(word)?,
            at: at.parse().ok()?,
        })
    }
}

/// Record on the session what its agent last reported about itself.
///
/// The fourth thing written onto the session rather than kept in this process,
/// and the one with the shortest shelf life — but written for the reason the
/// label, the profile and the order are: every cctop draws the same tab, and a
/// fact only one of them heard is a tab that means two different things on two
/// screens.
///
/// It is deliberately cctop that writes this and not `cctop hook`. The hook
/// runs inside the agent's own process tree, many times a minute, under a
/// deadline it must never miss — see the module docs in
/// [`hook`](crate::hook) — and setting an option is a round trip to the
/// daemon. Doing it here costs the same information one exchange per *change
/// of state*, on cctop's time rather than the agent's.
///
/// Best effort, like its neighbours: a state that failed to save is a tab that
/// falls back to guessing at its screen, which is where it was before.
pub fn set_state(name: &str, signal: crate::hook::Signal) {
    record(
        name,
        "@cctop_state",
        &State::encode(signal, crate::util::now_secs()),
    );
}

/// Record where this session's tab sits in the bar.
///
/// The third thing written onto the session rather than kept in this process,
/// and for the reason the other two are: every cctop on the machine draws the
/// same bar, and an arrangement one of them invented would otherwise last only
/// as long as it did. A tab dragged to the front stayed there until the next
/// F10 and then went back to being sorted by age, which is the arrangement
/// nobody chose.
///
/// Best effort, like its neighbours: an order that failed to save is a bar in
/// the old arrangement, not a broken one.
pub fn set_order(name: &str, order: usize) {
    record(name, "@cctop_order", &order.to_string());
}

/// Record the tab's colour on the session, by name — "amber", not an index, so
/// the word means the same thing to a cctop on a different palette.
///
/// The same trick as [`set_label`], for the same reason: the colour is a
/// property of the tab everywhere it is shown, and the session is the only
/// place every cctop can read it back from. An empty `color` clears it — the
/// option reads back as unset either way, so there is nothing to take off.
///
/// Best effort, like its neighbours: a colour that failed to save is a tab in
/// the default ink, not a broken one.
pub fn set_color(name: &str, color: &str) {
    record(name, "@cctop_color", color);
}

/// Record on the session that it is a pane of a tab led by another session.
///
/// The last of the `@cctop_*` options, and the one that makes a split outlive
/// the cctop that made it. Everything else here describes a tab; this one says
/// which sessions belong to the same tab, which is what there was no way to
/// record before.
///
/// Written onto every pane of the split, the leading one included, so the name
/// the others point at does not depend on a pane still existing. An empty `tab`
/// takes the option off, which is how a pane pulled out of a split stops being
/// part of it.
///
/// Best effort, like its neighbours.
pub fn set_tab(name: &str, tab: &str) {
    record(name, "@cctop_tab", tab);
}

/// Record that the agent in `name` was started by the agent in `parent`, by
/// that agent's session name — through `spawn_agent`, see [`crate::drive`].
///
/// On the session for the reason the label is: every cctop reads the same
/// link, and it outlives the cctop that made the spawn. The parent's own
/// session is not touched, so a parent that ends leaves its children as tabs
/// of their own, with a link that simply points nowhere.
pub fn set_parent(name: &str, parent: &str) {
    record(name, "@cctop_parent", parent);
}

/// Whether `name` is a session name cctop gives: what a parent link may
/// point at, and nothing else.
pub fn is_cctop_name(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .is_some_and(|rest| rest.starts_with('-') && rest.len() > 1)
}

/// Record this session's place among its tab's panes.
///
/// Written per pane rather than once per tab, because the tab is not a thing
/// that can be written to — it is the leading session, and writing its position
/// there would record the *tab's* position rather than this pane's.
pub fn set_pane(name: &str, pane: usize) {
    record(name, "@cctop_pane", &pane.to_string());
}

/// Record how the tab lays its panes out, on every one of them.
///
/// On every pane because the option has to be readable from whichever session
/// happens to be listed; it is one fact with as many copies as the tab has
/// panes, and they cannot disagree because one call writes them all.
pub fn set_axis(names: &[&str], axis: Axis) {
    let word = axis.as_str();
    for name in names {
        record(name, "@cctop_axis", word);
    }
}

/// Every cctop-owned session, in the order their tabs were last left in.
///
/// [`running`] answers "which is newest", which is what the launcher wants.
/// The tab bar wants "which is first", and those are different questions the
/// moment anybody drags a tab.
pub fn running_in_tab_order() -> Vec<Running> {
    in_tab_order(running())
}

/// The ordering itself, given the sessions — the half worth testing.
///
/// Sessions nobody has arranged keep the order they had, which is oldest
/// first: a bar that renumbered itself when an unarranged agent appeared would
/// move tabs under someone typing into one. A stable sort is what leaves them
/// alone.
pub fn in_tab_order_of(newest_first: Vec<Running>) -> Vec<Running> {
    in_tab_order(newest_first)
}

fn in_tab_order(newest_first: Vec<Running>) -> Vec<Running> {
    let mut out: Vec<Running> = newest_first.into_iter().rev().collect();
    out.sort_by_key(|s| s.order.unwrap_or(u64::MAX));
    out
}

/// Let PageUp, PageDown, Home and End scroll one of cctop's sessions, as the
/// wheel does (`mouse on`, see `mux::defaults`). Returns whether the key was
/// spent on scrolling.
///
/// Only for an agent on the normal screen, which is Claude outside fullscreen:
/// rmux keeps no history for a pane on the alternate screen, and an agent that
/// draws there binds these keys to its own scrolling, so they go to it
/// untouched.
///
/// PageUp enters copy-mode with `-e`, so paging back down past the bottom
/// leaves it again on its own — and once in copy-mode, PageUp and PageDown are
/// its own keys, so forwarding them is what scrolls. Home enters it too, at
/// the top of the history. End is the composer's while nothing is scrolled
/// back, and only in copy-mode means the live screen.
pub fn scroll_key(name: &str, code: crossterm::event::KeyCode) -> bool {
    use crossterm::event::KeyCode;
    // Only three keys can scroll, and the question of whether the pane is
    // scrolled is asked of the daemon — a round trip. Asking it for every
    // keystroke put one on every key pressed in a pane, and the daemon's own
    // timeouts are five seconds to connect and fifteen to read, so a
    // keystroke on a wedged daemon froze the screen that long. A key that
    // cannot scroll is answered without asking.
    if !matches!(code, KeyCode::PageUp | KeyCode::Home | KeyCode::End) {
        return false;
    }
    // And the three that can are asked within a deadline, so a daemon that is
    // slow rather than wedged costs a quarter of a second and not fifteen.
    // The key goes to the agent when the answer does not come: scrolling the
    // agent's own history is what the key would have done anyway.
    crate::mux::routed_within(name, move |socket, name| scroll_key_now(socket, name, code))
        .unwrap_or(false)
}

/// [`scroll_key`], without the deadline: the answer asked for in full.
fn scroll_key_now(socket: &std::path::Path, name: &str, code: crossterm::event::KeyCode) -> bool {
    use crate::mux::Scroll;
    use crossterm::event::KeyCode;
    let Some(state) = crate::mux::display_at(socket, name, "#{alternate_on} #{pane_in_mode}")
    else {
        return false;
    };
    let scrolled = match state.trim() {
        "0 0" => false,
        "0 1" => true,
        _ => return false,
    };
    let how = match (code, scrolled) {
        (KeyCode::PageUp, false) => Scroll::PageUp,
        (KeyCode::Home, false) => {
            return crate::mux::scroll_at(socket, name, Scroll::Enter)
                && crate::mux::scroll_at(socket, name, Scroll::Command("history-top"));
        }
        (KeyCode::Home, true) => Scroll::Command("history-top"),
        (KeyCode::End, true) => Scroll::Command("cancel"),
        _ => return false,
    };
    crate::mux::scroll_at(socket, name, how)
}

/// One cctop-owned rmux session, and the agent living in it.
///
/// The pid is the point. Everything cctop knows about a live agent — what its
/// hooks reported, what its transcript says, whether it is asking a question —
/// is keyed by the agent's own process, and a rmux-backed pane hosts the rmux
/// *client* instead. Without the pid on this side of the wall, an agent handed
/// to rmux is an agent cctop can only look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    /// The rmux session name, which is also cctop's handle on it.
    pub name: String,
    /// The agent's own pid: the pane's child, not any client's.
    ///
    /// `None` only in the moment between the session existing and its command
    /// being spawned, which resolves itself by the next look.
    pub pid: Option<u32>,
    /// Where the agent is working, which is the only human-readable thing a
    /// session name does not already carry.
    pub cwd: Option<PathBuf>,
    /// Whether a client is already looking at this session.
    ///
    /// Not necessarily one of ours — a `rmux attach` in another terminal counts,
    /// and reattaching to it from here would leave the two clients arguing over
    /// one window's size.
    pub attached: bool,
    /// When the session's window last produced output, in unix seconds.
    ///
    /// This is what lets a tab nobody is watching still say its agent has gone
    /// quiet — the same reading a pane takes off its own screen, from the one
    /// place that has it when there is no pane.
    ///
    /// `window_activity` and not `session_activity`, which is not what its name
    /// suggests: rmux advances the session's clock on *client* activity, so a
    /// detached session's stands still however much its agent prints. Reading
    /// that one drew every unwatched agent as idle a few seconds after the last
    /// keystroke — and, with a tool call in flight, blinked its tab as if it
    /// were holding a permission prompt. The window's clock follows the output.
    pub activity: Option<u64>,
    /// What the cctop that started this agent called its tab, when it said.
    ///
    /// Written onto the session by [`set_label`] so that every other cctop names
    /// the tab the same thing. Nothing else can supply it: a resumed session is
    /// labelled after the conversation it is going back to, which the rmux name
    /// — a sanitised provider and uuid — cannot be read back out of.
    pub label: Option<String>,
    /// The account this agent was started under, when it was not the default
    /// one. Written onto the session by [`set_profile`], which says why.
    pub profile: Option<String>,
    /// What this agent last reported about itself, when a cctop has heard it
    /// and written it down. See [`set_state`], and [`State`] for why the
    /// session is where it lives.
    ///
    /// This is the one field here that a cctop could also have worked out for
    /// itself — but only if it was running at the time. Read back, it is what
    /// lets a cctop opened just now draw a tab that has been holding a
    /// permission prompt since before it started.
    pub state: Option<State>,
    /// Where this session's tab was last dragged to, if anywhere.
    ///
    /// Written onto the session by [`set_order`] for the same reason the label
    /// is: the session outlives every cctop, so it is the only place an
    /// arrangement of tabs can live. Without it the bar was rebuilt from
    /// creation times on every start, and a tab dragged to the front was back
    /// where it began the next time cctop opened.
    pub order: Option<u64>,
    /// The colour the tab was painted, as [`set_color`] wrote it — a name like
    /// "amber", left for [`ui::theme::Hue`](cctop_ui::theme::Hue) to decode.
    /// Opaque here for the reason `label` and `profile` are strings: this
    /// module is the transport, not the palette.
    pub color: Option<String>,
    /// Which tab this session is a pane of, by that tab's leading session name.
    ///
    /// Written by [`set_tab`] and read back to rebuild a split. This is the
    /// whole of tab *identity*: before it there was none, and a tab was exactly
    /// "whatever session is attached here" — so a split could not be put down
    /// and picked up, and two sessions that belonged together came back as two
    /// tabs that had never met.
    ///
    /// Absent means this session is a tab on its own, which is what every
    /// session started before this option existed still is. Written onto the
    /// leading pane as well as the others, so that closing or killing the pane
    /// the name came from does not orphan the rest.
    pub tab: Option<String>,
    /// This session's position among its tab's panes, counting from zero.
    ///
    /// Not the order the sessions were created in: the second pane of a split
    /// can be years younger than the first, and a split is not its panes' birth
    /// order. Read by [`set_pane`]'s writer, and meaningless without `tab`.
    pub pane: Option<u64>,
    /// Whether the tab lays its panes out left to right or top to bottom, as
    /// [`Axis`] writes it. Read back with the tab, since it is a property of the
    /// tab and every pane records the same answer.
    pub axis: Option<String>,
    /// How the tab reaches another machine, when it is a transport to one —
    /// written by [`set_transport`], and drawn as a mark before its label.
    pub transport: Option<crate::reach::Transport>,
    /// The session of the agent that started this one through `spawn_agent`,
    /// as [`set_parent`] wrote it — or, for an agent a cctop from before the
    /// option started, as its own `CCTOP_SPAWNED_BY` says; see
    /// [`spawned_by`].
    pub parent: Option<String>,
    /// The size rmux has fitted the session's window to, columns by rows.
    ///
    /// The window is fitted to one attached client at a time, so a client that
    /// is larger — this cctop's pane, while a browser holds the window — gets
    /// the window in its top-left corner and nothing rmux redraws around it.
    /// The pane blanks what lies outside, and knows from this when its own
    /// client needs to take the window back.
    pub window: Option<(u16, u16)>,
}

impl Running {
    /// A session cctop has written nothing about yet.
    ///
    /// A real state, not a fixture: between rmux creating a session and cctop
    /// labelling it, every option reads back unset. Which is what a session
    /// started by a cctop older than any one of these options is forever, so
    /// this is the shape an unarranged tab has in the wild and not only in a
    /// test — but nothing in the binary builds one, since the list comes from
    /// rmux rather than being constructed here.
    #[cfg(any(test, feature = "test-support"))]
    pub fn unrecorded(name: &str) -> Running {
        Running {
            name: name.to_string(),
            pid: None,
            cwd: None,
            attached: false,
            activity: None,
            label: None,
            profile: None,
            order: None,
            state: None,
            color: None,
            tab: None,
            pane: None,
            axis: None,
            transport: None,
            parent: None,
            window: None,
        }
    }

    /// How the tab this session belongs to lays its panes out.
    ///
    /// Read off the session rather than passed in, because every pane of a
    /// split records the same answer and so any one of them can answer for the
    /// tab — which is what lets a tab be rebuilt from whichever of its sessions
    /// the listing happened to name first. Side by side when nothing says, which
    /// is what a session nobody ever split is, and not a guess.
    pub fn axis(&self) -> Axis {
        self.axis
            .as_deref()
            .and_then(Axis::parse)
            .unwrap_or(Axis::Side)
    }
}

/// Group sessions into the tabs they belong to, keeping the bar's order.
///
/// One session is one tab until [`set_tab`] says otherwise, so this is a
/// partition that mostly has one part. A session is its own tab when it records
/// no tab, and also when the tab it names is not itself present — a pane whose
/// leader has been closed is a tab again rather than a member of nothing.
///
/// Panes are ordered by [`Running::pane`], not by the order they were listed:
/// `running` answers newest first, which is the launcher's question, and a split
/// whose panes came back reversed would draw them the wrong way round.
///
/// Tabs keep the order [`in_tab_order`] gave the sessions, so a split's bar
/// position is its leading session's — which is the one it had.
///
/// Returns each tab's sessions, leading session first.
pub fn tabbed(sessions: Vec<Running>) -> Vec<Vec<Running>> {
    // First pass: which tab each session claims, and every tab anyone claims.
    // Two passes because a session naming a tab has to find the tab that session
    // *is* — the leader, which may be listed after it. `running` answers newest
    // first, so the second pane of a split routinely arrives before its first.
    let named: Vec<String> = sessions.iter().filter_map(|s| s.tab.clone()).collect();
    let mut tabs: Vec<(String, Vec<Running>)> = Vec::new();
    for session in sessions {
        // Belongs to a tab that is genuinely present. A session naming a tab
        // nobody else claims is its own tab, which is what a pane whose leader
        // has been closed becomes.
        let owner = match session.tab.clone() {
            Some(tab) if named.iter().filter(|t| **t == tab).count() > 1 => tab,
            _ => session.name.clone(),
        };
        match tabs.iter_mut().find(|(name, _)| *name == owner) {
            Some((_, panes)) => panes.push(session),
            None => tabs.push((owner, vec![session])),
        }
    }
    for (_, panes) in &mut tabs {
        // Numbered position, not the order listed: `running` answers newest
        // first, and a split whose panes came back reversed draws them the wrong
        // way round. A pane nobody numbered sorts first, which is the leading
        // one — so an unnumbered pair keeps its order and the default only ever
        // decides ties.
        panes.sort_by_key(|s| s.pane.unwrap_or(0));
    }
    tabs.into_iter().map(|(_, panes)| panes).collect()
}

/// Which way a tab lays out its panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Side,
    Stacked,
}

impl Axis {
    /// The word [`set_axis`] writes and [`Running::axis`] reads back.
    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Side => "side",
            Axis::Stacked => "stacked",
        }
    }

    /// A word this cctop does not know reads as no answer, never a guess.
    pub fn parse(word: &str) -> Option<Axis> {
        match word {
            "side" => Some(Axis::Side),
            "stacked" => Some(Axis::Stacked),
            _ => None,
        }
    }
}

/// Every cctop-owned rmux session currently alive, newest first.
///
/// What the UI needs to say "there are agents still running out there" after a
/// restart, and to offer them back — with enough about each to say which is
/// which, rather than a list of names.
///
/// Newest first because that is the order they are wanted in: the agent you
/// walked away from most recently is the one you are most likely coming back
/// for.
pub fn running() -> Vec<Running> {
    // One call for all of it. Every field below resolves in a pane's context —
    // rmux looks up the session a pane belongs to — so asking per session would
    // be a request each for the same answer.
    const FORMAT: &str = "#{session_name}\t#{pane_pid}\t#{pane_current_path}\t#{session_attached}\t#{session_created}\t#{window_activity}\t#{@cctop_label}\t#{@cctop_profile}\t#{@cctop_order}\t#{@cctop_state}\t#{@cctop_color}\t#{@cctop_tab}\t#{@cctop_pane}\t#{@cctop_axis}\t#{@cctop_transport}\t#{@cctop_parent}\t#{window_width}\t#{window_height}\t#{pane_dead}";
    // No daemon running: no sessions, not an error.
    let listing = crate::mux::list_all_panes(FORMAT).unwrap_or_default();

    let prefix = format!("{PREFIX}-");
    let mut found: Vec<(u64, Running)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for line in listing.lines() {
        let mut parts = line.split('\t');
        let Some(name) = parts
            .next()
            .map(str::trim)
            .filter(|n| n.starts_with(&prefix))
        else {
            continue;
        };
        // A session with splits or extra windows lists several panes. The agent
        // is the one cctop started, which is the first — later panes are the
        // user's own, opened inside the session after the fact.
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let pid = parts.next().and_then(|p| p.trim().parse::<u32>().ok());
        let cwd = parts
            .next()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let attached = parts.next().map(str::trim).is_some_and(|a| a != "0");
        let created = parts
            .next()
            .and_then(|c| c.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let activity = parts.next().and_then(|a| a.trim().parse::<u64>().ok());
        // Unset reads back as the empty string, not as a missing field.
        let mut option = || {
            parts
                .next()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        let label = option();
        let profile = option();
        let order = option().and_then(|v| v.parse::<u64>().ok());
        // A word this cctop does not know, or a value some other tool wrote,
        // reads as nothing reported rather than as a guess.
        let state = option().as_deref().and_then(State::decode);
        let color = option();
        // The tab a split is made of. A session without one is a tab of its own,
        // which is every session started before the option existed — so an older
        // database of tabs needs no migration, only this reading.
        let tab = option();
        let pane = option().and_then(|v| v.parse::<u64>().ok());
        let axis = option();
        let transport = option().as_deref().and_then(crate::reach::Transport::parse);
        // Written by the cctop that made the spawn; failing that, what the
        // agent's own environment says, which an older cctop's spawn still
        // carries.
        let parent = option().or_else(|| pid.and_then(crate::drive::spawned_by));
        let width = option().and_then(|v| v.parse::<u16>().ok());
        let height = option().and_then(|v| v.parse::<u16>().ok());
        let window = width.zip(height);
        // A session kept only to show how its agent died is not a running
        // agent: offered back, shared as a tab or waited on, it would be one
        // nobody could do anything with. See [`ended`].
        if option().as_deref() == Some("1") {
            continue;
        }
        found.push((
            created,
            Running {
                name: name.to_string(),
                pid,
                cwd,
                attached,
                activity,
                label,
                profile,
                order,
                state,
                color,
                tab,
                pane,
                axis,
                transport,
                parent,
                window,
            },
        ));
    }
    // Descending, so the agent left most recently is the one offered first.
    found.sort_by_key(|(created, _)| std::cmp::Reverse(*created));
    found.into_iter().map(|(_, s)| s).collect()
}

/// A cctop session whose agent has exited and whose pane rmux kept, frozen on
/// its last screen, because the exit was a failure. See
/// [`mux::REMAIN_ON_EXIT`](crate::mux::REMAIN_ON_EXIT).
///
/// Never among [`running`]: there is no agent in it to offer back, share as a
/// tab, or wait on. What it is for is the message — the cctop with a pane on it
/// says how the agent ended — and then for being ended itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The rmux session name.
    pub name: String,
    /// The agent's exit status, when it exited rather than being killed.
    pub status: Option<i32>,
    /// The signal that killed it, when one did.
    pub signal: Option<i32>,
    /// When it died, in unix seconds.
    pub at: Option<u64>,
    /// Whether any client is still on the session — someone is reading it.
    pub attached: bool,
}

/// Format fields [`running`] and [`ended`] both read, so they can tell a live
/// session from a dead one in the same terms.
const DEAD_FIELDS: &str =
    "#{pane_dead}\t#{pane_dead_status}\t#{pane_dead_signal}\t#{pane_dead_time}";

/// The cctop sessions whose agent has exited, kept by rmux for being a failure.
///
/// The first pane decides, as in [`running`]: it is the agent cctop started.
pub fn ended() -> Vec<Ended> {
    let format = format!("#{{session_name}}\t#{{session_attached}}\t{DEAD_FIELDS}");
    let listing = crate::mux::list_all_panes(&format).unwrap_or_default();
    let prefix = format!("{PREFIX}-");
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for line in listing.lines() {
        let mut parts = line.split('\t').map(str::trim);
        let Some(name) = parts.next().filter(|n| n.starts_with(&prefix)) else {
            continue;
        };
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let attached = parts.next().is_some_and(|a| !a.is_empty() && a != "0");
        if parts.next() != Some("1") {
            continue;
        }
        let mut number = || parts.next().and_then(|v| v.parse::<i64>().ok());
        let status = number().and_then(|v| i32::try_from(v).ok());
        let signal = number().and_then(|v| i32::try_from(v).ok());
        let at = number().and_then(|v| u64::try_from(v).ok());
        out.push(Ended {
            name: name.to_string(),
            status,
            signal,
            at,
            attached,
        });
    }
    out
}

/// Whether a session called `name` is there with its agent still running —
/// not merely kept to show how it ended.
pub fn live(name: &str) -> bool {
    exists(name) && !ended_one(name)
}

/// Whether the agent in a session asked for the mouse itself.
///
/// `#{mouse_any_flag}` is rmux's record of the request the pane's own program
/// made — the DECSET it emitted — and it is the flag `MouseDown3Pane` consults
/// before passing a right-click through (see
/// [`MOUSE_MENUS`](crate::mux::MOUSE_MENUS)). A right-click is forwarded only
/// while it is set — Claude Code's fullscreen interface asks, and pastes on
/// right-click itself — and pasted by cctop otherwise, where the click would
/// reach nothing.
pub fn mouse_wanted(name: &str) -> bool {
    // `mouse_any_flag` is a pane format, which `display-message` will not
    // resolve against a session name. Asking every pane and matching the name
    // here is the form that answers at all.
    const FORMAT: &str = "#{session_name} #{mouse_any_flag}";
    // Asked within a deadline: this is asked on a click, on the thread that
    // draws, and the daemon's own timeouts are five seconds to connect and
    // fifteen to read — a right-click on a wedged daemon would freeze the
    // screen that long. A daemon that has not answered by then is treated as
    // one that does not want the mouse.
    crate::mux::routed_within(name, |socket, name| {
        let listing = crate::mux::list_all_panes_at(socket, FORMAT).unwrap_or_default();
        let want = format!("{name} 1");
        listing.lines().any(|line| line == want)
    })
    .unwrap_or(false)
}

/// Whether the session called `name` is one whose agent has exited.
fn ended_one(name: &str) -> bool {
    let listing = crate::mux::list_panes(name, "#{session_name}\t#{pane_dead}");
    listing
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(session, _)| *session == name)
        .is_some_and(|(_, dead)| dead.trim() == "1")
}

/// How far back through history the last thing an agent said is looked for.
///
/// rmux marks a kept pane by writing "Pane is dead" at the bottom of its
/// screen with a line feed, which scrolls everything up a line — so an agent
/// that printed one line of error and died has it above the screen rather than
/// on it. This is far enough back for that under any screen of blank rows,
/// and no further than a status line needs.
const LAST_WORDS_BACK: usize = 200;

/// The last line with anything on it, skipping rmux's own epitaph: that is the
/// exit status, which every caller already has, and not anything the agent said.
fn last_line<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("Pane is dead"))
        .last()
        .map(str::to_string)
}

/// The last thing said on `screen` — its last line with anything on it, from
/// the screen or the history just above it. See [`LAST_WORDS_BACK`].
pub fn last_words(screen: &vt100::Screen) -> Option<String> {
    let mut screen = screen.clone();
    let rows = usize::from(screen.size().0.max(1));
    let mut back = 0;
    loop {
        screen.set_scrollback(back);
        if let Some(line) = last_line(screen.contents().lines()) {
            return Some(line);
        }
        // Scrolled as far as the history goes, or as far as is worth it.
        if screen.scrollback() < back || back >= LAST_WORDS_BACK {
            return None;
        }
        back += rows;
    }
}

/// [`last_words`] for the session called `name`, asked of rmux — for a dead
/// session no pane here is showing.
pub fn last_said(name: &str) -> Option<String> {
    const FORMAT: &str = "#{session_name}\t#{session_name}:#{window_index}.#{pane_index}";
    let listing = crate::mux::list_panes(name, FORMAT)?;
    let target = listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(session, _)| *session == name)
        .and_then(|(_, target)| crate::mux::pane_target(target))?;
    let back = -(LAST_WORDS_BACK as i64);
    let text = crate::mux::capture_from(&target, Some(back), false, true)?;
    last_line(String::from_utf8_lossy(&text).lines())
}

/// The size rmux has fitted `name`'s window to, columns by rows.
///
/// Asked off the draw loop by a pane about to type into a window some other
/// client may have resized; see [`Running::window`].
pub fn window_size(name: &str) -> Option<(u16, u16)> {
    const FORMAT: &str = "#{window_width} #{window_height}";
    let text = crate::mux::display(name, FORMAT)?;
    let mut parts = text.split_whitespace().map(|v| v.parse::<u16>().ok());
    parts.next().flatten().zip(parts.next().flatten())
}

/// The clients attached to `name`, as `(is_browser, cols, rows)`.
///
/// A browser on a web share is a client with no tty; everything else — this
/// cctop's pane, an `rmux attach` in a terminal — has one. The web page asks
/// this to tell whether the window is already a browser's, which is a fact rmux
/// has rather than one the page would have to measure off its own drawing.
pub fn clients(name: &str) -> Vec<(bool, u16, u16)> {
    const FORMAT: &str = "#{client_tty}\t#{client_width}\t#{client_height}";
    let listing = crate::mux::list_clients(name, FORMAT).unwrap_or_default();
    listing
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let tty = parts.next()?.trim();
            let cols = parts.next()?.trim().parse().ok()?;
            let rows = parts.next()?.trim().parse().ok()?;
            Some((tty.is_empty(), cols, rows))
        })
        .collect()
}

/// Just the names, for the callers that only need to know which exist.
pub fn sessions() -> Vec<String> {
    running().into_iter().map(|s| s.name).collect()
}

/// The pid of the agent inside the session called `name`.
///
/// Targeted rather than a scan of [`running`], because this is asked per pane
/// and the answer for one session should not cost a listing of them all.
pub fn agent_pid(name: &str) -> Option<u32> {
    // The name comes back in the format and is checked here: exact by answer
    // rather than by syntax, so a session that ended and a neighbour whose
    // name extends it can never be confused.
    const FORMAT: &str = "#{session_name}\t#{pane_pid}";
    let listing = crate::mux::list_panes(name, FORMAT)?;
    // First pane again: see [`running`].
    listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(session, _)| *session == name)
        .and_then(|(_, pid)| pid.trim().parse().ok())
}

/// The cctop session holding the agent running as `pid`, if one is.
///
/// The reverse of [`agent_pid`], and the question asked by anything that starts
/// from a process and needs to know whether cctop can reach its terminal: an
/// agent handed to rmux is on no pty of cctop's, so every other route to it
/// fails, but the session name is a way in.
///
/// The agent's own pid, or any process above it: a pane's process is the
/// agent only when cctop started it. A shell opened in a tab, with `claude`
/// typed into it, is a pane whose process is the shell — and that agent is as
/// reachable as any, through the same session. Matching the pane's pid alone
/// told the far side of a remote open that the agent was in a terminal cctop
/// did not start.
pub fn holding(pid: u32) -> Option<String> {
    holding_in(&running(), pid, crate::hook::ancestors_of).or_else(|| {
        // A daemon in neither usual place is still above its own agent, and
        // its command line says where it listens.
        let above = crate::hook::ancestors_of(pid);
        let daemon = above.iter().find_map(|&p| crate::mux::daemon_at_pid(p))?;
        let listing = daemon.panes("#{pane_pid} #{session_name}")?;
        listing.lines().find_map(|line| {
            let (pane, name) = line.split_once(' ')?;
            let pane: u32 = pane.parse().ok()?;
            // `panes` names the daemon already where the name is also ours.
            let name = crate::mux::split_daemon(name).0;
            (pane == pid || above.contains(&pane)).then(|| format!("{name}@{}", daemon.pid))
        })
    })
}

/// [`holding`] over a given pane list and process tree.
pub(crate) fn holding_in(
    panes: &[Running],
    pid: u32,
    ancestors: impl FnOnce(u32) -> Vec<u32>,
) -> Option<String> {
    let at = |pid: u32| {
        panes
            .iter()
            .find(|pane| pane.pid == Some(pid))
            .map(|pane| pane.name.clone())
    };
    at(pid).or_else(|| ancestors(pid).into_iter().find_map(at))
}

/// What the session's first pane shows right now, as bytes a vt100 parser of
/// its size can replay.
///
/// For the dashboard's Preview panel, which has no client of its own to read a
/// screen from: a tab this cctop is not looking at gives up its rmux client (see
/// [`Tab::detach`](cctop_ui::tabs::Tab::detach)), so on the dashboard nearly
/// every agent tab has no parser behind it. Asking rmux for the screen is the
/// read-only way to see it — attaching a client would resize the window to the
/// panel, which the agent would then redraw for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub cols: u16,
    pub rows: u16,
    /// Where the cursor is, or `None` when the agent has hidden it.
    pub cursor: Option<(u16, u16)>,
    /// The visible rows with their colours, joined by `\r\n`.
    pub bytes: Vec<u8>,
}

/// Capture the screen of the session called `name`. See [`Capture`].
///
/// Two requests: the first finds the session's first pane and its size, and the
/// second captures that pane by its `session:window.pane` target.
pub fn capture(name: &str) -> Option<Capture> {
    const FORMAT: &str = "#{session_name}\t#{session_name}:#{window_index}.#{pane_index}\t#{pane_width}\t#{pane_height}\t#{cursor_x}\t#{cursor_y}\t#{cursor_flag}";
    let listing = crate::mux::list_panes(name, FORMAT)?;
    let fields: Vec<&str> = listing
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .find(|f| f.len() == 7 && f[0] == name)?;
    let num = |i: usize| fields[i].trim().parse::<u16>().ok();
    let (cols, rows) = (num(2)?, num(3)?);
    let cursor = match fields[6].trim() {
        "0" => None,
        _ => Some((num(5)?, num(4)?)),
    };
    let screen = crate::mux::capture(&crate::mux::pane_target(fields[1])?, true, false)?;
    Some(Capture {
        cols,
        rows,
        cursor,
        bytes: capture_bytes(&screen),
    })
}

/// Turn `capture-pane -p` output into what a parser can replay.
///
/// Newlines become `\r\n`, since a bare `\n` only moves down, and the last is
/// dropped: on the bottom row it would scroll the whole capture up by one.
/// Attributes are left running across the joins — rmux carries them from one
/// line into the next rather than restating them, so resetting at each line
/// would strip the colour off every row that continues a span.
fn capture_bytes(raw: &[u8]) -> Vec<u8> {
    let raw = raw.strip_suffix(b"\n").unwrap_or(raw);
    let mut bytes = Vec::with_capacity(raw.len() + raw.len() / 32);
    for (i, line) in raw.split(|&b| b == b'\n').enumerate() {
        if i > 0 {
            bytes.extend_from_slice(b"\r\n");
        }
        bytes.extend_from_slice(line);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refused quick tunnel is dropped and the shares on it forgotten,
    /// rather than handed out until cctop exits.
    #[test]
    fn a_dead_share_tunnel_is_not_handed_out_again() {
        struct Dead;
        impl cctop_tunnel::Live for Dead {
            fn alive(&self) -> bool {
                false
            }
            fn shutdown(self: Box<Self>) -> cctop_tunnel::BoxFuture<'static, ()> {
                Box::pin(async {})
            }
        }
        let dead = crate::tunnel::Tunnel::fake(
            "https://gone.example.test",
            crate::tunnel::Kind::Quick,
            Box::new(Dead),
        );
        PUBLIC.lock().unwrap().insert(1, dead);
        let before = crate::tunnel::share_generation();
        drop_dead_road();
        assert!(!PUBLIC.lock().unwrap().contains_key(&1));
        assert_ne!(crate::tunnel::share_generation(), before);
    }

    /// One failed tunnel must not leave `W` on a this-machine-only link.
    #[test]
    fn a_loopback_link_standing_in_for_a_tunnel_is_not_kept() {
        assert!(!worth_keeping(false, None));
        assert!(!worth_keeping(false, Some("https://box.example.test")));
        assert!(worth_keeping(true, None));
        assert!(worth_keeping(false, Some("http://127.0.0.1:7777")));
    }

    /// A parent link is a cctop session name and nothing else.
    #[test]
    fn only_a_cctop_session_can_be_a_parent() {
        assert!(is_cctop_name("cctop-claude-2"));
        assert!(!is_cctop_name("cctop"));
        assert!(!is_cctop_name("cctop-"));
        assert!(!is_cctop_name("pid 1234"));
        assert!(!is_cctop_name("mycctop-x"));
    }

    /// The link a spawn writes is what every cctop reads back.
    #[test]
    fn a_spawns_parent_is_read_back_off_the_session() {
        let _daemon = crate::mux::TestDaemon::new("rmux-parent");
        let child = "cctop-parent-child";
        start_session(child, None, &["sleep", "30"]);
        set_parent(child, "cctop-parent-p");
        let read = wait_asking(|| {
            running()
                .into_iter()
                .find(|r| r.name == child)
                .and_then(|r| r.parent)
        });
        end_session(child);
        assert_eq!(read.as_deref(), Some("cctop-parent-p"));
    }

    /// Claude starts fullscreen, under an account's prefix too; another
    /// harness, or a Claude already given settings, is left as it was.
    #[test]
    fn claude_is_started_fullscreen() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let full = r#"{"tui":"fullscreen"}"#;
        assert_eq!(
            launch_argv_with(&argv(&["claude", "--resume", "abc"]), None, false),
            argv(&["claude", "--settings", full, "--resume", "abc"])
        );
        assert_eq!(
            launch_argv_with(
                &argv(&["env", "CLAUDE_CONFIG_DIR=/x", "claude"]),
                None,
                false
            ),
            argv(&["env", "CLAUDE_CONFIG_DIR=/x", "claude", "--settings", full])
        );
        for unchanged in [
            argv(&["codex", "resume", "abc"]),
            argv(&["claude", "--settings", "/my.json"]),
            argv(&["claude", "--settings={}"]),
        ] {
            assert_eq!(launch_argv_with(&unchanged, None, false), unchanged);
        }
    }

    /// Claude and Codex are asked to keep their plan with their own tools,
    /// unless the argv already sets their instructions; nudging never lands
    /// after Claude's many-valued `--mcp-config`.
    #[test]
    fn agents_are_asked_to_keep_a_plan() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let claude = launch_argv_with(&argv(&["claude", "fix it"]), Some("/bin/cctop"), true);
        assert_eq!(
            claude[1..3],
            argv(&["--append-system-prompt", NUDGE_CLAUDE])
        );
        assert_eq!(claude[claude.len() - 2], "--mcp-config");
        assert!(claude.contains(&"fix it".to_string()));
        let theirs = argv(&["claude", "--append-system-prompt", "mine"]);
        let kept = launch_argv_with(&theirs, None, true);
        assert_eq!(
            kept.iter()
                .filter(|a| *a == "--append-system-prompt")
                .count(),
            1
        );
        assert!(kept.contains(&"mine".to_string()));

        let codex = launch_argv_with(&argv(&["codex", "resume", "abc"]), None, true);
        let expected = format!(
            "developer_instructions={}",
            serde_json::Value::from(NUDGE_CODEX)
        );
        assert_eq!(codex, argv(&["codex", "-c", &expected, "resume", "abc"]));
        let off = launch_argv_with(&argv(&["codex", "resume", "abc"]), None, false);
        assert_eq!(off, argv(&["codex", "resume", "abc"]));
    }

    /// cctop's MCP server is offered to Claude last, where its many-valued
    /// flag swallows nothing, and to Codex before the subcommand.
    #[test]
    fn agents_are_handed_cctops_mcp_server() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let claude = launch_argv_with(&argv(&["claude", "fix the bug"]), Some("/bin/cctop"), false);
        assert_eq!(
            claude[..4],
            argv(&[
                "claude",
                "--settings",
                r#"{"tui":"fullscreen"}"#,
                "fix the bug"
            ])
        );
        assert_eq!(claude[4], "--mcp-config");
        let config: serde_json::Value = serde_json::from_str(&claude[5]).unwrap();
        assert_eq!(config["mcpServers"]["cctop"]["command"], "/bin/cctop");
        assert_eq!(claude.len(), 6);
        assert_eq!(
            launch_argv_with(
                &argv(&["codex", "resume", "abc"]),
                Some("/bin/cctop"),
                false
            ),
            argv(&[
                "codex",
                "-c",
                r#"mcp_servers.cctop.command="/bin/cctop""#,
                "-c",
                r#"mcp_servers.cctop.args=["--mcp"]"#,
                "resume",
                "abc"
            ])
        );
        let shell = argv(&["zsh"]);
        assert_eq!(launch_argv_with(&shell, Some("/bin/cctop"), true), shell);
    }

    /// An agent typed into a shell tab is held by that tab's session, through
    /// the shell; one with no cctop pane above it is held by none.
    #[test]
    fn an_agent_run_inside_a_shell_tab_is_held_by_it() {
        let pane = |name: &str, pid: u32| Running {
            pid: Some(pid),
            ..Running::unrecorded(name)
        };
        let panes = [pane("cctop-claude", 100), pane("cctop-zsh", 200)];
        let tree = |pid: u32| match pid {
            // claude → zsh (the tab's shell) → the mux daemon
            201 => vec![200, 50],
            // claude in a terminal of its own → its shell → the terminal
            301 => vec![300, 30],
            _ => Vec::new(),
        };
        assert_eq!(
            holding_in(&panes, 100, tree).as_deref(),
            Some("cctop-claude")
        );
        assert_eq!(holding_in(&panes, 201, tree).as_deref(), Some("cctop-zsh"));
        assert_eq!(holding_in(&panes, 301, tree), None);
    }
    use crossterm::event::KeyCode;

    /// A key that cannot scroll is answered without asking the daemon.
    ///
    /// The question of whether the pane is scrolled is a round trip, and it
    /// used to be asked for every key pressed in a pane — a keystroke on a
    /// wedged daemon froze the screen for the client's own twenty seconds.
    #[test]
    fn a_key_that_cannot_scroll_is_answered_without_asking_the_daemon() {
        let _daemon = crate::mux::SilentDaemon::new("rmux-silent-key");
        let started = std::time::Instant::now();
        for key in [
            KeyCode::Char('a'),
            KeyCode::Char('Z'),
            KeyCode::Enter,
            KeyCode::Tab,
            KeyCode::Backspace,
            KeyCode::Up,
        ] {
            assert!(!scroll_key("any-session", key), "{key:?} cannot scroll");
        }
        // Generous, and still a thousandth of what the round trip cost: the
        // daemon here accepts the connection and never answers it, so a
        // caller that asked would wait out the client's read timeout.
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "the keys waited {:?} for a daemon that does not answer",
            started.elapsed()
        );
    }

    /// A key that can scroll is asked within a deadline, so a daemon that
    /// does not answer costs a moment rather than the client's twenty
    /// seconds. The key goes to the agent instead: scrolling the agent's own
    /// history is what it would have done anyway.
    #[test]
    fn a_scroll_key_against_a_daemon_that_does_not_answer_does_not_wait_for_it() {
        let _daemon = crate::mux::SilentDaemon::new("rmux-silent-scroll");
        let started = std::time::Instant::now();
        assert!(!scroll_key("any-session", KeyCode::PageUp));
        let took = started.elapsed();
        assert!(
            took < std::time::Duration::from_secs(2),
            "the key waited {took:?} for a daemon that does not answer"
        );
    }

    /// Closing or restarting a tab whose agent already ended is the end that
    /// was asked for; only a kill that left the session standing failed.
    #[test]
    fn killing_a_session_that_is_already_gone_is_not_a_failure() {
        let failed = || Err::<(), String>("can't find session".into());
        assert_eq!(super::gone_counts_as_ended(failed(), || false), Ok(()));
        assert!(super::gone_counts_as_ended(failed(), || true).is_err());
        assert_eq!(
            super::gone_counts_as_ended(Ok(()), || panic!("not asked")),
            Ok(())
        );
    }

    #[test]
    fn a_share_for_a_page_elsewhere_goes_through_the_pages_own_origin() {
        let url = "https://x.trycloudflare.com/term/#e=ws://127.0.0.1:45691/share&t=abc&navbar=off";
        let relayed = super::relay_link(url, "https://x.trycloudflare.com/term/").expect("relayed");
        assert_eq!(
            relayed,
            "https://x.trycloudflare.com/term/#e=wss://x.trycloudflare.com/rmux-ws/45691/share&t=abc&navbar=off"
        );
        assert!(super::relayable(45691));
        assert!(!super::relayable(22), "only ports a share named");
        let lan = super::relay_link(
            "http://10.0.0.5:7778/term/#e=ws://127.0.0.1:5000/share&t=x",
            "http://10.0.0.5:7778/term/",
        );
        assert_eq!(
            lan.as_deref(),
            Some("http://10.0.0.5:7778/term/#e=ws://10.0.0.5:7778/rmux-ws/5000/share&t=x")
        );
        // Already a public endpoint: not ours to rewrite.
        assert!(
            super::relay_link(
                "https://h/term/#e=wss://a.trycloudflare.com/share&t=x",
                "https://h/term/"
            )
            .is_none()
        );
    }

    #[test]
    fn a_page_on_this_machine_is_told_from_one_reached_from_elsewhere() {
        use super::is_loopback_url;
        assert!(is_loopback_url("http://127.0.0.1:7778/term/"));
        assert!(is_loopback_url("http://localhost:7778/term/"));
        assert!(is_loopback_url("http://[::1]:7778/term/"));
        assert!(!is_loopback_url("http://192.168.1.20:7778/term/"));
        assert!(!is_loopback_url(
            "https://quiet-river.trycloudflare.com/term/"
        ));
        assert!(!is_loopback_url("http://localhost.example.com/term/"));
    }

    /// A capture replays as the screen it came from: every row on its own line,
    /// nothing scrolled off the top, and a colour that runs across a line break
    /// still running.
    #[test]
    fn a_capture_replays_without_scrolling_or_losing_colour() {
        let raw = b"one\n\x1b[31mtwo\nthree\x1b[39m\n";
        assert_eq!(
            super::capture_bytes(raw),
            b"one\r\n\x1b[31mtwo\r\nthree\x1b[39m".to_vec()
        );
        let mut parser = vt100::Parser::new(3, 10, 0);
        parser.process(&super::capture_bytes(raw));
        assert_eq!(parser.screen().contents(), "one\ntwo\nthree");
        assert_eq!(
            parser.screen().cell(2, 0).unwrap().fgcolor(),
            vt100::Color::Idx(1)
        );
    }

    /// The option is one string in a tab-separated listing, so its spelling is
    /// load-bearing in both directions: a word this cctop cannot read, or a
    /// time it cannot parse, has to come back as "nothing reported" rather than
    /// as the wrong state.
    #[test]
    fn a_state_survives_being_written_down_and_read_back() {
        use crate::hook::Signal;
        for signal in [
            Signal::NeedsInput,
            Signal::Idle,
            Signal::Busy,
            Signal::Acting,
            Signal::Compacting,
            Signal::Started,
            Signal::Ended,
        ] {
            let text = State::encode(signal, 1_700_000_000);
            assert_eq!(
                State::decode(&text),
                Some(State {
                    signal,
                    at: 1_700_000_000
                }),
                "{text} did not survive the round trip"
            );
        }

        assert_eq!(State::decode(""), None, "an unset option says nothing");
        assert_eq!(
            State::decode("asking"),
            None,
            "a state with no time on it cannot be aged out, so it is not a state"
        );
        assert_eq!(
            State::decode("dreaming@1700000000"),
            None,
            "a signal from a newer cctop is not guessed at"
        );
    }

    /// The asymmetry that makes this safe to leave lying on a session: a
    /// question outlives the cctop that heard it, a claim to be working does
    /// not. Without it, an agent killed mid-tool would leave a session
    /// asserting "working" at every cctop that ever opened afterwards.
    #[test]
    fn a_recorded_question_keeps_but_a_recorded_claim_to_be_working_lapses() {
        let now = 1_700_000_000;
        let hour_ago = |signal| State {
            signal,
            at: now - 3_600,
        };
        assert!(
            hour_ago(crate::hook::Signal::NeedsInput).is_current(now),
            "somebody back from lunch still has a prompt to answer"
        );
        assert!(hour_ago(crate::hook::Signal::Idle).is_current(now));
        assert!(!hour_ago(crate::hook::Signal::Busy).is_current(now));
        assert!(!hour_ago(crate::hook::Signal::Acting).is_current(now));
        assert!(
            State {
                signal: crate::hook::Signal::Busy,
                at: now - 60
            }
            .is_current(now),
            "a turn a minute in is an ordinary turn"
        );
    }

    /// A split comes back as one tab, in the order it was left, divided the same
    /// way — which is the whole of what tab identity is for.
    ///
    /// The bug: there was no identity, so a tab was "whatever session is
    /// attached here". A split could not be put down and picked up, and came
    /// back from a restart as two tabs that had never met.
    ///
    /// Given out of order on purpose: `running` answers newest first, so the
    /// second pane of a split routinely arrives before its first, and a grouping
    /// that trusted the listing order would draw them reversed.
    #[test]
    fn a_split_comes_back_as_one_tab_in_the_order_it_was_left() {
        let pane_of = |name: &str, tab: Option<&str>, pane: Option<u64>| Running {
            tab: tab.map(str::to_string),
            pane,
            ..Running::unrecorded(name)
        };

        let groups = tabbed(vec![
            // Second pane first, and it is the newer session.
            pane_of("cctop-shell", Some("cctop-claude"), Some(1)),
            pane_of("cctop-claude", Some("cctop-claude"), Some(0)),
        ]);
        assert_eq!(groups.len(), 1, "two sessions of one tab are one tab");
        let names: Vec<&str> = groups[0].iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["cctop-claude", "cctop-shell"], "and in pane order");

        // A session nobody split is a tab of one, which is every session that
        // predates the option — so an older arrangement needs no migration.
        let groups = tabbed(vec![
            pane_of("cctop-claude", None, None),
            pane_of("cctop-codex", None, None),
        ]);
        assert_eq!(groups.len(), 2);

        // The axis comes off whichever session carries it, and every pane of a
        // split records the same answer, so the leader can answer for the tab.
        assert_eq!(groups[0][0].axis(), Axis::Side, "nothing said");
        let stacked = pane_of("cctop-stacked", Some("cctop-stacked"), Some(0));
        let mut stacked = stacked;
        stacked.axis = Some("stacked".into());
        assert_eq!(stacked.axis(), Axis::Stacked);
        // A word this cctop does not know is no answer, never a guess.
        let mut odd = pane_of("cctop-odd", None, None);
        odd.axis = Some("diagonal".into());
        assert_eq!(odd.axis(), Axis::Side);

        // A pane whose leader has been closed is a tab again, rather than a
        // member of a tab that is not there.
        let groups = tabbed(vec![pane_of("cctop-orphan", Some("cctop-gone"), Some(1))]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0][0].name, "cctop-orphan");
    }

    /// The claim the whole feature rests on: the state outlives the cctop that
    /// wrote it, because it is on the session and the session is not ours.
    ///
    /// Against a real daemon for the same reason the order test is — only rmux
    /// can say whether the option survived a process that has since gone.
    #[test]
    fn a_state_written_onto_a_session_survives_in_it() {
        let _daemon = crate::mux::TestDaemon::new("a_state_written_onto_a_session_survives_in_it");
        let ours = format!("cctop-state-{}", std::process::id());
        let dir = std::env::temp_dir();
        start_session(&ours, Some(&dir), &["sh", "-c", "sleep 30"]);

        let before = wait_asking(|| running().into_iter().find(|s| s.name == ours));
        set_state(&ours, crate::hook::Signal::NeedsInput);
        let after = wait_asking(|| {
            running()
                .into_iter()
                .find(|s| s.name == ours && s.state.is_some())
        });
        end_session(&ours);

        assert_eq!(
            before.map(|s| s.state),
            Some(None),
            "born reporting nothing about itself"
        );
        assert_eq!(
            after.and_then(|s| s.state).map(|s| s.signal),
            Some(crate::hook::Signal::NeedsInput),
            "the held question did not come back off the session"
        );
    }

    /// The order written onto a session is the order read back off it.
    ///
    /// Against a real daemon, because that is the whole claim: the arrangement
    /// has to outlive the process that made it, and only rmux can say whether
    /// it did. The unit above tests the sorting; this tests that there is
    /// anything to sort by.
    #[test]
    fn an_order_written_onto_a_session_survives_in_it() {
        let _daemon = crate::mux::TestDaemon::new("an_order_written_onto_a_session_survives_in_it");
        let ours = format!("cctop-order-{}", std::process::id());
        let dir = std::env::temp_dir();
        start_session(&ours, Some(&dir), &["sh", "-c", "sleep 30"]);

        let before = wait_asking(|| running().into_iter().find(|s| s.name == ours));
        set_order(&ours, 3);
        let after = wait_asking(|| {
            running()
                .into_iter()
                .find(|s| s.name == ours && s.order.is_some())
        });
        end_session(&ours);

        assert_eq!(before.map(|s| s.order), Some(None), "born with an order");
        assert_eq!(
            after.map(|s| s.order),
            Some(Some(3)),
            "the order did not come back off the session"
        );
    }

    /// The bar's order comes from what was written on the sessions, and the
    /// sessions nobody arranged keep the order they always had.
    ///
    /// The bug: the arrangement lived only in the running process, so a tab
    /// dragged to the front was back among the others — sorted by age — the
    /// next time cctop opened.
    #[test]
    fn arranged_tabs_lead_and_the_rest_stay_oldest_first() {
        let at = |name: &str, order: Option<u64>| Running {
            order,
            ..Running::unrecorded(name)
        };
        // As `running` gives them: newest first.
        let found = vec![
            at("newest", None),
            at("arranged-second", Some(1)),
            at("middle", None),
            at("arranged-first", Some(0)),
            at("oldest", None),
        ];
        let names: Vec<String> = in_tab_order(found).into_iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "arranged-first",
                "arranged-second",
                "oldest",
                "middle",
                "newest"
            ]
        );

        // With nothing arranged it is exactly what it was before: oldest first.
        let plain = vec![at("newest", None), at("middle", None), at("oldest", None)];
        let names: Vec<String> = in_tab_order(plain).into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["oldest", "middle", "newest"]);
    }

    /// The share path, against a real daemon and through the same call the `W`
    /// key makes. There is nothing left to unit-test here: the operator link
    /// and its pairing code are fields on a typed handle rather than lines
    /// picked out of two streams, so what is worth checking is that the daemon
    /// answers and that what comes back is the operator's link and not the
    /// spectator's.
    #[test]
    fn a_real_rmux_session_comes_back_with_an_operator_link() {
        let _daemon =
            crate::mux::TestDaemon::new("a_real_rmux_session_comes_back_with_an_operator_link");
        let name = format!("cctop-share-{}", std::process::id());
        start_session(&name, None, &["sleep", "30"]);

        // Untunnelled, so the test needs no network: registering a quick
        // tunnel from a unit test would dial Cloudflare on every `cargo test`.
        // What is being checked here is the daemon's answer, which is the same
        // either way — the endpoint is loopback instead of a hostname. The
        // tunnelled road has a test of its own below.
        let share = web_share(&name, None, None);
        // Killing the session ends its share; `web-share -X` would also end any
        // the user has open, which is not this test's to touch.
        end_session(&name);

        let share = share.expect("rmux shared the session");
        let operator = share.operator.expect("an operator link");
        assert!(operator.starts_with("https://"), "not a link: {operator}");
        // Untunnelled, so the endpoint in the fragment is the daemon's own
        // loopback listener — never a public host.
        let endpoint = operator
            .split_once('#')
            .and_then(|(_, fragment)| fragment.split('&').find_map(|p| p.strip_prefix("e=")));
        assert!(
            endpoint.is_none_or(|e| e.starts_with("ws://127.0.0.1:")),
            "a public endpoint appeared: {operator}"
        );
        assert!(
            operator.contains("#t=") || operator.contains("&t="),
            "no share token in the link: {operator}"
        );
        // The spectator link is minted alongside it and must not be what came
        // back: it is the same shape and grants a different thing.
        assert!(
            !operator.contains("spectator"),
            "that is not the operator link: {operator}"
        );
    }

    /// A page handed a new frame share does not leave the one it replaced
    /// standing when nobody is on it, and a `W` share is never stopped by one.
    #[test]
    fn a_replaced_frame_share_nobody_is_on_is_stopped() {
        let _daemon = crate::mux::TestDaemon::new("a_replaced_frame_share_nobody_is_on_is_stopped");
        let name = format!("cctop-retire-{}", std::process::id());
        start_session(&name, None, &["sleep", "30"]);
        let live = || {
            on_daemon(crate::mux::socket()?, |rmux| async move {
                rmux.list_web_shares().await
            })
            .map(|shares| shares.len())
        };

        let counted = (|| {
            web_share(&name, None, None)?;
            web_share_embedded(&name, None, None)?;
            web_share_embedded(&name, None, None)?;
            live()
        })();
        end_session(&name);

        assert_eq!(counted, Ok(2), "the `W` share and the newest frame share");
    }

    /// The road `W` takes, end to end: a share minted with no page around it
    /// comes back on a trycloudflare host, and a WebSocket upgrade sent to the
    /// endpoint in its fragment is answered `101` by rmux at the far side of
    /// the tunnel. The upgrade is the part that once came back 404, which is
    /// why the share spent a while on localhost.run instead.
    ///
    /// Needs the internet, and dials Cloudflare, so it runs only when asked
    /// for. The daemon is the test's own, as for every test here.
    #[test]
    #[ignore = "dials Cloudflare"]
    fn a_share_with_no_page_upgrades_through_the_quick_tunnel() {
        let _daemon =
            crate::mux::TestDaemon::new("a_share_with_no_page_upgrades_through_the_quick_tunnel");
        let name = format!("cctop-tunnel-{}", std::process::id());
        start_session(&name, None, &["sleep", "120"]);
        let minting = std::time::Instant::now();
        let share = share_link(&name, false, None);
        eprintln!("minted in {:?}", minting.elapsed());
        let share = share.inspect_err(|_| end_session(&name));
        let (share, reachable) = share.expect("rmux shared the session");
        let operator = share.operator.expect("an operator link");
        let endpoint = operator
            .split_once('#')
            .and_then(|(_, fragment)| fragment.split('&').find_map(|p| p.strip_prefix("e=")))
            .unwrap_or_default()
            .to_string();
        let mut answer = String::new();
        let asked = std::time::Instant::now();
        // A fresh trycloudflare name can take a while to resolve everywhere,
        // which is a fact about DNS, not about the upgrade.
        for _ in 0..30 {
            let out = std::process::Command::new("curl")
                .args(["-sS", "--http1.1", "-o", "/dev/null", "-w", "%{http_code}"])
                .args(["--max-time", "5"])
                .args(["-H", "Connection: Upgrade", "-H", "Upgrade: websocket"])
                .args(["-H", "Sec-WebSocket-Version: 13"])
                .args(["-H", "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ=="])
                .args(["-H", "Origin: https://share.rmux.io"])
                .arg(endpoint.replacen("wss://", "https://", 1))
                .output();
            answer = out
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            if answer == "101" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        end_session(&name);
        eprintln!(
            "endpoint {endpoint} answered {answer} after {:?}",
            asked.elapsed()
        );
        assert!(reachable, "came back on loopback: {operator}");
        assert!(
            endpoint.starts_with("wss://") && endpoint.contains(".trycloudflare.com/"),
            "not a quick-tunnel endpoint: {endpoint}"
        );
        assert_eq!(answer, "101", "the upgrade did not survive the tunnel");
    }

    use crate::test_wait::{PATIENCE, wait_asking, wait_every};

    /// The pane's command attaches-or-creates by exact name, through this
    /// binary, with the agent's own flags after `--` where the client cannot
    /// claim them.
    #[test]
    fn the_wrapper_attaches_or_creates_and_passes_the_agent_through() {
        let argv: Vec<String> = ["claude", "--resume", "abc"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Through `mux::attach_argv`, which in a test binary stands in a pane
        // that only says why it cannot attach; the argv proper is tested there.
        let out = attach_or_create(&argv, "cctop-claude-abc", None);
        assert_eq!(
            out,
            crate::mux::attach_argv("cctop-claude-abc", Some((&argv, None)))
        );
    }

    /// Resuming the same session twice must name the same rmux session, or `-A`
    /// has nothing to reattach to and the point is lost.
    #[test]
    fn a_session_always_maps_to_the_same_rmux_name() {
        let a = name_for_session("claude", "32cca860-b503-43f8-8b95-7b75880abb8b");
        let b = name_for_session("claude", "32cca860-b503-43f8-8b95-7b75880abb8b");
        assert_eq!(a, b);
        assert_ne!(a, name_for_session("claude", "other-id"));
        // Different providers can share a session id without colliding.
        assert_ne!(
            a,
            name_for_session("codex", "32cca860-b503-43f8-8b95-7b75880abb8b")
        );
    }

    /// Two different sessions must never map to one name, or `R` on the second
    /// silently reattaches to the first — the worst failure this module has,
    /// because cctop reports having opened the session that was asked for.
    ///
    /// The shape that broke it: a Codex id is `rollout-<timestamp>-<uuid>`, and
    /// the name was built from a 24-character prefix, which ends inside the
    /// timestamp at the minute. Everything that distinguishes two sessions
    /// started in the same minute was cut off.
    #[test]
    fn two_sessions_never_share_a_name() {
        let first = name_for_session("codex", "rollout-2026-08-06T16-47-27-019fd565-d014-7b71");
        let second = name_for_session("codex", "rollout-2026-08-06T16-47-59-019fd999-aaaa-8c62");
        assert_ne!(
            first, second,
            "two Codex sessions from the same minute share a rmux session"
        );

        // The same for ids that differ only at the very end, which is where a
        // uuid keeps most of what makes it one.
        assert_ne!(
            name_for_session("claude", "32cca860-b503-43f8-8b95-7b75880abb8a"),
            name_for_session("claude", "32cca860-b503-43f8-8b95-7b75880abb8b")
        );

        // And a provider name that is a prefix of another's must not let one
        // provider's session wear the other's name.
        assert_ne!(
            name_for_session("code", "x-abc"),
            name_for_session("codex", "abc")
        );
    }

    /// rmux reads `.` and `:` as address syntax, so a name carrying either would
    /// target something other than the session meant — including, for a `:`,
    /// a *window* of it.
    #[test]
    fn names_carry_nothing_rmux_would_read_as_an_address() {
        for name in [
            name_for_session("claude", "/home/x/proj:1.2"),
            free_name("claude --resume /a/b"),
            sanitize("--leading and trailing--"),
        ] {
            assert!(
                !name.contains(['.', ':', ' ', '/']),
                "unsafe rmux name: {name}"
            );
            assert!(!name.starts_with('-') && !name.ends_with('-'), "{name}");
            assert!(!name.contains("--"), "collapsed runs: {name}");
        }
    }

    /// Every name is inside cctop's namespace, which is what keeps the kill and
    /// list paths off a user's own rmux sessions.
    #[test]
    fn names_stay_inside_the_cctop_namespace() {
        assert!(name_for_session("claude", "abc").starts_with("cctop-"));
        assert!(free_name("zsh").starts_with("cctop-"));
    }

    /// Finding the agent behind a session is the whole point of handing one to
    /// rmux and still knowing what it is doing: the pid reported here is what
    /// every hook, transcript, and table row is keyed by. Nothing smaller than a
    /// real server tests it, since the answer comes from rmux itself.
    #[test]
    fn a_session_reports_the_agent_inside_it() {
        let _daemon = crate::mux::TestDaemon::new("a_session_reports_the_agent_inside_it");
        // Unique per test process, so a run never adopts or kills a session
        // belonging to a real cctop on the same machine.
        let ours = format!("cctop-probe-{}", std::process::id());
        let theirs = format!("outside-probe-{}", std::process::id());
        let dir = std::env::temp_dir();

        for name in [&ours, &theirs] {
            start_session(name, Some(&dir), &["sh", "-c", "sleep 30"]);
        }

        let found = wait_asking(|| running().into_iter().find(|s| s.name == ours));
        let pid = agent_pid(&ours);
        let listed = sessions();
        let outsider = running().into_iter().any(|s| s.name == theirs);
        // The reverse lookup, which is what lets `a` on a session row reach an
        // agent that cctop put in rmux rather than telling the user cctop never
        // started it.
        let back = pid.and_then(holding);
        // The status bar is off from the daemon's defaults: it is what made an
        // idle pane look busy forever.
        let status = crate::mux::display(&ours, "#{status}").map(|out| out.trim().to_string());
        for name in [&ours, &theirs] {
            end_session(name);
        }

        let found = found.expect("the session cctop just created was not listed");
        // The pid is the pane's own child — the agent — and not a client's.
        assert_eq!(found.pid, pid, "the two ways of asking disagreed");
        assert!(found.pid.is_some_and(|p| p > 0), "no agent pid: {found:?}");
        assert_eq!(found.cwd.as_deref(), Some(dir.as_path()));
        // Nothing is looking at it: it was created detached.
        assert!(!found.attached);
        assert!(listed.contains(&ours));

        // Pid to session and back again agree, or `a` on a rmux-backed agent has
        // no way to find the session holding it.
        assert_eq!(back.as_deref(), Some(ours.as_str()));
        assert_eq!(status.as_deref(), Some("off"), "status bar left on");

        // The namespace holds, which is what keeps every path here off a user's
        // own sessions.
        assert!(!outsider, "a session outside cctop's namespace was listed");
        assert!(!listed.contains(&theirs));

        // And once it is gone there is no agent to name.
        assert_eq!(agent_pid(&ours), None);
        assert!(!exists(&ours));
    }

    /// Two options on one session, read back off one listing.
    ///
    /// The profile is written beside the label because it has the same problem:
    /// it exists only in the process that chose it, and every other cctop — and
    /// this one after a tab switch — has nothing but the session. Worth a real
    /// server because the failure mode is positional: both arrive as fields of
    /// one `-F` line, an unset one comes back as the empty string rather than as
    /// a missing field, and reading them in the wrong order would put an account
    /// name in the tab bar.
    #[test]
    fn a_session_remembers_which_account_its_agent_runs_as() {
        let _daemon =
            crate::mux::TestDaemon::new("a_session_remembers_which_account_its_agent_runs_as");
        let named = format!("cctop-probe-named-{}", std::process::id());
        let plain = format!("cctop-probe-plain-{}", std::process::id());
        for name in [&named, &plain] {
            start_session(name, None, &["sh", "-c", "sleep 30"]);
        }
        set_profile(&named, "work");
        // Deliberately no label on this one: the label field then reads back
        // empty, and the profile after it must still be the profile.
        let found = wait_asking(|| running().into_iter().find(|s| s.name == named));
        let bare = running().into_iter().find(|s| s.name == plain);
        for name in [&named, &plain] {
            end_session(name);
        }

        let found = found.expect("the session cctop just created was not listed");
        assert_eq!(found.profile.as_deref(), Some("work"));
        assert_eq!(found.label, None);
        // The default account writes nothing, and nothing is what it reads as —
        // not an empty string that would name a profile no one has.
        assert_eq!(bare.and_then(|s| s.profile), None);
    }

    /// The colour written onto a session comes back off it, and clearing it
    /// comes back as nothing — the empty string and the absent option read
    /// alike, which is what makes "no colour" writable at all.
    #[test]
    fn a_session_remembers_the_colour_its_tab_was_painted() {
        let _daemon =
            crate::mux::TestDaemon::new("a_session_remembers_the_colour_its_tab_was_painted");
        let ours = format!("cctop-probe-color-{}", std::process::id());
        start_session(&ours, None, &["sh", "-c", "sleep 30"]);

        let before = wait_asking(|| running().into_iter().find(|s| s.name == ours));
        set_color(&ours, "violet");
        let painted = wait_asking(|| {
            running()
                .into_iter()
                .find(|s| s.name == ours && s.color.is_some())
        });
        set_color(&ours, "");
        let cleared = wait_asking(|| {
            running()
                .into_iter()
                .find(|s| s.name == ours && s.color.is_none())
        });
        end_session(&ours);

        assert_eq!(
            before
                .expect("the session cctop just created was not listed")
                .color,
            None,
            "a fresh session claimed a colour"
        );
        assert_eq!(
            painted.and_then(|s| s.color).as_deref(),
            Some("violet"),
            "the colour written did not come back"
        );
        assert!(cleared.is_some(), "the cleared colour was still reported");
    }

    /// A pane's scrollback is fixed when the pane is made, so the only proof
    /// the daemon's defaults reach it is a real session reporting what its
    /// pane actually got — the option can read back as set while the pane
    /// still holds rmux's 2000.
    #[test]
    fn a_prepared_session_holds_the_agent_with_room_to_scroll_back() {
        let _daemon = crate::mux::TestDaemon::new(
            "a_prepared_session_holds_the_agent_with_room_to_scroll_back",
        );
        let name = format!("cctop-prep-{}", std::process::id());
        let dir = std::env::temp_dir();
        let argv = vec!["sh".to_string(), "-c".to_string(), "sleep 30".to_string()];

        // The one session here that cannot go through [`start_session`], since
        // making it *is* what is under test — so the retry it would have given
        // is spelled out. `prepare` is best effort by design and says nothing
        // when the daemon it reached was shutting down; asking again is the
        // same cure for the same race.
        wait_asking(|| {
            prepare(&argv, &name, Some(&dir));
            exists(&name).then_some(())
        });
        let ask = |fmt: &str| crate::mux::display(&name, fmt).map(|out| out.trim().to_string());
        let history = wait_asking(|| ask("#{history_limit}"));
        let windows = ask("#{session_windows}");
        let mouse = ask("#{mouse}");
        let agent = agent_pid(&name);
        end_session(&name);

        assert_eq!(
            history.as_deref(),
            Some(crate::mux::HISTORY_LINES),
            "the agent's pane kept rmux's default scrollback"
        );
        assert_eq!(mouse.as_deref(), Some("1"), "the wheel would do nothing");
        // One window, holding the agent: every lookup here assumes the one pane.
        assert_eq!(windows.as_deref(), Some("1"), "a second window appeared");
        assert!(agent.is_some_and(|p| p > 0), "no agent in the session");
    }

    /// An agent that fails keeps its session, so what it printed and how it
    /// ended can still be read; it is never offered as a running agent; and an
    /// agent that exits cleanly closes its session as it always did.
    #[test]
    fn a_failed_agent_keeps_its_session_and_a_clean_one_does_not() {
        let _daemon = crate::mux::TestDaemon::new(
            "a_failed_agent_keeps_its_session_and_a_clean_one_does_not",
        );
        let pid = std::process::id();
        let failed = format!("cctop-failed-{pid}");
        let clean = format!("cctop-clean-{pid}");
        // A sleeper keeps the daemon up between the two, which would otherwise
        // exit with its last session.
        let keeper = format!("cctop-keeper-{pid}");
        start_session(&keeper, None, &["sh", "-c", "sleep 30"]);
        start_session(&clean, None, &["sh", "-c", "echo bye; exit 0"]);
        start_session(
            &failed,
            None,
            &["sh", "-c", "echo 'error: no such model'; exit 3"],
        );

        let gone = wait_asking(|| ended().into_iter().find(|e| e.name == failed))
            .expect("the failed agent's session was not kept");
        assert_eq!(gone.status, Some(3));
        assert_eq!(gone.signal, None);
        assert!(gone.at.is_some(), "no time of death");
        assert!(
            !running().iter().any(|r| r.name == failed),
            "a dead session was offered as a running agent"
        );
        // One line of output, which rmux's own line scrolls off the screen.
        assert_eq!(last_said(&failed).as_deref(), Some("error: no such model"));
        wait_asking(|| (!exists(&clean)).then_some(())).expect("a clean exit kept its session");

        // Starting under a dead session's name replaces it rather than
        // attaching to the corpse.
        let argv = vec!["sh".to_string(), "-c".to_string(), "sleep 30".to_string()];
        start_detached(&argv, &failed, None).expect("start over the dead session");
        assert!(
            wait_asking(|| running().iter().any(|r| r.name == failed).then_some(())).is_some(),
            "the replacement is not running"
        );
        end_session(&failed);
        end_session(&keeper);
    }

    /// The line rmux writes under a kept pane is its own, not the agent's, and
    /// the agent's last words are the line above it.
    #[test]
    fn the_last_words_skip_the_line_rmux_writes_under_a_dead_pane() {
        let mut parser = vt100::Parser::new(6, 60, 0);
        parser.process(b"claude: command not found\r\n\r\nPane is dead (status 127, 10:00)\r\n");
        assert_eq!(
            last_words(parser.screen()).as_deref(),
            Some("claude: command not found")
        );
        // And scrolled off the top by the line feed rmux writes it with, the
        // words are found in the history above.
        let mut parser = vt100::Parser::new(4, 60, 100);
        parser.process(b"error: no such model\r\n\x1b[4;1H\nPane is dead (status 3)");
        assert!(
            !parser.screen().contents().contains("model"),
            "not scrolled"
        );
        assert_eq!(
            last_words(parser.screen()).as_deref(),
            Some("error: no such model")
        );
    }

    /// The flag is the pane program's own answer, so it can only be checked
    /// against real panes: one whose program emitted `?1000h` reads as wanting
    /// the mouse, and one running a plain `sleep` does not.
    #[test]
    fn mouse_wanted_is_the_pane_programs_own_answer() {
        let _daemon = crate::mux::TestDaemon::new("mouse_wanted_is_the_pane_programs_own_answer");
        let asked = format!("cctop-mw-yes-{}", std::process::id());
        let asleep = format!("cctop-mw-no-{}", std::process::id());
        start_session(
            &asked,
            None,
            &["sh", "-c", "printf '\\033[?1000h'; sleep 30"],
        );
        start_session(&asleep, None, &["sleep", "30"]);

        // The flag lands when the program's DECSET does, and "not yet" reads
        // the same as "never" — so the wanting side is the one waited on.
        let wanted = wait_asking(|| mouse_wanted(&asked).then_some(()));
        let quiet = mouse_wanted(&asleep);
        end_session(&asked);
        end_session(&asleep);

        assert!(wanted.is_some(), "the pane's DECSET never reached rmux");
        assert!(!quiet, "a pane that never asked read as asking");
    }

    /// An agent nobody is attached to still has to read as busy while it is
    /// printing. `session_activity` does not say so — rmux advances that on
    /// client activity, so a detached session's stands still — and reading it
    /// blinked every unwatched working tab as if it were asking a question.
    /// Only a real detached session producing output shows the difference.
    #[test]
    fn a_detached_session_that_is_printing_never_reads_as_quiet() {
        let _daemon =
            crate::mux::TestDaemon::new("a_detached_session_that_is_printing_never_reads_as_quiet");
        let ours = format!("cctop-probe-busy-{}", std::process::id());
        start_session(
            &ours,
            None,
            &["sh", "-c", "while true; do date; sleep 0.2; done"],
        );

        let now = crate::util::now_secs;
        let reading = || {
            running()
                .into_iter()
                .find(|s| s.name == ours)
                .and_then(|s| s.activity)
        };
        let first = wait_asking(reading);

        // Poll rather than sleep a fixed interval and sample once. Under a
        // loaded `cargo test` the printing loop, the rmux call and even
        // teardown can each take seconds, so a single reading after a fixed
        // sleep flaked on scheduling rather than on the clock. What is waited
        // for is still the whole claim: the clock has moved well past the
        // first reading — more than the one bump a session's creation could
        // give `session_activity` — *and* is current at the moment it was
        // read. `now` is taken before asking, so a slow answer is not held
        // against the reading it returns. A clock that only moves on
        // keystrokes never gets there, however long the deadline.
        let mut last = None;
        let moved = first.and_then(|first| {
            // The clock moves in seconds, so looking more often than this
            // only spends the machine the test is waiting on.
            wait_every(std::time::Duration::from_millis(200), 3 * PATIENCE, || {
                let asked_at = now();
                let later = reading();
                last = later.map(|later| (later, asked_at));
                later.filter(|&later| later >= first + 2 && asked_at.saturating_sub(later) <= 2)
            })
        });
        end_session(&ours);

        let first = first.expect("no activity reported for a session that is printing");
        assert!(
            moved.is_some(),
            "the clock stood still or lagged while the agent printed: \
             first {first}, last (reading, asked at) {last:?}"
        );
    }

    /// Start a detached session for a test, waiting out a daemon that is still
    /// shutting down.
    ///
    /// The backstop behind [`end_session`]. Even with every test waiting for
    /// its own sessions to go, the server's exit is its own asynchronous thing:
    /// `kill-session` answers before the socket is closed, so a `new-session`
    /// aimed at it can still come back `Connection reset by peer` and fail a
    /// test that has nothing to do with shutdown. There is nothing to wait
    /// *for* here — the dying socket is replaced by the one the next
    /// `new-session` starts — so the cure is to ask again. A call that is
    /// wrong rather than early fails exactly as it did before, once the wait
    /// gives up, and carrying rmux's own complaint.
    fn start_session(name: &str, cwd: Option<&Path>, command: &[&str]) {
        let mut last = String::new();
        let argv: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let started = wait_asking(
            || match crate::mux::new_session(name, cwd, Vec::new(), &argv) {
                Ok(()) => Some(()),
                Err(e) => {
                    last = e;
                    None
                }
            },
        );
        assert!(started.is_some(), "could not start {name}: {last}");
    }

    /// End a session and wait for it to actually be gone.
    ///
    /// Killing the last session stops the server, and a `new-session` that
    /// reaches the socket while it is on its way down fails outright. Each test
    /// has a daemon of its own now (`mux::TestDaemon`), so no other test can be
    /// handed that closing socket, but one test that makes a second session
    /// after ending its first still can.
    fn end_session(name: &str) {
        let _ = kill(name);
        wait_asking(|| (!exists(name)).then_some(()));
    }
}
