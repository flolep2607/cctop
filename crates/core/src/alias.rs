//! Shell aliases that route agent commands through cctop's pty shim.
//!
//! An agent started straight from the shell owns a terminal cctop can't type
//! into; started as `cctop claude` it runs on a pty cctop holds, which is what
//! makes `s` work. That difference is invisible in use, so the alias is worth
//! installing for the user rather than documenting and hoping.
//!
//! The block is written once, marked, and self-guarding: every alias is
//! conditional on both cctop and the agent being on `PATH`, so an uninstalled
//! cctop leaves `claude` meaning the real `claude` instead of a broken command.

use crate::util::write_atomic;
use std::path::PathBuf;

const BEGIN: &str = "# >>> cctop >>>";
const END: &str = "# <<< cctop <<<";

/// Agent commands worth routing through the shim. Absent ones are skipped by the
/// block's own guard, so listing an agent the user doesn't have costs nothing.
///
/// Also the list the new-tab launcher and the handoff picker offer, filtered to
/// what is on `PATH`. `agy` is the Antigravity CLI's command; an agent cctop
/// knows no flags for is started bare, local only, which is all it needs.
/// `cursor-agent` is Cursor's own CLI; its successor `grok` is left out until
/// cctop can read its sessions, since a tab of one would never get a row.
pub const AGENTS: &str = "claude codex devin opencode pi agy cursor-agent";

/// The managed block, in the bash/zsh syntax both shells share.
fn block() -> String {
    format!(
        "{BEGIN}\n\
         # Added by cctop so it can type into these sessions (press `s` in the UI).\n\
         # Remove with `cctop --remove-alias`, or delete this block by hand. The\n\
         # guards make each alias a no-op unless both commands exist, so removing\n\
         # cctop leaves the agents working as before.\n\
         if command -v cctop >/dev/null 2>&1; then\n\
         \x20 for _cctop_agent in {AGENTS}; do\n\
         \x20   command -v \"$_cctop_agent\" >/dev/null 2>&1 && alias \"$_cctop_agent=cctop $_cctop_agent\"\n\
         \x20 done\n\
         \x20 unset _cctop_agent\n\
         fi\n\
         {END}\n"
    )
}

/// Shell startup files to manage, limited to those that already exist: creating
/// a `.bashrc` for someone who runs zsh would be litter, not help.
///
/// [`crate::config::HOME`] rather than `$HOME`, which a `sudo` may have kept:
/// root installing its aliases must not edit the invoking user's `.bashrc`.
fn rc_files() -> Vec<PathBuf> {
    let home = &*crate::config::HOME;
    [".zshrc", ".bashrc"]
        .iter()
        .map(|f| home.join(f))
        .filter(|p| p.is_file())
        .collect()
}

/// Fish's own file, which is a whole file rather than a block.
///
/// Fish sources everything in `conf.d` automatically, so the aliases get a file
/// of their own: nothing to parse back out of `config.fish`, and removal is a
/// deletion. `None` unless fish is configured on this machine.
///
/// Fish keeps its config under `~/.config/fish` rather than wherever
/// `dirs::config_dir` points, which is why that is not consulted.
fn fish_file() -> Option<PathBuf> {
    let base = crate::config::env_dir("XDG_CONFIG_HOME")
        .unwrap_or_else(|| crate::config::HOME.join(".config"));
    let fish = base.join("fish");
    fish.is_dir()
        .then(|| fish.join("conf.d").join("cctop.fish"))
}

/// Fish equivalent of [`block`]. Same guards, fish syntax.
fn fish_config() -> String {
    format!(
        "# Added by cctop so it can type into these sessions (press `s` in the UI).\n\
         # Remove with `cctop --remove-alias`, or delete this file. The guards make\n\
         # each alias a no-op unless both commands exist, so removing cctop leaves\n\
         # the agents working as before.\n\
         if type -q cctop\n\
         \x20   for _cctop_agent in {AGENTS}\n\
         \x20       if type -q $_cctop_agent\n\
         \x20           alias $_cctop_agent \"cctop $_cctop_agent\"\n\
         \x20       end\n\
         \x20   end\n\
         end\n"
    )
}

/// `text` with any previously written block removed.
fn without_block(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    for line in text.lines() {
        if line.trim_end() == BEGIN {
            skipping = true;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
        if skipping && line.trim_end() == END {
            skipping = false;
        }
    }
    // A start with no end is a block someone has edited, and what follows it is
    // theirs: removing "to the end marker" would remove the rest of the file.
    // Leaving it means a second block is appended, which is the cheaper mistake.
    if skipping {
        return text.to_string();
    }
    out
}

/// What became of the startup files that needed changing.
#[derive(Default)]
pub struct Edited {
    pub changed: Vec<PathBuf>,
    /// The ones that could not be written and are as they were, each said in a
    /// sentence.
    pub failed: Vec<String>,
}

impl Edited {
    fn note(&mut self, path: PathBuf, written: std::io::Result<()>) {
        match written {
            Ok(()) => self.changed.push(path),
            Err(e) => self
                .failed
                .push(format!("could not write {}: {e}", path.display())),
        }
    }
}

/// Write the aliases into every shell's startup file, replacing any earlier
/// copy.
pub fn install() -> Edited {
    let mut edited = edit(rc_files(), |text| {
        let mut out = without_block(text);
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&block());
        out
    });
    if let Some(path) = fish_file()
        && std::fs::read_to_string(&path).ok() != Some(fish_config())
    {
        let written = write_atomic(&path, fish_config().as_bytes(), false);
        edited.note(path, written);
    }
    edited
}

/// Remove the aliases from every shell's startup file.
pub fn remove() -> Edited {
    let mut edited = edit(rc_files(), without_block);
    if let Some(path) = fish_file()
        && path.is_file()
    {
        let removed = std::fs::remove_file(&path);
        edited.note(path, removed);
    }
    edited
}

/// Atomically, because these are the user's own files: written in place, a full
/// disk left one cut off in the middle of our block, which is a syntax error in
/// every shell they opened afterwards.
fn edit(files: Vec<PathBuf>, f: impl Fn(&str) -> String) -> Edited {
    let mut edited = Edited::default();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let new = f(&text);
        // Rewriting an unchanged file would bump its mtime for nothing, and
        // would report a change that didn't happen.
        if new != text {
            let written = write_atomic(&path, new.as_bytes(), false);
            edited.note(path, written);
        }
    }
    edited
}

/// Whether a shell startup file already carries the managed block, so a user
/// who installed it deliberately isn't asked about it again after a cache wipe.
fn already_installed() -> bool {
    rc_files()
        .iter()
        .any(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(BEGIN)))
        || fish_file().is_some_and(|p| p.is_file())
}

/// Ask, once, before touching the user's shell configuration.
///
/// Editing someone's `.zshrc` is not something to do quietly: the old
/// behaviour wrote the block on first launch and announced it with a line the
/// alternate screen covered milliseconds later, which in practice meant a
/// silent edit. Declining is a complete answer — everything works except the
/// keys that need cctop to own the agent's pty (`s`, `a`), and those come back
/// by starting agents as `cctop claude` or running `cctop --install-alias`.
///
/// Callers must only reach this on an interactive TTY.
pub fn ask_on_first_run(prefs: &mut crate::cache::UiPrefs) {
    // The flag means "the first-run question has been settled", either by
    // installing or by declining, so removing the block stays removed.
    if prefs.shell_alias_installed {
        return;
    }
    // Nowhere to write, nothing to ask about.
    if rc_files().is_empty() && fish_file().is_none() {
        return;
    }
    if already_installed() {
        prefs.shell_alias_installed = true;
        prefs.save();
        return;
    }

    let files: Vec<String> = rc_files()
        .iter()
        .chain(fish_file().iter())
        .map(|p| p.display().to_string())
        .collect();
    eprintln!(
        "cctop can alias {AGENTS} to `cctop <agent>` in {} so it can type into \
         and attach to those sessions (the `s` and `a` keys).",
        files.join(" and ")
    );
    eprint!("Install the alias? [y] install / [n] no, don't ask again: ");
    let _ = std::io::Write::flush(&mut std::io::stderr());

    let mut answer = String::new();
    match std::io::stdin().read_line(&mut answer) {
        // End-of-input or a read error is not an answer, and neither is a bare
        // Enter. Recording a decline nobody typed would close the question
        // forever, which is the one outcome this prompt must not reach by
        // accident.
        Ok(0) | Err(_) => return,
        Ok(_) if answer.trim().is_empty() => return,
        Ok(_) => {}
    }
    let yes = matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes");

    prefs.shell_alias_installed = true;
    prefs.save();

    if !yes {
        eprintln!(
            "Not installed. cctop works as before; run `cctop --install-alias`, \
             or start agents as `cctop <agent>`, to enable those keys."
        );
        return;
    }
    let edited = install();
    for failure in &edited.failed {
        eprintln!("cctop: {failure}. `cctop --install-alias` tries again.");
    }
    match edited.changed.as_slice() {
        [] if !edited.failed.is_empty() => {}
        [] => eprintln!("No shell startup file needed changing."),
        changed => {
            let changed: Vec<_> = changed.iter().map(|p| p.display().to_string()).collect();
            eprintln!(
                "Updated {}. Undo with `cctop --remove-alias`.",
                changed.join(" and ")
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installing has to be repeatable — the block is rewritten on every version
    /// that changes it — and removing has to leave the file exactly as found.
    #[test]
    fn the_block_is_replaced_not_stacked_and_removes_cleanly() {
        let original = "export PATH=$PATH:/opt/bin\nalias ll='ls -l'\n";
        let installed = {
            let mut t = without_block(original);
            t.push_str(&block());
            t
        };
        assert_eq!(installed.matches(BEGIN).count(), 1);

        // A second install over the first leaves one block, not two.
        let again = {
            let mut t = without_block(&installed);
            t.push_str(&block());
            t
        };
        assert_eq!(again, installed);
        assert_eq!(without_block(&again), original);
    }

    /// Regression: a write that failed was reported as nothing to change, over a
    /// file it had already truncated. The name is one a temporary beside it
    /// cannot have, which fails the write whoever runs the test.
    #[test]
    fn a_startup_file_that_cannot_be_written_is_whole_and_named() {
        let dir = tempfile::tempdir().unwrap();
        let rc = dir.path().join("r".repeat(250));
        std::fs::write(&rc, "mine\n").unwrap();
        let edited = edit(vec![rc.clone()], |text| format!("{text}more\n"));
        assert!(edited.changed.is_empty());
        assert_eq!(edited.failed.len(), 1);
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), "mine\n");
    }

    /// The user's own lines around the block must survive its removal.
    #[test]
    fn removal_keeps_surrounding_lines() {
        let text = format!("before\n{}after\n", block());
        assert_eq!(without_block(&text), "before\nafter\n");
    }

    /// Regression: a block whose end marker had been edited away swallowed
    /// every line after it, so the next install or remove truncated the rc
    /// file from our marker to its end.
    #[test]
    fn an_unclosed_block_removes_nothing() {
        let text = format!("before\n{BEGIN}\nexport PATH=$HOME/bin:$PATH\n");
        assert_eq!(without_block(&text), text);
    }
}
