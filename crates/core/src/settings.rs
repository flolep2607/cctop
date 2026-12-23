//! What a user can tune, read from `[settings]` and `[keys]` in cctop's
//! `config.toml`.
//!
//! One file rather than a second one beside it: `config.toml` already exists
//! for the account tokens, it is the file a user goes looking for, and it lives
//! outside `CACHE_DIR` so `--clear-cache` cannot take a hand-written setting
//! with it. `ui-prefs.json` stays what it was — state cctop remembers for
//! itself — and where the two name the same thing, the file the user wrote
//! wins.
//!
//! [`SETTINGS`] and [`BINDINGS`] are the whole schema. The template written
//! into a fresh file, the settings page and the key remapping are all derived
//! from them, so a knob cannot be documented in one place and missing from
//! another.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::Path;

/// Every `[settings]` key: its name, its default as the file would spell it,
/// and what it does.
pub const SETTINGS: [(&str, &str, &str); 35] = [
    (
        "theme",
        "\"auto\"",
        "auto/light/dark/mono; auto asks the terminal",
    ),
    (
        "graph_glyphs",
        "\"braille\"",
        "braille/octant/sextant: what charts are drawn in",
    ),
    (
        "tab_bar",
        "\"top\"",
        "top/bottom/left/right: where the tab bar sits",
    ),
    (
        "notify",
        "false",
        "Bell + desktop alert when a session needs you",
    ),
    (
        "auto_update",
        "true",
        "Offer to update at startup when a newer release is out",
    ),
    (
        "telemetry",
        "true",
        "Send an anonymous usage report once a day (see README)",
    ),
    (
        "compact_threshold",
        "83.5",
        "Context % at which the agent compacts. On restart",
    ),
    (
        "today_window",
        "\"calendar\"",
        "calendar/rolling: Today is this day, or the last 24h",
    ),
    (
        "month_window",
        "\"calendar\"",
        "calendar/rolling: This month is this one, or 30 days",
    ),
    (
        "hide_columns",
        "\"\"",
        "Columns to hide, e.g. \"tok_rate,mem\"",
    ),
    // The alerts, each off at 0. See `crate::alert` for what each one reads.
    ("alert_cost", "0", "Alert when a session's cost passes $X"),
    (
        "alert_burn",
        "0",
        "Alert when a session burns over $X an hour",
    ),
    ("alert_today", "0", "Alert when today's spend passes $X"),
    (
        "alert_errors",
        "0",
        "Alert when X% of 10m of tool calls fail (try 25)",
    ),
    (
        "alert_error_calls",
        "10",
        "…counting only once there are this many calls",
    ),
    (
        "alert_stall",
        "0",
        "Alert when a working agent writes nothing for X min (try 10)",
    ),
    (
        "warn_agents",
        "false",
        "Tell an agent when a live peer just wrote its file",
    ),
    (
        "checkpoints",
        "false",
        "Snapshot a session's checkout each turn, to rewind (0, u)",
    ),
    // The page shows all of `archive::auto::NOTICE` under this one.
    (
        "auto_archive",
        "false",
        "Archive old transcripts every day. Images lose some quality for good, but not with archive_exact",
    ),
    (
        "archive_exact",
        "false",
        "…and keep their images exactly, taking more space",
    ),
    (
        "mcp_drive",
        "false",
        "Let agents start agents and type to them over MCP",
    ),
    (
        "mcp_launch",
        "true",
        "Give every agent cctop starts cctop's MCP tools",
    ),
    (
        "tabs_kept",
        "3",
        "Recent tabs kept open behind the one on screen; 0 = none",
    ),
    (
        "plan_nudge",
        "true",
        "Ask agents cctop starts to keep a plan for the sidebar",
    ),
    (
        "stuck_detect",
        "true",
        "Flag an agent going round in circles, and ring once",
    ),
    (
        "stuck_repeat",
        "3",
        "Same failing call this many times in a row is a loop",
    ),
    (
        "stuck_burn",
        "\"$2 / 10m\"",
        "Spending this with no edit or passing test is a loop",
    ),
    (
        "idle_after",
        "6",
        "Hours quiet before a live session counts as idle (I)",
    ),
    (
        "read_screen",
        "false",
        "Read each agent's screen in a tab for its state, over hooks",
    ),
    (
        "paste_debounce_ms",
        "250",
        "Drop a paste repeated within this many ms; 0 = off",
    ),
    (
        "predictive_echo",
        "\"auto\"",
        "auto/always/off; auto above 60ms RTT",
    ),
    // The footer.
    (
        "footer_hide",
        "\"\"",
        "Footer items to hide, e.g. \"sort,follow\" or \"share\"",
    ),
    (
        "footer_note",
        "\"\"",
        "A note always shown on the footer, e.g. \"on-call shift\"",
    ),
    (
        "footer_command",
        "\"\"",
        "A command whose first line is shown on the footer, refreshed every 30s",
    ),
    (
        "git_viewer",
        "\"\"",
        "Alt+g's git tool; empty picks lazygit, tig, delta or git diff",
    ),
];

/// The values a setting that is a choice between names takes, default first,
/// in the order Enter turns through them.
/// Whether a figure the Overview shows is the calendar one or the trailing one.
///
/// The calendar day is the one that resets at midnight: a session started at
/// 23:00 stops counting at 00:00, and the chart is drawn by clock hour. The
/// rolling day is the 24 hours ending with this one, and the rolling month the
/// 30 days ending today, so a late-night session is still "today" when you
/// come back to it at one in the morning.
///
/// The month's two spellings differ more than their names suggest: a calendar
/// month is 28 to 31 days and starts over on the 1st, while the rolling one is
/// always 30 days and always includes today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Window {
    #[default]
    Calendar,
    Rolling,
}

impl Window {
    /// The names the file spells, default first.
    pub const NAMES: &'static [&'static str] = &["calendar", "rolling"];

    pub fn parse(name: &str) -> Option<Window> {
        match name {
            "calendar" => Some(Window::Calendar),
            "rolling" => Some(Window::Rolling),
            _ => None,
        }
    }
}

pub fn choices(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "theme" => Some(&["auto", "light", "dark", "mono"]),
        // Braille first: every font cctop has met draws it, and the block
        // sets need one with the Legacy Computing characters.
        "graph_glyphs" => Some(&["braille", "octant", "sextant"]),
        // Top first: it is where the bar has always been, so nobody's screen
        // moves on an upgrade.
        "tab_bar" => Some(&["top", "bottom", "left", "right"]),
        "today_window" | "month_window" => Some(Window::NAMES),
        "predictive_echo" => Some(&crate::predict::Mode::NAMES),
        _ => None,
    }
}

/// `idle_after`'s default, in hours: long enough that nobody's lunch break
/// counts, short enough that yesterday's forgotten sessions do. The number
/// [`SETTINGS`] spells for it must agree, which a test holds it to.
pub const IDLE_AFTER_HOURS: f64 = 6.0;

/// `paste_debounce_ms`'s default. Some layer between a terminal and an agent
/// can deliver a paste twice when the machine is loaded, and nobody pastes the
/// same text twice within a quarter of a second on purpose — see
/// [`crate::paste`]. [`SETTINGS`] must spell the same number.
pub const PASTE_DEBOUNCE_MS: u64 = 250;

/// Every dashboard action a `[keys]` entry can rebind: its name, the key it is
/// on by default, and what it does.
///
/// Only the session table's single keys. Modals, panes and the Alt- workspace
/// keys keep theirs: a modal's keys are the letters on its own buttons, and a
/// pane's belong to the agent.
///
// ponytail: dashboard keys only; extend to modals if someone asks to rebind one.
pub const BINDINGS: [(&str, &str, &str); 60] = [
    ("quit", "q", "Quit"),
    ("help", "?", "Help"),
    ("settings", ",", "The settings tab, at the end of the bar"),
    ("up", "k", "Move up (the arrow keeps working)"),
    ("panel_up", "shift+up", "Scroll the bottom panel up"),
    ("panel_down", "shift+down", "Scroll the bottom panel down"),
    ("panel_top", "shift+home", "Top of the bottom panel"),
    ("panel_bottom", "shift+end", "Bottom of the bottom panel"),
    ("down", "j", "Move down (the arrow keeps working)"),
    ("top", "g", "Jump to the first session"),
    ("bottom", "G", "Jump to the last session"),
    ("next_match", "n", "Next search match"),
    ("prev_match", "N", "Previous search match"),
    ("bell", "b", "Jump to the session that rang last"),
    ("follow", "f", "Follow mode"),
    ("attach", "a", "Open its terminal in a tab"),
    ("resume", "R", "Resume it in a tab of its own"),
    (
        "restart_all",
        "ctrl+r",
        "Restart every agent tab (not mid-turn)",
    ),
    ("send", "s", "Type a line into its terminal"),
    (
        "handoff",
        "O",
        "Hand its context to another agent or account",
    ),
    ("conversation", "i", "Read its conversation"),
    (
        "recall",
        "H",
        "Search what every session said, by words or meaning",
    ),
    ("copy", "y", "Copy resume command or transcript path"),
    ("expand", "e", "Show its subagents"),
    ("expand_all", "E", "Show all subagents"),
    ("tree", "T", "Tree view: group by repository and worktree"),
    (
        "worktree",
        "F",
        "Fork a git worktree and launch an agent in it",
    ),
    (
        "pull_request",
        "p",
        "Push its branch and open a pull request",
    ),
    ("move", "X", "Move it to another machine, files and all"),
    ("delete", "d", "Delete it"),
    ("terminate", "ctrl+k", "Terminate it"),
    ("mark", "space", "Mark / unmark it"),
    ("unmark_all", "U", "Clear all marks"),
    ("delete_marked", "D", "Delete all marked sessions"),
    ("kill_marked", "K", "Terminate all marked sessions"),
    (
        "send_marked",
        "P",
        "Type one line into every marked session",
    ),
    ("search", "/", "Filter"),
    ("sort", "S", "Sort by a column"),
    ("cost_floor", "#", "Only sessions costing at least $X"),
    ("running_only", "`", "Show only running sessions"),
    ("machine", "m", "Next machine in the table's title"),
    ("idle", "I", "Live sessions left idle, biggest first"),
    ("new_tab", "t", "New tab"),
    ("open_hosted", "A", "Open the agent this cctop launched"),
    ("notify", "w", "Toggle alerts"),
    ("share", "W", "Share the agent's terminal to a browser"),
    ("serve", "B", "Serve this table to a browser"),
    ("optimize", "o", "What was spent and not got back"),
    ("compare", "c", "How each model did on the work you gave it"),
    (
        "wrapped",
        "Y",
        "Your year with the agents, a card at a time",
    ),
    ("hooks", "h", "Agent integration panel"),
    (
        "provider_status",
        "!",
        "Provider status: does an outage explain the errors",
    ),
    (
        "away",
        "J",
        "What the scheduled agents did while you were away",
    ),
    (
        "worktrees",
        "C",
        "Worktrees: what is left in each, and clearing up",
    ),
    ("refresh", "r", "Refresh now"),
    (
        "tool_filter_prev",
        "[",
        "Previous Tool Activity filter, or Changes file",
    ),
    (
        "tool_filter_next",
        "]",
        "Next Tool Activity filter, or Changes file",
    ),
    ("live_filter", "L", "Toggle the Tool Activity live filter"),
    ("diffs", "v", "Toggle inline diffs; open a Changes file's"),
    (
        "checkpoints",
        "u",
        "On Changes: the session's checkpoints, to rewind to",
    ),
];

/// What `config.toml` says, with anything it does not say left `None`.
#[derive(Debug, Default, Clone)]
pub struct Settings {
    pub theme: Option<String>,
    /// One of [`choices`]`("graph_glyphs")`. Anything else is refused by the
    /// parser, so a typo shows as a problem on the page, not as blank charts.
    pub graph_glyphs: Option<String>,
    /// One of [`choices`]`("tab_bar")`, refused otherwise like `graph_glyphs`.
    pub tab_bar: Option<String>,
    /// One of [`choices`]`("today_window")`: whether the Overview's day is the
    /// calendar one or the last 24 hours. See [`Settings::today_window`].
    pub today_window: Option<String>,
    /// The same for the month: this calendar month, or the last 30 days.
    pub month_window: Option<String>,
    pub notify: Option<bool>,
    pub auto_update: Option<bool>,
    /// Whether the daily usage report is sent — see [`crate::telemetry`].
    pub telemetry: Option<bool>,
    /// A fraction, though the file spells it as a percentage — the same as
    /// `$CLAUDE_AUTOCOMPACT_PCT_OVERRIDE`, which is what a user will compare it
    /// to.
    pub compact_threshold: Option<f64>,
    pub hide_columns: Option<String>,
    /// The alert thresholds, as the file spells them — dollars, a percentage,
    /// minutes. [`Settings::alert_rules`] turns them into what
    /// [`crate::alert`] compares against.
    pub alert_cost: Option<f64>,
    pub alert_burn: Option<f64>,
    pub alert_today: Option<f64>,
    pub alert_errors: Option<f64>,
    pub alert_error_calls: Option<u64>,
    pub alert_stall: Option<f64>,
    /// Whether `cctop hook` answers a file write with the other live sessions
    /// that wrote the same file — see [`crate::advise`]. Off unless the file
    /// says otherwise, because it is the one thing that makes the hook write
    /// to the agent's stdout on a tool call.
    pub warn_agents: Option<bool>,
    /// Whether the hook snapshots a session's checkout at each turn — see
    /// [`crate::checkpoint`]. Off unless the file says otherwise, because it
    /// writes refs and objects into the user's repositories.
    pub checkpoints: Option<bool>,
    /// Whether a running cctop archives once a day — see
    /// [`crate::archive::auto`]. Off unless the file says otherwise, because it
    /// deletes the originals of finished subagents' transcripts.
    pub auto_archive: Option<bool>,
    /// Whether it leaves images as they are instead of making them lossy WebP.
    pub archive_exact: Option<bool>,
    /// Whether `cctop --mcp` offers `spawn_agent` and `send_prompt` — see
    /// [`crate::drive`]. Off unless the file says otherwise, because they are
    /// the only tools there that act rather than read: one agent starting
    /// another, or typing at one, is a decision the person makes once, here,
    /// and not one an agent can make for itself.
    pub mcp_drive: Option<bool>,
    /// Whether an agent cctop starts is handed `cctop --mcp` as a server of
    /// its own — see [`crate::rmux::launch_argv`]. On unless the file says
    /// otherwise: without [`Self::mcp_drive`] every tool there only reads, and
    /// an agent started from cctop is the one most likely to want them.
    pub mcp_launch: Option<bool>,
    /// Whether an agent cctop starts is asked, in one line of its
    /// instructions, to keep its plan where the sidebar can show it — see
    /// [`crate::rmux::launch_argv`]. On unless the file says otherwise: the
    /// plan is half of what the sidebar is for, and an agent keeps one only
    /// when it judges the work big enough, which is not when a person
    /// watching would want one.
    pub plan_nudge: Option<bool>,
    /// Whether looping agents are flagged — see [`crate::stuck`].
    pub stuck_detect: Option<bool>,
    /// Identical failing calls in a row before an agent counts as looping.
    pub stuck_repeat: Option<f64>,
    /// `"$2 / 10m"`: dollars spent within minutes, with no edit and no
    /// passing test, before an agent counts as looping.
    pub stuck_burn: Option<String>,
    /// Hours without activity before a live session is idle — see
    /// [`Settings::idle_after_ms`].
    pub idle_after: Option<f64>,
    /// Whether a tab's agent is read off its own screen — see
    /// [`crate::screen::screen_state`]. Off unless the file says otherwise,
    /// because the words it looks for belong to each agent's UI, not to any
    /// contract, and a release that rewords them goes unread until cctop
    /// catches up.
    pub read_screen: Option<bool>,
    /// How close an identical paste must follow the last to be dropped — see
    /// [`Settings::paste_debounce`].
    pub paste_debounce_ms: Option<u64>,
    /// How many recently visited tabs keep their rmux client while another is
    /// on screen — see `ui::panes::App::go_to_tab`.
    pub tabs_kept: Option<u64>,
    /// Whether a remote tab draws typed letters before the far side echoes
    /// them — see [`crate::predict`]. One of [`crate::predict::Mode::NAMES`].
    pub predictive_echo: Option<String>,
    /// Names of footer items to leave off — badges, hints and the share corner.
    pub footer_hide: Option<String>,
    /// A static line for the footer.
    pub footer_note: Option<String>,
    /// A command whose first line is the footer's live note.
    pub footer_command: Option<String>,
    /// The command `Alt+g` opens a session's changes in; empty, or unset,
    /// picks the first installed of the ones it knows. See
    /// `ui::gitview` for the order.
    pub git_viewer: Option<String>,
    /// `(action, key)` as written, in file order.
    pub keys: Vec<(String, String)>,
    /// Everything that was written and could not be used, said in a sentence.
    /// Shown in the panel rather than refused: a typo in a config file must not
    /// stop a monitoring tool from starting.
    pub problems: Vec<String>,
}

impl Settings {
    pub fn load() -> Settings {
        Settings::load_from(&crate::config::CONFIG_FILE)
    }

    pub fn load_from(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            // There is a file and it may say no: see `telemetry` in `parse`.
            Err(e) => Settings {
                telemetry: Some(false),
                problems: vec![format!("could not be read: {e}")],
                ..Settings::default()
            },
        }
    }

    pub fn parse(text: &str) -> Settings {
        let mut out = Settings::default();
        let doc = match crate::quota::parse_toml(&crate::config::CONFIG_FILE, text) {
            Ok(doc) => doc,
            Err(e) => {
                out.problems.push(e.to_string());
                // Every other setting falls back to its default, but this one's
                // default sends something: a typo elsewhere in the file must not
                // undo someone's opt-out.
                out.telemetry = Some(false);
                return out;
            }
        };
        if let Some(table) = doc.get("settings").and_then(|t| t.as_table_like()) {
            for (name, item) in table.iter() {
                let bad = match name {
                    "theme" => item.as_str().map(|v| out.theme = Some(v.into())).is_none(),
                    "graph_glyphs" => item
                        .as_str()
                        .filter(|v| choices(name).is_some_and(|c| c.contains(v)))
                        .map(|v| out.graph_glyphs = Some(v.into()))
                        .is_none(),
                    "tab_bar" => item
                        .as_str()
                        .filter(|v| choices(name).is_some_and(|c| c.contains(v)))
                        .map(|v| out.tab_bar = Some(v.into()))
                        .is_none(),
                    "today_window" => item
                        .as_str()
                        .filter(|v| choices(name).is_some_and(|c| c.contains(v)))
                        .map(|v| out.today_window = Some(v.into()))
                        .is_none(),
                    "month_window" => item
                        .as_str()
                        .filter(|v| choices(name).is_some_and(|c| c.contains(v)))
                        .map(|v| out.month_window = Some(v.into()))
                        .is_none(),
                    "notify" => item.as_bool().map(|v| out.notify = Some(v)).is_none(),
                    "auto_update" => item.as_bool().map(|v| out.auto_update = Some(v)).is_none(),
                    // Anything but a plain yes is a no, `"off"` included.
                    "telemetry" => {
                        out.telemetry = Some(item.as_bool().unwrap_or(false));
                        !item.is_bool()
                    }
                    "warn_agents" => item.as_bool().map(|v| out.warn_agents = Some(v)).is_none(),
                    "checkpoints" => item.as_bool().map(|v| out.checkpoints = Some(v)).is_none(),
                    "auto_archive" => item.as_bool().map(|v| out.auto_archive = Some(v)).is_none(),
                    // Anything but a plain no is a yes: what is lost is lost.
                    "archive_exact" => {
                        out.archive_exact = Some(item.as_bool().unwrap_or(true));
                        !item.is_bool()
                    }
                    "mcp_drive" => item.as_bool().map(|v| out.mcp_drive = Some(v)).is_none(),
                    "mcp_launch" => item.as_bool().map(|v| out.mcp_launch = Some(v)).is_none(),
                    "plan_nudge" => item.as_bool().map(|v| out.plan_nudge = Some(v)).is_none(),
                    "stuck_detect" => item.as_bool().map(|v| out.stuck_detect = Some(v)).is_none(),
                    // Two is the least that is a repeat at all.
                    "stuck_repeat" => amount(item)
                        .filter(|n| *n >= 2.0)
                        .map(|v| out.stuck_repeat = Some(v))
                        .is_none(),
                    "stuck_burn" => item
                        .as_str()
                        .filter(|v| crate::stuck::parse_burn(v).is_some())
                        .map(|v| out.stuck_burn = Some(v.into()))
                        .is_none(),
                    "read_screen" => item.as_bool().map(|v| out.read_screen = Some(v)).is_none(),
                    "compact_threshold" => item
                        .as_float()
                        .or_else(|| item.as_integer().map(|i| i as f64))
                        .filter(|p| (1.0..=100.0).contains(p))
                        .map(|p| out.compact_threshold = Some(p / 100.0))
                        .is_none(),
                    "hide_columns" => item
                        .as_str()
                        .map(|v| out.hide_columns = Some(v.into()))
                        .is_none(),
                    "alert_cost" => amount(item).map(|v| out.alert_cost = Some(v)).is_none(),
                    "alert_burn" => amount(item).map(|v| out.alert_burn = Some(v)).is_none(),
                    "alert_today" => amount(item).map(|v| out.alert_today = Some(v)).is_none(),
                    "alert_stall" => amount(item).map(|v| out.alert_stall = Some(v)).is_none(),
                    // Zero would make every live session idle the moment it
                    // stopped typing, which is a list of everything, not of
                    // what was forgotten.
                    "idle_after" => amount(item)
                        .filter(|h| *h > 0.0)
                        .map(|v| out.idle_after = Some(v))
                        .is_none(),
                    "predictive_echo" => item
                        .as_str()
                        .filter(|v| crate::predict::Mode::parse(v).is_some())
                        .map(|v| out.predictive_echo = Some(v.into()))
                        .is_none(),
                    "footer_hide" => item
                        .as_str()
                        .map(|v| out.footer_hide = Some(v.into()))
                        .is_none(),
                    "footer_note" => item
                        .as_str()
                        .map(|v| out.footer_note = Some(v.into()))
                        .is_none(),
                    "footer_command" => item
                        .as_str()
                        .map(|v| out.footer_command = Some(v.into()))
                        .is_none(),
                    "git_viewer" => item
                        .as_str()
                        .map(|v| out.git_viewer = Some(v.into()))
                        .is_none(),
                    "alert_errors" => amount(item)
                        .filter(|p| *p <= 100.0)
                        .map(|v| out.alert_errors = Some(v))
                        .is_none(),
                    "paste_debounce_ms" => item
                        .as_integer()
                        .and_then(|n| u64::try_from(n).ok())
                        .map(|v| out.paste_debounce_ms = Some(v))
                        .is_none(),
                    "tabs_kept" => item
                        .as_integer()
                        .and_then(|n| u64::try_from(n).ok())
                        .map(|v| out.tabs_kept = Some(v))
                        .is_none(),
                    "alert_error_calls" => item
                        .as_integer()
                        .and_then(|n| u64::try_from(n).ok())
                        .filter(|n| *n >= 1)
                        .map(|v| out.alert_error_calls = Some(v))
                        .is_none(),
                    _ => {
                        out.problems
                            .push(format!("[settings] {name}: no such setting"));
                        false
                    }
                };
                if bad {
                    out.problems
                        .push(format!("[settings] {name}: wrong kind of value"));
                }
            }
        }
        if let Some(table) = doc.get("keys").and_then(|t| t.as_table_like()) {
            for (action, item) in table.iter() {
                match item.as_str() {
                    Some(key) => out.keys.push((action.to_string(), key.to_string())),
                    None => out.problems.push(format!("[keys] {action}: not a string")),
                }
            }
        }
        out
    }

    /// The key `action` is on now: the file's, else the default.
    pub fn key_for(&self, action: &str) -> &str {
        self.keys
            .iter()
            .rev()
            .find(|(a, _)| a == action)
            .map(|(_, k)| k.as_str())
            .or_else(|| BINDINGS.iter().find(|b| b.0 == action).map(|b| b.1))
            .unwrap_or("")
    }

    /// The value a setting has now, as the file would spell it, and whether the
    /// file is what set it.
    pub fn value_of(&self, name: &str) -> (String, bool) {
        let set = match name {
            "theme" => self.theme.as_ref().map(|v| format!("{v:?}")),
            "graph_glyphs" => self.graph_glyphs.as_ref().map(|v| format!("{v:?}")),
            "tab_bar" => self.tab_bar.as_ref().map(|v| format!("{v:?}")),
            "today_window" => self.today_window.as_ref().map(|v| format!("{v:?}")),
            "month_window" => self.month_window.as_ref().map(|v| format!("{v:?}")),
            "notify" => self.notify.map(|v| v.to_string()),
            "auto_update" => self.auto_update.map(|v| v.to_string()),
            "telemetry" => self.telemetry.map(|v| v.to_string()),
            "warn_agents" => self.warn_agents.map(|v| v.to_string()),
            "checkpoints" => self.checkpoints.map(|v| v.to_string()),
            "auto_archive" => self.auto_archive.map(|v| v.to_string()),
            "archive_exact" => self.archive_exact.map(|v| v.to_string()),
            "mcp_drive" => self.mcp_drive.map(|v| v.to_string()),
            "mcp_launch" => self.mcp_launch.map(|v| v.to_string()),
            "plan_nudge" => self.plan_nudge.map(|v| v.to_string()),
            "stuck_detect" => self.stuck_detect.map(|v| v.to_string()),
            "stuck_repeat" => self.stuck_repeat.map(|v| v.to_string()),
            "stuck_burn" => self.stuck_burn.as_ref().map(|v| format!("{v:?}")),
            "read_screen" => self.read_screen.map(|v| v.to_string()),
            "compact_threshold" => self.compact_threshold.map(|v| format!("{}", v * 100.0)),
            "hide_columns" => self.hide_columns.as_ref().map(|v| format!("{v:?}")),
            "alert_cost" => self.alert_cost.map(|v| v.to_string()),
            "alert_burn" => self.alert_burn.map(|v| v.to_string()),
            "alert_today" => self.alert_today.map(|v| v.to_string()),
            "alert_errors" => self.alert_errors.map(|v| v.to_string()),
            "alert_error_calls" => self.alert_error_calls.map(|v| v.to_string()),
            "alert_stall" => self.alert_stall.map(|v| v.to_string()),
            "idle_after" => self.idle_after.map(|v| v.to_string()),
            "paste_debounce_ms" => self.paste_debounce_ms.map(|v| v.to_string()),
            "tabs_kept" => self.tabs_kept.map(|v| v.to_string()),
            "predictive_echo" => self.predictive_echo.as_ref().map(|v| format!("{v:?}")),
            "footer_hide" => self.footer_hide.as_ref().map(|v| format!("{v:?}")),
            "footer_note" => self.footer_note.as_ref().map(|v| format!("{v:?}")),
            "footer_command" => self.footer_command.as_ref().map(|v| format!("{v:?}")),
            "git_viewer" => self.git_viewer.as_ref().map(|v| format!("{v:?}")),
            _ => None,
        };
        match set {
            Some(v) => (v, true),
            None => {
                let default = SETTINGS.iter().find(|s| s.0 == name).map_or("", |s| s.1);
                (default.to_string(), false)
            }
        }
    }
}

/// Whether this setting is a switch the page flips, rather than a value it opens
/// a field for.
///
/// Asked of the parser rather than listed by name here, because the three places
/// that have to agree — the parser, [`Settings::value_of`] and the settings page
/// — would otherwise be a list of the booleans in each. A knob added as `false`
/// is then a toggle without a fourth edit, and one added as a number is not a
/// toggle without a list entry that says so.
pub fn is_toggle(name: &str) -> bool {
    let as_true = Settings::parse(&format!("[settings]\n{name} = true"));
    as_true.problems.is_empty() && as_true.value_of(name) == ("true".to_string(), true)
}

/// A threshold as the file may spell it: a number, whole or not, and never
/// negative — a limit below zero would be a limit everything is always over.
fn amount(item: &toml_edit::Item) -> Option<f64> {
    item.as_float()
        .or_else(|| item.as_integer().map(|i| i as f64))
        .filter(|v| v.is_finite() && *v >= 0.0)
}

impl Settings {
    /// The alert thresholds in force, in the units [`crate::alert`] compares:
    /// a fraction rather than a percentage, a duration rather than minutes.
    pub fn alert_rules(&self) -> crate::alert::Rules {
        let default = crate::alert::Rules::default();
        crate::alert::Rules {
            session_cost: self.alert_cost.unwrap_or(default.session_cost),
            burn_rate: self.alert_burn.unwrap_or(default.burn_rate),
            daily_spend: self.alert_today.unwrap_or(default.daily_spend),
            error_rate: self.alert_errors.map_or(default.error_rate, |p| p / 100.0),
            error_calls: self.alert_error_calls.unwrap_or(default.error_calls),
            stall: self.alert_stall.map_or(default.stall, |m| {
                std::time::Duration::try_from_secs_f64(m * 60.0).unwrap_or(std::time::Duration::MAX)
            }),
        }
    }

    /// How long a live session has to have been quiet to count as idle.
    /// The looping thresholds — see [`crate::stuck::Config`].
    pub fn stuck(&self) -> crate::stuck::Config {
        let default = crate::stuck::Config::default();
        let (burn_dollars, burn_minutes) = self
            .stuck_burn
            .as_deref()
            .and_then(crate::stuck::parse_burn)
            .unwrap_or((default.burn_dollars, default.burn_minutes));
        crate::stuck::Config {
            enabled: self.stuck_detect != Some(false),
            repeat: self.stuck_repeat.map_or(default.repeat, |n| n as u32),
            burn_dollars,
            burn_minutes,
        }
    }

    pub fn idle_after_ms(&self) -> i64 {
        (self.idle_after.unwrap_or(IDLE_AFTER_HOURS) * 3_600_000.0) as i64
    }

    /// Whether the Overview's "Today" is this calendar day or the last 24
    /// hours.
    pub fn today_window(&self) -> Window {
        Window::parse(self.today_window.as_deref().unwrap_or_default()).unwrap_or_default()
    }

    /// Whether its "This month" is this calendar month or the last 30 days.
    pub fn month_window(&self) -> Window {
        Window::parse(self.month_window.as_deref().unwrap_or_default()).unwrap_or_default()
    }

    /// How soon after a paste an identical one is taken for an echo and
    /// dropped. Zero turns that off.
    pub fn paste_debounce(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.paste_debounce_ms.unwrap_or(PASTE_DEBOUNCE_MS))
    }
}

/// The commented reference appended to `config.toml`, every line at its default.
pub fn template() -> String {
    let mut out = String::from(
        "\n# cctop settings. Uncomment a line to change it; `,` in cctop shows what\n\
         # is in effect. Keys are a character (\"x\", \"X\"), a name (space, enter,\n\
         # esc, tab, up, down, left, right, pageup, pagedown, home, end, f1–f12),\n\
         # optionally prefixed with ctrl+, alt+ or shift+.\n\n[settings]\n",
    );
    for (name, default, what) in SETTINGS {
        out.push_str(&format!(
            "# {:<32} # {what}\n",
            format!("{name} = {default}")
        ));
    }
    out.push_str("\n[keys]\n");
    for (action, key, what) in BINDINGS {
        out.push_str(&format!(
            "# {:<32} # {what}\n",
            format!("{action} = {key:?}")
        ));
    }
    out
}

/// Make sure `config.toml` exists and carries the reference, so opening it to
/// change something shows what there is to change.
///
/// Appended rather than rewritten, and only to a file that parses and has
/// neither table yet: the file may hold account tokens, and a second
/// `[settings]` header would make the whole of it invalid.
pub fn ensure_template(path: &Path) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else {
        return Ok(());
    };
    if doc.contains_key("settings") || doc.contains_key("keys") {
        return Ok(());
    }
    save(path, &(text + &template()))
}

/// Replace the file with `text` the way `quota::add_account` does: through a
/// temporary file, so an interrupted write cannot truncate a file holding
/// account tokens, and owner-only from the start, because it may hold them.
fn save(path: &Path, text: &str) -> std::io::Result<()> {
    crate::util::write_atomic(path, text.as_bytes(), true)
}

/// Set `name` in `[table]` of the file at `path` to `value`, or take it out
/// when `value` is `None` — which is how a setting goes back to its default.
///
/// Through `toml_edit`, like `quota::add_account`, so the comments, the layout
/// and the account tokens in the file come through untouched; and refused on a
/// file that does not parse, which cctop must not rewrite. A file that does not
/// exist yet gets the reference first, so opening it later still shows what
/// else there is.
pub fn write(
    path: &Path,
    table: &str,
    name: &str,
    value: Option<toml_edit::Value>,
) -> anyhow::Result<()> {
    ensure_template(path)?;
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut doc = crate::quota::parse_toml(path, &text)?;
    if !doc.contains_key(table) {
        doc.insert(table, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    let entries = doc[table]
        .as_table_like_mut()
        .ok_or_else(|| anyhow::anyhow!("`{table}` in {} is not a table", path.display()))?;
    match value {
        Some(value) => {
            entries.insert(name, toml_edit::Item::Value(value));
        }
        None => {
            entries.remove(name);
        }
    }
    save(path, &doc.to_string())?;
    Ok(())
}

type Key = (KeyCode, KeyModifiers);

/// A pressed key as `[keys]` spells it — the inverse of [`parse_key`] — or
/// `None` for one the file has no way to say, such as Shift on an arrow.
pub fn key_name(key: KeyEvent) -> Option<String> {
    let (code, mods) = normal(key.code, key.modifiers);
    let mut out = String::new();
    if mods.contains(KeyModifiers::CONTROL) {
        out.push_str("ctrl+");
    }
    if mods.contains(KeyModifiers::ALT) {
        out.push_str("alt+");
    }
    if mods.contains(KeyModifiers::SHIFT) {
        out.push_str("shift+");
    }
    let name = match code {
        KeyCode::BackTab => "shift+tab".into(),
        KeyCode::Char(' ') => "space".to_string(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "enter".into(),
        KeyCode::Esc => "esc".into(),
        KeyCode::Tab => "tab".into(),
        KeyCode::Up => "up".into(),
        KeyCode::Down => "down".into(),
        KeyCode::Left => "left".into(),
        KeyCode::Right => "right".into(),
        KeyCode::PageUp => "pageup".into(),
        KeyCode::PageDown => "pagedown".into(),
        KeyCode::Home => "home".into(),
        KeyCode::End => "end".into(),
        KeyCode::F(n @ 1..=12) => format!("f{n}"),
        _ => return None,
    };
    out.push_str(&name);
    Some(out)
}

/// A key as the help page spells it: `Ctrl+K`, `Shift+↑`, `Space`, `F5`.
///
/// Not [`key_name`], which is the file's spelling and has to round-trip
/// through [`parse_key`]; this one is for reading, in the notation the rest
/// of the help page was written in — capitals after Ctrl, arrows as arrows.
pub fn key_label((code, mods): Key) -> String {
    let mut out = String::new();
    if mods.contains(KeyModifiers::CONTROL) {
        out.push_str("Ctrl+");
    }
    if mods.contains(KeyModifiers::ALT) {
        out.push_str("Alt+");
    }
    if mods.contains(KeyModifiers::SHIFT) || code == KeyCode::BackTab {
        out.push_str("Shift+");
    }
    let chord = mods.contains(KeyModifiers::CONTROL);
    let name = match code {
        KeyCode::Char(' ') => "Space".to_string(),
        KeyCode::Char(c) if chord => c.to_uppercase().to_string(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::BackTab | KeyCode::Tab => "Tab".into(),
        KeyCode::Enter => "Enter".into(),
        KeyCode::Esc => "Esc".into(),
        KeyCode::Up => "↑".into(),
        KeyCode::Down => "↓".into(),
        KeyCode::Left => "←".into(),
        KeyCode::Right => "→".into(),
        KeyCode::PageUp => "PgUp".into(),
        KeyCode::PageDown => "PgDn".into(),
        KeyCode::Home => "Home".into(),
        KeyCode::End => "End".into(),
        KeyCode::F(n) => format!("F{n}"),
        other => format!("{other:?}"),
    };
    out.push_str(&name);
    out
}

/// `"ctrl+k"`, `"G"`, `"f5"`, `"space"` as the key it names.
pub fn parse_key(spec: &str) -> Option<Key> {
    let mut mods = KeyModifiers::NONE;
    let mut rest = spec;
    // A lone `+` is the plus key, not an empty modifier.
    while let Some((head, tail)) = rest.split_once('+').filter(|(_, t)| !t.is_empty()) {
        mods |= match head.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => KeyModifiers::CONTROL,
            "alt" => KeyModifiers::ALT,
            "shift" => KeyModifiers::SHIFT,
            _ => return None,
        };
        rest = tail;
    }
    let mut chars = rest.chars();
    let code = match (chars.next(), chars.next()) {
        (Some(c), None) => KeyCode::Char(c),
        _ => match rest.to_ascii_lowercase().as_str() {
            "space" => KeyCode::Char(' '),
            "enter" => KeyCode::Enter,
            "esc" => KeyCode::Esc,
            "tab" => KeyCode::Tab,
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "left" => KeyCode::Left,
            "right" => KeyCode::Right,
            "pageup" => KeyCode::PageUp,
            "pagedown" => KeyCode::PageDown,
            "home" => KeyCode::Home,
            "end" => KeyCode::End,
            f => KeyCode::F(
                f.strip_prefix('f')?
                    .parse()
                    .ok()
                    .filter(|n| (1..=12).contains(n))?,
            ),
        },
    };
    // Shift on a character is the capital it types, and Shift+Tab is the key
    // terminals send as BackTab; `normal` then compares them as they arrive.
    Some(match code {
        KeyCode::Char(c) if mods.contains(KeyModifiers::SHIFT) => (
            KeyCode::Char(c.to_ascii_uppercase()),
            mods - KeyModifiers::SHIFT,
        ),
        KeyCode::Tab if mods.contains(KeyModifiers::SHIFT) => {
            (KeyCode::BackTab, mods - KeyModifiers::SHIFT)
        }
        _ => (code, mods),
    })
}

/// A key as the remapping compares it: Shift is dropped from a character and
/// from BackTab, because the key already says it — terminals disagree about
/// whether `G` arrives with the modifier or without. On anything else Shift is
/// the difference between two keys, and is kept.
fn normal(code: KeyCode, mods: KeyModifiers) -> Key {
    match code {
        KeyCode::Char(_) | KeyCode::BackTab => (code, mods - KeyModifiers::SHIFT),
        _ => (code, mods),
    }
}

/// The user's `[keys]`, as a translation in front of the dashboard's own
/// handler.
///
/// A translation rather than a table the handler looks actions up in: the
/// handler is a long `match` whose arms carry guards and reasons of their own,
/// and turning each into a lookup would be a rewrite of every one for a feature
/// that only ever moves a key. So a rebound key is rewritten into the default
/// key of its action, and the default key of an action that has moved is
/// swallowed — unless something else was rebound onto it, which is how two
/// actions swap.
#[derive(Debug, Default, Clone)]
pub struct Keymap {
    remap: Vec<(Key, Key)>,
    freed: Vec<Key>,
}

impl Keymap {
    /// The keymap `settings` describes, and a sentence for each entry that
    /// could not be used.
    pub fn build(settings: &Settings) -> (Keymap, Vec<String>) {
        let mut map = Keymap::default();
        let mut problems = Vec::new();
        for (action, spec) in &settings.keys {
            let Some((_, default, _)) = BINDINGS.iter().find(|b| b.0 == action) else {
                problems.push(format!("[keys] {action}: no such action"));
                continue;
            };
            let Some((code, mods)) = parse_key(spec) else {
                problems.push(format!("[keys] {action}: cannot read the key {spec:?}"));
                continue;
            };
            let from = normal(code, mods);
            let (dc, dm) = parse_key(default).expect("every default key parses");
            let to = normal(dc, dm);
            if from == to {
                continue;
            }
            if map.remap.iter().any(|(f, _)| *f == from) {
                problems.push(format!("[keys] {action}: {spec:?} is already bound above"));
                continue;
            }
            map.remap.push((from, to));
            map.freed.push(to);
        }
        (map, problems)
    }

    /// The key that does `action` now, or `None` when nothing does.
    ///
    /// Read off the translation itself rather than off the file: an entry the
    /// file has but [`Keymap::build`] refused — a typo, a key already bound —
    /// changed nothing, and the help that is built from this must not claim
    /// it did. `None` is an action whose default key was given to something
    /// else and which was not given one back.
    pub fn key_of(&self, action: &str) -> Option<Key> {
        let (_, default, _) = BINDINGS.iter().find(|b| b.0 == action)?;
        let (code, mods) = parse_key(default)?;
        let default = normal(code, mods);
        if let Some((from, _)) = self.remap.iter().find(|(_, to)| *to == default) {
            return Some(*from);
        }
        match self.remap.iter().any(|(from, _)| *from == default) {
            true => None,
            false => Some(default),
        }
    }

    /// The key the dashboard should see for `key`, or `None` when it has been
    /// moved away and nothing took its place.
    pub fn apply(&self, key: KeyEvent) -> Option<KeyEvent> {
        let k = normal(key.code, key.modifiers);
        if let Some((_, (code, mods))) = self.remap.iter().find(|(from, _)| *from == k) {
            return Some(KeyEvent::new(*code, *mods));
        }
        if self.freed.contains(&k) {
            return None;
        }
        Some(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn the_template_parses_to_nothing_set() {
        let s = Settings::parse(&template());
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert!(s.keys.is_empty() && s.theme.is_none());
        // And uncommenting every line gives back the defaults without complaint,
        // so no line in it is a lie about its own syntax.
        let all: String = template()
            .lines()
            .map(|l| match l.strip_prefix("# ") {
                Some(entry) if entry.contains(" = ") => format!("{entry}\n"),
                _ => format!("{l}\n"),
            })
            .collect();
        let s = Settings::parse(&all);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert_eq!(s.keys.len(), BINDINGS.len());
        let (map, problems) = Keymap::build(&s);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(
            map.remap.is_empty(),
            "a default rebound onto itself is no change"
        );
    }

    /// No two dashboard actions are on the same key by default. Nothing else
    /// catches it: the handler's first matching arm wins, so the second action
    /// silently never runs — which is how `H` was nearly both recall and the
    /// scheduled runs.
    #[test]
    fn no_two_default_bindings_share_a_key() {
        let mut seen: Vec<(Key, &str)> = Vec::new();
        for (action, default, _) in BINDINGS {
            let (code, mods) = parse_key(default).expect("every default key parses");
            let key = normal(code, mods);
            if let Some((_, other)) = seen.iter().find(|(k, _)| *k == key) {
                panic!("{action} and {other} are both on {default:?}");
            }
            seen.push((key, action));
        }
    }

    /// Both windows default to the calendar spelling, so an upgrade does not
    /// quietly move what "Today" means, and the rolling one is what the file
    /// says rather than what the accessor ignores.
    #[test]
    fn the_day_and_month_windows_default_to_the_calendar_one() {
        let plain = Settings::default();
        assert_eq!(plain.today_window(), Window::Calendar);
        assert_eq!(plain.month_window(), Window::Calendar);
        let s =
            Settings::parse("[settings]\ntoday_window = \"rolling\"\nmonth_window = \"rolling\"");
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert_eq!(s.today_window(), Window::Rolling);
        assert_eq!(s.month_window(), Window::Rolling);
        // And one can move without the other.
        let half = Settings::parse("[settings]\nmonth_window = \"rolling\"");
        assert_eq!(half.today_window(), Window::Calendar);
        assert_eq!(half.month_window(), Window::Rolling);
    }

    /// The module doc says [`SETTINGS`] and [`BINDINGS`] are the whole schema,
    /// so a knob cannot be documented in one place and missing from another.
    /// Three places have to be kept in step with them and nothing enforced it:
    /// the parser, which answers "no such setting" for a name it does not know,
    /// [`Settings::value_of`], and the settings page. A name added to
    /// [`SETTINGS`] and not to the first appears in the template and on the page
    /// and is then refused on every subsequent load — silently, forever.
    #[test]
    fn every_setting_name_is_understood_by_the_parser_and_the_page() {
        for (name, default, _) in SETTINGS {
            let s = Settings::parse(&format!("[settings]\n{name} = {default}"));
            assert!(s.problems.is_empty(), "{name}: {:?}", s.problems);
            // And read back as what the file says, rather than as a field left
            // unset — the same spelling, so a default cannot differ from itself.
            assert_eq!(
                s.value_of(name),
                (default.to_string(), true),
                "{name} did not survive a round trip"
            );
        }
    }

    /// A toggle has to be one the parser read as a boolean, because that is what
    /// the page flips rather than opening a field for. Derived rather than listed
    /// in the page, so this is the check that the derivation is right.
    #[test]
    fn a_toggle_is_a_setting_that_parses_as_a_boolean() {
        for (name, _, _) in SETTINGS {
            let parsed = Settings::parse(&format!("[settings]\n{name} = true"));
            let expected = parsed.value_of(name) == ("true".to_string(), true);
            assert_eq!(is_toggle(name), expected, "{name} and the parser disagree");
        }
        assert!(!is_toggle("no_such_setting"));
    }

    /// A choice the page steps through starts at the default the template
    /// writes, and every step is a value the parser keeps — a step it refused
    /// would land in the panel's problems on the next load.
    #[test]
    fn a_choice_starts_at_its_default_and_every_step_parses() {
        for (name, default, _) in SETTINGS {
            let Some(options) = choices(name) else {
                continue;
            };
            assert_eq!(format!("{:?}", options[0]), default, "{name}");
            for option in options {
                let s = Settings::parse(&format!("[settings]\n{name} = {option:?}"));
                assert!(s.problems.is_empty(), "{name} = {option}: {:?}", s.problems);
            }
        }
        let s = Settings::parse("[settings]\npredictive_echo = \"on\"");
        assert_eq!(s.problems.len(), 1, "not one of the three");
    }

    /// Every name a choice offers reads back as itself, the default is the
    /// first, and a name it does not offer is a problem rather than a value.
    #[test]
    fn graph_glyphs_round_trip_and_refuse_an_unknown_set() {
        let offered = choices("graph_glyphs").unwrap();
        let default = SETTINGS.iter().find(|s| s.0 == "graph_glyphs").unwrap().1;
        assert_eq!(default, format!("{:?}", offered[0]));
        for set in offered {
            let s = Settings::parse(&format!("[settings]\ngraph_glyphs = \"{set}\"\n"));
            assert!(s.problems.is_empty(), "{set}: {:?}", s.problems);
            assert_eq!(s.graph_glyphs.as_deref(), Some(*set));
            assert_eq!(s.value_of("graph_glyphs"), (format!("{set:?}"), true));
        }
        let bad = Settings::parse("[settings]\ngraph_glyphs = \"quadrant\"\n");
        assert_eq!(bad.graph_glyphs, None);
        assert_eq!(bad.problems.len(), 1, "{:?}", bad.problems);
        assert_eq!(Settings::default().value_of("graph_glyphs").0, default);
    }

    /// `tab_bar` takes the four sides and nothing else, top by default, and a
    /// side saved the way the settings page saves it reads back as that side.
    #[test]
    fn tab_bar_parses_and_saves_each_side() {
        let offered = choices("tab_bar").unwrap();
        assert_eq!(offered, ["top", "bottom", "left", "right"]);
        let default = SETTINGS.iter().find(|s| s.0 == "tab_bar").unwrap().1;
        assert_eq!(default, "\"top\"");
        assert_eq!(
            Settings::default().value_of("tab_bar"),
            (default.into(), false)
        );

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for side in offered {
            write(&path, "settings", "tab_bar", Some((*side).into())).unwrap();
            let s = Settings::load_from(&path);
            assert!(s.problems.is_empty(), "{side}: {:?}", s.problems);
            assert_eq!(s.tab_bar.as_deref(), Some(*side));
            assert_eq!(s.value_of("tab_bar"), (format!("{side:?}"), true));
        }
        write(&path, "settings", "tab_bar", None).unwrap();
        assert_eq!(Settings::load_from(&path).tab_bar, None);

        let bad = Settings::parse("[settings]\ntab_bar = \"middle\"\n");
        assert_eq!(bad.tab_bar, None);
        assert_eq!(bad.problems.len(), 1, "{:?}", bad.problems);
    }

    #[test]
    fn paste_debounce_is_milliseconds_and_zero_is_off() {
        let default = SETTINGS
            .iter()
            .find(|s| s.0 == "paste_debounce_ms")
            .unwrap()
            .1;
        assert_eq!(default.parse::<u64>().unwrap(), PASTE_DEBOUNCE_MS);
        assert_eq!(
            Settings::default().paste_debounce(),
            std::time::Duration::from_millis(250)
        );
        let off = Settings::parse("[settings]\npaste_debounce_ms = 0\n");
        assert!(off.paste_debounce().is_zero());
        let bad = Settings::parse("[settings]\npaste_debounce_ms = -1\n");
        assert_eq!(bad.problems.len(), 1, "{:?}", bad.problems);
    }

    #[test]
    fn idle_after_is_hours_and_refuses_zero() {
        let default = SETTINGS.iter().find(|s| s.0 == "idle_after").unwrap().1;
        assert_eq!(default.parse::<f64>().unwrap(), IDLE_AFTER_HOURS);
        assert_eq!(Settings::default().idle_after_ms(), 6 * 3_600_000);
        let s = Settings::parse("[settings]\nidle_after = 1.5\n");
        assert_eq!(s.idle_after_ms(), 90 * 60_000);
        let s = Settings::parse("[settings]\nidle_after = 0\n");
        assert_eq!(s.idle_after, None);
        assert_eq!(s.problems.len(), 1, "{:?}", s.problems);
    }

    #[test]
    fn a_rebound_key_moves_and_frees_its_old_one() {
        let s = Settings::parse("[keys]\nquit = \"x\"\n");
        let (map, _) = Keymap::build(&s);
        assert_eq!(
            map.apply(press('x')).map(|k| k.code),
            Some(KeyCode::Char('q'))
        );
        assert_eq!(map.apply(press('q')), None);
        assert_eq!(
            map.apply(press('j')).map(|k| k.code),
            Some(KeyCode::Char('j'))
        );
        assert_eq!(s.key_for("quit"), "x");
        assert_eq!(s.key_for("help"), "?");
    }

    #[test]
    fn the_keymap_says_which_key_does_what_now() {
        let label = |map: &Keymap, action: &str| map.key_of(action).map(key_label);
        let (map, _) = Keymap::build(&Settings::default());
        assert_eq!(label(&map, "help").as_deref(), Some("?"));
        assert_eq!(label(&map, "terminate").as_deref(), Some("Ctrl+K"));
        assert_eq!(label(&map, "mark").as_deref(), Some("Space"));
        assert_eq!(label(&map, "panel_up").as_deref(), Some("Shift+↑"));
        assert_eq!(label(&map, "no_such_action"), None);

        // Moved; swapped; and one whose key went to something else.
        let s = Settings::parse(
            "[keys]\nquit = \"ctrl+q\"\nup = \"j\"\ndown = \"k\"\nsearch = \"f\"\n",
        );
        let (map, _) = Keymap::build(&s);
        assert_eq!(label(&map, "quit").as_deref(), Some("Ctrl+Q"));
        assert_eq!(label(&map, "up").as_deref(), Some("j"));
        assert_eq!(label(&map, "down").as_deref(), Some("k"));
        assert_eq!(label(&map, "search").as_deref(), Some("f"));
        assert_eq!(label(&map, "follow"), None, "f is search's now");

        // A line the file has but the keymap refused moved nothing.
        let s = Settings::parse("[keys]\nquit = \"hyper+q\"\n");
        let (map, problems) = Keymap::build(&s);
        assert_eq!(problems.len(), 1);
        assert_eq!(label(&map, "quit").as_deref(), Some("q"));
    }

    #[test]
    fn two_actions_can_swap() {
        let s = Settings::parse("[keys]\nup = \"j\"\ndown = \"k\"\n");
        let (map, _) = Keymap::build(&s);
        assert_eq!(
            map.apply(press('j')).map(|k| k.code),
            Some(KeyCode::Char('k'))
        );
        assert_eq!(
            map.apply(press('k')).map(|k| k.code),
            Some(KeyCode::Char('j'))
        );
    }

    #[test]
    fn keys_parse_with_modifiers_and_names() {
        assert_eq!(
            parse_key("ctrl+k"),
            Some((KeyCode::Char('k'), KeyModifiers::CONTROL))
        );
        assert_eq!(parse_key("f5"), Some((KeyCode::F(5), KeyModifiers::NONE)));
        assert_eq!(
            parse_key("+"),
            Some((KeyCode::Char('+'), KeyModifiers::NONE))
        );
        assert_eq!(
            parse_key("space"),
            Some((KeyCode::Char(' '), KeyModifiers::NONE))
        );
        assert_eq!(parse_key("hyper+x"), None);
        assert_eq!(parse_key("f13"), None);
        // Shift arrives on a capital from some terminals and not others.
        let s = Settings::parse("[keys]\nbottom = \"x\"\n");
        let (map, _) = Keymap::build(&s);
        assert_eq!(
            map.apply(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT)),
            None
        );
    }

    #[test]
    fn every_default_key_spells_back_the_same() {
        for (action, spec, _) in BINDINGS {
            let (code, mods) = parse_key(spec).unwrap();
            assert_eq!(
                key_name(KeyEvent::new(code, mods)).as_deref(),
                Some(spec),
                "{action}"
            );
        }
        let shifted = KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT);
        assert_eq!(key_name(shifted).as_deref(), Some("shift+up"));
        let back = KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(key_name(back).as_deref(), Some("shift+tab"));
        assert_eq!(
            parse_key("shift+tab"),
            Some((KeyCode::BackTab, KeyModifiers::NONE))
        );
        assert_eq!(parse_key("shift+a"), parse_key("A"));
        // Shift on an arrow is its own key: binding it leaves the plain arrow be.
        let s = Settings::parse("[keys]\nbottom = \"shift+down\"\n");
        let (map, _) = Keymap::build(&s);
        let got = map.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
        assert_eq!(got.map(|k| k.code), Some(KeyCode::Char('G')));
        let plain = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(map.apply(plain), Some(plain));
    }

    #[test]
    fn writing_keeps_the_rest_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "# mine\n[accounts.work]\ntoken = \"t\"\n").unwrap();
        write(&path, "keys", "quit", Some("x".into())).unwrap();
        write(&path, "settings", "notify", Some(true.into())).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(
            mode & 0o077,
            0,
            "a file that may hold tokens is readable by others"
        );
        assert!(
            text.contains("# mine") && text.contains("token = \"t\""),
            "{text}"
        );
        let s = Settings::parse(&text);
        assert_eq!((s.key_for("quit"), s.notify), ("x", Some(true)));
        // Taking it out is going back to the default.
        write(&path, "keys", "quit", None).unwrap();
        assert_eq!(Settings::load_from(&path).key_for("quit"), "q");
        // And a file that does not parse is left alone.
        std::fs::write(&path, "[broken").unwrap();
        assert!(write(&path, "keys", "quit", Some("x".into())).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[broken");
    }

    /// The settings page shows it, and the line that does not parse may well be
    /// the one holding a token.
    #[test]
    fn a_broken_config_is_reported_without_quoting_it() {
        let s = Settings::parse("[accounts.work]\ntoken = sk-made-up-0123\n");
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains("line 2"), "{:?}", s.problems);
        assert!(!s.problems[0].contains("made-up"), "{:?}", s.problems);
    }

    #[test]
    fn mistakes_are_reported_not_fatal() {
        let s = Settings::parse(
            "[settings]\nnotify = \"yes\"\nshiny = 1\ncompact_threshold = 90\n[keys]\nfly = \"x\"\nquit = \"hyper+q\"\n",
        );
        assert_eq!(s.compact_threshold, Some(0.9));
        assert_eq!(s.problems.len(), 2, "{:?}", s.problems);
        let (_, problems) = Keymap::build(&s);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert_eq!(Settings::parse("not toml [").problems.len(), 1);
    }

    /// An opt-out survives a mistake in the file it is written in.
    #[test]
    fn telemetry_stays_off_when_the_file_cannot_be_understood() {
        let read = |text| Settings::parse(text).telemetry;
        assert_eq!(
            read("[settings]\ntelemetry = false\nx = = 1\n"),
            Some(false)
        );
        assert_eq!(read("[settings]\ntelemetry = \"off\"\n"), Some(false));
        assert_eq!(read("[settings]\ntelemetry = true\n"), Some(true));
        assert_eq!(read(""), None);

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.toml");
        assert_eq!(Settings::load_from(&file).telemetry, None, "no file at all");
        std::fs::write(&file, b"[settings]\ntelemetry = false # \xff\n").unwrap();
        let unreadable = Settings::load_from(&file);
        assert_eq!(unreadable.telemetry, Some(false));
        assert_eq!(unreadable.problems.len(), 1);
    }

    /// The file speaks in the units a person thinks in — dollars, a
    /// percentage, minutes — and the rules in the ones they are compared in.
    #[test]
    fn alert_thresholds_read_in_the_files_units() {
        let s = Settings::parse(
            "[settings]\nalert_cost = 20\nalert_burn = 7.5\nalert_errors = 25\nalert_error_calls = 6\nalert_stall = 10\n",
        );
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        let rules = s.alert_rules();
        assert_eq!(rules.session_cost, 20.0);
        assert_eq!(rules.burn_rate, 7.5);
        assert_eq!(rules.daily_spend, 0.0, "unset is off");
        assert_eq!(rules.error_rate, 0.25);
        assert_eq!(rules.error_calls, 6);
        assert_eq!(rules.stall, std::time::Duration::from_secs(600));
        assert_eq!(s.value_of("alert_cost"), ("20".to_string(), true));
        let never = Settings::parse("[settings]\nalert_stall = 1e19\n").alert_rules();
        assert_eq!(never.stall, std::time::Duration::MAX, "not a panic");

        let bad = Settings::parse(
            "[settings]\nalert_cost = -1\nalert_errors = 120\nalert_error_calls = 0\nalert_stall = \"10m\"\n",
        );
        assert_eq!(bad.problems.len(), 4, "{:?}", bad.problems);
        assert_eq!(bad.alert_rules(), crate::alert::Rules::default());
    }
}
