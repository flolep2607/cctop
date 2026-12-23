//! cctop told to quit, whose terminal closes while it is still on the way out.
//!
//! The binary itself, on a pty of its own under a throwaway home. The one
//! transcript there is a FIFO, which holds the worker in its first load for as
//! long as this test likes, so the exit is still waiting on it when the
//! terminal goes.

use std::io::Read;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

use cctop_core::test_wait::waits_for;

/// Regression: ratatui's `Terminal` could not show the cursor on the closed
/// terminal, said so with `eprintln!` to that same terminal, and the panic that
/// caused ended cctop in an abort.
#[test]
fn a_terminal_that_closes_while_cctop_is_quitting_does_not_abort_it() {
    let dir = std::env::temp_dir().join(format!("cctop-terminal-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let project = dir.join(".claude/projects/-work");
    std::fs::create_dir_all(&project).unwrap();
    let transcript = project.join("11111111-2222-3333-4444-555555555555.jsonl");
    let made = Command::new("mkfifo").arg(&transcript).status().unwrap();
    assert!(made.success());

    let (mut master, mut slave) = (0, 0);
    let size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: both fds are written by openpty and only read after it succeeds.
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            &size,
        )
    };
    assert_eq!(opened, 0);
    // SAFETY: openpty just handed us both fds and nothing else owns them.
    let (mut master, slave) = unsafe {
        libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
        (
            std::fs::File::from_raw_fd(master),
            OwnedFd::from_raw_fd(slave),
        )
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_cctop"));
    command
        .env_clear()
        .env("HOME", &dir)
        .env("XDG_RUNTIME_DIR", &dir)
        .env("TERM", "xterm-256color")
        .env("PATH", "/usr/bin:/bin")
        .current_dir(&dir)
        .stdin(slave.try_clone().unwrap())
        .stdout(slave.try_clone().unwrap())
        .stderr(slave);
    // SAFETY: setrlimit is async-signal-safe. One byte, not none: a core
    // piped to a handler ignores zero, and a failure here is a core dump.
    unsafe {
        command.pre_exec(|| {
            let one = libc::rlimit {
                rlim_cur: 1,
                rlim_max: 1,
            };
            libc::setrlimit(libc::RLIMIT_CORE, &one);
            Ok(())
        });
    }
    let mut cctop = command.spawn().unwrap();
    // Its copies of the slave go with it, or closing the master is no hangup.
    drop(command);

    // Read until the screen is handed back, then close.
    let screen = std::thread::spawn(move || {
        let (mut seen, mut buf) = (Vec::new(), [0; 4096]);
        while !seen.windows(8).any(|w| w == b"\x1b[?1049l") {
            match master.read(&mut buf) {
                Ok(n) if n > 0 => seen.extend_from_slice(&buf[..n]),
                _ => return false,
            }
        }
        true
    });
    // A FIFO opens for writing only once somebody is reading it: the worker.
    let mut held = None;
    let loading = waits_for(|| {
        held = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&transcript)
            .ok();
        held.is_some()
    });
    if loading {
        // SAFETY: a signal to our own child, not yet reaped.
        unsafe { libc::kill(cctop.id() as libc::pid_t, libc::SIGTERM) };
    } else {
        let _ = cctop.kill();
    }
    let restored = screen.join().unwrap();
    let mut status = None;
    waits_for(|| {
        status = cctop.try_wait().unwrap();
        status.is_some()
    });
    if status.is_none() {
        let _ = cctop.kill();
        let _ = cctop.wait();
    }
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(loading, "the worker never read the transcript");
    assert!(restored, "cctop ended without handing the screen back");
    assert_eq!(status.and_then(|s| s.code()), Some(0), "{status:?}");
}
