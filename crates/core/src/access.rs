//! What an agent can reach: its instructions, skills, MCP servers and rules.
//!
//! A session's cost and its tool log say what it *did*. This says what it was
//! allowed to do and what was in scope while it did it — the CLAUDE.md it was
//! given, the skills on its path, the MCP servers wired into it, whether it asks
//! before writing, and whether cctop's own hooks are installed to hear about any
//! of it. Two questions people actually ask are answered only by this: "why did
//! it do that" (usually an instruction file nobody remembered was there) and
//! "what can it touch" (usually more than expected).
//!
//! # Why the data and the drawing are separate
//!
//! The terminal has shown most of this for a long time, in
//! [`cctop_ui::panels`], as styled lines built straight from the filesystem.
//! A browser cannot use styled lines, and re-reading the same files a second
//! way is how two surfaces come to disagree about which MCP servers exist. So
//! the readers live here and return values; the panel renders them, and so does
//! [`cctop_serve`].
//!
//! # It reports the files, not the truth
//!
//! Every harness resolves its own configuration, and none of them document the
//! whole of it. A settings file may be overridden by a flag on the command line,
//! an MCP server may have failed to start, a skill directory may hold something
//! the harness rejected. So this is deliberately phrased as "these are the files
//! that apply to a session in this directory", which is checkable, rather than
//! "this is what the agent has loaded", which is not. Where a harness keeps a
//! setting somewhere cctop cannot read — Cursor's User Rules live in the app's
//! own settings — the entry says so instead of reporting nothing.

use crate::hook::{self, Health, Scope};
use crate::pricing::Provider;
use crate::session::{Session, SessionData};
use crate::util;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The most of an instruction file that is carried.
///
/// Enough to read a CLAUDE.md that someone forgot they wrote, and short of
/// shipping a whole repository's worth of prose to a phone.
const MAX_FILE_CHARS: usize = 8 * 1024;

/// The most skills listed.
const MAX_SKILLS: usize = 60;

/// The most rule files listed out of a directory that nests them.
const MAX_RULES: usize = 60;

/// The most distinct tools reported as used.
const MAX_TOOLS: usize = 30;

/// The most recently written paths listed.
const MAX_WRITES: usize = 20;

/// Everything in scope for one session.
#[derive(Debug, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Access {
    /// The working directory as the transcript recorded it, spelled with `~`.
    pub cwd: String,
    /// Whether that directory is still there. A session whose checkout was
    /// deleted cannot be resumed into it, and this is why.
    pub cwd_exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub branch: Option<String>,
    pub harness: String,
    pub model: String,
    /// How much this session asks before it acts, when something has said.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub permission: Option<String>,
    /// What that mode means, in a sentence, since the labels are terse and the
    /// difference between two of them is the whole safety story.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub permission_detail: Option<&'static str>,
    /// PID of the live agent, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub pid: Option<u32>,
    /// Instruction files that apply here, global first.
    pub instructions: Vec<FileRef>,
    /// Settings files that apply here.
    pub configs: Vec<FileRef>,
    /// The directories skills were read from, in precedence order. Only
    /// directories that exist are listed — a harness may offer several
    /// candidates and naming the ones that are not there is noise, not an
    /// answer. (Devin alone has five documented locations.)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub skills_dirs: Vec<String>,
    pub skills: Vec<Skill>,
    pub mcp: Vec<McpServer>,
    /// Whether cctop's own hooks are installed for this harness.
    pub hooks: Vec<HookState>,
    /// Tools this session has actually used, most-used first.
    pub tools: Vec<ToolCount>,
    /// Paths it wrote lately, newest first.
    pub writes: Vec<String>,
    /// A limit of this harness worth stating rather than leaving as a gap.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub note: Option<&'static str>,
}

/// A file that shapes a session, whether or not it exists.
///
/// Absent files are listed too, and on purpose: "there is no project CLAUDE.md"
/// is the answer to a question people ask, and a list that silently omits it
/// cannot be told from one that never looked.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FileRef {
    /// Spelled with `~`, since the browser may not be on this machine.
    pub path: String,
    /// `user`, `project`, or `local` — the last for the personal `.local.`
    /// overrides a repository asks git to ignore.
    pub scope: &'static str,
    pub present: bool,
    pub bytes: u64,
    /// The head of it, capped at [`MAX_FILE_CHARS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub head: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub clipped: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Skill {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpServer {
    pub name: String,
    /// `user`, `project`, or `local`, which is the difference between a server
    /// this machine gives every session, one this repository asked for, and
    /// one only this checkout's owner asked for.
    pub scope: &'static str,
    /// The command that starts it, when the config names one. A remote server
    /// configured by URL has none, and inventing one would be a lie about where
    /// the agent's tool calls are going.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub command: Option<String>,
}

/// Whether cctop hears from this harness, per file it installs into.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HookState {
    pub harness: String,
    pub scope: &'static str,
    pub path: String,
    /// One word: `installed`, `absent`, `partial`, `other`, `broken`.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional = nullable))]
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ToolCount {
    pub name: String,
    pub count: u64,
}

/// Read everything in scope for `session`.
///
/// `data` is the extraction if the caller already has it — the tool counts come
/// from there and nowhere else. Absent, everything else is still reported: the
/// files on disk are the expensive half of the answer and they do not need it.
pub fn build(session: &Session, data: Option<&SessionData>) -> Access {
    let cwd = Path::new(&session.label_source);
    let has_cwd = !session.label_source.is_empty();
    let root = claude_root(session);

    let mut access = Access {
        cwd: util::tildify(&session.label_source),
        cwd_exists: has_cwd && cwd.is_dir(),
        branch: crate::branch::branch_of(session),
        harness: session.surface.label(session.provider).to_string(),
        model: session.model.clone(),
        permission: session.permission.map(|p| p.label().to_string()),
        permission_detail: session.permission.map(describe_permission),
        pid: session.root_pid(),
        ..Access::default()
    };

    // A row from another machine names paths on that machine. Reading them here
    // would report whatever sits at the same path locally, which is the failure
    // `Session::remote` exists to prevent.
    if let Some(remote) = &session.remote {
        access.note = Some("this session is on another machine — run cctop serve there");
        access.branch = remote.branch.clone();
        return access;
    }

    let (instructions, configs, skills_dirs, note) = layout(session, &root);
    access.instructions = instructions
        .into_iter()
        .map(|(path, scope)| file_ref(&path, scope))
        .collect();
    access.configs = configs
        .into_iter()
        .map(|(path, scope)| file_ref(&path, scope))
        .collect();
    access.skills_dirs = skills_dirs
        .iter()
        .filter(|dir| dir.is_dir())
        .map(|dir| util::tildify(&dir.to_string_lossy()))
        .collect();
    access.skills = skills_dirs.iter().flat_map(|dir| skills(dir)).collect();
    access.mcp = mcp_servers(session, &root);
    access.hooks = hooks(session, cwd);
    access.note = note;

    if let Some(data) = data {
        let mut tools: Vec<ToolCount> = data
            .metrics
            .tools
            .iter()
            .map(|(name, count)| ToolCount {
                name: util::pretty_mcp_name(name),
                count: *count,
            })
            .collect();
        // Most-used first, then by name, so a refresh does not reshuffle the
        // ties a `HashMap` hands over in a different order every time.
        tools.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        tools.truncate(MAX_TOOLS);
        access.tools = tools;
    }
    access.writes = session
        .recent_writes
        .iter()
        .take(MAX_WRITES)
        .map(|p| util::tildify(p))
        .collect();

    access
}

/// Which Claude directory this session belongs to: a profile's, a Claude for Mac
/// session's, or the default.
fn claude_root(session: &Session) -> PathBuf {
    match (session.surface.is_desktop(), &session.mac_meta) {
        (true, Some(meta)) => meta.session_dir.join(".claude"),
        _ => crate::config::CLAUDE_CONFIG_DIR.clone(),
    }
}

/// Instruction files, config files, skill directories, and a note.
pub type Layout = (
    Vec<(PathBuf, &'static str)>,
    Vec<(PathBuf, &'static str)>,
    Vec<PathBuf>,
    Option<&'static str>,
);

/// The files and directories one harness reads, for a session in `cwd`.
///
/// This is the map the terminal panel and the web page share. Adding a harness
/// means adding an arm here and both surfaces learn about it.
fn layout(session: &Session, root: &Path) -> Layout {
    let cwd = Path::new(&session.label_source);
    let project = |name: &str| match session.label_source.is_empty() {
        true => None,
        false => Some((cwd.join(name), "project")),
    };
    let mut instructions: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut configs: Vec<(PathBuf, &'static str)> = Vec::new();
    let mut skills = Vec::new();
    let mut note = None;

    match session.provider {
        Provider::Claude => {
            instructions.push((root.join("CLAUDE.md"), "user"));
            instructions.extend(project("CLAUDE.md"));
            configs.push((root.join("settings.json"), "user"));
            // A project's settings live one directory down, which is also where
            // its `settings.local.json` sits — that one is a personal override
            // and is deliberately not listed as if the repository asked for it.
            if !session.label_source.is_empty() {
                configs.push((cwd.join(".claude").join("settings.json"), "project"));
            }
            skills = vec![root.join("skills")];
        }
        Provider::Codex => {
            instructions.push((crate::config::CODEX_HOME.join("AGENTS.md"), "user"));
            instructions.extend(project("AGENTS.md"));
            configs.push((crate::config::CODEX_HOME.join("config.toml"), "user"));
            skills = vec![crate::config::CODEX_HOME.join("skills")];
        }
        Provider::OpenCode => {
            instructions.extend(project("AGENTS.md"));
            configs = opencode_configs(&session.label_source);
        }
        Provider::Pi => {
            return pi_layout(&session.label_source);
        }
        Provider::Gemini => {
            instructions.push((crate::config::GEMINI_HOME.join("GEMINI.md"), "user"));
            instructions.extend(project("GEMINI.md"));
            configs.push((crate::config::GEMINI_HOME.join("settings.json"), "user"));
            skills = vec![crate::config::GEMINI_HOME.join("skills")];
        }
        // `agy` reads Gemini CLI's instruction files and global skills, the
        // shared `config/` beside them, and a project's `.agents/`, and keeps
        // its own settings and skills in its own directory.
        //
        // ponytail: the project's own `.agents/` only. `agy` also walks the
        // parent folders and reads `skills.json`/`rules.json` manifests.
        Provider::Antigravity => {
            let gemini = &*crate::config::ANTIGRAVITY_GEMINI_DIR;
            instructions.push((gemini.join("GEMINI.md"), "user"));
            instructions.push((gemini.join("AGENTS.md"), "user"));
            rules_in(
                &gemini.join("config").join("rules"),
                "user",
                &mut instructions,
            );
            instructions.extend(project("GEMINI.md"));
            instructions.extend(project("AGENTS.md"));
            configs.push((crate::config::ANTIGRAVITY_DIR.join("settings.json"), "user"));
            skills = vec![
                gemini.join("skills"),
                gemini.join("config").join("skills"),
                crate::config::ANTIGRAVITY_DIR.join("skills"),
                crate::config::HOME.join(".agents").join("skills"),
            ];
            if !session.label_source.is_empty() {
                let agents = cwd.join(".agents");
                rules_in(&agents.join("rules"), "project", &mut instructions);
                skills.push(agents.join("skills"));
            }
        }
        Provider::Devin => {
            let files = devin_layout(&session.label_source);
            instructions = files.instructions;
            configs = files.configs;
            skills = files.skills_dirs;
            // `.windsurf/global_rules.md` is only a fallback for
            // `.devin/global_rules.md`, so whether it applies cannot be said
            // without checking the other file — it is noted rather than listed.
            note = Some(
                "a `.windsurf/global_rules.md` applies only when \
                 `.devin/global_rules.md` does not, so it is not listed",
            );
        }
        Provider::Vibe => {
            instructions.extend(project("AGENTS.md"));
            configs.push((crate::config::VIBE_HOME.join("config.toml"), "user"));
            if !session.label_source.is_empty() {
                configs.push((cwd.join(".vibe").join("config.toml"), "project"));
            }
            skills = vec![crate::config::VIBE_HOME.join("skills")];
        }
        Provider::Cursor => {
            let files = cursor_layout(&session.label_source);
            instructions = files.instructions;
            skills = files.skills_dirs;
            note = Some(CURSOR_NOTE);
        }
        Provider::Windsurf => {
            let files = windsurf_layout(&session.label_source);
            instructions = files.instructions;
            skills = files.skills_dirs;
        }
    }
    (instructions, configs, skills, note)
}

/// Pi's file layout for a session running in `label_source`, shared by
/// [`layout`] and the terminal panel.
///
/// ponytail: Pi also reads context files in every parent of the working
/// directory, and a `SYSTEM.md` or `APPEND_SYSTEM.md` beside its settings;
/// none of those are listed.
pub fn pi_layout(label_source: &str) -> Layout {
    let agent = &*crate::config::PI_AGENT_DIR;
    let mut instructions = vec![(pi_context_file(agent), "user")];
    let mut configs = vec![(agent.join("settings.json"), "user")];
    let mut skills = vec![
        agent.join("skills"),
        crate::config::HOME.join(".agents").join("skills"),
    ];
    if !label_source.is_empty() {
        let cwd = Path::new(label_source);
        instructions.push((pi_context_file(cwd), "project"));
        configs.push((cwd.join(".pi").join("settings.json"), "project"));
        skills.extend([
            cwd.join(".pi").join("skills"),
            cwd.join(".agents").join("skills"),
        ]);
    }
    (instructions, configs, skills, None)
}

/// The one context file Pi reads in `dir`: the first of these that exists, or
/// `AGENTS.md` to report as missing.
fn pi_context_file(dir: &Path) -> PathBuf {
    [
        "AGENTS.override.md",
        "AGENTS.md",
        "AGENTS.MD",
        "CLAUDE.md",
        "CLAUDE.MD",
    ]
    .iter()
    .map(|name| dir.join(name))
    .find(|path| path.is_file())
    .unwrap_or_else(|| dir.join("AGENTS.md"))
}

/// The MCP servers Pi connects to for a session running in `label_source`.
pub fn pi_mcp_servers(label_source: &str) -> Vec<McpServer> {
    let project =
        (!label_source.is_empty()).then(|| Path::new(label_source).join(".pi").join("mcp.json"));
    pi_mcp_from(
        &crate::config::PI_AGENT_DIR.join("mcp.json"),
        project.as_deref(),
    )
}

/// Pi's own merge of its two `mcp.json` files. A project entry that says how to
/// reach a server replaces the person's of that name; one that does not only
/// adjusts it, and a server switched off is not one the session has.
///
/// ponytail: a project's file counts only once the person has trusted the
/// project, which no file here says, so its servers are listed either way.
fn pi_mcp_from(user: &Path, project: Option<&Path>) -> Vec<McpServer> {
    let mut servers: Vec<(McpServer, bool)> = Vec::new();
    for (path, scope) in [(Some(user), "user"), (project, "project")] {
        let file = path
            .and_then(|path| util::read_head(path, 64 * 1024))
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let entries = file
            .as_ref()
            .and_then(|file| file.get("mcpServers")?.as_object());
        for (name, cfg) in entries.into_iter().flatten() {
            let enabled = cfg.get("enabled").and_then(Value::as_bool);
            let at = servers.iter().position(|(s, _)| s.name == *name);
            if ["command", "url", "type"]
                .iter()
                .any(|key| cfg.get(key).is_some())
            {
                let server = McpServer {
                    name: name.clone(),
                    scope,
                    command: command_of(cfg),
                };
                let entry = (server, enabled.unwrap_or(true));
                match at {
                    Some(at) => servers[at] = entry,
                    None => servers.push(entry),
                }
            } else if let (Some(at), Some(enabled)) = (at, enabled) {
                servers[at].1 = enabled;
            }
        }
    }
    servers
        .into_iter()
        .filter_map(|(server, enabled)| enabled.then_some(server))
        .collect()
}

/// What of Cursor's configuration is in no file cctop can read.
pub const CURSOR_NOTE: &str = "Cursor keeps User Rules, Team Rules and its model settings in the app, \
     so they are not listed here";

/// One harness's documented file layout, for a session in some directory.
///
/// Shared by [`layout`] and the terminal panel — the two surfaces drifted
/// once already, both pointing at Devin's session-*data* directory
/// (`~/.local/share/devin/cli`) rather than its config directory
/// (`~/.config/devin`), which is how the panel came to look for a
/// `config.toml` that has never existed. One map is how they stay honest.
#[derive(Default)]
pub struct AgentFiles {
    pub instructions: Vec<(PathBuf, &'static str)>,
    pub configs: Vec<(PathBuf, &'static str)>,
    pub skills_dirs: Vec<PathBuf>,
    /// Dedicated `mcpServers` files — every top-level key is a server.
    pub mcp_files: Vec<(PathBuf, &'static str)>,
    /// `config.json` files that may still carry a pre-v3000.3 `mcpServers`
    /// key (the CLI migrates it out on startup). Only that key may be read:
    /// treating the whole file as a server map reports `agent`,
    /// `permissions` and every other config section as a server.
    pub legacy_mcp_files: Vec<(PathBuf, &'static str)>,
}

/// Cursor's files: user scope first, then the project's.
///
/// ponytail: an `AGENTS.md` in a subdirectory also applies while the agent
/// works in there, and is not listed.
pub fn cursor_layout(label_source: &str) -> AgentFiles {
    let home = &*crate::config::CURSOR_HOME;
    let mut files = AgentFiles {
        skills_dirs: vec![
            crate::config::HOME.join(".agents").join("skills"),
            home.join("skills"),
        ],
        mcp_files: vec![(home.join("mcp.json"), "user")],
        ..AgentFiles::default()
    };
    if !label_source.is_empty() {
        let cwd = Path::new(label_source);
        let cursor = cwd.join(".cursor");
        files.instructions = vec![
            (cwd.join("AGENTS.md"), "project"),
            // Deprecated, but still loaded.
            (cwd.join(".cursorrules"), "project"),
        ];
        let mut rules = crate::config::rglob(&cursor.join("rules"), ".mdc");
        rules.sort();
        rules.truncate(MAX_RULES);
        files
            .instructions
            .extend(rules.into_iter().map(|path| (path, "project")));
        files
            .skills_dirs
            .extend([cwd.join(".agents").join("skills"), cursor.join("skills")]);
        files.mcp_files.push((cursor.join("mcp.json"), "project"));
    }
    files
}

/// Windsurf's files: user scope first, then the workspace's.
pub fn windsurf_layout(label_source: &str) -> AgentFiles {
    let home = crate::config::HOME.join(".codeium").join("windsurf");
    let mut files = AgentFiles {
        instructions: vec![(home.join("memories").join("global_rules.md"), "user")],
        skills_dirs: vec![
            home.join("skills"),
            crate::config::HOME.join(".agents").join("skills"),
        ],
        mcp_files: vec![(home.join("mcp_config.json"), "user")],
        ..AgentFiles::default()
    };
    if !label_source.is_empty() {
        let cwd = Path::new(label_source);
        let windsurf = cwd.join(".windsurf");
        files.instructions.extend([
            (cwd.join("AGENTS.md"), "project"),
            (cwd.join(".windsurfrules"), "project"),
        ]);
        rules_in(&windsurf.join("rules"), "project", &mut files.instructions);
        files
            .skills_dirs
            .extend([windsurf.join("skills"), cwd.join(".agents").join("skills")]);
    }
    files
}

/// Devin CLI's: user scope first, then the project's.
pub fn devin_layout(label_source: &str) -> AgentFiles {
    let cfg = &*crate::config::DEVIN_CONFIG_DIR;
    let home_devin = crate::config::HOME.join(".devin");
    let cwd = Path::new(label_source);
    let has_cwd = !label_source.is_empty();

    let mut instructions = vec![
        (cfg.join("AGENTS.md"), "user"),
        (home_devin.join("global_rules.md"), "user"),
    ];
    rules_in(&home_devin.join("rules"), "user", &mut instructions);
    let mut configs = vec![(cfg.join("config.json"), "user")];
    let mut skills_dirs = vec![
        cfg.join("skills"),
        crate::config::HOME.join(".agents").join("skills"),
    ];
    for channel in ["windsurf", "windsurf-next", "windsurf-insiders"] {
        skills_dirs.push(
            crate::config::HOME
                .join(".codeium")
                .join(channel)
                .join("skills"),
        );
    }
    let mut mcp_files = vec![(cfg.join("mcp_config.json"), "user")];
    let mut legacy_mcp_files = vec![(cfg.join("config.json"), "user")];

    if has_cwd {
        let devin = cwd.join(".devin");
        instructions.extend([
            (cwd.join("AGENTS.md"), "project"),
            (cwd.join("AGENTS.local.md"), "local"),
            (devin.join("global_rules.md"), "project"),
        ]);
        rules_in(&devin.join("rules"), "project", &mut instructions);
        rules_in(
            &cwd.join(".windsurf").join("rules"),
            "project",
            &mut instructions,
        );
        configs.extend([
            (devin.join("config.json"), "project"),
            (devin.join("config.local.json"), "local"),
        ]);
        skills_dirs.extend([
            devin.join("skills"),
            cwd.join(".agents").join("skills"),
            cwd.join(".windsurf").join("skills"),
        ]);
        mcp_files.extend([
            (devin.join("mcp_config.json"), "project"),
            (devin.join("mcp_config.local.json"), "local"),
        ]);
        legacy_mcp_files.extend([
            (devin.join("config.json"), "project"),
            (devin.join("config.local.json"), "local"),
        ]);
    }

    AgentFiles {
        instructions,
        configs,
        skills_dirs,
        mcp_files,
        legacy_mcp_files,
    }
}

/// Each `*.md` file in a rules directory, appended to `out`.
///
/// Rule files only exist to be listed, so unlike the fixed entries above
/// them, a directory that is absent adds nothing — not even a "not here".
fn rules_in(dir: &Path, scope: &'static str, out: &mut Vec<(PathBuf, &'static str)>) {
    for entry in crate::config::list_dir(dir) {
        if entry.ends_with(".md") {
            out.push((dir.join(&entry), scope));
        }
    }
}

/// One file, read if it is there.
fn file_ref(path: &Path, scope: &'static str) -> FileRef {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let text = util::read_head(path, MAX_FILE_CHARS * 4);
    let (head, clipped) = match &text {
        Some(body) => {
            let clipped = body.chars().count() > MAX_FILE_CHARS;
            let head: String = match clipped {
                true => body.chars().take(MAX_FILE_CHARS).collect(),
                false => body.clone(),
            };
            (Some(head), clipped || (bytes as usize) > MAX_FILE_CHARS * 4)
        }
        None => (None, false),
    };
    FileRef {
        path: util::tildify(&path.to_string_lossy()),
        scope,
        present: text.is_some(),
        bytes,
        head,
        clipped,
    }
}

/// Skill names and descriptions out of each `SKILL.md` front matter.
///
/// The front matter is read as lines rather than parsed as YAML: two keys are
/// wanted out of a file whose body is markdown, and a parser would have to be
/// told where the front matter ends anyway.
pub fn skills(dir: &Path) -> Vec<Skill> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in crate::config::list_dir(dir) {
        let (mut name, mut description) = (entry.clone(), String::new());
        if let Some(text) = util::read_head(&dir.join(&entry).join("SKILL.md"), 4096) {
            for line in text.lines().take(20) {
                if let Some(v) = line.strip_prefix("name:") {
                    name = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("description:") {
                    description = v.trim().to_string();
                }
            }
        }
        out.push(Skill { name, description });
        if out.len() >= MAX_SKILLS {
            break;
        }
    }
    out
}

/// Every MCP server configured for this session, user scope first.
///
/// The two readers exist because the files come in two shapes: a dedicated
/// MCP file (`.mcp.json`, `mcp_config.json`) is a server map that may or may
/// not sit under an `mcpServers` key, while a general config file
/// (`settings.json`, `opencode.json`, `config.json`) names its servers under
/// one key and everything else it holds is *not* a server. Reading the
/// second shape with the first reader lists `permissions`, `hooks` and every
/// other object-valued setting as a server — which is what a Claude
/// `settings.json` without an `mcpServers` key used to show.
fn mcp_servers(session: &Session, root: &Path) -> Vec<McpServer> {
    let cwd = Path::new(&session.label_source);
    let mut out = Vec::new();
    match session.provider {
        Provider::Claude => {
            out.extend(mcp_from_config(
                &root.join("settings.json"),
                "mcpServers",
                "user",
            ));
            if !session.label_source.is_empty() {
                // A project's `.mcp.json` is the file a repository uses to hand
                // every clone of itself the same servers.
                out.extend(mcp_from_json(&cwd.join(".mcp.json"), "project"));
            }
        }
        Provider::Codex => out.extend(mcp_from_toml(
            &crate::config::CODEX_HOME.join("config.toml"),
        )),
        Provider::Gemini => {
            out.extend(mcp_from_config(
                &crate::config::GEMINI_HOME.join("settings.json"),
                "mcpServers",
                "user",
            ));
        }
        Provider::Antigravity => {
            out.extend(mcp_from_json(
                &crate::config::ANTIGRAVITY_GEMINI_DIR
                    .join("config")
                    .join("mcp_config.json"),
                "user",
            ));
            if !session.label_source.is_empty() {
                out.extend(mcp_from_json(
                    &cwd.join(".agents").join("mcp_config.json"),
                    "project",
                ));
            }
        }
        Provider::Pi => out.extend(pi_mcp_servers(&session.label_source)),
        Provider::OpenCode => {
            for (path, scope) in opencode_configs(&session.label_source) {
                out.extend(mcp_from_opencode(&path, scope));
            }
        }
        Provider::Devin => {
            let files = devin_layout(&session.label_source);
            for (path, scope) in &files.mcp_files {
                out.extend(mcp_from_json(path, scope));
            }
            for (path, scope) in &files.legacy_mcp_files {
                out.extend(mcp_from_config(path, "mcpServers", scope));
            }
        }
        // ponytail: Vibe lists its servers as an array of tables
        // (`[[mcp_servers]]`, each with a `name`), which `mcp_from_toml`'s
        // Codex-shaped reader does not take; none are listed until one does.
        Provider::Vibe => {}
        Provider::Cursor => {
            for (path, scope) in &cursor_layout(&session.label_source).mcp_files {
                out.extend(mcp_from_json(path, scope));
            }
        }
        Provider::Windsurf => {
            for (path, scope) in &windsurf_layout(&session.label_source).mcp_files {
                out.extend(mcp_from_json(path, scope));
            }
        }
    }
    out
}

/// Servers out of a dedicated MCP file, whether they sit under `mcpServers` or
/// at the top level — a project `.mcp.json` and Devin's `mcp_config.json` use
/// either. For a file whose other contents are *not* servers, use
/// [`mcp_from_config`] instead.
pub fn mcp_from_json(path: &Path, scope: &'static str) -> Vec<McpServer> {
    let Some(text) = util::read_head(path, 64 * 1024) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    servers_from(value.get("mcpServers").unwrap_or(&value), scope)
}

/// The config files OpenCode merges for a session running in `label_source`:
/// the user's `opencode.json`, there or not, then whichever others exist.
pub fn opencode_configs(label_source: &str) -> Vec<(PathBuf, &'static str)> {
    let mut dirs = vec![(crate::config::OPENCODE_CONFIG_DIR.to_path_buf(), "user")];
    if !label_source.is_empty() {
        let cwd = Path::new(label_source);
        dirs.push((cwd.to_path_buf(), "project"));
        dirs.push((cwd.join(".opencode"), "project"));
    }
    dirs.into_iter()
        .flat_map(|(dir, scope)| {
            ["opencode.json", "opencode.jsonc"].map(|name| (dir.join(name), scope))
        })
        .enumerate()
        .filter(|(i, (path, _))| *i == 0 || path.is_file())
        .map(|(_, config)| config)
        .collect()
}

/// Servers out of an OpenCode config, which may hold comments whatever its
/// extension. Version 1 lists them under `mcp` itself, each with a `type`;
/// version 2 under `mcp.servers`, with settings such as `timeout` beside it, and
/// still reads the old ones there.
pub fn mcp_from_opencode(path: &Path, scope: &'static str) -> Vec<McpServer> {
    let Some(value) = util::read_head(path, 64 * 1024)
        .and_then(|text| serde_json::from_str::<Value>(&without_comments(&text)).ok())
    else {
        return Vec::new();
    };
    let Some(mcp) = value.get("mcp").and_then(Value::as_object) else {
        return Vec::new();
    };
    let old: Value = mcp
        .iter()
        .filter(|(_, cfg)| cfg.get("type").is_some_and(Value::is_string))
        .map(|(name, cfg)| (name.clone(), cfg.clone()))
        .collect();
    let mut out = servers_from(&old, scope);
    out.extend(servers_from(
        mcp.get("servers").unwrap_or(&Value::Null),
        scope,
    ));
    out
}

/// JSONC as JSON: comments and trailing commas taken out, strings — a URL holds
/// a `//` — left alone.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let taken = if c == '"' {
            let mut escaped = false;
            let end = rest[1..].find(|c| {
                let closes = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                closes
            });
            let len = end.map_or(rest.len(), |end| end + 2);
            out.push_str(&rest[..len]);
            len
        } else if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else {
            if matches!(c, '}' | ']') && out.trim_end().ends_with(',') {
                out.truncate(out.trim_end().len() - 1);
            }
            out.push(c);
            c.len_utf8()
        };
        rest = &rest[taken..];
    }
    out
}

/// Servers out of one key of a general config file — `mcpServers` for Claude and
/// Gemini settings.
pub fn mcp_from_config(path: &Path, key: &str, scope: &'static str) -> Vec<McpServer> {
    let Some(text) = util::read_head(path, 64 * 1024) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(servers) = value.get(key) else {
        return Vec::new();
    };
    servers_from(servers, scope)
}

fn servers_from(servers: &Value, scope: &'static str) -> Vec<McpServer> {
    let Some(map) = servers.as_object() else {
        return Vec::new();
    };
    map.iter()
        .filter(|(_, cfg)| cfg.is_object())
        .map(|(name, cfg)| McpServer {
            name: name.clone(),
            scope,
            command: command_of(cfg),
        })
        .collect()
}

/// How a server is reached, spelled for a reader.
///
/// `command` is a string in most configs but an argv array in OpenCode's —
/// `"command": ["docker", "run", …]` — and a remote server has a `url`
/// instead. Joining the array is still the truth about where tool calls go;
/// reporting neither would be the same lie the field exists to prevent.
fn command_of(cfg: &Value) -> Option<String> {
    match cfg.get("command") {
        Some(command) => command
            .as_str()
            .map(str::to_string)
            .or_else(|| {
                command.as_array().map(|argv| {
                    argv.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
            })
            .or_else(|| cfg.get("url").and_then(Value::as_str).map(str::to_string)),
        None => cfg.get("url").and_then(Value::as_str).map(str::to_string),
    }
}

/// Servers out of Codex's `config.toml`, by table header.
///
/// Scanning headers rather than parsing the file: the whole question is which
/// `[mcp_servers.<name>]` tables exist, and a TOML parse of a file that may hold
/// anything is more ways to fail for the same answer.
pub fn mcp_from_toml(path: &Path) -> Vec<McpServer> {
    let Some(text) = util::read_head(path, 64 * 1024) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("[mcp_servers.")
                .and_then(|rest| rest.strip_suffix(']'))
                .map(|name| McpServer {
                    name: name.trim_matches('"').to_string(),
                    scope: "user",
                    command: None,
                })
        })
        .collect()
}

/// Whether cctop's hooks are installed for this session's harness.
///
/// Both scopes, because the answer differs between them and a session in a
/// directory with its own settings file is governed by that one. A harness cctop
/// does not integrate with — Pi and Windsurf so far — reports nothing rather
/// than reporting "absent", which would read as a thing to fix.
fn hooks(session: &Session, cwd: &Path) -> Vec<HookState> {
    let Some(harness) = harness_for(session.provider) else {
        return Vec::new();
    };
    let mut scopes = vec![Scope::User];
    if !session.label_source.is_empty() && cwd.is_dir() {
        scopes.push(Scope::Project(cwd.to_path_buf()));
    }
    scopes
        .into_iter()
        .flat_map(|scope| hook::harness_status(harness, scope))
        .map(|status| {
            let (state, detail) = match &status.health {
                Health::Installed => ("installed", None),
                Health::Absent => ("absent", None),
                Health::Partial(missing) => {
                    ("partial", Some(format!("missing {}", missing.join(", "))))
                }
                Health::Outdated { exe: None } => ("outdated", Some("in an older form".into())),
                Health::Outdated { exe: Some(exe) } => (
                    "outdated",
                    Some(format!("installed at {exe}, in an older form")),
                ),
                Health::Other { exe, .. } => ("other", Some(format!("installed at {exe}"))),
                Health::Broken(exe) => ("broken", Some(format!("points at {exe}, which is gone"))),
                Health::Unreadable(why) => ("unreadable", Some(why.clone())),
                Health::Foreign(path) => (
                    "foreign",
                    Some(format!("{} is the person's own", path.display())),
                ),
            };
            HookState {
                harness: status.harness.label().to_string(),
                scope: status.scope.label(),
                path: util::tildify(&status.path.to_string_lossy()),
                state,
                detail: detail.or_else(|| status.note.map(str::to_string)),
            }
        })
        .collect()
}

/// The hook harness matching a provider, where cctop integrates with one.
fn harness_for(provider: Provider) -> Option<hook::Harness> {
    match provider {
        Provider::Claude => Some(hook::Harness::Claude),
        Provider::Codex => Some(hook::Harness::Codex),
        Provider::Cursor => Some(hook::Harness::Cursor),
        Provider::Gemini => Some(hook::Harness::Gemini),
        Provider::OpenCode => Some(hook::Harness::OpenCode),
        // Devin has its own hooks.v1.json, but `cctop hook` does not speak its
        // event dialect yet — registering it would install hooks that decode
        // nothing, which is worse than installing none.
        Provider::Devin | Provider::Pi | Provider::Vibe | Provider::Windsurf => None,
        Provider::Antigravity => Some(hook::Harness::Antigravity),
    }
}

/// What a permission mode means, spelled out.
///
/// The column has room for one word and the difference between two of those
/// words is whether an agent can write to the disk without being asked, which is
/// worth a sentence somewhere.
fn describe_permission(permission: hook::Permission) -> &'static str {
    match permission {
        hook::Permission::Ask => "asks before anything it is not already allowed to do",
        hook::Permission::AcceptEdits => "writes files without asking; everything else still asks",
        hook::Permission::Plan => "reading and planning only — it cannot act yet",
        hook::Permission::Auto => "runs commands without asking; a model checks each one first",
        hook::Permission::DontAsk => "never asks; what is not already allowed is refused",
        hook::Permission::Bypass => "asks about nothing at all",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn session_in(dir: &Path, provider: Provider) -> Session {
        let mut session = Session::new(provider, "s1".into());
        session.label_source = dir.to_string_lossy().into_owned();
        session
    }

    #[test]
    fn a_project_instruction_file_is_read_and_a_missing_one_is_still_listed() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("CLAUDE.md"), "always run the gate").unwrap();
        let access = build(&session_in(dir.path(), Provider::Claude), None);

        let project = access
            .instructions
            .iter()
            .find(|f| f.scope == "project")
            .expect("the project instruction file should be listed");
        assert!(project.present);
        assert_eq!(project.head.as_deref(), Some("always run the gate"));
        // The user-scope file is listed whether or not this machine has one.
        assert!(access.instructions.iter().any(|f| f.scope == "user"));
    }

    /// The absent entry is the answer to "is there a project CLAUDE.md", and a
    /// list that dropped it could not be told from one that never looked.
    #[test]
    fn a_file_that_is_not_there_is_reported_as_absent_rather_than_omitted() {
        let dir = tempfile::tempdir().unwrap();
        let access = build(&session_in(dir.path(), Provider::Claude), None);
        let project = access
            .instructions
            .iter()
            .find(|f| f.scope == "project")
            .unwrap();
        assert!(!project.present);
        assert!(project.head.is_none());
    }

    #[test]
    fn a_long_instruction_file_is_cut_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("CLAUDE.md"),
            "x".repeat(MAX_FILE_CHARS + 500),
        )
        .unwrap();
        let access = build(&session_in(dir.path(), Provider::Claude), None);
        let project = access
            .instructions
            .iter()
            .find(|f| f.scope == "project")
            .unwrap();
        assert!(project.clipped);
        assert_eq!(
            project.head.as_deref().unwrap().chars().count(),
            MAX_FILE_CHARS
        );
    }

    #[test]
    fn skills_come_back_named_and_described_from_their_front_matter() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("run-cctop");
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: run-cctop\ndescription: Build, run and screenshot cctop\n---\n",
        )
        .unwrap();
        let found = skills(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "run-cctop");
        assert_eq!(found[0].description, "Build, run and screenshot cctop");
    }

    #[test]
    fn a_skill_directory_that_does_not_exist_is_empty_not_an_error() {
        assert!(skills(Path::new("/nonexistent/skills")).is_empty());
    }

    #[test]
    fn mcp_servers_are_read_from_either_shape_of_json() {
        let dir = tempfile::tempdir().unwrap();
        let wrapped = dir.path().join("settings.json");
        fs::write(
            &wrapped,
            r#"{"mcpServers":{"linear":{"command":"npx linear-mcp"}}}"#,
        )
        .unwrap();
        let bare = dir.path().join(".mcp.json");
        fs::write(&bare, r#"{"sentry":{"url":"https://mcp.sentry.dev"}}"#).unwrap();

        let user = mcp_from_json(&wrapped, "user");
        assert_eq!(user.len(), 1);
        assert_eq!(user[0].name, "linear");
        assert_eq!(user[0].command.as_deref(), Some("npx linear-mcp"));

        let project = mcp_from_json(&bare, "project");
        assert_eq!(project.len(), 1);
        assert_eq!(project[0].scope, "project");
        // A remote server has a URL and no command, and reporting a command it
        // does not have would misstate where its tool calls go.
        assert_eq!(
            project[0].command.as_deref(),
            Some("https://mcp.sentry.dev")
        );
    }

    /// A `settings.json` with no `mcpServers` key is a config file, not a
    /// server map — reading it as one once listed `hooks`, `permissions` and
    /// every other object-valued setting as an MCP server.
    #[test]
    fn a_config_file_without_the_key_is_not_a_server_map() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        fs::write(
            &settings,
            r#"{"hooks":{"PreToolUse":[]},"permissions":{"allow":[]},"model":"opus"}"#,
        )
        .unwrap();
        assert!(mcp_from_config(&settings, "mcpServers", "user").is_empty());
    }

    /// Pi's project file replaces a server, adjusts one, or switches one off;
    /// an adjustment to a server nobody defined is not a server.
    #[test]
    fn pis_two_mcp_files_are_merged_as_pi_merges_them() {
        let dir = tempfile::tempdir().unwrap();
        let (user, project) = (dir.path().join("user.json"), dir.path().join("p.json"));
        fs::write(
            &user,
            r#"{"mcpServers":{"kept":{"command":"a"},"replaced":{"command":"b"},"off":{"url":"https://c"},"on":{"command":"d","enabled":false}}}"#,
        )
        .unwrap();
        fs::write(
            &project,
            r#"{"$schema":"s","mcpServers":{"replaced":{"url":"https://e"},"kept":{"exposure":"direct"},"off":{"enabled":false},"on":{"enabled":true},"stray":{"exposure":"direct"}}}"#,
        )
        .unwrap();
        let listed = |project: Option<&Path>| -> Vec<(String, &str, String)> {
            pi_mcp_from(&user, project)
                .into_iter()
                .map(|s| (s.name, s.scope, s.command.unwrap_or_default()))
                .collect()
        };
        assert_eq!(
            listed(Some(&project)),
            [
                ("kept".into(), "user", "a".into()),
                ("replaced".into(), "project", "https://e".into()),
                ("on".into(), "user", "d".into()),
            ]
        );
        assert_eq!(listed(None).len(), 3, "`on` is off without the project");
    }

    #[test]
    fn pi_reads_one_context_file_per_directory() {
        let dir = tempfile::tempdir().unwrap();
        let project = || {
            let (files, ..) = pi_layout(&dir.path().to_string_lossy());
            files[1].0.file_name().unwrap().to_owned()
        };
        assert_eq!(project(), "AGENTS.md", "named as missing");
        fs::write(dir.path().join("CLAUDE.md"), "x").unwrap();
        assert_eq!(project(), "CLAUDE.md");
        fs::write(dir.path().join("AGENTS.override.md"), "x").unwrap();
        assert_eq!(project(), "AGENTS.override.md");
    }

    /// OpenCode keeps its servers under `mcp`, not `mcpServers`, and spells a
    /// command as an argv array rather than a string.
    #[test]
    fn opencode_servers_come_from_the_mcp_key_with_argv_commands() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("opencode.json");
        fs::write(
            &config,
            r#"{"agent":{},"mcp":{"docs":{"type":"local","command":["docker","run","docs-mcp"]},"web":{"type":"remote","url":"https://mcp.example.dev"}}}"#,
        )
        .unwrap();
        let servers = mcp_from_opencode(&config, "user");
        assert_eq!(servers.len(), 2);
        let docs = servers.iter().find(|s| s.name == "docs").unwrap();
        assert_eq!(docs.command.as_deref(), Some("docker run docs-mcp"));
        let web = servers.iter().find(|s| s.name == "web").unwrap();
        assert_eq!(web.command.as_deref(), Some("https://mcp.example.dev"));
    }

    #[test]
    fn an_agy_project_lists_its_agents_folder() {
        let dir = tempfile::tempdir().unwrap();
        let rules = dir.path().join(".agents").join("rules");
        fs::create_dir_all(&rules).unwrap();
        fs::write(rules.join("style.md"), "x").unwrap();
        let mut session = Session::new(Provider::Antigravity, "x".into());
        session.label_source = dir.path().to_string_lossy().into_owned();
        let (instructions, _, skills, _) = layout(&session, dir.path());
        assert!(instructions.contains(&(rules.join("style.md"), "project")));
        assert!(skills.contains(&dir.path().join(".agents").join("skills")));
    }

    /// OpenCode 2 nests its servers one level down with settings beside them,
    /// reads the old spelling next to the new, and takes a commented file from
    /// the project as well as the user.
    #[test]
    fn opencode_two_servers_are_read_from_a_commented_project_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".opencode")).unwrap();
        fs::write(
            dir.path().join(".opencode").join("opencode.jsonc"),
            r#"{
              // the "new" spelling
              "mcp": {
                "timeout": { "startup": 1000 },
                "old": { "type": "local", "command": ["a", "say \"//hi\""], },
                /* and the servers */
                "servers": { "web": { "type": "remote", "url": "https://mcp.example.dev" } },
              },
            }"#,
        )
        .unwrap();
        let mut servers: Vec<McpServer> = opencode_configs(&dir.path().to_string_lossy())
            .iter()
            .filter(|(_, scope)| *scope == "project")
            .flat_map(|(path, scope)| mcp_from_opencode(path, scope))
            .collect();
        servers.sort_by(|a, b| a.name.cmp(&b.name));
        let read: Vec<_> = servers
            .iter()
            .map(|s| (s.name.as_str(), s.command.as_deref().unwrap()))
            .collect();
        assert_eq!(
            read,
            [
                ("old", "a say \"//hi\""),
                ("web", "https://mcp.example.dev")
            ]
        );
    }

    /// Devin's files live under `~/.config/devin` and `.devin/` — for a while
    /// this reader looked for a `config.toml` in the *session data* directory,
    /// a path that cannot exist, and reported nothing.
    #[test]
    fn devin_files_come_from_the_config_directories_not_the_data_one() {
        let dir = tempfile::tempdir().unwrap();
        let files = devin_layout(&dir.path().to_string_lossy());
        let all: Vec<&Path> = files
            .instructions
            .iter()
            .chain(&files.configs)
            .chain(&files.mcp_files)
            .chain(&files.legacy_mcp_files)
            .map(|(p, _)| p.as_path())
            .chain(files.skills_dirs.iter().map(PathBuf::as_path))
            .collect();
        for path in &all {
            let spelled = path.to_string_lossy();
            assert!(
                !spelled.contains(".local/share") && !spelled.ends_with("config.toml"),
                "Devin keeps no config in its data directory: {spelled}"
            );
        }
        let project_paths: Vec<String> = all
            .iter()
            .filter(|p| p.starts_with(dir.path()))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        for expected in [
            ".devin/config.json",
            ".devin/config.local.json",
            ".devin/mcp_config.json",
            ".devin/mcp_config.local.json",
            "AGENTS.md",
            "AGENTS.local.md",
        ] {
            assert!(
                project_paths.iter().any(|p| p.ends_with(expected)),
                "{expected} should be in the Devin layout"
            );
        }
    }

    /// A project's `.devin/mcp_config.json` is read as a server map, and an
    /// unmigrated `mcpServers` key inside `config.json` is still found —
    /// without mistaking the rest of the config for servers.
    #[test]
    fn devin_mcp_servers_come_from_their_own_files_and_the_legacy_key() {
        let dir = tempfile::tempdir().unwrap();
        let devin = dir.path().join(".devin");
        fs::create_dir_all(&devin).unwrap();
        fs::write(
            devin.join("mcp_config.json"),
            r#"{"mcpServers":{"linear":{"command":"npx linear-mcp"}}}"#,
        )
        .unwrap();
        fs::write(
            devin.join("config.json"),
            r#"{"agent":{"model":"swe"},"mcpServers":{"sentry":{"url":"https://mcp.sentry.dev"}}}"#,
        )
        .unwrap();
        let access = build(&session_in(dir.path(), Provider::Devin), None);
        let names: Vec<&str> = access.mcp.iter().map(|s| s.name.as_str()).collect();
        // The project files are the deterministic part — a real user-scope
        // config on the machine running this test may legitimately add more.
        assert!(names.contains(&"linear"));
        assert!(names.contains(&"sentry"));
        // `agent` is a config section, not a server.
        assert!(!names.contains(&"agent"));
    }

    #[test]
    fn codex_mcp_servers_come_from_their_table_headers() {
        let dir = tempfile::tempdir().unwrap();
        let toml = dir.path().join("config.toml");
        fs::write(
            &toml,
            "model = \"gpt-5\"\n\n[mcp_servers.playwright]\ncommand = \"npx\"\n\n[mcp_servers.docs]\n",
        )
        .unwrap();
        let servers = mcp_from_toml(&toml);
        let names: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["playwright", "docs"]);
    }

    /// A remote row's paths belong to another filesystem. Reading them here
    /// would report a local file as that machine's configuration.
    #[test]
    fn a_remote_session_reports_nothing_off_this_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = session_in(dir.path(), Provider::Claude);
        fs::write(dir.path().join("CLAUDE.md"), "local file").unwrap();
        session.remote = Some(crate::session::Remote {
            host: "build-box".into(),
            branch: Some("main".into()),
            ..Default::default()
        });
        let access = build(&session, None);
        assert!(access.instructions.is_empty());
        assert!(access.mcp.is_empty());
        assert_eq!(access.branch.as_deref(), Some("main"));
        assert!(access.note.is_some_and(|n| n.contains("another machine")));
    }

    #[test]
    fn tools_used_are_ranked_and_mcp_names_made_readable() {
        let dir = tempfile::tempdir().unwrap();
        let mut data = SessionData::default();
        data.metrics.tools.insert("Read".into(), 3);
        data.metrics
            .tools
            .insert("mcp__linear__list_issues".into(), 9);
        let access = build(&session_in(dir.path(), Provider::Claude), Some(&data));
        assert_eq!(access.tools[0].count, 9);
        assert!(
            !access.tools[0].name.contains("mcp__"),
            "an MCP tool should be spelled for a reader: {}",
            access.tools[0].name
        );
        assert_eq!(access.tools[1].name, "Read");
    }

    fn write(path: PathBuf, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn present(access: &Access, name: &str) -> bool {
        access
            .instructions
            .iter()
            .any(|f| f.present && f.path.ends_with(name))
    }

    /// Cursor's rules, skills and MCP servers are files, and the panel used to
    /// say they were not. What really is only in the app it still says.
    #[test]
    fn cursor_rules_skills_and_servers_are_read_from_their_files() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        write(at("AGENTS.md"), "be brief");
        write(at(".cursor/rules/web/react.mdc"), "use hooks");
        write(at(".cursor/skills/cursor-one/SKILL.md"), "");
        write(at(".agents/skills/shared-one/SKILL.md"), "");
        write(
            at(".cursor/mcp.json"),
            r#"{"mcpServers":{"cursor-test-server":{"command":"npx x"}}}"#,
        );
        let access = build(&session_in(dir.path(), Provider::Cursor), None);
        assert!(present(&access, "/AGENTS.md"));
        assert!(present(&access, "/.cursor/rules/web/react.mdc"));
        for skill in ["cursor-one", "shared-one"] {
            assert!(access.skills.iter().any(|s| s.name == skill), "{skill}");
        }
        assert!(access.mcp.iter().any(|s| s.name == "cursor-test-server"));
        assert!(access.note.is_some_and(|n| n.contains("User Rules")));
    }

    #[test]
    fn windsurf_rules_and_skills_are_read_from_their_files() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        write(at(".windsurf/rules/style.md"), "tabs");
        write(at(".windsurf/skills/surf-one/SKILL.md"), "");
        let access = build(&session_in(dir.path(), Provider::Windsurf), None);
        assert!(present(&access, "/.windsurf/rules/style.md"));
        assert!(
            access
                .instructions
                .iter()
                .any(|f| f.scope == "user" && f.path.ends_with("memories/global_rules.md"))
        );
        assert!(access.skills.iter().any(|s| s.name == "surf-one"));
        assert!(access.note.is_none());
        // And no hook lines, since cctop does not install into Windsurf at all.
        assert!(access.hooks.is_empty());
    }
}
