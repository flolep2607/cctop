//! The session table: column sizing, row rendering, and per-cell colouring.

use super::App;
use super::columns::{self, ColumnId};
use super::render::{Layout, panel_block};
use super::theme;
use cctop_core::pricing::Provider;
use cctop_core::session::Surface;
use cctop_core::util;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use std::borrow::Cow;

// ---------------------------------------------------------------------------
// Session table
// ---------------------------------------------------------------------------

/// Resolve each column's width, giving the flexible column whatever is left.
fn column_widths(cols: &[&'static columns::Column], total: u16) -> Vec<u16> {
    let fixed: u16 =
        cols.iter().filter_map(|c| c.width).sum::<u16>() + (cols.len().saturating_sub(1)) as u16; // single-space gutters
    let flex = total.saturating_sub(fixed).max(8);
    cols.iter().map(|c| c.width.unwrap_or(flex)).collect()
}

/// Providers cctop knows how to read, and where it looks for each. Shown when
/// the list is genuinely empty, since "found nothing" is only useful next to
/// "here is what I looked for".
fn provider_search_paths() -> Vec<(&'static str, String)> {
    let dir = |p: &std::path::Path| p.display().to_string();
    Provider::ALL
        .into_iter()
        .map(|p| (p.display_name(), dir(provider_root(p))))
        .collect()
}

/// Where one harness's sessions are looked for.
///
/// Split from the list above for the same reason doctor's is: the name and the
/// directory are two halves of one fact, and a hand-written pair of them is a
/// pair that can go out of step.
fn provider_root(provider: Provider) -> &'static std::path::Path {
    use cctop_core::config;
    match provider {
        Provider::Claude => &config::CLAUDE_PROJECTS_ROOT,
        Provider::Codex => &config::CODEX_SESSIONS_ROOT,
        Provider::Cursor => &config::CURSOR_PROJECTS_ROOT,
        Provider::Devin => &config::DEVIN_TRANSCRIPTS_DIR,
        Provider::Gemini => &config::GEMINI_CHATS_ROOT,
        Provider::OpenCode => &config::OPENCODE_DATA_DIR,
        Provider::Pi => &config::PI_SESSIONS_ROOT,
        Provider::Vibe => &config::VIBE_SESSIONS_ROOT,
        Provider::Windsurf => &config::WINDSURF_USER_DIR,
        Provider::Antigravity => &config::ANTIGRAVITY_DIR,
    }
}

#[cfg(test)]
/// Every provider must name itself here, or an empty screen quietly implies
/// cctop cannot see a tool it can in fact read.
fn provider_is_listed(p: cctop_core::pricing::Provider) -> bool {
    let listed = provider_search_paths();
    // A word of the name rather than its start: "Mistral Vibe" is how its
    // vendor writes it, and the key is the second word.
    listed.iter().any(|(name, _)| {
        name.to_ascii_lowercase()
            .split_whitespace()
            .any(|word| word == p.as_str())
    })
}

/// What to say when there is nothing to draw.
fn empty_lines(app: &App) -> Vec<Line<'static>> {
    if !app.loaded {
        // The first scan reads every transcript on the machine, which can take
        // long enough that a still line reads as a hang. The spinner is the
        // one the other waits turn, on the same clock.
        return vec![Line::from(Span::styled(
            format!("{} Scanning for sessions…", super::share::spinner_frame()),
            theme::dim(),
        ))];
    }
    if app.idle_only {
        return vec![Line::from(Span::styled(
            format!(
                "No live session has been quiet for {}. I or Esc shows the rest.",
                super::idle::threshold_label(app.settings.idle_after_ms())
            ),
            theme::dim(),
        ))];
    }
    if app.live_only {
        return vec![Line::from(Span::styled(
            "No running sessions. ` shows stopped ones too.",
            theme::dim(),
        ))];
    }
    if let crate::machine::Machine::Host(h) = &app.machine
        && !app.remotes.contains_key(h)
    {
        return vec![Line::from(Span::styled(
            format!("{h} is no longer on the account. m or Esc shows the other machines."),
            theme::dim(),
        ))];
    }
    if !app.search.is_empty()
        || app.age_filter.is_some()
        || app.cost_floor > 0.0
        || app.machine != crate::machine::Machine::All
    {
        return vec![Line::from(Span::styled(
            "No sessions match the current filters. Esc clears them, one at a time.",
            theme::dim(),
        ))];
    }
    let mut lines = vec![
        Line::from(Span::styled(
            "No agent sessions found. cctop looked in:",
            theme::dim(),
        )),
        Line::default(),
    ];
    for (name, path) in provider_search_paths() {
        lines.push(Line::from(vec![
            Span::styled(format!("  {name:<12}"), theme::dim()),
            Span::styled(path, theme::dim()),
        ]));
    }
    lines
}

fn pad(text: &str, width: u16, right: bool) -> String {
    util::pad(text, width.into(), right)
}

/// The machine selector, on the top border after the title.
///
/// Drawn over the border rather than folded into the title string, because
/// each chip needs its own style and its own click span. Chips that do not fit
/// are left off whole — half a host name is a chip nobody can read and a click
/// that lands on the border — and the ones that do are still a working
/// selector, with `m` reaching the rest.
fn draw_machine_chips(frame: &mut Frame, area: Rect, title: &str, app: &App, layout: &mut Layout) {
    layout.machine_spans.clear();
    // One column for the corner, then the title as `panel_block` pads it.
    let mut x = area.x + 1 + Span::raw(format!(" {title} ")).width() as u16;
    let end = area.right().saturating_sub(1);
    for (span, machine) in app.machine_chips() {
        let w = span.width() as u16;
        if x + w + 1 > end {
            break;
        }
        frame.render_widget(
            Paragraph::new(Line::from(span)),
            Rect {
                x,
                y: area.y,
                width: w,
                height: 1,
            },
        );
        layout.machine_spans.push((area.y, x, x + w, machine));
        x += w + 1;
    }
}

pub(super) fn draw_table(frame: &mut Frame, area: Rect, app: &mut App, layout: &mut Layout) {
    // Once anything is filtered, the count that matters is how much of the
    // table is being hidden — "Sessions (54)" over six rows reads as a bug.
    //
    // Counted in sessions that passed the filters, not in rows: a tree's
    // headings and a folded group would otherwise read as a filter at work.
    let shown = app.matched;
    let mut title = match (app.live_only, shown != app.sessions.len()) {
        (true, _) => format!("Sessions ({}/{}) — live", shown, app.sessions.len()),
        (false, true) => format!("Sessions ({}/{})", shown, app.sessions.len()),
        (false, false) => format!("Sessions ({})", app.sessions.len()),
    };
    if app.tree {
        title.push_str(" — tree");
    }
    // The view exists for this sentence, so it goes where the eye already is.
    // Counted over what `K` would stop, not over the rows: a row left running
    // because it is mid-turn is not memory anyone is getting back.
    if app.idle_only {
        let (n, bytes) = app.reclaimable();
        title.push_str(&format!(
            " — idle ≥{}: {}, {} reclaimable",
            super::idle::threshold_label(app.settings.idle_after_ms()),
            util::plural(n, "session"),
            match bytes {
                0 => "nothing".to_string(),
                b => util::compact_bytes(b),
            }
        ));
    }
    let block = panel_block(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    draw_machine_chips(frame, area, &title, app, layout);

    if inner.height == 0 {
        return;
    }
    let keep: &[ColumnId] = if app.idle_only {
        &[ColumnId::Memory]
    } else {
        &[]
    };
    let cols =
        columns::visible_columns_among(inner.width, &app.hidden_columns, keep, &app.sessions);
    let widths = column_widths(&cols, inner.width);

    // Header, recording click spans as we go.
    let mut header_spans = Vec::new();
    let mut col_pos = inner.x;
    layout.column_spans.clear();
    for (c, w) in cols.iter().zip(&widths) {
        let arrow = if c.id == app.sort_col {
            if app.sort_asc { "▲" } else { "▼" }
        } else {
            ""
        };
        let text = format!("{}{}", c.label, arrow);
        header_spans.push(Span::raw(pad(&text, *w, c.right_align)));
        header_spans.push(Span::raw(" "));
        layout.column_spans.push((col_pos, col_pos + w + 1, c.id));
        col_pos += w + 1;
    }
    layout.header_row = inner.y;
    frame.render_widget(
        Paragraph::new(Line::from(header_spans)).style(theme::header()),
        Rect { height: 1, ..inner },
    );

    let list_area = Rect {
        y: inner.y + 1,
        height: inner.height.saturating_sub(1),
        ..inner
    };
    layout.rows_start = list_area.y;
    layout.rows_end = list_area.y + list_area.height;

    if app.visible.is_empty() {
        frame.render_widget(Paragraph::new(empty_lines(app)), list_area);
        return;
    }

    // Keep the cursor on screen; in follow mode it's held centered.
    let height = list_area.height as usize;
    app.list_height = height as u16;
    app.scroll = if app.follow {
        app.selected.saturating_sub(height / 2)
    } else {
        if app.selected < app.scroll {
            app.selected
        } else if app.selected >= app.scroll + height {
            app.selected + 1 - height
        } else {
            app.scroll
        }
    };
    app.scroll = app
        .scroll
        .min(app.visible.len().saturating_sub(height.max(1)));

    let now = chrono::Utc::now();
    let query = app.search.to_ascii_lowercase();
    // One buffer for the whole frame. `Session::key` is a `format!`, and every
    // row here does five lookups by it — so a fresh `String` per visible row
    // per frame is an allocation per row for a key that is dropped a line
    // later. See `Session::key_into`, and the same idiom in `select.rs`.
    let mut key = String::new();
    let lines: Vec<Line> = app
        .visible
        .iter()
        .skip(app.scroll)
        .take(height)
        .enumerate()
        .map(|(i, &row)| {
            let selected = app.scroll + i == app.selected;
            let indent = app
                .indent
                .get(app.scroll + i)
                .map(String::as_str)
                .unwrap_or("");
            let Some(at) = row.session() else {
                return match row {
                    crate::Row::Group(g) => match app.groups.get(g) {
                        Some(g) => group_row(g, &cols, &widths, selected, indent, &now),
                        None => Line::default(),
                    },
                    _ => Line::default(),
                };
            };
            let s = &app.sessions[at];
            let key = s.key_into(&mut key);
            match row {
                crate::Row::Group(_) => Line::default(),
                crate::Row::Session(_) => session_row(
                    s,
                    &cols,
                    &widths,
                    &RowState {
                        selected,
                        marked: app.marked.contains(key),
                        deleting: app.deleting.contains(key),
                        rang: app.notify.rang_recently(key),
                        alert: app.alerts.marker(key),
                        done: app.seen.is_done(key),
                        left: app.worktrees.left.contains(key),
                        query: &query,
                        // Only sessions that have subagents get a marker, so the
                        // glyph is an offer rather than decoration on every row
                        // — and the emptiness test comes first, because
                        // `is_expanded` formats the key to ask.
                        expand: match s.subagents.is_empty() {
                            true => None,
                            false => match app.is_expanded(s) {
                                true => Some('▾'),
                                false => Some('▸'),
                            },
                        },
                        indent,
                        tab: TabMark::of(s, app.tab_of(s).is_some()),
                    },
                    &now,
                ),
                crate::Row::Subagent { index, .. } => match s.subagents.get(index) {
                    Some(sub) => subagent_row(
                        sub,
                        &cols,
                        &widths,
                        selected,
                        index + 1 == s.subagents.len(),
                        indent,
                        &now,
                    ),
                    None => Line::default(),
                },
            }
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), list_area);
    // Beside the rows and not the header, which never scrolls.
    layout.table_track = super::scrollbar::draw(
        frame,
        super::scrollbar::right_border(area, list_area.y, list_area.height),
        app.visible.len(),
        height,
        app.scroll,
    );
}

/// Split a cell around the active query, so the matching run can be picked out.
///
/// A filtered table shows the rows that matched but not *why* — with a query
/// over five columns, the reason is often a cell nobody was looking at. This
/// makes the cause visible without a column of its own.
///
/// `query` is lowercase; matching folds case on the cell's side. Anything that
/// is not a match keeps `base` exactly, padding included, so highlighting never
/// changes a row's width or colour.
fn highlight(text: String, query: &str, base: Style) -> Vec<Span<'static>> {
    if query.is_empty() {
        return vec![Span::styled(text, base)];
    }
    let lower = text.to_ascii_lowercase();
    let Some(at) = lower.find(query) else {
        return vec![Span::styled(text, base)];
    };
    // ASCII-lowercasing preserves byte length, so offsets carry across — but
    // only if the query itself is ASCII. A non-ASCII query can fold to a
    // different length, and slicing `text` at the wrong offset would panic.
    if !query.is_ascii() || !text.is_char_boundary(at) || !text.is_char_boundary(at + query.len()) {
        return vec![Span::styled(text, base)];
    }
    let hit = base
        .fg(theme::colors().accent)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    vec![
        Span::styled(text[..at].to_string(), base),
        Span::styled(text[at..at + query.len()].to_string(), hit),
        Span::styled(text[at + query.len()..].to_string(), base),
    ]
}

/// What the table knows about a row beyond the session on it.
struct RowState<'a> {
    selected: bool,
    marked: bool,
    /// This session rang the bell a moment ago.
    rang: bool,
    /// The loudest `alert_*` threshold this session is still past.
    alert: Option<cctop_core::alert::Kind>,
    /// Its turn ended while you were not looking — see [`seen`](super::seen).
    done: bool,
    /// It finished and left work uncommitted or unpushed — see
    /// [`worktrees`](super::worktrees).
    left: bool,
    /// Its deletion has been accepted but not yet confirmed.
    deleting: bool,
    /// The active filter, lowercased, for marking the cells that matched.
    query: &'a str,
    /// The expansion marker, for a session that has subagents.
    expand: Option<char>,
    /// The tree's glyphs ahead of the label, empty in the flat table.
    indent: &'a str,
    /// Whether the session is already open in a tab, and where.
    tab: Option<TabMark>,
}

/// Where a session is already open in a tab, for the mark ahead of its label.
///
/// Two, because a remote row has two places a tab can be: one here, which
/// `R` switches to, and one on its own machine, which `R` would attach a
/// second window to from here. A row of this machine has only the first —
/// every cctop on a machine shares one rmux, so a tab any of them opened is
/// one this cctop shows too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabMark {
    /// A tab here: opening it switches to that tab.
    Here,
    /// A tab on the session's own machine, and none here.
    There,
}

impl TabMark {
    /// Squares, for a tab: filled for the one you can switch to, hollow for
    /// the one only its machine has. Not a dot — the status column's dots and
    /// the bell's `◉` are about the agent, and this is about a window on it.
    pub(crate) fn glyph(self) -> char {
        match self {
            TabMark::Here => '▣',
            TabMark::There => '□',
        }
    }

    /// The mark for `s`, given whether this cctop has a tab on it.
    pub(crate) fn of(s: &cctop_core::session::Session, here: bool) -> Option<TabMark> {
        match (here, s.in_tab, s.remote.is_some()) {
            (true, _, _) | (false, true, false) => Some(TabMark::Here),
            (false, true, true) => Some(TabMark::There),
            (false, false, _) => None,
        }
    }
}

fn session_row(
    s: &cctop_core::session::Session,
    cols: &[&'static columns::Column],
    widths: &[u16],
    row: &RowState,
    now: &chrono::DateTime<chrono::Utc>,
) -> Line<'static> {
    let &RowState {
        selected,
        marked,
        rang,
        alert,
        done,
        left,
        deleting,
        query,
        expand,
        indent,
        tab,
    } = row;
    let age_secs = util::parse_ts(&s.last_active).map(|d| (now.timestamp() - d.timestamp()).max(0));
    let base = if selected {
        theme::selected()
    } else if marked {
        theme::marked()
    } else {
        Style::default()
    };

    let mut spans = Vec::with_capacity(cols.len() * 2);
    for (c, w) in cols.iter().zip(widths) {
        // The session that just rang takes over its own status dot for a
        // moment. Without it a bell out of a dozen panes is a sound with no
        // row attached — and its ordinary dot would be the same hollow grey as
        // every other session that has stopped. A pending delete outranks it:
        // that row is on its way out.
        let bell = rang && !deleting && c.id == ColumnId::Status;
        // An alert takes the dot too, for as long as its threshold is still
        // passed — the bell's marker first, since that one is about to go and
        // the alert's is not. The dot rather than a column: a column would
        // cost every row its width to serve the one row in twenty that has
        // crossed something, and the dot is where the eye already goes to ask
        // how a session is doing.
        let alert = alert.filter(|_| !deleting && !bell && c.id == ColumnId::Status);
        // A finished turn you have not read yet, last of the dot's overrides:
        // every one above is either leaving or a threshold with money on it,
        // and this one keeps until you look.
        let done = done && !deleting && !bell && alert.is_none() && c.id == ColumnId::Status;
        let text: Cow<'_, str> = if deleting && c.id == ColumnId::Status {
            Cow::Borrowed("…")
        } else if bell {
            Cow::Borrowed("◉")
        } else if let Some(kind) = alert {
            Cow::Owned(kind.glyph().to_string())
        } else if done {
            Cow::Borrowed("✓")
        } else if c.id == ColumnId::Project {
            // Prefixed on the label rather than given a column of its own: one
            // more column costs every row two cells of width to serve the few
            // rows that have children. The tab mark rides the same way, after
            // the expansion marker so the tree's glyphs stay in one column.
            let tab = tab.map(|t| format!("{} ", t.glyph())).unwrap_or_default();
            // And what a finished session left uncommitted or unpushed.
            let tab = match left {
                true => format!("{tab}± "),
                false => tab,
            };
            Cow::Owned(match expand {
                Some(glyph) => {
                    format!(
                        "{indent}{glyph} {tab}{}",
                        columns::render_cell(c.id, s, now)
                    )
                }
                None => format!("{indent}{tab}{}", columns::render_cell(c.id, s, now)),
            })
        } else {
            columns::render_cell(c.id, s, now)
        };
        // Selection keeps the row's highlight but the status dot must stay
        // colored, otherwise you can't tell a running session from a stopped
        // one on the selected line.
        let style = if bell {
            base.fg(theme::colors().accent).add_modifier(Modifier::BOLD)
        } else if let Some(kind) = alert {
            // Red for a loop, which is money spent on nothing; amber for the
            // rest, which are only worth a look.
            let color = match kind {
                cctop_core::alert::Kind::Errors => theme::colors().cost_high,
                _ => theme::colors().cost_mid,
            };
            base.fg(color).add_modifier(Modifier::BOLD)
        } else if done {
            base.fg(theme::colors().accent).add_modifier(Modifier::BOLD)
        } else if selected {
            if c.id == ColumnId::Status {
                theme::selected().fg(cell_color(c.id, s, age_secs))
            } else {
                base
            }
        } else {
            base.fg(if deleting && c.id == ColumnId::Status {
                theme::colors().cost_mid
            } else {
                cell_color(c.id, s, age_secs)
            })
        };
        // A free session's cost is a statement rather than a figure, so it is
        // set in italic as well as dimmed — which is how it stays apart from
        // the dash a session with no readable cost gets when the palette has
        // nothing left to say: `dim` and `cost_mid` are both `Reset` in the
        // mono theme, where the slant of the word is doing all the work.
        let style = if text == "free"
            && matches!(
                c.id,
                ColumnId::Cost | ColumnId::CostHour | ColumnId::CostToday
            ) {
            style.add_modifier(Modifier::ITALIC)
        } else {
            style
        };
        // The status dot is a glyph, not text, and the numeric columns match a
        // query only by coincidence — highlighting "42" inside a cost because
        // the query was "42" is noise. The columns worth marking are the ones
        // the filter is actually aimed at.
        let searchable = matches!(
            c.id,
            ColumnId::Project
                | ColumnId::Model
                | ColumnId::Harness
                | ColumnId::Host
                | ColumnId::User
                | ColumnId::Profile
                | ColumnId::Branch
        );
        // A branch's `↑2 ↓1` trails its name as an annotation: dimmer than the
        // name, amber when there is something to push and grey when there is
        // only a row that fell behind. It is the half the cell can afford to
        // lose, so when name and mark together do not fit, the mark is dropped
        // first and the name takes the whole cell — Host leads its marker for
        // the opposite reason, there the marker being the part worth keeping.
        let mark = match c.id {
            ColumnId::Branch => columns::branch_mark(s),
            _ => None,
        };
        let head_and_mark = mark.as_deref().and_then(|m| {
            let tail = format!(" {m}");
            text.strip_suffix(tail.as_str()).map(|head| (head, m))
        });
        if let Some((head, mark)) = head_and_mark {
            let mark_cells = util::cells(mark) as u16;
            // What the name may have: the column minus the mark and the space
            // between them, or nothing when the mark does not leave a cell for
            // a name at all. Saturating, because the fall-through below is the
            // answer either way.
            let head_room = (*w).saturating_sub(mark_cells + 1);
            if mark_cells < *w && util::cells(head) as u16 <= head_room {
                let head = pad(head, head_room, c.right_align);
                if searchable && !deleting {
                    spans.extend(highlight(head, query, style));
                } else {
                    spans.push(Span::styled(head, style));
                }
                // Amber while there is work to push, dim once it is only a row
                // that has drifted: the first is something to do from here, the
                // second something to know. In mono both are `Reset` and the
                // arrows are what says which.
                let mark_style = style.fg(if mark.starts_with('↑') {
                    theme::colors().cost_mid
                } else {
                    theme::colors().dim
                });
                spans.push(Span::styled(format!(" {mark}"), mark_style));
                spans.push(Span::styled(" ", base));
                continue;
            }
            // The mark cannot be afforded; the name keeps what there is.
            let padded = pad(head, *w, c.right_align);
            if searchable && !deleting {
                spans.extend(highlight(padded, query, style));
            } else {
                spans.push(Span::styled(padded, style));
            }
        } else {
            let padded = pad(&text, *w, c.right_align);
            if searchable && !deleting {
                spans.extend(highlight(padded, query, style));
            } else {
                spans.push(Span::styled(padded, style));
            }
        }
        spans.push(Span::styled(" ", base));
    }
    Line::from(spans)
}

/// A subagent's line, indented under the session that spawned it.
///
/// Dimmer than a session row throughout, so an expanded session still reads as
/// one block with a heading rather than as several peers: the child rows are
/// detail about the row above them, not more sessions.
fn subagent_row(
    sub: &cctop_core::session::Subagent,
    cols: &[&'static columns::Column],
    widths: &[u16],
    selected: bool,
    last: bool,
    indent: &str,
    now: &chrono::DateTime<chrono::Utc>,
) -> Line<'static> {
    let running = matches!(sub.status, cctop_core::session::SubagentStatus::Running);
    let base = if selected {
        theme::selected()
    } else {
        Style::default().fg(theme::colors().dim)
    };

    let mut spans = Vec::with_capacity(cols.len() * 2);
    for (c, w) in cols.iter().zip(widths) {
        let mut text = columns::render_subagent_cell(c.id, sub, last, now);
        if c.id == ColumnId::Project {
            text.insert_str(0, indent);
        }
        // The status dot keeps its colour on the selected row for the same
        // reason a session's does: it is the one cell whose colour *is* the
        // information. A ghost's transcript is gone, so its dot is hollow.
        let style = match c.id {
            ColumnId::Status => {
                let fg = if sub.ghost {
                    theme::colors().dimmer
                } else if running {
                    theme::colors().cost_low
                } else {
                    theme::colors().dim
                };
                if selected {
                    Style::default()
                        .bg(theme::colors().selected_bg)
                        .fg(fg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(fg)
                }
            }
            _ => base,
        };
        spans.push(Span::styled(pad(&text, *w, c.right_align), style));
        spans.push(Span::styled(" ", base));
    }
    Line::from(spans)
}

/// A tree heading: one repository, or one checkout of it.
///
/// Bold where a session row is plain, and carrying only the columns a group
/// has an answer for — its total cost, its latest activity, the branch a
/// checkout has out. Averaging CPU or context across unrelated agents would be
/// a figure that describes none of them. The count, how many are running and
/// how many are waiting go in the label, since no column is a count, and "two
/// of these need you" is the thing worth reading off a folded heading.
fn group_row(
    g: &super::tree::Group,
    cols: &[&'static columns::Column],
    widths: &[u16],
    selected: bool,
    indent: &str,
    now: &chrono::DateTime<chrono::Utc>,
) -> Line<'static> {
    let base = if selected {
        theme::selected()
    } else {
        Style::default()
    }
    .add_modifier(Modifier::BOLD);
    let mut spans = Vec::with_capacity(cols.len() * 2);
    for (c, w) in cols.iter().zip(widths) {
        let (text, fg) = match c.id {
            // The loudest state beneath it, so a folded heading still says
            // that something inside is waiting on you.
            ColumnId::Status if g.asking > 0 => ("◉".to_string(), Some(theme::colors().cost_high)),
            ColumnId::Status if g.waiting > 0 => ("●".to_string(), Some(theme::colors().cost_mid)),
            ColumnId::Status if g.running > 0 => ("●".to_string(), Some(theme::colors().cost_low)),
            ColumnId::Status => ("○".to_string(), Some(theme::colors().dim)),
            ColumnId::Cost => match g.cost {
                Some(cost) => (util::compact_usd(cost), Some(theme::cost_color(cost))),
                None => ("─".to_string(), Some(theme::colors().dimmer)),
            },
            ColumnId::Last if !g.last_active.is_empty() => {
                (util::relative_age(&g.last_active, now), None)
            }
            ColumnId::Branch => (g.branch.clone().unwrap_or_default(), None),
            ColumnId::Project => {
                let fold = if g.collapsed { '▸' } else { '▾' };
                let mut label = format!(
                    "{indent}{fold} {}  {}",
                    g.label,
                    util::plural(g.sessions, "session")
                );
                // Waiting before running: a narrow PROJECT column truncates
                // from the right, and "needs you" is the part worth keeping.
                if g.waiting > 0 {
                    label.push_str(&format!(", {} waiting", g.waiting));
                }
                // Left out when none are, like the waiting count: a group of
                // finished sessions says so by its hollow dot already.
                if g.running > 0 {
                    label.push_str(&format!(", {} running", g.running));
                }
                (label, None)
            }
            _ => (String::new(), None),
        };
        // The status dot keeps its colour on the selected row, as a session's
        // does; everything else takes the selection's own ink.
        let style = match fg {
            Some(fg) if !selected || c.id == ColumnId::Status => base.fg(fg),
            _ => base,
        };
        spans.push(Span::styled(pad(&text, *w, c.right_align), style));
        spans.push(Span::styled(" ", base));
    }
    Line::from(spans)
}

fn cell_color(id: ColumnId, s: &cctop_core::session::Session, age_secs: Option<i64>) -> Color {
    match id {
        // As loud as a question: it is costing you time the same way.
        ColumnId::Status if s.looping().is_some() => theme::colors().cost_high,
        ColumnId::Status => match s.activity_state {
            // Three states, three colours, loudest first: an agent blocked on a
            // question is the one costing you time, a finished turn is merely
            // your move, and work in progress is calm.
            cctop_core::session::ActivityState::Asking => theme::colors().cost_high,
            cctop_core::session::ActivityState::WaitingForInput => theme::colors().cost_mid,
            cctop_core::session::ActivityState::ApiError => theme::colors().cost_high,
            cctop_core::session::ActivityState::Working if s.is_running() => {
                theme::running_dot_color(age_secs)
            }
            cctop_core::session::ActivityState::Working => theme::colors().dim,
        },
        ColumnId::Last => theme::age_color(age_secs, s.is_running()),
        ColumnId::Model => theme::model_color(&s.model),
        ColumnId::Project => match s.surface {
            Surface::DesktopCowork => theme::colors().desktop_cowork,
            Surface::DesktopCode => theme::colors().desktop_code,
            Surface::Editor => theme::colors().cursor,
            Surface::Cli if s.provider == Provider::Cursor => theme::colors().cursor,
            Surface::Cli => Color::Reset,
        },
        ColumnId::Cost => {
            if s.cost_is_free {
                theme::colors().dimmer
            } else {
                s.total_cost
                    .map(theme::cost_color)
                    .unwrap_or(theme::colors().dim)
            }
        }
        ColumnId::CostHour => {
            if s.cost_is_free {
                theme::colors().dimmer
            } else if s.cost_hour > 0.0 {
                theme::cost_color(s.cost_hour)
            } else {
                theme::colors().dimmer
            }
        }
        ColumnId::CostToday => {
            if s.cost_is_free {
                theme::colors().dimmer
            } else if s.cost_today > 0.0 {
                theme::cost_color(s.cost_today)
            } else {
                theme::colors().dimmer
            }
        }
        ColumnId::Context => match &s.context {
            _ if s.is_compacting() => theme::colors().cost_high,
            // Dim once compacted and stopped: the percentage is real but it
            // measures a window the session has already thrown away.
            Some(c) if c.compacted => theme::colors().dimmer,
            Some(c) => theme::context_color(c.percent_to_compact()),
            None => theme::colors().dimmer,
        },
        ColumnId::Cpu => s
            .process
            .as_ref()
            .map(|p| theme::cpu_color(p.cpu))
            .unwrap_or(theme::colors().dimmer),
        ColumnId::TokenRate => {
            if s.tokens_per_min > 5000.0 {
                theme::colors().cost_high
            } else if s.tokens_per_min > 1000.0 {
                theme::colors().cost_mid
            } else if s.tokens_per_min > 0.0 {
                theme::colors().cost_low
            } else {
                theme::colors().dim
            }
        }
        // The only cell here whose colour is a warning rather than a
        // measurement. An agent that asks about nothing is the thing worth
        // catching across a screen of rows, so it gets the hot end of the
        // scale; the modes that do ask stay quiet, because they are the norm
        // and colouring the norm is how a warning stops being read.
        ColumnId::Permission => match s.permission {
            _ if s.yolo.is_some() => theme::colors().cost_high,
            Some(p) if p.is_unrestricted() => theme::colors().cost_high,
            Some(_) => theme::colors().dim,
            None => theme::colors().dimmer,
        },
        // A few failed calls is ordinary — a grep that found nothing, a build
        // that caught a mistake. A quarter of them is a session that has stopped
        // making progress and is still being billed for the attempt.
        ColumnId::Errors => match s.error_rate() {
            Some(r) if r >= 0.25 => theme::colors().cost_high,
            Some(r) if r >= 0.10 => theme::colors().cost_mid,
            Some(r) if r > 0.0 => theme::colors().dim,
            _ => theme::colors().dimmer,
        },
        // A remote row is dimmer throughout its identifying cells, so a table
        // spanning machines still reads as "here, plus elsewhere" at a glance.
        ColumnId::Host => match &s.remote {
            // Amber, the colour of something to get round to: an old cctop
            // over there is not failing, only missing what came since.
            Some(r) if matches!(r.skew, Some(cctop_core::fleet::Skew::Older(_))) => {
                theme::colors().cost_mid
            }
            Some(_) => theme::colors().accent,
            None => theme::colors().dimmer,
        },
        // The other warning colour, and the only one about a second session:
        // hot once two agents have written the same file, amber while they are
        // merely in the same repository and have not met yet.
        ColumnId::Conflict => match s.conflict {
            Some(cctop_core::collide::Overlap::File) => theme::colors().cost_high,
            Some(cctop_core::collide::Overlap::Directory) => theme::colors().cost_mid,
            None => Color::Reset,
        },
        _ => Color::Reset,
    }
}

#[cfg(test)]
mod tests {
    use super::columns::COLUMNS;
    use super::*;

    fn all_columns() -> Vec<&'static columns::Column> {
        COLUMNS.iter().collect()
    }

    /// More sessions than rows puts a bar on the table's right border; as many
    /// as fit leaves the border as it was.
    #[test]
    fn the_table_has_a_scrollbar_only_when_it_overflows() {
        use crate::scrollbar::tests::thumb_cells;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let draw = |count: usize| {
            let mut app = crate::tests::test_app();
            app.sessions = (0..count)
                .map(|i| crate::tests::session(&format!("s{i}"), false, "x"))
                .collect();
            app.loaded = true;
            app.refilter();
            let mut terminal = Terminal::new(TestBackend::new(120, 12)).expect("backend");
            let mut layout = Layout::default();
            terminal
                .draw(|frame| draw_table(frame, frame.area(), &mut app, &mut layout))
                .expect("draw");
            terminal.backend().buffer().clone()
        };
        assert_eq!(thumb_cells(&draw(5)), 0);
        assert!(thumb_cells(&draw(40)) > 0, "no scrollbar over 40 rows in 9");
    }

    /// The first scan's placeholder turns, so a slow cold parse reads as work.
    #[test]
    fn the_first_scan_turns_a_spinner() {
        let app = crate::tests::test_app();
        assert!(!app.loaded);
        let text: String = empty_lines(&app)
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("Scanning for sessions"), "{text}");
        assert!(
            text.chars().any(|c| "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(c)),
            "no spinner frame: {text}"
        );
    }

    #[test]
    fn column_widths_fill_the_available_space() {
        let cols = all_columns();
        let widths = column_widths(&cols, 200);
        let total: u16 = widths.iter().sum::<u16>() + (cols.len() - 1) as u16;
        assert_eq!(total, 200);
    }

    #[test]
    fn column_widths_stay_positive_when_cramped() {
        // A narrow terminal must not produce a zero or wrapped-around width.
        for w in [10u16, 40, 80] {
            let cols = columns::visible_columns(w, &[], &[]);
            let widths = column_widths(&cols, w);
            assert!(
                widths.iter().all(|&x| x > 0),
                "width {w} produced {widths:?}"
            );
        }
    }

    /// The bell has to land on a row, not only in the footer — and a stopped
    /// session's ordinary hollow dot is exactly what it must not look like.
    #[test]
    fn the_session_that_rang_wears_its_own_marker() {
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.last_active = chrono::Utc::now().to_rfc3339();
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 200);

        let row = |rang| RowState {
            selected: false,
            marked: false,
            rang,
            alert: None,
            done: false,
            left: false,
            deleting: false,
            query: "",
            expand: None,
            indent: "",
            tab: None,
        };
        let quiet = session_row(&s, &cols, &widths, &row(false), &now);
        let rang = session_row(&s, &cols, &widths, &row(true), &now);
        assert_eq!(quiet.spans[0].content, "○ ");
        assert_eq!(rang.spans[0].content, "◉ ");
        assert_eq!(rang.spans[0].style.fg, Some(theme::colors().accent));
    }

    /// A turn that ended unseen has a dot of its own, told from the amber of
    /// every other finished turn by shape — and it gives way to an alert,
    /// which has money on it.
    #[test]
    fn a_turn_that_ended_unseen_wears_a_check() {
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.last_active = chrono::Utc::now().to_rfc3339();
        s.process = Some(cctop_core::proc::ProcInfo::default());
        s.activity_state = cctop_core::session::ActivityState::WaitingForInput;
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 200);
        let row = |done, alert| RowState {
            selected: false,
            marked: false,
            rang: false,
            alert,
            done,
            left: false,
            deleting: false,
            query: "",
            expand: None,
            indent: "",
            tab: None,
        };
        let seen = session_row(&s, &cols, &widths, &row(false, None), &now);
        assert_eq!(seen.spans[0].content, "● ");
        let unseen = session_row(&s, &cols, &widths, &row(true, None), &now);
        assert_eq!(unseen.spans[0].content, "✓ ");
        assert_eq!(unseen.spans[0].style.fg, Some(theme::colors().accent));
        let both = row(true, Some(cctop_core::alert::Kind::Cost));
        let line = session_row(&s, &cols, &widths, &both, &now);
        assert_eq!(line.spans[0].content, "$ ");
    }

    /// A session past an alert threshold says so on its dot, by shape as
    /// well as colour — and gives way to the bell, which is the fresher news.
    #[test]
    fn a_session_under_an_alert_wears_its_glyph() {
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.last_active = chrono::Utc::now().to_rfc3339();
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 200);
        let row = |rang, alert| RowState {
            selected: false,
            marked: false,
            rang,
            alert,
            done: false,
            left: false,
            deleting: false,
            query: "",
            expand: None,
            indent: "",
            tab: None,
        };
        let looping = row(false, Some(cctop_core::alert::Kind::Errors));
        let line = session_row(&s, &cols, &widths, &looping, &now);
        assert_eq!(line.spans[0].content, "! ");
        assert_eq!(line.spans[0].style.fg, Some(theme::colors().cost_high));
        let spent = row(false, Some(cctop_core::alert::Kind::Cost));
        let line = session_row(&s, &cols, &widths, &spent, &now);
        assert_eq!(line.spans[0].content, "$ ");
        let both = row(true, Some(cctop_core::alert::Kind::Stall));
        let line = session_row(&s, &cols, &widths, &both, &now);
        assert_eq!(line.spans[0].content, "◉ ");
    }

    /// The surviving columns must actually fit, or the drop was pointless.
    #[test]
    fn narrow_layouts_fit_inside_the_terminal() {
        for w in [40u16, 60, 80, 100, 132, 200] {
            let cols = columns::visible_columns(w, &[], &[]);
            let widths = column_widths(&cols, w);
            let used: u16 = widths.iter().sum::<u16>() + (cols.len() - 1) as u16;
            assert!(used <= w, "width {w} used {used} cells");
        }
    }

    /// The empty screen names every provider cctop can read. A new one added
    /// to `Provider` without a line here would look unsupported.
    #[test]
    fn the_empty_state_accounts_for_every_provider() {
        for p in Provider::ALL {
            assert!(
                provider_is_listed(p),
                "{p:?} is missing from the empty state"
            );
        }
        // And each names a real directory rather than an empty string.
        assert!(
            provider_search_paths()
                .iter()
                .all(|(_, path)| !path.is_empty())
        );
    }

    /// Which rows are children has to be readable at the left edge. The tree
    /// glyph saying so lives out in the Project column, and a subagent's dot
    /// used to sit in the same cell as its parent's — so the only way to tell
    /// what a row was meant reading across the whole width and back.
    #[test]
    fn a_subagents_dot_is_indented_under_its_parents() {
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 200);
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.last_active = now.to_rfc3339();
        let parent = session_row(
            &s,
            &cols,
            &widths,
            &RowState {
                selected: false,
                marked: false,
                rang: false,
                alert: None,
                done: false,
                left: false,
                deleting: false,
                query: "",
                expand: Some('▾'),
                indent: "",
                tab: None,
            },
            &now,
        );

        let sub = cctop_core::session::Subagent {
            agent_id: "sub-1".into(),
            agent_type: "general-purpose".into(),
            description: "Review performance".into(),
            model: "claude-opus-5".into(),
            started_at: None,
            last_active: None,
            duration_ms: 0,
            status: cctop_core::session::SubagentStatus::Done,
            cost: 0.0,
            tool_count: 0,
            turns: 0,
            tokens: 0,
            last_text: None,
            tool_use_id: None,
            context: None,
            ghost: false,
        };
        let child = subagent_row(&sub, &cols, &widths, false, true, "", &now);

        assert_eq!(
            parent.spans[0].content, "○ ",
            "a session starts at column 0"
        );
        assert_eq!(child.spans[0].content, " ○", "a subagent starts one in");
        // Indenting must not cost the row its alignment: every other column has
        // to stay under the same header as the parent's.
        let width = |line: &Line| -> usize {
            line.spans
                .iter()
                .map(|s| s.content.chars().count())
                .sum::<usize>()
        };
        assert_eq!(width(&parent), width(&child));
    }

    /// The selected child used to hardcode white ink on the selection wash,
    /// which on the light palette is white on near-white. It has to use the
    /// same style a session row does.
    #[test]
    fn a_selected_subagent_uses_the_selection_style() {
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 200);
        let sub = cctop_core::session::Subagent {
            agent_id: "sub-1".into(),
            agent_type: "general-purpose".into(),
            description: "Review performance".into(),
            model: "claude-opus-5".into(),
            started_at: None,
            last_active: None,
            duration_ms: 0,
            status: cctop_core::session::SubagentStatus::Done,
            cost: 0.0,
            tool_count: 0,
            turns: 0,
            tokens: 0,
            last_text: None,
            tool_use_id: None,
            context: None,
            ghost: false,
        };
        let child = subagent_row(&sub, &cols, &widths, true, true, "", &now);
        let want = theme::selected();
        // Column 0 is the status dot, which keeps its own colour. The next
        // text cell is the one that used to be hardcoded white.
        assert_eq!(child.spans[2].style.fg, want.fg);
        assert_eq!(child.spans[2].style.bg, want.bg);
    }

    /// A heading lines up under the same headers as the sessions it folds,
    /// and says in its label what it holds and how many of those need you.
    ///
    /// 201 cells rather than 200: with CTX% seven wide the flexible column
    /// has twenty-seven of a 200-cell frame, and the label needs twenty-eight
    /// to print itself whole.
    #[test]
    fn a_tree_heading_keeps_the_columns_and_counts_its_sessions() {
        let now = chrono::Utc::now();
        let cols = all_columns();
        let widths = column_widths(&cols, 201);
        let g = crate::tree::Group {
            key: "repo:/r/.git".into(),
            label: "~/r".into(),
            sessions: 3,
            running: 2,
            waiting: 1,
            cost: Some(4.2),
            ..Default::default()
        };
        let heading = group_row(&g, &cols, &widths, false, "", &now);
        let s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        let row = session_row(
            &s,
            &cols,
            &widths,
            &RowState {
                selected: false,
                marked: false,
                rang: false,
                alert: None,
                done: false,
                left: false,
                deleting: false,
                query: "",
                expand: None,
                indent: "├─ ",
                tab: None,
            },
            &now,
        );
        let width =
            |line: &Line| -> usize { line.spans.iter().map(|s| util::cells(&s.content)).sum() };
        assert_eq!(width(&heading), width(&row));

        let text: String = heading.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.contains("▾ ~/r  3 sessions, 1 waiting"), "{text}");
        let project: Vec<_> = COLUMNS
            .iter()
            .filter(|c| c.id == ColumnId::Project)
            .collect();
        let wide = column_widths(&project, 80);
        let alone = group_row(&g, &project, &wide, false, "", &now);
        let label: String = alone.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            label.contains("3 sessions, 1 waiting, 2 running"),
            "{label}"
        );
        assert!(text.contains("$4.20"), "{text}");
        // Waiting outranks working in the heading's dot, as it does on a row.
        assert_eq!(heading.spans[0].style.fg, Some(theme::colors().cost_mid));
        let project: String = row.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            project.contains("├─ "),
            "the session carries its tree glyph"
        );
    }

    /// Highlighting marks the match and changes nothing else — a row that
    /// shifted by a character under the cursor would be worse than no
    /// highlight at all.
    #[test]
    fn highlighting_marks_the_match_without_moving_the_cell() {
        let base = Style::default();
        let cell = pad("Billing API", 20, false);

        let spans = highlight(cell.clone(), "api", base);
        let rebuilt: String = spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(rebuilt, cell, "the cell must survive intact");
        assert_eq!(spans[1].content, "API", "case folds on the cell's side");
        assert_eq!(spans[1].style.fg, Some(theme::colors().accent));

        // No match, no query, and a query that is not in the cell all leave one
        // plain span behind.
        for query in ["", "kingfisher"] {
            let spans = highlight(cell.clone(), query, base);
            assert_eq!(spans.len(), 1);
            assert_eq!(spans[0].style.fg, None);
        }
    }

    /// Regression guard: byte offsets from an ASCII-lowercased copy only line
    /// up while the query is ASCII, and slicing on a bad boundary panics.
    #[test]
    fn highlighting_a_multibyte_cell_does_not_slice_a_character() {
        let base = Style::default();
        let spans = highlight("café ▸ api".to_string(), "api", base);
        let rebuilt: String = spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(rebuilt, "café ▸ api");
        assert_eq!(spans[1].content, "api");

        // A non-ASCII query is left unmarked rather than risked.
        let spans = highlight("café".to_string(), "café", base);
        assert_eq!(spans.len(), 1);
    }

    /// An ordinary row: nothing marked, nothing selected, nothing ringing.
    fn state() -> RowState<'static> {
        RowState {
            selected: false,
            marked: false,
            rang: false,
            alert: None,
            done: false,
            left: false,
            deleting: false,
            query: "",
            expand: None,
            indent: "",
            tab: None,
        }
    }

    /// Which mark a row wears: a tab here wins wherever the row is from; a
    /// row of this machine in its rmux is a tab here too, since every cctop
    /// on it shares one; a remote row its machine has a tab on is the hollow
    /// one; and a remote row from a peer too old to say has none.
    #[test]
    fn a_row_is_marked_by_where_its_tab_is() {
        let local = cctop_core::session::Session::new(Provider::Claude, "a".into());
        let mut far = local.clone();
        far.remote = Some(cctop_core::session::Remote {
            host: "procdb".into(),
            ..Default::default()
        });
        assert_eq!(TabMark::of(&local, false), None);
        assert_eq!(TabMark::of(&local, true), Some(TabMark::Here));
        assert_eq!(TabMark::of(&far, false), None, "an old peer says nothing");
        assert_eq!(TabMark::of(&far, true), Some(TabMark::Here));

        let (mut local, mut far) = (local, far);
        local.in_tab = true;
        far.in_tab = true;
        assert_eq!(TabMark::of(&local, false), Some(TabMark::Here));
        assert_eq!(TabMark::of(&far, false), Some(TabMark::There));
        assert_eq!(TabMark::of(&far, true), Some(TabMark::Here));
    }

    /// The mark leads the label, after any expansion marker.
    #[test]
    fn the_tab_mark_leads_the_label() {
        let now = chrono::Utc::now();
        let cols = [column(ColumnId::Project)];
        let widths = [30];
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.label_source = "/w/api".into();
        s.abbrev_label = "api".into();
        let text = |row: &RowState| {
            session_row(&s, &cols, &widths, row, &now)
                .spans
                .iter()
                .map(|s| s.content.to_string())
                .collect::<String>()
        };
        let here = RowState {
            tab: Some(TabMark::Here),
            ..state()
        };
        assert!(text(&here).starts_with("▣ api"), "{}", text(&here));
        let there = RowState {
            tab: Some(TabMark::There),
            expand: Some('▸'),
            ..state()
        };
        assert!(text(&there).starts_with("▸ □ api"), "{}", text(&there));
        assert!(text(&state()).starts_with("api"), "{}", text(&state()));
    }

    /// `tab_of` finds the tab a row is open in: a remote row by the name `R`
    /// gives its tab, a local one by its agent's pid.
    #[test]
    fn a_rows_tab_is_found_by_name_or_pid() {
        let mut app = crate::tests::test_app();
        let mut far = cctop_core::session::Session::new(Provider::Claude, "p2".into());
        far.remote = Some(cctop_core::session::Remote {
            host: "procdb".into(),
            ..Default::default()
        });
        let mut local = cctop_core::session::Session::new(Provider::Claude, "a".into());
        local.process = Some(cctop_core::proc::ProcInfo {
            process_list: vec![cctop_core::proc::ProcEntry {
                pid: 4321,
                is_root: true,
                ghost: false,
                cpu: 0.0,
                memory: 0,
                args: String::new(),
            }],
            ..Default::default()
        });
        assert_eq!(app.tab_of(&far), None);
        assert_eq!(app.tab_of(&local), None);

        let mut pane = crate::tabs::Pane::for_test("procdb · p2");
        pane.pid = 1;
        pane.resumed = Some(cctop_core::remote_open::tab_name("procdb", "claude", "p2"));
        app.tabs.push(crate::tabs::Tab::new(pane));
        app.tabs
            .push(crate::tabs::Tab::new(crate::tabs::Pane::for_test("claude")));
        assert_eq!(app.tab_of(&far), Some(0));
        assert_eq!(app.tab_of(&local), Some(1));
    }

    fn column(id: ColumnId) -> &'static columns::Column {
        COLUMNS
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id:?} is not a column"))
    }

    /// A free session's cost is `free`, italic as well as dimmed. The slant is
    /// what separates it from the dash of a session whose cost cctop could not
    /// read at all: in the mono palette `dimmer` and `Reset` are one colour,
    /// and there the shape of the word is doing all the work.
    #[test]
    fn a_free_cost_is_set_in_italic_as_well_as_dim() {
        let now = chrono::Utc::now();
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        s.cost_is_free = true;
        s.total_cost = Some(0.0);
        for id in [ColumnId::Cost, ColumnId::CostHour, ColumnId::CostToday] {
            let cols: &[&'static columns::Column] = &[column(id)];
            let line = session_row(&s, cols, &column_widths(cols, 40), &state(), &now);
            let cell = &line.spans[0];
            assert_eq!(cell.content.trim(), "free", "{id:?}");
            assert!(cell.style.add_modifier.contains(Modifier::ITALIC), "{id:?}");
            assert_eq!(cell.style.fg, Some(theme::colors().dimmer), "{id:?}");
        }

        // What the italic is not: a cost cctop could not read keeps its dash,
        // and keeps it upright.
        let mut blank = cctop_core::session::Session::new(Provider::Claude, "b".into());
        blank.cost_available = false;
        let cols: &[&'static columns::Column] = &[column(ColumnId::Cost)];
        let line = session_row(&blank, cols, &column_widths(cols, 40), &state(), &now);
        assert_eq!(line.spans[0].content.trim(), "─");
        assert!(
            !line.spans[0].style.add_modifier.contains(Modifier::ITALIC),
            "a dash is not a statement"
        );
    }

    /// The permission column's colour rule, which the glyph column now rides
    /// on: only a session that asks about nothing is the hot row, and YOLO
    /// says the same thing whatever mode is configured underneath it.
    #[test]
    fn only_a_session_that_asks_nothing_is_a_hot_permission_row() {
        use cctop_core::hook::Permission;
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());
        assert_eq!(
            cell_color(ColumnId::Permission, &s, None),
            theme::colors().dimmer,
            "no hooks reported: quieter still"
        );
        for quiet in [
            Permission::Plan,
            Permission::Ask,
            Permission::AcceptEdits,
            Permission::Auto,
            Permission::DontAsk,
        ] {
            s.permission = Some(quiet);
            assert_eq!(
                cell_color(ColumnId::Permission, &s, None),
                theme::colors().dim,
                "{quiet:?} asks, and stays quiet"
            );
        }
        s.permission = Some(Permission::Bypass);
        assert_eq!(
            cell_color(ColumnId::Permission, &s, None),
            theme::colors().cost_high
        );
        s.yolo = Some(std::sync::Arc::new(cctop_core::yolo::Entry {
            since: "2026-04-10T12:00:00Z".into(),
            allowed: Vec::new(),
            agent: None,
        }));
        assert_eq!(
            cell_color(ColumnId::Permission, &s, None),
            theme::colors().cost_high,
            "YOLO is the same answer, in red"
        );
    }

    /// Ahead/behind is a merge-base walk over the commit graph, so the fixture
    /// is a real repository: no file stands in for a count git has to compute.
    fn repo(branch: &str, ahead: u32, behind: u32) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "cctop-ui-branch-{}-{}",
            std::process::id(),
            branch.replace(['/', ' '], "-")
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp dir");
        git(&root, &["init", "-q", "-b", "main"]);
        commit(&root, "base");
        git(&root, &["branch", "peer"]);
        git(&root, &["branch", "--set-upstream-to=peer"]);
        for n in 0..ahead {
            commit(&root, &format!("ahead-{n}"));
        }
        git(&root, &["checkout", "-q", "peer"]);
        for n in 0..behind {
            commit(&root, &format!("behind-{n}"));
        }
        git(&root, &["checkout", "-q", "main"]);
        if branch != "main" {
            git(&root, &["branch", "-m", branch]);
        }
        root
    }

    fn commit(root: &std::path::Path, file: &str) {
        std::fs::write(root.join(file), "x").expect("file");
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "-m", "step"]);
    }

    /// Every `GIT_*` variable is dropped before the command runs: the suite can
    /// be invoked from inside a git hook, where git has exported `GIT_DIR` and
    /// its kin, and they would aim this at cctop's own checkout instead of at
    /// the fixture. The identity is set here because the machine running the
    /// test need not have one configured globally.
    fn git(root: &std::path::Path, args: &[&str]) {
        let mut cmd = std::process::Command::new("git");
        cmd.arg("-C")
            .arg(root)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let inherited: Vec<std::ffi::OsString> = std::env::vars_os()
            .map(|(key, _)| key)
            .filter(|key| key.to_string_lossy().starts_with("GIT_"))
            .collect();
        for key in inherited {
            cmd.env_remove(key);
        }
        let out = cmd
            .env("GIT_AUTHOR_NAME", "cctop test")
            .env("GIT_AUTHOR_EMAIL", "test@cctop.invalid")
            .env("GIT_COMMITTER_NAME", "cctop test")
            .env("GIT_COMMITTER_EMAIL", "test@cctop.invalid")
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A branch's `↑1 ↓1` trails the name as an annotation: the name keeps the
    /// row's own colour and the mark is tinted — amber while there is something
    /// to push, dim once the row is only behind — and when the column cannot
    /// hold both, the mark is the half that goes.
    #[test]
    fn a_branch_cells_mark_trails_its_name_and_gives_way_first() {
        let now = chrono::Utc::now();
        let cols: &[&'static columns::Column] = &[column(ColumnId::Branch)];
        let widths = column_widths(cols, 40);
        let mut s = cctop_core::session::Session::new(Provider::Claude, "a".into());

        // Ahead and behind at once: both numbers, and amber says there is
        // something to push from this machine.
        let root = repo("main", 1, 1);
        s.label_source = root.to_string_lossy().into_owned();
        assert_eq!(
            columns::render_cell(ColumnId::Branch, &s, &now),
            "main ↑1 ↓1"
        );
        let line = session_row(&s, cols, &widths, &state(), &now);
        assert_eq!(line.spans[0].content.trim_end(), "main");
        assert_eq!(line.spans[1].content, " ↑1 ↓1");
        assert_eq!(line.spans[1].style.fg, Some(theme::colors().cost_mid));
        assert_eq!(
            line.spans[0].style.fg,
            Some(Color::Reset),
            "the name stays the row's own colour"
        );
        std::fs::remove_dir_all(&root).ok();

        // Behind with nothing to push: the same mark, dimmer, and no amber.
        let root = repo("fix", 0, 1);
        s.label_source = root.to_string_lossy().into_owned();
        assert_eq!(columns::render_cell(ColumnId::Branch, &s, &now), "fix ↓1");
        let line = session_row(&s, cols, &widths, &state(), &now);
        assert_eq!(line.spans[1].content, " ↓1");
        assert_eq!(line.spans[1].style.fg, Some(theme::colors().dim));
        std::fs::remove_dir_all(&root).ok();

        // A name long enough that it cannot share its column: the mark goes
        // whole rather than the name being cut short to keep part of it.
        let root = repo("feature/add-conditional-rendering", 1, 1);
        s.label_source = root.to_string_lossy().into_owned();
        let line = session_row(&s, cols, &widths, &state(), &now);
        let text: String = line.spans.iter().map(|sp| sp.content.as_ref()).collect();
        assert!(
            !text.contains('↑'),
            "the mark is dropped before the name is cut: {text:?}"
        );
        assert_eq!(
            text.trim_end(),
            "feature/add…",
            "the name keeps every cell the column has: {text:?}"
        );
        assert_eq!(
            line.spans
                .iter()
                .map(|sp| util::cells(&sp.content))
                .sum::<usize>(),
            12 + 1,
            "the cell still fills its column and its gutter"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}
