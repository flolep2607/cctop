//! `cctop --sandbox-shell`, the shell an agent with a shell setting is given,
//! run as the agent runs it with a stand-in `ssh` first on `PATH`.

use std::path::Path;
use std::process::{Command, Output, Stdio};

/// An `ssh` that runs the remote command line here, and whose master is gone:
/// `-O check` fails. It leaves its arguments in `args`.
const SSH: &str = r#"#!/bin/sh
echo "$*" > "$(dirname "$0")/args"
while [ $# -gt 0 ]; do
  case $1 in
    -O) exit 255 ;;
    -S|-o) shift 2 ;;
    --) shift; break ;;
    *) shift ;;
  esac
done
exec sh -c "$*"
"#;

fn shell(dir: &Path, target: &str, command: &str) -> Output {
    let path = std::env::var("PATH").unwrap_or_default();
    Command::new(env!("CARGO_BIN_EXE_cctop"))
        .args(["--sandbox-shell", "-c", command])
        .env("PATH", format!("{}:{path}", dir.display()))
        .env("HOME", dir)
        .env("XDG_RUNTIME_DIR", dir)
        .env("CCTOP_SANDBOX", format!("{target}:/srv/app"))
        .env("CCTOP_SANDBOX_SOCKET", dir.join("gone.sock"))
        .env_remove("CCTOP_SANDBOX_MOUNT")
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("run cctop")
}

/// One test, so nothing forks while the stand-in is being written.
#[test]
fn a_command_reaches_the_host_as_the_agent_wrote_it() {
    let dir = std::env::temp_dir().join(format!("cctop-sandbox-shell-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let dir = dir.as_path();
    std::fs::write(dir.join("ssh"), SSH).expect("ssh");
    std::fs::set_permissions(
        dir.join("ssh"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .expect("chmod");

    // Nothing may be added after these: the heredoc would take it into the
    // file, and the others would be syntax errors.
    let out = shell(dir, "box", "cat > out.txt <<EOF\nhello\nEOF");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(dir.join("out.txt")).expect("written"),
        "hello\n"
    );
    for command in ["sleep 0 &", "echo a;", "echo a\n"] {
        let out = shell(dir, "box", command);
        assert!(out.status.success(), "{command:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{command:?}: {out:?}");
    }

    // With the master gone, 255 says so and what to do about it.
    let out = shell(dir, "box", "exit 255");
    assert_eq!(out.status.code(), Some(255));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("connection to box was lost") && said.contains("start the sandbox again"),
        "{said}"
    );

    // The brackets of an IPv6 host are the location's, not ssh's.
    assert!(shell(dir, "[::1]", "true").status.success());
    let args = std::fs::read_to_string(dir.join("args")).expect("args");
    assert!(args.contains(" ::1 -- "), "{args}");
    let _ = std::fs::remove_dir_all(dir);
}
