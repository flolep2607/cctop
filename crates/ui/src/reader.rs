//! The conversation reader: a session's transcript, full-screen, in the
//! terminal.
//!
//! It is the terminal half of what `cctop serve` shows a browser, over the same
//! [`chat::build`] — so every harness the web view reads, this reads, and a
//! remote row's conversation arrives over ssh as the same document. Somebody on
//! an ssh session with no browser to open gets the whole of it here.
//!
//! Laid out once per width, not once per frame. A long session paged back with
//! `u` is thousands of turns and tens of thousands of rows, and re-rendering
//! every reply's markdown on every frame — the dashboard redraws at ten a
//! second — would freeze the screen it is drawn on. So each turn is laid out
//! into a [`Block`] and kept; a frame copies only the rows it shows. Opening
//! one turn's tools, or a page of older turns arriving, lays out only the
//! turns that changed. Only a new width lays out everything again, which it
//! has to.
//!
//! [`chat::build`]: cctop_core::chat::build

use super::hyperlink;
use super::markdown::Link;
use super::share;
use super::theme;
use super::{App, ChatView, Mode};
use cctop_core::chat::{Conversation, ToolUse, Turn};
use cctop_core::session::Session;
use chrono::{DateTime, Local, Utc};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block as Border, BorderType, Clear, Paragraph};
use std::collections::HashMap;

/// The widest the text runs, however wide the terminal. Prose past about a
/// hundred and twenty columns is read by moving the head, not the eyes; on a
/// wider screen the column is centred instead.
const MAX_TEXT: usize = 120;

/// Rows a wheel notch scrolls.
const WHEEL: usize = 3;

/// A conversation laid out to one width.
pub struct Laid {
    width: usize,
    raw: bool,
    blocks: Vec<Block>,
    /// The row each block starts on; `starts[i] + blocks[i].lines.len()` is the
    /// next one's.
    starts: Vec<usize>,
    total: usize,
    /// How many blocks this view has laid out from scratch, kept ones not
    /// counted, over every layout so far. What the tests ask to tell a kept
    /// layout from a new one: the address of a block's lines, which they once
    /// compared, is one the allocator is free to hand straight back.
    #[cfg(test)]
    made: usize,
}

/// One turn laid out — or the note above them all, which is the block with no
/// `seq`.
struct Block {
    seq: Option<usize>,
    /// Whether its tools were laid out in full, which is the other half of
    /// what makes a kept block still right.
    open: bool,
    has_tools: bool,
    /// When it was said, for the age drawn after the header at paint time —
    /// an age laid out once would go stale while the reader sat open.
    ts: Option<DateTime<Utc>>,
    lines: Vec<Line<'static>>,
    links: Vec<Link>,
    /// Each row's text, lower-cased a character at a time so a character
    /// index here is one in the row — what search matches against and
    /// highlights by.
    plain: Vec<Vec<char>>,
    /// The subagents this turn started, by the row their call's line is on —
    /// what `a` opens.
    agents: Vec<(usize, cctop_core::chat::AgentCall)>,
}

/// `/`, and what it found.
#[derive(Default)]
pub struct Search {
    pub query: String,
    /// The query is still being typed; keys go to it, not to the scroll.
    pub typing: bool,
    /// Land on the first hit as soon as there is a layout to land in.
    ///
    /// Set when the reader was opened *for* a match: the table's transcript
    /// search found this session by a term, and arriving at the top of the
    /// conversation when the term is two thousand lines down is arriving in the
    /// wrong place. Cleared as soon as it has been honoured, so a later fold
    /// does not drag the view back to it.
    jump: bool,
    /// A phrase of the turn to land in, for a reader opened on a recall
    /// passage: the jump goes to the first hit inside that turn, or to the
    /// turn when there is none. Folded as [`super::recall::fold`] folds.
    anchor: Option<String>,
    /// Older pages already asked for while looking for `anchor`.
    paged: usize,
    /// Rows the query is on, top to bottom.
    hits: Vec<usize>,
    /// Which of `hits` `n` and `N` last landed on.
    current: Option<usize>,
    /// Where the view stood when `/` was pressed: typing searches forward
    /// from here, and `Esc` puts the view back.
    origin: usize,
}

impl Search {
    /// A search already made, waiting for a layout to be made against.
    ///
    /// Not typing: the query is not the reader's to edit on arrival, it is the
    /// answer to a question already asked on the other side of the table.
    pub fn for_match(query: &str) -> Search {
        Search {
            query: query.to_string(),
            typing: false,
            jump: true,
            ..Search::default()
        }
    }

    /// A search made from a recall passage: `word` to highlight, and the turn
    /// `anchor` is from to land in. See [`super::recall::landing`].
    pub fn for_passage(word: &str, anchor: &str) -> Search {
        Search {
            anchor: (!anchor.is_empty()).then(|| anchor.to_string()),
            ..Search::for_match(word)
        }
    }

    /// Take the pending jump, if one is owed.
    fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jump)
    }

    /// Whether the jump is still looking for a turn that is not in the window
    /// read so far.
    fn seeking(&self, conv: &Conversation) -> bool {
        self.jump
            && self
                .anchor
                .as_deref()
                .is_some_and(|a| anchor_turn(conv, a).is_none())
    }
}

/// Pages older than the first a reader opened on a passage reads back through
/// looking for it: two hundred turns each, so a thousand turns back. Further
/// than that it lands on the word's first hit in what it has, and `u` reads on.
const SEEK_PAGES: usize = 5;

impl ChatView {
    /// The page to read next when a recall passage's turn is not in what has
    /// been read yet: the one before the oldest turn here, as `u` would ask
    /// for. `None` once it is found, there is nothing older, or
    /// [`SEEK_PAGES`] have been read.
    pub(super) fn seek_older(&mut self) -> Option<usize> {
        let conv = self.conversation.as_ref()?;
        if self.fetching
            || conv.earlier == 0
            || self.search.paged >= SEEK_PAGES
            || !self.search.seeking(conv)
        {
            return None;
        }
        let before = conv.turns.first()?.seq;
        self.search.paged += 1;
        Some(before)
    }
}

/// The turn whose text holds `anchor`, by sequence number.
fn anchor_turn(conv: &Conversation, anchor: &str) -> Option<usize> {
    conv.turns
        .iter()
        .find(|t| super::recall::fold(&t.text).contains(anchor))
        .map(|t| t.seq)
}

impl Laid {
    fn max_top(&self, visible: usize) -> usize {
        self.total.saturating_sub(visible)
    }

    /// The block row `row` falls in.
    fn block_at(&self, row: usize) -> usize {
        self.starts.partition_point(|&s| s <= row).saturating_sub(1)
    }

    fn row(&self, row: usize) -> Option<(&Block, usize)> {
        let b = self.block_at(row);
        let block = self.blocks.get(b)?;
        let at = row.checked_sub(self.starts[b])?;
        (at < block.lines.len()).then_some((block, at))
    }

    /// Every row the lower-cased `query` appears on.
    fn find(&self, query: &[char]) -> Vec<usize> {
        if query.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (block, start) in self.blocks.iter().zip(&self.starts) {
            for (i, row) in block.plain.iter().enumerate() {
                if !matches_in(row, query).is_empty() {
                    hits.push(start + i);
                }
            }
        }
        hits
    }
}

impl ChatView {
    fn laid_total(&self) -> usize {
        self.laid.as_ref().map_or(0, |l| l.total)
    }

    fn max_top(&self) -> usize {
        self.laid_total().saturating_sub(self.visible)
    }

    /// The row at the top of the view. `back` is kept from the end — see its
    /// field — so the top is worked out from it, not stored.
    fn top(&self) -> usize {
        self.max_top().saturating_sub(self.back)
    }

    fn set_top(&mut self, top: usize) {
        self.back = self.max_top().saturating_sub(top.min(self.max_top()));
    }

    /// Put `row` a third of the way down, where it reads with some of what led
    /// to it above.
    fn show_row(&mut self, row: usize) {
        self.set_top(row.saturating_sub(self.visible / 3));
    }

    fn scroll_up(&mut self, rows: usize) {
        self.back = (self.back + rows).min(self.max_top());
    }

    fn scroll_down(&mut self, rows: usize) {
        self.back = self.back.saturating_sub(rows);
    }

    /// Whether `seq`'s tool calls are drawn in full: `t` sets the default for
    /// all of them, and `Enter` flips one turn against it.
    fn is_open(&self, seq: usize) -> bool {
        self.tools_open != self.opened.contains(&seq)
    }

    /// The turn whose tools `Enter` opens: the first on screen, from the top,
    /// that has any — the turn being read, or the next one down when that one
    /// made no calls.
    fn turn_to_open(&self) -> Option<usize> {
        let laid = self.laid.as_ref()?;
        let top = self.top();
        let bottom = top + self.visible;
        (laid.block_at(top)..laid.blocks.len())
            .take_while(|&b| laid.starts[b] < bottom)
            .find(|&b| laid.blocks[b].has_tools)
            .and_then(|b| laid.blocks[b].seq)
    }

    /// The subagent `a` opens: the first whose call's line is on screen, from
    /// the top — scrolling a line moves it onto the next of several.
    fn agent_to_open(&self) -> Option<&cctop_core::chat::AgentCall> {
        let laid = self.laid.as_ref()?;
        let top = self.top();
        let bottom = top + self.visible;
        (laid.block_at(top)..laid.blocks.len())
            .take_while(|&b| laid.starts[b] < bottom)
            .flat_map(|b| {
                laid.blocks[b]
                    .agents
                    .iter()
                    .map(move |(row, call)| (laid.starts[b] + row, call))
            })
            .find(|(row, _)| (top..bottom).contains(row))
            .map(|(_, call)| call)
    }

    /// The query's hits in the current layout, and the view moved to the first
    /// one at or below `from`.
    fn search_from(&mut self, from: usize) {
        let query: Vec<char> = lower(&self.search.query);
        self.search.hits = self
            .laid
            .as_ref()
            .map(|l| l.find(&query))
            .unwrap_or_default();
        self.search.current = self.search.hits.iter().position(|&h| h >= from).or((!self
            .search
            .hits
            .is_empty())
        .then_some(0));
        if let Some(i) = self.search.current {
            self.show_row(self.search.hits[i]);
        }
    }

    /// `n` and `N`: the next hit below the one last landed on, or above it,
    /// wrapping at the ends like the table's search does.
    fn step_hit(&mut self, forward: bool) {
        let n = self.search.hits.len();
        if n == 0 {
            return;
        }
        let i = match self.search.current {
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None => 0,
        };
        self.search.current = Some(i);
        self.show_row(self.search.hits[i]);
    }

    fn clear_search(&mut self) {
        self.search = Search::default();
    }
}

impl App {
    /// A key in the reader.
    ///
    /// There is nothing here that can touch the session: it is a transcript
    /// being read, not a terminal being driven.
    pub(super) fn on_key_conversation(&mut self, key: KeyEvent) {
        self.needs_redraw = true;
        let Some(view) = &mut self.chat else {
            self.mode = Mode::List;
            return;
        };
        if view.search.typing {
            return on_key_search(view, key);
        }
        let page = view.visible.saturating_sub(2).max(1);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') => self.close_conversation(),
            // A search on screen goes first, as it does in the table: one Esc
            // to stop looking, another to leave.
            KeyCode::Esc if !view.search.query.is_empty() => view.clear_search(),
            // Out of an agent's turns, back to the conversation that started
            // it, where it was left.
            KeyCode::Esc if view.parent.is_some() => self.close_agent(),
            KeyCode::Esc => self.close_conversation(),
            KeyCode::Char('a') => self.open_agent(),
            KeyCode::Char('d') if ctrl => view.scroll_down(page / 2),
            KeyCode::Char('u') if ctrl => view.scroll_up(page / 2),
            KeyCode::Down | KeyCode::Char('j') => view.scroll_down(1),
            KeyCode::Up | KeyCode::Char('k') => view.scroll_up(1),
            KeyCode::PageDown | KeyCode::Char(' ') => view.scroll_down(page),
            KeyCode::PageUp | KeyCode::Char('b') => view.scroll_up(page),
            // The start, and the live edge the reader opened on.
            KeyCode::Home | KeyCode::Char('g') => view.back = view.max_top(),
            KeyCode::End | KeyCode::Char('G') => view.back = 0,
            // A turn at a time: the reply you opened on is usually one `[`
            // away, however much tool output sits under it.
            KeyCode::Char('[') => {
                let top = view.top();
                if let Some(laid) = &view.laid {
                    let b = laid.block_at(top);
                    // The header of the turn being read, when it is above the
                    // top; the one before it when it is the top. A conversation
                    // that laid out nothing readable has no starts at all, and
                    // `block_at` still answers 0 for it — so the row is looked
                    // up rather than indexed, as `row` and `turn_to_open` do.
                    let row = laid.starts.get(b).and_then(|&here| {
                        Some(match here < top {
                            true => here,
                            false => *laid.starts.get(b.checked_sub(1)?)?,
                        })
                    });
                    if let Some(row) = row {
                        view.set_top(row);
                    }
                }
            }
            KeyCode::Char(']') => {
                let top = view.top();
                if let Some(laid) = &view.laid {
                    let next = laid.starts.iter().copied().find(|&s| s > top);
                    match next {
                        Some(row) => view.set_top(row),
                        None => view.back = 0,
                    }
                }
            }
            KeyCode::Char('/') => {
                view.search = Search {
                    typing: true,
                    origin: view.top(),
                    ..Search::default()
                };
            }
            KeyCode::Char('n') => view.step_hit(true),
            KeyCode::Char('N') => view.step_hit(false),
            // Every tool call at once, or back to one line each.
            KeyCode::Char('t') => {
                view.tools_open = !view.tools_open;
                view.opened.clear();
                view.relayout(true);
            }
            // The tools of the turn being read, and only those.
            KeyCode::Enter | KeyCode::Char('x') => {
                if let Some(seq) = view.turn_to_open() {
                    if !view.opened.remove(&seq) {
                        view.opened.insert(seq);
                    }
                    view.relayout(true);
                }
            }
            // The source, for when what matters is the exact characters.
            KeyCode::Char('m') => {
                view.raw = !view.raw;
                view.relayout(true);
            }
            // `u` for "earlier": the window grows at the top, which a
            // bottom-anchored scroll survives without moving a line.
            KeyCode::Char('u') => {
                let before = match view.fetching {
                    true => None,
                    false => view
                        .conversation
                        .as_ref()
                        .filter(|c| c.earlier > 0)
                        .and_then(|c| c.turns.first().map(|t| t.seq)),
                };
                if let Some(seq) = before {
                    self.fetch_chat(Some(seq));
                }
            }
            _ => {}
        }
    }

    /// The wheel in the reader, which covers the whole screen and so answers
    /// it wherever the pointer is.
    pub(super) fn on_wheel_conversation(&mut self, up: bool) {
        if let Some(view) = &mut self.chat {
            match up {
                true => view.scroll_up(WHEEL),
                false => view.scroll_down(WHEEL),
            }
        }
    }

    fn close_conversation(&mut self) {
        // Back to the recall list when that is where it was opened from: the
        // next passage is usually the next thing to read.
        self.mode = match self.recall {
            Some(_) => Mode::Recall,
            None => Mode::List,
        };
        self.chat = None;
    }

    /// `a`: the subagent on screen, its own turns in place of these, with
    /// these kept to come back to.
    fn open_agent(&mut self) {
        let Some(view) = self.chat.take() else {
            return;
        };
        let Some(agent) = view.agent_to_open().cloned() else {
            self.chat = Some(view);
            self.set_status("No agent call on screen — scroll one into view");
            return;
        };
        let mut child = ChatView::new(view.session.clone(), view.reach.clone());
        child.agent = Some(agent);
        child.parent = Some(Box::new(view));
        self.chat = Some(child);
        self.fetch_chat(None);
    }

    fn close_agent(&mut self) {
        let Some(parent) = self.chat.as_mut().and_then(|v| v.parent.take()) else {
            return;
        };
        let mut parent = *parent;
        // A page it asked for while the agent was open was answered into the
        // agent's view and dropped there, so it is asked for again.
        let refetch = parent.fetching;
        parent.fetching = false;
        let before = parent
            .conversation
            .as_ref()
            .and_then(|c| c.turns.first().map(|t| t.seq));
        self.chat = Some(parent);
        if refetch {
            self.fetch_chat(before);
        }
    }
}

/// A key while the query is being typed.
///
/// Every keystroke searches again, from where the view stood when `/` was
/// pressed — the view follows the query as it narrows, the way `less` does.
fn on_key_search(view: &mut ChatView, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            let origin = view.search.origin;
            view.clear_search();
            view.set_top(origin);
        }
        // Kept, highlighted, for `n` and `N`; an empty query was nothing.
        KeyCode::Enter => match view.search.query.is_empty() {
            true => view.clear_search(),
            false => view.search.typing = false,
        },
        KeyCode::Backspace => {
            view.search.query.pop();
            view.search_from(view.search.origin);
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            view.search.query.push(c);
            view.search_from(view.search.origin);
        }
        _ => {}
    }
}

impl ChatView {
    /// Lay the conversation out again, before the next frame.
    ///
    /// `hold` keeps the row at the top where it is even when the view sits at
    /// the end. A key that opens or closes something is asking to see *that*
    /// change; the live edge's usual claim — stay with the newest line — is for
    /// turns arriving, not for a fold the reader just asked for.
    pub(super) fn relayout(&mut self, hold: bool) {
        self.dirty = true;
        self.hold |= hold;
    }
}

/// Bring `view.laid` up to date with `width`, reusing every block that is
/// still right, and keep the row that was at the top at the top.
fn lay_out(view: &mut ChatView, width: usize) {
    let fresh = view
        .laid
        .as_ref()
        .is_some_and(|l| l.width == width && l.raw == view.raw && !view.dirty);
    if fresh {
        return;
    }
    let Some(conv) = &view.conversation else {
        return;
    };

    // What is at the top now, as a turn and a row into it, which is what
    // survives a relayout — a row number does not.
    let anchor = match (&view.laid, view.back > 0 || view.hold) {
        (Some(old), true) => {
            let top = old.max_top(view.visible).saturating_sub(view.back);
            let b = old.block_at(top);
            old.blocks
                .get(b)
                .map(|block| (block.seq, top - old.starts[b]))
        }
        _ => None,
    };

    #[cfg(test)]
    let mut made = view.laid.as_ref().map_or(0, |l| l.made);
    let reusable = view
        .laid
        .take()
        .filter(|l| l.width == width && l.raw == view.raw);
    let mut kept: HashMap<Option<usize>, Block> = reusable
        .map(|l| l.blocks.into_iter().map(|b| (b.seq, b)).collect())
        .unwrap_or_default();

    let who = view.session.surface.label(view.session.provider);
    // Inside a subagent's own turns, what plays the person's part is the main
    // agent's brief.
    let asked = match view.agent {
        Some(_) => "main agent",
        None => "you",
    };
    // A hand-back names its agent by id; the call that started it says which
    // agent that is and what it was doing.
    let agents: HashMap<&str, String> = conv
        .turns
        .iter()
        .flat_map(|t| &t.tools)
        .filter_map(|tool| tool.agent.as_ref())
        .map(|agent| (agent.id.as_str(), agent.title()))
        .collect();
    let mut blocks = Vec::with_capacity(conv.turns.len() + 1);
    if let Some(note) = &conv.note {
        blocks.push(kept.remove(&None).unwrap_or_else(|| {
            #[cfg(test)]
            {
                made += 1;
            }
            note_block(note, width)
        }));
    }
    for turn in &conv.turns {
        let open = view.is_open(turn.seq);
        let block = match kept.remove(&Some(turn.seq)) {
            Some(b) if b.open == open => b,
            _ => {
                #[cfg(test)]
                {
                    made += 1;
                }
                let sender = turn.agent.as_deref().and_then(|id| agents.get(id));
                turn_block(
                    &view.session,
                    who,
                    asked,
                    turn,
                    sender.map(String::as_str),
                    width,
                    view.raw,
                    open,
                )
            }
        };
        blocks.push(block);
    }
    let mut starts = Vec::with_capacity(blocks.len());
    let mut total = 0;
    for b in &blocks {
        starts.push(total);
        total += b.lines.len();
    }
    view.laid = Some(Laid {
        width,
        raw: view.raw,
        blocks,
        starts,
        total,
        #[cfg(test)]
        made,
    });
    view.dirty = false;
    view.hold = false;

    let row = anchor.and_then(|(seq, offset)| {
        let laid = view.laid.as_ref()?;
        let b = laid.blocks.iter().position(|b| b.seq == seq)?;
        Some(laid.starts[b] + offset.min(laid.blocks[b].lines.len().saturating_sub(1)))
    });
    if let Some(row) = row {
        view.set_top(row);
    }
    if !view.search.query.is_empty() {
        let query = lower(&view.search.query);
        view.search.hits = view
            .laid
            .as_ref()
            .map(|l| l.find(&query))
            .unwrap_or_default();
        view.search.current = view.search.current.filter(|&i| i < view.search.hits.len());
    }
    // An armed search is waiting to be shown the term it was opened for,
    // which it could not be until now: the conversation arrives after the
    // reader is already on screen. Taken here rather than at open so a layout
    // that turns out to hold no hit leaves the view alone instead of jumping
    // nowhere — and not while older pages are still being read for the turn a
    // recall passage is in.
    let seeking = view.fetching
        && view
            .conversation
            .as_ref()
            .is_some_and(|c| view.search.seeking(c));
    if !seeking && view.search.take_jump() {
        view.search.current = None;
        // The rows of the turn a recall passage is in, when there is one.
        let turn = view
            .search
            .anchor
            .take()
            .and_then(|a| anchor_turn(view.conversation.as_ref()?, &a))
            .and_then(|seq| {
                let laid = view.laid.as_ref()?;
                let b = laid.blocks.iter().position(|b| b.seq == Some(seq))?;
                Some(laid.starts[b]..laid.starts[b] + laid.blocks[b].lines.len())
            });
        let hit = match &turn {
            Some(rows) => view.search.hits.iter().position(|r| rows.contains(r)),
            None => (!view.search.hits.is_empty()).then_some(0),
        };
        match (hit, turn) {
            (Some(i), _) => {
                view.search.current = Some(i);
                view.show_row(view.search.hits[i]);
            }
            (None, Some(rows)) => view.show_row(rows.start),
            (None, None) => {}
        }
    }
}

fn note_block(note: &str, width: usize) -> Block {
    let mut lines: Vec<Line<'static>> = cctop_core::util::wrap(note, width)
        .into_iter()
        .map(|l| Line::styled(l, theme::dim()))
        .collect();
    lines.push(Line::default());
    finish(None, false, false, None, lines, Vec::new())
}

fn finish(
    seq: Option<usize>,
    open: bool,
    has_tools: bool,
    ts: Option<DateTime<Utc>>,
    lines: Vec<Line<'static>>,
    links: Vec<Link>,
) -> Block {
    let plain = lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .flat_map(|s| s.content.chars())
                .map(lower_char)
                .collect()
        })
        .collect();
    Block {
        seq,
        open,
        has_tools,
        ts,
        lines,
        links,
        plain,
        agents: Vec::new(),
    }
}

/// One turn, laid out to `width`.
///
/// A header names the speaker in its own colour — you in the accent, the agent
/// in its harness's hue — with the local time it was said. What you typed sits
/// behind a bar in that same accent, so a prompt is findable at a glance in a
/// page of replies. The agent's words are rendered as the markdown they were
/// written in, unless `raw` asks for the source; what the user typed is not,
/// since a prompt is rarely markdown on purpose and an asterisk in it should
/// stay one. Each tool call is one line under the text unless `open`, and a
/// tool's result keeps the colours its program printed it in (see
/// [`super::ansi`]).
#[allow(clippy::too_many_arguments)]
fn turn_block(
    session: &Session,
    agent: &str,
    asked: &str,
    turn: &Turn,
    sender: Option<&str>,
    width: usize,
    raw: bool,
    open: bool,
) -> Block {
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut links = Vec::new();
    let ts = cctop_core::util::parse_ts(&turn.ts);
    let has_tools = !turn.tools.is_empty();

    if turn.kind.as_ref() == "compaction" {
        // A seam, not something said — drawn as a rule so the eye reads it as
        // one rather than hunting for a speaker.
        let label = " compacted ";
        let side = width.saturating_sub(label.len()) / 2;
        out.push(Line::styled(
            format!("{}{label}{}", "─".repeat(side), "─".repeat(side)),
            theme::dim(),
        ));
        out.push(Line::default());
        return finish(Some(turn.seq), open, false, None, out, links);
    }

    let accent = Style::default()
        .fg(theme::colors().accent)
        .add_modifier(Modifier::BOLD);
    let reasoning = turn.kind.as_ref() == "reasoning";
    let (who, style) = match turn.role.as_ref() {
        "user" => (asked.to_string(), accent),
        "assistant" if reasoning => (
            format!("{agent} · thinking"),
            Style::default().fg(super::panels::provider_color(session)),
        ),
        "assistant" => (
            agent.to_string(),
            Style::default()
                .fg(super::panels::provider_color(session))
                .add_modifier(Modifier::BOLD),
        ),
        // Another agent's report: not the person, and not the harness either,
        // so it says who sent it rather than borrowing either label.
        _ if turn.kind.as_ref() == cctop_core::chat::AGENT_MESSAGE => (
            match sender.or(turn.from.as_deref()) {
                Some(from) => format!("from an agent · {from}"),
                None => "from an agent".to_string(),
            },
            theme::dim(),
        ),
        _ => ("system".to_string(), theme::dim()),
    };
    let mut header = vec![Span::styled(format!("● {who}"), style)];
    if let Some(ts) = ts {
        header.push(Span::styled(format!("  {}", clock(ts)), theme::dim()));
    }
    out.push(Line::from(header));

    let text_style = match reasoning {
        // The agent thinking out loud: kept dim, so the transcript's own
        // hierarchy survives the small screen.
        true => theme::dim().add_modifier(Modifier::ITALIC),
        false => theme::value(),
    };
    let body = width.saturating_sub(2).max(1);
    match turn.role.as_ref() {
        "user" => {
            let bar = Span::styled("▎ ", Style::default().fg(theme::colors().accent));
            for line in cctop_core::util::wrap(&turn.text, body) {
                out.push(Line::from(vec![
                    bar.clone(),
                    Span::styled(line, text_style),
                ]));
            }
        }
        "assistant" if !raw => {
            // Rendered text sets its own weight, so the base is the ink
            // without the bold — or `**this**` would have nothing to stand
            // out from.
            let base = text_style.remove_modifier(Modifier::BOLD);
            let md = super::markdown::render(&turn.text, body, base);
            let offset = out.len();
            links.extend(md.links.into_iter().map(|mut link| {
                link.line += offset;
                link.columns = link.columns.start + 2..link.columns.end + 2;
                link
            }));
            out.extend(md.lines.into_iter().map(|mut line| {
                line.spans.insert(0, Span::raw("  "));
                line
            }));
        }
        _ => {
            for line in cctop_core::util::wrap(&turn.text, body) {
                out.push(Line::styled(format!("  {line}"), text_style));
            }
        }
    }
    if turn.clipped {
        out.push(Line::styled(
            "  … cut here; the transcript has the rest",
            theme::dim(),
        ));
    }
    let mut agents = Vec::new();
    for tool in &turn.tools {
        if let Some(call) = &tool.agent {
            agents.push((out.len(), call.clone()));
        }
        tool_lines(tool, width, open, &mut out);
    }
    out.push(Line::default());
    let mut block = finish(Some(turn.seq), open, has_tools, ts, out, links);
    block.agents = agents;
    block
}

/// A tool call: one line when closed, with what opening it would show counted
/// at its end; its argument, result and diff under it when open.
fn tool_lines(tool: &ToolUse, width: usize, open: bool, out: &mut Vec<Line<'static>>) {
    if let Some(agent) = &tool.agent {
        return agent_lines(tool, agent, width, open, out);
    }
    let (mark, style) = match tool.failed {
        true => ("✗", theme::failed()),
        false => ("⚙", theme::dim()),
    };
    let more = tool.full.as_deref().map_or(0, |f| f.lines().count())
        + tool.result.as_deref().map_or(0, |r| r.lines().count())
        + tool.diff.len();
    let fold = match (more, open) {
        (0, _) => " ",
        (_, false) => "▸",
        (_, true) => "▾",
    };
    let counts = match (tool.added, tool.removed) {
        (0, 0) => String::new(),
        (a, r) => format!("  +{a} −{r}"),
    };
    let tail = match (more, open, &tool.result) {
        (_, _, None) => "  · running".to_string(),
        (0, _, _) | (_, true, _) => String::new(),
        (1, false, _) => "  · 1 line".to_string(),
        (n, false, _) => format!("  · {n} lines"),
    };
    let head = format!("  {fold} {mark} {}", tool.name);
    let room = width.saturating_sub(
        cctop_core::util::cells(&head)
            + cctop_core::util::cells(&counts)
            + cctop_core::util::cells(&tail)
            + 2,
    );
    let detail = cctop_core::util::truncate(
        super::ansi::strip(&tool.detail)
            .lines()
            .next()
            .unwrap_or(""),
        room,
    );
    out.push(Line::from(vec![
        Span::styled(head, style),
        Span::styled(format!("  {detail}"), theme::dim()),
        Span::styled(counts, theme::dim()),
        Span::styled(tail, theme::dim()),
    ]));
    if !open {
        return;
    }
    // The full argument only exists where it says more than the one-liner did
    // — a long command, a whole file body.
    if let Some(full) = &tool.full {
        out.extend(super::ansi::wrapped(full, theme::dim(), width, "      "));
    }
    if let Some(result) = &tool.result {
        out.extend(super::ansi::wrapped(result, theme::dim(), width, "      "));
    }
    for line in &tool.diff {
        let style = match line.starts_with('+') {
            true => theme::value(),
            false => theme::dim(),
        };
        out.push(Line::styled(
            format!("      {}", super::ansi::strip(line)),
            style,
        ));
    }
}

/// A call that started a subagent: which agent, doing what, and how far it
/// got, opening onto its report.
///
/// The call's own argument is the brief and its result, for a background
/// agent, a launch receipt meant for the model; neither says what the agent
/// did, which is what a reader opening the line wants.
fn agent_lines(
    tool: &ToolUse,
    agent: &cctop_core::chat::AgentCall,
    width: usize,
    open: bool,
    out: &mut Vec<Line<'static>>,
) {
    let (mark, style) = match agent.status.as_str() {
        "failed" => ("✗", theme::failed()),
        _ => ("⚙", theme::dim()),
    };
    let report = agent.report.as_deref().filter(|r| !r.trim().is_empty());
    let fold = match (report.is_some(), open) {
        (false, _) => " ",
        (true, false) => "▸",
        (true, true) => "▾",
    };
    let mut tail = vec![agent.size()];
    if agent.status == "running" {
        tail.push("running".into());
    }
    if agent.last_message {
        tail.push("no hand-back".into());
    }
    let tail: Vec<String> = tail.into_iter().filter(|t| !t.is_empty()).collect();
    let tail = match tail.is_empty() {
        true => String::new(),
        false => format!("  · {}", tail.join(" · ")),
    };
    let head = format!("  {fold} {mark} {}", tool.name);
    let room =
        width.saturating_sub(cctop_core::util::cells(&head) + cctop_core::util::cells(&tail) + 2);
    let title = cctop_core::util::truncate(&agent.title(), room);
    out.push(Line::from(vec![
        Span::styled(head, style),
        Span::styled(format!("  {title}"), theme::value()),
        Span::styled(tail, theme::dim()),
    ]));
    if let (true, Some(report)) = (open, report) {
        // Its last words are not its conclusion, and say so before they start.
        if agent.last_message {
            out.push(Line::styled(
                format!("      {}:", cctop_core::chat::LAST_MESSAGE_LABEL),
                theme::dim().add_modifier(Modifier::ITALIC),
            ));
        }
        out.extend(super::ansi::wrapped(report, theme::dim(), width, "      "));
    }
}

/// When a turn was said, in local time: the clock alone for today, the date
/// in front of it for anything older.
fn clock(ts: DateTime<Utc>) -> String {
    let local = ts.with_timezone(&Local);
    match local.date_naive() == Local::now().date_naive() {
        true => local.format("%H:%M").to_string(),
        false => local.format("%b %-d %H:%M").to_string(),
    }
}

/// One character lower-cased to one character, so a row's plain text and the
/// row itself stay the same length in characters. The rare character whose
/// lower case is two (`İ`) keeps the first, which is the letter a search for it
/// would type.
fn lower_char(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

pub(crate) fn lower(s: &str) -> Vec<char> {
    s.chars().map(lower_char).collect()
}

/// Where `query` occurs in `row`, as character ranges that do not overlap.
pub(crate) fn matches_in(row: &[char], query: &[char]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    if query.is_empty() || query.len() > row.len() {
        return out;
    }
    let mut i = 0;
    while i + query.len() <= row.len() {
        if row[i..i + query.len()] == *query {
            out.push(i..i + query.len());
            i += query.len();
        } else {
            i += 1;
        }
    }
    out
}

/// `line` with the characters in `ranges` drawn in `mark` over their own style
/// — spans split where a match starts or stops inside one.
pub(crate) fn highlight(
    line: &Line<'static>,
    ranges: &[std::ops::Range<usize>],
    mark: Style,
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut at = 0usize;
    for span in &line.spans {
        let chars: Vec<char> = span.content.chars().collect();
        let mut run = String::new();
        let mut lit = None;
        for c in chars {
            let on = ranges.iter().any(|r| r.contains(&at));
            if lit != Some(on) && !run.is_empty() {
                let style = match lit == Some(true) {
                    true => span.style.patch(mark),
                    false => span.style,
                };
                spans.push(Span::styled(std::mem::take(&mut run), style));
            }
            lit = Some(on);
            run.push(c);
            at += 1;
        }
        if !run.is_empty() {
            let style = match lit == Some(true) {
                true => span.style.patch(mark),
                false => span.style,
            };
            spans.push(Span::styled(run, style));
        }
    }
    Line::from(spans).style(line.style)
}

/// The reader, over the whole screen.
///
/// Full-screen rather than a box over the table: it is read for minutes, not
/// glanced at, and every column it gives back to the dashboard is one a
/// wrapped reply is longer for.
pub(super) fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(view) = &mut app.chat else {
        return;
    };
    frame.render_widget(Clear, area);

    let what = match &view.agent {
        Some(agent) => format!(
            "{} · agent of {}",
            agent.title(),
            view.session.display_label()
        ),
        None => format!("{} — conversation", view.session.display_label()),
    };
    let title = match &view.session.remote {
        // The host is worth the title room: a remote conversation is otherwise
        // indistinguishable from a local one, and knowing which machine it was
        // read off is the whole difference.
        Some(remote) => format!(" {what} · on {} ", remote.host),
        None => format!(" {what} "),
    };
    let inner = area.inner(Margin::new(1, 1));
    view.visible = inner.height as usize;
    // A space of padding either side, and no wider than prose reads.
    let width = (inner.width as usize).saturating_sub(2).clamp(1, MAX_TEXT);
    let column = Rect {
        x: inner.x + (inner.width.saturating_sub(width as u16)) / 2,
        width: width as u16,
        ..inner
    };

    // Laid out before the border is, because the footer offers `a` only when
    // an agent's call is on screen, which only the layout knows.
    lay_out(view, width);
    let block = Border::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::colors().border_hi))
        .style(theme::canvas())
        .title(Span::styled(title, theme::title()))
        .title_bottom(footer(view));
    frame.render_widget(block, area);

    match (&view.conversation, &view.error) {
        (None, None) => {
            let msg = match &view.reach {
                Some(reach) => format!("  Reading it {}…", reach.via()),
                None => "  Reading the transcript…".to_string(),
            };
            let line = Line::from(vec![
                Span::styled(format!("  {}", share::spinner_frame()), theme::title()),
                Span::styled(msg, theme::value()),
            ]);
            frame.render_widget(Paragraph::new(vec![Line::default(), line]), inner);
            return;
        }
        (None, Some(why)) => {
            let line = Line::styled(format!("  {why}"), theme::failed());
            frame.render_widget(Paragraph::new(vec![Line::default(), line]), inner);
            return;
        }
        (Some(_), _) => {}
    }

    let Some(laid) = &view.laid else {
        return;
    };
    let top = view.top();
    let now = Utc::now();
    let query = lower(&view.search.query);
    let current = view
        .search
        .current
        .and_then(|i| view.search.hits.get(i))
        .copied();
    let mut rows = Vec::with_capacity(view.visible);
    let mut links = Vec::new();
    for (i, row) in (top..laid.total.min(top + view.visible)).enumerate() {
        let Some((block, at)) = laid.row(row) else {
            break;
        };
        let mut line = block.lines[at].clone();
        if at == 0
            && let Some(ts) = block.ts
        {
            line.spans.push(Span::styled(
                format!(
                    " · {}",
                    cctop_core::util::relative_age(&ts.to_rfc3339(), &now)
                ),
                theme::dim(),
            ));
        }
        if !query.is_empty() {
            let ranges = matches_in(&block.plain[at], &query);
            if !ranges.is_empty() {
                let mark = match Some(row) == current {
                    true => theme::key_cap(),
                    false => Style::default().add_modifier(Modifier::REVERSED),
                };
                line = highlight(&line, &ranges, mark);
            }
        }
        rows.push(line);
        links.extend(
            block
                .links
                .iter()
                .filter(|l| l.line == at)
                .map(|l| (i, l.columns.clone(), l.url.clone())),
        );
    }
    frame.render_widget(Paragraph::new(rows), column);
    super::scrollbar::on_border(frame, area, laid.total, view.visible, top);
    // Links are laid over the cells the paragraph has just drawn, so they have
    // to wait for it.
    for (row, columns, url) in links {
        let start = column.x + columns.start;
        let end = (column.x + columns.end).min(column.right());
        hyperlink::link(frame.buffer_mut(), column.y + row as u16, start..end, &url);
    }
}

/// The bottom border: the query while it is typed, and otherwise the keys.
fn footer(view: &ChatView) -> Line<'static> {
    let dim = theme::dim();
    let s = &view.search;
    if s.typing {
        let count = match (s.query.is_empty(), s.hits.len()) {
            (true, _) => String::new(),
            (false, 0) => "  no match".to_string(),
            (false, n) => format!("  {n} rows"),
        };
        return Line::from(vec![
            Span::styled(" /", theme::title()),
            Span::styled(format!("{}▏", s.query), theme::value()),
            Span::styled(format!("{count} · enter keep · esc cancel "), dim),
        ]);
    }
    let mut parts: Vec<String> = Vec::new();
    if !s.query.is_empty() {
        parts.push(match (s.current, s.hits.len()) {
            (_, 0) => format!("“{}” not found", s.query),
            (Some(i), n) => format!("“{}” {} of {n} · n N", s.query, i + 1),
            (None, n) => format!("“{}” {n} · n N", s.query),
        });
    }
    // What cannot be guessed, most useful first: the border cuts the rest off
    // on a narrow terminal, and scrolling keys are the ones nobody needs told.
    parts.push("/ search".into());
    parts.push(match view.tools_open {
        true => "t fold tools".into(),
        false => "↵ tools · t all".into(),
    });
    parts.push("[ ] turn".into());
    if view.agent_to_open().is_some() {
        parts.push("a agent".into());
    }
    parts.push(match view.raw {
        true => "m rendered".into(),
        false => "m source".into(),
    });
    match &view.conversation {
        _ if view.fetching => parts.push(format!("{} loading earlier…", share::spinner_frame())),
        Some(Conversation { earlier, .. }) if *earlier > 0 => {
            parts.push(format!("u load {earlier} earlier"))
        }
        _ => {}
    }
    parts.push(match view.parent {
        Some(_) => "esc back · q close".into(),
        None => "q close".into(),
    });
    Line::styled(format!(" {} ", parts.join(" · ")), dim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cctop_core::chat::Conversation;

    fn turn(seq: usize, role: &'static str, text: &str) -> Turn {
        Turn {
            seq,
            role: role.into(),
            kind: "message".into(),
            ts: String::new(),
            text: text.into(),
            clipped: false,
            tools: Vec::new(),
            from: None,
            agent: None,
            html: None,
        }
    }

    /// The table with one session, and the recall view open on one passage
    /// of it — what Enter in that view reads.
    fn recall_on(query: &str, text: &str) -> App {
        use cctop_core::recall::{Passage, Recall};
        let mut app = crate::tests::test_app();
        app.sessions = vec![crate::tests::session("a", false, "/repo")];
        app.refilter();
        let s = &app.sessions[0];
        let mut recall = crate::recall::RecallView::default();
        recall.answer = Some(Recall {
            query: query.into(),
            passages: vec![Passage {
                session_id: s.session_id.clone(),
                harness: s.harness.clone(),
                provider: s.provider.as_str().into(),
                directory: s.label_source.clone(),
                title: None,
                last_active: s.last_active.clone(),
                passage: Some(0),
                text: text.into(),
                matched: "words",
            }],
            topical: false,
            sessions_matched: 1,
            elsewhere: 0,
        });
        app.recall = Some(recall);
        app.mode = Mode::Recall;
        app
    }

    fn filler(turns: &mut Vec<Turn>, seqs: std::ops::Range<usize>) {
        for i in seqs {
            turns.push(turn(i, "assistant", &format!("filler line {i}")));
        }
    }

    /// The row the current hit is on, as drawn.
    fn current_row_text(view: &ChatView) -> String {
        let row = view.search.hits[view.search.current.expect("landed on a hit")];
        let top = view.top();
        assert!(
            row >= top && row < top + view.visible,
            "the hit is on screen"
        );
        let (block, at) = view.laid.as_ref().expect("laid").row(row).expect("row");
        block.plain[at].iter().collect()
    }

    /// Enter on a recall passage lands on the word inside that passage's turn
    /// — not on its first mention, a hundred lines earlier — and Esc out of
    /// the reader goes back to the list it came from.
    #[test]
    fn a_recall_passage_opens_at_its_own_turn() {
        let passage = "We chose a sharded cache because the file grew past 120 MB";
        let mut app = recall_on("why is the cache sharded", passage);
        app.on_key(crate::tests::key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::Conversation);

        let mut turns = vec![turn(0, "user", "the cache came up early on")];
        filler(&mut turns, 1..40);
        turns.push(turn(40, "user", passage));
        filler(&mut turns, 41..80);
        let key = view(&app).session.key();
        app.got_chat(
            key,
            None,
            None,
            Ok(Box::new(Conversation {
                supported: true,
                turns,
                ..Default::default()
            })),
        );
        draw_chat(&mut app, 80, 20);
        let v = view(&app);
        assert_eq!(v.search.query, "cache", "the query's word, highlighted");
        assert_ne!(v.search.current, Some(0), "not the first mention");
        assert!(current_row_text(v).contains("sharded cache"));

        press(&mut app, KeyCode::Esc); // the search
        press(&mut app, KeyCode::Esc); // the reader
        assert_eq!(app.mode, Mode::Recall, "back to the list");
        assert!(app.chat.is_none());
    }

    /// A passage older than the window the reader opens on is read back for,
    /// a page at a time, before the jump is spent.
    #[test]
    fn a_recall_passage_older_than_the_window_is_paged_back_to() {
        let passage = "We chose a sharded cache because the file grew past 120 MB";
        let mut app = recall_on("sharded cache", passage);
        app.on_key(crate::tests::key(KeyCode::Enter));
        let key = view(&app).session.key();

        let mut latest = Vec::new();
        filler(&mut latest, 100..140);
        app.got_chat(
            key.clone(),
            None,
            None,
            Ok(Box::new(Conversation {
                supported: true,
                turns: latest,
                earlier: 100,
                ..Default::default()
            })),
        );
        assert!(view(&app).fetching, "asked for the page before");
        draw_chat(&mut app, 80, 20);
        assert!(view(&app).search.jump, "the jump waits for it");

        let mut older = Vec::new();
        filler(&mut older, 60..70);
        older.push(turn(70, "user", passage));
        filler(&mut older, 71..100);
        app.got_chat(
            key,
            None,
            Some(100),
            Ok(Box::new(Conversation {
                supported: true,
                turns: older,
                earlier: 60,
                ..Default::default()
            })),
        );
        assert!(!view(&app).fetching, "found: nothing more is read");
        draw_chat(&mut app, 80, 20);
        let v = view(&app);
        assert!(!v.search.jump);
        assert!(current_row_text(v).contains("sharded cache"));
    }

    fn open_with(turns: Vec<Turn>) -> App {
        let mut app = crate::tests::test_app();
        app.sessions = vec![crate::tests::session("a", true, "/repo")];
        app.refilter();
        app.selected = 0;
        app.open_conversation();
        let key = app.chat.as_ref().expect("the view opened").session.key();
        let conv = Conversation {
            supported: true,
            turns,
            earlier: 0,
            note: None,
            ..Default::default()
        };
        app.got_chat(key, None, None, Ok(Box::new(conv)));
        app
    }

    /// Opening a session the table found *by a term* lands on the term.
    ///
    /// The reader is a whole conversation and the table's transcript search can
    /// have picked this row because of one word in the middle of it, so arriving
    /// at the top is arriving in the wrong place. The conversation is fetched
    /// after the reader is already on screen, which is why the jump is owed
    /// rather than taken at open.
    #[test]
    fn a_session_found_by_a_term_is_opened_at_the_term() {
        let mut turns = vec![turn(0, "user", "nothing of interest here at all")];
        for i in 1..40 {
            turns.push(turn(i, "assistant", &format!("filler line {i}")));
        }
        turns.push(turn(40, "user", "and then a needle appeared"));
        let mut app = open_with(Vec::new());

        // A row the table found by its transcript, and the query it was found
        // by — which is what `i` on that row opens.
        app.search_content = true;
        app.search = "needle".into();
        app.scan_query = "needle".into();
        let session_key = app.sessions[0].key();
        app.scan_hits.insert(session_key, "a needle in here".into());
        app.open_conversation();
        let key = app.chat.as_ref().expect("view").session.key();
        app.got_chat(
            key,
            None,
            None,
            Ok(Box::new(Conversation {
                supported: true,
                turns,
                earlier: 0,
                note: None,
                ..Default::default()
            })),
        );
        // The layout is made when the reader is drawn, which is also the first
        // moment the owed jump can be honoured.
        draw_chat(&mut app, 80, 20);

        let view = view(&app);
        assert_eq!(view.search.query, "needle", "the query came along");
        assert!(!view.search.typing, "and is not the reader's to edit");
        let hit = *view.search.hits.first().expect("the term is in the text");
        assert!(!view.search.jump, "the jump is spent once honoured");

        let top = view.top();
        let laid = view.laid.as_ref().expect("laid");
        assert!(
            hit >= top && hit < top + view.visible,
            "the term is on screen"
        );
        assert!(
            (top..top + view.visible).any(|r| {
                laid.row(r).is_some_and(|(block, at)| {
                    block.plain[at]
                        .iter()
                        .collect::<String>()
                        .contains("needle")
                })
            }),
            "no row on screen shows the term"
        );
    }

    /// A reader opened for a term that is not in what came back is left where it
    /// opened, rather than jumping to a hit that does not exist.
    #[test]
    fn a_term_that_is_not_there_leaves_the_reader_alone() {
        let mut app = open_with(vec![turn(0, "user", "nothing of interest")]);
        app.search_content = true;
        app.search = "needle".into();
        app.scan_query = "needle".into();
        let session_key = app.sessions[0].key();
        app.scan_hits.insert(session_key, "needle".into());
        app.open_conversation();
        let key = app.chat.as_ref().expect("view").session.key();
        app.got_chat(
            key,
            None,
            None,
            Ok(Box::new(Conversation {
                supported: true,
                turns: Vec::new(),
                earlier: 0,
                note: None,
                ..Default::default()
            })),
        );
        draw_chat(&mut app, 80, 20);

        let view = view(&app);
        assert_eq!(view.search.query, "needle", "the query is still shown");
        assert!(view.search.hits.is_empty(), "and there is nothing to show");
        assert_eq!(view.top(), 0, "the view did not move");
    }

    /// The view with one reply in markdown and one coloured tool result.
    fn chat_app(text: &str, result: &str) -> App {
        let mut reply = turn(1, "assistant", text);
        reply.tools.push(ToolUse {
            name: "Bash".into(),
            detail: "cargo test".into(),
            result: Some(result.into()),
            ..Default::default()
        });
        open_with(vec![turn(0, "user", "**keep** my stars"), reply])
    }

    fn draw_chat(app: &mut App, width: u16, height: u16) -> ratatui::buffer::Buffer {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("backend");
        terminal
            .draw(|frame| draw(frame, frame.area(), app))
            .expect("draw");
        terminal.backend().buffer().clone()
    }

    fn screen(app: &mut App, width: u16, height: u16) -> String {
        hyperlink::visible(&draw_chat(app, width, height))
    }

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(crate::tests::key(code));
    }

    fn typed(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, KeyCode::Char(c));
        }
    }

    fn view(app: &App) -> &ChatView {
        app.chat.as_ref().expect("open")
    }

    /// The row just under the top border.
    fn first_row(screen: &str) -> String {
        screen.lines().nth(1).unwrap_or("").to_string()
    }

    /// A reply reads as rendered markdown with its link clickable, a user's
    /// prompt keeps its characters, and a coloured result, once its tool is
    /// opened, shows its colour and none of its escape codes.
    #[test]
    fn the_conversation_renders_replies_and_colours_results() {
        let mut app = chat_app(
            "## Done\n\nRan **all** of it, see [the log](https://example.com/log).",
            "\x1b[1m\x1b[32mtest result: ok\x1b[0m. 3 passed\x1b[2K",
        );
        let text = screen(&mut app, 100, 30);
        assert!(text.contains("Ran all of it, see the log."), "{text}");
        assert!(!text.contains("**all**") && !text.contains("## "), "{text}");
        assert!(
            text.contains("**keep** my stars"),
            "the prompt was rendered: {text}"
        );
        // Closed, the call is one line saying how much more there is.
        assert!(text.contains("▸ ⚙ Bash  cargo test  · 1 line"), "{text}");
        assert!(!text.contains("test result"), "{text}");

        press(&mut app, KeyCode::Char('t'));
        let buf = draw_chat(&mut app, 100, 30);
        let text = hyperlink::visible(&buf);
        assert!(text.contains("test result: ok. 3 passed"), "{text}");
        assert!(!text.contains("[32m") && !text.contains("[2K"), "{text}");
        let green = buf
            .content()
            .iter()
            .find(|c| c.symbol() == "t" && c.fg == ratatui::style::Color::Green);
        assert!(green.is_some(), "the result lost its colour");
        let targets: Vec<&str> = buf
            .content()
            .iter()
            .filter_map(|c| hyperlink::target_of(c.symbol()))
            .collect();
        assert_eq!(targets, ["https://example.com/log"]);

        // `m` shows the source instead, markers and all.
        press(&mut app, KeyCode::Char('m'));
        assert!(screen(&mut app, 100, 30).contains("Ran **all** of it"));
    }

    /// A subagent's report says who sent it. Labelled `you`, it put pages of
    /// model output in the person's mouth.
    #[test]
    fn an_agent_message_is_labelled_by_its_sender_not_as_you() {
        let mut report = turn(1, "system", "dummy report");
        report.kind = cctop_core::chat::AGENT_MESSAGE.into();
        report.from = Some("general-purpose".into());
        let mut app = open_with(vec![turn(0, "user", "the real ask"), report]);
        let text = screen(&mut app, 100, 30);
        assert!(text.contains("● from an agent · general-purpose"), "{text}");
        assert_eq!(text.matches("● you").count(), 1, "{text}");
    }

    /// An `Agent` call names the agent and what it was doing, not the brief
    /// or the launch receipt, and its hand-back names the same agent.
    #[test]
    fn an_agent_call_and_its_handback_name_the_agent() {
        let mut reply = turn(0, "assistant", "launching");
        reply.tools.push(ToolUse {
            name: "Agent".into(),
            detail: "dummy long brief".into(),
            result: Some("Async agent launched successfully".into()),
            agent: Some(cctop_core::chat::AgentCall {
                id: "agent-a1".into(),
                agent_type: "Explore".into(),
                description: "map the parser".into(),
                status: "done".into(),
                tool_count: 3,
                background: true,
                report: Some("dummy report".into()),
                ..Default::default()
            }),
            ..Default::default()
        });
        let mut handback = turn(1, "system", "dummy report");
        handback.kind = cctop_core::chat::AGENT_MESSAGE.into();
        handback.from = Some("Explore".into());
        handback.agent = Some("agent-a1".into());
        let mut app = open_with(vec![reply, handback]);
        let text = screen(&mut app, 100, 30);
        assert!(
            text.contains("▸ ⚙ Agent  Explore — map the parser  · 3 tools"),
            "{text}"
        );
        assert!(!text.contains("dummy long brief"), "{text}");
        assert!(
            text.contains("● from an agent · Explore — map the parser"),
            "{text}"
        );
    }

    /// A reply that started a background agent which never handed back, under
    /// enough filler to scroll.
    fn agent_app() -> App {
        let mut reply = turn(1, "assistant", "launching");
        reply.tools.push(ToolUse {
            name: "Agent".into(),
            detail: "dummy brief".into(),
            result: Some("Async agent launched successfully".into()),
            agent: Some(cctop_core::chat::AgentCall {
                id: "agent-a0000000000000001".into(),
                agent_type: "Explore".into(),
                description: "map the parser".into(),
                status: "running".into(),
                turns: 4,
                tool_count: 3,
                background: true,
                report: Some("dummy last words".into()),
                last_message: true,
                ..Default::default()
            }),
            ..Default::default()
        });
        let filler = (0..30).map(|i| format!("line {i}\n\n")).collect::<String>();
        open_with(vec![
            turn(0, "assistant", &filler),
            reply,
            turn(2, "assistant", &filler),
        ])
    }

    /// The call's line says how much the agent did and that it never handed
    /// back; opened, its last words are labelled as what they are.
    #[test]
    fn an_agent_with_no_handback_says_so_on_its_line() {
        let mut app = agent_app();
        draw_chat(&mut app, 100, 30);
        press(&mut app, KeyCode::Char('t'));
        let text = screen(&mut app, 100, 200);
        assert!(
            text.contains("Explore — map the parser  · 4 turns · 3 tools · running · no hand-back"),
            "{text}"
        );
        assert!(
            text.contains("No hand-back — last message from the agent:"),
            "{text}"
        );
        assert!(text.contains("dummy last words"), "{text}");
    }

    /// `a` reads the agent on screen in place of the conversation, titled with
    /// the agent and its session; an answer meant for the conversation beneath
    /// does not land in it; `Esc` comes back to the same row.
    #[test]
    fn a_opens_the_agents_turns_and_esc_comes_back() {
        let mut app = agent_app();
        draw_chat(&mut app, 100, 20);
        press(&mut app, KeyCode::Char('g'));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Char('k'));
        let before = screen(&mut app, 100, 20);
        assert!(before.contains("⚙ Agent"), "{before}");
        assert!(before.contains("a agent"), "{before}");
        let back = view(&app).back;

        press(&mut app, KeyCode::Char('a'));
        let id = view(&app).agent.as_ref().map(|a| a.id.clone());
        assert_eq!(id.as_deref(), Some("agent-a0000000000000001"));
        let key = view(&app).session.key();
        let conv = |text: &str| {
            Ok(Box::new(Conversation {
                supported: true,
                turns: vec![turn(0, "user", "dummy brief"), turn(1, "assistant", text)],
                ..Default::default()
            }))
        };
        app.got_chat(key.clone(), None, None, conv("meant for the session"));
        app.got_chat(key, id, None, conv("the agent's own reply"));
        let text = screen(&mut app, 100, 20);
        assert!(
            text.contains("Explore — map the parser · agent of"),
            "{text}"
        );
        assert!(text.contains("the agent's own reply"), "{text}");
        assert!(!text.contains("meant for the session"), "{text}");
        assert!(text.contains("● main agent"), "{text}");
        assert!(text.contains("esc back"), "{text}");

        press(&mut app, KeyCode::Esc);
        assert!(view(&app).agent.is_none());
        assert_eq!(view(&app).back, back);
        assert_eq!(screen(&mut app, 100, 20), before);
        assert_eq!(app.mode, Mode::Conversation);
    }

    /// Enter opens the tools of the turn being read and no other, and the row
    /// that was at the top stays there while it does.
    #[test]
    fn enter_opens_one_turns_tools_in_place() {
        let tool = |detail: &str| ToolUse {
            name: "Read".into(),
            detail: detail.into(),
            result: Some("one\ntwo\nthree".into()),
            ..Default::default()
        };
        let mut first = turn(0, "assistant", "first");
        first.tools.push(tool("a.rs"));
        let mut second = turn(1, "assistant", "second");
        second.tools.push(tool("b.rs"));
        let filler = (0..30).map(|i| format!("line {i}\n\n")).collect::<String>();
        let mut app = open_with(vec![first, second, turn(2, "assistant", &filler)]);
        draw_chat(&mut app, 80, 20);
        press(&mut app, KeyCode::Char('g'));
        let before = first_row(&screen(&mut app, 80, 20));
        assert!(before.contains("Claude"), "{before}");

        press(&mut app, KeyCode::Enter);
        let text = screen(&mut app, 80, 20);
        assert_eq!(first_row(&text), before, "the view moved");
        assert!(text.contains("▾ ⚙ Read  a.rs"), "{text}");
        assert!(text.contains("▸ ⚙ Read  b.rs"), "{text}");
        assert!(text.contains("      three"), "{text}");

        press(&mut app, KeyCode::Enter);
        assert!(screen(&mut app, 80, 20).contains("▸ ⚙ Read  a.rs"));
    }

    /// `[` brings the previous turn's header to the top, `]` walks forward
    /// again, and past the last header is the end the reader opened on.
    #[test]
    fn brackets_step_through_the_turns() {
        let long = (0..40).map(|i| format!("line {i}\n\n")).collect::<String>();
        let mut app = open_with(vec![turn(0, "user", "go"), turn(1, "assistant", &long)]);
        draw_chat(&mut app, 80, 20);
        assert_eq!(view(&app).back, 0);

        press(&mut app, KeyCode::Char('['));
        let text = screen(&mut app, 80, 20);
        assert!(first_row(&text).contains("Claude"), "{text}");
        press(&mut app, KeyCode::Char('['));
        let text = screen(&mut app, 80, 20);
        assert!(first_row(&text).contains("you"), "{text}");
        assert_eq!(view(&app).top(), 0);

        press(&mut app, KeyCode::Char(']'));
        assert!(first_row(&screen(&mut app, 80, 20)).contains("Claude"));
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(view(&app).back, 0);
    }

    /// A transcript with nothing readable in it answers with no turns and no
    /// note, so the reader lays out no blocks at all — and `block_at` still
    /// answers a block for a layout that has none. Pressing `[` has to leave the
    /// view where it is rather than index into it.
    #[test]
    fn brackets_do_nothing_in_an_empty_conversation() {
        let mut app = open_with(Vec::new());
        draw_chat(&mut app, 80, 20);
        assert!(view(&app).laid.as_ref().expect("laid").starts.is_empty());

        press(&mut app, KeyCode::Char('['));
        press(&mut app, KeyCode::Char(']'));
        press(&mut app, KeyCode::Enter);
        let text = screen(&mut app, 80, 20);
        assert_eq!(view(&app).top(), 0);
        assert_eq!(view(&app).back, 0, "the view was moved");
        assert!(text.contains("conversation"), "{text}");
    }

    /// `g` is the start and `G` the end; `k` from the end is one row back.
    #[test]
    fn g_and_shift_g_are_the_ends() {
        let long = (0..40).map(|i| format!("line {i}\n\n")).collect::<String>();
        let mut app = open_with(vec![turn(0, "user", "go"), turn(1, "assistant", &long)]);
        draw_chat(&mut app, 80, 20);
        press(&mut app, KeyCode::Char('g'));
        assert_eq!(view(&app).top(), 0);
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(view(&app).back, 0);
        // The turn's own gap is the last row, so two rows back is the first
        // that hides the reply's last line.
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(view(&app).back, 2);
        let text = screen(&mut app, 80, 20);
        assert!(!text.contains("line 39"), "{text}");
    }

    /// `/` finds a word in rendered text case-blind, highlights it, and `n`
    /// and `N` walk the rows it is on, wrapping at the ends.
    #[test]
    fn search_finds_walks_and_wraps() {
        let mut turns = vec![turn(0, "user", "where is the Needle?")];
        for seq in 1..30 {
            turns.push(turn(seq, "assistant", &format!("filler reply {seq}")));
        }
        turns.push(turn(30, "assistant", "Found the **needle** here."));
        let mut app = open_with(turns);
        draw_chat(&mut app, 80, 20);

        press(&mut app, KeyCode::Char('/'));
        typed(&mut app, "NEEDLE");
        let text = screen(&mut app, 80, 20);
        assert!(text.contains("/NEEDLE▏  2 rows"), "{text}");
        press(&mut app, KeyCode::Enter);
        assert!(!view(&app).search.typing);
        let hits = view(&app).search.hits.clone();
        assert_eq!(hits.len(), 2);

        // Typed from the end, so the first hit at or below it is none; the
        // search wraps to the top one.
        let first = view(&app).search.current;
        press(&mut app, KeyCode::Char('n'));
        let second = view(&app).search.current;
        assert_ne!(first, second);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(view(&app).search.current, first, "n did not wrap");
        press(&mut app, KeyCode::Char('N'));
        assert_eq!(view(&app).search.current, second);

        // The hit landed on is on screen, and drawn in the key-cap style.
        let buf = draw_chat(&mut app, 80, 20);
        let text = hyperlink::visible(&buf);
        assert!(text.contains("the Needle?"), "{text}");
        let key_cap = theme::key_cap().bg.unwrap_or_default();
        let lit = buf.content().iter().filter(|c| c.bg == key_cap).count();
        assert_eq!(lit, "needle".len(), "the current hit is not highlighted");

        // Esc drops the search, then closes.
        press(&mut app, KeyCode::Esc);
        assert!(view(&app).search.query.is_empty());
        press(&mut app, KeyCode::Esc);
        assert!(app.chat.is_none());
    }

    /// Esc while typing puts the view back where `/` was pressed.
    #[test]
    fn cancelling_a_search_returns_to_where_it_started() {
        let long = (0..40).map(|i| format!("line {i}\n\n")).collect::<String>();
        let mut app = open_with(vec![
            turn(0, "user", "unique word"),
            turn(1, "assistant", &long),
        ]);
        draw_chat(&mut app, 80, 20);
        press(&mut app, KeyCode::Char('/'));
        typed(&mut app, "unique");
        assert_eq!(view(&app).top(), 0, "the search did not move to the hit");
        press(&mut app, KeyCode::Esc);
        assert_eq!(view(&app).back, 0);
        assert!(view(&app).search.query.is_empty());
    }

    /// Matching is by character, so a highlight splits spans at exactly the
    /// query's edges and keeps each piece's own style.
    #[test]
    fn a_highlight_splits_spans_at_the_match() {
        let bold = Style::default().add_modifier(Modifier::BOLD);
        let line = Line::from(vec![Span::raw("ab"), Span::styled("cdé", bold)]);
        let row = lower("abcdé");
        let ranges = matches_in(&row, &lower("BCD"));
        assert_eq!(ranges, vec![1..4]);
        let mark = Style::default().add_modifier(Modifier::REVERSED);
        let lit = highlight(&line, &ranges, mark);
        let pieces: Vec<(&str, bool)> = lit
            .spans
            .iter()
            .map(|s| {
                (
                    s.content.as_ref(),
                    s.style.add_modifier.contains(Modifier::REVERSED),
                )
            })
            .collect();
        assert_eq!(
            pieces,
            [("a", false), ("b", true), ("cd", true), ("é", false)]
        );
        assert!(lit.spans[2].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(matches_in(&lower("aaaa"), &lower("aa")), vec![0..2, 2..4]);
    }

    /// Frames at the same width reuse the layout rather than rendering every
    /// reply again, and a new width lays it out again with the same turn still
    /// at the top.
    #[test]
    fn the_layout_is_kept_until_the_width_changes() {
        let long = (0..40)
            .map(|i| format!("line {i} of a reply\n\n"))
            .collect::<String>();
        let mut app = open_with(vec![
            turn(0, "user", "go"),
            turn(1, "assistant", &long),
            turn(2, "assistant", &long),
        ]);
        draw_chat(&mut app, 80, 20);
        let made = |app: &App| view(app).laid.as_ref().expect("laid").made;
        let before = made(&app);
        assert_eq!(before, 3, "each turn is laid out once to begin with");
        press(&mut app, KeyCode::Char('j'));
        draw_chat(&mut app, 80, 20);
        assert_eq!(made(&app), before, "a scroll laid everything out again");

        // Onto the second reply's header, then narrower.
        press(&mut app, KeyCode::Char('['));
        let at = first_row(&screen(&mut app, 80, 20));
        let narrow = first_row(&screen(&mut app, 50, 20));
        assert!(
            at.contains("Claude") && narrow.contains("Claude"),
            "{narrow}"
        );
        assert_eq!(made(&app), before + 3, "a new width kept the old layout");
    }

    /// A few thousand turns lay out once and scroll without laying out again —
    /// the reader stays usable on the longest session a `u` can page in.
    #[test]
    fn a_huge_conversation_draws_only_what_is_shown() {
        let reply = "Some **markdown** with `code`, a [link](https://a.io) and\n\n- a list\n- of two\n\n```rs\nfn x() {}\n```";
        let turns = (0..3000)
            .map(|seq| turn(seq, ["user", "assistant"][seq % 2], reply))
            .collect();
        let mut app = open_with(turns);
        draw_chat(&mut app, 100, 40);
        let total = view(&app).laid_total();
        assert!(total > 3000 * 5, "{total}");
        let made = |app: &App| view(app).laid.as_ref().expect("laid").made;
        let once = made(&app);
        assert_eq!(once, 3000, "every turn laid out, and once");
        for _ in 0..50 {
            press(&mut app, KeyCode::PageUp);
            draw_chat(&mut app, 100, 40);
        }
        // Counted rather than timed: laying everything out per frame is what
        // made a long reader unusable, and a count says whether it happens on
        // any machine, where a stopwatch said so only on an idle one.
        assert_eq!(made(&app), once, "a scroll laid the conversation out again");
    }
}
