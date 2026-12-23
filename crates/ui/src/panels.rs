//! Content builders for the bottom tab panels.
//!
//! Each returns `Vec<Line>` so the caller can scroll and clip uniformly; only
//! the Performance tab draws itself, since it renders charts rather than text.

use super::theme;
use cctop_core::pricing::{Plan, Provider};
use cctop_core::session::{Session, SessionData, Subagent, SubagentStatus, Surface};
use cctop_core::util;
use chrono::{DateTime, Utc};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

pub const TABS: [&str; 10] = [
    "Info",
    "Performance",
    "Processes",
    "Tool Activity",
    "Subagents",
    "Cost",
    "Config",
    "Context",
    "Preview",
    "Changes",
];

fn label(text: &str) -> Span<'static> {
    Span::styled(text.to_string(), theme::label())
}

fn value(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), theme::value())
}

fn dim(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), theme::dim())
}

fn note(text: &str) -> Vec<Line<'static>> {
    vec![Line::from(dim(text.to_string()))]
}

/// Which credentials file holds `provider`'s account.
///
/// The paths are `LazyLock`s rather than read each time because the account is
/// read on every frame and the home directory does not move under a running
/// cctop; the file's *contents* are what change, and those are stamped.
fn account_file(provider: Provider) -> Option<&'static Path> {
    static CLAUDE: LazyLock<PathBuf> =
        LazyLock::new(|| cctop_core::config::HOME.join(".claude.json"));
    static CODEX: LazyLock<PathBuf> =
        LazyLock::new(|| cctop_core::config::CODEX_HOME.join("auth.json"));
    match provider {
        Provider::Claude => Some(CLAUDE.as_path()),
        Provider::Codex => Some(CODEX.as_path()),
        _ => None,
    }
}

/// The signed-in account for `provider`, read once per change rather than once
/// per frame.
fn account(provider: Provider) -> Option<cctop_core::quota::Account> {
    let read = match provider {
        Provider::Claude => cctop_core::quota::claude_account,
        Provider::Codex => cctop_core::quota::codex_account,
        _ => return None,
    };
    account_from(account_file(provider)?, read)
}

/// `read`'s answer about the account in `path`, held until `path` changes.
///
/// Info is the panel that is open by default and the account is two lines near
/// its top, so this ran on every frame of every session on the machine — reading
/// and parsing `~/.claude.json`, which is tens of kilobytes of per-project trust
/// and history, to print one email address. Measured at ~310 us of a ~340 us
/// panel.
///
/// Keyed on the file itself rather than on a clock: signing in or out rewrites
/// it, and the next frame says so.
fn account_from(
    path: &Path,
    read: impl FnOnce() -> Option<cctop_core::quota::Account>,
) -> Option<cctop_core::quota::Account> {
    // A missing file has no stamp, and that is itself the answer: a provider
    // nobody has signed in has nothing to show, and re-reading a file that is
    // not there sixty times a second to learn that is the cost this cache
    // exists to stop. A sign-in creates the file, so the stamp goes from absent
    // to present and is picked up on the next frame like any other edit.
    let stamp = stamp_of(path);
    let mut cache = ACCOUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((seen, account)) = cache.get(path)
        && *seen == stamp
    {
        return account.clone();
    }
    let account = read();
    cache.insert(path.to_path_buf(), (stamp, account.clone()));
    account
}

/// The Account and Org lines for `provider`, if it has an account.
fn account_lines(provider: Provider) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(a) = account(provider) {
        if let Some(email) = a.email {
            lines.push(field("Account", email));
        }
        if let Some(org) = a.organization {
            lines.push(field("Org", org));
        }
    }
    lines
}

/// A file's length and modification time in nanoseconds — what has to change for
/// a cached read of it to be wrong.
type FileStamp = (u64, u128);

/// The last answer each credentials file gave, and the stamp that proved it
/// current — `None` for a file that is not there. See [`account`].
type Accounts =
    LazyLock<Mutex<HashMap<PathBuf, (Option<FileStamp>, Option<cctop_core::quota::Account>)>>>;

static ACCOUNTS: Accounts = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Size and mtime of `path`; `None` for a file that is not there.
///
/// Both, from one `stat`: an editor that rewrites a file in place can leave its
/// length unchanged, and a filesystem with coarse timestamps can put two writes
/// inside one of them. Either alone would leave a file the user has just
/// changed looking unchanged.
fn stamp_of(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((
        meta.len(),
        meta.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    ))
}

fn is_free_model(model: &cctop_core::session::ModelBreakdown) -> bool {
    model.total == 0.0
        && model.tokens.all_input() + model.tokens.output + model.tokens.reasoning_output > 0
}

fn displayed_cost(amount: f64, free: bool) -> String {
    if free {
        "FREE".into()
    } else {
        util::adaptive_usd(amount)
    }
}

fn cost_style(amount: f64, free: bool) -> Style {
    Style::default().fg(if free {
        theme::colors().dimmer
    } else {
        theme::cost_color(amount)
    })
}

/// `LABEL   value`, with labels padded to a shared column.
fn field(name: &str, val: impl Into<String>) -> Line<'static> {
    Line::from(vec![
        label(&format!("{name:<9}")),
        Span::raw(" "),
        value(val),
    ])
}

/// Wall time advances while a local agent is live, including pauses between
/// transcript events. Once it exits, preserve the final activity span.
fn wall_duration_ms(session: &Session, now: DateTime<Utc>) -> Option<i64> {
    let started = util::parse_ts(&session.started_at)?;
    let ended = if session.is_running() {
        now
    } else {
        util::parse_ts(&session.last_active)?
    };
    Some((ended.timestamp_millis() - started.timestamp_millis()).max(0))
}

// ---------------------------------------------------------------------------
// Info
// ---------------------------------------------------------------------------

/// A session's overlap with the other live agents, with the peers already
/// resolved to the names the table shows them under.
///
/// Resolving happens in the caller because only it holds the session list;
/// handing the panel raw keys would make it look every peer up itself and
/// print `claude:8f3a…` when it failed.
pub struct Clash {
    pub level: cctop_core::collide::Overlap,
    pub peers: Vec<String>,
    pub files: Vec<String>,
}

/// Why the agent looks stuck in a loop, and what shows it — see
/// [`cctop_core::stuck`]. Beside the conflict warning, and as loud: both are
/// an agent costing you while looking busy.
fn looping_lines(session: &Session) -> Vec<Line<'static>> {
    let Some(looping) = session.looping() else {
        return Vec::new();
    };
    let mut lines = vec![Line::from(vec![
        label(&format!("{:<9}", "Looping")),
        Span::raw(" "),
        Span::styled(
            format!("⟳ {}", looping.reason),
            Style::default()
                .fg(theme::colors().cost_high)
                .add_modifier(Modifier::BOLD),
        ),
    ])];
    for item in looping.evidence {
        lines.push(Line::from(vec![Span::raw(" ".repeat(11)), dim(item)]));
    }
    lines
}

/// The Info panel's account of who else is on this session's ground.
///
/// The `!` column can only say that something is wrong; this is where it says
/// what and with whom, which is what turns the warning into an action. Files
/// are listed in full rather than counted — "you and cctop-2 have both written
/// src/ui/mod.rs" is the whole message, and a number would send the reader
/// hunting for it.
fn clash_lines(clash: Option<&Clash>) -> Vec<Line<'static>> {
    /// Beyond this the list stops being read and starts being scrolled past.
    const MAX_FILES: usize = 6;

    let Some(clash) = clash else {
        return Vec::new();
    };
    let peers = clash.peers.join(", ");
    let mut lines = match clash.level {
        cctop_core::collide::Overlap::File => vec![Line::from(vec![
            label(&format!("{:<9}", "Conflict")),
            Span::raw(" "),
            Span::styled(
                format!("⚠ also written by {peers}"),
                Style::default()
                    .fg(theme::colors().cost_high)
                    .add_modifier(Modifier::BOLD),
            ),
        ])],
        cctop_core::collide::Overlap::Directory => vec![Line::from(vec![
            label(&format!("{:<9}", "Sharing")),
            Span::raw(" "),
            Span::styled(
                format!("· this repository with {peers}"),
                Style::default().fg(theme::colors().cost_mid),
            ),
        ])],
    };
    for path in clash.files.iter().take(MAX_FILES) {
        lines.push(Line::from(vec![
            Span::raw(" ".repeat(11)),
            dim(util::path_tail(path, 3)),
        ]));
    }
    if clash.files.len() > MAX_FILES {
        lines.push(Line::from(vec![
            Span::raw(" ".repeat(11)),
            dim(format!("+{} more", clash.files.len() - MAX_FILES)),
        ]));
    }
    lines
}

pub fn info(
    session: &Session,
    data: Option<&SessionData>,
    plan: Plan,
    clash: Option<&Clash>,
    via: &str,
) -> Vec<Line<'static>> {
    // A remote row has no extraction behind it and never will — its transcript
    // is on the other machine. Everything below that reads `data` is optional,
    // so it is drawn from an empty one rather than being stuck on "Loading…".
    let empty = SessionData::default();
    let data = match (data, session.remote.is_some()) {
        (Some(data), _) => data,
        (None, true) => &empty,
        (None, false) => return note("Loading…"),
    };
    if let Some(err) = &data.error {
        return vec![
            Line::from(Span::styled(
                "Could not read this session:".to_string(),
                Style::default().fg(theme::colors().cost_high),
            )),
            Line::from(dim(err.clone())),
        ];
    }

    let mut lines = Vec::new();
    let provider_color = provider_color(session);
    let model = if data.last_model.is_empty() {
        session.model.clone()
    } else {
        data.last_model.clone()
    };

    lines.push(Line::from(vec![
        label(&format!("{:<9}", "Type")),
        Span::raw(" "),
        Span::styled(
            session.surface.label(session.provider).to_string(),
            Style::default()
                .fg(provider_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("    "),
        label("Model"),
        Span::raw("   "),
        Span::styled(
            model.clone(),
            Style::default()
                .fg(theme::model_color(&model))
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    lines.push(field("ID", session.session_id.clone()));
    // Above everything else about the row, because it changes what the rest of
    // this panel means: the directory is a path over there, the resume command
    // has to be run over there, and none of the keys act on it from here.
    if let Some(r) = &session.remote {
        lines.push(Line::from(vec![
            label(&format!("{:<9}", "Host")),
            Span::raw(" "),
            Span::styled(
                r.host.clone(),
                Style::default()
                    .fg(theme::colors().accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            dim(format!("read {via}; R opens it there in a tab")),
        ]));
        if let Some(secs) = r.unread_secs {
            lines.push(Line::from(vec![
                label(&format!("{:<9}", "Read")),
                Span::raw(" "),
                Span::styled(
                    format!(
                        "{} ago — {} has not answered since",
                        util::compact_duration(secs as i64 * 1000),
                        r.host
                    ),
                    Style::default().fg(theme::colors().cost_mid),
                ),
            ]));
        }
        // Only when the two differ: a matching version is the expected state
        // and a line saying so on every remote row would be read past, which
        // is the one thing this line cannot afford.
        let local = cctop_core::update::current_version();
        let skew = match &r.skew {
            // Only ssh runs `--update` over there; a sibling reached through
            // its tunnel is told, not offered.
            Some(cctop_core::fleet::Skew::Older(v)) if via == cctop_core::reach::OVER_SSH => Some(
                format!("{v} there, {local} here — Enter offers to update it"),
            ),
            Some(cctop_core::fleet::Skew::Older(v)) => Some(format!(
                "{v} there, {local} here — run cctop --update there"
            )),
            Some(cctop_core::fleet::Skew::Newer(v)) => Some(format!(
                "{v} there, {local} here — this one is behind; cctop --update"
            )),
            _ => None,
        };
        if let Some(text) = skew {
            lines.push(Line::from(vec![
                label(&format!("{:<9}", "cctop")),
                Span::raw(" "),
                Span::styled(text, Style::default().fg(theme::colors().cost_mid)),
            ]));
        }
    }
    if !session.harness.is_empty() {
        lines.push(field("Harness", session.harness.clone()));
    }
    if let Some(t) = &session.title {
        lines.push(field("Title", t.clone()));
    }
    lines.push(field(
        "Dir",
        util::tildify(if session.label_source.is_empty() {
            "unknown"
        } else {
            &session.label_source
        }),
    ));
    // A `_pid_` row's id names the process, not a conversation — showing a
    // `--resume` command for it would prescribe a flag that finds nothing.
    let cmd = match session.provider {
        _ if session.process_only() => "no transcript — there is nothing to resume".to_string(),
        Provider::Claude => format!("claude --resume {}", session.session_id),
        Provider::Codex => format!("codex resume {}", session.session_id),
        Provider::Cursor => "Open from Cursor history".to_string(),
        Provider::Devin => "Open from Devin history".to_string(),
        Provider::Gemini => "gemini, then /chat resume".to_string(),
        Provider::OpenCode => format!("opencode --session {}", session.session_id),
        Provider::Pi => format!("pi --session {}", session.session_id),
        Provider::Vibe => format!("vibe --resume {}", session.session_id),
        Provider::Windsurf => "Open from Windsurf history".to_string(),
        Provider::Antigravity => format!("agy --conversation {}", session.session_id),
    };
    lines.push(field("Cmd", cmd));
    lines.push(field("Plan", plan.as_str()));
    lines.extend(clash_lines(clash));
    lines.extend(looping_lines(session));
    if let Some(effort) = &data.reasoning_effort {
        lines.push(field("Effort", effort.clone()));
    }
    if data.tokens.reasoning_output > 0 {
        lines.push(field(
            "Reasoning",
            format!("{} tokens", util::with_commas(data.tokens.reasoning_output)),
        ));
    }

    // Whose session this is, when it is not the reader's — and the reason the
    // account below is then left off: those credentials are this user's, and
    // another user's session is signed in as somebody else. Another machine's
    // session is the same case: the account is read from this machine's
    // `~/.claude.json`, and the far side may be signed in as anyone.
    if let Some(owner) = &session.owner {
        lines.push(field("User", owner.clone()));
    }
    if session.owner.is_none() && session.remote.is_none() {
        for line in account_lines(session.provider) {
            lines.push(line);
        }
    }

    if let Some(started) = util::parse_ts(&session.started_at) {
        lines.push(field(
            "Started",
            started
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string(),
        ));
    }
    // API time is what the model actually spent working; wall time includes
    // every pause while the user was reading or typing.
    if data.metrics.api_duration_ms > 0 {
        lines.push(field(
            "API",
            util::long_duration(data.metrics.api_duration_ms as i64),
        ));
    }
    if let Some(wall_ms) = wall_duration_ms(session, Utc::now()) {
        lines.push(field("Wall", util::long_duration(wall_ms)));
    }

    let m = &data.metrics;
    // Only when there is something to say. The `ERR%` column carries the rate;
    // this carries the two numbers behind it, because "8%" of what is the first
    // thing anyone asks of a rate.
    if m.tool_errors > 0 {
        let rate = session.error_rate().unwrap_or(0.0);
        lines.push(Line::from(vec![
            label(&format!("{:<9}", "Failed")),
            Span::raw(" "),
            Span::styled(
                format!("{} of {} calls", m.tool_errors, m.tool_count),
                Style::default().fg(match rate {
                    r if r >= 0.25 => theme::colors().cost_high,
                    r if r >= 0.10 => theme::colors().cost_mid,
                    _ => theme::colors().dim,
                }),
            ),
            Span::raw("  "),
            dim(format!("{}%", (rate * 100.0).round() as i64)),
        ]));
    }
    if m.lines_added > 0 || m.lines_removed > 0 {
        lines.push(Line::from(vec![
            label(&format!("{:<9}", "Lines")),
            Span::raw(" "),
            Span::styled(
                format!("+{}", util::with_commas(m.lines_added)),
                Style::default().fg(theme::colors().cost_low),
            ),
            Span::raw("  "),
            Span::styled(
                format!("-{}", util::with_commas(m.lines_removed)),
                Style::default().fg(theme::colors().cost_high),
            ),
        ]));
    }

    if let Some(ctx) = &session.context {
        lines.push(Line::default());
        if session.is_compacting() {
            lines.push(Line::from(vec![
                label("Compaction"),
                Span::raw(" "),
                Span::styled(
                    "compacting…".to_string(),
                    Style::default()
                        .fg(theme::colors().cost_high)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        } else if ctx.compacted {
            // The percentage below would be of a window this session compacted
            // away, and nothing has measured what replaced it.
            lines.push(Line::from(vec![
                label("Compaction"),
                Span::raw(" "),
                dim("compacted; no request since"),
            ]));
        } else {
            let compact_at =
                (ctx.max as f64 * *cctop_core::config::COMPACT_THRESHOLD).round() as u64;
            let pct = ctx.percent_to_compact();
            let color = theme::context_color(pct);
            lines.push(Line::from(vec![
                label("Compaction"),
                Span::raw(" "),
                Span::styled(
                    format!("{:>3}%", pct.round() as i64),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                label("used"),
                Span::raw(" "),
                value(util::compact_tokens(ctx.used)),
                Span::raw(" "),
                label("of"),
                Span::raw(" "),
                value(util::compact_tokens(compact_at)),
                Span::raw(" "),
                label("tokens"),
            ]));
            lines.push(Line::from(vec![
                Span::raw("           "),
                bar(pct / 100.0, 40, color),
            ]));
        }
    }

    lines
}

/// A horizontal meter: filled portion in `color`, remainder dimmed.
fn bar(ratio: f64, width: usize, color: ratatui::style::Color) -> Span<'static> {
    let filled = ((ratio.clamp(0.0, 1.0)) * width as f64).round() as usize;
    Span::styled(
        format!("{}{}", "━".repeat(filled), "─".repeat(width - filled)),
        Style::default().fg(color),
    )
}

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

pub fn processes(session: &Session, width: usize) -> Vec<Line<'static>> {
    if session.surface == Surface::DesktopCowork {
        return note("Cowork sessions run in a cloud VM — no local process tree.");
    }
    if session.surface == Surface::Editor && session.provider == Provider::Cursor {
        return note("Cursor uses a shared editor process — no per-session process tree.");
    }
    let Some(pm) = &session.process else {
        return note("Process data is only available for running sessions.");
    };
    if pm.process_list.is_empty() {
        return note("No process data available.");
    }

    let mut procs = pm.process_list.clone();
    procs.sort_by(|a, b| {
        b.cpu
            .partial_cmp(&a.cpu)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let cmd_w = width.saturating_sub(7 + 2 + 6 + 2 + 8 + 2).max(10);
    let mut lines = Vec::new();
    if !pm.command.is_empty() {
        lines.push(Line::from(vec![
            label("Root"),
            Span::raw(" "),
            dim(util::truncate(
                &util::tildify(&pm.command),
                width.saturating_sub(6),
            )),
        ]));
    }
    lines.push(Line::from(Span::styled(
        format!("{:>7}  {:>6}  {:>8}  {}", "PID", "CPU%", "MEM", "COMMAND"),
        theme::header(),
    )));

    for p in procs {
        // A recently-exited child is shown greyed rather than vanishing, so a
        // burst of short-lived tool subprocesses doesn't make the list flicker.
        let base = if p.ghost {
            Style::default().fg(theme::colors().dim)
        } else if p.is_root {
            theme::value()
        } else {
            Style::default().fg(theme::gray(250))
        };
        let cpu_style = if p.ghost {
            base
        } else {
            Style::default().fg(theme::cpu_color(p.cpu))
        };

        let argv0 = p.args.split(' ').next().unwrap_or("");
        let name = argv0.rsplit('/').next().unwrap_or(argv0);
        let rest = p.args[argv0.len()..].trim_start();
        let cmd = if rest.is_empty() {
            name.to_string()
        } else {
            format!("{name} {rest}")
        };

        lines.push(Line::from(vec![
            Span::styled(format!("{:>7}", p.pid), base),
            Span::raw("  "),
            Span::styled(format!("{:>5.1}%", p.cpu), cpu_style),
            Span::raw("  "),
            Span::styled(format!("{:>8}", util::compact_bytes(p.memory)), base),
            Span::raw("  "),
            Span::styled(util::truncate(&cmd, cmd_w), base),
        ]));
    }
    lines
}

// ---------------------------------------------------------------------------
// Tool activity
// ---------------------------------------------------------------------------

/// Tool names for the sidebar, most-used first, with an "All" entry at index 0.
///
/// Borrowed rather than owned: the names belong to the extraction worker's answer
/// and are drawn and discarded, so a fresh `String` per tool was a per-tool
/// allocation on a panel that is rebuilt every frame.
pub fn tool_tabs(data: &SessionData) -> Vec<(&str, u64)> {
    let mut tools: Vec<(&str, u64)> = data
        .metrics
        .tools
        .iter()
        .map(|(k, v)| (k.as_str(), *v))
        .collect();
    tools.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let mut out = vec![("All", data.metrics.tool_count)];
    out.extend(tools);
    out
}

/// Invocation rows for the selected tool tab, oldest first.
/// Stable identity for one invocation, so an expanded row survives the log
/// growing beneath it. Row indices shift as new entries arrive; ids don't.
pub fn detail_key(d: &cctop_core::session::ToolDetail) -> String {
    d.id.clone().unwrap_or_else(|| format!("{}|{}", d.ts, d.d))
}

/// The hue a session's harness is drawn in — the Summary's provider line, and
/// the agent's name over each of its turns in the conversation reader.
pub(super) fn provider_color(session: &Session) -> ratatui::style::Color {
    match session.surface {
        Surface::DesktopCowork => theme::colors().desktop_cowork,
        Surface::DesktopCode => theme::colors().desktop_code,
        Surface::Editor => theme::colors().cursor,
        Surface::Cli => match session.provider {
            Provider::Claude => theme::colors().claude,
            Provider::Codex => theme::colors().openai,
            Provider::Cursor => theme::colors().cursor,
            Provider::Devin => theme::colors().claude,
            // Both Google's; a colour of its own can come when it is asked for.
            Provider::Gemini | Provider::Antigravity => theme::colors().gemini,
            Provider::OpenCode => theme::colors().opencode,
            Provider::Pi => theme::colors().pi,
            Provider::Vibe => theme::colors().vibe,
            Provider::Windsurf => theme::colors().windsurf,
        },
    }
}

/// Rendered rows plus, for each rendered line, the invocation it belongs to.
///
/// The caller needs that mapping to turn a mouse click on a screen row back into
/// the entry under it, since wrapped and diff lines make the relationship
/// non-uniform.
pub fn tool_activity(
    data: &SessionData,
    tab: usize,
    live_since: Option<&str>,
    show_diff: bool,
    expanded: Option<&str>,
    width: usize,
) -> (Vec<Line<'static>>, Vec<Option<String>>) {
    let tabs = tool_tabs(data);
    let bare = |lines: Vec<Line<'static>>| {
        let owners = vec![None; lines.len()];
        (lines, owners)
    };
    if data.metrics.tool_count == 0 {
        return bare(note("No tool invocations."));
    }
    let Some((name, _)) = tabs.get(tab) else {
        return bare(note("No tool selected."));
    };
    let all = tab == 0;

    // The tool name rides along borrowed: it is one string for a whole tool's
    // rows, and it was copied onto every one of them — a session with a few
    // hundred invocations paid a few hundred allocations per frame to label them.
    let mut rows: Vec<(&str, &cctop_core::session::ToolDetail)> = Vec::new();
    for (tool, details) in &data.metrics.tool_details {
        if !all && tool.as_str() != *name {
            continue;
        }
        rows.extend(details.iter().map(|d| (tool.as_str(), d)));
    }
    if let Some(since) = live_since {
        rows.retain(|(_, d)| d.ts.as_str() >= since);
    }
    rows.sort_by(|a, b| a.1.ts.cmp(&b.1.ts));

    if rows.is_empty() {
        return bare(note(if live_since.is_some() {
            "No invocations since cctop started."
        } else {
            "No invocations recorded."
        }));
    }

    let mut out = Vec::with_capacity(rows.len());
    let mut owners: Vec<Option<String>> = Vec::with_capacity(rows.len());
    for (tool, d) in rows {
        let key = detail_key(d);
        let is_open = expanded == Some(key.as_str());
        let ts = util::parse_ts(&d.ts)
            .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
            .unwrap_or_else(|| "     ".into());
        // The gap after the timestamp doubles as a failure marker, so a failed
        // call is legible without relying on the background colour alone — and
        // the row's width is unchanged either way.
        let mut spans = vec![
            dim(ts),
            if d.failed {
                Span::styled("✗", Style::default().fg(theme::colors().cost_high))
            } else {
                Span::raw(" ")
            },
        ];
        let mut used = 6;

        // Who made the call: the main session, or one of its subagents. Subagent
        // activity is interleaved into the same log, so without a marker there
        // is no way to tell an agent's edits from the parent's.
        let origin_tag = match &d.origin {
            None => "main".to_string(),
            Some(agent) => {
                let short = agent.strip_prefix("agent-").unwrap_or(agent);
                // Six characters, not six bytes: the name is a transcript file
                // stem read with `to_string_lossy`, so it can hold anything, and
                // a byte split inside a multi-byte character panics the frame.
                format!("↳{}", short.chars().take(6).collect::<String>())
            }
        };
        let origin_style = if d.origin.is_some() {
            Style::default().fg(theme::colors().desktop_code)
        } else {
            Style::default().fg(theme::colors().dimmer)
        };
        used += 8;
        spans.push(Span::styled(format!("{origin_tag:<7} "), origin_style));

        if all {
            let pretty = util::pretty_mcp_name(tool);
            used += pretty.chars().count() + 1;
            spans.push(Span::styled(
                format!("{pretty} "),
                Style::default().fg(theme::tool_color(tool)),
            ));
        }

        // Right-hand metrics are built first so the detail column can claim
        // exactly the width they leave behind.
        let mut trailing: Vec<Span<'static>> = Vec::new();
        if let Some(delta) = &d.delta {
            trailing.push(Span::styled(
                format!(" +{}", delta.added),
                Style::default().fg(theme::colors().cost_low),
            ));
            trailing.push(Span::styled(
                format!(" -{}", delta.removed),
                Style::default().fg(theme::colors().cost_high),
            ));
        }
        if let Some(ms) = d.dur_ms {
            trailing.push(Span::styled(
                format!(" {:>7}", fmt_millis(ms)),
                theme::dim(),
            ));
        }
        if d.tokens_in > 0 || d.tokens_out > 0 {
            // `shared` marks a turn that issued several calls: the counts below
            // belong to the whole turn, not to this call alone.
            let mark = if d.shared > 1 { "*" } else { " " };
            trailing.push(Span::styled(
                format!(
                    "{mark}↓{:>6} ↑{:>5}",
                    util::compact_tokens(d.tokens_in),
                    util::compact_tokens(d.tokens_out)
                ),
                Style::default().fg(theme::colors().dim),
            ));
        }
        let trailing_w: usize = trailing.iter().map(|sp| sp.content.chars().count()).sum();

        // A command can carry escape codes of its own; in a one-line cell they
        // could only be litter.
        let text = util::tildify(&super::ansi::strip(&d.d));
        let detail_w = width.saturating_sub(used + trailing_w).max(8);
        spans.push(value(util::pad(&text, detail_w, false)));
        spans.extend(trailing);
        let row_style = if d.failed {
            theme::failed()
        } else {
            Style::default()
        };
        out.push(Line::from(spans).style(row_style));
        owners.push(Some(key.clone()));

        // Expanded: show the untruncated argument, wrapped.
        if is_open {
            let full = d.full.as_deref().unwrap_or(&d.d);
            let ink = Style::default().fg(theme::gray(252));
            for line in super::ansi::wrapped(full, ink, width.saturating_sub(2), "        ") {
                out.push(line.style(row_style));
                owners.push(Some(key.clone()));
            }
        }

        if show_diff && let Some(delta) = &d.delta {
            for hunk in &delta.hunks {
                let style = match hunk.chars().next() {
                    Some('+') => Style::default().fg(theme::colors().cost_low),
                    Some('-') => Style::default().fg(theme::colors().cost_high),
                    _ => Style::default().fg(theme::colors().dimmer),
                };
                out.push(Line::from(vec![
                    Span::raw("        "),
                    Span::styled(util::truncate(hunk, width.saturating_sub(9)), style),
                ]));
                owners.push(Some(key.clone()));
            }
        }
    }
    (out, owners)
}

/// Sub-second durations read better in milliseconds than as `0s`.
fn fmt_millis(ms: i64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        util::compact_duration(ms)
    }
}

// ---------------------------------------------------------------------------
// Subagents
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubagentSort {
    Last,
    Type,
    Model,
    Description,
    Cost,
    Tools,
    Context,
    Duration,
}

impl SubagentSort {
    pub fn key(&self) -> &'static str {
        match self {
            SubagentSort::Last => "last",
            SubagentSort::Type => "type",
            SubagentSort::Model => "model",
            SubagentSort::Description => "desc",
            SubagentSort::Cost => "cost",
            SubagentSort::Tools => "tools",
            SubagentSort::Context => "ctx",
            SubagentSort::Duration => "dur",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "type" => SubagentSort::Type,
            "model" => SubagentSort::Model,
            "desc" => SubagentSort::Description,
            "cost" => SubagentSort::Cost,
            "tools" => SubagentSort::Tools,
            "ctx" => SubagentSort::Context,
            "dur" => SubagentSort::Duration,
            _ => SubagentSort::Last,
        }
    }
}

/// Which of two subagents the panel draws first.
///
/// Out of the sort rather than in it, because the panel does not own the list it
/// draws: it orders the extraction worker's answer in place of copying it, and
/// one answer to "which of these two" is worth more than a second one that could
/// drift from the first.
///
/// The id breaks every tie, so the order does not depend on the order the
/// transcripts were read in — two agents that spent the same and finished at the
/// same instant keep the same rows between refreshes.
fn subagent_cmp(a: &Subagent, b: &Subagent, sort: SubagentSort, asc: bool) -> Ordering {
    let num = |x: f64, y: f64| x.partial_cmp(&y).unwrap_or(Ordering::Equal);
    let ord = match sort {
        // Newest-first reads as "ascending" for an age column, the way the
        // table's own sort reads it (`columns::compare`); an agent with no
        // timestamp is the oldest one there is.
        SubagentSort::Last => b
            .last_active
            .as_deref()
            .unwrap_or_default()
            .cmp(a.last_active.as_deref().unwrap_or_default()),
        SubagentSort::Type => a.agent_type.cmp(&b.agent_type),
        SubagentSort::Model => a.model.cmp(&b.model),
        SubagentSort::Description => a.description.cmp(&b.description),
        // A ghost's transcript was purged, so what it cost is unknown rather
        // than zero; unknown sorts below every priced agent the way a bundled
        // session sorts below a priced one in the table.
        SubagentSort::Cost => num(
            if a.ghost { -1.0 } else { a.cost },
            if b.ghost { -1.0 } else { b.cost },
        ),
        SubagentSort::Tools => a.tool_count.cmp(&b.tool_count),
        SubagentSort::Context => {
            let r = |s: &Subagent| s.context.map(|c| c.percent_to_compact()).unwrap_or(-1.0);
            num(r(a), r(b))
        }
        SubagentSort::Duration => a.duration_ms.cmp(&b.duration_ms),
    }
    .then_with(|| a.agent_id.cmp(&b.agent_id));
    if asc { ord } else { ord.reverse() }
}

/// The fixed columns of the Subagents panel, before the description: the
/// widths the header line and the rows agree on. The description takes
/// whatever is left.
const SUBAGENT_FIXED_W: usize = 6 + 2 + 2 + 12 + 1 + 12 + 1 + 8 + 1 + 6 + 1 + 5 + 1 + 7;

/// The panel's sortable header cells as `(start, end, sort)` spans in
/// panel-relative columns — or what still fits when the panel is narrower
/// than the fixed columns.
///
/// One source of truth for the header geometry: `subagents()` lays the labels
/// out with the same widths, and `render.rs` records these spans for mouse
/// hit-testing, so a click on a column's label reaches that column's sort the
/// way a click on the table's header does. Each end is the next label's
/// start, so the gap between cells is a hit too.
pub fn subagent_header_spans(width: usize) -> Vec<(usize, usize, SubagentSort)> {
    let desc_w = width.saturating_sub(SUBAGENT_FIXED_W).max(10);
    [
        (SubagentSort::Last, 0, 9),
        (SubagentSort::Type, 9, 22),
        (SubagentSort::Model, 22, 35),
        (SubagentSort::Description, 35, 36 + desc_w),
        (SubagentSort::Cost, 36 + desc_w, 45 + desc_w),
        (SubagentSort::Tools, 45 + desc_w, 52 + desc_w),
        (SubagentSort::Context, 52 + desc_w, 58 + desc_w),
        (SubagentSort::Duration, 58 + desc_w, 65 + desc_w),
    ]
    .into_iter()
    .filter_map(|(col, a, b)| {
        let a = a.min(width);
        let b = b.min(width);
        (a < b).then_some((a, b, col))
    })
    .collect()
}

pub fn subagents(
    data: Option<&SessionData>,
    cost_available: bool,
    sort: SubagentSort,
    asc: bool,
    width: usize,
) -> Vec<Line<'static>> {
    let Some(data) = data else {
        return note("Loading…");
    };
    if data.subagents.is_empty() {
        return note("No subagents.");
    }
    // Ordered as indices into the list rather than as a copy of it: `data` is the
    // extraction worker's answer, borrowed for the length of this frame, and every
    // `Subagent` carries eight strings — so sorting it meant deep-copying the
    // whole list once a frame, to arrange rows. Sorting indices is stable in the
    // same way a stable sort is, so the rows are the same rows in the same order.
    let mut order: Vec<usize> = (0..data.subagents.len()).collect();
    order.sort_by(|&a, &b| subagent_cmp(&data.subagents[a], &data.subagents[b], sort, asc));

    let desc_w = width.saturating_sub(SUBAGENT_FIXED_W).max(10);

    // The arrow names the sorted column the way the table's header draws it,
    // so the panel reads the same as the table it is mirroring.
    let arrow = |c: SubagentSort| match (c == sort, asc) {
        (true, true) => "▲",
        (true, false) => "▼",
        _ => "",
    };
    let lab = |c: SubagentSort, name: &str| format!("{name}{}", arrow(c));
    let mut lines = vec![Line::from(Span::styled(
        format!(
            "{:<6}   {:<12} {:<12} {:<desc_w$} {:>8} {:>6} {:>5} {:>7}",
            lab(SubagentSort::Last, "LAST"),
            lab(SubagentSort::Type, "TYPE"),
            lab(SubagentSort::Model, "MODEL"),
            lab(SubagentSort::Description, "DESC"),
            lab(SubagentSort::Cost, "COST"),
            lab(SubagentSort::Tools, "TOOLS"),
            lab(SubagentSort::Context, "CTX"),
            lab(SubagentSort::Duration, "TIME"),
        ),
        theme::header(),
    ))];

    let now = chrono::Utc::now();
    for sa in order.iter().map(|&i| &data.subagents[i]) {
        let running = sa.status == SubagentStatus::Running;
        // A ghost's transcript was purged, so its per-agent metrics are gone;
        // showing zeros would read as "did nothing" rather than "unknown".
        let (icon, icon_color) = if sa.ghost {
            ("◌", theme::colors().dim)
        } else if running {
            ("●", theme::colors().cost_low)
        } else {
            ("○", theme::colors().dim)
        };
        let row_style = if sa.ghost {
            Style::default().fg(theme::colors().dim)
        } else if running {
            theme::value()
        } else {
            Style::default().fg(theme::gray(250))
        };

        let last = sa
            .last_active
            .as_deref()
            .or(sa.started_at.as_deref())
            .map(|t| util::relative_age(t, &now))
            .unwrap_or_else(|| "—".into());
        let unknown = |s: String| if sa.ghost { "—".to_string() } else { s };
        // A harness that records no cost gives its subagents none either, and
        // their 0.0 is that absence, not a free run.
        let cost = match cost_available {
            true => unknown(util::compact_usd(sa.cost)),
            false => "—".to_string(),
        };
        let tools = unknown(sa.tool_count.to_string());
        let time = unknown(util::compact_duration(sa.duration_ms));
        let ctx = match (sa.ghost, sa.context) {
            (false, Some(c)) => format!("{}%", c.percent_to_compact().round() as i64),
            _ => "—".into(),
        };

        lines.push(Line::from(vec![
            Span::styled(format!("{last:<6}"), row_style),
            Span::raw(" "),
            Span::styled(icon.to_string(), Style::default().fg(icon_color)),
            Span::raw(" "),
            Span::styled(
                util::pad(&sa.agent_type, 12, false),
                // A ghost's kind is metadata that outlived its transcript;
                // like its other cells it stays dim rather than wearing a hue
                // that would read as measured.
                if sa.ghost {
                    row_style
                } else {
                    Style::default().fg(theme::subagent_color(&sa.agent_type))
                },
            ),
            Span::raw(" "),
            Span::styled(
                util::pad(&util::short_model(&sa.model), 12, false),
                if sa.ghost {
                    row_style
                } else {
                    Style::default().fg(theme::model_color(&sa.model))
                },
            ),
            Span::raw(" "),
            Span::styled(util::pad(&sa.description, desc_w, false), row_style),
            Span::raw(" "),
            Span::styled(
                format!("{cost:>8}"),
                if sa.ghost {
                    row_style
                } else {
                    Style::default().fg(theme::cost_color(sa.cost))
                },
            ),
            Span::raw(" "),
            Span::styled(format!("{tools:>6}"), row_style),
            Span::raw(" "),
            Span::styled(format!("{ctx:>5}"), row_style),
            Span::raw(" "),
            Span::styled(format!("{time:>7}"), row_style),
        ]));
    }
    lines
}

// ---------------------------------------------------------------------------
// Cost
// ---------------------------------------------------------------------------

/// Why a row has no cost, in its own harness's terms: Devin records tokens and
/// shows them elsewhere, so only the dollars are missing there.
fn no_cost_note(provider: Provider) -> String {
    let what = match provider.records_token_usage() {
        true => "cost",
        false => "cost or token usage",
    };
    format!("{} records no {what}.", provider.display_name())
}

pub fn cost(session: &Session, data: Option<&SessionData>, plan: Plan) -> Vec<Line<'static>> {
    let Some(data) = data else {
        return note("Loading…");
    };
    let included = plan.includes(session.provider);
    let mut lines = Vec::new();

    if !session.cost_available {
        return note(&no_cost_note(session.provider));
    }

    if included && !session.cost_is_free {
        lines.push(Line::from(vec![
            label("Total cost"),
            Span::raw("  "),
            dim("included in plan"),
        ]));
        lines.push(Line::default());
        lines.push(Line::from(dim(format!(
            "Retail-equivalent: {}",
            util::compact_usd(data.costs.total)
        ))));
        return lines;
    }

    lines.push(Line::from(vec![
        label("Total cost"),
        Span::raw("  "),
        Span::styled(
            displayed_cost(data.costs.total, session.cost_is_free),
            cost_style(data.costs.total, session.cost_is_free).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(dim(
        "estimate: tokens × published per-token rates",
    )));
    lines.push(Line::default());

    // Spend windows: the days are calendar days, the hour is rolling. A clock
    // hour empties at every `:00`, so work finished at 23:47 read as $0.00 by
    // 00:02 — "today" can afford that reset, since a day is what it means, but
    // an hour that forgets fifteen minutes ago reads as broken.
    let now = chrono::Utc::now();
    let midnight = util::local_midnight_today();
    let today = util::local_date_key(&midnight);
    let week = util::local_date_key(&(midnight - chrono::Duration::days(6)));
    let month = util::local_date_key(&(midnight - chrono::Duration::days(29)));

    let sum_day = |from: &str| -> f64 {
        data.costs_by_day
            .iter()
            .filter(|(d, _)| d.as_str() >= from)
            .map(|(_, m)| m.values().sum::<f64>())
            .sum()
    };
    let hour_cost = data.cost_last_hour(&now);

    for (name, amount) in [
        ("last 60 min", hour_cost),
        ("today", sum_day(&today)),
        ("7 days", sum_day(&week)),
        ("30 days", sum_day(&month)),
    ] {
        lines.push(Line::from(vec![
            label(&format!("  {name:<11}")),
            Span::styled(
                format!("{:>10}", displayed_cost(amount, session.cost_is_free)),
                cost_style(amount, session.cost_is_free),
            ),
        ]));
    }

    // Per-model breakdown.
    for mb in &data.model_breakdown {
        let free_model = is_free_model(mb);
        lines.push(Line::default());
        lines.push(Line::from(vec![
            value(mb.model.clone()),
            Span::raw("  "),
            Span::styled(
                displayed_cost(mb.total, free_model),
                cost_style(mb.total, free_model),
            ),
        ]));
        let rows: [(&str, u64, f64); 5] = [
            ("in", mb.tokens.input, mb.costs.input),
            ("out", mb.tokens.output, mb.costs.output),
            (
                "cache↓",
                mb.tokens.cache_read + mb.tokens.cached_input,
                mb.costs.cache_read + mb.costs.cached_input,
            ),
            (
                "cache↑",
                mb.tokens.cache_write_5m + mb.tokens.cache_write_1h,
                mb.costs.cache_write_5m + mb.costs.cache_write_1h,
            ),
            ("reasoning", mb.tokens.reasoning_output, 0.0),
        ];
        for (name, tokens, amount) in rows {
            if tokens == 0 {
                continue;
            }
            lines.push(Line::from(vec![
                label(&format!("  {name:<9}")),
                value(format!("{:>8}", util::compact_tokens(tokens))),
                Span::raw("  "),
                Span::styled(
                    format!("{:>10}", displayed_cost(amount, free_model)),
                    cost_style(amount, free_model),
                ),
            ]));
        }
    }

    if let Some(r) = &data.rates {
        lines.push(Line::default());
        lines.push(Line::from(dim(format!(
            "rates per 1M tokens — in ${:.2}  cached ${:.3}  out ${:.2}",
            r.input, r.cached_input, r.output
        ))));
    }

    lines
}

// ---------------------------------------------------------------------------
// Context breakdown
// ---------------------------------------------------------------------------

/// One category of what the window holds.
struct Slice {
    name: &'static str,
    tokens: u64,
    color: ratatui::style::Color,
    /// What the bar and the legend swatch are drawn with. Solid for everything
    /// the window holds; the free remainder is shaded so that "nothing is here
    /// yet" does not read as one more category.
    fill: char,
}

impl Slice {
    fn held(name: &'static str, tokens: u64, color: ratatui::style::Color) -> Self {
        Slice {
            name,
            tokens,
            color,
            fill: '█',
        }
    }
}

/// What the context window is filled with, largest share first.
///
/// The panel's job is to be believed, so it never pretends the parts add up.
/// `Startup` is measured and the other categories are estimated from transcript
/// characters, and whatever the two together fail to reach gets its own share
/// instead of being spread over the categories that happen to be measurable.
///
/// The shares are drawn as one stacked bar rather than as a bar apiece: the
/// question the panel answers is what proportion of a *single* window each
/// category holds, and separate bars make that a comparison between rows instead
/// of something the eye reads off at once. It also leaves room for the window's
/// unused remainder, which is the part a bar-per-row cannot show at all.
///
/// Given the height, that bar grows into a block map — the same bar folded into
/// rows, read left to right and top to bottom, so each cell stands for a fixed
/// slice of the window the way a memory map's cells stand for pages. It replaces
/// the one-row bar rather than sitting beside it or behind a key, because it
/// *is* the bar at a finer grain: a single row of eighty cells spends 2.5K of a
/// 200K window per cell, which is how a 1K category used to vanish, while four
/// rows spend 625 tokens and show it. A toggle would put the better view one
/// keypress away from the people who never press it, and a second copy above
/// the list would say the same thing twice. On a panel too short to spare the
/// rows it folds back to the single bar, since the legend underneath is the
/// part that carries the numbers.
pub fn context(
    session: &Session,
    data: Option<&SessionData>,
    width: usize,
    height: usize,
) -> Vec<Line<'static>> {
    let Some(data) = data else {
        return note("Loading…");
    };
    let Some(b) = data.context_breakdown else {
        return note("This transcript reports no per-request usage — nothing to break down.");
    };

    let palette = theme::colors();
    let mut slices = vec![
        // Named for what it holds rather than "system prompt", because after a
        // compaction the summary is folded into the same number.
        Slice::held("Startup", b.startup, palette.panel_title),
        Slice::held("Tool output", b.tool_output, palette.accent),
        Slice::held("Tool input", b.tool_input, palette.chart_hues[0]),
        Slice::held("Attachments", b.attachments, palette.name_hue),
        Slice::held("Your messages", b.user_text, palette.cost_low),
        Slice::held("Agent messages", b.agent_text, palette.cost_mid),
        Slice::held("Assistant text", b.assistant_text, palette.chart_hues[1]),
    ];
    slices.retain(|s| s.tokens > 0);
    slices.sort_by_key(|s| std::cmp::Reverse(s.tokens));
    // Pinned last wherever it lands by size: it is the leftover, and it belongs
    // against the free remainder rather than in the middle of the measured
    // categories.
    let unaccounted = b.unaccounted();
    if unaccounted > 0 {
        slices.push(Slice::held(
            "Unaccounted",
            unaccounted as u64,
            theme::colors().dim,
        ));
    }
    // What is still free, so the bar is the whole window rather than only the
    // part already spent — which is what makes the used portion's length mean
    // something at a glance.
    let free = session
        .context
        .map(|ctx| ctx.max.saturating_sub(b.total))
        .unwrap_or(0);
    if free > 0 {
        slices.push(Slice {
            name: "Free",
            tokens: free,
            color: theme::colors().dimmer,
            fill: '░',
        });
    }

    let rows = map_rows(height);
    let cells = width.max(1) * rows;
    let compaction = compaction_cell(session, &slices, b.superseded, cells);
    let mut lines = vec![context_header(session, &b)];
    lines.push(Line::default());
    lines.extend(block_map(&slices, compaction, width, rows));
    lines.push(Line::default());
    lines.extend(legend(&slices, width));
    lines.push(Line::default());
    let scale = slices.iter().map(|s| s.tokens).sum::<u64>();
    lines.extend(context_footnotes(
        &b,
        unaccounted,
        compaction.is_some(),
        (rows > 1).then(|| scale / cells as u64),
        width,
    ));
    lines.extend(context_timeline(session, data, width));
    lines
}

/// The window across every request the session made, under the bar that shows
/// what it currently holds.
///
/// The bar answers "what is in there"; this answers "how did it get that full",
/// which is the question that changes what anyone does next. A window that
/// climbed evenly is a conversation that grew and will keep growing. One that
/// stepped is a handful of large tool results, and the same call will do it
/// again. A sawtooth is a session living on compactions, paying to rebuild its
/// context over and over.
fn context_timeline(session: &Session, data: &SessionData, width: usize) -> Vec<Line<'static>> {
    // Two points is a line between two measurements, which says nothing a
    // reader could not get from the header. Below that there is no shape.
    if data.context_series.len() < 3 || width < 24 {
        return Vec::new();
    }
    let values: Vec<f64> = data
        .context_series
        .iter()
        .map(|p| p.window as f64)
        .collect();
    // Scaled to the window rather than to the tallest point, so the chart's
    // height means the same thing as the bar above it: how full, not how much
    // taller than the rest of this session.
    let max = session
        .context
        .map(|c| c.max as f64)
        .filter(|m| *m > 0.0)
        .unwrap_or_else(|| values.iter().cloned().fold(1.0, f64::max));

    // The counted total, not the markers in the series: that is decimated once
    // it passes its cap, and a chart that lost a marker would under-report the
    // one thing it is being read for.
    let compactions = data.compactions as usize;
    let peak = values.iter().cloned().fold(0.0, f64::max);

    let mut lines = vec![
        Line::default(),
        Line::from(vec![
            label("How it filled  "),
            dim(format!("{} requests", data.context_series.len())),
            dim("   peak "),
            value(cctop_core::util::compact_tokens(peak as u64)),
            match compactions {
                0 => dim(String::new()),
                // Named on the chart because they are the only drops in it: a
                // fall with no compaction behind it would be a measurement
                // error, and telling the two apart matters.
                n => dim(format!("   {}", util::plural(n, "compaction"))),
            },
        ]),
    ];
    lines.extend(crate::spark::line_chart(
        &values,
        width,
        5,
        max,
        theme::Gradient::Accent,
        None,
    ));
    lines.extend(thrash_note(session, compactions));
    lines
}

/// What a session living on compactions is paying for, spelled out.
///
/// The sawtooth is visible in the chart above, but only to someone who already
/// knows what it means. A cadence is not: three compactions over two days is a
/// long conversation, three in twenty minutes is a session that will spend the
/// rest of the day rebuilding a window it keeps refilling, and the chart draws
/// those identically.
fn thrash_note(session: &Session, compactions: usize) -> Vec<Line<'static>> {
    /// Below this there is no cadence yet, only a long conversation.
    const MIN_COMPACTIONS: usize = 3;

    if compactions < MIN_COMPACTIONS {
        return Vec::new();
    }
    let (Some(start), Some(end)) = (
        util::parse_ts(&session.started_at),
        util::parse_ts(&session.last_active),
    ) else {
        return Vec::new();
    };
    let span_ms = (end.timestamp_millis() - start.timestamp_millis()).max(0);
    let every = span_ms / compactions as i64;
    if every <= 0 {
        return Vec::new();
    }
    vec![Line::from(vec![
        Span::styled(
            format!(
                "↺ one compaction every {}",
                cctop_core::util::compact_duration(every)
            ),
            Style::default().fg(theme::colors().cost_mid),
        ),
        dim(" — each one re-sends the conversation as a summary the model has to read again"),
    ])]
}

/// Which bar cell the auto-compact threshold falls on, when it is still ahead.
///
/// Marking it turns the free remainder into two readable parts: the room that is
/// genuinely usable, and the tail past the threshold that the harness will
/// reclaim before it is ever reached. `None` once the threshold is behind — the
/// header already says so in red, and a marker there would erase a category.
fn compaction_cell(
    session: &Session,
    slices: &[Slice],
    superseded: bool,
    cells: usize,
) -> Option<usize> {
    let ctx = session.context?;
    let scale = slices.iter().map(|s| s.tokens).sum::<u64>();
    // Nothing to point at once the compaction has happened: the bar is a window
    // that has already been reclaimed, and a threshold ahead of it is a claim
    // about a window nobody has measured.
    if scale == 0 || superseded {
        return None;
    }
    let compact_at = ctx.max as f64 * *cctop_core::config::COMPACT_THRESHOLD;
    let cell = (compact_at / scale as f64 * cells as f64).round() as usize;
    // Only inside the free tail: elsewhere it would overwrite something held.
    let held: u64 = slices
        .iter()
        .filter(|s| s.name != "Free")
        .map(|s| s.tokens)
        .sum();
    let free_starts = (held as f64 / scale as f64 * cells as f64).round() as usize;
    (cell > free_starts && cell < cells).then_some(cell)
}

/// Window size, how full it is, and how much is left before auto-compaction.
///
/// Headroom in tokens rather than only a percentage: "how much can I still say"
/// is the decision this panel is consulted for, and a share of a window whose
/// size varies by model does not answer it. The gauge rides on the same line
/// because fullness is the one thing here worth seeing without reading.
fn context_header(session: &Session, b: &cctop_core::session::ContextBreakdown) -> Line<'static> {
    let mut spans = vec![
        label("Window"),
        Span::raw("  "),
        value(util::compact_tokens(b.total)),
    ];
    let Some(ctx) = session.context else {
        spans.push(Span::raw(" "));
        spans.push(dim("in the live conversation"));
        return Line::from(spans);
    };

    spans.push(dim(format!(" of {}", util::compact_tokens(ctx.max))));
    // Headroom is the one thing that cannot be stated across a compaction: the
    // window below is the one that was compacted away, so how much is "left" in
    // the one replacing it is not known until its first request lands.
    if b.superseded {
        spans.push(Span::raw("   "));
        spans.push(if session.is_compacting() {
            Span::styled(
                "compacting…",
                Style::default()
                    .fg(theme::colors().cost_high)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            dim("as it stood before the last compaction")
        });
        return Line::from(spans);
    }

    let pct = ctx.percent_to_compact();
    let color = theme::context_color(pct);
    let compact_at = (ctx.max as f64 * *cctop_core::config::COMPACT_THRESHOLD).round() as u64;
    // No gauge here: the bar below already shows how full the window is, and a
    // second meter measuring a *different* denominator — share of the threshold
    // rather than of the window — is two answers to one question.
    spans.push(Span::raw("   "));
    spans.push(Span::styled(
        format!("{}%", pct.round() as i64),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ));
    spans.push(dim(" to compaction"));
    spans.push(Span::raw("   "));
    spans.push(value(util::compact_tokens(
        compact_at.saturating_sub(b.total),
    )));
    spans.push(dim(" left"));
    Line::from(spans)
}

/// How many rows the block map gets out of a panel `height` rows tall.
///
/// A quarter of the panel, so the legend and the footnotes that carry the
/// numbers stay on screen beside it; one row is the plain stacked bar, which is
/// what a panel too short to fold it gets.
fn map_rows(height: usize) -> usize {
    (height / 4).clamp(1, 6)
}

/// Every category in the legend's order, filling `rows` rows of the panel
/// left to right and then top to bottom.
///
/// With one row this is the stacked bar, and the threshold is a single `┊`
/// cell. With more, a lone marker cell is lost in the grid, so everything past
/// the threshold is drawn as `·` instead: the room the harness will reclaim
/// before it is ever reached reads as a region, which is what it is.
fn block_map(
    slices: &[Slice],
    compaction: Option<usize>,
    width: usize,
    rows: usize,
) -> Vec<Line<'static>> {
    let width = width.max(1);
    let cells = width * rows.max(1);
    let weights: Vec<u64> = slices.iter().map(|s| s.tokens).collect();

    // Laid out cell by cell so the threshold marker can replace one of them: a
    // marker appended as its own span would push the bar a cell past the panel.
    let mut cell_styles: Vec<(char, ratatui::style::Color)> = slices
        .iter()
        .zip(apportion(&weights, cells))
        .flat_map(|(slice, w)| std::iter::repeat_n((slice.fill, slice.color), w))
        .collect();
    if let Some(at) = compaction {
        let dim = theme::colors().dim;
        match rows {
            0 | 1 => {
                if let Some(cell) = cell_styles.get_mut(at) {
                    *cell = ('┊', dim);
                }
            }
            // `compaction_cell` only ever lands inside the free tail, so
            // everything from it on is free space.
            _ => cell_styles
                .iter_mut()
                .skip(at)
                .for_each(|cell| *cell = ('·', dim)),
        }
    }

    cell_styles.chunks(width).map(styled_run).collect()
}

/// One row of cells as spans, a span per run of one style: a span per cell
/// would allocate a String per column of the panel, on every frame.
fn styled_run(cells: &[(char, ratatui::style::Color)]) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    for &(glyph, color) in cells {
        match spans.last_mut() {
            Some(last) if last.style.fg == Some(color) => last.content.to_mut().push(glyph),
            _ => spans.push(Span::styled(glyph.to_string(), Style::default().fg(color))),
        }
    }
    Line::from(spans)
}

/// Split `cells` across `weights` in proportion, summing to exactly `cells`.
///
/// Largest remainder rather than a rounded share apiece: independent rounding
/// leaves the bar a cell or two short of the panel width, and in a stacked bar
/// that error lands on the boundary between two colours, which is exactly where
/// the eye is already looking.
///
/// Every non-zero weight then gets at least one cell, taken from whichever
/// share is largest at the time, while there are cells enough to go round. A
/// category that is in the window but rounds to nothing would otherwise be in
/// the legend and nowhere on the bar, which reads as the legend being wrong;
/// a cell's worth of overstatement on the smallest share costs the largest one
/// a sliver it will not visibly miss.
pub(super) fn apportion(weights: &[u64], cells: usize) -> Vec<usize> {
    let scale: u64 = weights.iter().sum::<u64>().max(1);
    let exact: Vec<f64> = weights
        .iter()
        .map(|w| *w as f64 / scale as f64 * cells as f64)
        .collect();
    let mut out: Vec<usize> = exact.iter().map(|e| e.floor() as usize).collect();

    let mut spare = cells.saturating_sub(out.iter().sum::<usize>());
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|a, b| {
        let frac = |i: usize| exact[i] - exact[i].floor();
        frac(*b).total_cmp(&frac(*a))
    });
    for i in order {
        if spare == 0 {
            break;
        }
        out[i] += 1;
        spare -= 1;
    }

    for i in 0..weights.len() {
        if weights[i] == 0 || out[i] > 0 {
            continue;
        }
        // A donor must keep a cell of its own, or visibility just moves.
        let donor = (0..out.len())
            .filter(|&j| out[j] > 1)
            .max_by_key(|&j| (out[j], std::cmp::Reverse(j)));
        let Some(donor) = donor else { break };
        out[donor] -= 1;
        out[i] = 1;
    }
    out
}

/// Swatch, name, tokens and share per category, two to a line where it fits.
///
/// Shares are of the whole window, free space included, so a legend entry and
/// its segment in the bar above are always the same length of the same thing.
fn legend(slices: &[Slice], width: usize) -> Vec<Line<'static>> {
    let scale = slices.iter().map(|s| s.tokens).sum::<u64>().max(1);
    // Two columns halve the panel's height for free, but need the room; below
    // that the entries stack rather than truncate.
    let columns = if width >= 64 { 2 } else { 1 };

    let mut lines = Vec::new();
    for row in slices.chunks(columns) {
        let mut spans = Vec::new();
        for (i, slice) in row.iter().enumerate() {
            if i > 0 {
                spans.push(Span::raw("   "));
            }
            let share = slice.tokens as f64 / scale as f64 * 100.0;
            spans.push(Span::styled(
                format!("{} ", slice.fill),
                Style::default().fg(slice.color),
            ));
            spans.push(value(format!("{:<14}", slice.name)));
            spans.push(Span::styled(
                format!("{:>7}", util::compact_tokens(slice.tokens)),
                Style::default().fg(slice.color),
            ));
            spans.push(dim(format!(" {:>3}%", share.round() as i64)));
        }
        lines.push(Line::from(spans));
    }
    lines
}

/// Which numbers were measured and which were guessed.
///
/// The distinction is the point of the panel, so it stays on screen — but as two
/// dim lines under the bar rather than as the three paragraphs it takes to say
/// the same thing in prose.
fn context_footnotes(
    b: &cctop_core::session::ContextBreakdown,
    unaccounted: i64,
    marked: bool,
    per_cell: Option<u64>,
    width: usize,
) -> Vec<Line<'static>> {
    let marker = match (marked, per_cell) {
        (true, None) => " ┊ on the bar is where auto-compaction triggers.",
        (true, Some(_)) => {
            " · on the map is past auto-compaction: room the harness reclaims before it is reached."
        }
        (false, _) => "",
    };
    // The grain, because a cell is only a unit once its size is said.
    let grain = per_cell
        .map(|n| format!(" Each cell is about {} tokens.", util::compact_tokens(n)))
        .unwrap_or_default();
    let startup = if b.after_compaction {
        "Measured: Window, and Startup — this segment's first request (system prompt, tool schemas, CLAUDE.md, skills index, compaction summary), which the transcript cannot split further."
    } else {
        "Measured: Window, and Startup — the first request (system prompt, tool schemas, CLAUDE.md, skills index), which the transcript cannot split further."
    };
    let rest = if unaccounted >= 0 {
        "Estimated from transcript characters: everything else — read as proportions. Unaccounted is thinking (stored stripped), the harness's per-turn reminders, and estimation error."
    } else {
        "Estimated from transcript characters: everything else — read as proportions. Here they overshoot the window, which means the harness has dropped context the transcript still holds."
    };
    // Said outright rather than left to the header: every number in the panel
    // describes a window that no longer exists, and that is not something to
    // infer from a missing threshold marker.
    let superseded = if b.superseded {
        " A compaction has since replaced this window; nothing has measured what took its place."
    } else {
        ""
    };
    [
        startup.to_string(),
        format!("{rest}{marker}{grain}{superseded}"),
    ]
    .iter()
    .flat_map(|note| util::wrap(note, width.max(20)))
    .map(|l| Line::from(dim(l)))
    .collect()
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// How many files the Config tab keeps its reads for.
///
/// One entry per directory a session has been read in, and a machine with years
/// of sessions behind it has one of those per session, so the map is bounded
/// rather than left to grow with every project ever looked at. Overflowing
/// empties it, which costs a re-read of what is on screen and nothing else.
const FILE_HEAD_KEPT: usize = 64;

/// Every file the Config tab has read this run, keyed by path, each with the
/// stamp that proved the read current and the text it produced. See
/// [`stamp_of`], and [`account`] for the same bargain on a file read once.
type FileHeads = LazyLock<Mutex<HashMap<PathBuf, (FileStamp, Arc<str>)>>>;

static FILE_HEADS: FileHeads = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The head of `path`, read once per change rather than once per frame.
///
/// The tab shows two or three of these, up to 32 KB each, and rebuilds the whole
/// panel on every frame it is on screen — sixty times a second inside a tab. The
/// alternative is a fresh 32 KB buffer and a lossy decode of it per file per
/// frame, to draw text that has not changed. Freshness is therefore the file
/// itself rather than a clock: one `stat` a frame, and a read only when the stamp
/// says the answer would differ.
///
/// `Arc` because the panel still copies each line out of the text into a `Span`,
/// and it should not be holding the cache's lock across its own drawing.
fn file_head(path: &Path) -> Option<Arc<str>> {
    let stamp = stamp_of(path)?;
    let mut cache = FILE_HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((seen, text)) = cache.get(path)
        && *seen == stamp
    {
        return Some(text.clone());
    }
    let text: Arc<str> = Arc::from(util::read_head(path, 32 * 1024)?);
    if cache.len() >= FILE_HEAD_KEPT {
        cache.clear();
    }
    cache.insert(path.to_path_buf(), (stamp, text.clone()));
    Some(text)
}

/// Read a file's first `max_lines` lines, prefixed by a header.
fn file_section(path: &Path, display: &str, max_lines: usize) -> Option<Vec<Line<'static>>> {
    let content = file_head(path)?;
    let mut out = vec![Line::from(Span::styled(
        display.to_string(),
        Style::default()
            .fg(theme::colors().border_hi)
            .add_modifier(Modifier::BOLD),
    ))];
    let src: Vec<&str> = content.lines().collect();
    for line in src.iter().take(max_lines) {
        out.push(Line::from(Span::raw(format!(
            "  {}",
            line.replace('\t', "    ")
        ))));
    }
    if src.len() > max_lines {
        out.push(Line::from(dim("  … (truncated)")));
    }
    out.push(Line::default());
    Some(out)
}

fn missing(text: String) -> Line<'static> {
    Line::from(Span::styled(
        text,
        Style::default().fg(theme::colors().dimmer),
    ))
}

/// Instructions, memory, skills, and MCP servers backing this session.
pub fn config(session: &Session) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let cwd = Path::new(&session.label_source);

    match session.provider {
        Provider::Claude => {
            let root = match (session.surface.is_desktop(), &session.mac_meta) {
                (true, Some(m)) => m.session_dir.join(".claude"),
                _ => cctop_core::config::CLAUDE_CONFIG_DIR.clone(),
            };

            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            let global = root.join("CLAUDE.md");
            match file_section(&global, &util::tildify(&global.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", global.display()))),
            }
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("CLAUDE.md"), "./CLAUDE.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./CLAUDE.md not found".into())),
                }
            }

            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&root.join("skills")));

            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            lines.extend(mcp_from_config(
                &root.join("settings.json"),
                "mcpServers",
                "global",
            ));
            if !session.label_source.is_empty() {
                lines.extend(mcp_from_json(&cwd.join(".mcp.json"), "project"));
            }
        }
        Provider::Codex => {
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            let global = cctop_core::config::CODEX_HOME.join("AGENTS.md");
            match file_section(&global, "~/.codex/AGENTS.md", 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing("~/.codex/AGENTS.md not found".into())),
            }
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("AGENTS.md"), "./AGENTS.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./AGENTS.md not found".into())),
                }
            }

            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let toml = cctop_core::config::CODEX_HOME.join("config.toml");
            match file_section(&toml, "~/.codex/config.toml", 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing("~/.codex/config.toml not found".into())),
            }

            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&cctop_core::config::CODEX_HOME.join("skills")));

            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            lines.extend(mcp_from_toml(&toml));
        }
        Provider::Cursor => {
            lines.push(Line::from(Span::styled(
                "── Cursor ──".to_string(),
                theme::title(),
            )));
            // What this session actually has, since the database is found or
            // not, and a chat is in it or not.
            lines.push(Line::from(dim(if !session.model.is_empty() {
                "Model and context come from Cursor's state.vscdb."
            } else if cctop_core::config::cursor_global_dbs().is_empty() {
                "No model or context: Cursor's state.vscdb was not found (set $CURSOR_USER_DIR)."
            } else {
                "No model or context: no matching chat in Cursor's state.vscdb."
            })));
            lines.push(Line::from(dim(
                "Cursor records no tokens or cost for its agent, anywhere.",
            )));
            lines.push(Line::from(dim(format!(
                "Transcript: {}",
                session
                    .data_file
                    .as_ref()
                    .map(|p| util::tildify(&p.to_string_lossy()))
                    .unwrap_or_else(|| "unknown".into())
            ))));
        }
        Provider::OpenCode => {
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("AGENTS.md"), "./AGENTS.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./AGENTS.md not found".into())),
                }
            }
            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let config = cctop_core::config::OPENCODE_CONFIG_DIR.join("opencode.json");
            match file_section(&config, &util::tildify(&config.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", config.display()))),
            }
            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            for (path, scope) in cctop_core::access::opencode_configs(&session.label_source) {
                let servers = cctop_core::access::mcp_from_opencode(&path, scope);
                lines.extend(servers.into_iter().map(mcp_line));
            }
        }
        Provider::Pi => {
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            let global = cctop_core::config::PI_AGENT_DIR.join("AGENTS.md");
            match file_section(&global, &util::tildify(&global.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", global.display()))),
            }
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("AGENTS.md"), "./AGENTS.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./AGENTS.md not found".into())),
                }
            }
            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let settings = cctop_core::config::PI_AGENT_DIR.join("settings.json");
            match file_section(&settings, &util::tildify(&settings.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", settings.display()))),
            }
            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&cctop_core::config::PI_AGENT_DIR.join("skills")));
            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            lines.extend(mcp_from_config(&settings, "mcpServers", "user"));
        }
        Provider::Gemini => {
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            let global = cctop_core::config::GEMINI_HOME.join("GEMINI.md");
            match file_section(&global, &util::tildify(&global.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", global.display()))),
            }
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("GEMINI.md"), "./GEMINI.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./GEMINI.md not found".into())),
                }
            }
            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let settings = cctop_core::config::GEMINI_HOME.join("settings.json");
            match file_section(&settings, &util::tildify(&settings.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", settings.display()))),
            }
            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&cctop_core::config::GEMINI_HOME.join("skills")));
            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            lines.extend(mcp_from_config(&settings, "mcpServers", "user"));
        }
        Provider::Antigravity => {
            let gemini = &cctop_core::config::GEMINI_HOME;
            let own = &cctop_core::config::ANTIGRAVITY_DIR;
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            let global = gemini.join("GEMINI.md");
            match file_section(&global, &util::tildify(&global.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", global.display()))),
            }
            if !session.label_source.is_empty() {
                for name in ["GEMINI.md", "AGENTS.md"] {
                    let display = format!("./{name}");
                    match file_section(&cwd.join(name), &display, 40) {
                        Some(block) => lines.extend(block),
                        None => lines.push(missing(format!("{display} not found"))),
                    }
                }
            }
            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let settings = own.join("settings.json");
            match file_section(&settings, &util::tildify(&settings.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", settings.display()))),
            }
            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&gemini.join("skills")));
            lines.extend(skill_list(&own.join("skills")));
            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            lines.extend(mcp_from_json(
                &gemini.join("config").join("mcp_config.json"),
                "user",
            ));
            if !session.label_source.is_empty() {
                lines.extend(mcp_from_json(
                    &cwd.join(".agents").join("mcp_config.json"),
                    "project",
                ));
            }
        }
        Provider::Devin => {
            let files = cctop_core::access::devin_layout(&session.label_source);

            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            for (path, _) in &files.instructions {
                let display = util::tildify(&path.to_string_lossy());
                match file_section(path, &display, 30) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing(format!("{display} not found"))),
                }
            }
            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            // Devin reads skills from several directories; an absent one is
            // not worth a line, but with none at all the gap needs saying.
            let installed: Vec<&PathBuf> = files
                .skills_dirs
                .iter()
                .filter(|dir| dir.is_dir())
                .collect();
            if installed.is_empty() {
                lines.push(missing("No skills installed".into()));
            }
            for dir in installed {
                lines.push(Line::from(dim(format!(
                    "({})",
                    util::tildify(&dir.to_string_lossy())
                ))));
                lines.extend(skill_list(dir));
            }
            lines.push(Line::from(Span::styled(
                "── MCP ──".to_string(),
                theme::title(),
            )));
            for (path, scope) in &files.mcp_files {
                lines.extend(mcp_from_json(path, scope));
            }
            for (path, scope) in &files.legacy_mcp_files {
                lines.extend(mcp_from_config(path, "mcpServers", scope));
            }
        }
        Provider::Vibe => {
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            if !session.label_source.is_empty() {
                match file_section(&cwd.join("AGENTS.md"), "./AGENTS.md", 40) {
                    Some(block) => lines.extend(block),
                    None => lines.push(missing("./AGENTS.md not found".into())),
                }
            }
            lines.push(Line::from(Span::styled(
                "── Config ──".to_string(),
                theme::title(),
            )));
            let config = cctop_core::config::VIBE_HOME.join("config.toml");
            match file_section(&config, &util::tildify(&config.to_string_lossy()), 30) {
                Some(block) => lines.extend(block),
                None => lines.push(missing(format!("{} not found", config.display()))),
            }
            lines.push(Line::from(Span::styled(
                "── Skills ──".to_string(),
                theme::title(),
            )));
            lines.extend(skill_list(&cctop_core::config::VIBE_HOME.join("skills")));
        }
        Provider::Windsurf => {
            // Windsurf's global rules live in the editor's own settings UI, not
            // in a file cctop can point at; only the workspace rules are on disk.
            lines.push(Line::from(Span::styled(
                "── Instructions ──".to_string(),
                theme::title(),
            )));
            match file_section(&cwd.join(".windsurfrules"), "./.windsurfrules", 40) {
                Some(block) => lines.extend(block),
                None => lines.push(missing("./.windsurfrules not found".into())),
            }
        }
    }
    lines
}

/// The skills in `dir`, drawn from the shared reader in [`cctop_core::access`].
///
/// The reading is not here because the browser needs the same list, and two
/// readers of one directory are two answers to one question — see that module.
fn skill_list(dir: &Path) -> Vec<Line<'static>> {
    if !dir.is_dir() {
        return vec![missing(format!("No skills installed ({})", dir.display()))];
    }
    let skills = cctop_core::access::skills(dir);
    if skills.is_empty() {
        return vec![missing("No skills installed".into())];
    }
    skills
        .into_iter()
        .map(|skill| {
            let mut spans = vec![Span::styled(
                skill.name,
                Style::default().fg(theme::colors().cost_low),
            )];
            if !skill.description.is_empty() {
                spans.push(Span::raw("  "));
                spans.push(dim(util::truncate(&skill.description, 80)));
            }
            Line::from(spans)
        })
        .collect()
}

/// MCP servers from a dedicated MCP file, as lines.
fn mcp_from_json(path: &Path, scope: &'static str) -> Vec<Line<'static>> {
    cctop_core::access::mcp_from_json(path, scope)
        .into_iter()
        .map(mcp_line)
        .collect()
}

/// MCP servers from one key of a general config file, as lines — see
/// [`cctop_core::access::mcp_from_config`] for why the key is required.
fn mcp_from_config(path: &Path, key: &str, scope: &'static str) -> Vec<Line<'static>> {
    cctop_core::access::mcp_from_config(path, key, scope)
        .into_iter()
        .map(mcp_line)
        .collect()
}

/// MCP servers from Codex's `config.toml`, as lines.
fn mcp_from_toml(path: &Path) -> Vec<Line<'static>> {
    let servers = cctop_core::access::mcp_from_toml(path);
    if servers.is_empty() {
        return vec![missing("No MCP servers in config.toml".into())];
    }
    servers.into_iter().map(mcp_line).collect()
}

fn mcp_line(server: cctop_core::access::McpServer) -> Line<'static> {
    let mut spans = vec![
        Span::styled(server.name, Style::default().fg(theme::colors().name_hue)),
        Span::raw("  "),
        dim(format!("({})", server.scope)),
    ];
    if let Some(command) = server.command {
        spans.push(Span::raw("  "));
        spans.push(dim(command));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cctop_core::session::{ContextUsage, SubagentStatus};

    fn series(windows: &[u64]) -> SessionData {
        SessionData {
            context_series: windows
                .iter()
                .enumerate()
                .map(|(i, w)| cctop_core::session::CtxPoint {
                    ts: format!("2026-08-05T10:{i:02}:00+00:00"),
                    window: *w,
                    after_compaction: false,
                })
                .collect(),
            ..SessionData::default()
        }
    }

    /// The chart says how the window filled, which needs a shape to show. Two
    /// points are a straight line between two numbers the header already
    /// prints, so the section stays off rather than drawing a truism.
    #[test]
    fn the_context_chart_needs_more_than_a_pair_of_points() {
        let session = Session::new(cctop_core::pricing::Provider::Claude, "x".into());
        assert!(context_timeline(&session, &series(&[10, 20]), 80).is_empty());
        assert!(!context_timeline(&session, &series(&[10, 20, 30]), 80).is_empty());
    }

    /// A narrow panel has no room for a chart, and drawing one anyway would push
    /// the bar and legend — which do fit — off the top.
    #[test]
    fn the_context_chart_stays_off_a_narrow_panel() {
        let session = Session::new(cctop_core::pricing::Provider::Claude, "x".into());
        assert!(context_timeline(&session, &series(&[10, 20, 30, 40]), 12).is_empty());
    }

    /// Compactions are the only drops in the chart, so the header counts them:
    /// a fall with nothing behind it would otherwise read as a measurement bug.
    ///
    /// The count is the session's own, not the markers left in the series: that
    /// series is decimated once it outgrows its cap, and a chart that lost a
    /// marker would under-report the one number it is being read for.
    #[test]
    fn the_context_chart_counts_the_compactions_it_drew() {
        let session = Session::new(cctop_core::pricing::Provider::Claude, "x".into());
        let mut data = series(&[10, 90, 20, 40]);
        data.context_series[2].after_compaction = true;
        data.compactions = 1;
        let text: String = context_timeline(&session, &data, 80)
            .iter()
            .flat_map(|line| line.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("1 compaction"), "got {text:?}");
        assert!(text.contains("4 requests"), "got {text:?}");

        // A marker the decimation dropped must not cost the header a count.
        data.compactions = 3;
        data.context_series[2].after_compaction = false;
        let text: String = context_timeline(&session, &data, 80)
            .iter()
            .flat_map(|line| line.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("3 compactions"), "got {text:?}");
    }

    /// Three compactions over two days is a long conversation; three in twenty
    /// minutes is a session that will spend the day rebuilding a window it
    /// keeps refilling. The chart draws those identically, so the cadence is
    /// spelled out under it — and only once there is a cadence to spell.
    #[test]
    fn a_thrashing_session_is_told_how_often_it_is_rebuilding() {
        let mut session = Session::new(cctop_core::pricing::Provider::Claude, "x".into());
        session.started_at = "2026-08-11T10:00:00Z".into();
        session.last_active = "2026-08-11T11:00:00Z".into();

        assert!(thrash_note(&session, 2).is_empty(), "two is not a cadence");
        let text: String = thrash_note(&session, 4)
            .iter()
            .flat_map(|line| line.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("every 15m"), "got {text:?}");

        // A session with no clock behind it says nothing rather than dividing
        // by a span it does not have.
        session.last_active = session.started_at.clone();
        assert!(thrash_note(&session, 4).is_empty());
    }

    /// A failed call is marked two ways on purpose: the red wash, and a glyph in
    /// the gap after the timestamp so the row still reads on a terminal that
    /// drops background colour.
    #[test]
    fn failed_tool_calls_are_marked_in_the_activity_rows() {
        let mut data = SessionData::default();
        for (command, failed) in [("true", false), ("exit 1", true)] {
            data.metrics
                .tool_details
                .entry("Bash".to_string())
                .or_default()
                .push(cctop_core::session::ToolDetail {
                    d: command.to_string(),
                    ts: "2026-08-05T10:00:00+00:00".to_string(),
                    failed,
                    ..Default::default()
                });
        }
        data.metrics.tool_count = 2;

        let (lines, _) = tool_activity(&data, 0, None, false, None, 120);
        let row_of = |needle: &str| {
            lines
                .iter()
                .find(|l| l.spans.iter().any(|s| s.content.contains(needle)))
                .unwrap_or_else(|| panic!("no row for {needle}"))
        };

        let ok = row_of("true");
        assert_eq!(ok.style.bg, None, "a successful call keeps the normal row");
        assert!(!ok.spans.iter().any(|s| s.content.contains('✗')));

        let bad = row_of("exit 1");
        assert_eq!(bad.style.bg, Some(theme::colors().failed_bg));
        assert!(
            bad.spans.iter().any(|s| s.content.contains('✗')),
            "the failure must not be conveyed by colour alone"
        );
    }

    fn subagent(id: &str, cost: f64, ghost: bool) -> Subagent {
        Subagent {
            agent_id: id.into(),
            agent_type: "Explore".into(),
            description: "look around".into(),
            model: "claude-haiku-4-5-20251001".into(),
            started_at: Some("2026-01-01T00:00:00Z".into()),
            last_active: Some("2026-01-01T00:01:00Z".into()),
            duration_ms: 60_000,
            status: SubagentStatus::Done,
            cost,
            tool_count: 3,
            turns: 0,
            tokens: 0,
            last_text: None,
            tool_use_id: None,
            context: Some(ContextUsage {
                used: 1000,
                max: 200_000,
                compacted: false,
            }),
            ghost,
        }
    }

    /// The account on the Info panel is two lines out of a panel drawn on every
    /// frame, and it comes out of a credentials file that is tens of kilobytes of
    /// per-project history. Held until that file changes — so signing in, or out,
    /// still reaches the screen on the very next frame — and a file that is not
    /// there is an answer rather than a reason to keep looking.
    #[test]
    fn the_account_is_held_until_its_file_changes() {
        let dir = std::env::temp_dir().join(format!("cctop-account-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("auth.json");
        let _ = std::fs::remove_file(&file);
        // Each call reports a different account, so an answer that changes is a
        // re-read and one that does not is the cache holding.
        let signed_in = |email: &str| {
            let email = email.to_string();
            move || {
                Some(cctop_core::quota::Account {
                    email: Some(email.clone()),
                    organization: None,
                })
            }
        };

        // No file, so no stamp — and "not signed in" must still be an answer rather
        // than a reason to look again next frame.
        let absent = account_from(&file, || None);
        assert!(absent.is_none());
        assert!(
            account_from(&file, || None).is_none(),
            "a provider with no credentials file is not re-read sixty times a second"
        );

        std::fs::write(&file, "{}\n").unwrap();
        let a = account_from(&file, signed_in("a@example.com")).expect("the file is there now");
        assert_eq!(a.email.as_deref(), Some("a@example.com"));

        // Unchanged file, unchanged answer — and this is the frame that used to
        // read and parse it.
        let b = account_from(&file, signed_in("b@example.com")).expect("still there");
        assert_eq!(
            b.email.as_deref(),
            Some("a@example.com"),
            "an unchanged credentials file must not be re-read"
        );

        std::fs::write(&file, "{}\n\n\n").unwrap();
        let c = account_from(&file, signed_in("b@example.com")).expect("still there");
        assert_eq!(
            c.email.as_deref(),
            Some("b@example.com"),
            "a sign-out has to reach the panel on the next frame"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    /// The Config tab's files are read once per change, not once per frame — and
    /// a file the reader has just edited still has to reach the screen. The cache
    /// keys on the file's own size and mtime rather than on a clock, so an edit
    /// is a frame behind at worst and usually not behind at all.
    #[test]
    fn a_config_file_is_read_once_and_still_follows_an_edit() {
        let dir = std::env::temp_dir().join(format!("cctop-filehead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("CLAUDE.md");
        std::fs::write(&file, "first version\n").unwrap();

        let first = file_head(&file).expect("the file is there");
        let again = file_head(&file).expect("still there");
        assert!(
            Arc::ptr_eq(&first, &again),
            "an unchanged file must come back as the same text, not a second read"
        );

        std::fs::write(&file, "a second, longer version\n").unwrap();
        assert_eq!(
            &*file_head(&file).expect("still there"),
            "a second, longer version\n",
            "an edit has to be what the panel shows next frame"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The rows follow the sort the panel was asked for, in both directions.
    /// It orders a borrowed list by index rather than a copy of it, and an order
    /// assembled from indices is only the same order if the comparison is.
    #[test]
    fn subagent_rows_follow_the_sort_in_both_directions() {
        let data = SessionData {
            subagents: vec![subagent("a", 1.0, false), subagent("b", 5.0, false)],
            ..Default::default()
        };
        let costs = |asc| -> Vec<String> {
            subagents(Some(&data), true, SubagentSort::Cost, asc, 120)
                .into_iter()
                .skip(1)
                .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
                .collect()
        };
        assert!(costs(true)[0].contains("$1.00"), "cheapest first ascending");
        assert!(
            costs(false)[0].contains("$5.00"),
            "dearest first descending"
        );
    }

    /// The panel reads "ascending" the way the table's own sort reads it
    /// (`columns::compare`): for an age column that is newest-first, so the
    /// default keeps leading with the most recently active agent.
    #[test]
    fn the_age_column_ascends_newest_first_like_the_table() {
        let mut young = subagent("young", 1.0, false);
        young.last_active = Some("2026-01-01T00:02:00Z".into());
        young.description = "the newer one".into();
        let mut old = subagent("old", 1.0, false);
        old.last_active = Some("2026-01-01T00:01:00Z".into());
        old.description = "the older one".into();
        let data = SessionData {
            subagents: vec![old, young],
            ..Default::default()
        };
        let first = |sort, asc| -> String {
            subagents(Some(&data), true, sort, asc, 120)[1]
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect()
        };
        assert!(
            first(SubagentSort::Last, true).contains("the newer one"),
            "ascending is newest-first, the table's reading of an age column"
        );
        assert!(
            first(SubagentSort::Last, false).contains("the older one"),
            "descending flips it"
        );
    }

    /// A ghost's purged transcript takes its cost to unknown, and unknown
    /// sorts below every priced agent the way a bundled session does in the
    /// table.
    #[test]
    fn a_ghosts_unknown_cost_sorts_below_priced() {
        let data = SessionData {
            subagents: vec![subagent("g", 0.0, true), subagent("p", 5.0, false)],
            ..Default::default()
        };
        let first = |asc| -> String {
            subagents(Some(&data), true, SubagentSort::Cost, asc, 120)[1]
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect()
        };
        assert!(
            first(true).contains('◌'),
            "ascending leads with the unknown cost"
        );
        assert!(
            first(false).contains('○'),
            "descending leads with the priced agent"
        );
    }

    /// The header names the sorted column with the table's own arrow, so the
    /// panel says what it is sorted by without opening settings.
    #[test]
    fn the_header_marks_the_sorted_column_with_an_arrow() {
        let data = SessionData {
            subagents: vec![subagent("a", 1.0, false)],
            ..Default::default()
        };
        let head = |sort, asc| -> String {
            subagents(Some(&data), true, sort, asc, 120)[0]
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect()
        };
        assert!(head(SubagentSort::Cost, false).contains("COST▼"));
        assert!(head(SubagentSort::Cost, true).contains("COST▲"));
        let unsorted = head(SubagentSort::Cost, false);
        assert!(
            !unsorted.contains("TYPE▲") && !unsorted.contains("TYPE▼"),
            "only the sorted column wears the arrow: {unsorted}"
        );
    }

    /// The clickable spans are the header's own geometry: each covers the
    /// label it names, so a click cannot land in one column and sort by
    /// another.
    #[test]
    fn the_clickable_header_spans_cover_the_labels_they_sort() {
        let data = SessionData {
            subagents: vec![subagent("a", 1.0, false)],
            ..Default::default()
        };
        let width = 120;
        let head: String = subagents(Some(&data), true, SubagentSort::Last, true, width)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        let labels = [
            (SubagentSort::Last, "LAST"),
            (SubagentSort::Type, "TYPE"),
            (SubagentSort::Model, "MODEL"),
            (SubagentSort::Description, "DESC"),
            (SubagentSort::Cost, "COST"),
            (SubagentSort::Tools, "TOOLS"),
            (SubagentSort::Context, "CTX"),
            (SubagentSort::Duration, "TIME"),
        ];
        let spans = subagent_header_spans(width);
        assert_eq!(spans.len(), labels.len(), "every column is clickable");
        for ((a, b, col), (want_col, want_label)) in spans.iter().zip(&labels) {
            assert_eq!(col, want_col, "the spans walk the columns in order");
            let cell: String = head.chars().skip(*a).take(b - a).collect();
            // Trimmed, because a right-aligned cell wears its padding on the
            // left: the label is what names the column, wherever in the cell
            // it sits.
            assert!(
                cell.trim().starts_with(want_label),
                "span {a}..{b} covers {cell:?}, not {want_label}"
            );
        }
    }

    #[test]
    fn ghost_subagents_show_unknown_not_zero() {
        let data = SessionData {
            subagents: vec![subagent("g", 0.0, true)],
            ..Default::default()
        };
        let lines = subagents(Some(&data), true, SubagentSort::Last, false, 120);
        let row: String = lines[1].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(row.contains('◌'), "ghost needs its own marker: {row}");
        assert!(
            !row.contains("$0.00"),
            "purged transcript must not report $0.00 as if measured: {row}"
        );
        assert!(row.contains('—'));
    }

    /// A harness that records no cost gives its subagents a 0.0, which is
    /// that absence and must not read as a measured `$0.00`; and the note
    /// names the row's own harness, in what it does record.
    #[test]
    fn an_unpriced_harness_says_so_in_its_own_terms() {
        let data = SessionData {
            subagents: vec![subagent("a", 0.0, false)],
            ..SessionData::default()
        };
        let row: String = subagents(Some(&data), false, SubagentSort::Last, true, 120)[1]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(!row.contains("$0.00") && row.contains('—'), "{row}");

        assert_eq!(
            no_cost_note(Provider::Cursor),
            "Cursor records no cost or token usage."
        );
        assert_eq!(
            no_cost_note(Provider::Windsurf),
            "Windsurf records no cost or token usage."
        );
        assert_eq!(no_cost_note(Provider::Devin), "Devin records no cost.");
    }

    #[test]
    fn tool_tabs_are_ordered_by_use_with_all_first() {
        let mut data = SessionData::default();
        data.metrics.tools.insert("Read".into(), 3);
        data.metrics.tools.insert("Bash".into(), 9);
        data.metrics.tool_count = 12;
        let tabs = tool_tabs(&data);
        assert_eq!(tabs[0].0, "All");
        assert_eq!(tabs[0].1, 12);
        assert_eq!(tabs[1].0, "Bash");
        assert_eq!(tabs[2].0, "Read");
    }

    /// Wrapping counts cells, and the hard cut has to as well: a line whose
    /// only space in range is the one it starts with fell back to a byte offset
    /// and sliced a multi-byte character in half, panicking the whole frame.
    #[test]
    fn wrapping_survives_a_line_that_starts_with_a_space() {
        for width in 4..=8 {
            let lines = util::wrap(" ab日本x", width);
            assert!(
                lines.iter().all(|l| util::cells(l) <= width),
                "width {width}: {lines:?}"
            );
            assert_eq!(
                lines.concat().split_whitespace().collect::<String>(),
                "ab日本x",
                "width {width}: nothing was lost or doubled"
            );
        }
    }

    /// Wrapping a user turn is what the conversation reader does with every line
    /// a human typed, so the same multi-byte case arrives there too.
    #[test]
    fn wrapping_a_multi_byte_turn_breaks_it_on_a_boundary() {
        // Two cells a character: `ab日本` is six columns, and counted in
        // chars it was let through as four and ran off the panel's edge.
        assert_eq!(util::wrap("ab日本x", 4), ["ab日", "本x"]);
        assert_eq!(util::wrap(" one two", 4), [" one", "two"]);
        // A leading space must not become a line of its own — the hard cut
        // stands in for it, exactly as it does in ASCII.
        assert_eq!(util::wrap(" one", 4), [" one"]);
    }

    /// A subagent's tag is a transcript file stem read lossily, so it can hold a
    /// character that is more than one byte. Six of them is what fits the field.
    #[test]
    fn a_subagent_tag_counts_characters_not_bytes() {
        let mut data = SessionData::default();
        data.metrics.tool_count = 2;
        data.metrics.tool_details.insert("Bash".into(), vec![]);
        for origin in ["agent-abcdeé", "agent-abcde日", "agent-abcdefgh"] {
            let mut d = cctop_core::session::ToolDetail {
                d: format!("run {origin}"),
                ts: "2026-08-05T10:00:00+00:00".into(),
                ..Default::default()
            };
            d.origin = Some(origin.into());
            data.metrics
                .tool_details
                .get_mut("Bash")
                .expect("the tool is there")
                .push(d);
        }

        let (lines, _) = tool_activity(&data, 0, None, false, None, 120);
        let tags: Vec<String> = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .filter(|s| s.starts_with('↳'))
            .collect();
        assert_eq!(tags, ["↳abcdeé ", "↳abcde日 ", "↳abcdef "]);
    }

    #[test]
    fn tool_activity_live_filter_excludes_older_entries() {
        let mut data = SessionData::default();
        data.metrics.tool_count = 2;
        data.metrics.tools.insert("Bash".into(), 2);
        data.metrics.tool_details.insert(
            "Bash".into(),
            vec![
                cctop_core::session::ToolDetail {
                    d: "old".into(),
                    ts: "2026-01-01T00:00:00Z".into(),
                    ..Default::default()
                },
                cctop_core::session::ToolDetail {
                    d: "new".into(),
                    ts: "2026-06-01T00:00:00Z".into(),
                    ..Default::default()
                },
            ],
        );
        let (lines, _) = tool_activity(&data, 0, Some("2026-03-01T00:00:00Z"), false, None, 80);
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("new"));
        assert!(!text.contains("old"));
    }

    /// Whatever account this machine is signed in as, a row read from another
    /// machine must not claim it.
    #[test]
    fn info_leaves_this_machines_account_off_a_remote_row() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.remote = Some(cctop_core::session::Remote {
            host: "box".into(),
            ..Default::default()
        });
        let lines = info(&s, None, Plan::Retail, None, "over ssh");
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("box"), "{text}");
        assert!(!text.contains("Account"), "{text}");
        assert!(!text.contains("Org "), "{text}");
    }

    #[test]
    fn info_reports_extraction_errors_instead_of_blank() {
        let s = Session::new(Provider::Claude, "x".into());
        let data = SessionData {
            error: Some("boom".into()),
            ..Default::default()
        };
        let lines = info(&s, Some(&data), Plan::Retail, None, "over ssh");
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("boom"));
    }

    #[test]
    fn wall_time_advances_for_live_sessions_and_freezes_when_stopped() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-01-01T00:02:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut session = Session::new(Provider::Claude, "x".into());
        session.started_at = "2026-01-01T00:00:00Z".into();
        session.last_active = "2026-01-01T00:00:49Z".into();

        assert_eq!(wall_duration_ms(&session, now), Some(49_000));

        session.process = Some(cctop_core::proc::ProcInfo::default());
        assert_eq!(wall_duration_ms(&session, now), Some(120_000));
    }

    #[test]
    fn bundled_plan_cost_panel_still_shows_retail_equivalent() {
        let s = Session::new(Provider::Claude, "x".into());
        let data = SessionData {
            costs: cctop_core::session::Costs {
                total: 4.25,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = cost(&s, Some(&data), Plan::Max);
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("included in plan"));
        assert!(text.contains("$4.25"));
    }

    #[test]
    fn cost_panel_labels_free_model_usage() {
        let mut s = Session::new(Provider::OpenCode, "x".into());
        s.cost_is_free = true;
        let data = SessionData {
            model_breakdown: vec![cctop_core::session::ModelBreakdown {
                model: "deepseek-v4-flash-free".into(),
                tokens: cctop_core::session::Tokens {
                    input: 100,
                    output: 20,
                    cache_read: 50,
                    reasoning_output: 10,
                    total: 180,
                    ..Default::default()
                },
                costs: cctop_core::session::Costs::default(),
                total: 0.0,
            }],
            ..Default::default()
        };
        let lines = cost(&s, Some(&data), Plan::Retail);
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
            .collect();
        assert!(text.contains("deepseek-v4-flash-free  FREE"));
        assert!(!text.contains("$0.00"));
        assert!(text.matches("FREE").count() >= 8, "{text}");
    }

    /// The panel exists to say what is in the window, so the part it cannot
    /// explain has to be as visible as the parts it can. Folding the shortfall
    /// into the measurable categories would make every bar a lie.
    #[test]
    fn context_panel_shows_the_gap_rather_than_hiding_it() {
        let s = Session::new(Provider::Claude, "x".into());
        let data = SessionData {
            context_breakdown: Some(cctop_core::session::ContextBreakdown {
                total: 100_000,
                startup: 20_000,
                tool_output: 30_000,
                tool_input: 5_000,
                ..Default::default()
            }),
            ..Default::default()
        };
        let lines = rendered(&s, &data, 100);
        let text = lines.join("\n");
        let entries = legend_entries(&lines);

        // 100k window, 55k attributed: the gap is 45%, the biggest single share.
        // It still reads last, because it is the leftover and belongs at the tail
        // of the bar rather than in the middle of the measured categories.
        let gap = entries.last().expect("the legend must have entries");
        assert!(gap.starts_with("Unaccounted"), "{entries:?}");
        assert!(gap.contains("45%"), "{gap}");
        // Shares are of what the window holds, so they account for all of it.
        let shares: i64 = entries.iter().filter_map(|e| share_of(e)).sum();
        assert!((99..=101).contains(&shares), "shares summed to {shares}");
        assert!(
            text.contains("Estimated"),
            "the estimate must say so: {text}"
        );
    }

    /// When the estimate overshoots, saying so beats drawing bars that run off
    /// the panel — the overshoot means the harness dropped context the
    /// transcript still holds, which is worth knowing.
    #[test]
    fn context_panel_admits_when_the_estimate_exceeds_the_window() {
        let s = Session::new(Provider::Claude, "x".into());
        let data = SessionData {
            context_breakdown: Some(cctop_core::session::ContextBreakdown {
                total: 50_000,
                startup: 20_000,
                tool_output: 60_000,
                ..Default::default()
            }),
            ..Default::default()
        };
        let text = rendered(&s, &data, 100).join("\n");
        assert!(!text.contains("Unaccounted"), "there is no gap to report");
        assert!(text.contains("overshoot"), "{text}");
        // Shares are measured against the larger of the two, so the bar cannot
        // run past the panel.
        assert!(text.contains("75%"), "60k of 80k: {text}");
    }

    /// Once a compaction has replaced the window, headroom in it is not a thing
    /// anyone has measured. Quoting a figure anyway — in the header or as the
    /// threshold marker on the bar — would invite the reader to plan the next
    /// turn around a window that no longer exists.
    #[test]
    fn a_superseded_window_is_shown_as_past_rather_than_as_headroom() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.context = Some(ContextUsage {
            used: 100_000,
            max: 200_000,
            compacted: true,
        });
        let data = SessionData {
            context_breakdown: Some(cctop_core::session::ContextBreakdown {
                total: 100_000,
                startup: 20_000,
                tool_output: 30_000,
                superseded: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let text = rendered(&s, &data, 100).join("\n");
        assert!(text.contains("before the last compaction"), "{text}");
        assert!(!text.contains("left"), "no headroom claim: {text}");
        assert!(!text.contains('┊'), "no threshold marker: {text}");

        // Still running, so the same transcript reads as a compaction in flight —
        // which is what the CTX% column says for it too.
        s.inferred_running = true;
        let text = rendered(&s, &data, 100).join("\n");
        assert!(text.contains("compacting…"), "{text}");
    }

    #[test]
    fn processes_panel_explains_cowork_absence() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.surface = Surface::DesktopCowork;
        let text: String = processes(&s, 80)[0]
            .spans
            .iter()
            .map(|sp| sp.content.to_string())
            .collect();
        assert!(text.contains("cloud VM"));
    }

    /// A stacked bar has to land exactly on the panel width whatever the shares
    /// round to, or its right edge wanders against everything drawn beside it.
    #[test]
    fn apportioning_a_bar_always_spends_every_cell() {
        for weights in [
            vec![1u64, 1, 1],        // thirds, which never divide evenly
            vec![999_999, 1],        // a share too small for one cell
            vec![7, 11, 13, 17, 19], // primes, so no share is exact
            vec![0, 0, 5],           // categories that contributed nothing
        ] {
            for cells in [10usize, 37, 96] {
                let parts = apportion(&weights, cells);
                assert_eq!(
                    parts.iter().sum::<usize>(),
                    cells,
                    "{weights:?} over {cells} cells"
                );
            }
        }
    }

    /// A category that is in the window is on the bar, however small: one in
    /// the legend with no cell reads as the legend being wrong.
    #[test]
    fn a_tiny_share_still_gets_a_cell_of_its_own() {
        assert_eq!(apportion(&[999_999, 1], 10), vec![9, 1]);
        // Several tiny ones each take a cell, all from the dominant share.
        assert_eq!(apportion(&[1_000_000, 1, 1, 1], 20), vec![17, 1, 1, 1]);
        // Nothing is invented for a category that holds nothing.
        assert_eq!(apportion(&[0, 5, 0], 7), vec![0, 7, 0]);
        // Exact shares are left as they are.
        assert_eq!(apportion(&[1, 1, 2], 8), vec![2, 2, 4]);
    }

    /// With fewer cells than categories nobody can be guaranteed a cell, and
    /// the bar still has to be exactly the width it was given — not wider.
    #[test]
    fn more_categories_than_cells_still_fill_exactly() {
        let parts = apportion(&[10, 1, 1, 1, 1], 3);
        assert_eq!(parts.iter().sum::<usize>(), 3);
        assert!(parts[0] >= 1, "the largest share keeps its cell: {parts:?}");
        assert!(apportion(&[3, 4], 0).iter().all(|n| *n == 0));
    }

    /// The map is the bar folded into rows: the same cells in the same order,
    /// every row the panel's width, and the tail past the threshold drawn as a
    /// region rather than as one marker cell that a grid would lose.
    #[test]
    fn the_block_map_folds_the_bar_into_full_width_rows() {
        let slices = vec![
            Slice::held("A", 50, theme::colors().accent),
            Slice::held("B", 1, theme::colors().name_hue),
            Slice {
                name: "Free",
                tokens: 49,
                color: theme::colors().dimmer,
                fill: '░',
            },
        ];
        let text = |lines: &[Line]| -> Vec<String> {
            lines
                .iter()
                .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
                .collect()
        };

        let map = text(&block_map(&slices, Some(90), 20, 5));
        assert_eq!(map.len(), 5);
        assert!(map.iter().all(|r| r.chars().count() == 20), "{map:#?}");
        let all: String = map.concat();
        // 50 of 100 tokens over 100 cells, and B's 1% is a cell of its own.
        assert_eq!(all.chars().filter(|c| *c == '█').count(), 51);
        assert!(all.starts_with(&"█".repeat(50)), "{map:#?}");
        assert_eq!(all.chars().filter(|c| *c == '·').count(), 10);
        assert!(all.ends_with('·'), "{map:#?}");

        // One row is the stacked bar, marker and all.
        let bar = text(&block_map(&slices, Some(15), 20, 1));
        assert_eq!(bar.len(), 1);
        assert_eq!(bar[0].chars().filter(|c| *c == '┊').count(), 1);
        assert!(!bar[0].contains('·'));
    }

    /// Height buys the map rows; a short panel keeps the single bar.
    #[test]
    fn the_map_takes_rows_only_from_a_panel_that_has_them() {
        assert_eq!(map_rows(0), 1);
        assert_eq!(map_rows(6), 1);
        assert_eq!(map_rows(12), 3);
        assert_eq!(map_rows(200), 6);

        let mut s = Session::new(Provider::Claude, "x".into());
        s.context = Some(ContextUsage {
            used: 118_200,
            max: 200_000,
            compacted: false,
        });
        let data = SessionData {
            context_breakdown: Some(breakdown()),
            ..Default::default()
        };
        let lines: Vec<String> = context(&s, Some(&data), 80, 16)
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
            .collect();
        let map: Vec<&String> = lines
            .iter()
            .filter(|l| l.chars().count() == 80 && !l.contains(' '))
            .collect();
        assert_eq!(map.len(), 4, "{lines:#?}");
        let text = lines.join("\n");
        assert!(text.contains("Each cell is about 625 tokens"), "{text}");
        assert!(text.contains("past auto-compaction"), "{text}");
    }

    fn breakdown() -> cctop_core::session::ContextBreakdown {
        cctop_core::session::ContextBreakdown {
            total: 118_200,
            startup: 45_200,
            tool_output: 32_100,
            tool_input: 18_000,
            attachments: 2_100,
            user_text: 8_100,
            agent_text: 0,
            assistant_text: 6_900,
            after_compaction: false,
            superseded: false,
        }
    }

    fn rendered(session: &Session, data: &SessionData, width: usize) -> Vec<String> {
        context(session, Some(data), width, 0)
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
            .collect()
    }

    /// The legend's entries in reading order, however many share a line.
    ///
    /// A legend line is a swatch followed by a space, which is what tells it
    /// apart from the solid bar above it.
    fn legend_entries(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter(|l| l.starts_with("█ ") || l.starts_with("░ "))
            .flat_map(|l| l.split(['█', '░']))
            .map(|e| e.trim().to_string())
            .filter(|e| e.ends_with('%'))
            .collect()
    }

    /// The trailing `NN%` of a legend entry.
    fn share_of(entry: &str) -> Option<i64> {
        entry.trim_end_matches('%').rsplit(' ').next()?.parse().ok()
    }

    /// The header carries the two numbers a running session is consulted for —
    /// how full the window is and how much room is left — and the bar underneath
    /// spans the panel exactly.
    /// Another agent's words get a slice of their own, and only when there
    /// are any: a session nobody reported into shows no empty row.
    #[test]
    fn agent_messages_get_a_slice_once_there_are_some() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.context = Some(ContextUsage {
            used: 118_200,
            max: 200_000,
            compacted: false,
        });
        let shown = |agent_text: u64| {
            let data = SessionData {
                context_breakdown: Some(cctop_core::session::ContextBreakdown {
                    agent_text,
                    ..breakdown()
                }),
                ..Default::default()
            };
            rendered(&s, &data, 100).join("\n")
        };
        assert!(!shown(0).contains("Agent messages"));
        let text = shown(4_000);
        assert!(text.contains("Agent messages"), "{text}");
        assert!(text.contains("Your messages"), "{text}");
    }

    #[test]
    fn the_context_panel_leads_with_headroom_and_a_full_width_bar() {
        let mut s = Session::new(Provider::Claude, "x".into());
        s.context = Some(ContextUsage {
            used: 118_200,
            max: 200_000,
            compacted: false,
        });
        let data = SessionData {
            context_breakdown: Some(breakdown()),
            ..Default::default()
        };

        let lines = rendered(&s, &data, 100);
        assert!(lines[0].contains("118.2K of 200.0K"), "{}", lines[0]);
        assert!(lines[0].contains("to compaction"), "{}", lines[0]);
        assert!(lines[0].contains("left"), "{}", lines[0]);
        assert_eq!(
            lines[2].chars().count(),
            100,
            "the stacked bar must fill the panel: {}",
            lines[2]
        );
        // 118.2K of a 200K window: held cells and free cells in that proportion.
        assert_eq!(lines[2].chars().filter(|c| *c == '█').count(), 59);
        assert!(
            lines[2].ends_with('░'),
            "free space must trail the bar: {}",
            lines[2]
        );
        // The marker lands on the auto-compaction threshold, wherever the
        // harness (or its env override) puts it.
        let expected = (*cctop_core::config::COMPACT_THRESHOLD * 100.0).round() as usize;
        assert_eq!(
            lines[2].find('┊').map(|i| lines[2][..i].chars().count()),
            Some(expected),
            "{}",
            lines[2]
        );

        let entries = legend_entries(&lines);
        let free = entries.last().expect("the legend must have entries");
        assert!(free.starts_with("Free"), "{entries:?}");
        assert!(free.contains("81.8K"), "{free}");
    }
}
