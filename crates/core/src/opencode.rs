//! Which OpenCode is installed, and what that changes for cctop.
//!
//! OpenCode 2 is not OpenCode 1 with more features. Its plugin API was replaced
//! outright, and its terminal client grew a tab strip of its own. The plugin is
//! written to work on both — see [`crate::hook`] — so what is left here is the
//! two things that genuinely differ: the tab strip cctop turns off, and telling
//! a plugin file written for one version from one written for the other.
//!
//! The answer comes from the binary rather than from configuration, because
//! nothing in a config file records it. One `opencode` on `PATH` serves every
//! project on the machine, and the file cctop writes has to match the one that
//! will read it — including after an upgrade, which is exactly when a plugin
//! written for the old one stops being read.

use std::path::Path;
use std::sync::LazyLock;

/// Which OpenCode is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    /// OpenCode 1.x. A plugin is a function that returns hooks, an event's
    /// payload is under `properties`, and the terminal client draws no tabs of
    /// its own for cctop to argue with.
    V1,
    /// OpenCode 2.x. A plugin default-exports a definition with an `id` and a
    /// `setup`, an event's payload is under `data`, and the client keeps a
    /// session tab strip.
    V2,
}

/// The binary names OpenCode ships under. The npm distribution installs as
/// `opencode-cli` and the installer puts `opencode` on `PATH`, and cctop has
/// always known both spellings — see [`crate::proc`].
const NAMES: [&str; 2] = ["opencode", "opencode-cli"];

/// The API of the OpenCode this machine has, asked once per process.
///
/// Once because it costs a process spawn and cannot change under a running
/// cctop: an upgrade between two reads of the same installation is not a case
/// worth handling, and a status panel that re-ran it per line would be paying
/// for it on every frame.
static API: LazyLock<Api> = LazyLock::new(detect);

/// The API of the installed OpenCode. A test is told 1, whatever this machine
/// has, unless it set `tests::INSTALLED`.
pub fn api() -> Api {
    if crate::under_test() {
        #[cfg(test)]
        return tests::INSTALLED.get();
        #[cfg(not(test))]
        return Api::V1;
    }
    *API
}

/// Ask the binary. Anything that goes wrong answers [`Api::V1`], which is the
/// plugin cctop wrote before it knew the question existed — a conservative
/// answer for the case where there is no OpenCode to ask, where nothing loads
/// the file either way.
fn detect() -> Api {
    for name in NAMES {
        let Ok(out) = std::process::Command::new(name).arg("--version").output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(major) = major(&text) {
            return if major >= 2 { Api::V2 } else { Api::V1 };
        }
    }
    Api::V1
}

/// The major version in `text`, or `None` if it holds no version at all.
///
/// The first number that starts a dotted run, so it does not matter whether the
/// version is printed bare (`1.14.47`), prefixed (`opencode v2.0.20`), or
/// tagged (`opencode/2.0.20-beta.3`) — the tag is split off before the version
/// is read rather than being a case of its own.
fn major(text: &str) -> Option<u32> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .and_then(|word| word.split('.').next())
        .and_then(|part| part.parse().ok())
}

/// OpenCode 2's inline CLI settings, merged over the global `cli.json`. The
/// documented way to change a setting for one run rather than for the user, and
/// the only one that leaves `cli.json` — which belongs to them — alone.
const CLI_CONFIG_ENV: &str = "OPENCODE_CLI_CONFIG_CONTENT";

/// The variables an agent cctop launches needs that it would not otherwise
/// inherit, for the OpenCode that is installed.
///
/// Empty for every agent but OpenCode 2, and for OpenCode 1, whose client has no
/// tab strip.
pub fn launch_env(argv: &[String]) -> Vec<(String, String)> {
    // Asked before the version, which runs `opencode`: every tab is launched
    // through here on the thread that draws, and an OpenCode that is slow to
    // answer — a first run setting itself up took half a minute — froze the
    // dashboard for an ssh tab that had nothing to do with it.
    if !argv.first().is_some_and(|word| is_opencode(word)) {
        return Vec::new();
    }
    launch_env_for(api(), argv)
}

/// [`launch_env`] for a known [`Api`], so the tests need not have an OpenCode
/// of a particular vintage installed to ask what a given one would be given.
fn launch_env_for(api: Api, argv: &[String]) -> Vec<(String, String)> {
    if api != Api::V2 || !argv.first().is_some_and(|word| is_opencode(word)) {
        return Vec::new();
    }
    vec![(CLI_CONFIG_ENV.to_string(), tabs_off())]
}

/// Whether `word` is a command that runs OpenCode, however it was spelled on the
/// way here: a bare name, an absolute path from an install script, or the npm
/// distribution's `opencode-cli`.
fn is_opencode(word: &str) -> bool {
    let name = Path::new(word)
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    NAMES.contains(&name)
}

/// cctop's tabs, turned off in the tabs OpenCode keeps for itself.
///
/// The strip is OpenCode's own and cctop's are the real ones: a tab in a tab
/// bar is two ways to say which session you meant, and the one inside the pane
/// is the one that cannot be shared or reordered from the dashboard. Only this
/// run is changed — somebody who wants their tabs back has them back by typing
/// `opencode` themselves.
fn tabs_off() -> String {
    tabs_off_from(&|key| std::env::var(key).ok())
}

/// [`tabs_off`] with the environment handed in rather than read.
///
/// A test that wants somebody else's inline settings must not put them in the
/// process environment to get them: `setenv` beside another thread's `getenv`
/// is undefined behaviour, and the runner has a thread per test.
fn tabs_off_from(env: &dyn Fn(&str) -> Option<String>) -> String {
    let mut root = env(CLI_CONFIG_ENV)
        .as_deref()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::Value::Object(serde_json::Map::new()));
    if let Some(object) = root.as_object_mut() {
        // An inline `tabs` of the user's own is kept apart from the one setting
        // being changed, and the pre-2.0 spelling goes rather than competing
        // with `mode` for which one wins.
        let mut tabs = object
            .remove("tabs")
            .filter(|tabs| tabs.is_object())
            .and_then(|tabs| tabs.as_object().cloned())
            .unwrap_or_default();
        tabs.remove("enabled");
        tabs.insert("mode".into(), "off".into());
        object.insert("tabs".into(), serde_json::Value::Object(tabs));
    }
    serde_json::to_string(&root).unwrap_or_else(|_| TABS_OFF.into())
}

/// The variable OpenCode reads inline config from, above its files.
const CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";

/// cctop's MCP server as inline config for an OpenCode cctop starts, merged
/// into any inline config of the person's own; `None` for anything else.
///
/// OpenCode takes no server on its command line, but reads
/// `OPENCODE_CONFIG_CONTENT` above every config file, and merges it with them,
/// so the person's own servers are still there beside this one.
///
/// With `nudge`, the path of a file asking it to publish its plan with
/// `set_plan` is added to its `instructions`, after any of the person's own.
///
/// `None` too for an OpenCode 2 that will not have a server of its own, for the
/// reason [`own_server`] gives.
pub fn mcp_env(argv: &[String], exe: &str, nudge: Option<&str>) -> Option<(String, String)> {
    let out = mcp_env_from(argv, exe, nudge, &|key| std::env::var(key).ok())?;
    let private = own_server(argv).iter().any(|a| a == "--standalone");
    (private || api() == Api::V1).then_some(out)
}

/// `argv` with `--standalone`, when it starts OpenCode 2's full client on the
/// server every OpenCode of this user shares.
///
/// That server owns the configuration and runs the tools, and it has the
/// environment of whichever client started it. So inline config handed to a tab
/// is ignored when a server is already up, and when the tab brings it up, every
/// later session on the machine inherits that config and that tab's
/// `CCTOP_TAB`, which is how `spawn_agent` names its caller. A server of the
/// tab's own keeps both where they belong.
///
/// Left alone when the argv picks a server itself, or names a subcommand or a
/// directory, which cctop does not pass.
pub fn own_server(argv: &[String]) -> Vec<String> {
    // As in [`launch_env`]: the version is asked only for an OpenCode.
    match crate::config::without_launch_prefix(argv).first() {
        Some(word) if is_opencode(word) => own_server_for(api(), argv),
        _ => argv.to_vec(),
    }
}

/// [`own_server`] for a known [`Api`].
fn own_server_for(api: Api, argv: &[String]) -> Vec<String> {
    let mut out = argv.to_vec();
    let [word, args @ ..] = crate::config::without_launch_prefix(argv) else {
        return out;
    };
    let chosen = |a: &String| a == "--standalone" || a == "--server" || a.starts_with("--server=");
    if api == Api::V2
        && is_opencode(word)
        && args.first().is_none_or(|a| a.starts_with('-'))
        && !args.iter().any(chosen)
    {
        out.insert(argv.len() - args.len(), "--standalone".into());
    }
    out
}

/// [`mcp_env`] with the environment handed in, for the reason
/// [`tabs_off_from`] has.
fn mcp_env_from(
    argv: &[String],
    exe: &str,
    nudge: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, String)> {
    let harness = crate::config::without_launch_prefix(argv).first()?;
    if !is_opencode(harness) {
        return None;
    }
    let mut root = env(CONFIG_ENV)
        .as_deref()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let object = root.as_object_mut()?;
    let servers = object.entry("mcp").or_insert_with(|| serde_json::json!({}));
    if !servers.is_object() {
        *servers = serde_json::json!({});
    }
    servers.as_object_mut()?.insert(
        "cctop".into(),
        serde_json::json!({ "type": "local", "command": [exe, "--mcp"], "enabled": true }),
    );
    if let Some(path) = nudge {
        let list = object
            .entry("instructions")
            .or_insert_with(|| serde_json::json!([]));
        if !list.is_array() {
            *list = serde_json::json!([]);
        }
        let list = list.as_array_mut()?;
        if !list.iter().any(|p| p == path) {
            list.push(path.into());
        }
    }
    Some((CONFIG_ENV.to_string(), root.to_string()))
}

/// What [`tabs_off`] writes when there is nothing of the user's to merge with.
const TABS_OFF: &str = r#"{"tabs":{"mode":"off"}}"#;

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// The OpenCode [`api`] finds on this test's thread.
        pub(super) static INSTALLED: std::cell::Cell<Api> = const { std::cell::Cell::new(Api::V1) };
    }

    /// The flag and the inline config go together: config on the server every
    /// session shares would hand them all this tab's `CCTOP_TAB`.
    #[test]
    fn an_opencode_two_is_configured_only_on_a_server_of_its_own() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let launched = |a: &[&str]| {
            let argv = argv(a);
            (
                crate::rmux::launch_argv_with(&argv, Some("/bin/cctop"), false),
                mcp_env(&argv, "/bin/cctop", None).is_some(),
            )
        };
        let (tab, run) = (&["opencode"][..], &["opencode", "run", "hi"][..]);
        assert_eq!(launched(tab), (argv(tab), true));
        assert_eq!(launched(run), (argv(run), true));
        INSTALLED.set(Api::V2);
        let own = argv(&["opencode", "--standalone"]);
        assert_eq!(launched(tab), (own, true));
        assert_eq!(launched(run), (argv(run), false));
        INSTALLED.set(Api::V1);
    }

    /// cctop's server is added beside the person's own inline servers, and
    /// only for OpenCode.
    #[test]
    fn opencode_is_handed_cctops_server_beside_its_own() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let theirs = r#"{"mcp":{"mine":{"type":"local","command":["x"]}},"theme":"dark"}"#;
        let (var, value) = mcp_env_from(&argv(&["opencode"]), "/bin/cctop", None, &|_| {
            Some(theirs.into())
        })
        .unwrap();
        assert_eq!(var, "OPENCODE_CONFIG_CONTENT");
        let value: serde_json::Value = serde_json::from_str(&value).unwrap();
        assert_eq!(value["theme"], "dark");
        assert_eq!(value["mcp"]["mine"]["command"][0], "x");
        assert_eq!(value["mcp"]["cctop"]["command"][1], "--mcp");
        assert!(mcp_env_from(&argv(&["claude"]), "/bin/cctop", None, &|_| None).is_none());
        // The nudge goes after the person's own instructions, once.
        let mine = r#"{"instructions":["MINE.md"]}"#;
        let (_, value) = mcp_env_from(
            &argv(&["opencode"]),
            "/bin/cctop",
            Some("/data/plan-nudge.md"),
            &|_| Some(mine.into()),
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&value).unwrap();
        assert_eq!(
            value["instructions"],
            serde_json::json!(["MINE.md", "/data/plan-nudge.md"])
        );
    }

    #[test]
    fn a_tab_gets_a_server_of_its_own_unless_it_chose_one() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let on = |a: &[&str]| own_server_for(Api::V2, &argv(a));
        assert_eq!(on(&["opencode"]), ["opencode", "--standalone"]);
        assert_eq!(
            on(&["env", "A=b", "opencode", "--session", "ses_1"]),
            [
                "env",
                "A=b",
                "opencode",
                "--standalone",
                "--session",
                "ses_1"
            ]
        );
        for theirs in [
            &["opencode", "--standalone"][..],
            &["opencode", "--prompt", "x", "--server=http://h"],
            &["opencode", "run", "hi"],
            &["claude"],
        ] {
            assert_eq!(on(theirs), theirs);
        }
        // 1 has no such flag, and no such server.
        assert_eq!(own_server_for(Api::V1, &argv(&["opencode"])), ["opencode"]);
    }

    #[test]
    fn a_version_is_read_out_of_whatever_shape_it_is_printed_in() {
        assert_eq!(major("opencode v2.0.20"), Some(2));
        assert_eq!(major("1.14.47"), Some(1));
        assert_eq!(major("opencode/2.0.20-beta.3"), Some(2));
        assert_eq!(major("2.1"), Some(2));
        // A word with digits in it that is not a version: the dotted run has to
        // start one for this to read anything at all.
        assert_eq!(major("command not found"), None);
        assert_eq!(major(""), None);
    }

    #[test]
    fn opencode_is_recognised_however_it_was_spelled() {
        assert!(is_opencode("opencode"));
        assert!(is_opencode("opencode-cli"));
        assert!(is_opencode("/home/flo/.opencode/bin/opencode"));
        assert!(!is_opencode("claude"));
        assert!(!is_opencode("/usr/bin/opencode-helper"));
        assert!(!is_opencode(""));
    }

    /// The point of the whole exercise: cctop's tabs are already the ones that
    /// matter, and OpenCode 2's are turned off for the run cctop launches —
    /// without touching `cli.json`, which is the user's.
    #[test]
    fn opencode_two_is_launched_with_its_own_tabs_off() {
        let env = launch_env_for(
            Api::V2,
            &[
                "opencode".to_string(),
                "--session".to_string(),
                "ses_1".to_string(),
            ],
        );
        assert_eq!(
            env,
            vec![(CLI_CONFIG_ENV.to_string(), TABS_OFF.to_string())]
        );
    }

    #[test]
    fn no_other_agent_and_no_opencode_one_is_dressed() {
        assert!(launch_env_for(Api::V2, &["claude".to_string()]).is_empty());
        assert!(launch_env_for(Api::V1, &["opencode".to_string()]).is_empty());
        assert!(launch_env_for(Api::V2, &[]).is_empty());
    }

    /// Somebody who launches their own OpenCode with settings in the
    /// environment keeps them: inline settings are merged, and only the tabs are
    /// touched.
    #[test]
    fn an_inline_tab_setting_of_the_users_own_survives() {
        let existing = r#"{"session":{"scrollbar":false},"tabs":{"layout":"vertical"}}"#;
        let merged: serde_json::Value = serde_json::from_str(&tabs_off_from(&|key| {
            (key == CLI_CONFIG_ENV).then(|| existing.to_string())
        }))
        .unwrap();
        assert_eq!(merged["tabs"]["mode"], "off");
        assert_eq!(merged["tabs"]["layout"], "vertical");
        assert_eq!(merged["session"]["scrollbar"], false);
    }

    /// The pre-2.0 spelling is read as the same setting, so leaving it beside
    /// `mode` would leave the file saying both on and off.
    #[test]
    fn the_legacy_boolean_gives_way_to_the_mode_it_became() {
        let existing = r#"{"tabs":{"enabled":true}}"#;
        let merged: serde_json::Value = serde_json::from_str(&tabs_off_from(&|key| {
            (key == CLI_CONFIG_ENV).then(|| existing.to_string())
        }))
        .unwrap();
        assert_eq!(merged["tabs"]["mode"], "off");
        assert!(merged["tabs"].get("enabled").is_none());
    }

    /// An inline value that is not JSON is not something to fail a launch over.
    #[test]
    fn unreadable_inline_settings_are_replaced_rather_than_kept() {
        let written =
            tabs_off_from(&|key| (key == CLI_CONFIG_ENV).then(|| "{not json".to_string()));
        assert_eq!(written, TABS_OFF);
    }
}
