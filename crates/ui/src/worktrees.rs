//! `C`: every worktree of the repositories sessions have used, what is left in
//! each, and the keys to clear up.
//!
//! What a worktree's state is, and every refusal, is
//! [`cctop_core::worktree_state`]'s. This lists the answers, asks before it
//! acts, and says how it went. The list is also read on a slow clock with the
//! view closed, for the mark a finished session wears in the table while it
//! has left work uncommitted or unpushed.

use super::*;
use cctop_core::util;
use cctop_core::worktree_state::{Row as Tree, State as Is};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::path::PathBuf;

/// How old the list may get while nobody looks at it.
const STALE: Duration = Duration::from_secs(300);
/// Sooner when a session has finished, which is what puts a mark on a row;
/// not at once, or a fan-out ending one by one would read it every time.
const SETTLE: Duration = Duration::from_secs(30);

/// What a key would do to a worktree, once confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Remove,
    Repair,
    DeleteBuild,
}

/// The view, and what is remembered between two looks.
#[derive(Default)]
pub struct Worktrees {
    /// Worst first. `None` until the first answer.
    pub rows: Option<Vec<Tree>>,
    /// Bytes on disk, measured while the view is open.
    pub sizes: HashMap<PathBuf, u64>,
    pub selected: usize,
    pub scroll: usize,
    /// The question on screen.
    pub confirm: Option<Act>,
    /// An act is being carried out; the next one waits for it.
    pub busy: bool,
    /// When the list was last asked for, and whether the answer is still out.
    asked: Option<Instant>,
    asking: bool,
    /// The sessions that were running then.
    ran: std::collections::HashSet<String>,
    /// Finished sessions that left work behind, by [`Session::key`].
    pub left: std::collections::HashSet<String>,
}

impl App {
    /// The key that opens the view: read the list again, and show the last one
    /// meanwhile.
    pub(super) fn open_worktrees(&mut self) {
        self.mode = Mode::Worktrees;
        self.worktrees.selected = 0;
        self.worktrees.scroll = 0;
        self.worktrees.confirm = None;
        self.ask_worktrees();
        self.needs_redraw = true;
    }

    fn ask_worktrees(&mut self) {
        if self.worktrees.asking || cctop_core::under_test() {
            return;
        }
        self.worktrees.asking = self.tx.send(Request::Worktrees).is_ok();
        self.worktrees.asked = Some(Instant::now());
        self.worktrees.ran = self.running_keys().collect();
    }

    fn running_keys(&self) -> impl Iterator<Item = String> + '_ {
        let here = self.sessions.iter().filter(|s| s.remote.is_none());
        here.filter(|s| s.is_running()).map(Session::key)
    }

    /// Called when the rows moved: is the list due?
    pub(super) fn tick_worktrees(&mut self) {
        if !self.loaded || self.worktrees.asking {
            return;
        }
        let due = match self.worktrees.asked.map(|at| at.elapsed()) {
            None => true,
            Some(age) if age >= STALE => true,
            Some(age) if age >= SETTLE => {
                let running: std::collections::HashSet<String> = self.running_keys().collect();
                !self.worktrees.ran.is_subset(&running)
            }
            Some(_) => false,
        };
        if due {
            self.ask_worktrees();
        }
    }

    pub(super) fn got_worktrees(&mut self, rows: Vec<Tree>) {
        let view = &mut self.worktrees;
        view.asking = false;
        view.left = rows
            .iter()
            .filter(|r| r.left_behind())
            .filter_map(|r| r.agent.clone())
            .collect();
        // The cursor stays on its worktree, and a question about it stands
        // only while it does: the rows may have moved under it.
        let on = view.selected().map(|r| r.path.clone());
        let at = on.and_then(|path| rows.iter().position(|r| r.path == path));
        if at.is_none() {
            view.confirm = None;
        }
        view.selected = at
            .unwrap_or(view.selected)
            .min(rows.len().saturating_sub(1));
        view.rows = Some(rows);
        if self.mode == Mode::Worktrees && !cctop_core::under_test() {
            let paths = self.worktrees.rows.iter().flatten();
            let paths = paths.map(|r| r.path.clone()).collect();
            let _ = self.tx.send(Request::WorktreeSizes { paths });
        }
        self.needs_redraw = true;
    }

    pub(super) fn got_worktree_size(&mut self, path: PathBuf, bytes: u64) {
        self.worktrees.sizes.insert(path, bytes);
        self.needs_redraw = self.needs_redraw || self.mode == Mode::Worktrees;
    }

    pub(super) fn got_worktree_done(&mut self, result: Result<String, String>) {
        self.worktrees.busy = false;
        self.set_status(match result {
            Ok(done) => done,
            Err(why) => format!("Not done: {why}"),
        });
        self.ask_worktrees();
    }

    pub(super) fn on_key_worktrees(&mut self, key: KeyEvent) {
        self.needs_redraw = true;
        if let Some(act) = self.worktrees.confirm.take() {
            if key.code == KeyCode::Char('y') {
                self.worktree_act(act);
            }
            return;
        }
        let last = self.worktrees.rows.as_ref().map_or(0, Vec::len);
        let last = last.saturating_sub(1);
        let selected = &mut self.worktrees.selected;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'C') => self.mode = Mode::List,
            KeyCode::Down | KeyCode::Char('j') => *selected = (*selected + 1).min(last),
            KeyCode::Up | KeyCode::Char('k') => *selected = selected.saturating_sub(1),
            KeyCode::Home | KeyCode::Char('g') => *selected = 0,
            KeyCode::End | KeyCode::Char('G') => *selected = last,
            KeyCode::Char('x') => self.worktree_confirm(Act::Remove),
            KeyCode::Char('r') => self.worktree_confirm(Act::Repair),
            KeyCode::Char('b') => self.worktree_confirm(Act::DeleteBuild),
            KeyCode::Enter => self.worktree_agent(),
            _ => {}
        }
    }

    /// Ask, or say why there is nothing to ask.
    fn worktree_confirm(&mut self, act: Act) {
        let Some(row) = self.worktrees.selected() else {
            return;
        };
        let refusal = match act {
            _ if self.worktrees.busy => Some("the last one is still being done".into()),
            _ if offers(row, act) => None,
            Act::Remove => Some(format!("Not removed: {}", row.why)),
            Act::Repair if row.state == Is::Broken => Some(format!("Not repaired: {}", row.why)),
            Act::Repair => Some("Its link to git is not broken".into()),
            Act::DeleteBuild if row.build.is_empty() => Some("It has no build output".into()),
            Act::DeleteBuild => Some(format!("Not deleted: {}", row.why)),
        };
        match refusal {
            Some(why) => self.set_status(why),
            None => self.worktrees.confirm = Some(act),
        }
    }

    fn worktree_act(&mut self, act: Act) {
        let Some(row) = self.worktrees.selected() else {
            return;
        };
        let Some(common) = row.common.clone() else {
            return;
        };
        let request = Request::WorktreeAct {
            act,
            path: row.path.clone(),
            common,
        };
        self.worktrees.busy = self.tx.send(request).is_ok();
    }

    /// Enter: the agent that worked there last, in its tab while it runs, else
    /// resumed.
    fn worktree_agent(&mut self) {
        let Some(row) = self.worktrees.selected() else {
            return;
        };
        let Some(key) = row.agent.clone() else {
            self.set_status("No session cctop knows of worked in it");
            return;
        };
        let running = row.agent_running;
        self.mode = Mode::List;
        if !self.select_session_row(&key) {
            self.set_status("Its session is hidden by the table's filter");
        } else if running {
            self.attach_selected();
        } else {
            self.resume_selected();
        }
    }
}

impl Worktrees {
    fn selected(&self) -> Option<&Tree> {
        self.rows.as_ref()?.get(self.selected)
    }
}

/// Whether the view offers `act` on `row`. Only what is shown: the worker asks
/// everything again before it acts.
fn offers(row: &Tree, act: Act) -> bool {
    match act {
        Act::Remove => row.state == Is::Safe,
        Act::Repair => row.repair.is_some(),
        Act::DeleteBuild => row.state != Is::InUse && !row.build.is_empty(),
    }
}

fn state_style(state: Is) -> Style {
    let colors = theme::colors();
    Style::default().fg(match state {
        Is::InUse => colors.accent,
        Is::Broken => colors.cost_high,
        Is::Unclear | Is::Uncommitted | Is::Unpushed | Is::Unmerged => colors.cost_mid,
        Is::Main => colors.dim,
        Is::Safe => colors.cost_low,
    })
}

/// What only this worktree has: `3 files ↑2`.
fn left(row: &Tree) -> String {
    let mut parts = Vec::new();
    if row.changed > 0 {
        parts.push(util::plural(row.changed, "file"));
    }
    match (row.unpushed, row.unmerged) {
        (0, 0) => {}
        (0, n) => parts.push(format!("{n} unmerged")),
        (n, _) => parts.push(format!("↑{n}")),
    }
    parts.join(" ")
}

/// The widest the view gets, and the columns that do not stretch.
const WIDTH: u16 = 118;
const STATE_W: usize = 14;
const LEFT_W: usize = 12;
const AGE_W: usize = 4;
const SIZE_W: usize = 7;

fn row_line(app: &App, row: &Tree, now: &chrono::DateTime<chrono::Utc>, w: usize) -> Line<'static> {
    let name = row
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match row.repo() {
        repo if repo.is_empty() || repo == name => name,
        repo => format!("{repo}/{name}"),
    };
    let agent = row
        .agent
        .as_ref()
        .and_then(|key| app.sessions.iter().find(|s| s.key() == *key));
    let agent = agent.map(|s| {
        let dot = if row.agent_running { '●' } else { '○' };
        format!("{dot} {}", s.display_label())
    });
    let age = row
        .touched
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|t| util::relative_age(&t.to_rfc3339(), now))
        .unwrap_or_default();
    let size = app.worktrees.sizes.get(&row.path);
    let size = size.map(|&b| util::compact_bytes(b)).unwrap_or_default();
    // Two flexible columns share what the fixed ones and the gaps leave.
    let flex = w.saturating_sub(STATE_W + LEFT_W + AGE_W + SIZE_W + 6);
    let agent_w = flex * 2 / 5;
    Line::from(vec![
        Span::styled(
            format!(" {} ", util::pad(row.state.label(), STATE_W, false)),
            state_style(row.state),
        ),
        Span::styled(
            format!("{} ", util::pad(&name, flex - agent_w, false)),
            theme::value(),
        ),
        Span::styled(
            format!("{} ", util::pad(&agent.unwrap_or_default(), agent_w, false)),
            theme::label(),
        ),
        Span::raw(format!("{} ", util::pad(&left(row), LEFT_W, false))),
        Span::styled(
            format!(
                "{} {}",
                util::pad(&age, AGE_W, true),
                util::pad(&size, SIZE_W, true)
            ),
            theme::dim(),
        ),
    ])
}

pub(super) fn draw(frame: &mut Frame, area: Rect, app: &mut App, layout: &mut render::Layout) {
    let width = WIDTH.min(area.width.saturating_sub(2));
    let text_w = width.saturating_sub(2) as usize;
    let now = chrono::Utc::now();
    // The border, and the four lines under the list.
    let height = area.height.saturating_sub(4 + 4).max(1) as usize;
    let count = app.worktrees.rows.as_ref().map_or(0, Vec::len);
    let selected = app.worktrees.selected;
    app.worktrees.scroll = app
        .worktrees
        .scroll
        .clamp((selected + 1).saturating_sub(height), selected);

    let mut lines: Vec<Line<'static>> = match &app.worktrees.rows {
        None => vec![Line::styled(" Asking git…", theme::dim())],
        Some(rows) if rows.is_empty() => vec![Line::styled(
            " No session here has worked in a git repository",
            theme::dim(),
        )],
        Some(rows) => rows
            .iter()
            .enumerate()
            .skip(app.worktrees.scroll)
            .take(height)
            .map(|(i, row)| {
                let line = row_line(app, row, &now, text_w);
                match i == selected {
                    true => line.style(theme::selected()),
                    false => line,
                }
            })
            .collect(),
    };
    let mut keys = Vec::new();
    lines.push(Line::default());
    if let Some(row) = app.worktrees.selected() {
        let mut place = util::tildify(&row.path.to_string_lossy());
        if let Some(branch) = &row.branch {
            place = format!("{place}  on {branch}");
        }
        for (text, style) in [(place, theme::value()), (row.why.clone(), theme::label())] {
            let text = util::truncate(&text, text_w.saturating_sub(2));
            lines.push(Line::styled(format!(" {text}"), style));
        }
        // Only the keys that would do something to this one.
        if row.agent.is_some() {
            keys.push(match row.agent_running {
                true => "↵ open its agent",
                false => "↵ resume its agent",
            });
        }
        for (act, key) in [
            (Act::Remove, "x remove"),
            (Act::Repair, "r repair"),
            (Act::DeleteBuild, "b delete build output"),
        ] {
            if offers(row, act) {
                keys.push(key);
            }
        }
    }
    keys.push("Esc close");
    let keys = match app.worktrees.busy {
        true => "working…".to_string(),
        false => keys.join("   "),
    };
    lines.push(Line::styled(format!(" {keys}"), theme::dim()));

    let mut title = format!(" Worktrees · {count} ");
    let rows = app.worktrees.rows.iter().flatten();
    let safe = rows.filter(|r| r.state == Is::Safe).count();
    if safe > 0 {
        title = format!("{title}· {safe} safe to remove ");
    }
    super::modals::scrollable_modal_titled(
        frame,
        area,
        vec![Line::styled(
            title,
            theme::title().add_modifier(Modifier::BOLD),
        )],
        lines,
        width,
        0,
    );
    if let (Some(act), Some(row)) = (app.worktrees.confirm, app.worktrees.selected()) {
        super::modals::draw_worktree_confirm(frame, area, act, row, layout);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::tests::{key, session, test_app};
    use cctop_core::worktree_state::Repair;

    pub(crate) fn tree(name: &str, state: Is) -> Tree {
        Tree {
            path: format!("/nonexistent/repo/.claude/worktrees/{name}").into(),
            common: Some("/nonexistent/repo/.git".into()),
            branch: Some(name.into()),
            state,
            why: "because".into(),
            changed: 0,
            unpushed: 0,
            unmerged: 0,
            build: Vec::new(),
            repair: None,
            agent: None,
            agent_running: false,
            touched: None,
        }
    }

    /// Each key asks only where it could work, and nothing but `y` acts.
    #[test]
    fn an_act_is_offered_only_where_it_applies_and_waits_for_a_yes() {
        let mut app = test_app();
        let mut broken = tree("broken", Is::Broken);
        broken.repair = Some(Repair::Relink);
        let mut busy = tree("busy", Is::InUse);
        busy.build = vec!["target".into()];
        let mut work = tree("work", Is::Uncommitted);
        work.build = vec!["target".into()];
        let safe = tree("safe", Is::Safe);
        app.open_worktrees();
        app.got_worktrees(vec![busy, broken, work, safe]);
        let offered = |app: &mut App, c: char| {
            app.on_key(key(KeyCode::Char(c)));
            let asked = app.worktrees.confirm;
            app.on_key(key(KeyCode::Esc));
            assert_eq!(app.worktrees.confirm, None, "Esc is a no");
            assert!(!app.worktrees.busy);
            assert_eq!(app.mode, Mode::Worktrees);
            asked
        };
        let table = [
            [None, None, None],
            [None, Some(Act::Repair), None],
            [None, None, Some(Act::DeleteBuild)],
            [Some(Act::Remove), None, None],
        ];
        for (i, want) in table.into_iter().enumerate() {
            for (c, want) in ['x', 'r', 'b'].into_iter().zip(want) {
                app.worktrees.selected = i;
                if want.is_none() {
                    app.on_key(key(KeyCode::Char(c)));
                    assert_eq!(app.worktrees.confirm, None, "row {i}, {c}");
                } else {
                    assert_eq!(offered(&mut app, c), want, "row {i}, {c}");
                }
            }
        }
    }

    /// A list that lands while a question is up must not leave the question
    /// about another worktree.
    #[test]
    fn a_new_list_keeps_the_cursor_on_its_worktree_or_drops_the_question() {
        let mut app = test_app();
        app.open_worktrees();
        app.got_worktrees(vec![tree("a", Is::Safe), tree("b", Is::Safe)]);
        app.worktrees.selected = 1;
        app.on_key(key(KeyCode::Char('x')));
        app.got_worktrees(vec![tree("b", Is::Safe), tree("c", Is::Safe)]);
        assert_eq!(app.worktrees.selected, 0);
        assert_eq!(app.worktrees.confirm, Some(Act::Remove));
        app.got_worktrees(vec![tree("c", Is::Safe)]);
        assert_eq!(app.worktrees.confirm, None);
    }

    /// The mark is for a session that finished and left something.
    #[test]
    fn only_a_finished_session_with_work_left_is_marked() {
        let mut app = test_app();
        app.sessions = vec![session("a", false, "/x")];
        let row = |agent: &str, running, changed, unpushed| Tree {
            agent: Some(agent.into()),
            agent_running: running,
            changed,
            unpushed,
            ..tree(agent, Is::Uncommitted)
        };
        app.got_worktrees(vec![
            row("files", false, 1, 0),
            row("commits", false, 0, 1),
            row("running", true, 1, 1),
            row("clean", false, 0, 0),
        ]);
        let mut left: Vec<&str> = app.worktrees.left.iter().map(String::as_str).collect();
        left.sort();
        assert_eq!(left, ["commits", "files"]);
    }
}
