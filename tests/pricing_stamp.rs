//! Every cctop on a machine shares one cache of extracted sessions, stamped
//! with the pricing table the costs came from. A command that never loads the
//! table stamps them as unpriced, and then neither it nor the next cctop can
//! use what the other saved. That is a fact about whole processes, so this
//! runs the real binary.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn cctop(dir: &Path, args: &[&str], stdin: &str) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cctop"))
        .args(args)
        .env("XDG_RUNTIME_DIR", dir.join("run"))
        .env("HOME", dir.join("home"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CCTOP_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).ok();
    assert!(child.wait().unwrap().success(), "{args:?}");
}

#[test]
fn recall_and_the_mcp_server_stamp_the_cache_with_the_loaded_prices() {
    let dir = std::env::temp_dir().join(format!("cctop-pricing-stamp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join("home/.claude/projects/-tmp-x");
    for sub in ["run", "config", "data", "cache/cctop"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("11111111-1111-4111-8111-111111111111.jsonl"),
        r#"{"type":"user","sessionId":"11111111-1111-4111-8111-111111111111","cwd":"/tmp/x","timestamp":"2026-10-01T10:00:00.000Z","message":{"role":"user","content":"why is the cache sharded"}}
{"type":"assistant","sessionId":"11111111-1111-4111-8111-111111111111","cwd":"/tmp/x","timestamp":"2026-10-01T10:00:05.000Z","requestId":"r1","message":{"id":"m1","role":"assistant","model":"claude-opus-4-5","content":[{"type":"text","text":"one file grew too large"}],"usage":{"input_tokens":10,"output_tokens":5}}}
"#,
    )
    .unwrap();
    // Fetched now, so nothing here goes to the network for a newer one.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    std::fs::write(
        dir.join("cache/cctop/litellm-pricing.json"),
        format!(
            r#"{{"_fetchedAt":{now},"data":{{"some-model":{{"input_cost_per_token":0.000001,"output_cost_per_token":0.000002}}}}}}"#
        ),
    )
    .unwrap();

    let cache = dir.join("cache/cctop/cost-cache.json");
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_sessions","arguments":{}}}"#;
    let mcp = format!("{call}\n");
    for (args, stdin) in [(&["recall", "sharded"][..], ""), (&["--mcp"][..], &mcp)] {
        let _ = std::fs::remove_file(&cache);
        cctop(&dir, args, stdin);
        let saved = std::fs::read_to_string(&cache).unwrap();
        assert!(saved.contains("|p"), "{args:?} saved no stamp: {saved}");
        assert!(!saved.contains("|p0"), "{args:?} saved unpriced: {saved}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
