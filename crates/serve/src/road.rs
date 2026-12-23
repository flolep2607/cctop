//! The road in from outside: the tunnel a server is reached through, kept up
//! for as long as the server is.
//!
//! A tunnel used to be part of starting: no tunnel, no server, and nobody to
//! try again. But the machine it matters most on is the one nobody is at — a
//! box that boots before its network does, a dashboard restoring the serve it
//! had — so the page comes up on loopback whatever happens, and a thread here
//! dials until the edge answers. It also notices a tunnel the edge has refused
//! for good, whose link would otherwise go on being handed out.
//!
//! What becomes of the links goes down a channel ([`super::Serving::news`]) to
//! whoever shows them.

use super::{Shared, share_host};
use cctop_core::tunnel::{self, Failed, Kind, Links, Tunnel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often a tunnel that is up is asked whether it still is.
#[cfg(not(test))]
const LOOK: Duration = Duration::from_secs(2);
#[cfg(test)]
const LOOK: Duration = Duration::from_millis(5);

/// How long to leave the edge alone after `failures` tries.
fn pause(failures: u32) -> Duration {
    match cfg!(test) {
        true => LOOK,
        false => tunnel::retry_delay(failures),
    }
}

/// A tunnel that is up, and the server its share hostnames land on — after
/// the tunnel, so it outlives the routes that point at it.
pub(crate) struct Up {
    tunnel: Tunnel,
    _front: Option<share_host::Front>,
}

type Slot = Arc<Mutex<Option<Up>>>;

fn lock(slot: &Slot) -> MutexGuard<'_, Option<Up>> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// How a tunnel to a port is opened, given up on when the flag goes false.
/// [`open`], except in a test.
pub(crate) type Open = Box<dyn Fn(u16, &AtomicBool) -> Result<Up, Failed> + Send>;

/// Open the account's tunnel to `port`, or a quick one.
pub(crate) fn open(port: u16, quick: bool, running: &AtomicBool) -> Result<Up, Failed> {
    if quick {
        return Ok(Up {
            tunnel: tunnel::start_while(running, port, tunnel::Want::Quick, None)?,
            _front: None,
        });
    }
    // The account's share hostnames land on a front of their own, which is up
    // before the tunnel can route anything to it. Only for a tunnel that may
    // be the account's: a quick one has no share hostname.
    let front = share_host::Front::start(Arc::new(tunnel::share_upstream))
        .map_err(|e| Failed::for_good(format!("no server for terminal shares: {e}")))?;
    Ok(Up {
        tunnel: tunnel::start_while(running, port, tunnel::Want::Auto, Some(front.port()))?,
        _front: Some(front),
    })
}

/// The links to hand out while `tunnel` is the way in, or while none is.
///
/// The origin is the tunnel's when there is one, since a link that names
/// loopback works only on the machine that made it — which is also why a
/// notification's link is built on it.
///
/// Behind Access, a token link goes on the token hostname — the dashboard's
/// own asks for a login first — and with public links off there is no token
/// link through the tunnel at all: the page's address is handed out bare, for
/// whoever can log in.
pub(crate) fn links(shared: &Shared, tunnel: Option<&Tunnel>) -> Links {
    let on = |origin: &str, token: &str| match token.is_empty() {
        true => format!("{origin}/"),
        false => format!("{origin}/?t={token}"),
    };
    let readonly = |origin: Option<&str>| match origin {
        Some(origin) if !shared.readonly.is_empty() => on(origin, &shared.readonly),
        _ => String::new(),
    };
    let Some(tunnel) = tunnel else {
        return Links {
            readonly: readonly(Some(&format!("http://127.0.0.1:{}", shared.port))),
            ..Links::default()
        };
    };
    let origin = match tunnel::access_settings() {
        Some(settings) if tunnel.kind == Kind::Account => settings.token_origin(&tunnel.url),
        Some(settings) => settings.public_links.then(|| tunnel.url.clone()),
        None => Some(tunnel.url.clone()),
    };
    Links {
        public: Some(match &origin {
            Some(origin) => on(origin, &shared.token),
            None => format!("{}/", tunnel.url),
        }),
        fallback: tunnel.fallback.clone(),
        readonly: readonly(origin.as_deref()),
        error: None,
    }
}

/// A server's tunnel, whatever state it is in. Dropping it unregisters.
pub(crate) struct Road {
    up: Slot,
    running: Arc<AtomicBool>,
    keeper: Option<JoinHandle<()>>,
}

impl Road {
    /// No tunnel, and none coming: `running` is the server's own flag.
    pub(crate) fn closed(running: Arc<AtomicBool>) -> Road {
        Road {
            up: Slot::default(),
            running,
            keeper: None,
        }
    }

    pub(crate) fn kind(&self) -> Option<Kind> {
        lock(&self.up).as_ref().map(|up| up.tunnel.kind)
    }

    /// Open the tunnel and keep it open, waiting for the first try alone.
    ///
    /// `None` when that try failed in a way another may not: the reason is
    /// told, and the trying goes on. An error only when it cannot help.
    pub(crate) fn keep(
        &mut self,
        shared: &Arc<Shared>,
        open: Open,
        tell: Sender<Links>,
    ) -> Result<Option<Links>, Failed> {
        let keeper = Keeper {
            shared: Arc::clone(shared),
            up: Arc::clone(&self.up),
            running: Arc::clone(&self.running),
            open,
            tell,
        };
        let first = match keeper.dial() {
            Ok(links) => Some(links),
            Err(e) if e.transient => {
                keeper.without(format!("No tunnel yet, still trying: {}", e.why));
                None
            }
            Err(e) => return Err(e),
        };
        self.keeper = std::thread::Builder::new()
            .name("cctop-tunnel-keeper".into())
            .spawn(move || keeper.hold())
            .ok();
        Ok(first)
    }

    /// What takes the tunnel down on the way out of the process, where no
    /// drop runs.
    pub(crate) fn closer(&self) -> impl FnOnce() + Send + use<> {
        let (up, running) = (Arc::clone(&self.up), Arc::clone(&self.running));
        move || close(&up, &running)
    }
}

/// The flag before the slot: a dial that lands meanwhile checks it with the
/// slot held, so no tunnel is left in a slot nobody will empty.
fn close(up: &Slot, running: &AtomicBool) {
    running.store(false, Ordering::SeqCst);
    let gone = lock(up).take();
    drop(gone);
}

impl Drop for Road {
    fn drop(&mut self) {
        close(&self.up, &self.running);
        // Waited for, since a dial in flight holds the account's lock and the
        // next serve wants it. It is let go of within a tenth of a second.
        if let Some(keeper) = self.keeper.take() {
            keeper.thread().unpark();
            let _ = keeper.join();
        }
    }
}

struct Keeper {
    shared: Arc<Shared>,
    up: Slot,
    running: Arc<AtomicBool>,
    open: Open,
    tell: Sender<Links>,
}

impl Keeper {
    /// One try, and the links that go with the tunnel it opened.
    fn dial(&self) -> Result<Links, Failed> {
        let up = (self.open)(self.shared.port, &self.running)?;
        let links = links(&self.shared, Some(&up.tunnel));
        // Only the account's own tunnel brings a sibling here: a quick
        // tunnel's hostname is on no account, and loopback is not the road a
        // sibling takes.
        if up.tunnel.kind == Kind::Account
            && let Some(account) = tunnel::account()
        {
            let _ = self.shared.peer_secret.set(account.token);
        }
        let mut slot = lock(&self.up);
        if !self.running.load(Ordering::SeqCst) {
            drop(slot);
            return Err(Failed::for_good("stopped".into()));
        }
        *slot = Some(up);
        drop(slot);
        self.relink(links.public.clone());
        Ok(links)
    }

    /// Send the webhook's readers to `public`, or to this machine.
    fn relink(&self, public: Option<String>) {
        if let Some(hook) = &self.shared.notify {
            hook.relink(public.unwrap_or_else(|| {
                let query = match self.shared.token.is_empty() {
                    true => String::new(),
                    false => format!("?t={}", self.shared.token),
                };
                format!("http://127.0.0.1:{}/{query}", self.shared.port)
            }));
        }
    }

    /// Say there is no tunnel, and why.
    fn without(&self, why: String) {
        self.relink(None);
        let _ = self.tell.send(Links {
            error: Some(why),
            ..links(&self.shared, None)
        });
    }

    /// Dial while there is no tunnel and watch the one there is, until the
    /// server stops or trying again could change nothing.
    fn hold(&self) {
        let mut failures = 1;
        loop {
            let state = lock(&self.up)
                .as_ref()
                .map(|up| (up.tunnel.alive(), up.tunnel.kind));
            match state {
                Some((true, _)) => {
                    if !self.wait(LOOK) {
                        return;
                    }
                    continue;
                }
                Some((false, kind)) => {
                    // Taken in a statement of its own, so the slot is not held
                    // while the tunnel goes.
                    let dead = lock(&self.up).take();
                    drop(dead);
                    if kind == Kind::Account {
                        return self.without(tunnel::REFUSED.to_string());
                    }
                    self.without("The quick tunnel is gone; opening another".to_string());
                }
                None => {}
            }
            if !self.wait(pause(failures)) {
                return;
            }
            match self.dial() {
                Ok(links) => {
                    failures = 1;
                    let _ = self.tell.send(links);
                }
                // Told once, when it began.
                Err(e) if e.transient => failures = failures.saturating_add(1),
                Err(e) if self.running.load(Ordering::SeqCst) => return self.without(e.why),
                Err(_) => return,
            }
        }
    }

    /// Whether the server is still up after `length`, which its stopping cuts
    /// short.
    fn wait(&self, length: Duration) -> bool {
        let until = Instant::now() + length;
        while self.running.load(Ordering::SeqCst) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            std::thread::park_timeout(left);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::mpsc::{Receiver, channel};

    /// A tunnel's live end that a test can declare dead.
    struct Switch(Arc<AtomicBool>);

    impl tunnel::Live for Switch {
        fn alive(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
        fn shutdown(self: Box<Self>) -> tunnel::BoxFuture<'static, ()> {
            Box::pin(async {})
        }
    }

    fn up(url: &str, kind: Kind, alive: &Arc<AtomicBool>) -> Result<Up, Failed> {
        Ok(Up {
            tunnel: Tunnel::fake(url, kind, Box::new(Switch(Arc::clone(alive)))),
            _front: None,
        })
    }

    fn offline() -> Result<Up, Failed> {
        Err(Failed {
            why: "no network".into(),
            transient: true,
        })
    }

    /// A road whose dials come out as `outcomes`, in order.
    fn road(outcomes: Vec<Result<Up, Failed>>) -> (Road, Option<Links>, Receiver<Links>) {
        let shared = Arc::new(crate::tests::shared("full", "view"));
        let left = Mutex::new(VecDeque::from(outcomes));
        let open: Open = Box::new(move |_, _| {
            let next = left.lock().unwrap().pop_front();
            next.unwrap_or_else(|| Err(Failed::for_good("nothing left to dial".into())))
        });
        let (tell, news) = channel();
        let mut road = Road::closed(Arc::new(AtomicBool::new(true)));
        let first = road.keep(&shared, open, tell).expect("worth another try");
        (road, first, news)
    }

    fn next(news: &Receiver<Links>) -> Links {
        news.recv_timeout(Duration::from_secs(5)).expect("news")
    }

    /// Offline at launch is a page on this machine and a tunnel later, not no
    /// server at all.
    #[test]
    fn a_tunnel_that_fails_at_launch_is_dialled_until_it_opens() {
        let alive = Arc::new(AtomicBool::new(true));
        let (_road, first, news) = road(vec![
            offline(),
            offline(),
            up("https://cctop.example.test", Kind::Account, &alive),
        ]);
        assert_eq!(first, None);
        let waiting = next(&news);
        assert!(waiting.error.unwrap().contains("no network"));
        assert_eq!(waiting.readonly, "http://127.0.0.1:7777/?t=view");
        let open = next(&news);
        assert_eq!(
            open.public.as_deref(),
            Some("https://cctop.example.test/?t=full")
        );
        assert_eq!(open.readonly, "https://cctop.example.test/?t=view");
        assert_eq!(open.error, None);
    }

    #[test]
    fn a_dead_quick_tunnel_is_replaced() {
        let (one, two) = (
            Arc::new(AtomicBool::new(true)),
            Arc::new(AtomicBool::new(true)),
        );
        let (_road, first, news) = road(vec![
            up("https://one.example.test", Kind::Quick, &one),
            up("https://two.example.test", Kind::Quick, &two),
        ]);
        assert!(first.unwrap().public.unwrap().contains("one"));
        one.store(false, Ordering::SeqCst);
        let lost = next(&news);
        assert!(lost.public.is_none() && lost.error.is_some());
        assert!(next(&news).public.unwrap().contains("two"));
    }

    /// The account's is let go of, lock and all, and says what to do: dialling
    /// it again would be refused again.
    #[test]
    fn a_dead_account_tunnel_is_let_go() {
        let alive = Arc::new(AtomicBool::new(true));
        let (road, _, news) = road(vec![up("https://a.example.test", Kind::Account, &alive)]);
        alive.store(false, Ordering::SeqCst);
        let lost = next(&news);
        assert_eq!(lost.error.as_deref(), Some(tunnel::REFUSED));
        assert_eq!(lost.public, None);
        assert_eq!(road.kind(), None);
        assert!(news.recv().is_err(), "it went on trying");
    }
}
