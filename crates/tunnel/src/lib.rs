//! Putting local ports on public URLs.
//!
//! cctop has two things to show to a phone: its own page (`cctop serve`) and a
//! terminal share from rmux. Both live on loopback, and a tunnel is what makes
//! them reachable from anywhere without opening a port. This crate is that
//! tunnel, behind an interface that does not say whose it is:
//!
//! - a [`Provider`] knows how to register with somebody's edge and hands back
//!   a live [`Tunnel`];
//! - [`Routes`] say which local port answers which public hostname, and can
//!   change while the tunnel is up — a daemon that restarts on another port
//!   moves its entry rather than costing a new registration.
//!
//! The two providers today are both Cloudflare's, in [`cloudflare`]: a quick
//! tunnel (`*.trycloudflare.com`, no account, a new name every run) and a named
//! tunnel on the user's own account (a stable hostname on their domain). A
//! provider from someone else implements the same trait and the callers above
//! do not change.
//!
//! # Where this came from
//!
//! The Cloudflare client began as `cloudflare-quick-tunnel` 0.3.1 by
//! lordmacu, which speaks the argotunnel protocol natively — QUIC to the edge
//! and Cap'n Proto RPC over it — so that nobody has to install `cloudflared`
//! and scrape a URL off its stderr. cctop carried it as a `[patch]` to fix
//! WebSockets, which reached the repository's own builds and not
//! `cargo install cctop`. It is a crate of the workspace now so that the fix,
//! named tunnels and host routing reach everyone; see `CHANGELOG.md`.

// Cap'n Proto-generated bindings. Shipped pre-generated under `src/proto_gen/`
// so building needs no `capnp` toolchain. They live at the crate root because
// the generator emits absolute `crate::<schema>_capnp::…` paths between
// schemas — hoisting them keeps the output usable verbatim.
//
// Regenerate them with `tools/regen-capnp.sh` after changing `schemas/` or
// the `capnp` runtime version; it pins the matching capnpc-rust and has a
// `--check` mode. (Upstream's changelog names `scripts/regen-schemas.sh`,
// which did not come over with the crate.)
#[allow(
    clippy::all,
    unused,
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    unused_qualifications,
    unsafe_op_in_unsafe_fn
)]
mod tunnelrpc_capnp {
    include!("proto_gen/tunnelrpc_capnp.rs");
}
#[allow(
    clippy::all,
    unused,
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    unused_qualifications,
    unsafe_op_in_unsafe_fn
)]
mod quic_metadata_protocol_capnp {
    include!("proto_gen/quic_metadata_protocol_capnp.rs");
}

pub mod cloudflare;
mod error;
mod routes;

use std::future::Future;
use std::pin::Pin;

pub use error::Error;
pub use routes::Routes;

/// The cryptography every TLS connection cctop makes itself is built on: ring.
///
/// rustls has deprecated its ring provider since 0.23.48, for having no
/// post-quantum key exchange. It is kept because the replacement, aws-lc-rs, is
/// a large C and assembly build that both musl releases would have to
/// cross-compile, and because ring stays in the tree regardless: core checks
/// signatures and draws its nonces with it. The one `allow` is here, so moving
/// to another provider is a change to this function and the `ureq` requirement
/// in the workspace manifest.
#[allow(deprecated)]
pub fn crypto_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// A boxed future, so [`Provider`] stays usable as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Something that can register a tunnel and carry requests over it.
///
/// One method, because registering is the only thing a caller asks of a
/// provider: everything after that — which hostname goes where, shutting down
/// — is the [`Tunnel`]'s, and the same for every provider.
pub trait Provider: Send + Sync {
    /// What to call this tunnel in a sentence: "a quick tunnel",
    /// "your Cloudflare tunnel". Never carries a credential.
    fn describe(&self) -> String;

    /// Register, and start sending each request to the port [`Routes`] names
    /// for its hostname. Resolves once the public URL answers, so the URL is
    /// never handed out before it works.
    fn open(&self, routes: Routes) -> BoxFuture<'_, Result<Tunnel, Error>>;
}

/// What a provider keeps running behind a [`Tunnel`].
pub trait Live: Send {
    /// Whether the tunnel can still carry a request, now or once a lost
    /// connection is back. False only when it has given up for good.
    fn alive(&self) -> bool;

    /// Stop carrying requests and tell the edge, waiting for it no longer than
    /// the provider thinks reasonable.
    ///
    /// The stop is signalled before this returns, and the future only waits
    /// for it to finish: [`Tunnel`]'s `Drop` cannot await, so it calls this and
    /// drops the future, and that must still stop the tunnel.
    fn shutdown(self: Box<Self>) -> BoxFuture<'static, ()>;
}

/// A registered tunnel, reachable at [`url`](Tunnel::url) until it is shut
/// down or dropped.
pub struct Tunnel {
    url: String,
    routes: Routes,
    live: Option<Box<dyn Live>>,
}

impl Tunnel {
    /// For providers: the tunnel `live` keeps running, reached at `url`.
    pub fn new(url: String, routes: Routes, live: Box<dyn Live>) -> Tunnel {
        Tunnel {
            url,
            routes,
            live: Some(live),
        }
    }

    /// The `https://` origin of the primary route, with no trailing slash.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The hostname [`url`](Tunnel::url) names.
    pub fn hostname(&self) -> &str {
        self.url.strip_prefix("https://").unwrap_or(&self.url)
    }

    /// Where requests go. Shared with the running tunnel: an entry added here
    /// is answered by the next request for it.
    pub fn routes(&self) -> &Routes {
        &self.routes
    }

    /// Whether the tunnel is still up or trying to be: false once the edge
    /// has refused it for good, and its URL will not answer again.
    pub fn alive(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.alive())
    }

    /// Unregister and wait for it.
    pub async fn shutdown(mut self) {
        if let Some(live) = self.live.take() {
            live.shutdown().await;
        }
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        // Dropping without `shutdown` signals the provider's tasks, which
        // unregister on their own runtime — if it lives long enough to run
        // them. A caller about to drop that runtime has to `shutdown` first,
        // or the edge goes on routing here until it times the connection out.
        if let Some(live) = self.live.take() {
            drop(live.shutdown());
        }
    }
}
