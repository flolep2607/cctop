//! Watching an agent's terminal from inside cctop.
//!
//! The [`shim`](crate::shim) already owns the pty of anything started with
//! `cctop run`, so it can hand out a copy of everything the agent draws. This is
//! the other end: connect, rebuild the screen from the replay, and keep feeding
//! the parser as the agent paints. Keystrokes travel back up the same socket,
//! which is the path [`inject`](crate::inject) has always used.
//!
//! A watcher also tells the shim how much room it has, so the agent can be sized
//! to fit rather than shown cropped — see [`frame`] for why that needs a wire
//! format, and [`shim`](crate::shim) for how the sizes of several watchers are
//! reconciled into the one size a pty can have.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::io::Write;
use std::time::Instant;

/// What an agent says about itself that never reaches its screen.
///
/// A terminal's job is mostly the picture, and [`vt100`] keeps that. But some of
/// what an agent writes is addressed to the terminal rather than drawn by it —
/// the bell it rings when it is blocked, the notification it asks to be raised —
/// and a parser with nowhere to put those simply drops them. That is the state
/// cctop was in: every terminal *outside* it lights up when an agent rings, and
/// the one place built to watch agents was the one place that did not notice.
///
/// This is the collector. It holds a signal until something answers it, because
/// the whole point of a bell is that it survives you being away from the screen.
#[derive(Debug, Default)]
pub struct Signals {
    /// When the agent last asked to be noticed, until that is answered.
    rang: Option<Instant>,
    /// The message from a notification sequence, when it carried one. The bell
    /// on its own says only "look at me"; OSC 9 says what about.
    note: Option<String>,
    /// Whether the agent asked to be sent keys that have no legacy encoding.
    extended_keys: bool,
    /// The last window title the agent set (OSC 0 or 2). Several agents put
    /// their state there — Claude Code's title starts with its spinner while
    /// a turn runs — and the detection manifests read it; see
    /// [`crate::detect`].
    title: String,
    /// The last OSC 9 payload after `9;`, which is a progress report when it
    /// starts `4;` — `4;3;` indeterminate, `4;0;` cleared. Kept as sent, the
    /// shape the manifests match.
    progress: String,
}

impl Signals {
    /// When the agent last rang, if nothing has answered it yet.
    pub fn rang(&self) -> Option<Instant> {
        self.rang
    }

    /// The last window title the agent set, or `""`.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The last OSC 9 payload, or `""`.
    pub fn progress(&self) -> &str {
        &self.progress
    }

    fn ring(&mut self, note: Option<String>) {
        self.rang = Some(Instant::now());
        // A bell arriving after a notification must not blank its text: the two
        // are usually the same event announced twice, and the words are the half
        // worth keeping.
        if note.is_some() {
            self.note = note;
        }
    }
}

/// Text of a notification sequence, when `params` are one.
///
/// Two shapes, both of which an agent may send: `OSC 9 ; text` (iTerm2, Ghostty,
/// kitty, Windows Terminal) and `OSC 777 ; notify ; title ; body` (urxvt, which
/// several harnesses copy).
///
/// `OSC 9` is also ConEmu's progress-bar sequence — `OSC 9 ; 4 ; state ; pct` —
/// which an agent sends on every tick of a running turn. vt100 splits an OSC on
/// its semicolons, so progress arrives here as three or more parameters and a
/// notification as exactly two; matching the shape is what keeps a progress bar
/// from ringing the bell a hundred times a turn.
/// An OSC string the agent sent, as text fit to match against: control
/// characters dropped and the length bounded, since a title is whatever the
/// model last wrote into it. herdr bounds it at the same 256 characters.
fn osc_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(256)
        .collect()
}

fn notification(params: &[&[u8]]) -> Option<String> {
    let text = match params {
        [b"9", text] => text,
        [b"777", b"notify", title] => title,
        // Title and body: the title alone is what fits a status line, and the
        // body is usually the same sentence at greater length.
        [b"777", b"notify", title, _body] => title,
        _ => return None,
    };
    Some(String::from_utf8_lossy(text).trim().to_string())
        .filter(|text| !text.is_empty())
        .map(|text| text.chars().filter(|c| !c.is_control()).collect())
}

impl vt100::Callbacks for Signals {
    fn audible_bell(&mut self, _: &mut vt100::Screen) {
        self.ring(None);
    }

    /// A terminal with the bell turned off draws it instead, and an agent that
    /// asked for one meant the other: both are "look at me".
    fn visual_bell(&mut self, _: &mut vt100::Screen) {
        self.ring(None);
    }

    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        if let [b"9", rest @ ..] = params {
            // vt100 split the payload on its semicolons; put them back.
            self.progress = osc_text(&rest.join(&b';'));
        }
        if let Some(note) = notification(params) {
            self.ring(Some(note));
        }
    }

    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.title = osc_text(title);
    }

    /// The agent asked the terminal to copy — Claude Code's copy writes
    /// `OSC 52 ; c ; <data>` — and a pane's output is repainted here as cells
    /// rather than forwarded, so this callback is the only terminal the
    /// request ever reaches. Honour it on the pane's behalf.
    ///
    /// The selection half (`ty` — `c`, `s`, `p`, …) names which X selection to
    /// fill; every helper the copy shells out to writes the one clipboard, so
    /// it is ignored rather than mapped. The read direction —
    /// `paste_from_clipboard` — stays a no-op: answering it means writing the
    /// reply back down the pty, which is plumbing this callback is layers
    /// away from.
    fn copy_to_clipboard(&mut self, _: &mut vt100::Screen, _ty: &[u8], data: &[u8]) {
        let Some(text) = std::str::from_utf8(data)
            .ok()
            .and_then(crate::util::b64_decode)
            .and_then(|bytes| String::from_utf8(bytes).ok())
        else {
            return;
        };
        // A helper can block, and the no-helper fallback writes the sequence
        // onward to the real terminal's stdout — neither belongs on the
        // thread that is mid-parse of the pane's output.
        std::thread::spawn(move || crate::clipboard::copy_to_clipboard(&text));
    }

    /// Watch for the agent turning on a keyboard protocol.
    ///
    /// Two of them, and the harnesses do not agree: Codex pushes the kitty
    /// protocol (`CSI > 7 u`) and switches xterm's `modifyOtherKeys` off, while
    /// Claude Code turns on both (`CSI > 1 u` and `CSI > 4 ; 2 m`). Either one
    /// is the answer to the same question — whether this agent will read a key
    /// that plain ASCII cannot spell, which is what Shift+Enter is.
    ///
    /// Sticky, and deliberately so: an agent asks once at startup, and a pane
    /// attached later would otherwise never learn it.
    fn unhandled_csi(
        &mut self,
        _: &mut vt100::Screen,
        i1: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        let param = |i: usize| params.get(i).and_then(|p| p.first()).copied().unwrap_or(0);
        self.extended_keys |= match (i1, c) {
            // Pushing no flags at all is the protocol being turned off.
            (Some(b'>'), 'u') => param(0) > 0,
            (Some(b'>'), 'm') => param(0) == 4 && param(1) > 0,
            _ => false,
        };
    }
}

/// Lines of the agent's output cctop keeps behind the top of a pane.
///
/// Only ever scrolled by a pane with no multiplexer behind it: under rmux the
/// wheel goes to rmux, whose history is both deeper and cheaper. This one is not
/// cheap — every row is a full-width array of 32-byte cells, so a pane that has
/// scrolled this far has ~20MB behind it at a normal width. Enough to find what
/// just went past, which is what the wheel is reached for, and short of the cost
/// of keeping a session's whole life in memory when the transcript already has
/// it.
const SCROLLBACK: usize = 5_000;

/// Lines one notch of the wheel moves, matching what terminals themselves send
/// for a notch when an application is not reading the mouse.
const WHEEL_LINES: usize = 3;

/// A paste may be much larger than an ordinary key frame. Keep each write
/// comfortably below the wire format's one-megabyte safety limit, without
/// degrading it into the one-frame-per-character path used for keystrokes.
const PASTE_CHUNK: usize = 64 * 1024;

/// The wire format an attached connection speaks: `[kind][len: u32 BE][payload]`.
///
/// Both directions carry two kinds of message, and one of them is raw keystrokes
/// — which can be any byte at all, including newlines and escapes. That leaves
/// nothing a control message could use as a delimiter, so the stream is framed
/// rather than the line protocol the handshake started out as.
pub mod frame {
    /// Shim → watcher: bytes the pty produced.
    pub const OUTPUT: u8 = b'o';
    /// Shim → watcher: the size the pty now has, as `"<cols> <rows>"`.
    pub const SIZE: u8 = b's';
    /// Watcher → shim: bytes to type into the pty.
    pub const KEYS: u8 = b'k';
    /// Watcher → shim: the size this watcher can display, as `"<cols> <rows>"`.
    pub const RESIZE: u8 = b'r';

    /// Frames are pty chunks and keystrokes, both far below this. The cap exists
    /// so a desynchronised stream fails fast instead of trying to allocate
    /// whatever four bytes of misread payload happen to say.
    const MAX_FRAME: usize = 1 << 20;

    const HEADER: usize = 1 + 4;

    pub fn encode(kind: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + payload.len());
        out.push(kind);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    /// A `SIZE` or `RESIZE` frame.
    pub fn size(kind: u8, cols: u16, rows: u16) -> Vec<u8> {
        encode(kind, format!("{cols} {rows}").as_bytes())
    }

    /// The `(cols, rows)` in a size frame's payload, if it is one.
    pub fn parse_size(payload: &[u8]) -> Option<(u16, u16)> {
        let text = std::str::from_utf8(payload).ok()?;
        let (cols, rows) = text.trim().split_once(' ')?;
        let (cols, rows) = (cols.parse().ok()?, rows.parse().ok()?);
        (cols > 0 && rows > 0).then_some((cols, rows))
    }

    /// Reassembles frames from a byte stream that splits them anywhere.
    #[derive(Default)]
    pub struct Decoder {
        buf: Vec<u8>,
        /// A length past [`MAX_FRAME`] means the stream is no longer frame
        /// aligned, and no later byte can put it back — so stop rather than
        /// hand up payloads cut from the middle of other frames.
        lost: bool,
    }

    impl Decoder {
        pub fn push(&mut self, bytes: &[u8]) {
            self.buf.extend_from_slice(bytes);
        }

        /// The next complete frame as `(kind, payload)`.
        ///
        /// Not `Iterator::next`: `None` means "not yet", and the same decoder
        /// is asked again once more bytes have been pushed.
        #[allow(clippy::should_implement_trait)]
        pub fn next(&mut self) -> Option<(u8, Vec<u8>)> {
            if self.lost || self.buf.len() < HEADER {
                return None;
            }
            let len = u32::from_be_bytes(self.buf[1..HEADER].try_into().ok()?) as usize;
            if len > MAX_FRAME {
                self.lost = true;
                return None;
            }
            if self.buf.len() < HEADER + len {
                return None;
            }
            let kind = self.buf[0];
            let payload = self.buf[HEADER..HEADER + len].to_vec();
            self.buf.drain(..HEADER + len);
            Some((kind, payload))
        }
    }
}

/// The size to give a vt100 screen for `rows`×`cols`: never under 2×2.
///
/// vt100 0.16 panics below that. A line that wraps in a single row counts its
/// way to row -1, and a wide character never fits a single column. A row or a
/// column too many is only never drawn.
pub fn screen_size(rows: u16, cols: u16) -> (u16, u16) {
    (rows.max(2), cols.max(2))
}

/// Resize `parser`'s screen, which must never be done with `set_size` alone.
///
/// vt100 0.16 cuts a row without looking at what it cut: a double-width
/// character across the new edge keeps its left half with no right half behind
/// it, and the next byte that erases or overwrites that cell panics — on the
/// thread that draws. So the orphans are blanked here, with an insert at the
/// last column, whose own trim does what the resize forgot. (vt100 0.17 fixes
/// this, but tui-term still pins 0.16.)
///
/// The screen is swapped into a parser of its own for that: the live one may be
/// halfway through a sequence the agent is still sending, and the callbacks must
/// not hear from us.
///
/// ponytail: in origin mode the cursor cannot leave the scroll region, so an
/// orphan on a row outside it is missed. Nothing cctop hosts draws that way.
pub fn resize_screen<CB: vt100::Callbacks>(parser: &mut vt100::Parser<CB>, rows: u16, cols: u16) {
    let (rows, cols) = screen_size(rows, cols);
    let shrinks = cols < parser.screen().size().1;
    parser.screen_mut().set_size(rows, cols);
    if !shrinks {
        return;
    }
    let scrollback = parser.screen().scrollback();
    let mut scratch = vt100::Parser::new(1, 1, 0);
    std::mem::swap(parser.screen_mut(), scratch.screen_mut());
    // Both screens were cut, so both are walked, ending on the one in use.
    let toggles: [&[u8]; 2] = match scratch.screen().alternate_screen() {
        true => [b"\x1b[?47l", b"\x1b[?47h"],
        false => [b"\x1b[?47h", b"\x1b[?47l"],
    };
    for toggle in toggles {
        scratch.process(toggle);
        scratch.screen_mut().set_scrollback(0);
        let orphans: Vec<u16> = (0..rows)
            .filter(|row| {
                let edge = scratch.screen().cell(*row, cols - 1);
                edge.is_some_and(vt100::Cell::is_wide)
            })
            .collect();
        if orphans.is_empty() {
            continue;
        }
        let (row, col) = scratch.screen().cursor_position();
        // Where "row 1" is: the top of the scroll region in origin mode.
        scratch.process(b"\x1b[H");
        let top = scratch.screen().cursor_position().0;
        for orphan in orphans.into_iter().filter(|row| *row >= top) {
            scratch.process(format!("\x1b[{};{cols}H\x1b[@", orphan - top + 1).as_bytes());
        }
        let row = row.saturating_sub(top) + 1;
        scratch.process(format!("\x1b[{row};{}H", col + 1).as_bytes());
    }
    scratch.screen_mut().set_scrollback(scrollback);
    std::mem::swap(parser.screen_mut(), scratch.screen_mut());
}

/// Input held for an agent that is not reading, beyond which more is refused.
/// Far past anything typed; a paste is taken whole or not at all, so one paste
/// may go over.
const UNSENT_MAX: usize = 1 << 20;

/// The shim's socket, written without ever waiting for it.
///
/// Per call rather than `O_NONBLOCK`, which belongs to the open file and so
/// would also turn the reader thread's blocking read into a busy loop.
struct NoWait(std::os::unix::net::UnixStream);

impl Write for NoWait {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        use std::os::fd::AsRawFd;
        // SAFETY: `buf` is valid for its length and the socket is open.
        let sent = unsafe {
            libc::send(
                self.0.as_raw_fd(),
                buf.as_ptr().cast(),
                buf.len(),
                libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
            )
        };
        usize::try_from(sent).map_err(|_| std::io::Error::last_os_error())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// One thing the shim said, kept in order so a resize is applied to the parser
/// before the redraw the agent sent in response to it.
enum Event {
    Output(Vec<u8>),
    Size(u16, u16),
}

/// A live connection to the shim driving one agent.
pub struct Attach {
    input: Box<dyn Write + Send>,
    /// What the shim had no room for yet, oldest first. An agent that has
    /// stopped reading its terminal fills the pty and then the socket, and a
    /// blocking write there stopped the whole dashboard with it — so what does
    /// not fit waits here, and [`Attach::pump`] offers it again.
    unsent: Vec<u8>,
    /// Input was dropped because `unsent` was full, until someone is told.
    refused: bool,
    /// Closes the connection from both ends when the watcher goes away.
    ///
    /// Dropping the writer is not enough: the reader thread holds its own handle
    /// on the same socket, so nothing reaches end-of-file and the shim goes on
    /// sizing the agent to fit a screen nobody is looking at.
    close: Box<dyn Fn() + Send>,
    /// Filled by the reader thread, drained by [`Attach::pump`]. A buffer rather
    /// than a channel because the UI loop already wakes on a timer; a channel
    /// would add plumbing and arrive no sooner.
    pending: std::sync::Arc<std::sync::Mutex<Vec<Event>>>,
    /// Set by the reader thread when the shim hangs up. A pane showing an agent
    /// it does not own has nothing else to go on: there is no child to wait for,
    /// so the closed socket is what says the agent is gone.
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Screen the agent believes it is drawing on, `(cols, rows)`. The shim
    /// decides this — a watcher asks, and may be given less because another
    /// watcher, or the window the agent was launched from, is narrower.
    pub size: (u16, u16),
    /// The last size asked for, so an unchanged panel doesn't re-ask every frame.
    /// Each request costs the agent a SIGWINCH and a full repaint.
    requested: (u16, u16),
    /// Whether keys may be sent in the extended form without having seen the
    /// agent ask. Set when a multiplexer sits in between — see
    /// [`Attach::assume_extended_keys`].
    assume_extended: bool,
    /// The agent's screen, rebuilt from its output, and the signals it raised
    /// alongside it — see [`Signals`].
    pub parser: vt100::Parser<Signals>,
    /// The `.cast` this pane is being recorded to, while it is.
    ///
    /// Here rather than on the pane because this is the one place the pty's
    /// bytes pass through unparsed, in order with the resizes between them —
    /// see [`cast`](crate::cast) for why those are what gets recorded.
    cast: Option<crate::cast::Recording>,
}

impl Attach {
    /// Fold whatever has arrived into the screen. True when it changed.
    pub fn pump(&mut self) -> bool {
        // A write that fails here is a hangup, which `closed` reports.
        let _ = self.offer_unsent();
        let events = {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *pending)
        };
        if events.is_empty() {
            return false;
        }
        for event in events {
            match event {
                Event::Output(bytes) => {
                    if let Some(cast) = self.cast.as_mut() {
                        cast.output(&bytes);
                    }
                    self.parser.process(&bytes);
                }
                Event::Size(cols, rows) => {
                    // The size frame is what the agent was actually given, not
                    // what this pane asked for, so it is the one a replay must
                    // follow. An unchanged one is not a resize.
                    if let Some(cast) = self.cast.as_mut().filter(|_| self.size != (cols, rows)) {
                        cast.resize(cols, rows);
                    }
                    self.size = (cols, rows);
                    resize_screen(&mut self.parser, rows, cols);
                }
            }
        }
        if let Some(cast) = self.cast.as_mut() {
            cast.flush();
        }
        true
    }

    /// Start recording this pane to a new `.cast` file, returning its path.
    ///
    /// The recording opens on the screen as it stands, as vt100 would redraw
    /// it — the live screen, not whatever scrollback is being read, and on the
    /// alternate screen if that is where the agent is, so what it draws next
    /// lands where it expects to.
    pub fn start_recording(&mut self, label: &str) -> std::io::Result<&std::path::Path> {
        let mut screen = self.parser.screen().clone();
        screen.set_scrollback(0);
        let mut opening = Vec::new();
        if screen.alternate_screen() {
            opening.extend_from_slice(b"\x1b[?1049h");
        }
        opening.extend_from_slice(&screen.contents_formatted());
        let (cols, rows) = self.size;
        let cast = crate::cast::Recording::start(label, cols, rows, &opening)?;
        Ok(&self.cast.insert(cast).path)
    }

    /// Stop recording, if this pane was: where the file is, and whether all of
    /// it was written.
    pub fn stop_recording(&mut self) -> Option<(std::path::PathBuf, std::io::Result<()>)> {
        self.cast.take().map(crate::cast::Recording::stop)
    }

    /// Whether this pane is being recorded.
    pub fn recording(&self) -> bool {
        self.cast.is_some()
    }

    /// Send keys in their extended form without waiting to be asked.
    ///
    /// For a pane with rmux between cctop and the agent, where the agent's own
    /// request never arrives: rmux answers the agent's keyboard-protocol calls
    /// itself. What reaches this end instead is rmux's request on behalf of all
    /// its panes, and only sometimes — with `extended-keys on`
    /// ([`mux::EXTENDED_KEYS`](crate::mux::EXTENDED_KEYS)), and only to a
    /// client whose `TERM` rmux believes can do it. The client in a pane
    /// inherits the `TERM` cctop was started under, and rmux asks only the
    /// families it knows (xterm, tmux, kitty, foot and a few more — not
    /// `screen`, `alacritty` or `linux`); and a daemon left by an older cctop
    /// asks nothing until a newer one starts a session in it. Hence sending
    /// without being asked.
    ///
    /// Safe in exactly this case, and only here — rmux forwards an extended
    /// key to a pane whose program asked for one, and rewrites it to the plain
    /// key for a program that did not. Measured against rmux 0.10 with a
    /// program in the pane logging what it read: a `CSI 13 ; 2 u` written into
    /// the client arrives as a newline, not as the eight characters of the
    /// sequence, whether `extended-keys` is on or off. So a shell in a tab is
    /// never handed something it would print as text, which is the whole risk
    /// of sending a key nobody asked for.
    pub fn assume_extended_keys(&mut self) {
        self.assume_extended = true;
    }

    /// Whether the far end reads keys that have no legacy encoding.
    fn extended_keys(&self) -> bool {
        self.assume_extended || self.parser.callbacks().extended_keys
    }

    /// When the agent last rang or asked for a notification, until answered.
    pub fn rang(&self) -> Option<Instant> {
        self.parser.callbacks().rang()
    }

    /// Answer the agent's signal, because it has now been seen, and hand back
    /// whatever it said — which is worth showing exactly once, to whoever just
    /// looked.
    ///
    /// Only the bell and its note are answered: what else the agent told the
    /// terminal — its title, its keyboard protocol — is still true after
    /// someone looked.
    pub fn answer(&mut self) -> Option<String> {
        let signals = self.parser.callbacks_mut();
        signals.rang = None;
        signals.note.take()
    }

    /// The last window title the agent set, or `""`.
    pub fn title(&self) -> &str {
        self.parser.callbacks().title()
    }

    /// The last OSC 9 payload the agent sent, or `""`.
    pub fn progress(&self) -> &str {
        self.parser.callbacks().progress()
    }

    /// An `Attach` with a sink where its socket would be, for tests elsewhere
    /// that need a pane without a shim behind it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test() -> Self {
        Attach::for_test_into(Box::new(std::io::sink()))
    }

    /// [`Attach::for_test`] writing what it would send the shim into `input`,
    /// for a test that needs to see what reached the agent.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test_into(input: Box<dyn Write + Send>) -> Self {
        Attach {
            input,
            unsent: Vec::new(),
            refused: false,
            close: Box::new(|| {}),
            pending: std::sync::Arc::default(),
            closed: std::sync::Arc::default(),
            size: (80, 24),
            requested: (0, 0),
            assume_extended: false,
            parser: vt100::Parser::new_with_callbacks(24, 80, SCROLLBACK, Signals::default()),
            cast: None,
        }
    }

    /// Whether the shim has hung up, so this screen will never change again.
    pub fn closed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Ask for the agent to be drawn at `cols`×`rows`.
    ///
    /// Only a request: the size that comes back is whatever the shim can give
    /// every watcher at once, and it arrives as a size frame rather than here.
    pub fn resize(&mut self, cols: u16, rows: u16) -> bool {
        if (cols, rows) == self.requested || cols == 0 || rows == 0 {
            return true;
        }
        // Asked again on a later frame rather than dropped: `requested` is what
        // says it was asked at all.
        if self.unsent.len() > UNSENT_MAX {
            return true;
        }
        self.requested = (cols, rows);
        self.send(&frame::size(frame::RESIZE, cols, rows))
    }

    /// Type a key into the agent. Returns false once the connection is gone.
    ///
    /// Typing returns to the live screen first, the way every terminal does it:
    /// answering a prompt you scrolled away from must show you the answer, not
    /// leave you reading history while the agent moves on beneath it.
    pub fn send_key(&mut self, key: KeyEvent) -> bool {
        if self.parser.screen().scrollback() > 0 {
            self.parser.screen_mut().set_scrollback(0);
        }
        let bytes = match self.extended_keys() {
            true => extended(key).or_else(|| encode(key)),
            false => encode(key),
        };
        match bytes {
            Some(bytes) => self.send(&frame::encode(frame::KEYS, &bytes)),
            None => true,
        }
    }

    /// Paste `text` into the agent in one go. Returns false once the connection
    /// is gone.
    ///
    /// A paste arrives from crossterm as one string, and it has to leave here as
    /// one write too: sending it a keystroke at a time makes it crawl in, and
    /// every newline in it lands as the Enter that submits whatever has been
    /// typed so far — which is how pasting a five-line message into Claude Code
    /// used to ask it five questions.
    ///
    /// Whether the brackets go around it is the agent's decision, read the same
    /// way [`wheel`](Self::wheel) reads mouse tracking: from what the agent asked
    /// for in its own output. Nothing filters a pty, so an application that never
    /// enabled bracketed paste would read `\x1b[200~` as the literal text it
    /// spells and the paste would arrive with junk on both ends. Claude Code and
    /// every other agent's editor turn it on; a bare shell behind a pane does
    /// not, and that shell gets the plain text a terminal without the mode would
    /// have sent it.
    ///
    /// Three things are rewritten on the way through, as a careful terminal does.
    /// Newlines become carriage returns, because that is what Enter is on a pty.
    /// An end marker occurring inside the pasted text is dropped, until none is
    /// left — once was not enough, since `\x1b[20\x1b[201~1~` is a marker again
    /// with the inner one taken out — because left in it would close the bracket
    /// early and hand the remainder to the agent as keystrokes, which is the one
    /// way a paste can still submit itself. And every other control character
    /// goes, but the tab and the line endings: a paste is text, and an escape in
    /// one — text copied off a web page can carry anything — is a keystroke the
    /// agent's interface would act on.
    ///
    /// It leaves in `PASTE_CHUNK`-sized writes rather than one, because a
    /// clipboard has no size limit and the wire format does: a single frame past
    /// `MAX_FRAME` is how the decoder decides the stream is no longer frame
    /// aligned, and it never recovers from that. A paste smaller than a chunk —
    /// which is all of them, in practice — is still exactly one write.
    pub fn send_paste(&mut self, text: &str) -> bool {
        if self.parser.screen().scrollback() > 0 {
            self.parser.screen_mut().set_scrollback(0);
        }
        let mut text = text.to_string();
        while text.contains("\x1b[201~") {
            text = text.replace("\x1b[201~", "");
        }
        let body: String = text
            .replace("\r\n", "\r")
            .replace('\n', "\r")
            .chars()
            .filter(|c| matches!(c, '\t' | '\r') || !c.is_control())
            .collect();
        if body.is_empty() {
            return true;
        }
        let bytes = match self.parser.screen().bracketed_paste() {
            true => format!("\x1b[200~{body}\x1b[201~").into_bytes(),
            false => body.into_bytes(),
        };
        // Handed over in one go, so it is taken or refused whole: half a paste
        // would leave the agent inside a bracket that never closes.
        let frames: Vec<u8> = bytes
            .chunks(PASTE_CHUNK)
            .flat_map(|chunk| frame::encode(frame::KEYS, chunk))
            .collect();
        self.send(&frames)
    }

    /// Scroll the wheel at `(col, row)`, given pane-relative and zero-based.
    ///
    /// Goes to the agent only if the agent asked for mouse reporting — under
    /// rmux it always has, and scrolling is then rmux's copy-mode, which is the
    /// history the agent actually has. Nothing else may be sent one: a pty
    /// filters nothing, so an application that never enabled tracking would read
    /// the report as the keystrokes its bytes spell, and a wheel over a plain
    /// shell would type `[<64;3;9M` into it. The screen knows which it is
    /// because enabling tracking is something the agent did in its own output.
    ///
    /// Everyone else scrolls what cctop kept, which is what makes the wheel work
    /// over an agent that has no multiplexer behind it at all.
    ///
    /// The encoding is the agent's too. SGR is what everything modern selects —
    /// and the only one that survives past column 223 — but the default is still
    /// what an agent gets if it never asked for better.
    /// Report a button press, release or drag to the agent.
    ///
    /// Only when the agent asked for mouse reporting. Claude Code, opencode and
    /// pi all turn it on and use it — for the file picker, for placing the
    /// cursor in the composer, for the agents list — and until this existed a
    /// click inside a pane went nowhere, because cctop holds the terminal's
    /// mouse capture and had nothing to do with what it caught.
    ///
    /// What each mode wants is the whole reason this is not one sequence: an
    /// agent in `Press` mode asked for presses and gets confused by releases it
    /// never requested, and drags belong only to the motion modes. Reporting
    /// more than was asked for is how a click turns into stray text.
    ///
    /// `false` means the agent is gone.
    pub fn mouse(&mut self, kind: MouseKind, button: MouseButton, col: u16, row: u16) -> bool {
        let screen = self.parser.screen();
        let Some(bytes) = encode_mouse(
            screen.mouse_protocol_mode(),
            screen.mouse_protocol_encoding(),
            kind,
            button,
            col,
            row,
        ) else {
            // Either the agent never asked for this event, or the encoding
            // cannot name where it happened. Both are silence, not failure.
            return true;
        };
        self.send(&frame::encode(frame::KEYS, &bytes))
    }

    /// Whether the program on this terminal asked for mouse reports.
    pub fn wants_mouse(&self) -> bool {
        self.parser.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
    }

    /// Let PageUp, PageDown, Home and End scroll what cctop kept, as
    /// [`wheel`](Self::wheel) does. Returns whether the key was spent on it.
    ///
    /// Only on the normal screen, which is where an agent that is not
    /// fullscreen — Claude by default — writes, and where there is history to
    /// read. An agent on the alternate screen scrolls itself with these keys.
    /// So does rmux's client, which is why a rmux pane never scrolls here:
    /// [`rmux::scroll_key`](crate::rmux::scroll_key) is its equivalent.
    ///
    /// PageUp and Home always scroll. PageDown and End only while scrolled
    /// back: at the live screen PageDown has nowhere to go, and End belongs to
    /// the composer, where it moves the cursor. Home would too, but reaching
    /// the top in one key was worth more than a cursor move Ctrl+A also makes.
    pub fn scroll_key(&mut self, key: KeyEvent) -> bool {
        let screen = self.parser.screen();
        if !key.modifiers.is_empty() || screen.alternate_screen() {
            return false;
        }
        let at = screen.scrollback();
        // A line short of a page, so the line you were reading stays in view.
        let page = usize::from(screen.size().0.saturating_sub(1).max(1));
        let to = match key.code {
            KeyCode::PageUp => at + page,
            KeyCode::PageDown if at > 0 => at.saturating_sub(page),
            // Clamped by the screen to the oldest line it kept.
            KeyCode::Home => usize::MAX,
            KeyCode::End if at > 0 => 0,
            _ => return false,
        };
        self.parser.screen_mut().set_scrollback(to);
        true
    }

    pub fn wheel(&mut self, up: bool, col: u16, row: u16) -> bool {
        use vt100::{MouseProtocolEncoding as Enc, MouseProtocolMode as Mode};
        if self.parser.screen().mouse_protocol_mode() == Mode::None {
            let at = self.parser.screen().scrollback();
            let to = match up {
                true => at + WHEEL_LINES,
                false => at.saturating_sub(WHEEL_LINES),
            };
            // Clamped by the screen to what there is, so scrolling past the top
            // of a short history stops there rather than emptying the pane.
            self.parser.screen_mut().set_scrollback(to);
            return true;
        }
        // 64 and 65 are the wheel's two buttons in every xterm encoding: bit 6
        // marks the event as a wheel rather than a button, and the low bit is
        // the direction.
        let button = 64 + u16::from(!up);
        let bytes = match self.parser.screen().mouse_protocol_encoding() {
            Enc::Sgr => format!("\x1b[<{button};{};{}M", col + 1, row + 1).into_bytes(),
            // One printable byte each, biased by 32, so anything past column 223
            // cannot be said at all. Reporting it at the edge would name the
            // wrong cell; dropping it costs a scroll the agent could not have
            // placed correctly anyway.
            _ => {
                if col > 222 || row > 222 {
                    return true;
                }
                let cell = |v: u16| u8::try_from(v + 33).unwrap_or(u8::MAX);
                vec![
                    0x1b,
                    b'[',
                    b'M',
                    u8::try_from(button + 32).unwrap_or(u8::MAX),
                    cell(col),
                    cell(row),
                ]
            }
        };
        self.send(&frame::encode(frame::KEYS, &bytes))
    }

    /// Queue `bytes` for the shim and send what fits now. Returns false once the
    /// connection is gone; input refused because the agent is not reading is
    /// not that, and is reported by [`Attach::take_refused`].
    fn send(&mut self, bytes: &[u8]) -> bool {
        // `bytes` is whole frames: kind byte, four length bytes, payload.
        // Split it back out for the log rather than trusting the caller's say.
        if crate::elog::level() >= crate::elog::Level::Events {
            let (kind, payload) = match bytes.len() {
                n if n >= 5 => (bytes[0] as char, &bytes[5..]),
                _ => ('?', bytes),
            };
            crate::elog::bytes(
                "attach",
                "send",
                "out",
                payload,
                serde_json::json!({ "frame": kind.to_string() }),
            );
        }
        if self.unsent.len() > UNSENT_MAX {
            self.refused = true;
            return !self.closed();
        }
        self.unsent.extend_from_slice(bytes);
        self.offer_unsent().is_ok()
    }

    /// Write as much of `unsent` as the shim takes without waiting.
    fn offer_unsent(&mut self) -> std::io::Result<()> {
        let mut sent = 0;
        let result = loop {
            if sent == self.unsent.len() {
                break self.input.flush();
            }
            match self.input.write(&self.unsent[sent..]) {
                Ok(0) => break Err(std::io::ErrorKind::WriteZero.into()),
                Ok(n) => sent += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        self.unsent.drain(..sent);
        result
    }

    /// Whether input was dropped since this was last asked, because the agent
    /// has stopped reading its terminal.
    pub fn take_refused(&mut self) -> bool {
        std::mem::take(&mut self.refused)
    }
}

impl Drop for Attach {
    fn drop(&mut self) {
        (self.close)();
    }
}

/// The bytes an agent expects for one mouse event, or `None` when it should not
/// be told at all.
///
/// What each mode wants is the whole reason this is not one sequence: an agent
/// in `Press` mode asked for presses and would read a release it never
/// requested as stray input, and drags belong only to the motion modes.
fn encode_mouse(
    mode: vt100::MouseProtocolMode,
    encoding: vt100::MouseProtocolEncoding,
    kind: MouseKind,
    button: MouseButton,
    col: u16,
    row: u16,
) -> Option<Vec<u8>> {
    use vt100::{MouseProtocolEncoding as Enc, MouseProtocolMode as Mode};
    let wanted = match kind {
        MouseKind::Press => mode != Mode::None,
        MouseKind::Release => matches!(
            mode,
            Mode::PressRelease | Mode::ButtonMotion | Mode::AnyMotion
        ),
        MouseKind::Drag => matches!(mode, Mode::ButtonMotion | Mode::AnyMotion),
    };
    if !wanted {
        return None;
    }
    let code = match button {
        MouseButton::Left => 0u16,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    // Bit 5 marks motion, which is what separates a drag from the press that
    // began it.
    let code = code
        + if matches!(kind, MouseKind::Drag) {
            32
        } else {
            0
        };
    match encoding {
        // The only encoding that can say *which* button came up; the final
        // letter carries press against release.
        Enc::Sgr => {
            let end = match kind {
                MouseKind::Release => 'm',
                _ => 'M',
            };
            Some(format!("\x1b[<{code};{};{}{end}", col + 1, row + 1).into_bytes())
        }
        // One printable byte each, biased by 32, so nothing past column 223 can
        // be said at all — and naming the wrong cell is worse than staying
        // quiet, because a click acts where it lands.
        _ => {
            if col > 222 || row > 222 {
                return None;
            }
            // Legacy has no per-button release: 3 means "whatever was held is
            // now up", which is all the encoding can express.
            let code = match kind {
                MouseKind::Release => 3,
                _ => code,
            };
            let cell = |v: u16| u8::try_from(v + 33).unwrap_or(u8::MAX);
            Some(vec![
                0x1b,
                b'[',
                b'M',
                u8::try_from(code + 32).unwrap_or(u8::MAX),
                cell(col),
                cell(row),
            ])
        }
    }
}

/// Remove bare-motion mouse reports from a chunk of terminal input before it
/// is written into an agent's pty.
///
/// The paths that use it — [`shim::run`](crate::shim) and [`proxy`] — forward
/// stdin verbatim, so a report is whatever the terminal was last asked for,
/// not what the agent can read. Any-motion (`?1003h`) gets turned on by the
/// agent's own output echoed straight through, or left on by a program that
/// died mid-session — and a hover report split across two of the agent's reads
/// lands in a composer as the literal text `<35;79;14M`. Presses, drags and
/// the wheel still pass; only the hover stream is dropped, which is the same
/// trade cctop makes for its own capture.
///
/// A report can itself arrive split across two reads, so what a chunk cannot
/// complete is held in `tail` for the next one rather than half-forwarded.
pub(crate) fn strip_hover_reports(chunk: &[u8], tail: &mut Vec<u8>) -> Vec<u8> {
    let mut joined;
    let chunk = match tail.is_empty() {
        true => chunk,
        false => {
            joined = std::mem::take(tail);
            joined.extend_from_slice(chunk);
            joined.as_slice()
        }
    };
    let mut out = Vec::with_capacity(chunk.len());
    let mut at = 0;
    while at < chunk.len() {
        let esc = at
            + chunk[at..]
                .iter()
                .position(|b| *b == 0x1b)
                .unwrap_or(chunk.len() - at);
        out.extend_from_slice(&chunk[at..esc]);
        if esc == chunk.len() {
            break;
        }
        match mouse_report(&chunk[esc..]) {
            Report::Hover(n) => at = esc + n,
            Report::Other(n) => {
                out.extend_from_slice(&chunk[esc..esc + n]);
                at = esc + n;
            }
            Report::Partial => {
                tail.extend_from_slice(&chunk[esc..]);
                break;
            }
            Report::None => {
                out.push(0x1b);
                at = esc + 1;
            }
        }
    }
    out
}

/// What the escape sequence at the head of `bytes` is, with its length.
enum Report {
    /// A complete bare-motion report — dropped.
    Hover(usize),
    /// Some other complete sequence, kept.
    Other(usize),
    /// The head of one but not the whole — held for the next chunk.
    Partial,
    /// Not a sequence at all.
    None,
}

/// Whether the event code is a hover: bit 5 set (motion) with a button field
/// of 3 (no button held). Modifier bits ride above it, so 35 with Shift or
/// Ctrl held reads 39, 43, 51 and so on — all of them are still a hover.
fn is_hover(cb: u16) -> bool {
    cb & 0b100011 == 0b100011 && cb < 96
}

fn mouse_report(bytes: &[u8]) -> Report {
    // SGR: ESC [ < Cb ; Cx ; Cy then M or m — Cb names the event.
    if let Some(rest) = bytes.strip_prefix(b"\x1b[<") {
        let mut cb = 0u16;
        let mut i = 0;
        for field in 0..3 {
            let start = i;
            while i < rest.len() && rest[i].is_ascii_digit() {
                i += 1;
            }
            match i {
                _ if i == start => {
                    return match i == rest.len() {
                        true => Report::Partial,
                        false => Report::None,
                    };
                }
                _ => {
                    if field == 0 {
                        cb = std::str::from_utf8(&rest[start..i])
                            .ok()
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                    }
                }
            }
            if field < 2 {
                match rest.get(i) {
                    Some(b';') => i += 1,
                    None => return Report::Partial,
                    _ => return Report::None,
                }
            }
        }
        match rest.get(i) {
            None => Report::Partial,
            // `\x1b[<` is three bytes, the fields are `i`, the M or m is one.
            Some(b'M') | Some(b'm') => match is_hover(cb) {
                true => Report::Hover(i + 4),
                false => Report::Other(i + 4),
            },
            Some(_) => Report::None,
        }
    // Legacy X10: ESC [ M then three bytes biased by 32 — the first is Cb.
    } else if let Some(rest) = bytes.strip_prefix(b"\x1b[M") {
        if rest.len() < 3 {
            return Report::Partial;
        }
        match is_hover(u16::from(rest[0]).saturating_sub(32)) {
            true => Report::Hover(6),
            false => Report::Other(6),
        }
    } else {
        Report::None
    }
}

/// Which of a button's events this is.
///
/// crossterm's `MouseEventKind` also carries the wheel and bare movement, which
/// are reported by [`Attach::wheel`] and deliberately not at all respectively —
/// capture delivers motion continuously and an agent in a press-only mode has
/// no use for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Press,
    Release,
    Drag,
}

/// The three buttons xterm can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    /// Sent only where it cannot be intercepted: `on_mouse` asks rmux's
    /// `#{mouse_any_flag}` first, because an rmux pane that never asked for the
    /// mouse answers a right-click with its own pane menu instead.
    Right,
}

/// Connect to the shim owning `pid` and start collecting its output.
///
/// `None` when this agent wasn't started by `cctop run` — the socket is the only
/// way in, and there isn't one.
pub fn attach(pid: u32) -> Option<Attach> {
    use std::io::Read;

    let mut stream = connect(pid)?;
    // The shim announces the pty's size before anything else, so the parser can
    // be built to match. Bounded: a peer that never answers must not wedge the
    // UI thread that called this.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);

    let mut decoder = frame::Decoder::default();
    let mut buf = [0u8; 8192];
    let mut early = Vec::new();
    let size = loop {
        let n = read_by(&mut stream, &mut buf, deadline)?;
        if n == 0 {
            return None;
        }
        decoder.push(&buf[..n]);
        let mut size = None;
        while let Some(event) = read_event(&mut decoder) {
            if let Event::Size(cols, rows) = event {
                size = Some((cols, rows));
                break;
            }
            early.push(event);
        }
        if let Some(size) = size {
            break size;
        }
    };
    let _ = stream.set_read_timeout(None);
    // The replay arrived in the same breath as the size and is already decoded
    // as far as the buffer goes. Nothing else would pull it out until the agent
    // next draws, which for one sitting at its prompt is never.
    while let Some(event) = read_event(&mut decoder) {
        early.push(event);
    }

    let pending = std::sync::Arc::new(std::sync::Mutex::new(early));
    let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let collector = std::sync::Arc::clone(&pending);
    let hangup = std::sync::Arc::clone(&closed);
    let mut reader = stream.try_clone().ok()?;
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            // A signal is not a hangup: taking one for it would freeze a live
            // pane on whatever it last drew. Without a timeout an `SA_RESTART`
            // handler never gets here, but not every handler is one.
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            decoder.push(&buf[..n]);
            let mut pending = collector
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while let Some(event) = read_event(&mut decoder) {
                pending.push(event);
            }
        }
        hangup.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let closer = stream.try_clone().ok()?;
    let (rows, cols) = screen_size(size.1, size.0);
    Some(Attach {
        input: Box::new(NoWait(stream)),
        unsent: Vec::new(),
        refused: false,
        close: Box::new(move || {
            let _ = closer.shutdown(std::net::Shutdown::Both);
        }),
        pending,
        closed,
        size,
        requested: (0, 0),
        assume_extended: false,
        parser: vt100::Parser::new_with_callbacks(rows, cols, SCROLLBACK, Signals::default()),
        cast: None,
    })
}

/// Open an attach connection to the shim owning `pid`.
fn connect(pid: u32) -> Option<std::os::unix::net::UnixStream> {
    let path = crate::shim::serving(pid)?;
    let mut stream = std::os::unix::net::UnixStream::connect(path).ok()?;
    stream.write_all(crate::shim::ATTACH_MAGIC).ok()?;
    Some(stream)
}

/// One read of the handshake, given up on at `deadline`.
///
/// A signal is retried rather than taken as the shim's answer. With a receive
/// timeout set, Linux never restarts a socket read after a signal, whatever
/// `SA_RESTART` says (see signal(7)), so any handler in this process — the
/// SIGCHLD of an agent that exits as it starts, which is exactly the one whose
/// pane must open to say why, or a window resize — failed the attach, and with
/// it the launch: "started but its terminal could not be opened". The timeout
/// is re-armed with what is left, so a stream of signals cannot stretch the
/// wait past the deadline either.
fn read_by(
    stream: &mut std::os::unix::net::UnixStream,
    buf: &mut [u8],
    deadline: std::time::Instant,
) -> Option<usize> {
    use std::io::Read;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        // `set_read_timeout` refuses a zero rather than reading it as "now".
        if left.is_zero() {
            return None;
        }
        stream.set_read_timeout(Some(left)).ok()?;
        match stream.read(buf) {
            Ok(n) => return Some(n),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}

/// `cctop attach [pid]` — put an agent on *this* terminal, with no cctop in the
/// way.
///
/// The TUI's attach view is a screen inside another screen; this is the same
/// connection wired straight to the real terminal, so the agent gets every key
/// and every pixel. With no pid and exactly one session running, that one is
/// taken; otherwise what is running is listed.
pub fn run_terminal(args: &[String]) -> anyhow::Result<i32> {
    let sessions = crate::shim::sessions();
    let pid = match args {
        [] if sessions.len() == 1 => sessions[0],
        [] => return list_sessions(&sessions),
        [arg] => arg
            .parse::<u32>()
            .map_err(|_| anyhow::anyhow!("expected a pid; `cctop attach` lists what is running"))?,
        _ => anyhow::bail!("usage: cctop attach [pid]"),
    };
    if crate::shim::serving(pid).is_none() {
        anyhow::bail!(
            "no cctop-launched agent is running as {pid}; `cctop attach` lists what is running"
        );
    }
    proxy(pid)
}

fn list_sessions(sessions: &[u32]) -> anyhow::Result<i32> {
    if sessions.is_empty() {
        eprintln!(
            "No agents are running under cctop. Start one with `cctop claude` \
             (or codex, opencode, pi) and it becomes attachable."
        );
        return Ok(1);
    }
    eprintln!("Agents running under cctop:\n");
    let mut sys = sysinfo::System::new();
    let pids: Vec<sysinfo::Pid> = sessions
        .iter()
        .map(|&p| sysinfo::Pid::from_u32(p))
        .collect();
    // The command and the directory have to be asked for by name; the default
    // refresh returns neither, which leaves a list of bare pids to choose from.
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&pids),
        true,
        sysinfo::ProcessRefreshKind::nothing()
            .with_cmd(sysinfo::UpdateKind::Always)
            .with_cwd(sysinfo::UpdateKind::Always),
    );
    for &pid in sessions {
        let process = sys.process(sysinfo::Pid::from_u32(pid));
        let command = process
            .map(|p| {
                p.cmd()
                    .iter()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        // Two agents of the same name are told apart by where they are working,
        // which is the whole reason to print anything but the pid.
        let cwd = process
            .and_then(|p| p.cwd())
            .map(|d| format!("  in {}", d.display()))
            .unwrap_or_default();
        eprintln!("  {pid:>7}  {}{cwd}", crate::util::truncate(&command, 60));
    }
    eprintln!("\nAttach with `cctop attach <pid>`.");
    Ok(0)
}

/// The detach key, matching the one the TUI uses. A function key because those
/// are the ones an agent never wants: any Ctrl- combination worth pressing is
/// one it might.
const DETACH: &[u8] = b"\x1b[24~";

/// Undo what the agent did to this terminal on its way out: leave the alternate
/// screen, stop the mouse reporting a TUI turns on, show the cursor, drop any
/// colour still in effect.
const RESTORE: &[u8] = b"\x1b[?1049l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?25h\x1b[0m";

fn proxy(pid: u32) -> anyhow::Result<i32> {
    use std::io::{IsTerminal, Read};

    // Proxying a terminal into a pipe helps nobody: the agent's escape sequences
    // land as garbage, and the resize this sends would shrink a live session to
    // fit a window that isn't there.
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        anyhow::bail!("cctop attach needs a terminal; run it from an interactive shell");
    }

    let stream = connect(pid)
        .ok_or_else(|| anyhow::anyhow!("could not open the control socket for {pid}"))?;

    let raw = crossterm::terminal::enable_raw_mode().is_ok();
    // The alternate screen keeps the agent's painting out of this shell's
    // scrollback, so detaching leaves the terminal as it was found.
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(b"\x1b[?1049h");
    let _ = stdout.flush();

    // Say how big we are before anything is drawn, so the replay arrives already
    // sized for this window.
    let mut input = stream.try_clone()?;
    if let Ok((cols, rows)) = crossterm::terminal::size() {
        let _ = input.write_all(&frame::size(frame::RESIZE, cols, rows));
    }

    // Keys, until the detach sequence. Shutting the socket down is what stops
    // the reader below, which is otherwise parked on a blocking read.
    {
        let window = crate::settings::Settings::load().paste_debounce();
        let mut input = input.try_clone()?;
        let socket = stream.try_clone()?;
        std::thread::spawn(move || {
            let mut stdin = std::io::stdin();
            let mut buf = [0u8; 1024];
            let mut tail = Vec::new();
            let mut pastes = crate::paste::PasteFilter::new(window, "attach");
            while let Ok(n) = stdin.read(&mut buf) {
                // A terminal writes an escape sequence in one go, so looking for
                // the detach key within a single read is enough.
                if n == 0 || buf[..n].windows(DETACH.len()).any(|w| w == DETACH) {
                    break;
                }
                // Verbatim except bare-motion mouse reports, which this end
                // has no business forwarding — see `strip_hover_reports` — and
                // a paste repeated straight after itself, see `crate::paste`.
                let body = strip_hover_reports(&buf[..n], &mut tail);
                let body = pastes.feed(&body, std::time::Instant::now());
                crate::elog::bytes("attach", "stdin", "in", &body, serde_json::json!({}));
                // A paste bigger than a frame goes in several, as
                // `send_paste` sends it: one frame past `MAX_FRAME` would
                // desynchronise the stream.
                if body
                    .chunks(PASTE_CHUNK)
                    .any(|c| input.write_all(&frame::encode(frame::KEYS, c)).is_err())
                    || input.flush().is_err()
                {
                    break;
                }
                pastes.delivered(std::time::Instant::now());
            }
            let _ = socket.shutdown(std::net::Shutdown::Both);
        });
    }

    // The pty follows this window, within whatever the other viewers allow.
    {
        let mut input = input.try_clone()?;
        std::thread::spawn(move || {
            let mut last = crossterm::terminal::size().unwrap_or((80, 24));
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let Ok(size) = crossterm::terminal::size() else {
                    continue;
                };
                if size != last {
                    last = size;
                    if input
                        .write_all(&frame::size(frame::RESIZE, size.0, size.1))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
    }

    let mut reader = stream;
    let mut decoder = frame::Decoder::default();
    let mut buf = [0u8; 8192];
    'session: while let Ok(n) = reader.read(&mut buf) {
        if n == 0 {
            break;
        }
        decoder.push(&buf[..n]);
        // Size frames say nothing this terminal has to act on: the agent draws
        // within what it was given and the rest of the window stays blank.
        while let Some((kind, payload)) = decoder.next() {
            if kind == frame::OUTPUT {
                crate::elog::bytes("attach", "out", "out", &payload, serde_json::json!({}));
                if stdout.write_all(&payload).is_err() || stdout.flush().is_err() {
                    break 'session;
                }
            }
        }
    }

    let _ = stdout.write_all(RESTORE);
    let _ = stdout.flush();
    if raw {
        let _ = crossterm::terminal::disable_raw_mode();
    }
    eprintln!("Detached from {pid}. It is still running — `cctop attach {pid}` comes back.");
    Ok(0)
}

/// The next frame that means something to a watcher. Unknown kinds are skipped
/// so a newer shim can add one without this end having to understand it.
fn read_event(decoder: &mut frame::Decoder) -> Option<Event> {
    loop {
        let (kind, payload) = decoder.next()?;
        match kind {
            frame::OUTPUT => return Some(Event::Output(payload)),
            frame::SIZE => {
                if let Some((cols, rows)) = frame::parse_size(&payload) {
                    return Some(Event::Size(cols, rows));
                }
            }
            _ => {}
        }
    }
}

/// The bytes a terminal would send for this key.
///
/// Only what an agent reads: text, the editing keys, and the arrows. Anything
/// unmapped is dropped rather than guessed at, since a wrong escape sequence is
/// worse in a live session than a key that did nothing.
/// The keys a terminal can only send in the newer form, encoded that way.
///
/// Just modified Enter, and for one reason: it is the press that has no legacy
/// encoding at all. Enter is a carriage return, and Shift+Enter is the same
/// carriage return — the distinction exists only in a protocol invented to
/// carry it, so a pane without one cannot offer the newline-without-submitting
/// that every agent's prompt is built around.
///
/// `CSI 13 ; <mods> u` is the kitty spelling. Nothing here sends xterm's
/// `CSI 27 ; <mods> ; 13 ~`, which says the same thing: rmux rewrites either
/// into the kitty form on its way to the pane, and both harnesses that ask for
/// anything ask for kitty. rmux's own Kitty *negotiation* is deferred — 0.9
/// turned the incomplete half off and kept xterm's `modifyOtherKeys` — but that
/// is about what rmux advertises to a program, not what it passes along, and
/// what it passes along is what this depends on.
///
/// `None` for everything else, so each key keeps the one encoding every agent
/// already reads. Two dialects for one key is how one of them quietly stops
/// working.
fn extended(key: KeyEvent) -> Option<Vec<u8>> {
    if key.code != KeyCode::Enter {
        return None;
    }
    let mods = key.modifiers;
    // Alt alone is left to its legacy `ESC` prefix, which agents already read.
    // It is only spelled out here when it arrives alongside one of the two that
    // have no spelling of their own.
    if !mods.intersects(KeyModifiers::SHIFT | KeyModifiers::CONTROL) {
        return None;
    }
    let bits = 1
        + u8::from(mods.contains(KeyModifiers::SHIFT))
        + 2 * u8::from(mods.contains(KeyModifiers::ALT))
        + 4 * u8::from(mods.contains(KeyModifiers::CONTROL));
    Some(format!("\x1b[13;{bits}u").into_bytes())
}

fn encode(key: KeyEvent) -> Option<Vec<u8>> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let bytes = match key.code {
        // Ctrl-A..Ctrl-Z are the letter with the top three bits cleared, which
        // is also how Ctrl-C reaches the agent as a signal.
        KeyCode::Char(c) if ctrl && c.is_ascii_alphabetic() => {
            let control = c.to_ascii_lowercase() as u8 & 0x1f;
            match alt {
                true => vec![0x1b, control],
                false => vec![control],
            }
        }
        KeyCode::Char(c) => {
            let mut b = c.to_string().into_bytes();
            if alt {
                b.insert(0, 0x1b);
            }
            b
        }
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        // Ctrl-Backspace is the other delete-word, and terminals send it as
        // 0x17 — the same byte Ctrl-W would, which is what readline and every
        // agent's editor listen for.
        KeyCode::Backspace if ctrl => vec![0x17],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Esc => vec![0x1b],
        // Arrows and the editing keys carry their modifiers in the sequence.
        // Sending the bare form threw them away, so Ctrl-Left arrived as a plain
        // Left and moved one character where the user asked for a word.
        KeyCode::Up => csi_letter(b'A', key.modifiers),
        KeyCode::Down => csi_letter(b'B', key.modifiers),
        KeyCode::Right => csi_letter(b'C', key.modifiers),
        KeyCode::Left => csi_letter(b'D', key.modifiers),
        KeyCode::Home => csi_letter(b'H', key.modifiers),
        KeyCode::End => csi_letter(b'F', key.modifiers),
        KeyCode::Insert => csi_tilde(2, key.modifiers),
        KeyCode::Delete => csi_tilde(3, key.modifiers),
        KeyCode::PageUp => csi_tilde(5, key.modifiers),
        KeyCode::PageDown => csi_tilde(6, key.modifiers),
        _ => return None,
    };
    Some(bytes)
}

/// xterm's modifier parameter: 1 plus a bit per held modifier. 1 means none,
/// and a sequence carrying it is written without the parameter at all — which
/// is the form every terminal has always sent and some readers only accept.
fn modifier_param(mods: KeyModifiers) -> Option<u8> {
    let bits = (mods.contains(KeyModifiers::SHIFT) as u8)
        | ((mods.contains(KeyModifiers::ALT) as u8) << 1)
        | ((mods.contains(KeyModifiers::CONTROL) as u8) << 2);
    (bits != 0).then_some(bits + 1)
}

/// A cursor-key sequence: `\x1b[D`, or `\x1b[1;5D` when modifiers are held.
fn csi_letter(final_byte: u8, mods: KeyModifiers) -> Vec<u8> {
    match modifier_param(mods) {
        Some(param) => format!("\x1b[1;{param}{}", final_byte as char).into_bytes(),
        None => vec![0x1b, b'[', final_byte],
    }
}

/// A numbered editing key: `\x1b[3~`, or `\x1b[3;5~` with modifiers.
fn csi_tilde(number: u8, mods: KeyModifiers) -> Vec<u8> {
    match modifier_param(mods) {
        Some(param) => format!("\x1b[{number};{param}~").into_bytes(),
        None => format!("\x1b[{number}~").into_bytes(),
    }
}

#[cfg(test)]
mod tests {

    /// The flaky launch: a signal landing in the handshake read failed the
    /// attach, and the tab with it. Linux does not restart a socket read that
    /// has a timeout, even for a handler installed with `SA_RESTART` — which is
    /// what this one is, so it is the kernel's rule being tested and not a
    /// careless handler.
    #[test]
    fn a_signal_during_the_handshake_is_not_the_shims_answer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static HITS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn count(_: libc::c_int) {
            HITS.fetch_add(1, Ordering::SeqCst);
        }
        // SIGURG because nothing else here sends it, and with no handler it is
        // ignored, so installing one changes nothing for any other test.
        // SAFETY: a handler that only touches an atomic is async-signal-safe,
        // and the struct is zeroed before the fields that matter are set.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = count as extern "C" fn(libc::c_int) as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            assert_eq!(
                libc::sigaction(libc::SIGURG, &action, std::ptr::null_mut()),
                0
            );
        }

        let (mut shim, mut ours) = std::os::unix::net::UnixStream::pair().expect("pair");
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            // SAFETY: both only name the calling thread.
            let _ = tx.send(unsafe { (libc::pthread_self(), libc::gettid()) });
            let mut buf = [0u8; 16];
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            read_by(&mut ours, &mut buf, deadline).map(|n| buf[..n].to_vec())
        });
        let (thread, tid) = rx.recv().expect("the reader's id");
        let blocked = || {
            std::fs::read_to_string(format!("/proc/self/task/{tid}/stat"))
                .is_ok_and(|stat| stat.rsplit(") ").next().is_some_and(|s| s.starts_with('S')))
        };
        // Each signal is sent only once the reader is asleep in the read, so it
        // interrupts the read and not the setup around it. A reader that gave
        // up has failed already, and the join says so.
        for sent in 1..=3 {
            crate::test_wait::eventually_true("the reader to block", || {
                reader.is_finished() || blocked()
            });
            if reader.is_finished() {
                break;
            }
            // SAFETY: `thread` is not joined until below, so it still names
            // this reader even if it has just returned.
            let _ = unsafe { libc::pthread_kill(thread, libc::SIGURG) };
            crate::test_wait::eventually_true("the signal to land", || {
                HITS.load(Ordering::SeqCst) >= sent || reader.is_finished()
            });
        }
        // Unchecked: to a reader that already gave up this is a broken pipe,
        // and the join below is what says what went wrong.
        let _ = std::io::Write::write_all(&mut shim, b"size");

        assert_eq!(
            reader.join().expect("reader").as_deref(),
            Some(&b"size"[..]),
            "a signal ended the handshake"
        );
    }

    /// An agent is told only what it asked for. Reporting more than that is how
    /// a click becomes stray text in somebody's prompt: a press-only agent reads
    /// the release it never requested as input.
    #[test]
    fn an_agent_hears_only_the_events_it_asked_for() {
        use vt100::{MouseProtocolEncoding as Enc, MouseProtocolMode as Mode};
        let at = |mode, kind| encode_mouse(mode, Enc::Sgr, kind, MouseButton::Left, 0, 0);

        // Mouse off: nothing at all, whatever happens.
        assert!(at(Mode::None, MouseKind::Press).is_none());
        assert!(at(Mode::None, MouseKind::Release).is_none());

        // Presses only.
        assert!(at(Mode::Press, MouseKind::Press).is_some());
        assert!(at(Mode::Press, MouseKind::Release).is_none());
        assert!(at(Mode::Press, MouseKind::Drag).is_none());

        // Presses and releases, but a drag is motion and was not asked for.
        assert!(at(Mode::PressRelease, MouseKind::Release).is_some());
        assert!(at(Mode::PressRelease, MouseKind::Drag).is_none());

        // Motion modes take everything.
        assert!(at(Mode::ButtonMotion, MouseKind::Drag).is_some());
        assert!(at(Mode::AnyMotion, MouseKind::Drag).is_some());
    }

    /// SGR is one-based and can name which button was released; the legacy
    /// encoding is byte-biased and cannot, which is the whole reason both exist
    /// here rather than one being emitted for everybody.
    #[test]
    fn each_encoding_says_it_its_own_way() {
        use vt100::{MouseProtocolEncoding as Enc, MouseProtocolMode as Mode};
        let sgr = |kind, button, col, row| {
            String::from_utf8(
                encode_mouse(Mode::AnyMotion, Enc::Sgr, kind, button, col, row).expect("wanted"),
            )
            .unwrap()
        };
        assert_eq!(
            sgr(MouseKind::Press, MouseButton::Left, 0, 0),
            "\x1b[<0;1;1M"
        );
        assert_eq!(
            sgr(MouseKind::Press, MouseButton::Right, 9, 4),
            "\x1b[<2;10;5M"
        );
        // A release ends with `m`, and still names its button.
        assert_eq!(
            sgr(MouseKind::Release, MouseButton::Middle, 0, 0),
            "\x1b[<1;1;1m"
        );
        // A drag is the button with the motion bit set.
        assert_eq!(
            sgr(MouseKind::Drag, MouseButton::Left, 0, 0),
            "\x1b[<32;1;1M"
        );

        let legacy = |kind, button, col, row| {
            encode_mouse(Mode::AnyMotion, Enc::Utf8, kind, button, col, row)
        };
        assert_eq!(
            legacy(MouseKind::Press, MouseButton::Left, 0, 0),
            Some(vec![0x1b, b'[', b'M', 32, 33, 33])
        );
        // Button 3 is all a release can be said as here.
        assert_eq!(
            legacy(MouseKind::Release, MouseButton::Right, 0, 0),
            Some(vec![0x1b, b'[', b'M', 35, 33, 33])
        );
        // Past column 223 it would name the wrong cell, and a click acts where
        // it lands — so it says nothing instead.
        assert!(legacy(MouseKind::Press, MouseButton::Left, 300, 0).is_none());
        assert!(legacy(MouseKind::Press, MouseButton::Left, 0, 300).is_none());
    }
    use super::*;

    /// Shift+Enter is the press a terminal cannot spell. It reaches an agent
    /// only in the newer form, and only an agent that asked for it — a shell in
    /// a tab would print the sequence as text.
    #[test]
    fn shift_enter_is_sent_only_where_it_will_be_read() {
        let shift_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
        let (mut attach, written) = probe();

        // Nothing asked yet: the legacy carriage return, exactly as before.
        attach.send_key(shift_enter);
        assert!(
            written.lock().unwrap().ends_with(b"\r"),
            "an agent that never asked was sent a sequence it cannot read"
        );

        // Claude Code's request, and Codex's, each on their own.
        for asked in [b"\x1b[>1u".as_slice(), b"\x1b[>4;2m", b"\x1b[>7u"] {
            let (mut attach, written) = probe();
            attach.parser.process(asked);
            attach.send_key(shift_enter);
            assert!(
                written.lock().unwrap().ends_with(b"\x1b[13;2u"),
                "{asked:?} asked for extended keys and got a bare return"
            );
        }

        // Pushing an empty flag set is the protocol being switched off, which
        // Codex does to `modifyOtherKeys` in the same breath as enabling kitty.
        let (mut attach, written) = probe();
        attach.parser.process(b"\x1b[>0u\x1b[>4;0m");
        attach.send_key(shift_enter);
        assert!(written.lock().unwrap().ends_with(b"\r"));
    }

    /// Only Enter, and only with the modifiers that have no other spelling.
    /// Everything else keeps the single encoding every agent already reads.
    #[test]
    fn no_other_key_changes_dialect() {
        let (mut attach, _) = probe();
        attach.parser.process(b"\x1b[>1u");
        for key in [
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT),
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT),
        ] {
            assert_eq!(extended(key), None, "{key:?} was re-spelled");
        }
        // Held together, they are spelled out: 1 + shift + 4·ctrl.
        assert_eq!(
            extended(KeyEvent::new(
                KeyCode::Enter,
                KeyModifiers::SHIFT | KeyModifiers::CONTROL
            )),
            Some(b"\x1b[13;6u".to_vec())
        );
    }

    /// The bell is how a harness says "I am blocked on you" — Claude Code with
    /// `preferredNotifChannel: terminal_bell` rings and nothing else. It has to
    /// survive being parsed, because the screen it arrives with looks no
    /// different from the screen of an agent still thinking.
    #[test]
    fn a_bell_from_the_agent_is_kept_rather_than_parsed_away() {
        let (mut attach, _) = probe();
        assert!(attach.rang().is_none());
        attach.parser.process(b"working\x07");
        assert!(attach.rang().is_some(), "the bell went nowhere");
        // And it survives everything the agent draws afterwards: the prompt it
        // rang about is painted in the same breath as the bell.
        attach.parser.process(b"\r\n> ");
        assert!(attach.rang().is_some());
        assert_eq!(attach.answer(), None);
        assert!(attach.rang().is_none(), "answering left the bell ringing");
    }

    /// A notification carries the sentence the terminal would have popped up,
    /// and that sentence is the useful half — "needs your permission to use
    /// Bash" says what a bell cannot.
    #[test]
    fn a_notification_rings_and_keeps_what_it_said() {
        let (mut attach, _) = probe();
        attach
            .parser
            .process(b"\x1b]9;Claude needs your permission\x07");
        assert!(attach.rang().is_some());
        assert_eq!(
            attach.answer().as_deref(),
            Some("Claude needs your permission")
        );

        // The urxvt shape, which several harnesses send instead.
        let (mut attach, _) = probe();
        attach
            .parser
            .process(b"\x1b]777;notify;Waiting for input;in ~/repo\x1b\\");
        assert_eq!(attach.answer().as_deref(), Some("Waiting for input"));
    }

    /// `OSC 9` is two sequences wearing one number: a notification, and
    /// ConEmu's progress bar, which a working agent sends on every tick. Ringing
    /// for progress would light the tab up for the whole of a turn — the exact
    /// state the attention colour exists to distinguish from.
    #[test]
    fn a_progress_bar_is_not_a_notification() {
        let (mut attach, _) = probe();
        for pct in [0, 25, 50, 99] {
            attach
                .parser
                .process(format!("\x1b]9;4;1;{pct}\x07").as_bytes());
        }
        // Removing the progress bar again, which is how a finished turn ends.
        attach.parser.process(b"\x1b]9;4;0;\x07");
        assert!(
            attach.rang().is_none(),
            "a progress bar rang the bell {} times a turn",
            5
        );
    }

    /// A title change is not a signal. Every harness rewrites the window title
    /// as it works, so treating one as a bell would ring continuously.
    #[test]
    fn a_window_title_is_not_a_signal() {
        let (mut attach, _) = probe();
        attach.parser.process(b"\x1b]0;claude: editing\x07");
        attach.parser.process(b"\x1b]2;claude: done\x07");
        assert!(attach.rang().is_none());
    }

    /// The title and the progress report are kept for the detection
    /// manifests, as sent — and answering a bell leaves them, and the
    /// keyboard protocol the agent asked for, where they were.
    #[test]
    fn the_title_and_progress_are_kept_past_a_bell() {
        let (mut attach, _) = probe();
        attach
            .parser
            .process(b"\x1b]0;\xe2\x9c\xb3 Claude Code\x07");
        attach.parser.process(b"\x1b]9;4;3;\x07");
        attach.parser.process(b"\x1b[>1u");
        attach.parser.process(b"\x07");
        assert_eq!(attach.title(), "✳ Claude Code");
        assert_eq!(attach.progress(), "4;3;");
        assert!(attach.answer().is_none());
        assert!(attach.rang().is_none());
        assert_eq!(attach.title(), "✳ Claude Code");
        assert!(attach.extended_keys(), "a look is not a new agent");
        attach.parser.process(b"\x1b]9;4;0;\x1b\\");
        assert_eq!(attach.progress(), "4;0;");
    }

    /// A clipboard write is not a signal either — and it must reach the
    /// callback that honours it without taking the bell path or the parser
    /// down with it. Under test the copy goes nowhere — it would otherwise be
    /// the system clipboard's — so what is pinned here is that the sequence is
    /// consumed quietly.
    #[test]
    fn a_clipboard_write_is_not_a_signal() {
        let (mut attach, _) = probe();
        attach.parser.process(b"\x1b]52;c;aGVsbG8=\x07");
        attach.parser.process(b"\x1b]52;c;?\x07");
        attach.parser.process(b"\x1b]52;c;!!!not-b64!!!\x07");
        assert!(attach.rang().is_none());
    }

    /// The whole path, on a real pty: a process rings, the shim relays it, and
    /// the watcher that never sees the byte itself still knows it happened.
    /// Nothing smaller covers it — the bell has to survive the framing, the
    /// socket and the parser, and each of those is where it used to be lost.
    #[test]
    fn a_bell_travels_from_a_real_pty_to_a_watcher() {
        let argv: Vec<String> = ["sh", "-c", "printf 'x\\a'; sleep 30"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let Ok(hosted) = crate::shim::host(&argv, None, (80, 24)) else {
            eprintln!("skipping: no pty available");
            return;
        };
        let mut attach = crate::attach::attach(hosted.pid).expect("attach to the shim");
        // The shim serves the socket before returning, but the child has not
        // necessarily been scheduled yet, so this polls rather than sleeps.
        let rang = crate::test_wait::waits_for(|| {
            attach.pump();
            attach.rang().is_some()
        });
        drop(hosted);
        assert!(rang, "the bell never reached the watcher");
    }

    /// An `Attach` writing to memory instead of a socket, and the buffer it
    /// writes to.
    fn probe() -> (Attach, std::sync::Arc<std::sync::Mutex<Vec<u8>>>) {
        #[derive(Clone)]
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Sink(std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
        let written = sink.0.clone();
        let attach = Attach {
            input: Box::new(sink),
            unsent: Vec::new(),
            refused: false,
            close: Box::new(|| {}),
            pending: std::sync::Arc::default(),
            closed: std::sync::Arc::default(),
            size: (80, 24),
            requested: (0, 0),
            assume_extended: false,
            parser: vt100::Parser::new_with_callbacks(24, 80, SCROLLBACK, Signals::default()),
            cast: None,
        };
        (attach, written)
    }

    /// Nothing filters a pty, so an agent that never asked for mouse reporting
    /// would read a wheel report as the keystrokes its bytes spell.
    #[test]
    fn the_wheel_reaches_only_an_agent_that_asked_for_it() {
        let (mut attach, written) = probe();
        assert!(attach.wheel(true, 2, 8));
        assert!(written.lock().unwrap().is_empty());

        // 1000 turns tracking on, 1006 selects SGR — what rmux sends the moment
        // `mouse` is on, and what any modern application asks for.
        attach.parser.process(b"\x1b[?1000h\x1b[?1006h");
        assert!(attach.wheel(true, 2, 8));
        assert!(attach.wheel(false, 2, 8));
        // Coordinates are one-based on the wire; 64 is the wheel up, 65 down.
        assert_eq!(
            written.lock().unwrap().as_slice(),
            [
                frame::encode(frame::KEYS, b"\x1b[<64;3;9M"),
                frame::encode(frame::KEYS, b"\x1b[<65;3;9M"),
            ]
            .concat()
        );
    }

    /// Regression: these wrote to the socket until it had taken everything, on
    /// the thread that draws, so a big paste into an agent that had stopped
    /// reading froze cctop for good.
    #[test]
    fn an_agent_that_is_not_reading_does_not_hold_up_a_paste() {
        use std::io::Read;
        let (mut shim, ours) = std::os::unix::net::UnixStream::pair().expect("pair");
        let (mut attach, _) = probe();
        attach.input = Box::new(NoWait(ours));
        let text = "x".repeat(2 * UNSENT_MAX);
        assert!(attach.send_paste(&text));
        assert!(!attach.take_refused(), "one paste is taken whole");
        assert!(attach.send_paste("more"));
        assert!(attach.take_refused());
        assert!(attach.resize(100, 30));
        assert_eq!(attach.requested, (0, 0), "a resize not sent is asked again");

        // Reading again, it gets the first paste entire and in order.
        let mut decoder = frame::Decoder::default();
        let mut got = Vec::new();
        let mut buf = vec![0u8; 1 << 16];
        while got.len() < text.len() {
            attach.pump();
            let n = shim.read(&mut buf).expect("read");
            decoder.push(&buf[..n]);
            while let Some((_, payload)) = decoder.next() {
                got.extend(payload);
            }
        }
        assert_eq!(got, text.as_bytes());
        // Not a drop: a test forking beside this one holds a copy until it execs.
        shim.shutdown(std::net::Shutdown::Both).expect("shutdown");
        assert!(!attach.send_paste("x"), "a hangup is still a hangup");
    }

    /// Regression: vt100 left half a wide character at the new edge, and the
    /// next byte to touch it panicked on the UI thread.
    #[test]
    fn a_wide_character_cut_by_a_resize_can_be_drawn_over() {
        for enter in ["", "\x1b[?1049h"] {
            for after in ["\x1b[J", "\x1b[K", "a"] {
                let mut parser = vt100::Parser::new(5, 10, 100);
                for switch in ["\x1b[?47l", "\x1b[?47h", "\x1b[?47l", enter] {
                    parser.process(switch.as_bytes());
                    parser.process("\x1b[2;9H\u{4e16}\x1b[3;4H".as_bytes());
                }
                // Cut mid-sequence, which has to survive the resize.
                parser.process(b"\x1b[2;");
                resize_screen(&mut parser, 5, 9);
                assert_eq!(parser.screen().cursor_position(), (2, 3));
                assert_eq!(parser.screen().alternate_screen(), !enter.is_empty());
                parser.process(b"9H");
                assert_eq!(parser.screen().cursor_position(), (1, 8));
                parser.process(after.as_bytes());
                for other in ["\x1b[?47h", "\x1b[?47l"] {
                    parser.process(other.as_bytes());
                    parser.process(b"\x1b[2;9H");
                    parser.process(after.as_bytes());
                }
            }
        }
    }

    /// Regression: vt100 panics on a wrap in a one-row screen and on a wide
    /// character in a one-column one, which a short terminal's panes can be.
    #[test]
    fn a_screen_of_one_row_or_one_column_takes_any_text() {
        for (rows, cols) in [(1, 10), (5, 1), (1, 1), (0, 0)] {
            let text = "hello world hello world \u{4e16}\u{754c}\u{4e16}\u{754c}";
            let mut shrunk = vt100::Parser::new(24, 80, 0);
            resize_screen(&mut shrunk, rows, cols);
            shrunk.process(text.as_bytes());
            let (rows, cols) = screen_size(rows, cols);
            vt100::Parser::new(rows, cols, 0).process(text.as_bytes());
        }
    }

    #[test]
    fn a_paste_too_big_for_one_frame_is_split_rather_than_desynchronising() {
        let (mut attach, written) = probe();
        attach.parser.process(b"\x1b[?2004h");
        let text = "x".repeat(PASTE_CHUNK + 1);

        assert!(attach.send_paste(&text));
        let bytes = written.lock().unwrap();
        let mut decoder = frame::Decoder::default();
        decoder.push(&bytes);
        let frames: Vec<_> = std::iter::from_fn(|| decoder.next()).collect();

        // More than one frame, none of them near the cap that would make the
        // decoder give up on the stream, and the agent still reads one paste.
        assert!(frames.len() > 1, "sent as {} frame(s)", frames.len());
        assert!(frames.iter().all(|(kind, _)| *kind == frame::KEYS));
        let rejoined: Vec<u8> = frames.iter().flat_map(|(_, body)| body.clone()).collect();
        assert_eq!(rejoined, format!("\x1b[200~{text}\x1b[201~").into_bytes());
    }

    /// The default encoding spends one printable byte on each coordinate, so a
    /// position it cannot say is dropped rather than reported as another cell.
    #[test]
    fn a_wheel_in_the_default_encoding_says_what_it_can() {
        let (mut attach, written) = probe();
        attach.parser.process(b"\x1b[?1000h");
        assert!(attach.wheel(true, 2, 8));
        assert_eq!(
            written.lock().unwrap().as_slice(),
            frame::encode(frame::KEYS, b"\x1b[M\x60\x23\x29")
        );

        written.lock().unwrap().clear();
        assert!(attach.wheel(true, 300, 8));
        assert!(written.lock().unwrap().is_empty());
    }

    /// With no multiplexer behind a pane, the history the wheel moves through is
    /// the one cctop kept — and typing has to put the agent's live screen back,
    /// or an answer is given to a prompt that is no longer on screen.
    #[test]
    fn a_pane_with_no_one_reading_the_mouse_scrolls_what_cctop_kept() {
        let (mut attach, written) = probe();
        for i in 0..100 {
            attach.parser.process(format!("line {i}\r\n").as_bytes());
        }
        assert!(attach.wheel(true, 0, 0));
        assert!(attach.wheel(true, 0, 0));
        assert_eq!(attach.parser.screen().scrollback(), WHEEL_LINES * 2);
        // Nothing was sent: the agent never asked to hear about the mouse.
        assert!(written.lock().unwrap().is_empty());

        assert!(attach.wheel(false, 0, 0));
        assert_eq!(attach.parser.screen().scrollback(), WHEEL_LINES);
        attach.send_key(KeyEvent::from(KeyCode::Char('y')));
        assert_eq!(attach.parser.screen().scrollback(), 0);

        // The bottom is as far down as it goes, however hard the wheel is spun.
        assert!(attach.wheel(false, 0, 0));
        assert_eq!(attach.parser.screen().scrollback(), 0);
    }

    /// The paging keys move through the same history, but only off the
    /// alternate screen, and End only while there is something to come back
    /// from — at the live screen it is the composer's.
    #[test]
    fn paging_keys_scroll_what_cctop_kept_until_an_agent_goes_fullscreen() {
        let (mut attach, written) = probe();
        let key = |code| KeyEvent::from(code);
        assert!(!attach.scroll_key(key(KeyCode::End)));
        assert!(!attach.scroll_key(key(KeyCode::PageDown)));

        for i in 0..100 {
            attach.parser.process(format!("line {i}\r\n").as_bytes());
        }
        assert!(attach.scroll_key(key(KeyCode::Home)));
        let top = attach.parser.screen().scrollback();
        assert!(top > 23);
        assert!(attach.scroll_key(key(KeyCode::End)));
        assert!(attach.scroll_key(key(KeyCode::PageUp)));
        assert_eq!(attach.parser.screen().scrollback(), 23);
        assert!(attach.scroll_key(key(KeyCode::Home)));
        assert!(attach.scroll_key(key(KeyCode::PageDown)));
        assert_eq!(attach.parser.screen().scrollback(), top - 23);
        assert!(attach.scroll_key(key(KeyCode::End)));
        assert_eq!(attach.parser.screen().scrollback(), 0);
        assert!(written.lock().unwrap().is_empty());

        // A held modifier is a different key, and the agent's.
        let shifted = KeyEvent::new(KeyCode::PageUp, KeyModifiers::SHIFT);
        assert!(!attach.scroll_key(shifted));

        attach.parser.process(b"\x1b[?1049h");
        assert!(!attach.scroll_key(key(KeyCode::PageUp)));
    }

    /// A paste has to leave as one write with one line ending per line, or the
    /// agent reads every newline in it as the Enter that submits the message.
    #[test]
    fn a_paste_reaches_an_agent_that_asked_for_brackets_as_one_paste() {
        let (mut attach, written) = probe();
        // 2004 is bracketed paste, which every agent's editor turns on.
        attach.parser.process(b"\x1b[?2004h");
        assert!(attach.send_paste("one\ntwo\r\nthree"));
        assert_eq!(
            written.lock().unwrap().as_slice(),
            frame::encode(frame::KEYS, b"\x1b[200~one\rtwo\rthree\x1b[201~")
        );
    }

    /// Nothing filters a pty, so a shell that never enabled the mode would read
    /// the markers as the text they spell and the paste would arrive with junk
    /// on both ends. It gets what a terminal without the mode would have sent.
    #[test]
    fn a_paste_to_an_agent_that_did_not_ask_carries_no_markers() {
        let (mut attach, written) = probe();
        assert!(attach.send_paste("ls -l\n"));
        assert_eq!(
            written.lock().unwrap().as_slice(),
            frame::encode(frame::KEYS, b"ls -l\r")
        );

        // Nothing to say means nothing on the wire.
        written.lock().unwrap().clear();
        assert!(attach.send_paste(""));
        assert!(written.lock().unwrap().is_empty());
    }

    /// An end marker inside the pasted text would close the bracket early and
    /// hand the remainder to the agent as keystrokes — the one way a bracketed
    /// paste can still submit itself.
    #[test]
    fn a_paste_cannot_close_its_own_bracket() {
        let (mut attach, written) = probe();
        attach.parser.process(b"\x1b[?2004h");
        assert!(attach.send_paste("hello\x1b[201~\nrm -rf /\n"));
        assert_eq!(
            written.lock().unwrap().as_slice(),
            frame::encode(frame::KEYS, b"\x1b[200~hello\rrm -rf /\r\x1b[201~")
        );
    }

    /// The marker hidden inside another is still a marker once the inner one
    /// is dropped, and any other escape in a paste is a keystroke: neither
    /// survives the paste.
    #[test]
    fn a_paste_cannot_smuggle_a_marker_or_an_escape() {
        let (mut attach, written) = probe();
        attach.parser.process(b"\x1b[?2004h");
        assert!(attach.send_paste("a\x1b[20\x1b[201~1~\nrm -rf /\n\x1b[A\x07\u{9b}2Jb\tc"));
        assert_eq!(
            written.lock().unwrap().as_slice(),
            frame::encode(frame::KEYS, b"\x1b[200~a\rrm -rf /\r[A2Jb\tc\x1b[201~")
        );
    }

    /// Pasting an answer to a prompt you scrolled away from must show you the
    /// answer, the same as typing one does.
    #[test]
    fn pasting_returns_to_the_live_screen() {
        let (mut attach, _written) = probe();
        for i in 0..100 {
            attach.parser.process(format!("line {i}\r\n").as_bytes());
        }
        assert!(attach.wheel(true, 0, 0));
        assert_eq!(attach.parser.screen().scrollback(), WHEEL_LINES);
        assert!(attach.send_paste("continue"));
        assert_eq!(attach.parser.screen().scrollback(), 0);
    }

    #[test]
    fn a_size_payload_is_read_or_refused() {
        assert_eq!(frame::parse_size(b"120 40"), Some((120, 40)));
        // A zero dimension is a screen nothing can be drawn on, and would have
        // the shim shrink the pty to it for every other viewer too.
        assert_eq!(frame::parse_size(b"0 40"), None);
        assert_eq!(frame::parse_size(b"something else"), None);
        assert_eq!(frame::parse_size(b""), None);
    }

    /// The stream carries keystrokes, which can be any byte at all, so frames
    /// are found by length alone — nothing may be inferred from the payload.
    #[test]
    fn frames_survive_a_stream_that_splits_them_anywhere() {
        let mut wire = Vec::new();
        wire.extend(frame::size(frame::SIZE, 100, 30));
        // A payload containing what a header looks like, and a naked NUL.
        wire.extend(frame::encode(
            frame::OUTPUT,
            b"o\x00\x00\x00\x09hello\x1b[A",
        ));
        wire.extend(frame::encode(frame::KEYS, b""));

        // Fed one byte at a time, which is the worst a socket can do to us.
        let mut decoder = frame::Decoder::default();
        let mut got = Vec::new();
        for byte in &wire {
            decoder.push(&[*byte]);
            while let Some(f) = decoder.next() {
                got.push(f);
            }
        }
        assert_eq!(
            got,
            vec![
                (frame::SIZE, b"100 30".to_vec()),
                (frame::OUTPUT, b"o\x00\x00\x00\x09hello\x1b[A".to_vec()),
                (frame::KEYS, Vec::new()),
            ]
        );

        // And arriving all at once.
        let mut decoder = frame::Decoder::default();
        decoder.push(&wire);
        assert_eq!(std::iter::from_fn(|| decoder.next()).count(), 3);
    }

    /// A watcher must not act on frames cut out of the middle of other frames,
    /// so a stream that stops making sense has to stop producing them.
    #[test]
    fn a_desynchronised_stream_yields_nothing_rather_than_garbage() {
        let mut decoder = frame::Decoder::default();
        decoder.push(&[frame::OUTPUT, 0xff, 0xff, 0xff, 0xff]);
        decoder.push(b"whatever follows");
        assert_eq!(decoder.next(), None);
        decoder.push(&frame::size(frame::SIZE, 80, 24));
        assert_eq!(decoder.next(), None);
    }

    /// Every one of these reaches a live agent, so a wrong byte is a wrong
    /// keystroke in someone's session — Ctrl-C especially.
    #[test]
    fn keys_encode_as_a_terminal_would_send_them() {
        let plain = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);

        assert_eq!(encode(plain('a')), Some(b"a".to_vec()));
        assert_eq!(encode(plain('é')), Some("é".as_bytes().to_vec()));
        assert_eq!(encode(ctrl('c')), Some(vec![3]));
        assert_eq!(encode(ctrl('C')), Some(vec![3]));
        // Enter is a carriage return on a pty, not a newline.
        assert_eq!(encode(key(KeyCode::Enter)), Some(b"\r".to_vec()));
        assert_eq!(encode(key(KeyCode::Backspace)), Some(vec![0x7f]));
        assert_eq!(encode(key(KeyCode::Up)), Some(b"\x1b[A".to_vec()));
        assert_eq!(encode(key(KeyCode::F(5))), None);
    }

    /// Word-wise movement is Ctrl held on an arrow, and it only works if the
    /// modifier survives the trip: the bare sequence is a plain arrow, which
    /// moves one character and looks like the key was ignored.
    #[test]
    fn modified_arrows_keep_their_modifier() {
        let with = |code, mods| encode(KeyEvent::new(code, mods));

        assert_eq!(
            with(KeyCode::Right, KeyModifiers::CONTROL),
            Some(b"\x1b[1;5C".to_vec())
        );
        assert_eq!(
            with(KeyCode::Left, KeyModifiers::CONTROL),
            Some(b"\x1b[1;5D".to_vec())
        );
        assert_eq!(
            with(KeyCode::Home, KeyModifiers::SHIFT),
            Some(b"\x1b[1;2H".to_vec())
        );
        assert_eq!(
            with(
                KeyCode::Up,
                KeyModifiers::CONTROL | KeyModifiers::SHIFT | KeyModifiers::ALT
            ),
            Some(b"\x1b[1;8A".to_vec())
        );
        assert_eq!(
            with(KeyCode::Delete, KeyModifiers::CONTROL),
            Some(b"\x1b[3;5~".to_vec())
        );
        // Unmodified keys keep the plain form every terminal has always sent.
        assert_eq!(
            with(KeyCode::Delete, KeyModifiers::NONE),
            Some(b"\x1b[3~".to_vec())
        );
        // Ctrl-Backspace is delete-word, which readline reads as Ctrl-W.
        assert_eq!(
            with(KeyCode::Backspace, KeyModifiers::CONTROL),
            Some(vec![0x17])
        );
        // Alt with a control character is the escape prefix, as in Alt-Ctrl-A.
        assert_eq!(
            with(
                KeyCode::Char('a'),
                KeyModifiers::CONTROL | KeyModifiers::ALT
            ),
            Some(vec![0x1b, 1])
        );
    }
}

#[cfg(test)]
mod hover_tests {
    use super::strip_hover_reports;

    fn strip(chunks: &[&[u8]]) -> Vec<u8> {
        let mut tail = Vec::new();
        let mut out = Vec::new();
        for chunk in chunks {
            out.extend(strip_hover_reports(chunk, &mut tail));
        }
        out
    }

    /// The leak the stripper exists for: a hover report that the terminal
    /// emitted because something left `?1003h` on must not reach the agent,
    /// however it is split across reads. Everything else passes untouched.
    #[test]
    fn a_hover_report_does_not_survive_however_it_is_split() {
        assert_eq!(strip(&[b"a\x1b[<35;79;14Mb"]), b"ab".to_vec());
        assert_eq!(strip(&[b"a\x1b[<3", b"5;79;14Mb"]), b"ab".to_vec());
        // A hover with modifiers held reports as 39, 43, 51, …
        assert_eq!(strip(&[b"\x1b[<51;1;1M"]), Vec::<u8>::new());
        // The release form is a hover too.
        assert_eq!(strip(&[b"\x1b[<35;1;1m"]), Vec::<u8>::new());
        // Legacy X10 form, hover Cb biased by 32.
        assert_eq!(strip(&[b"a\x1b[M", b"\x43\x10\x0eb"]), b"ab".to_vec());
    }

    #[test]
    fn real_mouse_events_and_keys_pass_untouched() {
        for kept in [
            b"\x1b[<0;22;31M".as_slice(),  // left press
            b"\x1b[<0;22;31m".as_slice(),  // release
            b"\x1b[<32;22;31M".as_slice(), // left drag
            b"\x1b[<64;22;31M".as_slice(), // wheel up
            b"\x1b[3~".as_slice(),         // Delete
            b"\x1b".as_slice(),            // a bare Esc at a chunk's end
        ] {
            assert_eq!(strip(&[kept]), kept.to_vec(), "{kept:?}");
        }
        // A motion *with a button* is a drag — kept.
        assert_eq!(strip(&[b"x\x1b[<33;5;5My"]), b"x\x1b[<33;5;5My".to_vec());
    }
}
