//! Key and mouse handling: translate input events into state changes.

use super::columns::COLUMNS;
use super::line_edit::LineEdit;
use super::select::PAGE;
use super::{AGE_OPTIONS, App, BatchKind, LaunchInto, Mode, Request, render, theme};
/// Longest path the launcher's directory field accepts.
///
/// Comfortably past any real working directory — Linux caps a path at 4096
/// bytes and this is about the width of four terminals — while still bounding
/// what a runaway paste can put in one line.
pub(super) const MAX_PATH_INPUT: usize = 512;

/// Longest name a tab will take.
///
/// The bar truncates well before this, so a longer name is one nobody can read
/// anyway; the cap is here so a paste cannot fill the rmux option with a
/// transcript.
pub(super) const TAB_NAME_MAX: usize = 64;

/// Longest query the tab switcher takes — the same reasoning as the name it
/// is matched against, minus the need to store it anywhere.
const SWITCH_FILTER_MAX: usize = 64;

/// Longest query the help filter takes. Its longest line is well under this;
/// a query past it cannot match anything, so it would only be a paste.
const HELP_FILTER_MAX: usize = 80;

/// Longest line the send box takes: a prompt, not a document — anything
/// longer belongs in the agent's own composer, where it can be read back.
const SEND_MAX: usize = 500;

/// Longest branch name `F` takes. It becomes a directory name as well, and a
/// paste of anything longer was never meant as one.
const BRANCH_MAX: usize = 100;

/// Longest cost floor: more digits than any dollar amount a session reaches.
const COST_MAX: usize = 12;

/// Longest value the settings page takes for one setting.
const SETTING_MAX: usize = 200;

/// Longest query the settings page's filter accepts.
///
/// Short, like the switcher's: it is matched as a substring against a name and
/// a description, and a query longer than this is not narrowing anything — it
/// is a sentence somebody is typing at a list.
const SETTING_FILTER_MAX: usize = 64;

/// How long after a right-click a paste still counts as that click's echo.
///
/// One frame's worth of slack: the terminal writes the click and the clipboard
/// back to back, so anything this close arrived with the button, while a person
/// reaching for Ctrl+Shift+V cannot be here yet.
pub(super) const RIGHT_CLICK_PASTE: Duration = Duration::from_millis(250);

use ratatui::crossterm::event::{
    self, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use std::time::{Duration, Instant};

/// The pasted text as a single line, within `room` more characters — the room
/// left under the cap of the field it is going into (see [`LineEdit::room`]),
/// so a runaway paste is cut here rather than copied whole first.
///
/// Every input on the dashboard is one line drawn in one strip, and none of them
/// has a notion of a cursor on a second row — a newline dropped straight in would
/// be a character the box can neither show nor let you delete past. Each run of
/// line breaks and tabs becomes the one space it stands for, so pasting a wrapped
/// sentence into the search box searches for the sentence rather than for a
/// string no session's text contains. Every other control character is dropped:
/// none of them is anything a query or a message meant to contain, and an escape
/// among them would repaint the strip it landed in.
fn flatten(text: &str, room: usize) -> String {
    let mut out = String::new();
    let mut taken = 0;
    let mut last_was_break = false;
    for c in text.chars() {
        if taken == room {
            break;
        }
        match c {
            // A CRLF is one break, not two spaces, and neither is a line that
            // was indented after it.
            '\n' | '\r' | '\t' => {
                if !last_was_break {
                    out.push(' ');
                    taken += 1;
                }
                last_was_break = true;
            }
            c if c.is_control() => {}
            c => {
                out.push(c);
                taken += 1;
                last_was_break = false;
            }
        }
    }
    out
}

/// A paste typed into `field` at its cursor, flattened to the one line every
/// field is, and cut to `cap`. True when anything went in.
fn paste_into(field: &mut LineEdit, text: &str, cap: usize) -> bool {
    field.insert_str(&flatten(text, field.room(cap)), cap)
}

/// What the cost floor can hold: it is parsed as a number, so nothing else
/// could have been meant.
fn cost_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

impl App {
    pub(super) fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        self.needs_redraw = true;
        // Someone typed, so the next paste is meant even if it repeats the
        // last. Mouse events do not get here, which is the point: the click
        // that comes with a right-click paste must not undo the debounce.
        self.paste.interrupt();

        // Before anything else sees the key, in every mode and on every tab:
        // the arrows move things, and a code heard only on the dashboard is
        // lost to the first arrow that carries you off it.
        // Every code hears every key — `|`, not `||` — or one would lose its
        // place each time another kept a letter.
        if self.hear_rave(key) | self.hear_drunk(key) | self.hear_high(key) {
            return;
        }

        // Moving between tabs and panes has to work from inside a pane, where
        // every other key belongs to the agent. Alt is the modifier left over:
        // Ctrl- is the agent's (Ctrl-C interrupts it), and the function keys are
        // too few to also carry the splits.
        // Except while the settings panel waits for a key to bind: then Alt+n
        // is the answer, not a new tab.
        //
        // And except for the letters readline gives Alt, while a field is being
        // typed in: Alt+B there is a word back, not the next tab that rang —
        // which is still a keystroke away once Enter or Esc puts the field
        // down.
        let readline = matches!(key.code, KeyCode::Char('b' | 'f' | 'd'));
        if key.modifiers.contains(KeyModifiers::ALT)
            && !self.settings_capture
            && !(readline && self.typing())
            && self.on_key_workspace(key)
        {
            return;
        }

        // Inside a pane the keyboard belongs to the agent — every key but the
        // function keys, which are cctop's wherever you are. The footer offers
        // them from inside a pane, so one that reached the agent instead would
        // be a promise the pane quietly broke.
        //
        // The settings tab is a tab and not a pane, so it is asked for by name
        // rather than caught by `tab > 0`: `active_tab` is empty there, and a
        // page whose keys went to the pty underneath would be a page nothing
        // could be typed into. The function keys are cctop's on a tab whatever
        // the tab holds, so they are answered before it takes the keyboard.
        if self.on_settings() && self.mode == Mode::List {
            if matches!(key.code, KeyCode::F(_)) {
                return self.on_key_function(key);
            }
            return self.on_key_settings(key);
        }
        if self.tab > 0 && self.mode == Mode::List {
            if matches!(key.code, KeyCode::F(_)) {
                self.on_key_function(key);
                return;
            }
            // Ctrl+V with a picture on the clipboard, which is the gesture
            // anyone reaches for before they reach for F9. Taken only when
            // there is an image to take it for: with text on the clipboard the
            // key goes to the agent untouched, as it always did.
            //
            // Not every terminal sends it: Windows Terminal binds Ctrl+V to
            // its own paste and the application is never told, so there F9 is
            // the only way in. Unbinding it in the terminal's settings gives
            // this back.
            if key.code == KeyCode::Char('v')
                && key.modifiers.contains(KeyModifiers::CONTROL)
                && self.image_gesture_into_pane()
            {
                return;
            }
            // Through the torn-report filter first: an Esc may be the front of
            // a mouse report split across two reads. See [`super::torn`].
            for key in self.torn.feed(key, Instant::now()) {
                self.key_into_pane(key);
            }
            return;
        }

        // Ctrl-C quits from any mode.
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.request_quit();
            return;
        }

        match self.mode {
            Mode::Search => self.on_key_search(key),
            Mode::SortBy => self.on_key_sortby(key),
            Mode::AgeFilter => self.on_key_age(key),
            Mode::DeleteConfirm => self.on_key_delete(key),
            Mode::KillConfirm => self.on_key_kill(key),
            Mode::ResumeConfirm => self.on_key_resume(key),
            Mode::Serve => self.on_key_serve(key),
            Mode::QuitConfirm => self.on_key_quit(key),
            Mode::RemoteUpdateConfirm => self.on_key_remote_update(key),
            Mode::BatchConfirm | Mode::BatchDeleteBlocked | Mode::BatchKillBlocked => {
                self.on_key_batch(key)
            }
            Mode::CostFilter => self.on_key_cost(key),
            Mode::SendKeys => self.on_key_send(key),
            Mode::NewWorktree => self.on_key_worktree(key),
            Mode::PullRequestUncommitted => match key.code {
                KeyCode::Char('y') => self.mode = Mode::PullRequestTitle,
                _ => self.pull_request_cancel(),
            },
            Mode::PullRequestTitle => match key.code {
                KeyCode::Esc => self.pull_request_cancel(),
                KeyCode::Enter => self.pull_request_send(),
                _ => {
                    self.pull_request
                        .title
                        .key(key, super::pull_request::TITLE_MAX);
                }
            },
            Mode::MovePick => match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.moving.cursor = self.moving.cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let last = self.moving.machines.len().saturating_sub(1);
                    self.moving.cursor = (self.moving.cursor + 1).min(last);
                }
                KeyCode::Enter => self.move_pick(),
                _ => self.move_cancel(),
            },
            Mode::MoveConfirm => match key.code {
                KeyCode::Esc => self.move_cancel(),
                KeyCode::Enter => self.move_confirm(),
                _ => {
                    self.moving.dir.key(key, super::moving::DIR_MAX);
                }
            },
            Mode::RenameTab => self.on_key_rename(key),
            Mode::Note => self.on_key_note(key),
            Mode::Diff => self.on_key_diff(key),
            Mode::SwitchTab => self.on_key_switch(key),
            Mode::AddAccount => self.on_key_add_account(key),
            Mode::Launch => self.on_key_launch(key),
            Mode::LaunchOptions => self.on_key_launch_options(key),
            Mode::RowMenu => self.on_key_menu(key),
            Mode::LaunchCwd => self.on_key_launch_cwd(key),
            Mode::Hooks => self.on_key_hooks(key),
            Mode::ProviderStatus => self.on_key_provider_status(key),
            Mode::Away => self.on_key_away(key),
            Mode::Worktrees => self.on_key_worktrees(key),
            Mode::Insight => self.on_key_insight(key),
            Mode::Wrapped => self.on_key_wrapped(key),
            Mode::Conversation => self.on_key_conversation(key),
            Mode::Recall => self.on_key_recall(key),
            Mode::Help => self.on_key_help(key),
            Mode::DeleteBlocked | Mode::KillBlocked => self.mode = Mode::List,
            // Any key, like the other panels that only have something to say;
            // and the link let go of with it, there being nothing left to draw.
            // Except `e`, which chooses the address the link goes out on.
            Mode::ShareQr if key.code == KeyCode::Char('e') && key.modifiers.is_empty() => {
                self.rename_share_prompt()
            }
            Mode::ShareQr => {
                self.mode = Mode::List;
                self.share_qr = None;
            }
            Mode::RenameAddress => self.on_key_address(key),
            Mode::List => {
                self.reload_settings();
                if let Some(key) = self.keymap.apply(key) {
                    self.on_key_list(key);
                }
            }
        }
    }

    /// One key for the focused pane's agent, once it is known not to be part of
    /// a torn mouse report.
    fn key_into_pane(&mut self, key: KeyEvent) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        // A kept dead pane has nobody to type to. It is on screen to be read,
        // and the banner on it promises that any key puts it away.
        if pane.dead.is_some() {
            self.close_pane();
            return;
        }
        // Paging through history, which the wheel could already do and the
        // keyboard could not. Both ask the screen first, so an agent in
        // fullscreen still gets these keys for its own scrolling.
        let scrolled = match pane.rmux.as_deref() {
            Some(name) => key.modifiers.is_empty() && cctop_core::rmux::scroll_key(name, key.code),
            None => pane.view.scroll_key(key),
        };
        if scrolled {
            return;
        }
        // The agent this key is going to, taken before the borrow ends:
        // answering its question is the one thing no hook reports.
        let agent = pane.agent();
        pane.note_input(false);
        let alive = pane.view.send_key(pane.translate_key(key));
        self.mark_answered(agent);
        if !alive {
            self.close_pane();
            self.set_status("The agent's terminal closed");
        }
    }

    /// Deliver the keys the torn-report filter held, once it has waited long
    /// enough to know they were typed.
    pub(super) fn tick_torn(&mut self) {
        for key in self.torn.expire(Instant::now()) {
            // Only where they were headed: a pane still on screen. A key held
            // across a switch to the dashboard is dropped rather than read there
            // as a command nobody meant for it.
            if self.tab > 0 && self.mode == Mode::List {
                self.key_into_pane(key);
            }
        }
    }

    /// A paste, which the terminal hands over whole rather than as the keys it
    /// spells.
    ///
    /// Inside a pane it belongs to the agent and goes down the pty in one write;
    /// see [`Attach::send_paste`](cctop_core::attach::Attach::send_paste) for what
    /// happens to it on the way. Everywhere else the only thing on screen that
    /// can hold text is whichever one-line input is open, so a paste is typing
    /// into that and nothing at all when none is open. It is deliberately not a
    /// shortcut for anything: pasting into the dashboard is somebody aiming at a
    /// box, and answering it with an action would be a command nobody typed.
    ///
    /// The same text again within `paste_debounce_ms` of the last one having
    /// been handed on is one paste, and the second is dropped: some layer
    /// between the terminal and here can deliver a paste twice under load, and
    /// nobody pastes the same thing twice in a quarter of a second on purpose.
    /// A key pressed in between resets that; see [`cctop_core::paste::Debounce`].
    pub(super) fn on_paste(&mut self, text: &str) {
        self.needs_redraw = true;
        self.paste.window = self.settings.paste_debounce();
        if !self.paste.admit(text.as_bytes(), Instant::now()) {
            return;
        }
        self.deliver_paste(text);
        // Timed from here rather than from arrival, so a paste that was slow to
        // get through does not use up the window its echo is caught in.
        self.paste.delivered(Instant::now());
    }

    /// A paste that is not an echo of the last one.
    fn deliver_paste(&mut self, text: &str) {
        // An image that arrived as text — one of the ways one reaches a cctop
        // running over ssh, where the clipboard is on the machine the ssh was
        // typed on and no helper on this side can see it. What is pasted is a
        // file here, and what the agent is given is its path — the same as F9,
        // by a different road.
        if let Some(image) = cctop_core::clipboard::image_from_paste(text) {
            match cctop_core::clipboard::write_image(&image) {
                Ok(path) => {
                    let shown = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.set_status(format!("Pasted {shown}"));
                    self.show_paste_preview(&path);
                    self.paste_text(&format!("{} ", path.display()));
                }
                // The paste is not put through as text on a failure: 100KB of
                // base64 in front of an agent is worse than nothing having
                // happened, and the status line says what did.
                Err(e) => self.set_status(format!("Could not save the pasted image: {e}")),
            }
            return;
        }
        self.paste_text(text);
    }

    /// A paste, once it is known to be text.
    fn paste_text(&mut self, text: &str) {
        // Not while the settings page is up: it covers the tab without being
        // it, so there is no pane to paste into, and its fields are below.
        if self.tab > 0 && self.mode == Mode::List && !self.on_settings() {
            if let Some(pane) = self.focused_pane() {
                // The same bookkeeping a keystroke does: text put in front of an
                // agent is an answer to whatever it asked, and no hook reports
                // that.
                let agent = pane.agent();
                pane.note_input(false);
                let alive = pane.view.send_paste(text);
                self.mark_answered(agent);
                if !alive {
                    self.close_pane();
                    self.set_status("The agent's terminal closed");
                }
            }
            return;
        }

        match self.mode {
            // To `setup-token` once it is running — it may ask for the code
            // the browser showed — and to the name field before.
            Mode::AddAccount => match self.add_account.pane.as_mut() {
                Some(pane) => {
                    pane.view.send_paste(text);
                }
                None if self.add_account.outcome.is_none() && !self.add_account.named => {
                    paste_into(&mut self.add_account.name, text, TAB_NAME_MAX);
                }
                None => {}
            },
            Mode::Search => {
                if paste_into(&mut self.search, text, usize::MAX) {
                    self.search_edited();
                }
            }
            Mode::SendKeys => {
                paste_into(&mut self.send_input, text, SEND_MAX);
            }
            // An error message copied from somewhere is the likeliest thing
            // to ask about.
            Mode::Recall => {
                if let Some(view) = self.recall.as_mut()
                    && paste_into(&mut view.query, text, super::recall::QUERY_MAX)
                {
                    view.typed();
                }
            }
            Mode::NewWorktree => {
                paste_into(&mut self.worktree_input, text, BRANCH_MAX);
            }
            Mode::PullRequestTitle => {
                paste_into(
                    &mut self.pull_request.title,
                    text,
                    super::pull_request::TITLE_MAX,
                );
            }
            Mode::MoveConfirm => {
                paste_into(&mut self.moving.dir, text, super::moving::DIR_MAX);
            }
            Mode::RenameAddress => self.paste_address(text),
            Mode::Note => {
                paste_into(
                    &mut self.sidebar.note_input,
                    text,
                    cctop_core::notes::NOTE_MAX,
                );
            }
            Mode::RenameTab => {
                // The clipboard a right-click brought along with it, not a
                // paste anyone asked for. See `rename_opened_by_click`.
                if let Some(at) = self.rename_opened_by_click.take()
                    && at.elapsed() < RIGHT_CLICK_PASTE
                {
                    return;
                }
                paste_into(&mut self.rename_input, text, TAB_NAME_MAX);
            }
            // Pasting a path in is the point of this field: a directory deep
            // enough to be worth typing is one you copied from somewhere.
            Mode::LaunchCwd => {
                if paste_into(&mut self.launch_cwd_input, text, MAX_PATH_INPUT) {
                    self.launch_cwd_edited();
                }
            }
            // A model id or a branch name, copied from somewhere.
            Mode::LaunchOptions if self.launch_opt_edit.is_some() => {
                paste_into(&mut self.launch_opt_input, text, BRANCH_MAX);
            }
            Mode::SwitchTab => {
                if paste_into(&mut self.switch_filter, text, SWITCH_FILTER_MAX) {
                    self.switch_cursor = 0;
                }
            }
            // The cost floor is a number, so a paste is filtered the way typing
            // one is rather than flattened: anything that is not a digit or a
            // point could not have been typed here either.
            Mode::CostFilter => {
                let digits: String = text.chars().filter(|c| cost_char(*c)).collect();
                self.cost_input.insert_str(&digits, COST_MAX);
            }
            // A paste into the settings page goes to whichever of its two text
            // fields is live: the filter while nothing is being typed, the
            // value when a number is. Nothing else on the page could want text,
            // and guessing wrong would paste a cost floor into the filter that
            // finds rows.
            Mode::List if self.on_settings() => {
                let cap = self.cf.max().unwrap_or(SETTING_MAX);
                // A token has no inner whitespace, and a paste from a web
                // page often brings a newline with it.
                let text = match self.cf.masked() {
                    true => text.chars().filter(|c| !c.is_whitespace()).collect(),
                    false => text.to_string(),
                };
                if let Some(input) = &mut self.settings_input {
                    paste_into(input, &text, cap);
                } else {
                    let pasted = paste_into(&mut self.settings_filter, &text, SETTING_FILTER_MAX);
                    if pasted {
                        self.settings_after_filter();
                    }
                }
            }
            // A paste into the help is a paste into its filter, typing or not:
            // nothing else on the page could want text.
            Mode::Help => {
                let pasted = paste_into(&mut self.help_filter, text, HELP_FILTER_MAX);
                self.help_typing |= pasted;
                if pasted {
                    self.help_scroll = 0;
                }
            }
            _ => {}
        }
    }

    /// The clipboard's image written to a file, and its path — the form an
    /// agent can actually read one in. Says why when there is nothing to paste.
    ///
    /// Every failure is reported in the status line rather than swallowed: a
    /// key that silently does nothing is indistinguishable from one that is not
    /// bound, and the two answers this can give — an empty clipboard, and a
    /// machine with no helper installed — are things the user can act on.
    fn image_paste(&mut self) -> Option<String> {
        self.needs_redraw = true;
        match cctop_core::clipboard::image_to_file(true) {
            Ok(path) => {
                let shown = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.set_status(format!("Pasted {shown}"));
                self.show_paste_preview(&path);
                Some(path.display().to_string())
            }
            Err(why) => {
                self.set_status(why.message());
                None
            }
        }
    }

    /// F9 on the dashboard, where there is no composer to type into.
    ///
    /// The image is read first and the destination decided after, which is the
    /// whole of what was wrong here to begin with: asking `send_prompt` first
    /// meant a row with no local process refused the key with "no local process
    /// to type into" — a true sentence about a question nobody asked, and no
    /// clue that it was the image key that had just been pressed.
    ///
    /// With a session that can be typed into, the path goes into the box that
    /// types for it, the field left open for the sentence that follows. With
    /// none — a finished session, a subagent, a row on another machine — the
    /// file has still been written and the status line names it in full, which
    /// is the most that can be done with an image nobody is waiting for.
    ///
    /// Not copied to the clipboard, tempting as it is: the clipboard is where
    /// the image just came from, and putting a path there would delete the
    /// screenshot the next F9 was going to read. A key that destroys its own
    /// input on the way past is worse than one that only reports.
    fn paste_image_from_the_list(&mut self) {
        let Some(path) = self.image_paste() else {
            return;
        };
        self.send_prompt();
        if self.mode == Mode::SendKeys {
            self.send_input = format!("{path} ").into();
            return;
        }
        // `send_prompt` will have said why it could not open, which is no
        // longer the news.
        self.set_status(format!("Saved {path}"));
    }

    /// The image paste as a gesture rather than as a key: pastes and returns
    /// true when the clipboard holds an image, and says nothing at all when it
    /// does not.
    ///
    /// Silence is the point. `F9` is pressed to paste an image and so reports
    /// when there is none; `Ctrl+V` is pressed to paste *whatever* is there,
    /// and a status line saying "no image on the clipboard" every time someone
    /// pastes a line of text would be cctop talking over the thing they were
    /// doing.
    ///
    /// ponytail: the right button is not one of these, and was for a day. In
    /// Windows Terminal it *copies* when there is a selection and pastes only
    /// when there is not — so a user selecting output and right-clicking to
    /// copy it got an image pasted into their agent instead. A gesture whose
    /// meaning depends on a selection cctop cannot see is not one it can take.
    fn image_gesture_into_pane(&mut self) -> bool {
        // No terminal ask on this path: Ctrl+V is pressed for whatever is on
        // the clipboard, usually text, and a clipboard-read escape plus a wait
        // on every paste would stall the common case for the rare one.
        let Ok(path) = cctop_core::clipboard::image_to_file(false) else {
            return false;
        };
        self.needs_redraw = true;
        let shown = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.send_to_focused_pane(&format!("{} ", path.display()));
        self.set_status(format!("Pasted {shown}"));
        self.show_paste_preview(&path);
        true
    }

    /// Text typed at the focused pane's agent, with the bookkeeping a paste
    /// carries: what is put in front of an agent answers whatever it asked.
    fn send_to_focused_pane(&mut self, text: &str) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        let agent = pane.agent();
        pane.note_input(false);
        let alive = pane.view.send_paste(text);
        self.mark_answered(agent);
        if !alive {
            self.close_pane();
            self.set_status("The agent's terminal closed");
        }
    }

    /// The clipboard a right-click asked for, pasted into the pane it was
    /// asked from — if that is still where the keyboard is. A click and then a
    /// move to another tab before PowerShell answered must not paste into
    /// whatever is in front now.
    pub(super) fn got_clipboard(&mut self, pane: u32, text: Result<String, String>) {
        self.clipboard_pending = false;
        let here = self.focused_pane().is_some_and(|p| p.pid == pane);
        match text {
            Ok(text) if here && !text.is_empty() => self.send_to_focused_pane(&text),
            Ok(_) => {}
            Err(why) => self.set_status(format!("Nothing pasted: {why}")),
        }
    }

    /// F9 inside a pane: the image, then a space, typed at the agent.
    ///
    /// A space after it because the path is the start of a sentence, not the
    /// whole of one — "what is wrong with this?" follows, and every harness
    /// needs the path separated from it.
    fn paste_image_into_pane(&mut self) {
        let Some(path) = self.image_paste() else {
            return;
        };
        self.send_to_focused_pane(&format!("{path} "));
    }

    /// Hold the image that was just filed up in the corner for a few seconds.
    ///
    /// Decode failure is silent on purpose: the path is already on its way to
    /// the agent and the status line has already named the file, so a preview
    /// that cannot decode is a nicety lost, not part of the paste.
    fn show_paste_preview(&mut self, path: &std::path::Path) {
        let Ok(image) = image::open(path) else {
            return;
        };
        self.paste_preview = Some(super::PastePreview {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            at: Instant::now(),
            image: ratatui_image::picker::Picker::halfblocks().new_resize_protocol(image),
        });
    }

    /// The multiplexer keys, live everywhere including inside a pane. Returns
    /// false for an Alt- combination that means nothing here, so it still
    /// reaches the agent.
    /// Whether the keyboard is going into a text field just now, rather than
    /// driving a list — the question behind giving readline its Alt letters.
    pub(super) fn typing(&self) -> bool {
        match self.mode {
            Mode::Search
            | Mode::CostFilter
            | Mode::SendKeys
            | Mode::NewWorktree
            | Mode::PullRequestTitle
            | Mode::MoveConfirm
            | Mode::RenameTab
            | Mode::RenameAddress
            | Mode::SwitchTab
            | Mode::Note
            | Mode::Recall
            | Mode::LaunchCwd => true,
            Mode::LaunchOptions => self.launch_opt_edit.is_some(),
            Mode::AddAccount => {
                let flow = &self.add_account;
                flow.pane.is_none() && flow.outcome.is_none() && !flow.named
            }
            Mode::List if self.on_settings() => {
                self.settings_input.is_some() && !self.settings_capture
            }
            Mode::Help => self.help_typing,
            _ => false,
        }
    }

    fn on_key_workspace(&mut self, key: KeyEvent) -> bool {
        match key.code {
            // Shifted, the arrows carry the tab instead of moving between them
            // — the keyboard's half of dragging one along the bar.
            KeyCode::Left if key.modifiers.contains(KeyModifiers::SHIFT) => self.move_workspace(-1),
            KeyCode::Right if key.modifiers.contains(KeyModifiers::SHIFT) => self.move_workspace(1),
            KeyCode::Left => self.cycle_workspace(-1),
            KeyCode::Right => self.cycle_workspace(1),
            // The dashboard is tab 1, matching where it sits in the tab bar.
            KeyCode::Char(c @ '1'..='9') => self.show_tab(c as usize - '1' as usize),
            KeyCode::Char('n') => self.launch_prompt(LaunchInto::Tab),
            // The tab half of `b` on the dashboard: both go to what rang.
            KeyCode::Char('b') => self.next_waiting_tab(),
            // The keyboard's way into what a right-click opens — the modal
            // renames and paints, and the bar is not the only way to reach it.
            KeyCode::Char('r') => match self.tab {
                0 => self.set_status("The dashboard is not a tab to rename"),
                tab => self.rename_prompt(tab),
            },
            KeyCode::Char('t') => self.switch_prompt(),
            KeyCode::Char('v') => self.launch_prompt(LaunchInto::Split { stacked: false }),
            KeyCode::Char('s') => self.launch_prompt(LaunchInto::Split { stacked: true }),
            KeyCode::Char('o') => match self.active_tab() {
                Some(tab) => tab.cycle_focus(),
                None => return false,
            },
            KeyCode::Char('w') => self.close_pane(),
            // Not taken on the dashboard, where there is no pane to zoom, so
            // it still reaches whatever would have read it there.
            KeyCode::Char('z') if self.tab > 0 => self.toggle_zoom(),
            // Shifted for the same reason as `W`, and because `r` renames: the
            // agent is ended and resumed, on whatever version is now installed.
            // On the dashboard it restarts the selected row's tab, and only from
            // the table itself: over a modal the selection is not what is on
            // screen, and an agent must not be ended by a key aimed at a dialog.
            KeyCode::Char('R') if self.tab == 0 && self.mode != Mode::List => {}
            KeyCode::Char('R') => self.restart_pane(),
            // Shifted, because it is the irreversible one: `w` on a rmux-backed
            // pane only detaches, and the key that ends the agent should not be
            // the same key with a slip of a finger.
            KeyCode::Char('W') if key.modifiers.contains(KeyModifiers::SHIFT) => self.kill_pane(),
            // `c` for cast, shifted because a bare Alt+c is a word-capitalise
            // in every readline a shell pane might be running. On the
            // dashboard there is no terminal to record, so the key is not
            // taken there.
            KeyCode::Char('C') if self.tab > 0 => self.toggle_recording(),
            // The sidebar beside an agent's pane: `i` for what is in it, `e`
            // to write in it. Only in a tab, which is the only place it is.
            KeyCode::Char('i') if self.tab > 0 => self.toggle_sidebar(),
            KeyCode::Char('e') if self.tab > 0 => self.edit_note(),
            KeyCode::Char('g') if self.tab > 0 => self.open_git_viewer(),
            _ => return false,
        }
        true
    }

    fn on_key_launch(&mut self, key: KeyEvent) {
        let n = self.launch_choices().len().max(1);
        // Any key is a change of mind about a launch still waiting on its
        // host, which must not open a tab over whatever comes next.
        self.recent_wait = None;
        match key.code {
            // One of the launches listed to be made again, by its number.
            KeyCode::Char(c @ '1'..='9') => self.start_recent(c as usize - '1' as usize),
            // Backing out of the launcher abandons the handoff with it: a brief
            // left pending would be typed at whatever agent is started next,
            // which by then is an unrelated one.
            KeyCode::Esc => {
                self.mode = Mode::List;
                self.pending_brief = None;
                self.pending_fork = None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.launch_cursor = (self.launch_cursor + n - 1) % n
            }
            KeyCode::Down | KeyCode::Char('j') => self.launch_cursor = (self.launch_cursor + 1) % n,
            // Only where there is more than one account to be in, so the key is
            // absent rather than inert on the machines that have never had two.
            KeyCode::Char('p') => self.cycle_launch_profile(),
            // `c` for the directory it will start in. Not offered while
            // reattaching or starting a launch again: either already has a
            // place, and a path typed there would be quietly ignored.
            KeyCode::Char('c') if !self.launch_is_placed() => self.edit_launch_cwd(),
            // The harness's own options — model, account, permissions,
            // worktree. Enter does not go through them: it starts at once,
            // with whatever they say, as it always has.
            KeyCode::Right | KeyCode::Char('l') => self.open_launch_options(),
            KeyCode::Enter if self.picked_recent().is_some() => {
                self.start_recent(self.picked_recent().unwrap_or_default())
            }
            KeyCode::Enter => {
                // A row that cannot go where the launcher points says why and
                // leaves the launcher up, to pick another row or another place.
                if let Some(why) = self
                    .launch_offer
                    .get(self.launch_cursor)
                    .and_then(|c| self.launch_blocked(c))
                {
                    self.set_status(why);
                    return;
                }
                self.mode = Mode::List;
                self.launch_selected();
            }
            _ => {}
        }
    }

    /// Typing the launcher's working directory.
    ///
    /// Accepting is where the path is checked, not where it is typed: a
    /// directory half-spelled is not yet wrong, and colouring it red on the way
    /// through would be noise on every keystroke.
    fn on_key_launch_cwd(&mut self, key: KeyEvent) {
        match key.code {
            // Back to the list with the old directory intact. Cancelling has to
            // leave the launch exactly as it was found, or Esc becomes a way to
            // lose the setting you were trying to change.
            KeyCode::Esc => {
                self.launch_cwd_checking = None;
                self.mode = self.launch_cwd_from;
            }
            KeyCode::Enter => self.take_launch_cwd(),
            // Tab fills in what the suggestions agree on. The list below the
            // field is what makes the key discoverable; without it a path still
            // has to be spelled to the last character.
            KeyCode::Tab => self.complete_launch_cwd(),
            // Into the suggestions and back out again. Nothing else in this
            // field wanted the arrows, and the launcher's own list is not being
            // moved while its directory is being typed.
            KeyCode::Down => self.step_launch_cwd(true),
            KeyCode::Up => self.step_launch_cwd(false),
            // Bounded like every other one-line input here: a path longer than
            // this is not one anybody typed on purpose.
            _ => {
                if self.launch_cwd_input.key(key, MAX_PATH_INPUT).changed() {
                    self.launch_cwd_edited();
                }
            }
        }
        self.needs_redraw = true;
    }

    /// The integration panel. Every action rewrites somebody's settings file,
    /// so each is a distinct letter — there is no cursor to land on the wrong
    /// row and no Enter that does whatever was last highlighted.
    /// Scroll the report, or close it. Nothing here can change a session: both
    /// reports are read-only and the overlay is too.
    fn on_key_insight(&mut self, key: KeyEvent) {
        // Lines that fit on a normal terminal, used as the page step. The
        // overlay does not know the frame height here, so a page is a sensible
        // fixed jump rather than a wrong computed one.
        const PAGE: u16 = 20;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('b') => {
                self.mode = Mode::List;
                self.insight = None;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.insight_scroll = self.insight_scroll.saturating_add(1)
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.insight_scroll = self.insight_scroll.saturating_sub(1)
            }
            KeyCode::PageDown | KeyCode::Char(' ') => {
                self.insight_scroll = self.insight_scroll.saturating_add(PAGE)
            }
            KeyCode::PageUp => self.insight_scroll = self.insight_scroll.saturating_sub(PAGE),
            KeyCode::Home => self.insight_scroll = 0,
            // The other report, without going back to the table first: the two
            // answer halves of the same question.
            KeyCode::Char('o') => self.open_insight("optimize"),
            KeyCode::Char('c') => self.open_insight("compare"),
            _ => {}
        }
    }

    fn on_key_hooks(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                self.mode = Mode::List;
                self.hooks = None;
            }
            KeyCode::Char('i') => self.set_hooks(cctop_core::hook::Scope::User, true),
            KeyCode::Char('x') => self.set_hooks(cctop_core::hook::Scope::User, false),
            KeyCode::Char('p') | KeyCode::Char('P') => match self.hook_project() {
                Some(dir) => self.set_hooks(
                    cctop_core::hook::Scope::Project(dir),
                    key.code == KeyCode::Char('p'),
                ),
                None => self.set_status("The selected session has no project directory here"),
            },
            _ => {}
        }
    }

    /// The browser panel's keys.
    ///
    /// `l` and `t` start rather than toggle, and both are offered while a
    /// server is up: switching between them is a stop and a start, which is
    /// what changing whether the page is on the internet actually is.
    fn on_key_serve(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.mode = Mode::List,
            KeyCode::Char('l') => self.start_serving(false),
            KeyCode::Char('t') => self.start_serving(true),
            KeyCode::Char('x') => self.stop_serving(),
            KeyCode::Char('a') => self.open_tunnel_settings(),
            KeyCode::Char('r') => self.serve_on_new_links(),
            KeyCode::Char('e') => self.rename_dashboard_prompt(),
            // Only a tunnel's link is worth a code: the loopback one is the
            // link a phone cannot open.
            KeyCode::Char('c') => match self.serving.as_ref().is_some_and(|s| s.public.is_some()) {
                true => self.serve_qr = !self.serve_qr,
                false => self.set_status("A QR code is for the tunnel's link — t opens one"),
            },
            KeyCode::Char('o') => match self.serving.as_ref().map(|s| s.best().to_string()) {
                Some(link) => match crate::share::open_in_browser(&link) {
                    true => self.set_status("Opening the page in your browser"),
                    false => self.set_status("No browser to open it with — y copies the link"),
                },
                None => self.set_status("Nothing is being served yet"),
            },
            KeyCode::Char('y') => match self.serving.as_ref().map(|s| s.best().to_string()) {
                Some(link) => {
                    crate::render::copy_to_clipboard(&link);
                    // The token is in the link, so this is a credential leaving
                    // the process. Said plainly rather than a silent "copied".
                    self.set_status("Link copied — it carries the token that opens it");
                }
                None => self.set_status("Nothing is being served yet"),
            },
            _ => {}
        }
    }

    fn on_key_search(&mut self, key: KeyEvent) {
        match key.code {
            // Enter is "I meant that one"; Esc is backing out. Only the former
            // is worth remembering, or the history fills with abandoned
            // prefixes typed on the way to somewhere else.
            KeyCode::Enter => {
                self.remember_query();
                self.mode = Mode::List;
            }
            KeyCode::Esc => self.mode = Mode::List,
            // Tab rather than a letter: every printable character belongs to the
            // query being typed.
            KeyCode::Tab => self.toggle_content_search(),
            KeyCode::Up => self.history_step(1),
            KeyCode::Down => self.history_step(-1),
            _ => {
                if self.search.key(key, usize::MAX).changed() {
                    self.search_edited();
                }
            }
        }
    }

    /// The resume confirmation, shown only when the session is already running.
    fn on_key_resume(&mut self, key: KeyEvent) {
        self.mode = Mode::List;
        if key.code == KeyCode::Char('y') {
            self.resume_now();
        }
    }

    /// The help text is longer than most terminals are tall, so the navigation
    /// keys scroll it, `/` narrows it, and everything else still dismisses it.
    ///
    /// Esc peels: a filter first, then the page. Closing on the Esc that was
    /// meant to clear a query would throw away the page you had just found
    /// your way to; clearing it on the way out costs one more press.
    fn on_key_help(&mut self, key: KeyEvent) {
        let step = |app: &mut App, delta: i32| {
            app.help_scroll =
                (app.help_scroll as i32 + delta).clamp(0, app.help_max_scroll as i32) as u16;
        };
        if self.help_typing {
            match key.code {
                KeyCode::Esc => {
                    self.help_filter.clear();
                    self.help_typing = false;
                    self.help_scroll = 0;
                }
                // Done typing, filter kept: the letters scroll again.
                KeyCode::Enter => self.help_typing = false,
                KeyCode::Up => step(self, -1),
                KeyCode::Down => step(self, 1),
                KeyCode::PageUp => step(self, -(PAGE as i32)),
                KeyCode::PageDown => step(self, PAGE as i32),
                _ => {
                    if self.help_filter.key(key, HELP_FILTER_MAX).changed() {
                        self.help_scroll = 0;
                    }
                }
            }
            return;
        }
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => step(self, -1),
            KeyCode::Down | KeyCode::Char('j') => step(self, 1),
            KeyCode::PageUp => step(self, -(PAGE as i32)),
            KeyCode::PageDown | KeyCode::Char(' ') => step(self, PAGE as i32),
            KeyCode::Home | KeyCode::Char('g') => self.help_scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.help_scroll = self.help_max_scroll,
            // Back into the query that is there, with the cursor at its end,
            // rather than a fresh one: `/` after Enter is how a filter gets
            // refined.
            KeyCode::Char('/') => self.help_typing = true,
            KeyCode::Esc if !self.help_filter.is_empty() => {
                self.help_filter.clear();
                self.help_scroll = 0;
            }
            _ => {
                self.mode = Mode::List;
                self.help_scroll = 0;
                self.help_filter.clear();
            }
        }
    }

    /// The settings page: a cursor over every setting, view choice and keybind,
    /// changed in place, with `/` to find one and `e` for the whole file.
    ///
    /// A tab rather than an overlay, so the keys that leave it are the keys
    /// that leave a tab — and `q` closes cctop here, as it does everywhere
    /// else, rather than quietly backing out of a page that is now a place with
    /// an address.
    fn on_key_settings(&mut self, key: KeyEvent) {
        // Waiting for a key takes every key, including the ones that would
        // otherwise move or close the page — they are what may be bound.
        if self.settings_capture {
            return self.settings_capture_key(key);
        }
        // A tunnel row asking before it deletes something takes the next key
        // as its answer, Esc included: `y` does it, anything else keeps it.
        if self.cf.confirm.is_some() {
            return self.tunnel_answer_key(key);
        }
        // A QR code over the page takes the next key to put it away; with
        // the filter or a field open, `q` is a letter and not a code.
        let typing = self.settings_typing || self.settings_input.is_some();
        if (self.cf.qr.is_some() || !typing) && self.tunnel_qr_key(key) {
            return;
        }
        // A value being typed is readline, not navigation: every key that is
        // not Enter or Esc belongs to the field.
        let cap = self.cf.max().unwrap_or(SETTING_MAX);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if let Some(input) = &mut self.settings_input {
            match key.code {
                KeyCode::Esc => self.settings_drop_input(),
                KeyCode::Enter => self.settings_commit_input(),
                // The link that makes a token with the right permissions,
                // from the one field that wants a token.
                KeyCode::Char('o') if ctrl && self.cf.masked() => self.copy_token_link(),
                _ => {
                    input.key(key, cap);
                }
            }
            return;
        }
        // Two layers, in the order they can be true, as the help sheet is: the
        // filter swallows letters while it is open, and the list only gets the
        // keys that are not letters.
        match (self.settings_typing, key.code) {
            // Esc clears the query and gives the letters back in one press.
            // Only that, because a page whose filter cannot be closed is a page
            // Esc cannot leave: every further press would clear an already
            // empty field and eat the key that was meant to be the way out.
            (true, KeyCode::Esc) => {
                self.settings_filter.clear();
                self.settings_typing = false;
                self.settings_after_filter();
            }
            // Enter changes the row *and* gives the letters back, rather than
            // only giving the letters back and needing a second press. The help
            // ends typing on Enter because it has no row to change; this page's
            // whole verb is changing the row under the cursor, and the filter is
            // only the way to find it — so `↵ change` in the footer has to be
            // true, and a filter that made it take two presses was a lie in the
            // one place where the row is the point. The arrows still move the
            // cursor while typing, which is the other thing one wants to do
            // between finding a row and changing it.
            (true, KeyCode::Enter) => {
                self.settings_typing = false;
                self.settings_activate();
            }
            (true, KeyCode::Up) => self.settings_step(-1),
            (true, KeyCode::Down) => self.settings_step(1),
            (true, KeyCode::PageUp) => self.settings_step(-(PAGE as i32)),
            (true, KeyCode::PageDown) => self.settings_step(PAGE as i32),
            // Everything else is text, because the filter is what `/` opened
            // and there is no motion to lose by not being able to type `j`.
            (true, _) => self.settings_type(key),
            // Back into the query that is there, with the cursor at its end,
            // rather than a fresh one: `/` after Enter is how a filter gets
            // narrowed, and a `/` that wiped the query would make that two
            // keystrokes to fix a typo.
            (false, KeyCode::Char('/')) => self.settings_typing = true,
            // Esc peels one layer at a time: off the filter, then off the tab.
            // Clearing both in one press is why a mistyped filter used to feel
            // as though it had eaten the key.
            (false, KeyCode::Esc) if !self.settings_filter.is_empty() => {
                self.settings_filter.clear();
                self.settings_after_filter();
            }
            (false, KeyCode::Up) => self.settings_step(-1),
            (false, KeyCode::Down) => self.settings_step(1),
            (false, KeyCode::PageUp) => self.settings_step(-(PAGE as i32)),
            (false, KeyCode::PageDown) => self.settings_step(PAGE as i32),
            // Both ways through a choice, so the one before is a press away
            // rather than a lap of the list.
            (false, KeyCode::Left) => self.settings_turn(-1),
            (false, KeyCode::Right) => self.settings_turn(1),
            (false, KeyCode::Home) => self.settings_to(0),
            (false, KeyCode::End) => self.settings_to(usize::MAX),
            (false, KeyCode::Enter | KeyCode::Char(' ')) => self.settings_activate(),
            (false, KeyCode::Backspace | KeyCode::Delete) => self.settings_reset(),
            (false, KeyCode::Char('e')) => self.edit_settings(),
            (false, KeyCode::Char('n')) => {
                if let Some(super::settings::Item::Schedule(i)) = self.settings_item() {
                    self.schedule_run_now(i);
                }
            }
            (false, KeyCode::Char('q')) => self.request_quit(),
            // `,` toggles, as it always has: pressed again it is the way back
            // to where you came from, which is the table more often than not.
            (false, KeyCode::Char(',')) | (false, KeyCode::Esc) => self.goto_settings(),
            (false, _) => {}
        }
    }

    /// Move the cursor `delta` rows within what the filter left standing.
    fn settings_step(&mut self, delta: i32) {
        let rows = self.settings_shown().len();
        if rows == 0 {
            return;
        }
        self.settings_cursor =
            (self.settings_cursor as i32 + delta).clamp(0, rows as i32 - 1) as usize;
    }

    /// Put the cursor on a row, or on the last one for [`usize::MAX`].
    fn settings_to(&mut self, at: usize) {
        let rows = self.settings_shown().len();
        if rows == 0 {
            return;
        }
        self.settings_cursor = at.min(rows - 1);
    }

    /// A click on a row: put the cursor on it and activate it, which is what
    /// moving there with the keys and pressing Enter does.
    ///
    /// The two half-done states are settled first, while the cursor is still
    /// on the row they belong to. A pending keybind wait is cancelled the way
    /// Esc cancels it — the next key would otherwise be bound to a row the
    /// cursor has left — and an open value field is committed the way Enter
    /// commits it, before the cursor moves, because the field's value belongs
    /// to the row the cursor was on. A filter left open stops being text the
    /// way Enter stops it: the click is on a row, and Enter on a row changes
    /// it.
    fn settings_click(&mut self, at: usize) {
        self.settings_capture = false;
        self.cf.confirm = None;
        self.cf.qr = None;
        if self.settings_input.is_some() {
            self.settings_commit_input();
        }
        self.settings_typing = false;
        self.settings_to(at);
        self.settings_activate();
        self.needs_redraw = true;
    }

    /// One more key into the filter, if it changed what is shown.
    fn settings_type(&mut self, key: KeyEvent) {
        if self.settings_filter.key(key, SETTING_FILTER_MAX).changed() {
            self.settings_after_filter();
        }
    }

    /// Put the cursor back inside the page after the filter changed under it.
    ///
    /// Clamped rather than reset, so typing a filter does not throw away where
    /// you were on a page that is mostly still there. The scroll does reset:
    /// every line of it is now a different line, and a remembered offset over
    /// new content is not a place anybody asked to be.
    pub(super) fn settings_after_filter(&mut self) {
        let shown = self.settings_shown().len();
        self.settings_cursor = match shown {
            0 => 0,
            n => self.settings_cursor.min(n - 1),
        };
        self.settings_scroll = 0;
        self.needs_redraw = true;
    }

    /// Go to the settings page, or come back from it if that is where we are.
    ///
    /// Toggling rather than going one way, because `,` has always been the way
    /// in and the way back, and a key that only opened it would leave someone
    /// who pressed it twice — as people do — stuck in it. Coming back lands on
    /// whatever tab was underneath, which is `tab`'s own job: it was never
    /// touched.
    ///
    /// Arriving clears the two half-finished states a row can be left in. Left
    /// alone they would swallow the next keypress on a different tab: a
    /// `settings_capture` still set would take any key as a new binding, and an
    /// open value field would type the next letter into a number nobody is
    /// looking at. The filter is kept, because it is a way of looking rather
    /// than something half-done.
    pub(super) fn goto_settings(&mut self) {
        if self.on_settings() {
            return self.go_to_tab(self.tab);
        }
        self.settings_capture = false;
        self.settings_drop_input();
        self.settings_typing = false;
        self.cf.qr = None;
        self.settings_open = true;
        // A page reached from a bar that has changed under it — a tab closed
        // from another cctop — should not open scrolled to a row that is gone.
        self.settings_cursor = 0;
        self.settings_scroll = 0;
        self.reload_settings();
        self.needs_redraw = true;
    }

    fn on_key_sortby(&mut self, key: KeyEvent) {
        let n = COLUMNS.len();
        match key.code {
            KeyCode::Esc | KeyCode::F(6) => self.mode = Mode::List,
            KeyCode::Up | KeyCode::Char('k') => {
                self.sortby_cursor = (self.sortby_cursor + n - 1) % n
            }
            KeyCode::Down | KeyCode::Char('j') => self.sortby_cursor = (self.sortby_cursor + 1) % n,
            KeyCode::Enter => {
                self.set_sort(COLUMNS[self.sortby_cursor].id);
                self.mode = Mode::List;
            }
            KeyCode::Char('q') => self.request_quit(),
            _ => {}
        }
    }

    fn on_key_age(&mut self, key: KeyEvent) {
        let n = AGE_OPTIONS.len();
        match key.code {
            KeyCode::Esc | KeyCode::F(7) => self.mode = Mode::List,
            KeyCode::Up | KeyCode::Char('k') => self.age_cursor = (self.age_cursor + n - 1) % n,
            KeyCode::Down | KeyCode::Char('j') => self.age_cursor = (self.age_cursor + 1) % n,
            KeyCode::Enter => {
                self.age_filter = AGE_OPTIONS[self.age_cursor];
                self.refilter();
                self.save_prefs();
                self.mode = Mode::List;
            }
            _ => {}
        }
    }

    /// Ask `mode`'s yes-or-no question about the selected session, and hold it
    /// to that session: the table keeps moving behind the dialog, and `y` must
    /// not land on whatever row the cursor is on by then.
    pub(super) fn confirm_on_selected(&mut self, mode: Mode) {
        self.confirming = self.selected_session().map(|s| s.key());
        self.mode = mode;
    }

    /// The session the open confirmation is about, while it is still listed.
    pub fn confirming_session(&self) -> Option<&cctop_core::session::Session> {
        let key = self.confirming.as_deref()?;
        self.sessions
            .iter()
            .find(|s| super::select::keyed_as(key, s))
    }

    fn on_key_delete(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('y')
            && let Some(s) = self.confirming_session().cloned()
        {
            if self.tx.send(Request::Delete(Box::new(s.clone()))).is_ok() {
                self.deleting.insert(s.key());
                self.set_status(format!("Deleting session {}…", s.session_id));
            } else {
                self.set_status("Could not start session deletion");
            }
        }
        self.mode = Mode::List;
    }

    fn on_key_kill(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('y')
            && let Some(session) = self.confirming_session()
            && let Some(pid) = session.root_pid()
        {
            let _ = self.tx.send(Request::Terminate {
                session_key: session.key(),
                pid,
            });
            self.set_status(format!("Stopping session {}…", session.session_id));
        }
        self.mode = Mode::List;
    }

    /// Quit, or ask first when it would take the hosted agent down.
    ///
    /// `q` is muscle memory in an htop-like list, and here it would end a live
    /// coding session: the agent runs on a pty this process owns, so there is
    /// nothing left of it once cctop is gone.
    /// A function key pressed inside a pane.
    ///
    /// None of them is passed on. Agents do not read them — nothing in
    /// `claude`, `codex`, or a shell binds one — and cctop's own map is written
    /// in them, which is why they were the keys it kept.
    ///
    /// Most act on the dashboard: a search box or a sort order over a pane
    /// would be a modal for a table that is not on screen at all. So the
    /// dashboard comes forward first and the key then does exactly what it does
    /// there. The ones that need no dashboard stay where they are pressed —
    /// help among them, since the sheet is about the keys, not about the table,
    /// and reading it should not cost you the agent you were looking at.
    fn on_key_function(&mut self, key: KeyEvent) {
        match key.code {
            // Back to the dashboard, which is the one function key that only
            // means anything inside a pane.
            KeyCode::F(12) => self.show_tab(0),
            // Quitting is the pane's own key, and refreshing acts on the walk
            // rather than on anything drawn — pulling the dashboard forward for
            // it would take you off the agent you are watching in order to
            // reload a table you were not looking at.
            KeyCode::F(10) | KeyCode::F(5) => self.on_key_list(key),
            // The clipboard's image, as a path the agent can open. Stays in
            // the pane: the image is for the agent being typed at, and pulling
            // the dashboard forward would take the composer off screen at the
            // moment something is being put into it.
            KeyCode::F(9) => self.paste_image_into_pane(),
            // The Overview's six rows, given to the agent or taken back.
            KeyCode::F(4) => {
                let shown = !render::tab_overview();
                render::set_tab_overview(shown);
                self.save_prefs();
                self.set_status(if shown {
                    "Overview shown"
                } else {
                    "Overview hidden · F4"
                });
            }
            // The help sheet, over the pane. Every frame repaints it on top of
            // the agent, and Esc gives the keyboard back to the same pane.
            KeyCode::F(1) => self.mode = Mode::Help,
            // The keys the dashboard binds, on the dashboard.
            KeyCode::F(3) | KeyCode::F(6) | KeyCode::F(7) | KeyCode::F(8) => {
                self.show_tab(0);
                self.on_key_list(key);
            }
            // Everything else: swallowed. An unbound function key does nothing
            // here rather than arriving at the agent as an escape sequence it
            // will print or misread.
            _ => {}
        }
    }

    fn request_quit(&mut self) {
        if self.quit_held_by_move() {
            return;
        }
        match self.hosted.is_some() {
            true => self.mode = Mode::QuitConfirm,
            false => self.should_quit = true,
        }
    }

    fn on_key_quit(&mut self, key: KeyEvent) {
        self.mode = Mode::List;
        match key.code {
            KeyCode::Char('y') => self.should_quit = true,
            KeyCode::Char('A') => self.attach_hosted(),
            _ => {}
        }
    }

    fn on_key_batch(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('y') && self.mode == Mode::BatchConfirm {
            self.batch_execute();
        }
        self.mode = Mode::List;
    }

    fn on_key_cost(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Enter => {
                if let Ok(v) = self.cost_input.parse::<f64>() {
                    self.cost_floor = v.max(0.0);
                    self.refilter();
                    self.save_prefs();
                    self.set_status(if v > 0.0 {
                        format!("Cost floor: ${v:.2}")
                    } else {
                        "Cost floor cleared".into()
                    });
                }
                self.mode = Mode::List;
            }
            // A number, so a letter is not typed — but a letter with Ctrl
            // held is still the editor's, which is why the modifiers are
            // looked at before the character is.
            KeyCode::Char(c)
                if key.modifiers.difference(KeyModifiers::SHIFT).is_empty() && !cost_char(c) => {}
            _ => {
                self.cost_input.key(key, COST_MAX);
            }
        }
    }

    fn on_key_send(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Enter => {
                let text = self.send_input.to_string();
                if text.is_empty() {
                    // Nothing typed is nothing sent, to one row or to many.
                } else if self.send_to_marked {
                    self.send_marked(text);
                } else if let Some(s) = self.selected_session()
                    && let Some(pid) = s.root_pid()
                {
                    let _ = self.tx.send(Request::SendKeys {
                        pid,
                        owner: s.owner.clone(),
                        text,
                        tag: None,
                    });
                    self.set_status("Sending…");
                }
                self.mode = Mode::List;
            }
            // At the cursor, like a paste, and whole or not at all: half a
            // path is a file the agent cannot open.
            KeyCode::F(9) => {
                if let Some(path) = self.image_paste()
                    && path.chars().count() < self.send_input.room(SEND_MAX)
                {
                    self.send_input.insert_str(&format!("{path} "), SEND_MAX);
                }
            }
            _ => {
                self.send_input.key(key, SEND_MAX);
            }
        }
    }

    fn on_key_worktree(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Enter => self.worktree_create(),
            _ => {
                self.worktree_input.key(key, BRANCH_MAX);
            }
        }
    }

    /// The tab-rename field, which is also the tab-colour field.
    ///
    /// The arrows were the colour row's before the name had a cursor, and they
    /// still are: the name moves with Ctrl+B and Ctrl+F, Home and End, Ctrl+A
    /// and Ctrl+E, and by word with Ctrl+← and Ctrl+→, while a plain arrow
    /// paints. Enter applies
    /// whichever half changed; an empty name is still not a name, so pressing
    /// it with nothing typed only ever moved the colour, never blanks the tab.
    fn on_key_rename(&mut self, key: KeyEvent) {
        let plain = key.modifiers.is_empty();
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Left if plain => self.step_rename_color(-1),
            KeyCode::Right if plain => self.step_rename_color(1),
            KeyCode::Enter => {
                let name = self.rename_input.trim().to_string();
                let color = self.rename_color;
                self.mode = Mode::List;
                // The bar may have moved while the field was open — see
                // [`App::rename_was`]. A tab that is no longer the one the
                // right-click landed on keeps its name and its colour alike,
                // and the answer says so when anything was being asked of it.
                let Some(tab) = self
                    .tabs
                    .get_mut(self.rename_tab.saturating_sub(1))
                    .filter(|tab| tab.title() == self.rename_was)
                else {
                    if !name.is_empty() || color.is_some() {
                        self.set_status("That tab is gone; nothing was changed");
                    }
                    return;
                };
                let repainted = tab.color != color;
                if repainted {
                    tab.recolor(color);
                }
                if !name.is_empty() {
                    tab.rename(name.clone());
                }
                // Say what changed in the terms it was changed in: a name, a
                // colour, or both. Nothing at all is a cancel, not a clear.
                match (name.is_empty(), repainted, color) {
                    (true, false, _) => {}
                    (true, true, Some(hue)) => {
                        self.set_status(format!("Tab coloured {}", hue.name()))
                    }
                    (true, true, None) => self.set_status("Tab colour cleared".to_string()),
                    (false, false, _) => self.set_status(format!("Tab renamed to {name}")),
                    (false, true, Some(hue)) => {
                        self.set_status(format!("Tab renamed to {name}, coloured {}", hue.name()))
                    }
                    (false, true, None) => {
                        self.set_status(format!("Tab renamed to {name}, colour cleared"))
                    }
                }
            }
            _ => {
                self.rename_input.key(key, TAB_NAME_MAX);
            }
        }
    }

    /// Move the colour pick in the rename modal one stop along.
    ///
    /// The stops are "no colour" and then [`theme::Hue::ALL`] in the order it
    /// lists them, wrapping at both ends: a row of swatches has no end worth
    /// stopping at, and holding Right down is how you look at them all.
    fn step_rename_color(&mut self, delta: isize) {
        let stops = theme::Hue::ALL.len() + 1;
        let at = self
            .rename_color
            .and_then(|hue| theme::Hue::ALL.iter().position(|h| *h == hue))
            .map(|i| i + 1)
            .unwrap_or(0);
        let next = (at as isize + delta).rem_euclid(stops as isize) as usize;
        self.rename_color = (next > 0).then(|| theme::Hue::ALL[next - 1]);
    }

    /// The add-account popup: the name, then which kind of account, then the
    /// terminal that makes it, then what came of it.
    fn on_key_add_account(&mut self, key: KeyEvent) {
        let flow = &mut self.add_account;
        if flow.outcome.is_some() {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                *flow = super::AddAccount::default();
                self.mode = Mode::List;
            }
            return;
        }
        if let Some(pane) = flow.pane.as_mut() {
            match key.code {
                // Esc is cctop's here, not `setup-token`'s: it is the only way
                // out of a popup whose every other key goes to the terminal.
                KeyCode::Esc => {
                    *flow = super::AddAccount::default();
                    self.mode = Mode::List;
                }
                KeyCode::Char('o') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(link) = flow.link.clone() {
                        render::copy_to_clipboard(&link);
                        // Over ssh a browser opened here is on the wrong
                        // machine, so the clipboard is the whole answer.
                        let opened = !render::over_ssh() && crate::share::open_in_browser(&link);
                        self.set_status(match opened {
                            true => "Copied the sign-in link, and asked the browser to open it",
                            false => "Copied the sign-in link — paste it into your browser",
                        });
                    }
                }
                _ => {
                    pane.view.send_key(key);
                }
            }
            return;
        }
        // The name is in, and the popup is asking which kind of account.
        if flow.named {
            match key.code {
                KeyCode::Char('f') => self.start_add_account(super::AccountKind::Login),
                KeyCode::Char('t') => self.start_add_account(super::AccountKind::Token),
                // Back to the name rather than out: a typo in it is the likely
                // reason for stopping here.
                KeyCode::Backspace => flow.named = false,
                KeyCode::Esc => {
                    *flow = super::AddAccount::default();
                    self.mode = Mode::List;
                }
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Enter => self.accept_account_name(),
            _ => {
                flow.name.key(key, TAB_NAME_MAX);
            }
        }
    }

    /// Ask for a new name for a tab, addressed the way the bar numbers them:
    /// tab 0 is the dashboard, which is not a tab anything renames.
    fn rename_prompt(&mut self, tab: usize) {
        let Some(target) = self.tabs.get(tab.saturating_sub(1)) else {
            return;
        };
        self.rename_tab = tab;
        self.rename_was = target.title();
        // The pick starts where the tab already is: Enter that only meant to
        // fix a typo must not strip a colour it never touched.
        self.rename_color = target.color;
        self.rename_input.clear();
        self.rename_opened_by_click = None;
        self.mode = Mode::RenameTab;
        self.needs_redraw = true;
    }

    /// The tab switcher: letters narrow the list, arrows move in it, Enter
    /// goes to the pick. Letters type into the filter rather than stepping
    /// the cursor — unlike every other list here, the thing being spelled
    /// is the thing being searched, so `j` and `k` belong to the name.
    fn on_key_switch(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::List,
            KeyCode::Up => self.step_switch(-1),
            KeyCode::Down => self.step_switch(1),
            // The state filter, the one thing here that is not spelled. Back
            // to the top for the same reason as a change to the name.
            KeyCode::Tab | KeyCode::BackTab => {
                self.switch_state = self.switch_state.step(key.code == KeyCode::BackTab);
                self.switch_cursor = 0;
            }
            KeyCode::Enter => {
                self.mode = Mode::List;
                if let Some(&tab) = self.switch_matches().get(self.switch_cursor) {
                    self.go_to_tab(tab);
                }
            }
            // Back to the top on any change: the list just narrowed or
            // widened, and a cursor kept at its old depth is pointing at a
            // name nobody picked.
            _ => {
                if self.switch_filter.key(key, SWITCH_FILTER_MAX).changed() {
                    self.switch_cursor = 0;
                }
            }
        }
    }

    /// Move the switcher's cursor within the narrowed list, wrapping.
    fn step_switch(&mut self, delta: isize) {
        let n = self.switch_matches().len();
        if n == 0 {
            self.switch_cursor = 0;
            return;
        }
        self.switch_cursor = (self.switch_cursor as isize + delta).rem_euclid(n as isize) as usize;
    }

    /// Open the switcher on the tab being watched: Down walks the bar from
    /// where you are, and Enter on an unchanged pick is `go_to_tab` seeing
    /// the tab it is already on.
    fn switch_prompt(&mut self) {
        self.switch_filter.clear();
        // Every tab, every time it opens: a state filter left over from last
        // time would be tabs missing from a list that looks like the bar.
        self.switch_state = Default::default();
        self.switch_cursor = self
            .switch_matches()
            .iter()
            .position(|&i| i == self.tab)
            .unwrap_or(0);
        self.mode = Mode::SwitchTab;
        self.needs_redraw = true;
    }

    /// Open the row menu on the first entry that can actually run.
    pub(super) fn open_row_menu(&mut self) {
        let items = super::menu::items(self);
        if items.is_empty() {
            return;
        }
        self.menu_cursor = super::menu::first_enabled(&items);
        self.mode = Mode::RowMenu;
        self.needs_redraw = true;
    }

    /// Keys inside the row menu.
    ///
    /// The shortcut letters stay live in here too, so `Enter d` and a plain `d`
    /// are the same two keystrokes and neither has to be unlearned — the menu
    /// shows the letters precisely so they get used.
    fn on_key_menu(&mut self, key: KeyEvent) {
        let items = super::menu::items(self);
        if items.is_empty() {
            self.mode = Mode::List;
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::List,
            KeyCode::Up | KeyCode::Char('k') => {
                self.menu_cursor = super::menu::step(&items, self.menu_cursor, -1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.menu_cursor = super::menu::step(&items, self.menu_cursor, 1);
            }
            KeyCode::Enter => {
                if let Some(item) = items.get(self.menu_cursor)
                    && item.enabled()
                {
                    let action = item.action;
                    self.mode = Mode::List;
                    self.run_menu_action(action);
                }
            }
            // A blocked entry's letter says why rather than doing nothing,
            // which is the same answer the table gives for the same key.
            KeyCode::Char(c) => {
                let hit = items
                    .iter()
                    .find(|i| i.key.len() == 1 && i.key.starts_with(c));
                if let Some(item) = hit {
                    let action = item.action;
                    let blocked = item.blocked.clone();
                    self.mode = Mode::List;
                    match blocked {
                        Some(why) => self.set_status(why),
                        None => self.run_menu_action(action),
                    }
                }
            }
            _ => {}
        }
        self.needs_redraw = true;
    }

    /// Run one menu entry, through the same method its key calls.
    fn run_menu_action(&mut self, action: super::menu::Action) {
        use super::menu::Action;
        match action {
            Action::Resume => self.resume_selected(),
            Action::Restart => self.restart_selected(),
            Action::Attach => self.attach_selected(),
            Action::Send => self.send_prompt(),
            Action::Yolo => self.toggle_yolo(),
            Action::Handoff => self.handoff_selected(),
            Action::PullRequest => self.pull_request_selected(),
            Action::Move => self.move_selected(),
            Action::Read => self.open_conversation(),
            Action::Expand => self.toggle_expanded(),
            Action::Mark => self.toggle_mark(),
            Action::Terminate => self.confirm_terminate(),
            Action::Delete => self.delete_selected(),
            Action::UpdateRemote => self.confirm_remote_update(),
        }
    }

    /// Start deleting the selected session's transcript, or say why not.
    ///
    /// Split out from the `d` arm so the row menu runs the identical path. Two
    /// routes to one action must not have two ideas of when it is allowed.
    pub(super) fn delete_selected(&mut self) {
        if self.on_subagent() {
            self.set_status("A subagent cannot be deleted on its own");
            return;
        }
        if let Some(why) = self.selected_session().and_then(App::remote_refusal) {
            self.set_status(why);
            return;
        }
        match self.selected_session() {
            Some(s) if self.deleting.contains(&s.key()) => {
                self.set_status("Session deletion is already in progress")
            }
            Some(s) if s.is_running() => self.mode = Mode::DeleteBlocked,
            Some(_) => self.confirm_on_selected(Mode::DeleteConfirm),
            None => {}
        }
    }

    /// Open the send box on the selected session, or say why not.
    ///
    /// Prefilled with the answer a stalled session usually wants, so s-Enter is
    /// the whole interaction.
    pub(super) fn send_prompt(&mut self) {
        if self.on_subagent() {
            self.set_status("A subagent cannot be typed into on its own");
            return;
        }
        // The same question the fan-out asks of each marked row, so the two
        // keys cannot disagree about which sessions can be typed into.
        let Some(s) = self.selected_session() else {
            return;
        };
        match cctop_core::inject::untypeable(s) {
            None => {
                self.send_input = "continue".into();
                self.send_to_marked = false;
                self.mode = Mode::SendKeys;
            }
            Some(cctop_core::inject::Untypeable::Remote(_)) => {
                if let Some(why) = App::remote_refusal(s) {
                    self.set_status(why);
                }
            }
            Some(cctop_core::inject::Untypeable::Owner(owner)) => {
                self.set_status(cctop_core::inject::not_theirs(&owner));
            }
            Some(_) => self.set_status("Selected session has no local process to type into"),
        }
    }

    fn on_key_list(&mut self, key: KeyEvent) {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        // Shift+Up/Down scrolls inside the active bottom panel, since the plain
        // arrows are taken by list navigation and panel switching. Home and End
        // join it under the same modifier for the same reason — unshifted they
        // jump the session list — and the ends are asked for as a distance no
        // panel can be longer than, since only the renderer knows the real one.
        if shift {
            match key.code {
                KeyCode::Up => return self.scroll_active_panel(-1),
                KeyCode::Down => return self.scroll_active_panel(1),
                KeyCode::Home => return self.scroll_active_panel(i32::MIN),
                KeyCode::End => return self.scroll_active_panel(i32::MAX),
                _ => {}
            }
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::F(10) => self.request_quit(),
            KeyCode::Char('+') => self.open_add_account(),
            // Terminate is deliberately behind a modifier: `k` is vim's "up",
            // and every modal in this file already binds it that way, so a
            // plain `k` aimed at the cursor must never reach a live agent.
            // Plain `K` is taken by the batch kill, hence Ctrl.
            KeyCode::Char('k') if ctrl => self.confirm_terminate(),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::PageUp => self.move_selection(-PAGE),
            KeyCode::PageDown => self.move_selection(PAGE),
            // `b` was a second name for PageUp; answering a bell is worth more
            // than a third way to scroll up, and PageUp and Ctrl+U both remain.
            KeyCode::Char('b') => self.jump_to_bell(),
            // Home and End sit beside PgUp and PgDn on the keyboard and mean
            // the same thing one step further, so they land here rather than
            // only under Shift — which is where they were, next to a comment
            // claiming the unshifted pair already did this.
            KeyCode::Home | KeyCode::Char('g') => {
                self.selected = 0;
                self.ensure_available_tab();
                self.needs_redraw = true;
            }
            KeyCode::End | KeyCode::Char('G') => {
                self.selected = self.visible.len().saturating_sub(1);
                self.ensure_available_tab();
                self.needs_redraw = true;
            }
            KeyCode::Char('u') if ctrl => {
                self.move_selection(-(self.half_page() as isize));
            }
            KeyCode::Char('d') if ctrl => {
                self.move_selection(self.half_page() as isize);
            }
            KeyCode::Char('f') => {
                self.follow = !self.follow;
                self.set_status(if self.follow {
                    "Follow mode on"
                } else {
                    "Follow mode off"
                });
            }
            // On a tree heading the keys that open or pick a row fold it
            // instead: a heading has no menu and cannot be marked, so none of
            // them has anything else to do there. ←/→ stay on the bottom
            // panels — a key that switched meaning as the cursor crossed a
            // heading would move the panels on one row and fold on the next.
            KeyCode::Enter | KeyCode::Char(' ' | 'e') if self.on_group() => self.toggle_group(),
            // htop's tree key is `t`, which is the new tab here, and `F5`,
            // which refreshes; capital `T` is the nearest free spelling.
            KeyCode::Char('T') => self.toggle_tree(),
            KeyCode::Char('F') => self.worktree_prompt(),
            // `p` for pull request: the step after `F`, once the work in the
            // worktree is committed.
            KeyCode::Char('p') => self.pull_request_selected(),
            // `X` for exit to another machine: `m` is the machine filter and
            // every nearer letter is taken.
            KeyCode::Char('X') => self.move_selected(),
            KeyCode::Char(' ') => self.toggle_mark(),
            KeyCode::Char('e') => self.toggle_expanded(),
            KeyCode::Char('E') => self.toggle_expanded_all(),
            KeyCode::Char('U') => self.unmark_all(),
            KeyCode::Char('V') => self.switch_to_installed(),
            KeyCode::Char('D') => self.batch(BatchKind::Delete),
            // `P` for prompt: `s` is the one-row send, `S` was taken by the
            // sort panel long before, and the marked-row keys are capitals.
            KeyCode::Char('P') => self.send_marked_prompt(),
            // In the idle view `K` stops what the view found, skipping what is
            // in use, rather than refusing the batch over one row: the view is
            // the selection, and that is the question it was opened to answer.
            KeyCode::Char('K') if self.idle_only => self.batch(BatchKind::Reclaim),
            KeyCode::Char('K') => self.batch(BatchKind::Kill),
            // `I` for idle. Capital, like the other keys that can end in
            // stopping agents.
            KeyCode::Char('I') => self.toggle_idle_view(),
            KeyCode::Char('n') => self.cycle_matches(1),
            KeyCode::Char('N') => self.cycle_matches(-1),
            // `w` for the bell, not `n`: n/N is next/previous match everywhere
            // a search exists, and there were free letters to spend instead.
            KeyCode::Char('w') => self.toggle_notifications(),
            // `W` next to it, since both are about an agent reaching you rather
            // than you reaching it.
            KeyCode::Char('W') => self.share_selected(),
            // The two reports, on the letters they are named for. Both are
            // read-only and both open over the table rather than replacing it,
            // because the question they answer is about the rows underneath.
            KeyCode::Char('o') => self.open_insight("optimize"),
            KeyCode::Char('c') => self.open_insight("compare"),
            // `Y` for year. Over the table like the two reports, and as
            // read-only.
            KeyCode::Char('Y') => self.open_wrapped(chrono::Datelike::year(&chrono::Local::now())),
            // `B` for browser, beside the two keys that are also about reaching
            // this machine from somewhere else. `W` puts one agent's terminal
            // in a browser; this puts the whole table in one.
            KeyCode::Char('B') => {
                self.mode = Mode::Serve;
                self.serve_qr = false;
                // The panel offers to connect an account only while none is,
                // and one may have been connected from a terminal since.
                self.refresh_connected();
            }
            KeyCode::Char('#') => {
                self.cost_input = if self.cost_floor > 0.0 {
                    format!("{:.2}", self.cost_floor).into()
                } else {
                    Default::default()
                };
                self.mode = Mode::CostFilter;
            }
            KeyCode::Tab => self.cycle_tab(1),
            KeyCode::BackTab => self.cycle_tab(-1),
            // Bounded by the tab list rather than a literal range, so a panel
            // added to `panels::TABS` gets its number key for free. `0` is the
            // tenth, where it sits on the keyboard.
            KeyCode::Char(c @ '0'..='9') => {
                let tab = (c as usize - '0' as usize + 9) % 10;
                if tab < super::panels::TABS.len() && self.tab_available(tab) {
                    self.bottom_tab = tab;
                    self.save_prefs();
                }
            }
            KeyCode::Char('`') => {
                self.live_only = !self.live_only;
                self.refilter();
                self.save_prefs();
            }
            KeyCode::Char('m') => self.step_machine(true),
            KeyCode::Char('M') => self.step_machine(false),

            // `h` rather than `H`, which already sorts by harness.
            KeyCode::Char('h') | KeyCode::F(8) => self.open_hooks(),
            // `!` for "what is wrong": the one free punctuation key with the
            // right connotation. No function key: F9, the next free one when
            // this was first written, is the image paste now.
            KeyCode::Char('!') => self.open_provider_status(),
            // `J` for the journal of what the scheduled agents did: one of
            // the few capitals left once `H` went to recall and `W` to share.
            // The footer names it when there are runs to see.
            KeyCode::Char('J') => self.open_away(),
            // `C` for the checkouts, and for clearing them up.
            KeyCode::Char('C') => self.open_worktrees(),
            KeyCode::Char('/') | KeyCode::F(3) => self.mode = Mode::Search,
            KeyCode::Char('?') | KeyCode::F(1) => self.mode = Mode::Help,
            KeyCode::Char(',') => self.goto_settings(),
            // One way in, rather than the six single-letter sort keys this
            // replaced. `P`/`M`/`T` were htop's, and `H`/`X`/`S` were three
            // more that only cctop has columns for: six keys spent on an
            // ordering you set once, none of them guessable without the help.
            // The panel names every column, says which is current, and `S` is
            // the letter anyone tries first.
            KeyCode::Char('S') | KeyCode::Char('>') | KeyCode::Char('<') | KeyCode::F(6) => {
                self.sortby_cursor = COLUMNS
                    .iter()
                    .position(|c| c.id == self.sort_col)
                    .unwrap_or(0);
                self.mode = Mode::SortBy;
            }
            KeyCode::F(7) => {
                self.age_cursor = AGE_OPTIONS
                    .iter()
                    .position(|o| *o == self.age_filter)
                    .unwrap_or(AGE_OPTIONS.len() - 1);
                self.mode = Mode::AgeFilter;
            }
            // Ctrl, because it stops agents — the same reasoning as Ctrl+K —
            // and `r`, because Alt+Shift+R is the one-tab version and `R`
            // already resumes. Above the refresh arm, which would take it.
            KeyCode::Char('r') if ctrl => self.restart_all(),
            KeyCode::Char('r') | KeyCode::F(5) => {
                let _ = self.tx.send(Request::Refresh);
                self.set_status("Refreshing…");
            }
            // Everything below reaches into *this* machine — a signal to a
            // process, a transcript on disk, a pty. A row read over ssh has
            // none of those here, and the same path on this filesystem is a
            // different file. Refused with the host named, rather than left to
            // fail further in with a message about a missing process.
            //
            // `a` and `R` are not here: on a remote row they open it on its
            // own machine, which is where acting on it belongs.
            KeyCode::Char('d' | 's' | 'O') if self.selected_is_remote() => {
                let why = self.selected_session().and_then(App::remote_refusal);
                if let Some(why) = why {
                    self.set_status(why);
                }
            }
            // Enter is the one key in this map that does not do a thing so
            // much as show what the others do. It was free, it is what "open
            // this row" means everywhere else, and unlike a bare modifier every
            // terminal actually delivers it.
            // The Changes panel's checkpoints: `u` for undo, and while its
            // list or confirmation is up, Enter, `y` and Esc are theirs.
            KeyCode::Char('u') if self.bottom_tab == super::changes::TAB => {
                self.toggle_checkpoints()
            }
            KeyCode::Enter if self.changes_view() == Some(super::changes::View::Checkpoints) => {
                self.toggle_change()
            }
            KeyCode::Char('y') if self.changes_view() == Some(super::changes::View::Confirm) => {
                self.confirm_rewind()
            }
            KeyCode::Esc
                if self
                    .changes_view()
                    .is_some_and(|v| v != super::changes::View::Files) =>
            {
                self.back_out_of_checkpoints()
            }
            KeyCode::Enter if self.selected_session().is_some() => self.open_row_menu(),
            KeyCode::Char('d') => self.delete_selected(),
            KeyCode::Char('s') => self.send_prompt(),
            KeyCode::F(9) => self.paste_image_from_the_list(),
            KeyCode::Char('a') if self.on_subagent() => {
                self.set_status("A subagent has no terminal of its own to attach to")
            }
            KeyCode::Char('a') => self.attach_selected(),
            KeyCode::Char('A') => self.attach_hosted(),
            // `R`, because `r` refreshes. Capital also matches how the other
            // keys that start something irreversible are spelled.
            KeyCode::Char('R') => self.resume_selected(),
            // `O` for hand-off, capitalised alongside `R`: both take a session
            // somewhere else and both start an agent, so neither belongs on a
            // lowercase key. `H` was already sort-by-harness.
            KeyCode::Char('O') if self.on_subagent() => {
                self.set_status("Hand off the session, not one of its subagents")
            }
            KeyCode::Char('O') => self.handoff_selected(),
            // `i` for "inspect": the conversation the report page shows, over
            // the table. Deliberately not in the remote-refusal list — this is
            // the one reader that works on a remote row, over the ssh channel
            // the row arrived by.
            KeyCode::Char('i') => self.open_conversation(),
            // `H` for history: what was said in every session at once, where
            // `i` reads one. Capital because every nearer letter is taken,
            // and free since sorting moved behind `S`.
            KeyCode::Char('H') => self.open_recall(),
            // Alt+n does this too and works from inside a pane; here on the
            // dashboard, where nothing is competing for the keyboard, a plain
            // letter is what anyone will try first.
            KeyCode::Char('t') => self.launch_prompt(LaunchInto::Tab),
            KeyCode::Char('y') => self.copy_selection(),
            KeyCode::Char('L') => {
                self.tool_live_only = !self.tool_live_only;
                self.save_prefs();
            }
            // On the Changes panel the same three keys do there what they do
            // for Tool Activity: `[` `]` move through its list, and `v` shows
            // a diff — the one file's, rather than every edit's.
            KeyCode::Char('v') if self.bottom_tab == super::changes::TAB => self.toggle_change(),
            KeyCode::Char('[') if self.bottom_tab == super::changes::TAB => self.step_change(-1),
            KeyCode::Char(']') if self.bottom_tab == super::changes::TAB => self.step_change(1),
            KeyCode::Char('v') => {
                self.tool_show_diff = !self.tool_show_diff;
                self.save_prefs();
            }
            // Move through the Tool Activity filter sidebar.
            KeyCode::Char('[') => self.cycle_tool_filter(-1),
            KeyCode::Char(']') => self.cycle_tool_filter(1),

            // Arrows move between bottom panels; Shift+arrows scroll within one.
            KeyCode::Left => self.cycle_tab(-1),
            KeyCode::Right => self.cycle_tab(1),
            KeyCode::Esc => self.clear_one_filter(),
            _ => {}
        }
    }

    /// The workspace bar's mouse: picking a tab, the new-tab button, and
    /// dragging a tab to a different place in the bar. Returns whether the
    /// event belonged to the bar, in which case nothing downstream sees it.
    ///
    /// Consuming the whole drag, not just the part over the bar, is what keeps a
    /// rearrangement out of the agents: a press on a tab followed by a pointer
    /// that wanders down into a pane would otherwise arrive there as a click and
    /// a release the agent never saw the press for.
    fn on_mouse_workspace(&mut self, ev: event::MouseEvent, layout: &render::Layout) -> bool {
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(tab) = layout.workspace_at(ev.column, ev.row) {
                    self.show_tab(tab);
                    // Only a real tab is picked up. The dashboard does not move,
                    // and neither does the settings tab — it is the fixed end
                    // of the bar, so dragging it would mean dragging the gap.
                    self.drag_tab = (1..=self.tabs.len()).contains(&tab).then_some(tab);
                    return true;
                }
                if layout.workspace_new_at(ev.column, ev.row) {
                    self.launch_prompt(LaunchInto::Tab);
                    return true;
                }
                false
            }
            // Reordering as the pointer moves rather than on the release: the
            // bar is the only feedback there is for where the tab will land, and
            // one that only redraws at the end is a drag you have to guess at.
            MouseEventKind::Drag(MouseButton::Left) => {
                let Some(from) = self.drag_tab else {
                    return false;
                };
                if let Some(to) = layout
                    .workspace_at(ev.column, ev.row)
                    .filter(|to| (1..=self.tabs.len()).contains(to))
                {
                    self.move_tab(from, to);
                    self.drag_tab = Some(to);
                    self.needs_redraw = true;
                }
                true
            }
            // The end of a drag, and the moment its arrangement is worth
            // writing down: `move_tab` has been called on every pointer
            // movement between the press and here.
            MouseEventKind::Up(MouseButton::Left) => match self.drag_tab.take() {
                Some(_) => {
                    self.save_tab_order();
                    true
                }
                None => false,
            },
            // Right-click renames. The bar is the only place cctop answers the
            // right button at all — inside a pane it is deliberately dropped
            // (see [`App::on_mouse`]) — so there is nothing here to compete
            // with, and a tab called `3:claude-4` is precisely the thing you
            // want to rename by pointing at it.
            MouseEventKind::Down(MouseButton::Right) => {
                match layout
                    .workspace_at(ev.column, ev.row)
                    .filter(|tab| (1..=self.tabs.len()).contains(tab))
                {
                    Some(tab) => {
                        self.rename_prompt(tab);
                        self.rename_opened_by_click = Some(Instant::now());
                        true
                    }
                    None => false,
                }
            }
            _ => false,
        }
    }

    /// A click on the footer's corner: open the page, or open a tunnel.
    ///
    /// The link opens the browser, as `o` does in the serve panel. The button
    /// takes two clicks, and `armed` says which this is — the first only lights
    /// the corner amber and changes what it says, because publishing every
    /// session on this machine to the internet is not something a slipped
    /// pointer should be able to do. The second is the one that registers with
    /// Cloudflare's edge, which is a second of network cctop spends in front of
    /// the person who asked for it.
    pub(super) fn on_share_corner(&mut self, armed: bool, local: bool) {
        // Already dialling. The corner is spinning and says so; a click at it
        // is impatience, not a second instruction.
        if self.share_opening.is_some() {
            return;
        }
        if let Some(link) = self.serving.as_ref().and_then(|s| s.public.clone()) {
            match crate::share::open_in_browser(&link) {
                true => self.set_status("Opening the shared page in your browser"),
                false => self.set_status("No browser to open it with — B then y copies the link"),
            }
            return;
        }
        if !armed {
            self.share_arm = true;
            self.set_status(
                "Click ⧉ local to keep the table on this machine, ⧉ worldwide to publish it",
            );
            return;
        }
        // Armed: the click was on one of the two halves. Serving one already
        // has no local half left on the corner — the only answer then is the
        // tunnel that makes it reachable.
        self.start_serving(!local);
    }

    /// A click on a key written on screen — a footer hint, or the `[y]` in a
    /// confirmation — answered by pressing that key.
    ///
    /// Going through `on_key` rather than calling the action is what keeps the
    /// two in step: the hint says `R Resume`, and clicking it does whatever `R`
    /// does in the state the app is actually in, including opening the
    /// confirmation that `R` opens.
    ///
    /// `q` is the exception, and takes two clicks. It is the one key on the
    /// footer whose action cannot be undone — there is no confirmation behind
    /// it unless cctop is hosting an agent — so a slipped pointer must not end
    /// the session, in the same way one must not put a tunnel on the internet.
    fn on_hint_click(&mut self, key: KeyEvent, quit_armed: bool) {
        if key.code == KeyCode::Char('q') && key.modifiers.is_empty() && !quit_armed {
            self.quit_arm = true;
            // Said in the footer's badges rather than with `set_status`, which
            // draws over the hints — including the `q Quit` the second click has
            // to land on. Arming that hid its own button was a button that could
            // only ever be clicked once.
            self.needs_redraw = true;
            return;
        }
        self.on_key(key);
    }

    pub(super) fn on_mouse(&mut self, ev: event::MouseEvent, layout: &render::Layout) {
        // Anything the mouse actually does changes the screen, and unlike
        // `on_key` there is nothing downstream to rely on for the frame:
        // `launch_prompt` opening the launcher and `set_sort` reordering the
        // table both leave the previous picture up until some unrelated event
        // repaints it, which reads as a dead click. Movement is left out —
        // capture reports it continuously and it changes nothing.
        if matches!(
            ev.kind,
            MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        ) {
            self.needs_redraw = true;
        }

        // A note being written holds the mouse, as a modal does: a click that
        // moved the focus would move the sidebar to another session under the
        // half-written note. Esc or Enter puts it down first.
        //
        // Except a click on another note, or on the header, in that same
        // sidebar: that picks the note to write, as ↑ and ↓ do.
        if self.mode == Mode::Note {
            if let MouseEventKind::Down(MouseButton::Left) = ev.kind
                && let Some((_, super::sidebar::Target::Note(at))) = layout
                    .sidebar_tree
                    .targets
                    .iter()
                    .find(|(row, _)| *row == ev.row)
                && layout
                    .sidebar
                    .is_some_and(|r| r.contains(ratatui::layout::Position::new(ev.column, ev.row)))
            {
                self.edit_note_at(*at);
            }
            return;
        }

        // The help sheet covers most of the screen and records no rectangle,
        // so it answers the mouse itself: the wheel reads it and a click puts
        // it away. Over a pane this is what keeps a click from reaching the
        // agent the sheet is drawn on top of.
        // The reader covers the whole screen, so the wheel is its wherever
        // the pointer is.
        if self.mode == Mode::Conversation {
            match ev.kind {
                MouseEventKind::ScrollUp => self.on_wheel_conversation(true),
                MouseEventKind::ScrollDown => self.on_wheel_conversation(false),
                _ => {}
            }
            return;
        }
        // The recall view covers nearly all of it, and a click must not
        // reach the table rows underneath.
        if self.mode == Mode::Recall {
            match ev.kind {
                MouseEventKind::ScrollUp => self.on_wheel_recall(true),
                MouseEventKind::ScrollDown => self.on_wheel_recall(false),
                _ => {}
            }
            return;
        }
        if self.mode == Mode::Help {
            match ev.kind {
                MouseEventKind::ScrollUp => self.on_key_help(KeyEvent::from(KeyCode::Up)),
                MouseEventKind::ScrollDown => self.on_key_help(KeyEvent::from(KeyCode::Down)),
                // Away in one click, filter or not: Esc peels a filter off
                // first, but a click has no second click it is the first of.
                MouseEventKind::Down(_) => {
                    self.mode = Mode::List;
                    self.help_scroll = 0;
                    self.help_filter.clear();
                    self.help_typing = false;
                }
                _ => {}
            }
            return;
        }

        // A modal owns the mouse while it is up. Without this the dashboard
        // underneath still answers, so a click on a launcher row lands on the
        // panel tab or session row the modal is drawn over.
        //
        // Only a modal that recorded its rectangle, though, since that rectangle
        // is the whole means of telling a click meant for the modal from one
        // meant for what it covers. The search box records none: it is a strip
        // over a table that is still being scrolled and clicked while the query
        // is typed, and swallowing the wheel there strands the filter it exists
        // to drive.
        // A right-click on an address offers to choose it, like a tab's
        // name in the bar. Before the modal's own handling, which answers the
        // left button only; and on the drawn line only, which the panel
        // records while renaming is on offer.
        if ev.kind == MouseEventKind::Down(MouseButton::Right)
            && matches!(self.mode, Mode::ShareQr | Mode::Serve)
            && layout.address_at(ev.column, ev.row)
        {
            self.rename_address_by_click();
            return;
        }
        if self.mode != Mode::List && layout.modal_rect.is_some() {
            if ev.kind != MouseEventKind::Down(MouseButton::Left) {
                return;
            }
            // A `[y]` in a confirmation, answered by pressing what it says.
            // Single-click, unlike the launcher's two: the dialog is itself the
            // second step — a click got here by asking for something that
            // stopped to ask, and asking twice about the same pointer teaches
            // nothing.
            if let Some(key) = layout.key_at(ev.column, ev.row) {
                self.on_key(key);
                return;
            }
            // A click beside the popup must not cancel a sign-in half done in
            // the browser; only its own Esc does.
            if self.mode == Mode::AddAccount {
                return;
            }
            // The row menu answers a single click: unlike the launcher, every
            // entry is an action the keyboard reaches in one keystroke too, and
            // the destructive two both stop at a confirmation of their own.
            if self.mode == Mode::RowMenu {
                if let Some(i) = layout.menu_row_at(ev.column, ev.row) {
                    let items = super::menu::items(self);
                    if let Some(item) = items.get(i)
                        && item.enabled()
                    {
                        let action = item.action;
                        self.mode = Mode::List;
                        self.run_menu_action(action);
                    }
                } else if !layout.in_modal(ev.column, ev.row) {
                    self.mode = Mode::List;
                }
                return;
            }
            // A click on a suggestion is answered before the choices behind
            // it: the two lists are drawn in one modal, and while the field is
            // open the lower rows are the directories, not the agents.
            if self.mode == Mode::LaunchCwd
                && let Some(i) = layout.launch_cwd_row_at(ev.column, ev.row)
            {
                // One click picks, a second takes it — the same two-step the
                // choices above use, for the same reason: a stray click must
                // not silently move where the agent will start.
                match self.launch_cwd_pick == Some(i) {
                    true => self.take_launch_cwd(),
                    false => self.launch_cwd_pick = Some(i),
                }
                self.needs_redraw = true;
                return;
            }
            // One click picks; Enter, or a second click on the row already
            // picked, starts it — so no single stray click starts an agent.
            if let Some(i) = layout.launch_row_at(ev.column, ev.row) {
                match i == self.launch_cursor {
                    true => match self.picked_recent() {
                        Some(n) => self.start_recent(n),
                        None => {
                            self.mode = Mode::List;
                            self.launch_selected();
                        }
                    },
                    false => {
                        self.launch_cursor = i;
                        self.needs_redraw = true;
                    }
                }
            } else if layout.modal_rect.is_some() && !layout.in_modal(ev.column, ev.row) {
                // Clicking off a modal is how everyone dismisses one. A modal
                // that did not record its rectangle swallows the click instead
                // of guessing that it was aimed elsewhere.
                self.mode = Mode::List;
            }
            return;
        }

        // The workspace bar owns its own row wherever it is drawn — over the
        // dashboard as much as over a set of panes — so it is asked before
        // either. Clicks and drags only: mouse capture also reports movement,
        // and switching tabs on a hover means the pointer resting anywhere near
        // the bar drags you out of the agent you are typing into.
        if self.on_mouse_workspace(ev, layout) {
            return;
        }
        // The diff view over a tab owns the mouse while it is up.
        if self.on_mouse_diff(ev, layout) {
            return;
        }

        // A drag of the sidebar's border is followed wherever the pointer goes —
        // over the pane it is widening into, too — until it is let go.
        if self.sidebar_drag.is_some() {
            match ev.kind {
                MouseEventKind::Drag(MouseButton::Left) => self.drag_sidebar_border(ev.column),
                MouseEventKind::Up(MouseButton::Left) => match layout.sidebar_border {
                    Some((_, tab)) => self.release_sidebar_border(ev.column, tab),
                    None => self.sidebar_drag = None,
                },
                _ => {}
            }
            return;
        }
        if ev.kind == MouseEventKind::Down(MouseButton::Left)
            && let Some((border, _)) = layout.sidebar_border
            && border.contains(ratatui::layout::Position::new(ev.column, ev.row))
        {
            self.press_sidebar_border(ev.column);
            return;
        }

        // The sidebar beside an agent's pane is cctop's, not the agent's: a
        // click on its fold or its top line folds or opens it, and nothing in
        // it reaches the pane.
        if let Some(side) = layout
            .sidebar
            .filter(|r| r.contains(ratatui::layout::Position::new(ev.column, ev.row)))
        {
            let in_files = layout
                .sidebar_tree
                .files
                .is_some_and(|(from, to)| (from..to).contains(&ev.row));
            let target = layout
                .sidebar_tree
                .targets
                .iter()
                .find(|(row, _)| *row == ev.row)
                .map(|(_, target)| target.clone());
            match ev.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if let Some(super::sidebar::Target::Folder(path)) = &target =>
                {
                    self.turn_sidebar_folder(path);
                }
                MouseEventKind::Down(MouseButton::Left)
                    if let Some(super::sidebar::Target::File(path)) = &target =>
                {
                    self.open_diff(path);
                }
                MouseEventKind::Down(MouseButton::Left)
                    if let Some(super::sidebar::Target::Note(at)) = &target =>
                {
                    self.edit_note_at(*at);
                }
                MouseEventKind::Down(MouseButton::Left)
                    if let Some(super::sidebar::Target::Tab(at)) = &target =>
                {
                    self.go_to_tab(*at);
                }
                MouseEventKind::Down(MouseButton::Left)
                    if self.sidebar_folded || ev.row == side.y =>
                {
                    self.toggle_sidebar();
                }
                MouseEventKind::ScrollDown if in_files => self.scroll_sidebar_files(true),
                MouseEventKind::ScrollUp if in_files => self.scroll_sidebar_files(false),
                _ => {}
            }
            return;
        }

        // The footer's corner: the tunnel's link while there is one, and the
        // button that opens one while there is not. cctop holds the terminal's
        // mouse capture, so in most terminals a plain click on an OSC 8 link
        // never reaches the terminal that would follow it — answering it here is
        // what makes the link clickable without a modifier held down. Drawn over
        // a tab as much as over the dashboard, so answered before either.
        if ev.kind == MouseEventKind::Down(MouseButton::Left) {
            let on_corner = layout.share_corner_at(ev.column, ev.row);
            // Arming is about the click being made now. A click anywhere else
            // takes it back, which is what stops a forgotten first click from
            // turning an unrelated one into a tunnel.
            let armed = std::mem::replace(&mut self.share_arm, false);
            let on_local = layout.share_local_at(ev.column, ev.row);
            // The red `×` in front of the link, which takes the page down
            // rather than opening it.
            let on_stop = layout.share_stop_at(ev.column, ev.row);
            // Same rule as the corner's: arming is about the click being made
            // now, so any click that is not the second one on `q Quit` takes it
            // back. A first click that quits on the next unrelated one would be
            // worse than no button at all.
            let quit_armed = std::mem::replace(&mut self.quit_arm, false);
            if let Some(key) = layout.key_at(ev.column, ev.row) {
                self.on_hint_click(key, quit_armed);
                return;
            }
            if on_stop {
                self.stop_serving();
                return;
            }
            if on_corner {
                self.on_share_corner(armed, on_local);
                return;
            }
            if layout.update_corner_at(ev.column, ev.row) {
                self.on_update_corner();
                return;
            }
        }

        // The settings page is asked for by name, as it is for the keyboard:
        // it is not a tab with panes, so without this the wheel fell through
        // to the table hidden underneath and moved a selection nobody can see.
        if self.on_settings() {
            match ev.kind {
                MouseEventKind::ScrollUp => self.settings_step(-1),
                MouseEventKind::ScrollDown => self.settings_step(1),
                // One click does what moving to a row with the keys and
                // pressing Enter does: the cursor lands on the row and the
                // row is activated. A line with no item behind it — the file
                // line, a section heading, the hint at the bottom — is a
                // click on nothing and moves nothing.
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some(at) = layout.settings_row_at(ev.column, ev.row) {
                        self.settings_click(at);
                    }
                }
                _ => {}
            }
            return;
        }

        // Inside a tab the rest of the mouse is the agents'.
        if self.tab > 0 {
            // Inside a pane the mouse is the agent's. Claude Code, opencode and
            // pi all ask for mouse reporting and act on it — placing the cursor
            // in the composer, picking a file, choosing from the agents list —
            // and cctop holds the terminal's capture, so without forwarding the
            // click simply went nowhere.
            //
            // Except the right button, which pastes — see below.
            let button = |b| match b {
                MouseButton::Left => Some(cctop_core::attach::MouseButton::Left),
                MouseButton::Middle => Some(cctop_core::attach::MouseButton::Middle),
                MouseButton::Right => Some(cctop_core::attach::MouseButton::Right),
            };
            let action = match ev.kind {
                MouseEventKind::Down(b) => {
                    button(b).map(|b| (cctop_core::attach::MouseKind::Press, b))
                }
                MouseEventKind::Up(b) => {
                    button(b).map(|b| (cctop_core::attach::MouseKind::Release, b))
                }
                MouseEventKind::Drag(b) => {
                    button(b).map(|b| (cctop_core::attach::MouseKind::Drag, b))
                }
                _ => None,
            };
            if let Some((kind, b)) = action {
                if let Some((i, col, row)) = layout.pane_at(ev.column, ev.row) {
                    // A press also moves the keyboard there, which is what
                    // clicking a pane means everywhere else. Only a press: a
                    // release ending a drag that wandered out of the pane it
                    // started in must not hand focus to whatever it landed on.
                    if kind == cctop_core::attach::MouseKind::Press
                        && let Some(tab) = self.active_tab()
                    {
                        tab.focus = i;
                    }
                    // A right-click pastes, as it does in Windows Terminal
                    // and the terminals that copy it — which cannot do it
                    // themselves here, because cctop asked for the mouse and
                    // the click arrives as a click. Except where the pane's
                    // own program asked for the mouse: it gets the click, as
                    // vim or htop expect, and Claude Code's fullscreen
                    // interface pastes on right-click by itself.
                    if b == cctop_core::attach::MouseButton::Right {
                        let pending = self.clipboard_pending;
                        let Some(pane) = self.active_tab().and_then(|t| t.panes.get_mut(i)) else {
                            return;
                        };
                        let wanted = match (&pane.rmux, &pane.transport) {
                            // Its program's own request, as rmux recorded it:
                            // this pane's screen is rmux's, which always has
                            // the mouse on.
                            (Some(name), _) => cctop_core::rmux::mouse_wanted(name),
                            // On another machine: what is asked for there
                            // cannot be seen from here, and text is safe.
                            (None, Some(_)) => false,
                            (None, None) => pane.view.wants_mouse(),
                        };
                        if wanted {
                            pane.note_input(false);
                            let _ = pane.view.mouse(kind, b, col, row);
                        } else if kind == cctop_core::attach::MouseKind::Press && !pending {
                            let pane = pane.pid;
                            self.clipboard_pending = true;
                            let _ = self.tx.send(Request::ReadClipboard { pane });
                        }
                        return;
                    }
                    if let Some(pane) = self.active_tab().and_then(|t| t.panes.get_mut(i)) {
                        // A failed send means that agent has gone, which the
                        // reaper already watches for.
                        pane.note_input(false);
                        let _ = pane.view.mouse(kind, b, col, row);
                    }
                }
                return;
            }
            // The wheel is the agent's, wherever it is pointed — cctop keeps no
            // scrollback of its own, so a pane's history lives in the agent (or
            // in the rmux around it) and only the agent can scroll it. The pane
            // under the pointer, not the focused one, because the wheel says
            // where it is aimed and stealing focus to answer it would move the
            // keyboard out from under someone mid-sentence.
            let up = match ev.kind {
                MouseEventKind::ScrollUp => true,
                MouseEventKind::ScrollDown => false,
                _ => return,
            };
            if let Some((i, col, row)) = layout.pane_at(ev.column, ev.row)
                && let Some(pane) = self.active_tab().and_then(|t| t.panes.get_mut(i))
            {
                // A failed send means that agent is gone, which the reaper is
                // already watching for. Unlike a keystroke there is nothing to
                // report: a scroll that landed on a dead pane asked for nothing.
                pane.note_input(false);
                let _ = pane.view.wheel(up, col, row);
            }
            return;
        }
        match ev.kind {
            MouseEventKind::ScrollDown => {
                if layout.in_bottom_panel(ev.row) {
                    self.scroll_active_panel(1);
                } else {
                    self.move_selection(1);
                }
            }
            MouseEventKind::ScrollUp => {
                if layout.in_bottom_panel(ev.row) {
                    self.scroll_active_panel(-1);
                } else {
                    self.move_selection(-1);
                }
            }
            // Right-click a row for its menu, as the tab bar's right button
            // renames a tab: the actions are already a click away once the menu
            // is up, and reaching for Enter to open it was the one step in that
            // path a mouse could not take.
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(row) = layout.row_at(ev.row) {
                    let idx = self.scroll + row;
                    if idx < self.visible.len() {
                        self.selected = idx;
                        self.ensure_available_tab();
                        self.open_row_menu();
                    }
                }
            }
            // A press or a drag on a scrollbar goes where it points: the
            // table's to that row, a panel's to that part of its text. The
            // drag is what makes the bar a handle, so it is answered on the
            // track alone — a drag that wanders off it asks for nothing.
            MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left)
                if self.on_scrollbar(ev.column, ev.row, layout) => {}
            MouseEventKind::Down(MouseButton::Left) => {
                if self.bottom_tab == 3
                    && let Some(offset) = layout.tool_log_row_at(ev.column, ev.row)
                {
                    self.toggle_tool_expansion(offset);
                } else if self.bottom_tab == super::changes::TAB
                    && let Some(offset) = layout.tool_log_row_at(ev.column, ev.row)
                {
                    self.click_change(offset);
                } else if let Some(idx) = layout.tool_sidebar_at(ev.column, ev.row) {
                    self.tool_tab = idx;
                    self.tool_follow = true;
                    self.needs_redraw = true;
                } else if let Some(sort) = layout.subagent_header_at(ev.column, ev.row) {
                    self.set_subagent_sort(sort);
                } else if let Some(tab) = layout.tab_at(ev.column, ev.row) {
                    self.bottom_tab = tab;
                    self.save_prefs();
                    self.needs_redraw = true;
                } else if let Some(machine) = layout.machine_at(ev.column, ev.row) {
                    self.pick_machine(machine);
                } else if let Some(col) = layout.header_column_at(ev.column, ev.row) {
                    self.set_sort(col);
                } else if let Some(row) = layout.row_at(ev.row) {
                    let idx = self.scroll + row;
                    if idx < self.visible.len() {
                        self.selected = idx;
                        self.ensure_available_tab();
                        self.needs_redraw = true;
                    }
                }
            }
            _ => {}
        }
    }

    /// Answer a press on the table's or the active panel's scrollbar, if
    /// `(col, row)` is on one. False when it is not, so the click falls through
    /// to whatever else is under it.
    ///
    /// The table's bar moves the selection rather than the view, because the
    /// view follows the selection: a scroll that left the cursor behind would
    /// be undone by the next frame.
    fn on_scrollbar(&mut self, col: u16, row: u16, layout: &render::Layout) -> bool {
        use super::scrollbar;
        if let Some(track) = scrollbar::hit(layout.table_track, col, row) {
            let last = self.visible.len().saturating_sub(1);
            self.selected = scrollbar::position_at(track, row, last);
            self.ensure_available_tab();
            self.needs_redraw = true;
            return true;
        }
        if let Some(track) = scrollbar::hit(layout.panel_track, col, row) {
            let target = scrollbar::position_at(track, row, self.panel_max_scroll as usize);
            // From the top, so the step is the target itself; the panel's own
            // clamp and Tool Activity's follow pin then behave as for a key.
            self.scroll_active_panel(i32::MIN);
            self.scroll_active_panel(target as i32);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{key, session, test_app};
    use crate::{Row, menu, panels};
    use cctop_core::pricing::{Plan, Provider};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use std::sync::mpsc::channel;

    /// A test app whose paste window is a minute, so two pastes a test makes
    /// back to back fall inside it however loaded the machine is.
    fn slow_paste_app() -> App {
        let mut app = test_app();
        app.settings =
            cctop_core::settings::Settings::parse("[settings]\npaste_debounce_ms = 60000\n");
        app
    }

    #[test]
    fn the_same_paste_twice_at_once_is_one_paste() {
        let mut app = slow_paste_app();
        app.mode = Mode::Help;
        app.on_paste("abc");
        app.on_paste("abc");
        assert_eq!(app.help_filter.to_string(), "abc", "pasted twice");
        // A different text is a different paste, however soon.
        app.on_paste("d");
        assert_eq!(app.help_filter.to_string(), "abcd");
        // And with the debounce turned off, the same text twice is twice.
        app.settings = cctop_core::settings::Settings::parse("[settings]\npaste_debounce_ms = 0\n");
        app.on_paste("d");
        assert_eq!(app.help_filter.to_string(), "abcdd");
    }

    /// A key between two identical pastes means someone was there, so the
    /// second was meant.
    #[test]
    fn a_key_between_two_identical_pastes_keeps_both() {
        let mut app = slow_paste_app();
        app.mode = Mode::Help;
        app.on_paste("abc");
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        app.on_paste("abc");
        assert_eq!(app.help_filter.to_string(), "abcabc");
    }

    /// The echo never reaches the agent: `send_paste` is not called for it.
    #[test]
    fn a_pane_is_sent_a_doubled_paste_once() {
        #[derive(Clone)]
        struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Sink {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Sink(std::sync::Arc::default());
        let mut pane = crate::tabs::Pane::for_test("claude");
        pane.view = cctop_core::attach::Attach::for_test_into(Box::new(sink.clone()));
        let mut app = slow_paste_app();
        app.tabs = vec![crate::tabs::Tab::new(pane)];
        app.tab = 1;
        let paste = "Draft PR: open a draft PR as soon as the first commit is pushed";
        app.on_paste(paste);
        app.on_paste(paste);
        let sent = sink.0.lock().unwrap().clone();
        let once =
            cctop_core::attach::frame::encode(cctop_core::attach::frame::KEYS, paste.as_bytes());
        assert_eq!(sent, once);
    }
    /// A paste on the dashboard is typing into whichever one-line box is open,
    /// and the line breaks in it must not go in: none of these inputs can show a
    /// second row or let you delete back onto one.
    #[test]
    fn a_paste_types_into_the_open_input_as_one_line() {
        let mut app = test_app();

        app.mode = Mode::Search;
        app.on_paste("fix the\nlogin bug\r\n");
        assert_eq!(app.search, "fix the login bug ");

        app.mode = Mode::SendKeys;
        app.send_input = "continue".into();
        app.on_paste(" and\ttidy\x07 up");
        assert_eq!(app.send_input, "continue and tidy up");

        // The cost floor is a number, so a paste is filtered the way typing one
        // is rather than flattened.
        app.mode = Mode::CostFilter;
        app.on_paste("$12.50 or so");
        assert_eq!(app.cost_input, "12.50");
    }

    /// Every box edits at its cursor, typed or pasted, and the keys a box had
    /// already given a meaning to keep it.
    #[test]
    fn the_boxes_edit_at_the_cursor_and_keep_their_own_keys() {
        let mut app = test_app();
        let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);

        app.mode = Mode::Search;
        app.search = "login".into();
        app.on_key(key(KeyCode::Home));
        app.on_key(key(KeyCode::Char('!')));
        app.on_paste("fix\nthe ");
        assert_eq!(app.search, "!fix the login");
        app.on_key(ctrl('w'));
        assert_eq!(app.search, "!fix login");
        // Tab is still the transcript toggle, not a character.
        let content = app.search_content;
        app.on_key(key(KeyCode::Tab));
        assert_ne!(app.search_content, content);
        assert_eq!(app.search, "!fix login");

        // The rename box's plain arrows still paint; Home moves the name.
        app.mode = Mode::RenameTab;
        app.rename_input = "ab".into();
        app.rename_color = None;
        app.on_key(key(KeyCode::Right));
        assert_eq!(app.rename_color, Some(theme::Hue::ALL[0]));
        app.on_key(key(KeyCode::Home));
        app.on_key(key(KeyCode::Char('x')));
        assert_eq!(app.rename_input, "xab");

        // The cost floor takes no letters, but Ctrl+U still clears it.
        app.mode = Mode::CostFilter;
        app.cost_input = "12".into();
        app.on_key(key(KeyCode::Char('z')));
        assert_eq!(app.cost_input, "12");
        app.on_key(ctrl('u'));
        assert_eq!(app.cost_input, "");
    }

    /// The caps the typed path enforces are the paste's too, and a paste with
    /// nowhere to land does nothing rather than something surprising.
    #[test]
    fn a_paste_respects_the_caps_and_does_nothing_with_no_input_open() {
        let mut app = test_app();

        app.mode = Mode::SendKeys;
        app.send_input = "x".repeat(495).into();
        app.on_paste(&"y".repeat(50));
        assert_eq!(app.send_input.len(), 500);

        app.mode = Mode::CostFilter;
        app.on_paste("123456789012345");
        assert_eq!(app.cost_input, "123456789012");

        // A modal is on screen, so there is no box to type into — and a paste
        // must never stand in for the key one of these is waiting for.
        app.mode = Mode::DeleteConfirm;
        app.on_paste("y");
        assert_eq!(app.mode, Mode::DeleteConfirm);
        app.mode = Mode::List;
        app.on_paste("q");
        assert!(!app.should_quit);
    }

    /// Regression: a click on the launcher used to be answered twice — once by
    /// the modal and once by the dashboard drawn under it — so picking an agent
    /// also switched the bottom panel the modal happened to cover.
    #[test]
    fn a_click_on_a_modal_does_not_reach_what_it_covers() {
        use ratatui::layout::Rect;

        let mut app = test_app();
        app.mode = Mode::Launch;
        let layout = render::Layout {
            modal_rect: Some(Rect::new(10, 8, 20, 6)),
            launch_rows: vec![(9, 0), (10, 1)],
            // The panel tabs sit on a row the modal is covering.
            tab_row: 10,
            tab_spans: vec![(10, 20, 3)],
            ..Default::default()
        };
        let click = |col, row| crossterm::event::MouseEvent {
            kind: event::MouseEventKind::Down(event::MouseButton::Left),
            column: col,
            row,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };

        app.on_mouse(click(15, 10), &layout);
        assert_eq!(app.bottom_tab, 0, "the click went through to the panels");
        assert_eq!(app.launch_cursor, 1, "the click did not pick a choice");
        assert_eq!(app.mode, Mode::Launch, "the launcher closed on a pick");

        // Off the modal dismisses it, and still does not reach the panels.
        app.needs_redraw = false;
        app.on_mouse(click(40, 10), &layout);
        assert_eq!(app.mode, Mode::List);
        assert_eq!(app.bottom_tab, 0);
        // Regression: dismissing it asked for no frame, so the modal stayed
        // drawn over a dashboard that was already taking the clicks again.
        assert!(app.needs_redraw, "the dismissal never repainted");
    }

    /// Regression: the guard above was keyed on "any mode but List", which took
    /// the mouse away from the search box too — an overlay a few lines tall over
    /// a table still being scrolled and clicked while the query is typed. Only a
    /// modal that recorded its rectangle can claim the mouse, because that
    /// rectangle is the only way to tell its clicks from the ones underneath.
    /// Home and End sit next to PgUp and PgDn and were the only pair of the
    /// four that did nothing: the list bound `g`/`G` and, under Shift, the
    /// panel scroll, but never the plain keys.
    #[test]
    fn home_and_end_jump_to_the_first_and_last_row() {
        let mut app = test_app();
        for id in ["a", "b", "c"] {
            app.sessions.push(cctop_core::session::Session::new(
                Provider::Claude,
                id.into(),
            ));
        }
        app.visible = vec![Row::Session(0), Row::Session(1), Row::Session(2)];
        app.selected = 1;

        app.on_key(key(KeyCode::End));
        assert_eq!(app.selected, 2);
        app.on_key(key(KeyCode::Home));
        assert_eq!(app.selected, 0);

        // Shift still belongs to the bottom panel, which is why the plain keys
        // were free to mean this.
        app.selected = 1;
        app.on_key(KeyEvent::new(KeyCode::Home, KeyModifiers::SHIFT));
        assert_eq!(app.selected, 1);
    }

    /// The wheel on the settings page moves the page's cursor, not the
    /// table hidden underneath it.
    #[test]
    fn the_wheel_scrolls_the_settings_page() {
        let mut app = test_app();
        for id in ["a", "b", "c"] {
            app.sessions.push(cctop_core::session::Session::new(
                Provider::Claude,
                id.into(),
            ));
        }
        app.visible = vec![Row::Session(0), Row::Session(1), Row::Session(2)];
        app.goto_settings();
        let layout = render::Layout {
            rows_start: 7,
            rows_end: 12,
            ..Default::default()
        };
        let wheel = |kind| crossterm::event::MouseEvent {
            kind,
            column: 5,
            row: 9,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };

        app.on_mouse(wheel(event::MouseEventKind::ScrollDown), &layout);
        app.on_mouse(wheel(event::MouseEventKind::ScrollDown), &layout);
        assert_eq!(app.settings_cursor, 2, "the wheel did not move the page");
        assert_eq!(app.selected, 0, "and moved the table underneath instead");
        app.on_mouse(wheel(event::MouseEventKind::ScrollUp), &layout);
        assert_eq!(app.settings_cursor, 1);
    }

    /// One click on a settings row moves the cursor to it and activates it,
    /// the way moving there with the keys and pressing Enter does. A line
    /// that is not a row — the file line, a heading, the block's border — is
    /// a click on nothing and moves nothing.
    #[test]
    fn a_click_on_a_settings_row_selects_and_activates_it() {
        use crate::settings::{Item, VIEWS};
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        app.goto_settings();
        // Tall enough that the whole page fits, so every row is on screen and
        // the test points at a row by its index rather than by arithmetic
        // about the scroll.
        let mut terminal = Terminal::new(TestBackend::new(120, 90)).expect("backend");
        let mut layout = render::Layout::default();
        terminal
            .draw(|frame| layout = render::draw(frame, &mut app))
            .expect("draw");
        // The tree toggle is a row whose activation is visible from outside
        // the page: it flips `app.tree`, exactly as Enter does.
        let tree = app
            .settings_shown()
            .iter()
            .position(|r| matches!(r, Item::View(i) if VIEWS[*i].0 == "tree"))
            .expect("a tree row");
        let row = layout
            .settings_rows
            .iter()
            .find(|(_, i)| *i == tree)
            .map(|(y, _)| *y)
            .expect("the tree row is on screen");
        let click = |y| crossterm::event::MouseEvent {
            kind: event::MouseEventKind::Down(event::MouseButton::Left),
            column: 20,
            row: y,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };

        assert!(!app.tree, "not at the default to begin with");
        app.on_mouse(click(row), &layout);
        assert_eq!(
            app.settings_cursor, tree,
            "the click did not move the cursor"
        );
        assert!(app.tree, "the click did not activate the row");
        // The second click activates it again, which is the keyboard's Enter
        // pressed twice on a row.
        app.on_mouse(click(row), &layout);
        assert_eq!(app.settings_cursor, tree);
        assert!(!app.tree, "the second click did not activate it again");

        // The file line and the border have no row behind them.
        let inner = layout.settings_inner.expect("the page recorded itself");
        app.on_mouse(click(inner.y), &layout);
        assert_eq!(app.settings_cursor, tree, "the file line moved the cursor");
        app.on_mouse(click(inner.y - 1), &layout);
        assert_eq!(app.settings_cursor, tree, "the border moved the cursor");
    }

    #[test]
    fn the_search_box_leaves_the_table_its_mouse() {
        let mut app = test_app();
        for id in ["a", "b", "c"] {
            app.sessions.push(cctop_core::session::Session::new(
                Provider::Claude,
                id.into(),
            ));
        }
        app.visible = vec![Row::Session(0), Row::Session(1), Row::Session(2)];
        // What `draw_search` leaves behind: no rectangle, so no claim.
        let layout = render::Layout {
            rows_start: 7,
            rows_end: 12,
            // Below the table, or the wheel scrolls a panel instead of the list.
            bottom_start: 14,
            modal_rect: None,
            ..Default::default()
        };
        let at = |kind, row| crossterm::event::MouseEvent {
            kind,
            column: 5,
            row,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };

        app.mode = Mode::Search;
        app.on_mouse(at(event::MouseEventKind::ScrollDown, 9), &layout);
        assert_eq!(app.selected, 1, "the wheel is dead while searching");
        app.on_mouse(
            at(event::MouseEventKind::Down(event::MouseButton::Left), 9),
            &layout,
        );
        assert_eq!(app.selected, 2, "a click cannot reach the row it landed on");
        assert_eq!(app.mode, Mode::Search, "the click closed the search box");
    }

    /// A press on the table's bar picks the row at that point of the list and a
    /// drag carries it along; a press on a panel's bar scrolls the panel. Beside
    /// the bar the same click is an ordinary row click.
    #[test]
    fn a_click_on_a_scrollbar_goes_where_it_points() {
        use ratatui::layout::Rect;
        let mut app = test_app();
        for i in 0..30 {
            app.sessions.push(cctop_core::session::Session::new(
                Provider::Claude,
                format!("s{i}"),
            ));
        }
        app.visible = (0..30).map(Row::Session).collect();
        app.panel_max_scroll = 40;
        app.bottom_tab = 0;
        let layout = render::Layout {
            rows_start: 7,
            rows_end: 17,
            bottom_start: 20,
            table_track: Some(Rect::new(79, 7, 1, 10)),
            panel_track: Some(Rect::new(79, 21, 1, 5)),
            ..Default::default()
        };
        let at = |kind, column, row| crossterm::event::MouseEvent {
            kind,
            column,
            row,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };
        let press = event::MouseEventKind::Down(event::MouseButton::Left);
        let drag = event::MouseEventKind::Drag(event::MouseButton::Left);

        app.on_mouse(at(press, 79, 16), &layout);
        assert_eq!(app.selected, 29, "the bottom of the bar is the last row");
        app.on_mouse(at(drag, 79, 7), &layout);
        assert_eq!(app.selected, 0, "dragged back to the top");
        app.on_mouse(at(drag, 40, 12), &layout);
        assert_eq!(app.selected, 0, "a drag off the bar asks for nothing");
        app.on_mouse(at(press, 40, 9), &layout);
        assert_eq!(app.selected, 2, "beside the bar a click is a row click");

        app.on_mouse(at(press, 79, 25), &layout);
        assert_eq!(app.info_scroll, 40);
        app.on_mouse(at(press, 79, 21), &layout);
        assert_eq!(app.info_scroll, 0);
    }

    /// Regression: `launch_prompt` set the mode and nothing asked for a frame, so
    /// clicking the bar's new-tab button — the one advertisement the feature has
    /// — looked like a dead button until an unrelated event repainted.
    #[test]
    fn clicking_the_new_tab_button_paints_the_launcher() {
        let mut app = test_app();
        let layout = render::Layout {
            workspace_new: Some((12, 23)),
            ..Default::default()
        };
        app.needs_redraw = false;
        app.on_mouse(
            crossterm::event::MouseEvent {
                kind: event::MouseEventKind::Down(event::MouseButton::Left),
                column: 15,
                row: 0,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
            &layout,
        );
        // The launcher opens only where there is something to launch, which on a
        // machine with no agent and no $SHELL there is not — but either way the
        // click has to have asked for the frame that says so.
        assert!(app.needs_redraw, "the click asked for no frame");
        assert!(matches!(app.mode, Mode::Launch | Mode::List));
    }

    /// Regression: the launcher sized itself to its list and let `centered` clamp
    /// the result, so on a short terminal the rows past the bottom were dropped —
    /// and once the cursor walked into them, nothing on screen said what Enter
    /// The browser panel shows where the page is, and does not show the token
    /// that opens it.
    ///
    /// A pointer can do everything the footer and the confirmations say.
    ///
    /// Three separate paths, one test, because they are one claim: cctop holds
    /// the terminal's mouse capture, so anything drawn as a button has to be
    /// answered here or the click is simply lost. The regions come out of a real
    /// draw rather than being asserted at, since a hint's column is whatever the
    /// footer's arithmetic made it.
    #[test]
    fn the_mouse_can_press_the_keys_that_are_drawn_on_screen() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let (cols, rows) = (140u16, 30u16);
        let draw = |app: &mut App| {
            let mut terminal = Terminal::new(TestBackend::new(cols, rows)).expect("backend");
            let mut layout = render::Layout::default();
            terminal
                .draw(|frame| layout = render::draw(frame, app))
                .expect("draw");
            let screen: String = (0..rows)
                .map(|y| {
                    (0..cols)
                        .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
            (layout, screen)
        };
        // The column a piece of text starts at, on the row it was drawn on.
        let at = |screen: &str, text: &str| -> (u16, u16) {
            let (row, line) = screen
                .lines()
                .enumerate()
                .find(|(_, l)| l.contains(text))
                .unwrap_or_else(|| panic!("{text:?} was never drawn:\n{screen}"));
            // Char columns, not byte offsets: the row is full of box-drawing
            // characters, each three bytes wide, so a byte index is several
            // columns to the right of where the text actually is.
            let col = line
                .char_indices()
                .position(|(i, _)| line[i..].starts_with(text))
                .expect("found above");
            (col as u16, row as u16)
        };
        let click = |col, row| event::MouseEvent {
            kind: event::MouseEventKind::Down(event::MouseButton::Left),
            column: col,
            row,
            modifiers: event::KeyModifiers::NONE,
        };

        let mut app = test_app();
        app.sessions = vec![session("a", false, "proj")];
        app.visible = vec![Row::Session(0)];
        app.selected = 0;

        // The footer's `?` opens the help it names.
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "? Help");
        app.on_mouse(click(col, row), &layout);
        assert_eq!(app.mode, Mode::Help, "clicking `? Help` did nothing");
        app.on_key(key(KeyCode::Esc));

        // `q Quit` takes two, like the share corner: the first says so.
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "q Quit");
        app.on_mouse(click(col, row), &layout);
        assert!(!app.should_quit, "one click on `q Quit` quit cctop");
        assert!(app.quit_arm);
        // Said in the footer, beside the hint the second click has to land on —
        // and the hint is still there to land on, which a status message drawn
        // over the whole footer would have taken away. Redrawn every time, so
        // the region a click is tested against is the one now on screen.
        let (layout, screen) = draw(&mut app);
        assert!(
            screen.contains("click q again to quit"),
            "the footer never asked:\n{screen}"
        );
        // Any other click takes the arming back, and the one after it is a
        // first click again rather than the second of a pair.
        app.on_mouse(click(0, layout.rows_start), &layout);
        assert!(!app.quit_arm);
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "q Quit");
        app.on_mouse(click(col, row), &layout);
        assert!(!app.should_quit);
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "q Quit");
        app.on_mouse(click(col, row), &layout);
        assert!(app.should_quit, "two deliberate clicks did not quit");
        app.should_quit = false;

        // Right-clicking a row opens that row's menu, having selected it.
        let (layout, _) = draw(&mut app);
        app.on_mouse(
            event::MouseEvent {
                kind: event::MouseEventKind::Down(event::MouseButton::Right),
                column: 4,
                row: layout.rows_start,
                modifiers: event::KeyModifiers::NONE,
            },
            &layout,
        );
        assert_eq!(app.mode, Mode::RowMenu, "right-click opened no menu");
        assert_eq!(app.selected, 0);
        app.on_key(key(KeyCode::Esc));

        // A confirmation's `[n / Esc]` cancels it, and its `[y]` is the answer.
        app.confirm_on_selected(Mode::DeleteConfirm);
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "[n / Esc]");
        app.on_mouse(click(col, row), &layout);
        assert_eq!(app.mode, Mode::List, "clicking cancel left the dialog up");
        assert!(app.deleting.is_empty(), "cancel deleted the session");

        app.confirm_on_selected(Mode::DeleteConfirm);
        let (layout, screen) = draw(&mut app);
        let (col, row) = at(&screen, "[y]");
        app.on_mouse(click(col, row), &layout);
        assert_eq!(app.mode, Mode::List);
        assert!(!app.deleting.is_empty(), "clicking `[y]` deleted nothing");

        // And a click beside the dialog is a cancel, not a click on the table
        // it is drawn over: the selection used to move under the question.
        app.deleting.clear();
        app.confirm_on_selected(Mode::KillConfirm);
        let (layout, _) = draw(&mut app);
        app.on_mouse(click(1, 1), &layout);
        assert_eq!(app.mode, Mode::List, "a click off the dialog was swallowed");
    }

    #[test]
    fn opening_the_menu_needs_a_row_and_lands_on_something_runnable() {
        let mut app = App::new(Plan::Retail, channel().0);
        // No rows: Enter must not open an empty box.
        app.open_row_menu();
        assert_eq!(app.mode, Mode::List);

        app.sessions = vec![session("a", false, "/repo")];
        app.refilter();
        app.selected = 0;
        app.open_row_menu();
        assert_eq!(app.mode, Mode::RowMenu);
        let items = menu::items(&app);
        assert!(items[app.menu_cursor].enabled());
    }

    /// The row exists because a process does: its `_pid_` id names no
    /// transcript, so Resume has to say that rather than launch `claude
    /// --resume _pid_42` at a conversation that is not there.
    #[test]
    fn a_process_only_row_cannot_be_resumed() {
        let mut app = test_app();
        app.sessions = vec![session("_pid_42", true, "/repo")];
        app.refilter();
        app.selected = 0;

        let items = menu::items(&app);
        let resume = items
            .iter()
            .find(|i| i.action == menu::Action::Resume)
            .expect("the menu always carries a Resume entry");
        assert_eq!(
            resume.blocked.as_deref(),
            Some("no transcript claims this process")
        );

        app.resume_selected();
        let status = app.status().expect("nothing was said").to_owned();
        assert!(status.contains("Nothing to resume"), "{status}");
    }

    /// The whole point of the rebinding: a vim reflex moves the cursor and
    /// cannot reach a live agent.
    #[test]
    fn k_moves_up_and_never_terminates() {
        let mut app = test_app();
        app.sessions = vec![session("a", true, "/x"), session("b", true, "/y")];
        app.refilter();
        app.selected = 1;

        app.on_key(key(KeyCode::Char('k')));
        assert_eq!(app.selected, 0, "k must move up like every modal here");
        assert_eq!(app.mode, Mode::List, "k must not open a kill dialog");

        app.on_key(key(KeyCode::Char('j')));
        assert_eq!(app.selected, 1);

        // Terminate still exists, behind a modifier. The fixture's process has
        // no root PID, so it stops at the explanation rather than the confirm —
        // either way, Ctrl+K is what reaches the terminate path at all.
        app.on_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL));
        assert_eq!(app.mode, Mode::KillBlocked);
    }

    #[test]
    fn f10_quits_from_an_agent_tab_instead_of_reaching_the_agent() {
        let mut app = test_app();
        app.tab = 1;

        app.on_key(key(KeyCode::F(10)));

        assert!(app.should_quit);
    }

    /// The footer inside a pane advertises the function keys, so none of them
    /// may reach the agent — and the ones that open something have to bring the
    /// dashboard with them, or they land on a screen the agent is repainting.
    #[test]
    fn function_keys_are_cctops_inside_a_pane_and_bring_the_dashboard_with_them() {
        // Each key, and the dashboard state it must leave behind.
        for (code, mode) in [
            (KeyCode::F(3), Mode::Search),
            (KeyCode::F(6), Mode::SortBy),
            (KeyCode::F(7), Mode::AgeFilter),
        ] {
            let mut app = test_app();
            app.tab = 1;
            app.on_key(key(code));
            assert_eq!(app.tab, 0, "{code:?} left the dashboard behind");
            assert_eq!(app.mode, mode, "{code:?} did not open its modal");
        }

        // F1's sheet is drawn over the pane, and Esc hands the keyboard back
        // to it rather than to the dashboard.
        let mut app = test_app();
        app.tab = 1;
        app.on_key(key(KeyCode::F(1)));
        assert_eq!(app.tab, 1, "the help sheet took you off the agent");
        assert_eq!(app.mode, Mode::Help);
        app.on_key(key(KeyCode::Esc));
        assert_eq!((app.tab, app.mode), (1, Mode::List));

        // F12 is the pane's own key and F5 acts on the walk, so neither takes
        // you off the agent — F5 says so on the footer instead.
        let mut app = test_app();
        app.tab = 1;
        app.on_key(key(KeyCode::F(5)));
        assert_eq!(app.tab, 1, "refreshing must not leave the agent");
        assert!(app.status().is_some(), "the refresh said nothing");
        app.on_key(key(KeyCode::F(12)));
        assert_eq!(app.tab, 0);

        // An unbound one is swallowed rather than delivered as an escape
        // sequence for the agent to print.
        let mut app = test_app();
        app.tab = 1;
        app.on_key(key(KeyCode::F(2)));
        assert_eq!(app.tab, 1);
        assert_eq!(app.mode, Mode::List);
    }

    /// Regression: F10 in a pane with a launched agent asks before it quits, and
    /// the question was drawn on the dashboard only — so from a pane the key
    /// looked dead while the keyboard was in fact waiting for `y`.
    #[test]
    fn the_quit_question_is_drawn_over_the_pane_that_raised_it() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        app.tab = 1;
        app.hosted = Some((1234, "claude".into()));

        app.on_key(key(KeyCode::F(10)));
        assert!(!app.should_quit, "an owned agent is worth a question");
        assert_eq!(app.mode, Mode::QuitConfirm);

        let (cols, rows) = (80u16, 24u16);
        let mut terminal = Terminal::new(TestBackend::new(cols, rows)).expect("backend");
        terminal
            .draw(|frame| {
                render::draw(frame, &mut app);
            })
            .expect("draw");
        let buffer = terminal.backend().buffer().clone();
        let text: String = (0..rows)
            .map(|y| {
                (0..cols)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            text.contains("quit anyway"),
            "the question is not on the pane's screen"
        );

        // And the answer still lands: the modal owns the keyboard, not the pane.
        app.on_key(key(KeyCode::Char('y')));
        assert!(app.should_quit);
    }

    /// Panel keys are bounded by the tab list, not by a literal that drifts.
    #[test]
    fn number_keys_cover_every_panel_and_nothing_more() {
        let mut app = test_app();
        app.sessions = vec![session("a", true, "/x")];
        app.refilter();
        for (i, _) in panels::TABS.iter().enumerate() {
            let digit = char::from_digit((i as u32 + 1) % 10, 10).unwrap();
            app.on_key(key(KeyCode::Char(digit)));
            assert_eq!(app.bottom_tab, i, "key {digit} must select panel {i}");
        }
        // Ten panels spend every digit, `0` last; an eleventh would have no key
        // of its own.
        assert!(panels::TABS.len() <= 10, "a panel past 0 has no number key");
        // One past the end changes nothing rather than selecting a phantom tab —
        // asked while there is a digit past the end to press.
        if let Some(past) = char::from_digit(panels::TABS.len() as u32 + 1, 10) {
            let before = app.bottom_tab;
            app.on_key(key(KeyCode::Char(past)));
            assert_eq!(app.bottom_tab, before);
        }
    }
}
