//! Snapshots of whole screens, drawn from a fixture that owes nothing to the
//! machine running the test.
//!
//! The assertions elsewhere in this directory each pin one fact about a frame —
//! a hint on the footer, a figure with its unit. These pin the frame itself, so
//! a change that moves a border, drops a column or rewraps a modal shows up as
//! a diff somebody has to accept, rather than passing because no assertion
//! happened to look there.
//!
//! Determinism is the whole job of the fixture, and the frame reads the clock,
//! the disk and the environment in more places than it is worth threading a
//! parameter through. So the fixture sidesteps each rather than injecting it:
//!
//! * **Time.** Every timestamp is set relative to `Utc::now()` and placed in
//!   the middle of the bucket it renders into — 7½ minutes reads `7m` whether
//!   the draw happens one millisecond or one second later. The Overview's
//!   sparklines mark the current local hour and day, so their series are left
//!   empty, and this month's spend is zero so its per-day average does not
//!   divide by today's date.
//! * **Disk.** The fixture itself — `App::with_prefs` — reads nothing: the burn
//!   log, the hook claims and the accounts under `$HOME` are all filled in by
//!   `App::new`, which no test here goes through. Working directories live under
//!   `/nonexistent`, so the branch column finds no repository to read and
//!   `tildify` has no home directory to shorten them against. The Info tab is
//!   never drawn, because it names the account signed in on this machine.
//! * **Colour.** No test calls `theme::init_from_env`, so the palette is the
//!   dark one `theme::colors` falls back to, whatever `$TERM`, `$COLORTERM` or
//!   `$NO_COLOR` the test runs under.
//!
//! Screens that animate — the share spinner, the tab pulse, a toast fading —
//! are left out: a frame that depends on how long ago something started is not
//! one a snapshot can hold still.

use super::*;
use cctop_core::session::{ContextBreakdown, ContextUsage, CtxPoint};
use chrono::{Duration as Age, Utc};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

/// The size most terminals open at, and the one cctop is most often squeezed
/// into.
const SMALL: (u16, u16) = (80, 24);
/// Wide and tall enough for every column and the bottom panel to have room.
const LARGE: (u16, u16) = (120, 40);

/// A timestamp `ago` before now, as the transcripts spell it.
fn ago(ago: Age) -> String {
    (Utc::now() - ago).to_rfc3339()
}

fn proc(pid: u32, cpu: f32, mb: u64, args: &str, is_root: bool) -> cctop_core::proc::ProcEntry {
    cctop_core::proc::ProcEntry {
        pid,
        cpu,
        memory: mb * 1024 * 1024,
        args: args.into(),
        is_root,
        ghost: false,
    }
}

fn session(id: &str, dir: &str, model: &str, last: Age, age: Age) -> Session {
    let mut s = Session::new(Provider::Claude, id.into());
    s.label_source = format!("/nonexistent/{dir}");
    s.abbrev_label = dir.into();
    s.model = model.into();
    s.last_active = ago(last);
    s.started_at = ago(age);
    s
}

/// Four sessions that between them light up most of what a row can show: one
/// working and expensive with a nearly full window, one idle, one finished,
/// one from Codex.
fn sessions() -> Vec<Session> {
    let mut web = session(
        "11111111-aaaa-4000-8000-000000000001",
        "web",
        "claude-opus-4-1",
        Age::seconds(20),
        Age::minutes(95),
    );
    web.process = Some(cctop_core::proc::ProcInfo {
        pids: 3,
        cpu: 12.5,
        memory: 412 * 1024 * 1024,
        command: "/usr/bin/claude --model opus".into(),
        process_list: vec![
            proc(4101, 9.8, 360, "/usr/bin/claude --model opus", true),
            proc(4188, 2.4, 44, "/usr/bin/node mcp-server.js", false),
            proc(4290, 0.3, 8, "/bin/bash -c npm test", false),
        ],
    });
    web.input_tokens = 1_240_000;
    web.output_tokens = 38_400;
    web.tool_count = 212;
    web.tool_errors = 4;
    web.total_cost = Some(18.42);
    web.cost_today = 6.10;
    web.cost_hour = 1.25;
    web.context = Some(ContextUsage {
        used: 151_000,
        max: 200_000,
        compacted: false,
    });
    web.last_tool = "Edit".into();
    web.title = Some("Fix the checkout redirect loop".into());

    let mut api = session(
        "22222222-bbbb-4000-8000-000000000002",
        "api",
        "claude-sonnet-4-5",
        Age::seconds(7 * 60 + 30),
        Age::minutes(150),
    );
    api.process = Some(cctop_core::proc::ProcInfo {
        pids: 1,
        cpu: 0.4,
        memory: 180 * 1024 * 1024,
        command: "/usr/bin/claude".into(),
        process_list: vec![proc(5120, 0.4, 180, "/usr/bin/claude", true)],
    });
    api.activity_state = cctop_core::session::ActivityState::WaitingForInput;
    api.input_tokens = 310_000;
    api.output_tokens = 9_800;
    api.tool_count = 57;
    api.total_cost = Some(2.87);
    api.cost_today = 2.87;
    api.context = Some(ContextUsage {
        used: 48_000,
        max: 200_000,
        compacted: false,
    });
    api.last_tool = "Bash".into();

    let mut docs = session(
        "33333333-cccc-4000-8000-000000000003",
        "docs",
        "claude-haiku-4-5",
        Age::minutes(3 * 60 + 30),
        Age::minutes(5 * 60),
    );
    docs.input_tokens = 42_000;
    docs.output_tokens = 3_100;
    docs.tool_count = 9;
    docs.total_cost = Some(0.19);
    docs.last_tool = "Read".into();

    let mut infra = session(
        "44444444-dddd-4000-8000-000000000004",
        "infra",
        "gpt-5-codex",
        Age::hours(2 * 24 + 12),
        Age::hours(3 * 24),
    );
    infra.provider = Provider::Codex;
    infra.input_tokens = 880_000;
    infra.output_tokens = 21_000;
    infra.tool_count = 140;
    infra.total_cost = Some(7.03);
    infra.last_tool = "shell".into();

    vec![web, api, docs, infra]
}

/// What the worker would have extracted for the `web` session: enough for the
/// Context tab to draw its bar, legend and timeline.
fn web_data() -> SessionData {
    let window = [
        (90, 22_000, false),
        (75, 61_000, false),
        (60, 98_000, false),
        (45, 126_000, false),
        (30, 139_000, false),
        (1, 151_000, false),
    ];
    SessionData {
        last_model: "claude-opus-4-1".into(),
        context_breakdown: Some(ContextBreakdown {
            total: 151_000,
            startup: 24_000,
            tool_output: 71_000,
            tool_input: 12_000,
            attachments: 4_000,
            user_text: 6_000,
            agent_text: 0,
            assistant_text: 19_000,
            after_compaction: false,
            superseded: false,
        }),
        context_series: window
            .iter()
            .map(|&(mins, window, after_compaction)| CtxPoint {
                ts: ago(Age::minutes(mins)),
                window,
                after_compaction,
            })
            .collect(),
        ..Default::default()
    }
}

/// The dashboard with the fixture loaded and the first row selected.
fn fixture() -> App {
    let mut app = tests::test_app();
    app.hidden_columns = Vec::new();
    app.launch_root = Some("/nonexistent".into());
    // `Quota::default` lists one pending entry per profile found under
    // `$HOME`, so a developer with a second Claude login drew an extra column.
    let pending = || {
        vec![cctop_core::quota::ProfileQuota {
            profile: "default".into(),
            status: cctop_core::quota::ProviderStatus::Pending,
            source: cctop_core::config::AccountSource::Directory,
        }]
    };
    app.quota = cctop_core::quota::Quota {
        fetched: false,
        claude: pending(),
        codex: pending(),
    };

    app.sessions = sessions();
    app.loaded = true;
    app.stats = Stats {
        total: 4,
        total_claude: 3,
        total_codex: 1,
        active_1h: 2,
        active_24h: 3,
        active_7d: 4,
        running: 2,
        total_input: 2_472_000,
        total_output: 72_300,
        total_cpu: 3.2,
        total_memory: 592 * 1024 * 1024,
        total_tools: 418,
        spend_total: 28.51,
        spend_claude: 21.48,
        spend_codex: 7.03,
        spend_hour: 1.25,
        spend_today: 8.97,
        spend_week: 28.51,
        spend_month: 28.51,
        spend_per_min: 0.04,
        top_today: vec![("web".into(), 6.10), ("api".into(), 2.87)],
        models_today: vec![
            ("claude-opus-4-1".into(), 6.10),
            ("claude-sonnet-4-5".into(), 2.87),
        ],
        ..Default::default()
    };
    app.refilter();
    app.selected = 0;
    // Processes rather than Info, the tab a fresh start opens on: Info names
    // the account signed in on this machine (read from `~/.claude.json`) and
    // prints the start time in the local timezone, and neither belongs in a
    // file every machine has to reproduce.
    app.bottom_tab = tab("Processes");
    app.panel_key = app.sessions[0].key();
    app.panel_data = Some(web_data());
    app
}

fn tab(name: &str) -> usize {
    panels::TABS
        .iter()
        .position(|t| *t == name)
        .unwrap_or_else(|| panic!("no {name} tab"))
}

fn draw(app: &mut App, (cols, rows): (u16, u16)) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(cols, rows)).expect("backend");
    terminal
        .draw(|frame| {
            render::draw(frame, app);
        })
        .expect("draw");
    terminal.backend().buffer().clone()
}

/// The frame as the characters on it, one line per row.
///
/// Trailing blanks are trimmed, because an empty cell and a space are the same
/// on screen and a diff of invisible whitespace helps nobody. The continuation
/// cell behind a wide character has an empty symbol, so joining symbols keeps
/// every row its true width.
///
/// A hyperlink is read as its label, as a screen shows it: the escape
/// sequence and the URL behind it are the terminal's business, and a
/// snapshot that held them would be one long line of percent-encoding.
fn text(buffer: &Buffer) -> String {
    super::hyperlink::visible(buffer)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The frame's styles as a grid of letters, with a legend.
///
/// Each distinct (fg, bg, modifier) gets a letter in order of first
/// appearance, and the default style a `.`, so the grid lines up with the
/// text snapshot cell for cell. A change of colour then reads as a changed
/// letter at the place it changed, rather than as a wall of escape codes.
fn styles(buffer: &Buffer) -> String {
    const MARKS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let area = buffer.area;
    let mut seen: Vec<(Color, Color, Modifier)> = Vec::new();
    let mut grid = Vec::new();
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        for x in area.left()..area.right() {
            let cell = &buffer[(x, y)];
            let key = (cell.fg, cell.bg, cell.modifier);
            let plain = key == (Color::Reset, Color::Reset, Modifier::empty());
            let mark = match plain {
                true => '.',
                false => {
                    let at = seen.iter().position(|k| *k == key).unwrap_or_else(|| {
                        seen.push(key);
                        seen.len() - 1
                    });
                    MARKS.chars().nth(at).unwrap_or('?')
                }
            };
            line.push(mark);
        }
        grid.push(line.trim_end_matches('.').to_string());
    }
    let legend = seen
        .iter()
        .enumerate()
        .map(|(i, (fg, bg, modifier))| {
            format!(
                "{} fg={fg:?} bg={bg:?} mod={modifier:?}",
                MARKS.chars().nth(i).unwrap_or('?')
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{}\n\n{legend}", grid.join("\n"))
}

/// One SGR parameter list for a colour, `base` being 30 for the foreground
/// and 40 for the background.
fn sgr_colour(colour: Color, base: u8) -> Option<String> {
    let bright = base + 60;
    Some(match colour {
        Color::Reset => return None,
        Color::Black => format!("{base}"),
        Color::Red => format!("{}", base + 1),
        Color::Green => format!("{}", base + 2),
        Color::Yellow => format!("{}", base + 3),
        Color::Blue => format!("{}", base + 4),
        Color::Magenta => format!("{}", base + 5),
        Color::Cyan => format!("{}", base + 6),
        Color::Gray => format!("{}", base + 7),
        Color::DarkGray => format!("{bright}"),
        Color::LightRed => format!("{}", bright + 1),
        Color::LightGreen => format!("{}", bright + 2),
        Color::LightYellow => format!("{}", bright + 3),
        Color::LightBlue => format!("{}", bright + 4),
        Color::LightMagenta => format!("{}", bright + 5),
        Color::LightCyan => format!("{}", bright + 6),
        Color::White => format!("{}", bright + 7),
        Color::Indexed(i) => format!("{};5;{i}", base + 8),
        Color::Rgb(r, g, b) => format!("{};2;{r};{g};{b}", base + 8),
    })
}

/// The frame as a terminal would print it, escape codes and all.
///
/// Not a snapshot: the documentation's pictures of the TUI are these frames,
/// rasterised by `docs/assets/frames.py`, so they show the fixture's made-up
/// sessions rather than whatever is on the machine taking them.
fn ansi(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        let mut last = None;
        for x in area.left()..area.right() {
            let cell = &buffer[(x, y)];
            let key = (cell.fg, cell.bg, cell.modifier.contains(Modifier::BOLD));
            if last != Some(key) {
                let mut codes = vec!["0".to_string()];
                codes.extend(key.2.then(|| "1".to_string()));
                codes.extend(sgr_colour(key.0, 30));
                codes.extend(sgr_colour(key.1, 40));
                out.push_str(&format!("\x1b[{}m", codes.join(";")));
                last = Some(key);
            }
            out.push_str(cell.symbol());
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

/// Snapshot `app` at both sizes, named `<name>_<cols>x<rows>`.
///
/// With `CCTOP_FRAMES` set to a directory, the large frame is also written
/// there in colour as `<name>.ansi`, for the documentation's pictures.
fn snap(name: &str, app: &mut App) {
    for size in [LARGE, SMALL] {
        // The build on the help's border changes with every commit, which
        // no snapshot can hold; the same width of placeholder keeps the frame.
        let label = super::modals::build_label();
        let buffer = draw(app, size);
        if let (Some(dir), true) = (std::env::var_os("CCTOP_FRAMES"), size == LARGE) {
            let frame = ansi(&buffer).replace(
                &label,
                &format!("{:<w$}", "cctop VERSION", w = label.chars().count()),
            );
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{name}.ansi")),
                frame,
            )
            .expect("write frame");
        }
        let screen = text(&buffer).replace(
            &label,
            &format!("{:<w$}", "cctop VERSION", w = label.chars().count()),
        );
        // Caught here rather than in review: a frame that read this machine's
        // account passes locally, is committed, and fails on every other one.
        assert!(
            !screen.contains("Account "),
            "{name} drew the signed-in account:\n{screen}"
        );
        insta::assert_snapshot!(format!("{name}_{}x{}", size.0, size.1), screen);
    }
}

#[test]
fn dashboard() {
    let mut app = fixture();
    snap("dashboard", &mut app);
}

/// A working agent going round in circles wears `⟳` in the status column
/// instead of the working dot.
#[test]
fn dashboard_looping() {
    let mut app = fixture();
    let row = &mut app.sessions[0];
    assert!(row.is_running(), "the first fixture row is the live one");
    row.activity_state = cctop_core::session::ActivityState::Working;
    row.stuck.repeat = Some(cctop_core::stuck::Repeat {
        tool: "Bash".into(),
        call: "cargo test".into(),
        count: 4,
        first: "2026-11-06T10:00:00Z".into(),
        last: "2026-11-06T10:04:00Z".into(),
    });
    app.refilter();
    snap("dashboard_looping", &mut app);
}

/// Colour is most of what the dashboard says — age, cost, context pressure —
/// so it gets a style snapshot as well. Once, at the large size: the grid is
/// long, and the small one would repeat it.
#[test]
fn dashboard_styles() {
    let mut app = fixture();
    let buffer = draw(&mut app, LARGE);
    insta::assert_snapshot!(styles(&buffer));
}

/// The Overview's sparklines and the Performance tab's line charts drawn in
/// octants, the set that needs a font with the Unicode 16 blocks. Braille is
/// every other frame here, so this is the one that shows what the choice
/// changes.
///
/// A triangle wave rather than anything with `sin` in it: a libm that rounds
/// one sample differently would move a dot, and the frame must be the same on
/// every machine.
#[test]
fn octant_charts() {
    let mut app = fixture();
    let wave = |n: usize, period: usize, top: f64| -> Vec<f64> {
        (0..n)
            .map(|i| {
                let t = i % period;
                let up = t.min(period - t) as f64;
                top * up / (period / 2) as f64
            })
            .collect()
    };
    for v in wave(120, 24, 80.0) {
        app.global_cpu.push(v);
    }
    for v in wave(60, 10, 0.2) {
        app.global_spend.push(v);
    }
    let key = app.sessions[0].key();
    let mut cpu = spark::History::default();
    let mut mem = spark::History::default();
    for (c, m) in wave(200, 40, 90.0).into_iter().zip(wave(200, 64, 400.0)) {
        cpu.push(c);
        mem.push(m + 100.0);
    }
    app.cpu_history.insert(key.clone(), cpu);
    app.mem_history.insert(key, mem);
    app.bottom_tab = tab("Performance");
    spark::set_glyphs(spark::Glyphs::Octant);
    snap("octant_charts", &mut app);
}

#[test]
fn help_modal() {
    let mut app = fixture();
    app.mode = Mode::Help;
    snap("help", &mut app);
}

/// The settings page on its own tab, and the same page with a filter over it.
///
/// Both, because the two things that make the page work are invisible in a
/// single frame: that it is a tab with the whole frame rather than a box over
/// the table, and that sixty-odd rows are navigable because they can be
/// filtered.
#[test]
fn settings_page() {
    use super::connect::{Connected, Row, Setup, Typing};
    use super::settings::Item;
    use cctop_core::cloudflare::Zone;
    use cctop_core::cloudflare::access::{Invite, Level, Settings};
    use cctop_core::tunnel::Account;
    let mut app = fixture();
    app.settings_open = true;
    snap("settings", &mut app);

    // A filter that matches only the alerts, so the cursor staying inside the
    // narrowed page is held in a frame as well as in a test.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "alert when".into();
    snap("settings_filtered", &mut app);

    // The daily archive: what it does is said before it is switched on, and
    // what became of the last run after.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "archive".into();
    snap("settings_archive_off", &mut app);
    app.settings = cctop_core::settings::Settings::parse("[settings]\nauto_archive = true\n");
    let now = cctop_core::util::now_ms();
    let run = serde_json::json!({
        "started_ms": now - 3 * 3_600_000, "finished": true,
        "archived": 41, "copied": 3, "saved": 96 << 20,
        "failed": {"not enough free disk space": 2},
        "at_risk": {"/w/a.jsonl": now + 86_400_000, "/w/b.jsonl": now},
    });
    app.archived = Some(std::sync::Arc::new(serde_json::from_value(run).unwrap()));
    snap("settings_archive_warns", &mut app);
    // And on the footer, where it is seen without looking for it.
    app.settings_open = false;
    snap("dashboard_archive_warns", &mut app);

    // The tunnel section with nothing connected: the two ways in.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "tunnel".into();
    snap("settings_tunnel", &mut app);

    // Connected, with Access on and two invites, the cursor on remove and
    // remove asking. Every address is made up, and the token never shows.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "tunnel".into();
    app.connected = Some(Connected::from(&Account {
        token: "eyJhIjoi-made-up".into(),
        hostname: Some("cctop.example.com".into()),
        share_hostname: Some("cctop-share.example.com".into()),
        account_id: Some("acct1".into()),
        zone_id: Some("zone1".into()),
        tunnel_id: Some("tunnel1".into()),
        api_token: Some("made-up-api-token".into()),
        access: Some(Box::new(Settings {
            owner: "owner@example.com".into(),
            invites: vec![
                Invite {
                    who: "@example.com".into(),
                    level: Level::Read,
                },
                Invite {
                    who: "boss@example.org".into(),
                    level: Level::Full,
                },
            ],
            link_hostname: Some("cctop-link.example.com".into()),
            ..Settings::default()
        })),
        ..Account::default()
    }));
    app.settings_cursor = app
        .settings_shown()
        .iter()
        .position(|i| *i == Item::Tunnel(Row::Remove))
        .expect("a remove row");
    app.cf.confirm = Some(Row::Remove);
    snap("settings_tunnel_connected", &mut app);

    // The same account served over it, its link drawn as a QR code over the
    // Overview and the pane: whole where they have the rows, said not to fit
    // where they have not. The token in the link is made up.
    app.cf.confirm = None;
    app.serving = Some(super::share::Served {
        local: "http://127.0.0.1:7777/?t=f3a9c2e17b4d0a6658e1c3b7d92f4e05".into(),
        public: Some("https://cctop.example.com/?t=f3a9c2e17b4d0a6658e1c3b7d92f4e05".into()),
        tunnel_fallback: None,
        readonly: String::new(),
        actions: true,
        publish: Box::new(|_, _, _| {}),
        news: std::sync::mpsc::channel().1,
    });
    app.cf.qr = Some(super::connect::QrOf::Dashboard);
    snap("settings_tunnel_qr", &mut app);

    // A login being waited for, drawn with `q`. Its link is the real shape —
    // the store and a 32-byte key, escaped — because that length, not the
    // dashboard's, is what decides whether a terminal can show it. The key is
    // made up.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "tunnel".into();
    app.cf.setup = Some(Setup::LoggingIn {
        url: "https://dash.cloudflare.com/argotunnel?aud=&callback=\
              https%3A%2F%2Flogin.cloudflareaccess.org%2F\
              q7Lx0bVd2mKp9RfT3wYc8NhJ5sGa1ZeU4oIi6EyQnWk%3D"
            .into(),
    });
    app.settings_cursor = app
        .settings_shown()
        .iter()
        .position(|i| *i == Item::Tunnel(Row::Login))
        .expect("a login row");
    app.cf.qr = Some(super::connect::QrOf::Login);
    snap("settings_tunnel_login_qr", &mut app);

    // A setup half done: two domains to cycle, and the name open to create.
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "tunnel".into();
    let zone = |name: &str| Zone {
        id: format!("id-{name}"),
        name: name.to_string(),
        account_id: "acct".to_string(),
        active: true,
    };
    app.cf.setup = Some(Setup::Picked {
        auth: "made-up-api-token".into(),
        zones: vec![zone("example.com"), zone("example.org")],
        at: 0,
        hostname: "cctop-box.example.com".into(),
    });
    app.settings_cursor = app
        .settings_shown()
        .iter()
        .position(|i| *i == Item::Tunnel(Row::SetupHostname))
        .expect("a hostname row");
    app.cf.typing = Some(Typing::SetupHostname);
    app.settings_input = Some("cctop-box.example.com".into());
    snap("settings_tunnel_setup", &mut app);
}

/// A binding is drawn as a cap, which no text frame can show — and the footer
/// at the bottom of the very same frame has drawn its keys as caps all along,
/// so this is the one place the page and the footer could have disagreed
/// without anybody noticing. Filtered to the bindings, because on an unfiltered
/// page the `[keys]` section is below the fold and a style snapshot of rows
/// nobody can see proves nothing.
/// The schedules, filtered to: one on with its next run, one switched off, and
/// the line that adds another — the cursor on the first.
#[test]
fn settings_schedules() {
    use super::schedules::ScheduleRow;
    use super::settings::Item;
    use cctop_core::schedule::Schedule;
    let mut app = fixture();
    app.settings_open = true;
    let schedule = |name: &str, when: &str, harness: &str, enabled: bool| Schedule {
        name: name.into(),
        when: when.into(),
        dir: "~/src/app".into(),
        harness: harness.into(),
        account: None,
        model: None,
        prompt: "Bump outdated dependencies and run the tests".into(),
        enabled,
    };
    app.schedules = vec![
        ScheduleRow {
            schedule: schedule("deps", "Mon..Fri 08:00", "claude", true),
            next: Some("Fri 2026-11-06 08:00:00 NZDT".into()),
        },
        ScheduleRow {
            schedule: schedule("triage", "daily", "codex", false),
            next: None,
        },
    ];
    app.settings_filter = "schedule".into();
    app.settings_cursor = app
        .settings_shown()
        .iter()
        .position(|i| *i == Item::Schedule(0))
        .expect("the schedule's row");
    snap("settings_schedules", &mut app);
}

#[test]
fn settings_keys_styles() {
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "quit".into();
    let buffer = draw(&mut app, LARGE);
    insta::assert_snapshot!(styles(&buffer));
}

/// And what the filter's own mark looks like, which a text frame cannot show
/// at all. Narrowed to one row, so the grid is short enough to read.
#[test]
fn settings_filtered_styles() {
    let mut app = fixture();
    app.settings_open = true;
    app.settings_filter = "alert_cost".into();
    let buffer = draw(&mut app, LARGE);
    insta::assert_snapshot!(styles(&buffer));
}

/// The settings page's colours, which the text snapshots cannot carry: each
/// value type in its own ink, a bool green or red, and the wash a set value
/// gets behind it.
///
/// Two values are set on the fixture for the wash, because the page draws only
/// defaults otherwise and a highlight nobody can see is one the snapshot would
/// happily let regress. A number and a bool, so both readings are pinned: the
/// wash over a type colour, and a true toggle as `[x]` plus its green.
#[test]
fn settings_styles() {
    let mut app = fixture();
    app.settings_open = true;
    app.settings.notify = Some(true);
    app.settings.idle_after = Some(3.0);
    let buffer = draw(&mut app, LARGE);
    insta::assert_snapshot!(styles(&buffer));
}

#[test]
fn context_panel() {
    let mut app = fixture();
    app.bottom_tab = tab("Context");
    snap("context", &mut app);
}

/// The Changes panel with the first file's diff open: the base on the first
/// line, the counts, and each kind of row. The answer is put in place rather
/// than read, since a read is git in a checkout, and the fixture's directories
/// do not exist.
#[test]
fn changes_panel() {
    let mut app = fixture();
    app.bottom_tab = tab("Changes");
    app.changes.result = Some(Ok(Some(super::changes::sample())));
    app.changes.open = Some("src/app.rs".into());
    snap("changes", &mut app);
}

/// The Changes panel's checkpoint list, the cursor on the second: how far
/// each is from now, and the one from before the agent committed marked.
#[test]
fn checkpoints_panel() {
    let mut app = fixture();
    app.bottom_tab = tab("Changes");
    app.changes.view = super::changes::View::Checkpoints;
    app.changes.survey = Some(Ok(Some(super::changes::sample_survey())));
    app.changes.point = 1;
    snap("checkpoints", &mut app);
}

/// The confirmation before a rewind to a checkpoint from before a commit:
/// the files, what is left alone, and the way back.
#[test]
fn rewind_confirm() {
    let mut app = fixture();
    app.bottom_tab = tab("Changes");
    app.changes.view = super::changes::View::Confirm;
    app.changes.survey = Some(Ok(Some(super::changes::sample_survey())));
    app.changes.point = 2;
    snap("rewind_confirm", &mut app);
}

/// A filter that is on narrows the table and brings `Esc` onto the footer.
#[test]
fn filter_active() {
    let mut app = fixture();
    app.search = "web".into();
    app.refilter();
    snap("filter_active", &mut app);
}

/// Two other machines on the account put the selector in the table's title,
/// and picking one narrows the table to its rows.
#[test]
fn machine_selector() {
    let mut app = fixture();
    for (host, id) in [("desktop", "d1"), ("procdb", "p1"), ("procdb", "p2")] {
        let mut s = session(
            id,
            "/srv/api",
            "claude-sonnet-4-5",
            Age::minutes(3),
            Age::minutes(120),
        );
        s.remote = Some(cctop_core::session::Remote {
            host: host.into(),
            ..Default::default()
        });
        app.remotes.entry(host.into()).or_default().push(s);
    }
    // Merging recomputes the totals, and the CPU share is over this
    // machine's cores; the fixture's figure keeps the frame the same on every
    // machine. The month's chart is bucketed by that month's length — 28 to 31
    // cells — so it is pinned to 31 here too, or the frame would change with
    // the calendar and pass only in January.
    let cpu = app.stats.total_cpu;
    app.merge_remotes();
    app.stats.total_cpu = cpu;
    if app.stats.monthly_daily.len() < 31 {
        app.stats.monthly_daily.resize(31, 0.0);
    }
    app.pick_machine(crate::machine::Machine::Host("procdb".into()));
    // Off Info, which a remote row falls back to, for the reason the fixture
    // is: it names the account signed in on whatever machine runs the test.
    app.bottom_tab = tab("Cost");
    // The fixture's extraction is the local row's; the remote one under the
    // cursor is still being read from its machine.
    app.panel_data = None;
    snap("machine_selector", &mut app);
}

/// The marks for a session already open in a tab: `▣` on `web`, whose agent a
/// tab on this machine holds, and on procdb's `p2`, open here in a tab of its
/// own; `□` on procdb's `p1`, which only its machine has a tab on; none on
/// procdb's `p3`.
#[test]
fn tab_marks() {
    let mut app = fixture();
    app.sessions[0].in_tab = true;
    for (id, in_tab) in [("p1", true), ("p2", false), ("p3", false)] {
        let mut s = session(
            id,
            &format!("/srv/{id}"),
            "claude-sonnet-4-5",
            Age::minutes(3),
            Age::minutes(120),
        );
        s.in_tab = in_tab;
        s.remote = Some(cctop_core::session::Remote {
            host: "procdb".into(),
            ..Default::default()
        });
        app.remotes.entry("procdb".into()).or_default().push(s);
    }
    let mut pane = tabs::Pane::for_test("procdb · p2");
    pane.resumed = Some(cctop_core::remote_open::tab_name("procdb", "claude", "p2"));
    app.tabs.push(tabs::Tab::new(pane));
    // Pinned as `machine_selector` pins them, for the same reasons.
    let cpu = app.stats.total_cpu;
    app.merge_remotes();
    app.stats.total_cpu = cpu;
    if app.stats.monthly_daily.len() < 31 {
        app.stats.monthly_daily.resize(31, 0.0);
    }
    snap("tab_marks", &mut app);
}

/// The search box open mid-typing, over the table it is narrowing.
#[test]
fn search_typing() {
    let mut app = fixture();
    app.mode = Mode::Search;
    app.search = "ap".into();
    app.refilter();
    snap("search_typing", &mut app);
}

/// The recall view over the table, answered on words alone — so the line
/// saying the meaning half is missing, and how to get it, is in the frame —
/// with the second passage selected.
#[test]
fn recall_view() {
    use cctop_core::recall::{Passage, Recall};
    let passage =
        |id: &str, harness: &str, dir: &str, day: &str, title: &str, text: &str| Passage {
            session_id: id.into(),
            harness: harness.into(),
            provider: harness.into(),
            directory: format!("/nonexistent/{dir}"),
            title: Some(title.into()),
            last_active: format!("{day}T10:00:00Z"),
            passage: Some(3),
            text: text.into(),
            matched: "words",
        };
    let mut app = fixture();
    app.mode = Mode::Recall;
    let mut view = super::recall::RecallView::default();
    view.query = "sharded cache".into();
    view.answer = Some(Recall {
        query: "sharded cache".into(),
        passages: vec![
            passage(
                "11111111-aaaa-4000-8000-000000000001",
                "claude",
                "web",
                "2026-10-01",
                "Cache layout",
                "We chose a sharded cache because the single file grew past 120 MB and every \
                 refresh rewrote all of it.\nThe shard key is the provider.",
            ),
            passage(
                "22222222-bbbb-4000-8000-000000000002",
                "codex",
                "api",
                "2026-09-14",
                "Why is startup slow",
                "…profiling showed the cache load at 400 ms. Sharding it would let a refresh \
                 touch one file; the cache is read whole today.",
            ),
            passage(
                "33333333-cccc-4000-8000-000000000003",
                "claude",
                "web",
                "2026-08-30",
                "Refactor loader",
                "No mention of the words, found by what it is about.",
            ),
        ],
        topical: false,
        sessions_matched: 3,
        elsewhere: 0,
    });
    view.selected = 1;
    app.recall = Some(view);
    snap("recall_view", &mut app);
}

#[test]
fn sort_modal() {
    let mut app = fixture();
    app.mode = Mode::SortBy;
    snap("sort", &mut app);
}

#[test]
fn row_menu() {
    let mut app = fixture();
    app.mode = Mode::RowMenu;
    snap("row_menu", &mut app);
}

/// The handoff picker for a Claude session on its `work` account: every
/// (agent, account) pair but that one, so `claude · default` is offered and
/// `claude · work` is not, and the column beside each agent says whose
/// subscription it would spend.
#[test]
fn handoff_picker() {
    use cctop_core::handoff::Target;
    let mut app = fixture();
    let to = |agent: &str, account: Option<&str>| Target {
        agent: agent.into(),
        account: account.map(str::to_string),
    };
    app.pending_brief = Some("/home/me/.cache/cctop/handoff/web.md".into());
    app.open_handoff(vec![
        to("claude", Some("default")),
        to("codex", Some("default")),
        to("codex", Some("spare")),
        to("opencode", None),
    ]);
    app.launch_cwd = Some("/home/me/src/web".into());
    app.launch_cursor = 2;
    snap("handoff_picker", &mut app);
}

/// The new-tab launcher pointed at a directory on an ssh host: the line says
/// `in host:path`, codex is greyed with why it cannot go there, and the reason
/// is spelled out under the list while it is the one picked.
#[test]
fn new_tab_remote() {
    use super::location::RemoteTarget;
    let mut app = fixture();
    app.launch_offer = vec![
        tabs::Choice::Start(vec!["claude".into()]),
        tabs::Choice::Start(vec!["codex".into()]),
        tabs::Choice::Start(vec!["opencode".into()]),
    ];
    app.launch_into = LaunchInto::Tab;
    app.launch_remote = Some(RemoteTarget {
        host: "procdb".into(),
        path: "~/proj".into(),
        resolved: Some("/home/me/proj".into()),
        facts: None,
        problem: None,
        unchecked: None,
        peer: false,
    });
    app.launch_cursor = 1;
    app.mode = Mode::Launch;
    snap("new_tab_remote", &mut app);
}

/// The new-tab launcher pointed at a project on a sibling cctop: the line
/// says it goes through the tunnel, the agents are offered with no sandbox
/// to need, and the shell is offered as the sibling's own, named `shell`
/// rather than after this machine's.
#[test]
fn new_tab_peer() {
    use super::location::RemoteTarget;
    let mut app = fixture();
    app.launch_offer = vec![
        tabs::Choice::Start(vec!["claude".into()]),
        tabs::Choice::Start(vec!["codex".into()]),
        tabs::Choice::Start(vec!["/bin/sh".into()]),
    ];
    app.launch_into = LaunchInto::Tab;
    app.launch_remote = Some(RemoteTarget {
        host: "computer36".into(),
        path: "/srv/api".into(),
        resolved: None,
        facts: None,
        problem: None,
        unchecked: Some("computer36 checks it".into()),
        peer: true,
    });
    app.launch_cursor = 2;
    app.mode = Mode::Launch;
    snap("new_tab_peer", &mut app);
}

/// The launcher with launches to start again: each row in full, on as many
/// lines as that takes — YOLO in the colour of a warning, the account, the
/// machine and how it is reached — and one that cannot be, with why.
#[test]
fn new_tab_recent() {
    use super::recent::Recent;
    use cctop_core::recent::{Place, RecentLaunch};
    let mut app = fixture();
    let here = RecentLaunch {
        place: Place::Here,
        host: None,
        dir: "/srv/web".into(),
        agent: "claude".into(),
        account: Some("work".into()),
        model: Some("opus".into()),
        permissions: "bypass".into(),
        count: 3,
        last: 0,
    };
    let there = RecentLaunch {
        place: Place::Peer,
        host: Some("computer36".into()),
        dir: "/srv/a-long-way-down/to/the/one/folder/where/the/api/lives".into(),
        agent: "codex".into(),
        account: None,
        model: None,
        permissions: "ask".into(),
        ..here.clone()
    };
    let left = RecentLaunch {
        dir: "/srv/old".into(),
        agent: "shell".into(),
        ..there.clone()
    };
    app.launch_offer = vec![
        tabs::Choice::Start(vec!["codex".into()]),
        tabs::Choice::Start(vec!["/bin/sh".into()]),
    ];
    for (n, (launch, gone)) in [
        (here, None),
        (there, None),
        (left, Some("computer36 is offline".to_string())),
    ]
    .into_iter()
    .enumerate()
    {
        app.launch_offer
            .push(tabs::Choice::Recent(Box::new(Recent { n, launch, gone })));
    }
    app.launch_into = LaunchInto::Tab;
    app.launch_cursor = 2;
    app.mode = Mode::Launch;
    snap("new_tab_recent", &mut app);

    // Too short for all of it: the last is not whole, so its key is not live.
    draw(&mut app, (80, 14));
    assert_eq!(*app.recent_drawn.borrow(), [0]);
}

/// The directory field with a sibling on the Cloudflare account offered
/// beside the ssh hosts, then that sibling in the field, offering the
/// projects its rows report.
#[test]
fn launch_cwd_peers() {
    use super::location::{Hit, PeerHost};
    let mut app = fixture();
    app.launch_offer = vec![tabs::Choice::Start(vec!["/bin/sh".into()])];
    app.launch_cursor = 0;
    app.launch_cwd_input.clear();
    app.peer_hosts = vec![PeerHost {
        name: "computer36".into(),
        offline: None,
    }];
    app.launch_cwd_hits = vec![
        Hit::Dir("/home/me/src/web".into()),
        Hit::Peer {
            name: "computer36".into(),
            offline: None,
        },
        Hit::Host {
            name: "devbox".into(),
            aliases: vec![],
        },
    ];
    app.launch_cwd_pick = Some(1);
    app.mode = Mode::LaunchCwd;
    snap("launch_cwd_peers", &mut app);

    let remote = |path: &str| Hit::Remote {
        host: "computer36".into(),
        path: path.into(),
        problem: None,
    };
    app.launch_cwd_input.set("computer36:".to_string());
    app.launch_cwd_hits = vec![remote("/srv/api"), remote("/home/me/notes")];
    app.launch_cwd_pick = None;
    snap("launch_cwd_peer_projects", &mut app);
}

/// A harness's options: its model, its permission setting — YOLO in the
/// colour of a warning — and a worktree, which is greyed with why where the
/// launch is not into a repository; under them, where it starts and the
/// command Enter runs. Codex, whose account line shows only on a machine
/// with two accounts, which this snapshot cannot depend on.
#[test]
fn launch_options() {
    use cctop_core::launch_opts::{Options, Permissions};
    // The account line is the machine's: drawn on one with two Codex
    // logins, and a snapshot cannot depend on which machine it runs on.
    if cctop_core::config::launchable_for(Provider::Codex).len() > 1 {
        return;
    }
    let mut app = fixture();
    app.launch_offer = vec![
        tabs::Choice::Start(vec!["claude".into()]),
        tabs::Choice::Start(vec!["codex".into()]),
    ];
    app.launch_cursor = 1;
    app.launch_root = None;
    app.launch_cwd = Some("/nonexistent/web".into());
    app.launch_options.insert(
        "codex".into(),
        super::harness_opts::HarnessOptions {
            options: Options {
                model: Some("gpt-5-codex".into()),
                permissions: Permissions::Bypass,
            },
            branch: None,
        },
    );
    app.mode = Mode::LaunchOptions;
    app.launch_opt_cursor = 1;
    snap("launch_options", &mut app);

    // Back in the list, the row says what is set.
    app.mode = Mode::Launch;
    snap("launch_options_summary", &mut app);
}

/// A harness's options for an agent started on a sibling: the account line
/// offers the sibling's accounts, as it named them, never this machine's —
/// and the list under it says which one, the same way.
#[test]
fn launch_options_peer_account() {
    use super::location::RemoteTarget;
    let mut app = fixture();
    app.launch_offer = vec![
        tabs::Choice::Start(vec!["claude".into()]),
        tabs::Choice::Start(vec!["codex".into()]),
    ];
    app.launch_cursor = 0;
    app.launch_remote = Some(RemoteTarget {
        host: "computer40".into(),
        path: "/srv/api".into(),
        resolved: None,
        facts: None,
        problem: None,
        unchecked: Some("computer40 checks it".into()),
        peer: true,
    });
    cctop_core::peer::set_accounts("computer40", "claude", &["default", "work"]);
    app.launch_peer_picked
        .insert(("computer40".into(), Provider::Claude), "work".into());
    app.mode = Mode::LaunchOptions;
    app.launch_opt_cursor = 1;
    snap("launch_options_peer_account", &mut app);

    app.mode = Mode::Launch;
    snap("launch_options_peer_account_list", &mut app);
}

/// The directory field before anything is typed: the projects, then the ssh
/// hosts as `name:`, with their other names beside them.
#[test]
fn launch_cwd_hosts() {
    use super::location::Hit;
    let mut app = fixture();
    // A plain shell, which has no accounts: a `claude` row would add an
    // `as <account>` line only on a machine that has some.
    app.launch_offer = vec![tabs::Choice::Start(vec!["/bin/sh".into()])];
    app.launch_cursor = 0;
    app.launch_cwd_input.clear();
    app.launch_cwd_hits = vec![
        Hit::Dir("/home/me/src/web".into()),
        Hit::Dir("/home/me/src/api".into()),
        Hit::Host {
            name: "nz-b-procurementdb1".into(),
            aliases: vec!["procdb".into()],
        },
        Hit::Host {
            name: "devbox".into(),
            aliases: vec![],
        },
    ];
    app.launch_cwd_pick = Some(2);
    app.mode = Mode::LaunchCwd;
    snap("launch_cwd_hosts", &mut app);
}

/// A host in the field: its directories completed like local ones, one marked
/// with why the agent could not work in it — and, for a host that would need a
/// prompt, the line that says so instead of a list.
#[test]
fn launch_cwd_remote() {
    use super::location::{Conn, Dir, Hit, HostState};
    let mut app = fixture();
    // A plain shell, which has no accounts: a `claude` row would add an
    // `as <account>` line only on a machine that has some.
    app.launch_offer = vec![tabs::Choice::Start(vec!["/bin/sh".into()])];
    app.launch_cursor = 0;
    let listed = HostState {
        conn: Conn::Ready {
            home: "/home/me".into(),
        },
        repos: Some(Vec::new()),
        agents: Some(Vec::new()),
        dirs: [(
            "~/src".to_string(),
            Dir::Listed(cctop_core::remote_fs::Listing::default()),
        )]
        .into_iter()
        .collect(),
    };
    app.ssh_states.insert("procdb".into(), listed);
    app.launch_cwd_input.set("procdb:~/src/".to_string());
    let remote = |path: &str, problem: Option<&str>| Hit::Remote {
        host: "procdb".into(),
        path: path.into(),
        problem: problem.map(str::to_string),
    };
    app.launch_cwd_hits = vec![
        remote("~/src/api", None),
        remote("~/src/cctop", Some("read-only on the host")),
        remote("~/src/web", None),
    ];
    app.mode = Mode::LaunchCwd;
    snap("launch_cwd_remote", &mut app);

    app.ssh_states.insert(
        "devbox".into(),
        HostState {
            conn: Conn::Offline("needs a password or key prompt".into()),
            repos: None,
            agents: None,
            dirs: Default::default(),
        },
    );
    app.launch_cwd_input.set("devbox:~/src".to_string());
    app.launch_cwd_hits.clear();
    snap("launch_cwd_offline", &mut app);
}

#[test]
fn new_worktree() {
    let mut app = fixture();
    app.worktree_base = "/home/me/src/cctop/.claude/worktrees/side".into();
    app.worktree_repo = "/home/me/src/cctop".into();
    app.worktree_input = "try-fork".into();
    app.mode = Mode::NewWorktree;
    snap("new_worktree", &mut app);
}

/// `X`'s last look: where it lands, the directory editable, and that the
/// agent here stops.
#[test]
fn move_confirm() {
    let mut app = fixture();
    let plan = super::moving::sample();
    app.moving.dir = plan.placement.dir.clone().into();
    app.moving.plan = Some(Box::new(plan));
    app.mode = Mode::MoveConfirm;
    snap("move_confirm", &mut app);
}

/// `p`'s title box, over a checkout with work left uncommitted, which the box
/// says again under the field.
#[test]
fn pull_request_title() {
    let mut app = fixture();
    app.pull_request.plan = Some(Box::new(super::pull_request::sample()));
    app.pull_request.title = "Fix the login hint".into();
    app.mode = Mode::PullRequestTitle;
    snap("pull_request_title", &mut app);
}

#[test]
fn delete_confirm() {
    let mut app = fixture();
    // A finished row, since a running one gets the "stop it first" modal
    // instead. Processes is a live-only tab and would fall back to Info, which
    // the fixture never draws, so the panel is the Context tab — and the
    // extraction behind it is this row's own, not `web`'s.
    app.selected = 2;
    app.panel_key = app.sessions[2].key();
    app.panel_data = Some(SessionData::default());
    app.bottom_tab = tab("Context");
    app.confirm_on_selected(Mode::DeleteConfirm);
    snap("delete_confirm", &mut app);
}

/// The idle view, with one session to stop and one it will not: `web` has been
/// quiet for hours but its tree is still busy, `api` has been sitting for a
/// day. The title carries the total, and `K` names both.
#[test]
fn idle_view_and_reclaim() {
    let mut app = fixture();
    app.sessions[0].last_active = ago(Age::hours(9));
    app.sessions[1].last_active = ago(Age::hours(26));
    app.toggle_idle_view();
    // The toast opening it would otherwise cover the corner being pinned.
    app.toasts = Default::default();
    snap("idle_view", &mut app);
    app.batch(super::BatchKind::Reclaim);
    assert_eq!(app.mode, Mode::BatchConfirm);
    snap("idle_reclaim", &mut app);
}

/// The scheduled runs view, and the footer line that leads to it: three runs
/// since the last look — one still working, one done and idle in its tab, one
/// that could not start — and an older skipped one, dimmed below them. The
/// runs are joined to the fixture's rows the way the real view joins them.
#[test]
fn away_view_and_hint() {
    use cctop_core::schedule_log::{Run, Start, summarize};
    let mut app = fixture();
    let run = |name: &str, at: Age, start: Start, dir: &str| Run {
        at: ago(at),
        schedule: name.into(),
        start,
        why: None,
        dir: format!("/nonexistent/{dir}"),
        harness: "claude".into(),
        account: None,
        model: None,
        tab: format!("cctop-schedule-{name}"),
        by_hand: false,
        pid: None,
    };
    let mut failed = run("triage", Age::minutes(30), Start::Failed, "triage");
    failed.why = Some("~/src/triage is not a directory on this machine".into());
    let mut skipped = run("lint", Age::hours(26), Start::Skipped, "web");
    skipped.why = Some("lint's previous run is still going (tab cctop-schedule-lint)".into());
    let runs = vec![
        skipped,
        run(
            "nightly-tests",
            Age::minutes(150) + Age::seconds(5),
            Start::Started,
            "api",
        ),
        run(
            "deps",
            Age::minutes(95) + Age::seconds(5),
            Start::Started,
            "web",
        ),
        failed,
    ];
    let seen = ago(Age::hours(5));
    let mut rows = summarize(&runs, &app.sessions, Some(&seen), Utc::now());
    let deps = rows
        .iter_mut()
        .find(|r| r.run.schedule == "deps")
        .expect("deps");
    assert_eq!(
        deps.session_id.as_deref(),
        Some(app.sessions[0].session_id.as_str())
    );
    deps.files_changed = Some(3);
    deps.last_message = Some("Bumped serde and tokio; running the test suite now.".into());

    app.away.unseen = 3;
    snap("away_hint", &mut app);
    app.show_away(rows);
    snap("away_view", &mut app);
}

/// The worktrees view with one of each state, the mark its finished session
/// wears in the table behind it, and the question before a removal.
#[test]
fn worktrees_view() {
    use crate::worktrees::tests::tree;
    use cctop_core::worktree_state::{Repair, Row, State};
    let mut app = fixture();
    let ended = app.sessions.iter().find(|s| !s.is_running());
    let ended = ended.expect("a finished session").key();
    let ago = |age: Age| Some((Utc::now() - age).timestamp());
    let rows = vec![
        Row {
            agent: Some(app.sessions[0].key()),
            agent_running: true,
            why: "an agent is running in it; 2 files not committed".into(),
            changed: 2,
            touched: ago(Age::seconds(20)),
            ..tree("checkout-fix", State::InUse)
        },
        Row {
            why: "its link to git broke; its branch old-parser is still there".into(),
            repair: Some(Repair::Record {
                branch: "old-parser".into(),
            }),
            touched: ago(Age::days(61)),
            ..tree("old-parser", State::Broken)
        },
        Row {
            agent: Some(ended),
            why: "4 files not committed".into(),
            changed: 4,
            unpushed: 2,
            unmerged: 2,
            build: vec!["target".into()],
            touched: ago(Age::minutes(150)),
            ..tree("docs-pass", State::Uncommitted)
        },
        Row {
            why: "3 commits the default branch does not have".into(),
            unmerged: 3,
            touched: ago(Age::days(3)),
            ..tree("spike", State::Unmerged)
        },
        Row {
            why: "clean, and its work is in the default branch".into(),
            touched: ago(Age::days(9)),
            ..tree("merged", State::Safe)
        },
    ];
    app.got_worktrees(rows);
    snap("worktrees_mark", &mut app);
    app.open_worktrees();
    for (row, mb) in [("checkout-fix", 3100), ("docs-pass", 1800), ("merged", 41)] {
        let path = format!("/nonexistent/repo/.claude/worktrees/{row}");
        app.got_worktree_size(path.into(), mb * 1024 * 1024);
    }
    app.worktrees.selected = 2;
    snap("worktrees_view", &mut app);
    app.worktrees.selected = 4;
    let x = ratatui::crossterm::event::KeyCode::Char('x');
    app.on_key(crate::tests::key(x));
    snap("worktrees_remove", &mut app);
}

/// `P` over three marked rows: `web` and `api` are live and named on the
/// title with their count, `docs` has ended and is named inside with why.
#[test]
fn send_marked() {
    let mut app = fixture();
    app.marked = app.sessions[..3].iter().map(|s| s.key()).collect();
    app.send_marked_prompt();
    assert_eq!(app.mode, Mode::SendKeys);
    app.send_input = "rebase on main and rerun the tests".into();
    snap("send_marked", &mut app);
}

/// A tab whose agent died at once: its last screen, frozen, and the line
/// across the bottom saying how it ended and that any key closes it.
#[test]
fn dead_pane() {
    let mut app = fixture();
    let mut pane = tabs::Pane::for_test("claude");
    pane.view
        .parser
        .process(b"Starting claude...\r\nerror: not logged in - run `claude /login`\r\n");
    pane.dead = Some(tabs::Death {
        code: Some(1),
        signal: None,
        lived: Some(std::time::Duration::from_millis(400)),
        last_line: Some("error: not logged in - run `claude /login`".into()),
    });
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    snap("dead_pane", &mut app);
}

/// An agent's tab with its sidebar: the plan part done, the files it changed
/// and a note — open beside the pane at the wide size, folded to its strip of
/// counts at the narrow one, where the agent cannot spare the columns.
#[test]
fn agent_sidebar() {
    use cctop_core::plan::{Status, Step};
    let mut app = fixture();
    let session = &app.sessions[0];
    let key = session.key();
    let mut pane = tabs::Pane::for_test("claude");
    pane.resumed = Some(cctop_core::rmux::name_for_session(
        session.provider.as_str(),
        &session.session_id,
    ));
    pane.view
        .parser
        .process(b"> wire the refresh into the client\r\n\r\n  Writing tests...\r\n");
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.sync_sidebar();
    let step = |text: &str, status| Step {
        text: text.into(),
        status,
    };
    app.sidebar.plan = vec![
        step("Read auth.rs", Status::Done),
        step("Add token refresh", Status::Done),
        step("Wire into the client", Status::Done),
        step("Write tests", Status::Active),
        step("Update the docs", Status::Pending),
    ];
    let file = |path: &str, added, removed| super::sidebar::File {
        path: path.into(),
        added: Some(added),
        removed: Some(removed),
        untracked: false,
    };
    app.sidebar.files = Some(Ok(vec![
        file("src/auth.rs", 96, 20),
        file("src/client.rs", 41, 9),
        file("tests/auth.rs", 45, 0),
    ]));
    app.notes
        .set(&key, 0, "ask Sam about token expiry")
        .unwrap();
    snap("agent_sidebar", &mut app);
}

/// The sidebar beside an agent on another machine, while that machine's
/// cctop is being asked: it says where the files are coming from.
#[test]
fn agent_sidebar_remote() {
    let mut app = fixture();
    app.sessions[0].remote = Some(cctop_core::session::Remote {
        host: "desktop".into(),
        ..Default::default()
    });
    app.remote_hosts
        .push(cctop_core::fleet::Host::parse("desktop").expect("a host"));
    let session = &app.sessions[0];
    let mut pane = tabs::Pane::for_test("claude");
    pane.transport = Some(cctop_core::reach::Transport::Ssh);
    pane.resumed = Some(cctop_core::remote_open::tab_name(
        "desktop",
        session.provider.as_str(),
        &session.session_id,
    ));
    pane.label = "desktop · fix the login".into();
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.sync_sidebar();
    assert!(app.sidebar.remote.is_some(), "the remote row was not found");
    snap("agent_sidebar_remote", &mut app);
}

/// The sidebar at a width dragged wider than the default.
#[test]
fn agent_sidebar_dragged_wide() {
    let mut app = fixture();
    let session = &app.sessions[0];
    let mut pane = tabs::Pane::for_test("claude");
    pane.resumed = Some(cctop_core::rmux::name_for_session(
        session.provider.as_str(),
        &session.session_id,
    ));
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.sidebar_width = Some(48);
    app.sync_sidebar();
    app.sidebar.files = Some(Ok(vec![super::sidebar::File {
        path: "src/a/rather/long/path/to/the/client.rs".into(),
        added: Some(41),
        removed: Some(9),
        untracked: false,
    }]));
    snap("agent_sidebar_dragged_wide", &mut app);
}

/// A long list of changed files as a tree: the big folder folded to its
/// count, another opened by a click, files indented under their folder.
#[test]
fn agent_sidebar_file_tree() {
    let mut app = fixture();
    let session = &app.sessions[0];
    let key = session.key();
    let mut pane = tabs::Pane::for_test("claude");
    pane.resumed = Some(cctop_core::rmux::name_for_session(
        session.provider.as_str(),
        &session.session_id,
    ));
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.sync_sidebar();
    let file = |path: String, added, removed| super::sidebar::File {
        path,
        added: Some(added),
        removed: Some(removed),
        untracked: false,
    };
    let mut files: Vec<_> = (0..12)
        .map(|i| file(format!("docs/explanation/topic-{i:02}.md"), 20, 4))
        .collect();
    files.extend((0..6).map(|i| file(format!("crates/core/src/mod{i}.rs"), 7, 1)));
    files.push(file("README.md".into(), 2, 1));
    app.sidebar.files = Some(Ok(files));
    // Both start folded (more than five files each); a click opened one.
    app.sidebar_folds
        .entry(key)
        .or_default()
        .insert("crates/core/src".into());
    snap("agent_sidebar_file_tree", &mut app);
}

/// Dragging the border sets the width, kept in the preferences; dragged
/// almost shut it folds; a folded strip dragged out opens at that width; and a
/// double-click goes back to the default.
#[test]
fn dragging_the_sidebar_border_sets_its_width() {
    let mut app = fixture();
    let tab = ratatui::layout::Rect::new(0, 3, 120, 30);
    app.press_sidebar_border(88);
    app.drag_sidebar_border(70);
    assert_eq!(app.sidebar_width, None, "nothing moves until it is let go");
    app.release_sidebar_border(70, tab);
    assert_eq!(app.sidebar_width, Some(50));
    assert_eq!(app.prefs.sidebar_width, Some(50), "kept across runs");
    assert!(!app.sidebar_folded);

    app.sidebar_pressed = None;
    app.press_sidebar_border(70);
    app.release_sidebar_border(110, tab);
    assert!(app.sidebar_folded, "dragged nearly shut, it folds");
    assert_eq!(app.sidebar_width, Some(50));

    app.sidebar_pressed = None;
    app.press_sidebar_border(115);
    app.release_sidebar_border(80, tab);
    assert!(!app.sidebar_folded, "a strip dragged out opens");
    assert_eq!(app.sidebar_width, Some(40));

    app.sidebar_pressed = None;
    app.press_sidebar_border(80);
    app.release_sidebar_border(80, tab);
    app.press_sidebar_border(80);
    assert_eq!(app.sidebar_width, None, "a double-click goes back");
    assert_eq!(app.prefs.sidebar_width, None);
}

/// Moving the focus between an agent and a shell beside it keeps the sidebar
/// where it is, about the agent: drawn or not is the tab's answer, so a click
/// never resizes every pane in it.
#[test]
fn the_sidebar_stays_while_the_focus_moves_to_a_shell() {
    let mut app = fixture();
    let session = &app.sessions[0];
    let mut agent = tabs::Pane::for_test("claude");
    agent.resumed = Some(cctop_core::rmux::name_for_session(
        session.provider.as_str(),
        &session.session_id,
    ));
    let mut tab = tabs::Tab::new(agent);
    tab.panes.push(tabs::Pane::shell_for_test("zsh"));
    app.tabs.push(tab);
    app.tab = 1;
    app.sync_sidebar();
    assert!(app.sidebar_shown_for_test());
    let about = app.sidebar_key_for_test();
    app.tabs[0].focus = 1;
    app.sync_sidebar();
    assert!(
        app.sidebar_shown_for_test(),
        "the shell's focus hid the sidebar"
    );
    assert_eq!(app.sidebar_key_for_test(), about);
}

/// A note being written belongs to the session it was started on: when the
/// sidebar moves to another session, the note is put down, never saved there.
#[test]
fn a_note_is_never_saved_onto_another_session() {
    let mut app = fixture();
    let (first, second) = (app.sessions[0].clone(), app.sessions[1].clone());
    let resumed = |s: &cctop_core::session::Session| {
        let mut pane = tabs::Pane::for_test("claude");
        pane.resumed = Some(cctop_core::rmux::name_for_session(
            s.provider.as_str(),
            &s.session_id,
        ));
        pane
    };
    app.notes.set(&second.key(), 0, "keep me").unwrap();
    app.tabs.push(tabs::Tab::new(resumed(&first)));
    app.tabs.push(tabs::Tab::new(resumed(&second)));
    app.tab = 1;
    app.sync_sidebar();
    app.edit_note();
    assert_eq!(app.mode, Mode::Note);
    // The focus moves on — a key that switches tabs, as a click can no longer.
    app.tab = 2;
    app.sync_sidebar();
    assert_eq!(app.mode, Mode::List, "the note followed the focus");
    assert_eq!(app.notes.of(&second.key()), ["keep me"]);
}

/// A right-click's paste lands in the pane it was asked from, by its process,
/// and only one read is out at a time.
#[test]
fn a_paste_lands_only_in_the_pane_that_asked() {
    #[derive(Clone, Default)]
    struct Written(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Written {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let written = Written::default();
    let mut app = fixture();
    let mut pane = tabs::Pane::for_test("claude");
    pane.view = cctop_core::attach::Attach::for_test_into(Box::new(written.clone()));
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.clipboard_pending = true;
    // Another pane's answer, after the one clicked was closed: dropped.
    app.got_clipboard(9999, Ok("rm -rf /".into()));
    assert!(!app.clipboard_pending, "the read is over either way");
    assert!(written.0.lock().unwrap().is_empty());
    app.got_clipboard(4321, Ok("hello".into()));
    assert!(String::from_utf8_lossy(&written.0.lock().unwrap()).contains("hello"));
}

/// Tabs on other machines: a session opened on a sibling through its
/// Cloudflare tunnel, and an agent launched on an ssh host, each marked before
/// its label beside a local one.
#[test]
fn remote_tabs() {
    use cctop_core::reach::Transport;
    let mut app = fixture();
    let remote = |label: &str, transport| {
        let mut pane = tabs::Pane::for_test(label);
        pane.transport = Some(transport);
        tabs::Tab::new(pane)
    };
    app.tabs
        .push(tabs::Tab::new(tabs::Pane::for_test("claude")));
    app.tabs
        .push(remote("desk · Fix the login hint", Transport::Peer));
    app.tabs.push(remote("codex@procdb", Transport::Ssh));
    snap("remote_tabs", &mut app);
}

/// The bar on each other side `tab_bar` puts it, inside a tab: a title wide in
/// cells, one with an emoji sequence, a remote tab's mark and a zoomed split's,
/// so every way a label is measured and cut is on screen at once.
#[test]
fn tab_bar_sides() {
    use super::render::{TabBar, set_tab_bar};
    use cctop_core::reach::Transport;
    let mut app = fixture();
    let mut split = tabs::Tab::new(tabs::Pane::for_test("claude"));
    split.panes.push(tabs::Pane::for_test("zsh"));
    split.toggle_zoom();
    app.tabs.push(split);
    app.tabs.push(tabs::Tab::new(tabs::Pane::for_test(
        "日本語プロジェクトの長いタイトル",
    )));
    let mut remote = tabs::Pane::for_test("desk · Fix the login hint");
    remote.transport = Some(Transport::Peer);
    app.tabs.push(tabs::Tab::new(remote));
    app.tabs.push(tabs::Tab::new(tabs::Pane::for_test(
        "⚠\u{FE0F} 🧑\u{200D}🌾 hotfix",
    )));
    app.tab = 2;
    for (side, name) in [
        (TabBar::Bottom, "bottom"),
        (TabBar::Left, "left"),
        (TabBar::Right, "right"),
    ] {
        set_tab_bar(side);
        let screen = text(&draw(&mut app, LARGE));
        insta::assert_snapshot!(format!("tab_bar_{name}_120x40"), screen);
    }
    set_tab_bar(TabBar::Top);
}

/// Inside a sibling's tab, its link in the bottom-right corner: the round trip,
/// the reconnects so far and how well the output compresses, beside the share
/// button.
#[test]
fn remote_tab_link() {
    use cctop_core::link_health::{State, Stats};
    use cctop_core::reach::Transport;
    let mut app = fixture();
    let mut pane = tabs::Pane::for_test("desk · Fix the login hint");
    pane.transport = Some(Transport::Peer);
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.link = Some(super::link::Seen::fixed(
        "cctop-claude-on-desk-a",
        Transport::Peer,
        Some(Stats {
            state: State::Connected,
            rtt_ms: Some(118),
            reconnects: 2,
            raw_in: 41_000,
            wire_in: 10_000,
            raw_out: 0,
            wire_out: 0,
            since: 0,
            at: 0,
        }),
    ));
    snap("remote_tab_link", &mut app);
}

/// Three tabs on siblings, as the bar shows them when one machine is being
/// dialled again and another has stopped answering: `↻` and `✕` after the
/// label, on top of the cloud's amber and red, so a dead machine's tab is
/// seen without opening it.
#[test]
fn remote_tabs_down() {
    use cctop_core::link_health::State;
    use cctop_core::reach::Transport;
    let mut app = fixture();
    for (title, session, state) in [
        ("desk · web", "cctop-claude-on-desk-a", None),
        (
            "desk · issue 325",
            "cctop-claude-on-desk-b",
            Some(State::Reconnecting),
        ),
        (
            "laptop · backfill",
            "cctop-claude-on-laptop-c",
            Some(State::Lost),
        ),
    ] {
        let mut pane = tabs::Pane::for_test(title);
        pane.transport = Some(Transport::Peer);
        pane.rmux = Some(session.to_string());
        app.tabs.push(tabs::Tab::new(pane));
        if let Some(state) = state {
            app.down.states.insert(session.to_string(), state);
        }
    }
    let screen = text(&draw(&mut app, LARGE));
    let bar = screen.lines().next().unwrap_or_default();
    assert!(bar.contains("desk · issue 325 ↻"), "{bar}");
    assert!(bar.contains("laptop · backfill ✕"), "{bar}");
    assert!(
        !bar.contains("desk · web ↻") && !bar.contains("desk · web ✕"),
        "{bar}"
    );
    insta::assert_snapshot!("remote_tabs_down_120x40", screen);
}

/// Choosing an address: the share panel with its `Address` line, the field
/// `e` opens on it, and the dashboard's field with its warning. Every token
/// and link here is made up, and only hostnames reach the screen.
#[test]
fn address_rename() {
    use super::address::{AddressEdit, Target};
    use super::share::{Naming, ShareQr};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut app = fixture();
    app.share_qr = Some(ShareQr {
        label: "web".to_string(),
        link: format!(
            "https://fix-tests.example.com/#e=wss://fix-tests.example.com/share&t={}",
            "0123456789abcdef".repeat(2)
        ),
        pin: Some("482913".to_string()),
        session_id: "11111111-aaaa-4000-8000-000000000001".to_string(),
        name: "cctop-claude-11111111".to_string(),
        host: Some("fix-tests.example.com".to_string()),
        rename: Ok(Naming {
            zone: "example.com".to_string(),
            default: Some("cctop-share.example.com".to_string()),
        }),
    });
    app.mode = Mode::ShareQr;
    snap("share_address", &mut app);
    app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    assert_eq!(app.mode, Mode::RenameAddress);
    snap("share_rename", &mut app);

    let mut app = fixture();
    let mut field = super::line_edit::LineEdit::default();
    field.set("home");
    app.address = Some(AddressEdit::for_test(
        Target::Dashboard,
        "cctop.example.com",
        "example.com",
        field,
    ));
    app.mode = Mode::RenameAddress;
    snap("dashboard_rename", &mut app);
}

/// The year in review: the opening card, the two with charts and ranks to
/// lay out, and the summary, whose two columns have to line up.
#[test]
fn wrapped() {
    use cctop_core::insight::{Task, wrapped::Wrapped};
    let day = |m, d| chrono::NaiveDate::from_ymd_opt(2026, m, d);
    let mut by_hour = [0; 24];
    for (h, n) in [
        (9, 40),
        (10, 55),
        (14, 60),
        (15, 48),
        (22, 90),
        (23, 70),
        (0, 30),
    ] {
        by_hour[h] = n;
    }
    let year = Wrapped {
        year: 2026,
        since: day(3, 14),
        claude_since: day(8, 10),
        history_since: day(3, 14),
        sessions: 404,
        projects: 43,
        prompts: 2445,
        cost: 4213.6,
        tokens: 912_000_000,
        calls: 48_210,
        files_edited: 1834,
        files_one_shot: 1402,
        hours: 405,
        days: 163,
        streak: (21, day(9, 30)),
        busiest_day: day(8, 31).map(|d| (d, 14)),
        by_month: [0, 0, 22, 31, 40, 28, 35, 61, 84, 104, 0, 0],
        by_hour,
        models: vec![
            ("opus-5".into(), 2810.0),
            ("sonnet-5".into(), 980.0),
            ("fable-5".into(), 312.0),
        ],
        top_projects: vec![
            ("cctop".into(), 212),
            ("janestreet".into(), 61),
            ("web".into(), 40),
        ],
        tasks: vec![(Task::Coding, 210), (Task::Debugging, 88)],
        commands: vec![("/clear".into(), 320), ("/model".into(), 84)],
        biggest: Some(("Split cctop into five crates".into(), 182.0)),
        machines: 2,
        unreachable: vec![("gpu-box".into(), "its cctop predates the recap".into())],
    };
    let mut app = fixture();
    app.mode = Mode::Wrapped;
    app.recap.asked = 2026;
    app.recap.year = Some(Box::new(year));
    for (card, name) in [(0, "intro"), (3, "clock"), (5, "models"), (10, "summary")] {
        app.recap.card = card;
        snap(&format!("wrapped_{name}"), &mut app);
    }
}

/// A file's diff over an agent's tab, as GitHub draws a split diff: old on the
/// left and new on the right, a hunk under its function, a modified line with
/// its changed words marked, an added and a removed line, and the unchanged
/// stretches folded. At 160 columns the file list runs down the left; at 100
/// it is drawn unified. The read is put in place, as git is not run here.
#[test]
fn diff_view() {
    let mut app = fixture();
    let session = &app.sessions[0];
    let mut pane = tabs::Pane::for_test("claude");
    pane.resumed = Some(cctop_core::rmux::name_for_session(
        session.provider.as_str(),
        &session.session_id,
    ));
    app.tabs.push(tabs::Tab::new(pane));
    app.tab = 1;
    app.sync_sidebar();
    let file = |path: &str, added, removed| super::sidebar::File {
        path: path.into(),
        added: Some(added),
        removed: Some(removed),
        untracked: false,
    };
    app.sidebar.files = Some(Ok(vec![
        file("src/client.rs", 3, 3),
        file("src/auth.rs", 96, 20),
        file("README.md", 2, 1),
    ]));
    app.sidebar.checkout = Some(("/nonexistent/web".into(), "0".repeat(40)));
    app.open_diff("src/client.rs");
    let sample = super::diffview::sample();
    let colours = super::diffview::colour("src/client.rs", &sample);
    app.got_file_diff("src/client.rs".into(), Ok(sample), colours);
    for (name, size) in [("diff_split", (160, 40)), ("diff_unified", (100, 30))] {
        let buffer = draw(&mut app, size);
        insta::assert_snapshot!(format!("{name}_{}x{}", size.0, size.1), text(&buffer));
        if name == "diff_split" {
            insta::assert_snapshot!("diff_split_styles", styles(&buffer));
        }
    }
}

/// An agent started by another, through `spawn_agent`: its tab sits right
/// after its parent's on the bar, marked `↳`, and its row under the parent's
/// in the table.
#[test]
fn spawned_agent_under_its_parent() {
    let mut app = fixture();
    let tab = |name: &str, label: &str, pid: u32, parent: Option<&str>| {
        tabs::Tab::for_agent(&cctop_core::rmux::Running {
            label: Some(label.to_string()),
            pid: Some(pid),
            parent: parent.map(str::to_string),
            ..cctop_core::rmux::Running::unrecorded(name)
        })
    };
    app.tabs = vec![
        tab("cctop-child", "codex · tests", 5120, Some("cctop-lead")),
        tab("cctop-lead", "claude · refactor", 4101, None),
    ];
    app.nest_spawned_tabs();
    app.refilter();
    snap("spawned_agent", &mut app);
}
