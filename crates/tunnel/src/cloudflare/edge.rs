//! Cloudflare edge discovery: DNS SRV
//! (`_v2-origintunneld._tcp.argotunnel.com`) with a DNS-over-TLS
//! fallback through `1.1.1.1:853`. Mirrors the semantics of
//! `cloudflared/edgediscovery/allregions/discovery.go`.
//!
//! The result is a list of `EdgeAddr`s (resolved IPs + port 7844)
//! the caller can hand to `quic_dial::dial_any`. Order is shuffled
//! per-resolution so two adjacent processes don't pin the same
//! edge.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use hickory_resolver::TokioResolver;
use hickory_resolver::config::{GOOGLE, NameServerConfig, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::RData;
use tracing::warn;

use crate::Error;

/// SRV record we resolve to discover the v2 origintunneld pool.
pub const SRV_NAME: &str = "_v2-origintunneld._tcp.argotunnel.com";

/// Server name for the DoT fallback resolver.
pub const DOT_SERVER_NAME: &str = "cloudflare-dns.com";

/// DoT endpoint address (Cloudflare public resolver).
pub const DOT_SERVER_ADDR: &str = "1.1.1.1:853";

#[derive(Debug, Clone, Copy)]
pub struct EdgeAddr {
    pub ip: IpAddr,
    pub port: u16,
}

impl EdgeAddr {
    pub fn socket(&self) -> SocketAddr {
        SocketAddr::new(self.ip, self.port)
    }
}

/// How long the machine's own resolver gets before DNS over TLS is asked, and
/// how long one query of that gets: both have to fit, with a dial after them,
/// in the thirty-second start budget.
const SYSTEM_TIMEOUT: Duration = Duration::from_secs(8);
const DOT_TIMEOUT: Duration = Duration::from_secs(5);

/// One-shot discovery without caching. System resolver first; on
/// failure / empty answer, falls back to DoT via `1.1.1.1`.
pub async fn discover() -> Result<Vec<EdgeAddr>, Error> {
    let conf = std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    let primary =
        TokioResolver::builder_with_config(system_config(&conf), TokioRuntimeProvider::default())
            .build();
    let answer = match &primary {
        Ok(primary) => tokio::time::timeout(SYSTEM_TIMEOUT, resolve_srv(primary))
            .await
            .unwrap_or_else(|_| Err(Error::Discovery(format!("SRV {SRV_NAME}: timed out")))),
        Err(e) => Err(Error::Discovery(format!("system resolver: {e}"))),
    };
    match answer {
        Ok(edges) if !edges.is_empty() => return Ok(shuffled(&edges)),
        Ok(_) => warn!("system resolver returned zero edges; falling back to DoT"),
        Err(e) => warn!(error = %e, "system resolver SRV failed; falling back to DoT"),
    }

    let dot = build_dot_resolver()?;
    let edges = resolve_srv(&dot).await?;
    if edges.is_empty() {
        return Err(Error::Discovery(format!(
            "DoT fallback also returned no edges for {SRV_NAME}"
        )));
    }
    Ok(shuffled(&edges))
}

// ── Internals ─────────────────────────────────────────────────────────────────

/// The nameservers `/etc/resolv.conf` names: on a network that lets DNS out
/// only through its own resolver, the only ones that answer. The public
/// default when it names none.
///
/// ponytail: `nameserver` lines alone, by hand, rather than hickory's
/// `system-config` feature and the crate it brings: the two names looked up
/// are absolute, so `search` and `options` have nothing to say about them.
fn system_config(resolv_conf: &str) -> ResolverConfig {
    let servers: Vec<IpAddr> = resolv_conf
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            (words.next() == Some("nameserver")).then(|| words.next()?.parse().ok())?
        })
        .collect();
    if servers.is_empty() {
        // Not `ResolverConfig::default()`, which names no server at all.
        return ResolverConfig::udp_and_tcp(&GOOGLE);
    }
    let servers = servers.into_iter().map(NameServerConfig::udp_and_tcp);
    ResolverConfig::from_name_servers(servers.collect())
}

fn build_dot_resolver() -> Result<TokioResolver, Error> {
    let addr: SocketAddr = DOT_SERVER_ADDR
        .parse()
        .map_err(|e| Error::Discovery(format!("DoT addr parse: {e}")))?;
    let mut server = NameServerConfig::tls(addr.ip(), DOT_SERVER_NAME.into());
    for connection in &mut server.connections {
        connection.port = addr.port();
    }
    let cfg = ResolverConfig::from_name_servers(vec![server]);
    let mut builder = TokioResolver::builder_with_config(cfg, TokioRuntimeProvider::default());
    let opts = builder.options_mut();
    opts.timeout = DOT_TIMEOUT;
    opts.attempts = 1;
    // Mozilla's roots, which the rest of cctop's TLS already carries. Without
    // a store of its own hickory's default is an empty one unless one of its
    // root features is on, and then every DoT handshake fails to verify and
    // the fallback never answers — which is how it shipped on 0.24.
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let tls = rustls::ClientConfig::builder_with_provider(crate::crypto_provider().into())
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Discovery(format!("DoT TLS config: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    builder
        .with_tls_config(tls)
        .build()
        .map_err(|e| Error::Discovery(format!("DoT resolver: {e}")))
}

async fn resolve_srv(resolver: &TokioResolver) -> Result<Vec<EdgeAddr>, Error> {
    let srv = resolver
        .srv_lookup(SRV_NAME)
        .await
        .map_err(|e| Error::Discovery(format!("SRV {SRV_NAME}: {e}")))?;

    let mut edges = Vec::new();
    for rec in srv.answers() {
        let RData::SRV(rec) = &rec.data else {
            continue;
        };
        let target = rec.target.to_utf8();
        let target = target.trim_end_matches('.');
        let port = rec.port;
        match resolver.lookup_ip(target).await {
            Ok(ips) => {
                edges.extend(ips.iter().map(|ip| EdgeAddr { ip, port }));
            }
            Err(e) => warn!(target, error = %e, "IP resolution failed for SRV target"),
        }
    }
    Ok(edges)
}

/// The same edges, rotated by a random amount. `RandomState` is seeded per
/// process, which is all the randomness this needs.
fn shuffled(input: &[EdgeAddr]) -> Vec<EdgeAddr> {
    use std::hash::BuildHasher;
    let n = input.len().max(1);
    let offset = (std::collections::hash_map::RandomState::new().hash_one(n) as usize) % n;
    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&input[offset..]);
    out.extend_from_slice(&input[..offset]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn fake(ip: u8) -> EdgeAddr {
        EdgeAddr {
            ip: IpAddr::V4(Ipv4Addr::new(198, 41, 192, ip)),
            port: 7844,
        }
    }

    /// The machine's own resolver is the one asked, not a public one: some
    /// networks let no other DNS out.
    #[test]
    fn discovery_asks_the_nameservers_the_machine_uses() {
        let asked = |conf: &str| {
            let mut ips: Vec<String> = system_config(conf)
                .name_servers()
                .iter()
                .flat_map(|ns| {
                    ns.connections
                        .iter()
                        .map(|c| format!("{}:{}", ns.ip, c.port))
                })
                .collect();
            ips.dedup();
            ips
        };
        assert_eq!(
            asked("# made up\nsearch corp.example\nnameserver 192.0.2.53\noptions edns0\n"),
            ["192.0.2.53:53"]
        );
        assert!(!asked("").is_empty(), "no resolv.conf leaves no resolver");
    }

    #[test]
    fn shuffle_preserves_set() {
        let input: Vec<_> = (0..8).map(fake).collect();
        let out = shuffled(&input);
        assert_eq!(out.len(), input.len());
        let mut in_ips: Vec<_> = input.iter().map(|e| e.ip).collect();
        let mut out_ips: Vec<_> = out.iter().map(|e| e.ip).collect();
        in_ips.sort();
        out_ips.sort();
        assert_eq!(in_ips, out_ips);
    }
}
