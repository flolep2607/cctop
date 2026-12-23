//! Just enough HTTP/1.1 to answer a browser, and no more.
//!
//! The surface cctop needs is three verbs' worth of nothing: `GET`, `HEAD`,
//! `POST`, a path, a query string, and a body in each direction. No routing
//! DSL, no middleware, no keep-alive negotiation. That is a few
//! hundred lines here against a web framework and its transitive tree in
//! `Cargo.toml` — the same bargain `mcp` took with JSON-RPC, for the
//! same reason: a monitoring tool people `cargo install` should not pull in a
//! runtime to draw a table.
//!
//! What it does take seriously is that this socket is the one part of cctop a
//! stranger can reach. Every read is bounded and deadlined, so neither a client
//! that sends a gigabyte of headers nor one that opens a connection and says
//! nothing can cost more than one thread and [`MAX_HEADER_BYTES`]:
//!
//! - the request line and headers are read into a fixed buffer, and a request
//!   that overruns it is answered `431` rather than grown into;
//! - the socket carries a read *and* a write timeout, so a peer that stops
//!   reading an SSE stream cannot pin the thread forever;
//! - a request body is read only when the request line said `POST` and only up
//!   to [`MAX_BODY_BYTES`], which is orders of magnitude more than the few
//!   fields an action route takes and still nothing a peer can grow.
//!
//! An action route is a `POST` with a JSON body, and both halves of that are
//! load-bearing rather than stylistic. A cross-origin form can be made to send
//! a `GET` or a `POST` of form-encoded data without the page ever seeing the
//! answer; it cannot set `Content-Type: application/json` without asking
//! permission first, and this server answers no preflight. So the pairing is
//! what stops a page in another tab from driving an agent on the strength of a
//! token it cannot read — see [`Request::wants_json`].
//!
//! What it does take seriously as well is how much a page costs to load, because
//! the road to it is often a tunnel to a phone. Three rules, applied here rather
//! than per route:
//!
//! - **Every text body is compressed** for a client that offers it. A body
//!   that is the same in every run of a build — the app page, rmux's terminal
//!   bundle — was compressed when cctop was built, to brotli and gzip, and is
//!   sent in the better of the two the client takes ([`Packed`]). A body built
//!   per request is gzipped per request; see [`gzip`] for why not brotli.
//! - **A file that never changes says so.** Names with a content hash in them
//!   are cached for a year; everything else that is fixed for a run carries an
//!   ETag, and a browser that already holds it is answered `304` with no body.
//! - **Anything else stays `no-store`.** Transcripts, prompts and the token
//!   are what most routes return, and a disk cache is not where they belong.
//!
//! ponytail: HTTP/1.0-style connection-per-request. Keep-alive would save a
//! handshake on a page that makes four requests and then holds one SSE stream
//! open for an hour, which is not a saving worth the state machine.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::OnceLock;
use std::time::Duration;

/// The most request line and headers that will be read before giving up.
///
/// A browser's `GET` with cookies and a long `User-Agent` lands under 4 KiB;
/// this is generous to that and still small enough that a malicious peer
/// buys nothing by filling it.
const MAX_HEADER_BYTES: usize = 16 * 1024;

/// The most request body that will be read before giving up.
///
/// An action body is a session id, a target and a line of prose. 64 KiB is
/// room for a prompt someone pasted a stack trace into, and a hard stop well
/// under what a thread can be made to hold.
const MAX_BODY_BYTES: usize = 64 * 1024;

/// The most an image posted to the paste route may be.
///
/// Its own limit because it is the one route whose body is not prose: a
/// screenshot of a wide display is a megabyte or two of PNG, half again as
/// much in base64, and the ordinary 64 KiB would refuse every one of them. Kept
/// to a size a thread can hold without thinking about it, and applied only to
/// this path — every other route keeps the small bound.
const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;

/// The path that carries images, and so the one that may be large.
const IMAGE_PATH: &str = "/api/act/image/";

/// The other one: a moved session's bytes, two MiB to a request and half as
/// much again in base64. Under the same bound as an image, which is no more
/// than an unauthenticated client could already make this server read — the
/// body is read before the signature is checked.
const MOVE_CHUNK_PATH: &str = "/api/move/chunk/";

/// How long a client has to finish sending its request line and headers.
///
/// Deliberately short. A connection that has been accepted but has not asked
/// for anything is either a port scan or a browser that changed its mind, and
/// both should release the thread quickly.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a single write may block before the connection is abandoned.
///
/// Long-lived SSE streams are the reason this exists: a phone that goes to
/// sleep with the dashboard open stops reading, its receive window closes, and
/// without a deadline the writing thread would block on `write` until the
/// process ends.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// A parsed request: a method, a path, and the query string as a map.
pub struct Request {
    pub method: String,
    /// Path with percent-escapes decoded and the query removed. Always begins
    /// with `/`; see [`Request::parse`] for what it refuses.
    pub path: String,
    pub query: HashMap<String, String>,
    /// The `POST` body, empty for every other method.
    pub body: Vec<u8>,
    /// Whether the body announced itself as JSON.
    ///
    /// Kept as a flag rather than the whole header map because it is the only
    /// header anything here routes on, and it is routed on for a security
    /// reason rather than a parsing one — see the module docs.
    json_content_type: bool,
    /// When the request finished parsing, so a response can say how long the
    /// answer took without every route threading a clock through.
    pub received: std::time::Instant,
    /// The `Cookie` header as it arrived, empty when there was none.
    ///
    /// Kept whole rather than parsed into a map: one cookie is ever read off
    /// it, and `;`-splitting at the request layer would hold a map nobody else
    /// asks anything of.
    cookie_header: String,
    /// The token an `Authorization: Bearer` header carried, empty when none
    /// did.
    ///
    /// A third way to present the same credential, for clients that are not a
    /// browser following a link — a script, curl, a status board — and it keeps
    /// the token out of the URL such a client logs and displays.
    bearer: String,
    /// Whether the client said it takes a gzip body.
    accepts_gzip: bool,
    /// Whether the client said it takes a brotli body. Browsers offer it over
    /// https; a plain-http page on the LAN usually gets gzip.
    accepts_br: bool,
    /// The `If-None-Match` header as it arrived, empty when there was none —
    /// the ETags a browser already holds a copy for.
    if_none_match: String,
    /// The query string as it arrived, undecoded, for the one route that
    /// forwards a request rather than answering it: the terminal relay.
    raw_query: String,
    /// Every header as it arrived, in order, bounded by [`MAX_HEADER_BYTES`].
    /// Only the terminal relay reads these — a WebSocket handshake has to be
    /// passed on whole or the far side refuses it.
    headers: Vec<(String, String)>,
}

impl Request {
    /// Read and parse one request from `stream`, or return why not.
    ///
    /// The error is a status code and a message, already in the shape the
    /// caller has to send back — a malformed request still deserves an answer,
    /// and deciding what that answer is belongs next to the parsing that
    /// rejected it.
    pub fn parse(stream: &TcpStream) -> Result<Request, (u16, &'static str)> {
        // Both directions, before the first read: the timeouts are the whole
        // defence against a peer that connects and then does nothing.
        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));

        // `take` is the bound that matters. Without it a peer that never sends
        // a blank line grows the buffer until the process dies, and a read
        // timeout would not save us — a slow trickle of bytes resets it. The
        // allowance covers a body as well, so the header half is bounded by
        // counting bytes as they are read rather than by the reader itself.
        let mut reader = BufReader::new(stream.take((MAX_HEADER_BYTES + MAX_IMAGE_BYTES) as u64));

        // The head is gathered here a line at a time — the bounds are ours —
        // and its grammar is `httparse`'s. Hand-splitting on whitespace and
        // `:` accepted what no client sends and a smuggler does: a header
        // name with a space in it, a line continued onto the next by leading
        // whitespace (obs-fold, which RFC 9112 says a server must refuse), a
        // line with no colon at all, silently skipped.
        let mut head = Vec::with_capacity(1024);
        if !matches!(reader.read_until(b'\n', &mut head), Ok(n) if n > 0) {
            return Err((400, "malformed request line"));
        }
        if head.len() > MAX_HEADER_BYTES {
            return Err((431, "request headers too large"));
        }
        // The request line on its own first, so a method this server does
        // not answer is refused before its headers are read. With no header
        // slots and nothing after the line, a valid line parses as partial.
        let method = {
            let mut none = [];
            let mut line = httparse::Request::new(&mut none);
            match (line.parse(&head), line.method) {
                (Ok(_), Some(method)) => method.to_string(),
                _ => return Err((400, "malformed request line")),
            }
        };
        if method != "GET" && method != "HEAD" && method != "POST" {
            return Err((405, "this server answers GET, HEAD and POST"));
        }

        // Headers are read to the blank line. They all have to leave the
        // socket, or a client that pipelines sees its next request answered
        // with the tail of this one's headers.
        let mut lines = 0;
        loop {
            let start = head.len();
            match reader.read_until(b'\n', &mut head) {
                // A client that closed without the blank line has still sent
                // all it is going to, and always has been answered: end the
                // head for it rather than calling it malformed.
                Ok(0) => {
                    if !head.ends_with(b"\n") {
                        head.extend_from_slice(b"\r\n");
                    }
                    head.extend_from_slice(b"\r\n");
                    break;
                }
                Ok(_) if head[start..].trim_ascii().is_empty() => break,
                Ok(_) => {
                    if head.len() > MAX_HEADER_BYTES {
                        return Err((431, "request headers too large"));
                    }
                    lines += 1;
                }
                // Hitting the `take` limit surfaces here: `431` rather than
                // `400`, since it is the size of the field, not the shape of
                // it, that we objected to.
                Err(_) => return Err((431, "request headers too large")),
            }
        }

        // Exactly as many slots as lines, so the count is bounded by the
        // bytes above rather than by a second, arbitrary limit.
        let mut slots = vec![httparse::EMPTY_HEADER; lines];
        let mut parsed = httparse::Request::new(&mut slots);
        match parsed.parse(&head) {
            Ok(httparse::Status::Complete(_)) => {}
            Err(httparse::Error::HeaderName | httparse::Error::HeaderValue) => {
                return Err((400, "malformed header"));
            }
            _ => return Err((400, "malformed request")),
        }
        let target = parsed.path.unwrap_or_default();

        let (raw_path, raw_query) = match target.split_once('?') {
            Some((p, q)) => (p, q),
            None => (target, ""),
        };
        let path = decode_path(raw_path);
        // Refused rather than normalised. Nothing here serves a file off disk,
        // so a `..` in a path is not a traversal — but it is also not a route
        // that exists, and a request shaped like an attack should be answered
        // like one rather than quietly rewritten into something that works.
        if !path.starts_with('/') || path.contains("..") || path.contains('\0') {
            return Err((400, "unacceptable path"));
        }

        let query = raw_query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((k, v)) => (percent_decode(k), percent_decode(v)),
                None => (percent_decode(pair), String::new()),
            })
            .collect();

        // Most headers are discarded: the token is a query parameter precisely
        // so that a link is the whole credential. A few are kept, because a
        // body cannot be read without knowing how long it is and must not be
        // trusted without knowing what it claims to be.
        let mut length: Option<usize> = None;
        let mut json_content_type = false;
        let mut cookie_header = String::new();
        let mut bearer = String::new();
        let mut accepts_gzip = false;
        let mut accepts_br = false;
        let mut if_none_match = String::new();
        let mut headers: Vec<(String, String)> = Vec::with_capacity(parsed.headers.len());
        for header in parsed.headers.iter() {
            // httparse lets a value carry any byte but control characters;
            // every header read here is ASCII, and one that is not UTF-8
            // is nothing a browser sends.
            let Ok(value) = std::str::from_utf8(header.value) else {
                return Err((400, "malformed header"));
            };
            let (name, value) = (header.name, value.trim());
            headers.push((name.to_string(), value.to_string()));
            if name.eq_ignore_ascii_case("content-length") {
                // A length that is not a number is not a length. Left
                // as `None` so the body reads as absent rather than as
                // whatever the digits before the junk happened to say.
                length = value.parse::<usize>().ok();
            } else if name.eq_ignore_ascii_case("content-type") {
                // `application/json; charset=utf-8` is the same claim as
                // `application/json`, and a browser sends either.
                json_content_type = value
                    .split(';')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .eq_ignore_ascii_case("application/json");
            } else if name.eq_ignore_ascii_case("cookie") {
                // A second credential channel: `?t=` opens the door
                // once and the page hands the cookie back, so a reload
                // — which has no query to present — still gets in.
                cookie_header = value.to_string();
            } else if name.eq_ignore_ascii_case("accept-encoding") {
                let offers = |wanted: &str| {
                    value.split(',').any(|coding| {
                        let mut parts = coding.split(';');
                        let name = parts.next().unwrap_or_default().trim();
                        // `gzip;q=0` is a refusal, not an offer.
                        let refused = parts.any(|p| {
                            let q = p.trim().replace(' ', "");
                            q.strip_prefix("q=")
                                .and_then(|q| q.parse::<f32>().ok())
                                .is_some_and(|q| q <= 0.0)
                        });
                        name.eq_ignore_ascii_case(wanted) && !refused
                    })
                };
                accepts_gzip = offers("gzip");
                accepts_br = offers("br");
            } else if name.eq_ignore_ascii_case("if-none-match") {
                if_none_match = value.to_string();
            } else if name.eq_ignore_ascii_case("authorization") {
                // Safe to honour on an action as well as a read: a page
                // on another origin can only send this header after a
                // CORS preflight, and an `OPTIONS` is answered 405.
                if let Some((scheme, token)) = value.split_once(' ')
                    && scheme.eq_ignore_ascii_case("bearer")
                {
                    bearer = token.trim().to_string();
                }
            }
        }

        // Only for the method that has one. A `Content-Length` on a `GET` is
        // either a mistake or an attempt at request smuggling, and reading the
        // bytes it names would make this server agree with the wrong one of two
        // hops about where the next request starts.
        let mut body = Vec::new();
        if method == "POST" {
            let want = length.ok_or((411, "a POST needs a Content-Length"))?;
            let cap = match path.starts_with(IMAGE_PATH) || path.starts_with(MOVE_CHUNK_PATH) {
                true => MAX_IMAGE_BYTES,
                false => MAX_BODY_BYTES,
            };
            if want > cap {
                return Err((413, "request body too large"));
            }
            body = vec![0u8; want];
            if reader.read_exact(&mut body).is_err() {
                return Err((400, "request body ended early"));
            }
        }

        Ok(Request {
            method,
            path,
            query,
            body,
            json_content_type,
            received: std::time::Instant::now(),
            cookie_header,
            bearer,
            accepts_gzip,
            accepts_br,
            if_none_match,
            raw_query: raw_query.to_string(),
            headers,
        })
    }

    /// Whether this is a `POST` whose body announced itself as JSON.
    ///
    /// The one guard that a route taking an action checks before anything else.
    /// See the module docs for why the content type is what makes a token in a
    /// URL safe to act on.
    pub fn wants_json(&self) -> bool {
        self.method == "POST" && self.json_content_type
    }

    /// The body parsed as a JSON object, or why it could not be.
    pub fn json(&self) -> Result<serde_json::Value, (u16, &'static str)> {
        let value: serde_json::Value =
            serde_json::from_slice(&self.body).map_err(|_| (400, "body is not JSON"))?;
        match value.is_object() {
            true => Ok(value),
            false => Err((400, "body is not a JSON object")),
        }
    }

    /// The `t` query parameter, which is where the access token lives.
    pub fn token(&self) -> &str {
        self.query.get("t").map_or("", String::as_str)
    }

    /// The `Authorization: Bearer` token, or empty.
    /// The query string as it arrived, undecoded.
    pub fn raw_query(&self) -> &str {
        &self.raw_query
    }

    /// Every header, in the order it arrived.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// The `Host` header, or empty.
    pub fn host(&self) -> &str {
        self.header("host")
    }

    /// The first header called `name`, any case, or empty.
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map_or("", |(_, v)| v.as_str())
    }

    /// Whether this asks to become a WebSocket.
    pub fn is_websocket(&self) -> bool {
        self.headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("upgrade") && v.eq_ignore_ascii_case("websocket"))
    }

    /// Whether a gzip body may be sent back.
    pub fn accepts_gzip(&self) -> bool {
        self.accepts_gzip
    }

    /// The best encoding this client takes, if it takes any.
    fn encoding(&self) -> Option<Encoding> {
        match (self.accepts_br, self.accepts_gzip) {
            (true, _) => Some(Encoding::Br),
            (false, true) => Some(Encoding::Gzip),
            (false, false) => None,
        }
    }

    /// Whether the browser already holds the representation tagged `etag`.
    ///
    /// Compared weakly, as RFC 9110 says `If-None-Match` is: a `W/` on either
    /// side is ignored. Every tag here is weak anyway — see [`Packed`].
    pub fn holds(&self, etag: &str) -> bool {
        let bare = |t: &str| t.trim().trim_start_matches("W/").to_string();
        let etag = bare(etag);
        self.if_none_match
            .split(',')
            .any(|t| t.trim() == "*" || bare(t) == etag)
    }

    pub fn bearer(&self) -> &str {
        &self.bearer
    }

    /// One cookie's value by name, or `None` — cookies arrive as one header
    /// of `name=value; name=value`, and only the access token is ever asked
    /// for, so it is picked out rather than the header being parsed into a map.
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookie_header
            .split(';')
            .filter_map(|pair| pair.trim().split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v)
    }
}

/// Decode a path's `%XX` escapes, leaving anything malformed as written.
///
/// A stray `%` in a path is far likelier to be a literal than a truncated
/// escape, and turning it into a replacement character would make the path fail
/// to match a route for a reason nobody could see. `+` is a plus here: only a
/// query string spells a space that way.
fn decode_path(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

/// Decode a query string's key or value: `+` is a space, as a form encodes
/// one, and the rest is [`decode_path`]. The `+`s go first, so a `%2B` is still
/// the plus it escaped.
fn percent_decode(s: &str) -> String {
    decode_path(&s.replace('+', " "))
}

/// Escape a path so it can be written into a request line as it stands.
///
/// The inverse of [`decode_path`], and needed wherever a decoded path is put
/// back on the wire: a raw CR or LF in it would end the request line and
/// start another one. Everything outside the unreserved set goes, so what is
/// written is a path and nothing else.
pub(crate) fn encode_path(path: &str) -> String {
    const UNRESERVED: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~')
        .remove(b'/');
    percent_encoding::utf8_percent_encode(path, UNRESERVED).to_string()
}

/// The reason phrase for the statuses this server actually sends.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        411 => "Length Required",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

/// Headers sent on every response, whatever it carries.
///
/// The page is entirely self-contained — its CSS and JS are inlined by the
/// build, and it fetches nothing — so the strictest possible policy costs
/// nothing and closes the gap where a session title, a branch name or a file
/// path from someone's transcript is rendered as markup.
///
/// `frame-ancestors 'none'` and `X-Content-Type-Options` are the pair that
/// matter beyond that: without them a page on another origin can frame this one
/// and read what it renders, or talk a browser into sniffing a JSON response as
/// something executable.
///
/// `frame-src 'self'` is the one thing these pages may frame: rmux's browser
/// terminal, served from this origin under `/term/` (see [`super::term`]) so
/// a session's terminal can sit inside its page. `share.rmux.io` answers with
/// `frame-ancestors 'none'`, which is why the copy is served here at all.
/// Nothing off this server can be framed.
///
/// Same-origin exceptions carry the installable-page furniture: `img-src
/// 'self'` for `/favicon.svg`, and `manifest-src 'self'` for
/// `/manifest.webmanifest`, which `default-src` does not cover. `worker-src
/// 'self'` is `/sw.js`, the one script the page registers rather than
/// inlines: Web Push wakes a service worker, not a page. `data:` stays
/// for images a transcript paste renders inline. `font-src data:` is the app
/// page's fonts, which are inlined into it as data URLs. None of them opens
/// anything off this server.
fn common_headers(out: &mut String) {
    out.push_str(
        "X-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; \
         style-src 'unsafe-inline'; \
         script-src 'unsafe-inline'; \
         img-src 'self' data:; \
         font-src data:; \
         manifest-src 'self'; \
         worker-src 'self'; \
         connect-src 'self'; \
         frame-src 'self'; \
         base-uri 'none'; \
         form-action 'none'; \
         frame-ancestors 'none'\r\n",
    );
}

/// The policy rmux's own frontend ships with, except that cctop's page may
/// frame it.
///
/// Copied from what `share.rmux.io` sends rather than loosened from cctop's:
/// the frontend needs `'wasm-unsafe-eval'` for its crypto module and
/// `connect-src ws: wss:` for the daemon's socket, which may be a tunnel host
/// no policy here could name in advance. `frame-ancestors 'self'` is the one
/// change, and the reason this route exists.
pub const TERM_POLICY: &str = "default-src 'none'; base-uri 'none'; object-src 'none'; \
     frame-ancestors 'self'; form-action 'none'; script-src 'self' 'wasm-unsafe-eval'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'none'; \
     connect-src 'self' ws: wss:; worker-src 'self'; manifest-src 'self'; \
     media-src 'none'; frame-src 'none'";

/// The `Cache-Control` of a response that must not be kept anywhere.
///
/// The default, because most routes return a transcript, a prompt or a page
/// with the token in it, and a browser's disk cache is not where those belong.
pub const NO_STORE: &str = "no-store";

/// For a file whose name changes whenever its bytes do: keep it a year and
/// never ask again. `private` because every route here is behind the token,
/// and a shared cache — the tunnel's CDN — that kept a copy would hand it to
/// requests the gate never saw.
pub const IMMUTABLE: &str = "private, max-age=31536000, immutable";

/// For a body that is fixed for a run but whose URL is not: the browser keeps
/// it and asks each time whether it is still current, which an ETag answers
/// with a `304` and no body. `private` for the same reason as [`IMMUTABLE`].
pub const REVALIDATE: &str = "private, no-cache";

/// A content coding a response can be sent in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Br,
    Gzip,
}

impl Encoding {
    fn header(self) -> &'static str {
        match self {
            Encoding::Br => "br",
            Encoding::Gzip => "gzip",
        }
    }
}

/// Whether a body of this type is worth compressing: text of every kind, and
/// WebAssembly, which shrinks to a quarter. Not images other than SVG, which
/// are compressed already.
fn compressible(content_type: &str) -> bool {
    let kind = content_type.split(';').next().unwrap_or_default().trim();
    kind.starts_with("text/")
        || matches!(
            kind,
            "application/json"
                | "application/javascript"
                | "application/wasm"
                | "application/manifest+json"
                | "image/svg+xml"
        )
}

/// Bodies smaller than this go out as they are: under a packet, compression
/// saves nothing a reader would notice and costs a header either way.
const COMPRESS_FROM: usize = 1024;

/// `body` gzipped at the default level, or `None` when that is not smaller.
///
/// The one compressor that runs while cctop serves, for bodies built per
/// request — every JSON route. Gzip rather than brotli: brotli's encoder was
/// about a megabyte of the binary, and on these bodies it saved little: a
/// real `/api/sessions` of 93 rows, 255 KB, is 32.5 KB gzipped and 30.5 KB at
/// the brotli quality this used (5). Two kilobytes a refresh is not worth a
/// megabyte that every install carries whether or not it ever serves a page.
/// The fixed bodies, where brotli's gain is paid for once at build time, still
/// get it: see [`Packed`].
fn gzip(body: &[u8]) -> Option<Vec<u8>> {
    let mut gz = flate2::write::GzEncoder::new(
        Vec::with_capacity(body.len() / 3),
        flate2::Compression::default(),
    );
    gz.write_all(body).ok()?;
    let out = gz.finish().ok()?;
    (out.len() < body.len()).then_some(out)
}

/// A body that is the same on every request — a page, a script, a picture —
/// named by an ETag, so a browser that holds it already is answered `304` and
/// no body.
///
/// The large ones are compressed when cctop is built (`build.rs`), and the
/// binary carries the brotli and the gzip copy rather than the file itself.
/// A client that takes neither — curl without `--compressed`, mostly — is sent
/// the gzip copy decoded, once per run and on first ask. Decoded rather than
/// embedded a third time because the raw files are 1.7 MB the binary would
/// carry for a client that hardly ever comes, and `flate2`, which decodes it,
/// is in the binary anyway for the event stream.
///
/// The ETag is weak (`W/`) because it names the content, not one encoding of
/// it: the gzip and the brotli copy are the same page, and a browser that
/// cached one may revalidate it against the other. A built body's tag is a
/// hash of its gzip copy, which is as much a function of the content as the
/// content's own hash is, and saves decoding it to find out.
pub struct Packed {
    etag: String,
    form: Form,
}

enum Form {
    /// Too small or of a type not worth compressing: sent as it is.
    Plain(&'static [u8]),
    Built {
        br: &'static [u8],
        gzip: &'static [u8],
        decoded: OnceLock<Vec<u8>>,
    },
}

/// The [`Packed`] form of a file `build.rs` compressed, named by its path in
/// this crate — `built!("src/assets/app/index.html")`. A file the build script
/// does not list is a compile error here, not a missing page at run time.
macro_rules! built {
    ($path:literal) => {
        $crate::http::Packed::built(
            include_bytes!(concat!(env!("OUT_DIR"), "/", $path, ".br")),
            include_bytes!(concat!(env!("OUT_DIR"), "/", $path, ".gz")),
        )
    };
}
pub(crate) use built;

impl Packed {
    /// A body sent as it is.
    pub fn plain(body: &'static [u8]) -> Packed {
        Packed {
            etag: etag_of(body),
            form: Form::Plain(body),
        }
    }

    /// A body the build compressed; see [`built!`].
    pub fn built(br: &'static [u8], gzip: &'static [u8]) -> Packed {
        Packed {
            etag: etag_of(gzip),
            form: Form::Built {
                br,
                gzip,
                decoded: OnceLock::new(),
            },
        }
    }

    /// The body as it was before any compression.
    pub fn decoded(&self) -> &[u8] {
        match &self.form {
            Form::Plain(body) => body,
            Form::Built { gzip, decoded, .. } => decoded.get_or_init(|| {
                let mut out = Vec::new();
                flate2::read::GzDecoder::new(*gzip)
                    .read_to_end(&mut out)
                    .expect("the build wrote valid gzip");
                out
            }),
        }
    }

    /// The body to send a client that takes `encoding`, and the coding it is
    /// in; `None` is the body as it is.
    fn for_client(&self, encoding: Option<Encoding>) -> (Option<Encoding>, &[u8]) {
        match (&self.form, encoding) {
            (Form::Built { br, .. }, Some(Encoding::Br)) => (Some(Encoding::Br), br),
            (Form::Built { gzip, .. }, Some(Encoding::Gzip)) => (Some(Encoding::Gzip), gzip),
            _ => (None, self.decoded()),
        }
    }

    /// The size before compression, for the log, without decoding the body:
    /// gzip's trailer ends with it, modulo 2³², which nothing here reaches.
    fn raw_len(&self) -> usize {
        match &self.form {
            Form::Plain(body) => body.len(),
            Form::Built { gzip, .. } => {
                let tail: [u8; 4] = gzip[gzip.len() - 4..].try_into().unwrap_or_default();
                u32::from_le_bytes(tail) as usize
            }
        }
    }
}

/// A weak ETag naming `body`. Not a security property — a tag only ever
/// decides whether to resend bytes the browser could ask for anyway — so a
/// fast 64-bit hash with the length beside it is plenty.
pub fn etag_of(body: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    body.hash(&mut h);
    format!("W/\"{:x}-{:016x}\"", body.len(), h.finish())
}

/// Everything a response says beyond its status and body. One struct rather
/// than another positional argument per header, because each route that grew
/// one used to grow a `respond_*` function to carry it.
struct Head<'a> {
    content_type: &'a str,
    cache: &'a str,
    etag: Option<&'a str>,
    encoding: Option<Encoding>,
    /// Whether the body depends on `Accept-Encoding`, which a cache has to be
    /// told or it hands a gzip body to a client that never offered gzip.
    vary: bool,
    extra: &'a str,
    policy: Option<&'a str>,
}

/// Write a complete response and let the connection close.
///
/// `HEAD` is answered with the headers a `GET` would have carried, length
/// included, and no body — which is what a browser preflighting a link expects,
/// and costs one branch here rather than a route that has to know about it.
pub fn respond(
    stream: &mut TcpStream,
    request: Option<&Request>,
    status: u16,
    content_type: &str,
    body: &[u8],
) {
    respond_extra(stream, request, status, content_type, body, "");
}

/// The type every JSON route answers with. The charset is said outright
/// because the body is always UTF-8 and the request parser's own check reads
/// the same parameter (see `Request::parse`).
pub const JSON: &str = "application/json; charset=utf-8";

/// A 200 with a JSON body that is already rendered — a snapshot's cached
/// table, a remote cctop's answer, a value just turned to text.
pub fn respond_json(stream: &mut TcpStream, request: &Request, body: &str) {
    respond(stream, Some(request), 200, JSON, body.as_bytes());
}

/// Render `value` as JSON and send it, or a 503 saying why it could not be.
///
/// A 503 rather than an empty 200, which the page would read as an answer.
pub fn json<T: serde::Serialize>(stream: &mut TcpStream, request: &Request, value: &T) {
    match serde_json::to_string(value) {
        Ok(body) => respond_json(stream, request, &body),
        Err(e) => respond_error(
            stream,
            Some(request),
            503,
            &format!("could not render that: {e}"),
        ),
    }
}

/// `respond`, plus headers the one route that needs them asks for — the
/// `Set-Cookie` a page sets on first open is the only one there is.
///
/// A text body worth compressing is compressed here, per request, for a
/// client that offers an encoding — every JSON route included, which on a
/// shared machine is a table of hundreds of rows.
pub fn respond_extra(
    stream: &mut TcpStream,
    request: Option<&Request>,
    status: u16,
    content_type: &str,
    body: &[u8],
    extra: &str,
) {
    respond_fresh(stream, request, status, content_type, body, extra, NO_STORE);
}

/// A body built for this request, compressed if it is worth it, under the
/// given `Cache-Control`.
fn respond_fresh(
    stream: &mut TcpStream,
    request: Option<&Request>,
    status: u16,
    content_type: &str,
    body: &[u8],
    extra: &str,
    cache: &str,
) {
    let worth = body.len() >= COMPRESS_FROM && compressible(content_type);
    let packed = (worth && request.is_some_and(Request::accepts_gzip))
        .then(|| gzip(body))
        .flatten();
    let head = Head {
        content_type,
        cache,
        etag: None,
        encoding: packed.as_ref().map(|_| Encoding::Gzip),
        vary: worth,
        extra,
        policy: None,
    };
    let sent = packed.as_deref().unwrap_or(body);
    write_response(stream, request, status, &head, sent, body.len());
}

/// A body built per request that is often the same as last time — a list
/// polled every few seconds. Tagged with a hash of its bytes and kept by the
/// browser under [`REVALIDATE`], so an unchanged answer goes back as a `304`
/// with no body and the page's `fetch` sees the copy it already had.
///
/// Only for routes whose answer may sit in a browser's cache: nothing from a
/// transcript.
pub fn respond_revalidated(
    stream: &mut TcpStream,
    request: &Request,
    content_type: &str,
    body: &[u8],
) {
    let etag = etag_of(body);
    respond_tagged(stream, request, content_type, &etag, body, REVALIDATE, "");
}

/// A body tagged like [`respond_revalidated`]'s but never kept: `no-store`, so
/// no cache holds it, and a `304` only for a client that remembered the tag
/// itself and sent it back in `If-None-Match`.
///
/// For the session table, which a page polls when its event stream is not
/// getting through. The table carries titles and prompts, so it stays out of
/// the browser's disk cache as every transcript-bearing route does; the page
/// holds the copy it already parsed, and an unchanged table costs it a `304`
/// rather than the whole body again. `etag` is the caller's, because what is
/// sent may be only the part of the table that moved.
///
/// `extra` is more headers, each ending in CRLF, sent on a `304` too.
pub fn respond_tagged_unkept(
    stream: &mut TcpStream,
    request: &Request,
    content_type: &str,
    etag: &str,
    body: &[u8],
    extra: &str,
) {
    respond_tagged(stream, request, content_type, etag, body, NO_STORE, extra);
}

fn respond_tagged(
    stream: &mut TcpStream,
    request: &Request,
    content_type: &str,
    etag: &str,
    body: &[u8],
    cache: &str,
    extra: &str,
) {
    if request.holds(etag) {
        return not_modified(stream, request, etag, cache, extra);
    }
    let worth = body.len() >= COMPRESS_FROM && compressible(content_type);
    let packed = (worth && request.accepts_gzip())
        .then(|| gzip(body))
        .flatten();
    let head = Head {
        content_type,
        cache,
        etag: Some(etag),
        encoding: packed.as_ref().map(|_| Encoding::Gzip),
        vary: worth,
        extra,
        policy: None,
    };
    let sent = packed.as_deref().unwrap_or(body);
    write_response(stream, Some(request), 200, &head, sent, body.len());
}

/// Send a [`Packed`] body: `304` to a browser that holds it, otherwise the
/// best encoding it takes, under `cache`. `policy` replaces the content policy
/// for the one set of files that is not cctop's own; `extra` carries the
/// `Set-Cookie` the app page sets, which a `304` sends too, since a reload
/// that revalidates is still the visit the cookie was minted for.
pub fn respond_packed(
    stream: &mut TcpStream,
    request: &Request,
    content_type: &str,
    packed: &Packed,
    cache: &str,
    extra: &str,
    policy: Option<&str>,
) {
    if request.holds(&packed.etag) {
        return not_modified(stream, request, &packed.etag, cache, extra);
    }
    let (encoding, sent) = packed.for_client(request.encoding());
    let head = Head {
        content_type,
        cache,
        etag: Some(&packed.etag),
        encoding,
        // A built body's bytes depend on what the client offered; a plain
        // one's never do, and saying otherwise only splits a cache.
        vary: matches!(packed.form, Form::Built { .. }),
        extra,
        policy,
    };
    write_response(stream, Some(request), 200, &head, sent, packed.raw_len());
}

/// A `304`: the browser's copy is current. It repeats the validators and the
/// cache policy, as RFC 9110 asks, so the stored copy's freshness is renewed.
fn not_modified(stream: &mut TcpStream, request: &Request, etag: &str, cache: &str, extra: &str) {
    let mut head = format!(
        "HTTP/1.1 304 Not Modified\r\n\
         Connection: close\r\n\
         Cache-Control: {cache}\r\n\
         ETag: {etag}\r\n\
         Vary: Accept-Encoding\r\n"
    );
    head.push_str(extra);
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.flush();
    cctop_core::elog::event(
        "http",
        "response",
        serde_json::json!({
            "method": request.method,
            "path": request.path,
            "status": 304,
            "bytes": 0,
            "ms": request.received.elapsed().as_millis() as u64,
        }),
    );
}

/// Put a response on the wire. `raw` is the body's size before encoding, for
/// the log, which wants to show what compression saved.
fn write_response(
    stream: &mut TcpStream,
    request: Option<&Request>,
    status: u16,
    head_of: &Head,
    body: &[u8],
    raw: usize,
) {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\n\
         Content-Type: {}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Cache-Control: {}\r\n",
        reason(status),
        head_of.content_type,
        body.len(),
        head_of.cache,
    );
    if let Some(etag) = head_of.etag {
        head.push_str(&format!("ETag: {etag}\r\n"));
    }
    if let Some(encoding) = head_of.encoding {
        head.push_str(&format!("Content-Encoding: {}\r\n", encoding.header()));
    }
    if head_of.vary {
        head.push_str("Vary: Accept-Encoding\r\n");
    }
    match head_of.policy {
        None => common_headers(&mut head),
        Some(policy) => {
            head.push_str("X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n");
            head.push_str("Content-Security-Policy: ");
            head.push_str(policy);
            head.push_str("\r\n");
        }
    }
    head.push_str(head_of.extra);
    head.push_str("\r\n");

    let head_only = request.is_some_and(|r| r.method == "HEAD");
    // One write where the platform allows it: a header block and a small body
    // in two syscalls arrive as two segments, and the browser paints the second
    // one a round trip later.
    let mut buf = head.into_bytes();
    if !head_only {
        buf.extend_from_slice(body);
    }
    let _ = stream.write_all(&buf);
    let _ = stream.flush();

    cctop_core::elog::event(
        "http",
        "response",
        match request {
            Some(r) => serde_json::json!({
                "method": r.method,
                "path": r.path,
                "status": status,
                "bytes": body.len(),
                "raw": raw,
                "ms": r.received.elapsed().as_millis() as u64,
            }),
            None => serde_json::json!({ "status": status, "bytes": body.len() }),
        },
    );
}

/// Send a plain-text error, the shape every refusal in the router takes.
pub fn respond_error(stream: &mut TcpStream, request: Option<&Request>, status: u16, msg: &str) {
    respond(
        stream,
        request,
        status,
        "text/plain; charset=utf-8",
        format!("{status} {}: {msg}\n", reason(status)).as_bytes(),
    );
}

/// An open `text/event-stream`, held for as long as the client keeps reading.
pub struct EventStream<'a> {
    sink: Sink<'a>,
}

/// Where an event stream's bytes go: straight to the socket, or through one
/// gzip stream that lives as long as the connection.
///
/// One stream rather than an encoded body per event, because the deflate
/// window is what pays: the second row of a session carries the same keys as
/// the first, and every event after the first is mostly keys and ids the
/// window has already seen. Each event ends in a sync flush, so the browser
/// decodes it the moment it lands rather than when the next one pushes it out.
enum Sink<'a> {
    Plain(&'a mut TcpStream),
    Gzip(flate2::write::GzEncoder<&'a mut TcpStream>),
}

impl Sink<'_> {
    /// Write `bytes` as one event and push it to the client.
    fn event(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match self {
            Sink::Plain(stream) => {
                stream.write_all(bytes)?;
                stream.flush()
            }
            // `flush` on the encoder is a sync flush followed by the socket's:
            // the deflate block is closed on a byte boundary, so everything
            // written so far is decodable on its own.
            Sink::Gzip(gz) => {
                gz.write_all(bytes)?;
                gz.flush()
            }
        }
    }
}

impl<'a> EventStream<'a> {
    /// Send the SSE preamble, or fail if the client has already gone.
    ///
    /// Gzip when the request offered it. Not brotli: a stream has to be
    /// flushed per event, and gzip's sync flush is the one every browser has
    /// decoded incrementally for as long as `EventSource` has existed.
    pub fn open(stream: &'a mut TcpStream, request: &Request) -> std::io::Result<EventStream<'a>> {
        let gzip = request.accepts_gzip();
        let mut head = String::from(
            "HTTP/1.1 200 OK\r\n\
             Content-Type: text/event-stream; charset=utf-8\r\n\
             Cache-Control: no-store\r\n\
             Connection: close\r\n\
             Vary: Accept-Encoding\r\n",
        );
        if gzip {
            head.push_str("Content-Encoding: gzip\r\n");
        }
        common_headers(&mut head);
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.flush()?;
        let sink = match gzip {
            true => Sink::Gzip(flate2::write::GzEncoder::new(
                stream,
                flate2::Compression::default(),
            )),
            false => Sink::Plain(stream),
        };
        Ok(EventStream { sink })
    }

    /// Send one named event carrying `data`.
    ///
    /// An error here means the client is gone — a phone that locked, a tab that
    /// closed — which is the ordinary way one of these ends rather than a
    /// fault, so the caller's job on `Err` is to return, not to report.
    pub fn send(&mut self, event: &str, data: &str) -> std::io::Result<()> {
        let mut frame = format!("event: {event}\n");
        // Every line of the payload needs its own `data:` prefix or the stream
        // desynchronises. JSON from `to_string` holds no newlines today, which
        // is exactly the kind of thing that stops being true quietly.
        for line in data.split('\n') {
            frame.push_str("data: ");
            frame.push_str(line);
            frame.push('\n');
        }
        frame.push('\n');
        // Both halves logged: a client that went away mid-stream is the
        // failure this stream exists to survive, and the send that failed is
        // the only record of when it happened.
        let sent = self.sink.event(frame.as_bytes());
        cctop_core::elog::event(
            "sse",
            "send",
            serde_json::json!({ "event": event, "bytes": frame.len(), "ok": sent.is_ok() }),
        );
        sent
    }

    /// Send a `ping` event: a few bytes that say the stream is still alive.
    ///
    /// Three readers want it. A proxy or a phone radio that drops an idle
    /// connection needs traffic to count the stream as alive; a browser that
    /// has gone away only surfaces as a write error once something is written
    /// at it; and the page needs to tell a quiet stream from a dead one. That
    /// last is why this is an event and not the comment it used to be: a
    /// comment never reaches `EventSource`, so a stream stalled behind a tunnel
    /// or a half-open connection looked, from the page, exactly like a table
    /// with nothing new in it — and its prompts stayed up long after they were
    /// answered. The data is not read; it is there because an event with an
    /// empty data buffer is never dispatched.
    pub fn ping(&mut self) -> std::io::Result<()> {
        self.sink.event(b"event: ping\ndata: 1\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decoding_handles_escapes_and_plus() {
        assert_eq!(percent_decode("/a%2Fb"), "/a/b");
        assert_eq!(percent_decode("hello+world"), "hello world");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
    }

    #[test]
    fn a_truncated_escape_stays_literal() {
        // The trailing `%2` cannot be an escape, and turning it into one would
        // silently change the path being asked for.
        assert_eq!(percent_decode("/x%2"), "/x%2");
        assert_eq!(decode_path("/x%2"), "/x%2");
    }

    /// `u8::from_str_radix` takes a leading sign, so a decoder built on it read
    /// `%+A` as the byte 0x0A. It is not an escape.
    #[test]
    fn a_signed_escape_is_not_an_escape() {
        assert_eq!(percent_decode("%+A"), "% A");
        assert_eq!(decode_path("/x%+A"), "/x%+A");
        assert_eq!(decode_path("/x%-1"), "/x%-1");
    }

    /// A path's `+` is a plus; only a query's is a space.
    #[test]
    fn plus_is_a_space_only_in_the_query() {
        assert_eq!(decode_path("/c++/a+b"), "/c++/a+b");
        assert_eq!(percent_decode("a+b"), "a b");
        assert_eq!(percent_decode("a%2Bb"), "a+b");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        use std::io::Write;
        client
            .write_all(b"GET /c++?q=a+b%2B HTTP/1.1\r\n\r\n")
            .unwrap();
        let req = Request::parse(&server).unwrap();
        assert_eq!(req.path, "/c++");
        assert_eq!(req.query.get("q").map(String::as_str), Some("a b+"));
    }

    #[test]
    fn every_status_the_router_sends_has_a_reason() {
        for status in [200, 400, 403, 404, 405, 409, 411, 413, 431, 503] {
            assert_ne!(reason(status), "Error", "status {status} has no reason");
        }
    }

    #[test]
    fn the_policy_forbids_loading_anything_off_the_network() {
        let mut headers = String::new();
        common_headers(&mut headers);
        assert!(headers.contains("default-src 'none'"));
        assert!(headers.contains("frame-ancestors 'none'"));
        assert!(headers.contains("nosniff"));
        // The two exceptions are the installable-page furniture, both pinned
        // to this origin: the favicon is an image and the manifest answers to
        // no other directive.
        assert!(headers.contains("img-src 'self'"));
        assert!(headers.contains("manifest-src 'self'"));
    }

    /// `Request::parse` over these bytes, sent by a client that then closes.
    fn parse_raw(raw: &[u8]) -> Result<Request, (u16, &'static str)> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        client.write_all(raw).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        Request::parse(&server)
    }

    /// A header name is a token: one with a space in it, or no colon at all, is
    /// refused rather than split wherever a colon happens to fall — the shape
    /// two hops disagree about is the shape request smuggling is made of.
    #[test]
    fn a_malformed_header_name_is_refused() {
        for raw in [
            &b"GET / HTTP/1.1\r\nBad Header: x\r\n\r\n"[..],
            b"GET / HTTP/1.1\r\nHost : x\r\n\r\n",
            b"GET / HTTP/1.1\r\nno colon here\r\n\r\n",
            b"GET / HTTP/1.1\r\n(paren): x\r\n\r\n",
        ] {
            let err = parse_raw(raw).err().map(|(status, _)| status);
            assert_eq!(err, Some(400), "{}", String::from_utf8_lossy(raw));
        }
        // And the well-formed neighbour is still read.
        let ok = parse_raw(b"GET / HTTP/1.1\r\nX-Fine-Header: x\r\n\r\n").unwrap();
        assert_eq!(ok.headers, [("X-Fine-Header".to_string(), "x".to_string())]);
    }

    /// RFC 9112 §5.2: a server must refuse a header continued onto the next
    /// line by leading whitespace, or quietly undo it. Refused, since a proxy
    /// in front that undid it differently would see another header than this.
    #[test]
    fn an_obs_fold_is_refused() {
        let raw = b"POST /api/act/x HTTP/1.1\r\n\
                    Content-Type: text/plain\r\n \
                    application/json\r\n\
                    Content-Length: 2\r\n\r\n{}";
        assert_eq!(parse_raw(raw).err().map(|(s, _)| s), Some(400));
        let tab = b"GET / HTTP/1.1\r\nX-A: one\r\n\ttwo\r\n\r\n";
        assert_eq!(parse_raw(tab).err().map(|(s, _)| s), Some(400));
    }

    /// The bounds the parser had before it was httparse's: a method it does
    /// not answer is refused before its headers are read, the head is capped,
    /// a POST needs a length, and a client that closes without the blank line
    /// is still answered.
    #[test]
    fn the_head_keeps_its_bounds() {
        assert_eq!(
            parse_raw(b"DELETE / HTTP/1.1\r\n\r\n")
                .err()
                .map(|(s, _)| s),
            Some(405)
        );
        assert_eq!(
            parse_raw(b"nonsense\r\n\r\n").err().map(|(s, _)| s),
            Some(400)
        );
        assert_eq!(parse_raw(b"").err().map(|(s, _)| s), Some(400));
        let mut huge = b"GET / HTTP/1.1\r\n".to_vec();
        for i in 0..MAX_HEADER_BYTES / 16 {
            huge.extend_from_slice(format!("X-Pad-{i:05}: aaaa\r\n").as_bytes());
        }
        huge.extend_from_slice(b"\r\n");
        assert_eq!(parse_raw(&huge).err().map(|(s, _)| s), Some(431));
        assert_eq!(
            parse_raw(b"POST /api/act/x HTTP/1.1\r\n\r\n")
                .err()
                .map(|(s, _)| s),
            Some(411)
        );
        let open = parse_raw(b"GET /x?a=1 HTTP/1.1\r\nCookie: k=v").unwrap();
        assert_eq!((open.path.as_str(), open.cookie("k")), ("/x", Some("v")));

        let post = parse_raw(
            b"POST /api/act/x HTTP/1.1\r\nContent-Type: application/json\r\n\
              Content-Length: 2\r\n\r\n{}",
        )
        .unwrap();
        assert!(post.wants_json());
        assert_eq!(post.body, b"{}");
    }

    /// The access cookie is one `name=value` among several — the lookup must
    /// take the one asked for and nothing that merely shares a prefix.
    #[test]
    fn a_cookie_is_read_by_name() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = std::net::TcpStream::connect(addr).unwrap();
        let (server, _) = listener.accept().unwrap();
        use std::io::Write;
        client
            .write_all(
                b"GET / HTTP/1.1\r\n\
                  Cookie: cctop_access_9999=other; cctop_access_7777=abc; theme=dark\r\n\
                  \r\n",
            )
            .unwrap();
        let req = Request::parse(&server).unwrap();
        assert_eq!(req.cookie("cctop_access_7777"), Some("abc"));
        assert_eq!(req.cookie("cctop_access_9999"), Some("other"));
        assert_eq!(req.cookie("cctop_access"), None);
        assert_eq!(req.cookie("theme"), Some("dark"));
        assert_eq!(req.cookie("absent"), None);
    }

    /// Every log line in the crate is built from `Request::path`, and the
    /// access token rides in the query of every request the page makes. So the
    /// path has to be the path and nothing else: the one field that gets
    /// written down must not be the one carrying the credential.
    #[test]
    fn the_path_a_request_logs_is_never_the_query_it_arrived_with() {
        let token = "0123456789abcdef0123456789abcdef";
        for target in [
            format!("/?t={token}"),
            format!("/api/config?t={token}"),
            format!("/term/1?a=1&t={token}"),
            format!("/rmux-ws/1/share?t={token}#frag"),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            use std::io::Write;
            client
                .write_all(format!("GET {target} HTTP/1.1\r\n\r\n").as_bytes())
                .unwrap();
            let request = Request::parse(&server).unwrap();
            assert!(
                !request.path.contains(token),
                "{target} logged as {}",
                request.path
            );
            assert!(
                !request.path.contains('?'),
                "{target} logged as {}",
                request.path
            );
            assert!(request.path.starts_with('/'), "{}", request.path);
        }
    }

    /// Prometheus sends `Authorization: Bearer <token>`; the scheme is
    /// case-insensitive by RFC 9110, and any other scheme is not a token.
    #[test]
    fn gzip_is_sent_only_to_a_client_that_offers_it() {
        let parse = |header: &str| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            use std::io::Write;
            client
                .write_all(format!("GET / HTTP/1.1\r\n{header}\r\n\r\n").as_bytes())
                .unwrap();
            Request::parse(&server).unwrap().accepts_gzip()
        };
        assert!(parse("Accept-Encoding: gzip, deflate, br"));
        assert!(parse("accept-encoding: br;q=1.0, GZIP;q=0.5"));
        assert!(!parse("Accept-Encoding: gzip;q=0, br"));
        assert!(!parse("Accept-Encoding: br"));
        assert!(!parse("X-Other: 1"));
    }

    #[test]
    fn a_bearer_token_is_read_from_the_authorization_header() {
        let parse = |header: &str| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            use std::io::Write;
            client
                .write_all(format!("GET /metrics HTTP/1.1\r\n{header}\r\n\r\n").as_bytes())
                .unwrap();
            Request::parse(&server).unwrap().bearer().to_string()
        };
        assert_eq!(parse("Authorization: Bearer abc123"), "abc123");
        assert_eq!(parse("authorization: bearer  abc123 "), "abc123");
        assert_eq!(parse("Authorization: Basic YWJjOmRlZg=="), "");
        assert_eq!(parse("X-Other: 1"), "");
    }

    /// A polled answer that has not changed goes back as a `304` with no
    /// body; one that has changed, in full with its new tag.
    #[test]
    fn an_unchanged_poll_is_answered_304() {
        let ask = |if_none_match: &str, body: &[u8]| -> String {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let extra = match if_none_match {
                "" => String::new(),
                tag => format!("If-None-Match: {tag}\r\n"),
            };
            client
                .write_all(format!("GET /api/tabs HTTP/1.1\r\n{extra}\r\n").as_bytes())
                .unwrap();
            let request = Request::parse(&server).unwrap();
            respond_revalidated(&mut server, &request, "application/json", body);
            drop(server);
            let mut raw = String::new();
            client.read_to_string(&mut raw).unwrap();
            raw
        };
        let first = ask("", br#"{"tabs":[]}"#);
        assert!(first.starts_with("HTTP/1.1 200 "), "{first}");
        assert!(
            first.contains("Cache-Control: private, no-cache\r\n"),
            "{first}"
        );
        let tag = first
            .lines()
            .find_map(|l| l.strip_prefix("ETag: "))
            .expect("an ETag")
            .to_string();
        let again = ask(&tag, br#"{"tabs":[]}"#);
        assert!(again.starts_with("HTTP/1.1 304 "), "{again}");
        assert!(again.ends_with("\r\n\r\n"), "a 304 has no body: {again}");
        // Weak and strong spellings of one tag are the same tag.
        let strong = tag.trim_start_matches("W/");
        assert!(ask(strong, br#"{"tabs":[]}"#).starts_with("HTTP/1.1 304 "));
        let moved = ask(&tag, br#"{"tabs":[{"name":"x"}]}"#);
        assert!(moved.starts_with("HTTP/1.1 200 "), "{moved}");
        assert!(moved.ends_with(r#"{"tabs":[{"name":"x"}]}"#), "{moved}");
    }

    /// What the build compressed is the file, byte for byte, in both codings
    /// — and what a client that takes neither is sent is the file too.
    #[test]
    fn every_built_body_decodes_to_its_source() {
        let built = [
            (
                "src/assets/app/index.html",
                built!("src/assets/app/index.html"),
            ),
            (
                "src/assets/rmux-share/index.html",
                built!("src/assets/rmux-share/index.html"),
            ),
            (
                "src/assets/rmux-share/_astro/index.D2bSaP4U.css",
                built!("src/assets/rmux-share/_astro/index.D2bSaP4U.css"),
            ),
            (
                "src/assets/rmux-share/_astro/index.astro_astro_type_script_index_0_lang.CdYCpIGm.js",
                built!(
                    "src/assets/rmux-share/_astro/index.astro_astro_type_script_index_0_lang.CdYCpIGm.js"
                ),
            ),
            (
                "src/assets/rmux-share/_astro/rmux_web_crypto_wasm_bg.C8R0tHIf.wasm",
                built!("src/assets/rmux-share/_astro/rmux_web_crypto_wasm_bg.C8R0tHIf.wasm"),
            ),
        ];
        for (path, packed) in built {
            let file =
                std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
            let Form::Built { br, gzip, .. } = &packed.form else {
                panic!("{path} is not built");
            };
            let mut plain = Vec::new();
            flate2::read::GzDecoder::new(*gzip)
                .read_to_end(&mut plain)
                .unwrap();
            assert!(plain == file, "{path}: the gzip copy is not the file");
            let mut plain = Vec::new();
            brotli_decompressor::Decompressor::new(*br, 4096)
                .read_to_end(&mut plain)
                .unwrap();
            assert!(plain == file, "{path}: the brotli copy is not the file");
            assert!(packed.decoded() == file, "{path}: the identity body");
            assert_eq!(packed.raw_len(), file.len(), "{path}");
            assert!(br.len() < gzip.len(), "{path}: brotli is not the smaller");
        }
    }

    #[test]
    fn brotli_is_preferred_and_a_zero_quality_is_a_refusal() {
        let parse = |header: &str| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (server, _) = listener.accept().unwrap();
            client
                .write_all(format!("GET / HTTP/1.1\r\n{header}\r\n\r\n").as_bytes())
                .unwrap();
            Request::parse(&server).unwrap().encoding()
        };
        assert_eq!(
            parse("Accept-Encoding: gzip, deflate, br, zstd"),
            Some(Encoding::Br)
        );
        assert_eq!(parse("Accept-Encoding: gzip, br;q=0"), Some(Encoding::Gzip));
        assert_eq!(parse("Accept-Encoding: gzip;q=0.0, br;q=0.000"), None);
        assert_eq!(parse("Accept-Encoding: identity"), None);
    }
}
