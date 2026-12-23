//! Handing a terminal to someone else: the shared link and the served page.
//!
//! Two different things that read as one to the user and share the same
//! spinner: `web-share` puts a live pane on a URL, and `cctop serve` publishes
//! the dashboard. Both are slow enough to be started on another thread and
//! reported back through [`Opening`], and both produce a link that goes to the
//! clipboard rather than to the screen — a status line is read over your
//! shoulder and survives into a screenshot.

use super::*;
use cctop_core::tunnel::Links;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// A tunnel registration in flight, and when it started.
///
/// The instant is what the spinner is drawn from — a frame counter would have
/// to be advanced by whoever happens to redraw, and the loop redraws on events
/// that have nothing to do with this.
pub struct Opening {
    pub(super) rx: Receiver<Result<Served, String>>,
    pub(super) since: Instant,
}

/// A server the dashboard started, as the dashboard sees it: the links to hand
/// out, and a way to show the page what the table shows.
///
/// The server is `cctop-serve`, which the dashboard does not depend on — the two
/// are built side by side, so an edit to either leaves the other alone. The
/// binary, which has both, starts one through a [`StartServer`] it hands to
/// [`crate::run`], and the server itself lives inside `publish`: dropping this
/// drops it, which revokes the tunnel and stops the listener.
pub struct Served {
    /// The loopback link, always present.
    pub local: String,
    /// The public one, when a tunnel was asked for and registered.
    pub public: Option<String>,
    /// Why a quick tunnel stands in for the connected account's, when one
    /// does.
    pub tunnel_fallback: Option<String>,
    /// The same page, read-only. Empty when the run has no token.
    pub readonly: String,
    /// Whether the page may act on sessions as well as show them.
    pub actions: bool,
    /// Show the page these rows, this usage reading and these status pages.
    pub publish: Publish,
    /// The links again, each time the tunnel comes up late, is replaced or is
    /// lost.
    pub news: Receiver<Links>,
}

/// How [`Served`] feeds its page, holding the server it feeds.
pub type Publish =
    Box<dyn Fn(&[Session], &cctop_core::quota::Quota, &cctop_core::provider_status::Status) + Send>;

impl Served {
    /// The link to hand somebody: the public one when there is one.
    pub fn best(&self) -> &str {
        self.public.as_deref().unwrap_or(&self.local)
    }

    /// Show the page these rows, this usage reading and these status pages,
    /// replacing whatever it was showing. Cheap enough for every refresh; see
    /// the server's own.
    pub fn publish_table(
        &self,
        sessions: &[Session],
        quota: &cctop_core::quota::Quota,
        provider_status: &cctop_core::provider_status::Status,
    ) {
        (self.publish)(sessions, quota, provider_status)
    }
}

/// What the dashboard asks of a server it starts.
pub struct ServeRequest {
    /// Whether to put it on a tunnel as well as on loopback: the connected
    /// Cloudflare account's, or a quick one.
    pub tunnel: bool,
    /// Over the account's tunnel, the tokens are kept across restarts (see
    /// `cctop serve`'s account token file); this replaces them first, which
    /// revokes every link built on the old ones.
    pub rotate: bool,
    pub plan: cctop_core::pricing::Plan,
    /// The machines whose rows the table shows, which the page owes the same
    /// answers.
    pub hosts: Vec<cctop_core::fleet::Host>,
}

/// How the dashboard starts a server: given by the binary, which links both.
pub type StartServer = fn(ServeRequest) -> anyhow::Result<Served>;

/// Moved into core so the dashboard, `cctop serve` and `cctop tunnel` open
/// links the same way; see [`cctop_core::clipboard::open_in_browser`].
pub use cctop_core::clipboard::open_in_browser;

/// The spinner's alphabet, shared by everything that has to keep saying it is
/// alive.
const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

impl Opening {
    /// The spinner's current frame.
    pub fn frame(&self) -> char {
        let i = self.since.elapsed().as_millis() / 100;
        FRAMES[i as usize % FRAMES.len()]
    }
}

/// The same spinner, for a wait that is not an [`Opening`].
///
/// Read off one clock for the process rather than off an `Instant` each caller
/// would have to carry: whatever asks gets the current frame, and every
/// spinner on screen ticks together.
pub(super) fn spinner_frame() -> char {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(Instant::now);
    FRAMES[(start.elapsed().as_millis() / 100) as usize % FRAMES.len()]
}

/// A terminal share, held for the panel that shows it as a QR code.
///
/// Only a share that reaches off this machine gets one. The code exists to be
/// scanned by a phone, and a loopback link scanned by a phone opens nothing —
/// the status line saying "this machine only" is the whole answer there.
pub struct ShareQr {
    /// The agent's label, for the panel's first line.
    pub label: String,
    /// The operator link. A credential; see [`App::share_selected`] for why it
    /// may be drawn here at all.
    pub link: String,
    pub pin: Option<String>,
    /// The agent's session id, which its own address is stored under.
    pub session_id: String,
    /// The multiplexer session the share is of, for a fresh one after a
    /// rename.
    pub name: String,
    /// The hostname the link goes out on — drawn, unlike the link, since it
    /// opens nothing without the token.
    pub host: Option<String>,
    /// Where the address can be chosen, or the sentence saying why it
    /// cannot.
    pub rename: Result<Naming, String>,
}

/// What choosing a share's address needs to know: the domain the name goes
/// under, and the hostname an agent with no name of its own is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Naming {
    pub zone: String,
    pub default: Option<String>,
}

/// Whether a share can have its address chosen, and why not.
///
/// Only one on the account's own domain, and only with an API token behind
/// it: a quick tunnel's name is Cloudflare's pick, and a tunnel token can
/// write no DNS.
pub(super) fn share_rename(
    own_domain: bool,
    connected: Option<&connect::Connected>,
) -> Result<Naming, String> {
    let Some(connected) = connected else {
        return Err(
            "This address is picked by Cloudflare — connect your own domain \
             (a in the serve panel) to choose one"
                .to_string(),
        );
    };
    connected.rename.map_err(str::to_string)?;
    let zone = connected
        .zone
        .clone()
        .ok_or_else(|| cctop_core::tunnel::TOKEN_ONLY.to_string())?;
    match own_domain {
        true => Ok(Naming {
            zone,
            default: connected.share_hostname.clone(),
        }),
        false => Err(
            "This address is picked by Cloudflare — serve on your own domain \
             (t in the serve panel) to choose one"
                .to_string(),
        ),
    }
}

/// An agent's share on its way, and what to say about it when it comes.
pub(super) struct Minting {
    rx: Receiver<Result<(cctop_core::rmux::Share, bool), String>>,
    label: String,
    session_id: String,
    name: String,
}

impl App {
    /// Open the selected agent's terminal in a browser, via the multiplexer.
    ///
    /// Only reaches agents cctop handed to the multiplexer, which is the same
    /// limit `a` has and for the same reason: an agent on cctop's own pty is on
    /// no terminal a second viewer can be pointed at, so there is nothing for
    /// `web-share -t` to name.
    ///
    /// The operator link goes to the clipboard and never to the screen. It
    /// grants input to a live coding agent, and a status line is read by
    /// whoever is behind you and survives into a screenshot; the clipboard is
    /// where the user was going to put it anyway. The pairing code is shown,
    /// since it is worth nothing without the link.
    ///
    /// The one exception is the QR code, which is the link in a form a camera
    /// reads: a tunnelled share opens a panel with it, because a phone is where
    /// a link that leaves the machine is usually headed. It is drawn only here,
    /// right after `W` has already handed the same link over, and only until
    /// the panel is closed — the key press is the deliberate act, and the panel
    /// says beside the code what holding it grants.
    pub(super) fn share_selected(&mut self) {
        let Some(session) = self.selected_session() else {
            return;
        };
        let label = session.display_label().to_string();
        // A share's operator link types into the agent, so it is held to what
        // `s` is held to.
        if let Some(owner) = &session.owner {
            return self.set_status(cctop_core::inject::not_theirs(owner));
        }
        let Some(pid) = session.root_pid() else {
            self.set_status("Selected session has no local process");
            return;
        };
        let Some(name) = cctop_core::rmux::holding(pid) else {
            self.set_status("Only an agent cctop put in a multiplexer can be shared");
            return;
        };
        // Tunnelled where the machine can be reached and this machine only
        // where it cannot; the status line below says which came back. Pressing
        // `W` twice reuses the first share rather than minting a second.
        //
        // On the account's domain it goes out on the agent's own address when
        // it has one — see [`crate::address`].
        let session_id = session.session_id.clone();
        let address = cctop_core::tunnel::account().and_then(|a| a.share_host_for(&session_id));
        // One at a time, like the page's tunnel.
        if self.share_minting.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let asked = name.clone();
        std::thread::spawn(move || {
            let _ = tx.send(cctop_core::rmux::share_link_at(
                &asked,
                address.as_deref(),
                false,
            ));
        });
        self.set_status(format!("Sharing {label}…"));
        self.share_minting = Some(Minting {
            rx,
            label,
            session_id,
            name,
        });
    }

    /// Take the share `W` asked for from the thread minting it, once it is done.
    pub(super) fn tick_minting(&mut self) {
        let Some(minting) = &self.share_minting else {
            return;
        };
        let done = match minting.rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(done) => done,
            Err(TryRecvError::Disconnected) => Err("it gave no answer".to_string()),
        };
        let Some(Minting {
            label,
            session_id,
            name,
            ..
        }) = self.share_minting.take()
        else {
            return;
        };
        match done {
            Ok((share, reachable)) => {
                // `web_share` refuses a share with no operator link, so this is
                // the link or the error above it — never the spectator one.
                let Some(operator) = share.operator.as_deref() else {
                    self.set_status(format!("Could not share {label}: no operator link"));
                    return;
                };
                render::copy_to_clipboard(operator);
                let pin = match &share.pin {
                    Some(pin) => format!(" · pin {pin}"),
                    None => String::new(),
                };
                // Where the link reaches from is the one thing about a share
                // that is not on the link: an operator URL looks the same
                // whether its endpoint is a tunnel or this machine's loopback,
                // and sending someone a link that cannot leave the building is
                // a failure they discover instead of being told about.
                let reach = match reachable {
                    true => "",
                    false => " · this machine only",
                };
                self.set_status(format!(
                    "Sharing {label} — operator link copied{pin}{reach}"
                ));
                // Only over the table `W` was pressed on: anything opened since
                // has the keyboard, and the link is on the clipboard already.
                if reachable && self.mode == Mode::List && self.tab == 0 {
                    self.share_qr = Some(ShareQr {
                        label,
                        link: operator.to_string(),
                        pin: share.pin.clone(),
                        session_id,
                        name,
                        host: share.host.clone(),
                        rename: share_rename(share.own_domain, self.connected.as_ref()),
                    });
                    self.mode = Mode::ShareQr;
                }
            }
            Err(error) => self.set_status(format!("Could not share {label}: {error}")),
        }
    }

    /// Serve again the way the last run was serving, if it was.
    ///
    /// Called once as the dashboard starts. A link that has to be re-armed on
    /// every launch is a link nobody uses from the phone it was made for, so
    /// saying yes is remembered as saying yes. A deliberate stop — the red `×`
    /// on the corner, or `x` in the serve panel — is what clears it.
    pub(super) fn resume_serving(&mut self) {
        match self.prefs.serve.as_deref() {
            Some("worldwide") => self.start_serving_with(true, false),
            Some("local") => self.start_serving_with(false, false),
            _ => {}
        }
    }

    /// Remember how this serve was exposed, for the next launch to restore.
    fn remember_serving(&mut self, mode: &str) {
        if self.prefs.serve.as_deref() == Some(mode) {
            return;
        }
        self.prefs.serve = Some(mode.to_string());
        self.save_prefs();
    }

    /// Start serving the table to a browser, or say why not.
    ///
    /// `tunnel` is the difference between a link that works on this machine and
    /// one that works from a phone. It is asked for per start rather than
    /// toggled on a running server: registering with the edge is what mints the
    /// hostname, so turning it on means a new link either way, and a flag that
    /// silently invalidated the link somebody was holding would be worse than a
    /// stop and a start they can see.
    /// A tunnel is registered off the UI thread; a loopback listener is not.
    /// Binding a socket is instant, and waiting a millisecond for it costs less
    /// than a state the rest of the code has to know about. The edge is the slow
    /// half — see [`Opening`].
    pub(super) fn start_serving(&mut self, tunnel: bool) {
        self.start_serving_with(tunnel, false);
    }

    /// `r` in the panel: serve on the account's tunnel with new tokens, which
    /// is how links that outlive a stop are revoked. Restarts a serve that is
    /// up, since its links are the ones being revoked.
    pub(super) fn serve_on_new_links(&mut self) {
        if self.connected.is_none() {
            self.set_status("Links are new on every serve until an account is connected — a");
            return;
        }
        self.stop_serving();
        self.start_serving_with(true, true);
    }

    fn start_serving_with(&mut self, tunnel: bool, rotate: bool) {
        self.serve_error = None;
        let Some(start) = self.start_server else {
            self.set_status("This dashboard has no server to start");
            return;
        };
        let options = ServeRequest {
            tunnel,
            rotate,
            plan: self.plan,
            // The dashboard's rows include the remote ones, and the serve owes
            // them the same answers — the `Host`s are how it reaches back.
            hosts: self.remote_hosts.clone(),
        };
        // One at a time. A second click while the first is still dialling
        // would register a second tunnel and throw the first away.
        if tunnel && self.share_opening.is_some() {
            return;
        }
        // Asked for this machine only: a tunnel still being dialled must not
        // land on top of that and publish the page.
        self.share_opening = None;
        // The serve being replaced goes first, not when its successor lands.
        // It holds what the new one needs: the account tunnel's lock, which
        // this process taking twice reads as another cctop holding it — so
        // `t` on a serve already on the internet came back on a quick tunnel,
        // blaming a cctop that was this one — and the loopback port.
        self.serving = None;
        if tunnel {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                // ponytail: a dial called off runs to its end, and holds the
                // account's lock until then: the next waits here rather than
                // take a quick tunnel instead. A flag down to
                // `tunnel::start_while` would cut the wait short.
                static DIALLING: Mutex<()> = Mutex::new(());
                let _alone = DIALLING.lock().unwrap_or_else(|e| e.into_inner());
                // The receiver is gone if this was called off while dialling,
                // and the tunnel then drops here — which unregisters it, which
                // is the right ending for a link nobody is holding.
                let _ = tx.send(start(options).map_err(|e| format!("{e}")));
            });
            self.share_opening = Some(Opening {
                rx,
                since: Instant::now(),
            });
            self.set_status("Opening a tunnel…");
            return;
        }
        match start(options) {
            Ok(serving) => {
                // Something to look at immediately: the page's first request
                // would otherwise find the empty snapshot it was built with and
                // report a machine with no sessions on it.
                serving.publish_table(&self.sessions, &self.quota, &self.outage.status);
                let where_to = match serving.public.is_some() {
                    true => "on the internet",
                    false => "on this machine",
                };
                self.remember_serving(match serving.public.is_some() {
                    true => "worldwide",
                    false => "local",
                });
                self.set_status(format!("Serving {where_to} — B for the link"));
                self.serving = Some(serving);
            }
            Err(error) => {
                let error = format!("{error}");
                self.set_status(format!("Could not serve: {error}"));
                self.serve_error = Some(error);
            }
        }
    }

    /// Take the tunnel from the thread opening one, if it has finished.
    ///
    /// Returns whether the screen has changed — which, while one is in flight,
    /// is every tick: the spinner is the thing saying cctop has not hung.
    pub(super) fn tick_share(&mut self) -> bool {
        let news = self.serving.as_ref().and_then(|s| s.news.try_iter().last());
        let moved = news.is_some();
        if let Some(links) = news {
            self.follow_links(links);
        }
        let Some(opening) = &self.share_opening else {
            return moved;
        };
        let done = match opening.rx.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Ok(done) => done,
            // The thread went without answering, which it has no path to do.
            // Reported rather than left spinning for ever.
            Err(TryRecvError::Disconnected) => Err("the tunnel gave no answer".to_string()),
        };
        self.share_opening = None;
        match done {
            Ok(serving) => {
                // Something to look at immediately: the page's first request
                // would otherwise find the empty snapshot it was built with.
                serving.publish_table(&self.sessions, &self.quota, &self.outage.status);
                // What was asked for, whether or not the tunnel is up yet: a
                // launch with no network must not make the next one local.
                self.remember_serving("worldwide");
                self.follow_links(Links {
                    public: serving.public.clone(),
                    fallback: serving.tunnel_fallback.clone(),
                    readonly: serving.readonly.clone(),
                    error: None,
                });
                self.serving = Some(serving);
            }
            Err(error) => {
                self.set_status(format!("Could not open a tunnel: {error}"));
                self.serve_error = Some(error);
            }
        }
        true
    }

    /// Hand out `links` from now on, and say what became of the tunnel.
    fn follow_links(&mut self, links: Links) {
        match (&links.error, &links.fallback, &links.public) {
            (Some(why), ..) => self.set_status(why.clone()),
            // Said in the status line because the link in the panel is
            // not the bookmarked one, and nothing else on screen says so.
            (_, Some(why), _) => self.set_status(format!("On a quick tunnel instead: {why}")),
            (_, _, Some(_)) => self.set_status("On the internet — click the link, or B to copy it"),
            // Not up yet: the reason is the news that follows.
            _ => {}
        }
        self.serve_error = links.error;
        if let Some(serving) = &mut self.serving {
            serving.public = links.public;
            serving.tunnel_fallback = links.fallback;
            serving.readonly = links.readonly;
        }
    }

    /// Stop serving. The links stop answering; over the account's tunnel
    /// they answer again on the next serve, since its tokens are kept, and
    /// `r` is what revokes them.
    pub(super) fn stop_serving(&mut self) {
        let kept = self.serving_on_account();
        let opening = self.share_opening.take().is_some();
        if self.serving.take().is_some() || opening {
            // Stopping is a decision about the next launch too: a link that
            // came back by itself after this would be one the user did not ask
            // for. The choice is forgotten, and the corner goes back to
            // `⧉ share`.
            self.prefs.serve = None;
            self.save_prefs();
            self.set_status(match (opening, kept) {
                (true, _) => "Stopped opening the tunnel",
                (_, true) => {
                    "Stopped serving — the links work again when you serve; r revokes them"
                }
                _ => "Stopped serving — the links no longer answer",
            });
        }
    }

    /// Show the page whatever the table is showing.
    ///
    /// Called wherever the rows change rather than on a timer of its own: the
    /// page's event stream wakes on a new version, so this is also what makes a
    /// browser update when the table does.
    pub(super) fn feed_serving(&self) {
        if let Some(serving) = &self.serving {
            serving.publish_table(&self.sessions, &self.quota, &self.outage.status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_app;

    /// A share that lands after the user has moved on is copied and said, and
    /// does not take the keyboard from what they moved on to.
    #[test]
    fn a_share_that_lands_late_does_not_open_over_something_else() {
        for (mode, shown) in [(Mode::List, true), (Mode::Search, false)] {
            let mut app = test_app();
            app.mode = mode;
            let (tx, rx) = channel();
            app.share_minting = Some(Minting {
                rx,
                label: "api".into(),
                session_id: "s".into(),
                name: "n".into(),
            });
            app.tick_minting();
            assert!(app.share_minting.is_some(), "still on its way");
            let share = cctop_core::rmux::Share {
                operator: Some("https://x.example/#t=1".into()),
                pin: None,
                host: None,
                own_domain: false,
            };
            assert!(tx.send(Ok((share, true))).is_ok());
            app.tick_minting();
            assert!(app.share_minting.is_none());
            assert_eq!(app.share_qr.is_some(), shown);
            assert_eq!(app.mode == Mode::ShareQr, shown);
            assert!(app.status().is_some_and(|s| s.contains("Sharing api")));
        }
    }

    /// A loopback serve as the dashboard holds one, with the shape of link a
    /// real one hands out — 32 hex characters of token, which is what decides
    /// how big the panel's QR code comes out — and its token.
    fn served() -> (Served, String) {
        let token = "f3a9c2e17b4d0a6658e1c3b7d92f4e05".to_string();
        let served = Served {
            local: format!("http://127.0.0.1:7777/?t={token}"),
            public: None,
            tunnel_fallback: None,
            readonly: "http://127.0.0.1:7777/?t=0b1e5d7a9c3f6e284d17a5c09b3f8e61".into(),
            actions: true,
            publish: Box::new(|_, _, _| {}),
            news: channel().1,
        };
        (served, token)
    }

    /// What the last launch decided, as the fake server saw it. One static per
    /// test that reads it: the two resumes run in parallel.
    static LOCAL_ASKED_FOR_TUNNEL: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    static WORLDWIDE_ASKED_FOR_TUNNEL: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    fn local_server(request: ServeRequest) -> anyhow::Result<Served> {
        LOCAL_ASKED_FOR_TUNNEL.store(request.tunnel, std::sync::atomic::Ordering::SeqCst);
        Ok(served().0)
    }

    fn worldwide_server(request: ServeRequest) -> anyhow::Result<Served> {
        WORLDWIDE_ASKED_FOR_TUNNEL.store(request.tunnel, std::sync::atomic::Ordering::SeqCst);
        let (mut serving, _) = served();
        serving.public = Some("https://cctop-computer.masterchef.mom/?t=abc".into());
        Ok(serving)
    }

    /// Saying yes is remembered as saying yes: a launch puts back the serve
    /// the last one left on, on the same machine or on the internet.
    #[test]
    fn a_local_serve_is_put_back_on_launch() {
        let mut app = test_app();
        app.start_server = Some(local_server);
        app.prefs.serve = Some("local".into());
        app.resume_serving();
        assert!(
            !LOCAL_ASKED_FOR_TUNNEL.load(std::sync::atomic::Ordering::SeqCst),
            "a local serve was resumed as a tunnel"
        );
        assert!(app.serving.is_some(), "nothing is serving after the resume");
        assert_eq!(app.prefs.serve.as_deref(), Some("local"));
    }

    #[test]
    fn a_worldwide_serve_is_dialled_again_on_launch() {
        let mut app = test_app();
        app.start_server = Some(worldwide_server);
        app.prefs.serve = Some("worldwide".into());
        app.resume_serving();
        // Dialling happens off the UI thread; wait for the fake edge to answer
        // the way the loop waits for a real one.
        assert!(app.share_opening.is_some(), "the tunnel was not dialled");
        let start = Instant::now();
        while app.share_opening.is_some() && start.elapsed() < std::time::Duration::from_secs(5) {
            app.tick_share();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(app.share_opening.is_none(), "the tunnel never answered");
        assert!(
            WORLDWIDE_ASKED_FOR_TUNNEL.load(std::sync::atomic::Ordering::SeqCst),
            "the resumed serve asked for a loopback page"
        );
        assert!(app.serving.is_some(), "nothing is serving after the resume");
        assert_eq!(app.prefs.serve.as_deref(), Some("worldwide"));
    }

    /// A launch with no network serves this machine and takes the public link
    /// when the tunnel comes up — still remembered as on the internet, and a
    /// tunnel lost later takes its link off the screen.
    #[test]
    fn a_tunnel_that_comes_up_late_is_shown_when_it_does() {
        let mut app = test_app();
        let (tell, news) = channel();
        let (mut offline, _) = served();
        offline.news = news;
        let (tx, rx) = channel();
        app.share_opening = Some(Opening {
            rx,
            since: Instant::now(),
        });
        tell.send(Links {
            error: Some("No tunnel yet".into()),
            ..Links::default()
        })
        .unwrap();
        tx.send(Ok(offline)).unwrap();
        assert!(app.tick_share());
        assert_eq!(app.prefs.serve.as_deref(), Some("worldwide"));
        assert!(app.tick_share());
        assert_eq!(app.serve_error.as_deref(), Some("No tunnel yet"));

        let public = Some("https://cctop.example.test/?t=abc".to_string());
        tell.send(Links {
            public: public.clone(),
            ..Links::default()
        })
        .unwrap();
        assert!(app.tick_share());
        assert_eq!(app.serving.as_ref().unwrap().public, public);
        assert_eq!(app.serve_error, None);

        tell.send(Links {
            error: Some("refused".into()),
            ..Links::default()
        })
        .unwrap();
        assert!(app.tick_share());
        assert_eq!(app.serving.as_ref().unwrap().public, None);
        assert_eq!(app.serve_error.as_deref(), Some("refused"));
        assert!(!app.tick_share(), "nothing left to say");
    }

    /// Whether the serve being replaced was still alive when its successor
    /// was started — which, holding the account tunnel's lock, sent the new
    /// one to a quick tunnel.
    static REPLACED_WHILE_ALIVE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    static OLD_SERVE_ALIVE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    struct Alive;
    impl Drop for Alive {
        fn drop(&mut self) {
            OLD_SERVE_ALIVE.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    fn successor(request: ServeRequest) -> anyhow::Result<Served> {
        if OLD_SERVE_ALIVE.load(std::sync::atomic::Ordering::SeqCst) {
            REPLACED_WHILE_ALIVE.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        worldwide_server(request)
    }

    /// `t` on a serve already on the internet: the one up is stopped before
    /// the next is dialled, so the next can take the account's tunnel.
    #[test]
    fn a_serve_is_stopped_before_its_replacement_starts() {
        let mut app = test_app();
        let (mut old, _) = served();
        let alive = Alive;
        OLD_SERVE_ALIVE.store(true, std::sync::atomic::Ordering::SeqCst);
        old.publish = Box::new(move |_, _, _| {
            let _ = &alive;
        });
        app.serving = Some(old);
        app.start_server = Some(successor);
        app.start_serving(true);
        let start = Instant::now();
        while app.share_opening.is_some() && start.elapsed() < std::time::Duration::from_secs(5) {
            app.tick_share();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            app.serving.is_some(),
            "nothing is serving after the restart"
        );
        assert!(
            !REPLACED_WHILE_ALIVE.load(std::sync::atomic::Ordering::SeqCst),
            "the new serve was started while the old one still held the tunnel"
        );
    }

    /// The red `×` is a decision about the next launch too: a stop means stop,
    /// and the corner goes back to `⧉ share` rather than coming back by itself.
    #[test]
    fn stopping_forgets_the_serve_mode() {
        let mut app = test_app();
        app.serving = Some(served().0);
        app.prefs.serve = Some("worldwide".into());
        app.stop_serving();
        assert!(app.serving.is_none());
        assert_eq!(app.prefs.serve, None);
    }

    /// `l` or `x` while a tunnel is being dialled is the later word: the
    /// tunnel must not land afterwards and publish the page.
    #[test]
    fn a_tunnel_called_off_does_not_land() {
        fn opening(app: &mut App) -> Sender<Result<Served, String>> {
            let (tx, rx) = channel();
            app.share_opening = Some(Opening {
                rx,
                since: Instant::now(),
            });
            app.prefs.serve = Some("worldwide".into());
            tx
        }
        let mut app = test_app();
        app.start_server = Some(|_| Ok(served().0));

        let tx = opening(&mut app);
        app.start_serving(false);
        assert!(tx.send(Ok(served().0)).is_err(), "someone still wants it");
        app.tick_share();
        assert!(app.serving.is_some());
        assert_eq!(app.prefs.serve.as_deref(), Some("local"));

        app.serving = None;
        let tx = opening(&mut app);
        app.stop_serving();
        assert!(tx.send(Ok(served().0)).is_err(), "someone still wants it");
        app.tick_share();
        assert!(app.serving.is_none());
        assert_eq!(app.prefs.serve, None);
    }

    /// What to do about a refused tunnel is the end of a sentence wider than
    /// the panel.
    #[test]
    fn the_serve_panel_shows_the_whole_of_an_error() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        app.serve_error = Some(cctop_core::tunnel::REFUSED.into());
        app.mode = Mode::Serve;
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("backend");
        terminal
            .draw(|frame| {
                render::draw(frame, &mut app);
            })
            .expect("draw");
        let screen = crate::hyperlink::visible(terminal.backend().buffer());
        assert!(screen.contains("cctop tunnel setup"), "{screen}");
    }

    /// Both halves matter. A panel that cannot say where the page is has not
    /// answered the question it was opened to answer; a panel that prints the
    /// token puts a credential into every screenshot of it. The link is drawn
    /// as its origin and the token lives in the clipboard and the escape.
    #[test]
    fn the_serve_panel_names_the_page_without_naming_its_token() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        // The panel is what is under test, so the server is a stand-in with a
        // real server's links; the binary's own test starts a real one.
        let (serving, token) = served();
        app.serving = Some(serving);
        app.mode = Mode::Serve;

        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("backend");
        let mut layout = render::Layout::default();
        terminal
            .draw(|frame| layout = render::draw(frame, &mut app))
            .expect("draw");
        // What is on screen, which is the label of each link and not the URL
        // behind it — the token is meant to be in there, and not in view.
        let screen = crate::hyperlink::visible(terminal.backend().buffer());
        let linked = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .filter_map(|cell| crate::hyperlink::target_of(cell.symbol()))
            .any(|url| url.ends_with(&token));

        assert!(linked, "the drawn origin does not open the page");
        assert!(
            screen.contains("http://127.0.0.1:"),
            "the panel never said where the page is:\n{screen}"
        );
        assert!(
            !screen.contains(&token),
            "the token was drawn on screen:\n{screen}"
        );
    }

    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    /// A serve with a tunnel link on it, without dialling Cloudflare: the
    /// panel reads `public` and nothing else of the tunnel.
    fn tunnelled_app() -> (App, String) {
        let mut app = test_app();
        let (mut serving, token) = served();
        serving.public = Some(format!(
            "https://tribute-resistance-resolved-moscow.trycloudflare.com/?t={token}"
        ));
        app.serving = Some(serving);
        app.mode = Mode::Serve;
        (app, token)
    }

    fn draw(app: &mut App, width: u16, height: u16) -> (Buffer, render::Layout) {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("backend");
        let mut layout = render::Layout::default();
        terminal
            .draw(|frame| layout = render::draw(frame, app))
            .expect("draw");
        (terminal.backend().buffer().clone(), layout)
    }

    /// Whether a row holds any of a code's cells, which are the only ones on
    /// screen painted on the code's white.
    fn is_code_row(buf: &Buffer, y: u16) -> bool {
        (0..buf.area.width).any(|x| buf[(x, y)].bg == ratatui::style::Color::Indexed(231))
    }

    fn code_rows(buf: &Buffer) -> usize {
        (0..buf.area.height)
            .filter(|&y| is_code_row(buf, y))
            .count()
    }

    fn row_text(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    /// The text inside the panel titled `title`, row by row, with the code's
    /// rows and blank rows left out — what has to read the same with a code in
    /// it as without.
    fn text_rows(buf: &Buffer, title: &str) -> Vec<String> {
        let top = format!("╭ {title} ");
        let (y0, x0) = (0..buf.area.height)
            .find_map(|y| {
                let row = row_text(buf, y);
                row.find(&top)
                    .map(|at| (y, row[..at].chars().count() as u16))
            })
            .expect("the panel is on screen");
        let x1 = (x0 + 1..buf.area.width)
            .find(|&x| buf[(x, y0)].symbol() == "╮")
            .expect("the panel's right edge");
        (y0 + 1..buf.area.height)
            .take_while(|&y| buf[(x0, y)].symbol() != "╰")
            .filter(|&y| !is_code_row(buf, y))
            .map(|y| {
                (x0 + 1..x1)
                    .map(|x| crate::hyperlink::shown_in(buf[(x, y)].symbol()))
                    .collect::<String>()
                    .replace("c hide QR", "c QR code")
                    .trim()
                    .to_string()
            })
            .filter(|row| !row.is_empty())
            .collect()
    }

    const SERVE: &str = "Serve this table to a browser";
    const SHARE: &str = "Open this terminal elsewhere";

    /// `c` draws the tunnel link as a code when the screen has room for it, and
    /// the panel's text is the same text either way — the code is added to the
    /// panel, not swapped in for any of it.
    #[test]
    fn the_serve_panel_draws_the_tunnel_link_as_a_code_on_request() {
        let (mut app, token) = tunnelled_app();
        let expected = crate::qr::encode(app.serving.as_ref().unwrap().best())
            .expect("encodes")
            .height as usize;

        let (plain, _) = draw(&mut app, 120, 50);
        assert_eq!(code_rows(&plain), 0, "a code before anyone asked for one");

        app.on_key(key('c'));
        assert!(app.serve_qr);
        let (coded, _) = draw(&mut app, 120, 50);
        assert_eq!(code_rows(&coded), expected, "the whole code, and only it");
        assert_eq!(text_rows(&coded, SERVE), text_rows(&plain, SERVE));
        // In the panel, that is: the footer's link carries it in an escape,
        // which is not text anyone reads.
        assert!(
            !text_rows(&coded, SERVE)
                .iter()
                .any(|row| row.contains(&token)),
            "the token was drawn as text"
        );

        // And `c` again takes it away.
        app.on_key(key('c'));
        let (again, _) = draw(&mut app, 120, 50);
        assert_eq!(code_rows(&again), 0);
    }

    /// On a screen too short for it the code is not drawn at all, and the panel
    /// says why instead of answering `c` with nothing.
    #[test]
    fn the_serve_panel_leaves_the_code_out_where_it_does_not_fit() {
        let (mut app, _) = tunnelled_app();
        let (plain, _) = draw(&mut app, 120, 30);
        app.serve_qr = true;
        let (squeezed, _) = draw(&mut app, 120, 30);
        assert_eq!(code_rows(&squeezed), 0);
        let mut said = text_rows(&squeezed, SERVE);
        let note = said
            .iter()
            .position(|row| row.starts_with("No room here for a QR code"))
            .expect("the panel said nothing about the code");
        said.remove(note);
        assert_eq!(said, text_rows(&plain, SERVE));
        // Too narrow is the same answer as too short.
        let (narrow, _) = draw(&mut app, 50, 60);
        assert_eq!(code_rows(&narrow), 0);
    }

    /// Without a tunnel there is no link a phone could open, so no code.
    #[test]
    fn a_loopback_serve_has_no_code_to_offer() {
        let (mut app, _) = tunnelled_app();
        app.serving.as_mut().unwrap().public = None;
        app.on_key(key('c'));
        assert!(!app.serve_qr);
        app.serve_qr = true;
        let (buf, _) = draw(&mut app, 120, 50);
        assert_eq!(code_rows(&buf), 0);
    }

    /// Reopening the panel starts without the code, whatever it was left with.
    #[test]
    fn the_serve_panel_opens_without_a_code() {
        let (mut app, _) = tunnelled_app();
        app.serve_qr = true;
        app.mode = Mode::List;
        app.on_key(key('B'));
        assert_eq!(app.mode, Mode::Serve);
        assert!(!app.serve_qr);
    }

    fn shared_app() -> App {
        let mut app = test_app();
        app.share_qr = Some(ShareQr {
            label: "fix the flaky test".to_string(),
            link: format!(
                "https://share.rmux.io/#e=wss://{}.trycloudflare.com/share&t={}&k={}",
                "tribute-resistance-resolved-moscow",
                "fedcba9876543210".repeat(2),
                "00112233445566778899aabbccddeeff"
            ),
            pin: Some("482913".to_string()),
            session_id: "8f14e45f-ceea-467f-a0e6-0d1c6e1b0a11".to_string(),
            name: "cctop-claude-8f14e45f".to_string(),
            host: Some("tribute-resistance-resolved-moscow.trycloudflare.com".to_string()),
            rename: Err(
                "This address is picked by Cloudflare — connect your own domain \
                 (a in the serve panel) to choose one"
                    .to_string(),
            ),
        });
        app.mode = Mode::ShareQr;
        app
    }

    /// A terminal shared with `W` comes up as a code when there is room, with
    /// the pairing code beside it and its dismiss chip still a click target.
    #[test]
    fn a_shared_terminal_is_offered_as_a_code() {
        let mut app = shared_app();
        let link = app.share_qr.as_ref().unwrap().link.clone();
        let expected = crate::qr::encode(&link).expect("encodes").height as usize;
        let (buf, layout) = draw(&mut app, 120, 50);
        assert_eq!(code_rows(&buf), expected);
        let text = text_rows(&buf, SHARE);
        assert!(text.iter().any(|row| row.contains("482913")), "{text:#?}");
        assert!(
            !text.iter().any(|row| row.contains("fedcba98")),
            "the link drawn as text: {text:#?}"
        );

        let (row, x) = (0..buf.area.height)
            .find_map(|y| {
                let line = row_text(&buf, y);
                line.find("[any key]")
                    .map(|at| (y, line[..at].chars().count() as u16))
            })
            .expect("a dismiss chip");
        let chip = layout.key_at(x + 1, row).expect("the chip is clickable");
        app.on_key(chip);
        assert_eq!(app.mode, Mode::List);
        assert!(app.share_qr.is_none(), "the link outlived its panel");
    }

    fn mouse(
        kind: crossterm::event::MouseEventKind,
        column: u16,
        row: u16,
    ) -> crossterm::event::MouseEvent {
        crossterm::event::MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    fn right(column: u16, row: u16) -> crossterm::event::MouseEvent {
        mouse(
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Right),
            column,
            row,
        )
    }

    /// Where `text` is drawn: its row and first column.
    fn find(buf: &Buffer, text: &str) -> Option<(u16, u16)> {
        (0..buf.area.height).find_map(|y| {
            let line = row_text(buf, y);
            line.find(text)
                .map(|at| (y, line[..at].chars().count() as u16))
        })
    }

    /// A share on the account's own domain, whose address can be chosen.
    fn own_domain_app() -> App {
        let mut app = shared_app();
        let qr = app.share_qr.as_mut().unwrap();
        qr.link = format!(
            "https://cctop-share.example.test/#e=wss://cctop-share.example.test/share&t={}",
            "fedcba9876543210".repeat(2)
        );
        qr.host = Some("cctop-share.example.test".to_string());
        qr.rename = Ok(Naming {
            zone: "example.test".to_string(),
            default: Some("cctop-share.example.test".to_string()),
        });
        app
    }

    /// A quick tunnel's address is shown and why it cannot be chosen; `e` and
    /// a right-click do nothing but say so, and any other key still closes.
    #[test]
    fn a_quick_tunnel_share_says_its_address_is_cloudflares_pick() {
        let mut app = shared_app();
        let (buf, layout) = draw(&mut app, 120, 50);
        let text = text_rows(&buf, SHARE).join("\n");
        assert!(
            text.contains("Address  tribute-resistance-resolved-moscow.trycloudflare.com"),
            "{text}"
        );
        assert!(text.contains("picked by Cloudflare"), "{text}");
        assert!(!text.contains("fedcba98"), "the link drawn as text: {text}");
        assert_eq!(layout.address_row, None, "nothing to right-click");
        let (row, x) = find(&buf, "Address").unwrap();
        app.on_mouse(right(x + 12, row), &layout);
        assert_eq!(app.mode, Mode::ShareQr);
        app.on_key(key('e'));
        assert_eq!(app.mode, Mode::ShareQr, "e closed the panel");
        assert!(app.address.is_none());
        assert!(
            app.status()
                .is_some_and(|m| m.contains("picked by Cloudflare"))
        );
        app.on_key(key('x'));
        assert_eq!(app.mode, Mode::List);
        assert!(app.share_qr.is_none());
    }

    /// On the account's domain, `e` and a right-click on the address line
    /// open the field on the current label, and Esc goes back to the panel
    /// with the share untouched.
    #[test]
    fn an_own_domain_share_is_renamed_by_e_or_a_right_click() {
        for by_click in [false, true] {
            let mut app = own_domain_app();
            let link = app.share_qr.as_ref().unwrap().link.clone();
            let (buf, layout) = draw(&mut app, 120, 50);
            let text = text_rows(&buf, SHARE).join("\n");
            assert!(text.contains("Address  cctop-share.example.test"), "{text}");
            assert!(
                text.contains("e or right-click to choose another"),
                "{text}"
            );
            let (row, x) = find(&buf, "Address").unwrap();
            assert!(layout.address_at(x + 12, row), "{:?}", layout.address_row);
            assert!(!layout.address_at(x + 12, row + 2));
            match by_click {
                true => {
                    // A right-click anywhere else in the panel is not one.
                    app.on_mouse(right(x + 12, row + 2), &layout);
                    assert_eq!(app.mode, Mode::ShareQr);
                    app.on_mouse(right(x + 12, row), &layout);
                }
                false => app.on_key(key('e')),
            }
            assert_eq!(app.mode, Mode::RenameAddress);
            let edit = app.address.as_ref().unwrap();
            assert_eq!(edit.field.to_string(), "cctop-share");
            assert_eq!(edit.was, "cctop-share.example.test");
            app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
            assert_eq!(app.mode, Mode::ShareQr);
            assert_eq!(app.share_qr.as_ref().unwrap().link, link);
        }
    }

    fn account_serve_app() -> App {
        let (mut app, _) = tunnelled_app();
        let serving = app.serving.as_mut().unwrap();
        let token = "0b1e5d7a9c3f6e284d17a5c09b3f8e60";
        serving.public = Some(format!("https://cctop.example.test/?t={token}"));
        serving.readonly = format!("https://cctop.example.test/?t={token}ro");
        app.connected = Some(connect::Connected {
            hostname: Some("cctop.example.test".into()),
            from_env: false,
            share_hostname: Some("cctop-share.example.test".into()),
            zone: Some("example.test".into()),
            rename: Ok(()),
            access_owner: None,
            link_hostname: None,
            public_links: true,
            invites: Vec::new(),
            login: false,
            made_here: true,
        });
        app
    }

    /// The serve panel offers the dashboard's address on its internet origin,
    /// and the field says the old links stop working before Enter.
    #[test]
    fn the_dashboard_is_renamed_from_its_internet_origin() {
        let mut app = account_serve_app();
        let (buf, layout) = draw(&mut app, 120, 50);
        let text = text_rows(&buf, SERVE).join("\n");
        assert!(
            text.contains("e or right-click to choose this address"),
            "{text}"
        );
        let (row, x) = find(&buf, "https://cctop.example.test").unwrap();
        assert!(layout.address_at(x, row));
        app.on_mouse(right(x, row), &layout);
        assert_eq!(app.mode, Mode::RenameAddress);
        assert_eq!(app.address.as_ref().unwrap().field.to_string(), "cctop");
        for _ in "cctop".chars() {
            app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        }
        for c in "home".chars() {
            app.on_key(key(c));
        }
        let (buf, _) = draw(&mut app, 120, 50);
        let text = text_rows(&buf, "Move the dashboard").join("\n");
        assert!(
            text.contains("Links to cctop.example.test stop working"),
            "{text}"
        );
        assert!(
            text.contains("the page moves to home.example.test"),
            "{text}"
        );
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.mode, Mode::Serve);

        app.on_key(key('e'));
        assert_eq!(app.mode, Mode::RenameAddress);
    }

    /// A quick tunnel's page, and an account connected with a tunnel token,
    /// offer no address to choose — and the second says why.
    #[test]
    fn a_dashboard_address_is_not_offered_where_it_cannot_be_chosen() {
        let (mut app, _) = tunnelled_app();
        let (buf, layout) = draw(&mut app, 120, 50);
        assert!(
            !text_rows(&buf, SERVE)
                .join("\n")
                .contains("choose this address")
        );
        assert_eq!(layout.address_row, None);
        app.on_key(key('e'));
        assert_eq!(app.mode, Mode::Serve);

        let mut app = account_serve_app();
        app.connected.as_mut().unwrap().rename = Err(cctop_core::tunnel::TOKEN_ONLY);
        let (buf, layout) = draw(&mut app, 120, 50);
        let text = text_rows(&buf, SERVE).join("\n");
        assert!(text.contains("Connected with a tunnel token"), "{text}");
        assert_eq!(layout.address_row, None);
        app.on_key(key('e'));
        assert_eq!(app.mode, Mode::Serve);
        assert!(app.status().is_some_and(|m| m.contains("tunnel token")));
    }

    /// Too short for the code: the panel still opens — the share happened —
    /// and says the code is what is missing.
    #[test]
    fn a_shared_terminal_without_the_room_says_so_instead() {
        let mut app = shared_app();
        let (buf, layout) = draw(&mut app, 120, 24);
        assert_eq!(code_rows(&buf), 0);
        let text = text_rows(&buf, SHARE);
        assert!(
            text.iter()
                .any(|row| row.starts_with("No room here for a QR code")),
            "{text:#?}"
        );
        assert!(text.iter().any(|row| row.contains("482913")));
        assert!(layout.modal_rect.is_some());
        assert!(!layout.key_hits.is_empty());
    }
}
