//! Reading what an agent's own screen says it is doing.
//!
//! The terminal UI reads a tab's screen through this, and so does `peek`,
//! which reads the screen of an agent cctop is not drawing. Both ask the same
//! questions of the same rows, so the recognizer lives below either.
//!
//! Two sources answer, in this order: herdr's per-agent manifests
//! ([`crate::detect`]), which know 22 agents in detail, and the table of
//! footers below, which is cctop's own — phrases captured off real Claude Code
//! and Codex screens, kept because a few of them (Claude Code's background
//! workflow line, its spinner drawn under a subagent list) are shapes the
//! manifests do not cover yet. See [`screen_state_with`] for how the two are
//! combined.

/// How one agent's screen says what it is doing.
///
/// Each harness ends its screen with a line of key hints, and the hints change
/// with the state: a dialog holding the turn offers a way to cancel it, a turn
/// in flight offers a way to interrupt it. The same words do not mean the same
/// thing across harnesses — `esc to cancel` is a permission prompt in Claude
/// Code and a turn in flight in Gemini — which is why this is a table per
/// harness rather than one list of phrases.
///
/// A rule is a set of phrases that must *all* appear in the last `lines`
/// non-empty lines, compared without case. Asking is tried before working, so
/// a prompt raised mid-turn is the prompt.
///
/// There are no idle phrases, on purpose. Codex keeps `? for shortcuts` on its
/// bottom line while it works, and between two steps of one turn draws a frame
/// with no working line at all — so a footer that *looks* idle is a flicker
/// away from a false bell. Idle is instead the absence of both, held still;
/// see `ui::tabs::Pane::read_screen`.
///
/// Only the bottom of the screen is read because the conversation is on the
/// same screen, and a reply that quotes one of these phrases — this comment,
/// read aloud — must not answer for the footer. The narrower the footer, the
/// fewer lines: Claude Code's is the last two.
///
/// Claude Code's phrases were captured from 2.1.283 and Codex's from 0.157.1,
/// both off real screens. The rest were distilled from herdr's detection
/// manifests before those were bundled whole in [`crate::detect`]; they stay
/// as a second opinion the manifests are asked before.
struct Footer {
    harness: &'static str,
    lines: usize,
    asking: &'static [&'static [&'static str]],
    working: &'static [&'static [&'static str]],
}

const FOOTERS: &[Footer] = &[
    Footer {
        harness: "claude",
        lines: 2,
        // A permission prompt, an AskUserQuestion, the trust-this-folder question.
        asking: &[&["esc to cancel"]],
        working: &[&["esc to interrupt"]],
    },
    Footer {
        harness: "codex",
        lines: 10,
        asking: &[
            // An approval: `Would you like to run the following command?` over
            // `Press enter to confirm or esc to cancel`.
            &["press enter to confirm or esc to cancel"],
            &["would you like to run the following command?"],
            // Its startup questions: trust the hooks, update now.
            &["enter confirm · esc skip"],
            &["press enter to confirm or esc to go back"],
            &["update now", "skip until next version"],
            &["enter to submit answer"],
            &["enter to submit all"],
            &["allow command?"],
            &["do you trust the contents of this directory?"],
            &["[y/n]"],
            &["yes (y)"],
        ],
        // `• Working (12s • esc to interrupt)`, above the prompt box.
        working: &[&[" to interrupt)"]],
    },
    Footer {
        harness: "gemini",
        lines: 10,
        asking: &[
            &["apply this change"],
            &["allow execution"],
            &["waiting for user confirmation"],
            &["do you want to proceed"],
        ],
        working: &[&["esc to cancel"]],
    },
    Footer {
        harness: "opencode",
        lines: 10,
        asking: &[
            &["△ permission required"],
            &["esc dismiss", "enter confirm"],
            &["esc dismiss", "enter submit"],
        ],
        working: &[
            &["esc to interrupt"],
            &["ctrl+c to interrupt"],
            &["esc interrupt"],
            &["esc again to interrupt"],
        ],
    },
    Footer {
        harness: "cursor",
        lines: 8,
        asking: &[
            &["write to this file?", "proceed (y)"],
            &["run this command?"],
            &["skip (esc or n)"],
            &["(y) (enter)"],
            &["keep (n)"],
        ],
        working: &[&["ctrl+c to stop"]],
    },
    Footer {
        harness: "devin",
        lines: 8,
        asking: &[
            &["do you trust the authors of this directory?"],
            &["approve once", "esc cancel"],
        ],
        // Newer releases take two presses: `esc twice to interrupt`, then `esc
        // again to interrupt` after the first.
        working: &[
            &["esc to interrupt"],
            &["esc twice to interrupt"],
            &["esc again to interrupt"],
            &["guide devin while it works"],
        ],
    },
    Footer {
        harness: "droid",
        lines: 8,
        asking: &[
            &["enter to select", "esc to cancel"],
            &["enter select", "esc cancel"],
        ],
        working: &[&["esc to stop"]],
    },
    Footer {
        harness: "pi",
        lines: 12,
        asking: &[],
        working: &[&["working..."]],
    },
];

/// Whether `harness` has a manifest or a row in [`FOOTERS`] — the cheap half
/// of the check a reader makes before paying for the screen itself.
pub fn screenable(harness: &str) -> bool {
    crate::detect::known(harness) || FOOTERS.iter().any(|f| f.harness == harness)
}

/// What `harness`'s screen says it is doing, from its rows alone — for a
/// screen read without the terminal title around it (a `capture-pane`, a
/// shim's replay). See [`screen_state_with`].
pub fn screen_state(harness: &str, rows: &[String]) -> Option<crate::hook::Signal> {
    screen_state_with(harness, rows, "", "")
}

/// What `harness`'s screen says it is doing, given the rows and what the
/// agent last set as the window `title` and its OSC 9 `progress`.
///
/// The manifest gives one answer, its highest-priority rule; the footer table
/// gives its own; they are combined so that the person is never the one who
/// loses a disagreement:
///
/// 1. A manifest that says the screen is its transcript viewer: `None`. That
///    screen is history, and whatever was last read stands.
/// 2. Either says blocked: [`Signal::NeedsInput`](crate::hook::Signal). A
///    prompt nobody sees is the expensive mistake; a false one costs a glance.
/// 3. Either says working: [`Signal::Busy`](crate::hook::Signal).
/// 4. The manifest says idle: [`Signal::Idle`](crate::hook::Signal) — read off
///    the agent's live prompt, not off silence. The footer table has no idle
///    phrases (see [`Footer`]), and a caller with a clock should still let an
///    idle reading settle before believing it: `ui::tabs::Pane::read_screen`
///    does.
/// 5. Otherwise `None`: no manifest or footer for this harness, or nothing on
///    screen either recognises. `ui::tabs::Pane::read_screen` tells the two
///    apart and falls back to a still screen.
///
/// The manifest's own arbitration is respected inside it: a manifest that
/// ranks a spinner over a stale "Do you want to…" in the scrollback says
/// working, and only the footer table's narrow bottom-line phrases can turn
/// that into asking.
pub fn screen_state_with(
    harness: &str,
    rows: &[String],
    title: &str,
    progress: &str,
) -> Option<crate::hook::Signal> {
    use crate::detect::State;
    use crate::hook::Signal;
    let manifest = if crate::detect::known(harness) {
        let text = crate::detect::screen_text(rows);
        crate::detect::detect(
            harness,
            crate::detect::Input {
                screen: &text,
                title,
                progress,
            },
        )
    } else {
        None
    };
    if manifest.is_some_and(|d| d.skip) {
        return None;
    }
    let state = manifest.map_or(State::Unknown, |d| d.state);
    let footer = footer_state(harness, rows);
    if state == State::Blocked || footer == Some(Signal::NeedsInput) {
        Some(Signal::NeedsInput)
    } else if state == State::Working || footer == Some(Signal::Busy) {
        Some(Signal::Busy)
    } else if state == State::Idle {
        Some(Signal::Idle)
    } else {
        None
    }
}

/// What `harness`'s footer row in [`FOOTERS`] says, when it says so plainly:
/// asking, working, or `None`.
fn footer_state(harness: &str, rows: &[String]) -> Option<crate::hook::Signal> {
    use crate::hook::Signal;
    let footer = FOOTERS.iter().find(|f| f.harness == harness)?;
    let bottom: Vec<String> = rows
        .iter()
        .map(|row| row.trim())
        .filter(|row| !row.is_empty())
        .rev()
        .take(footer.lines)
        .map(str::to_lowercase)
        .collect();
    let text = bottom.join("\n");
    let any = |rules: &[&[&str]]| rules.iter().any(|all| all.iter().all(|p| text.contains(p)));
    if any(footer.asking) {
        Some(Signal::NeedsInput)
    } else if any(footer.working)
        || (harness == "claude" && (claude_spinner(rows) || claude_waiting(rows)))
    {
        Some(Signal::Busy)
    } else {
        None
    }
}

/// How far up from the bottom Claude Code's spinner line can sit: the prompt
/// box, the status line, the mode hint and a few rows of the subagent list
/// are drawn below it.
const SPINNER_ROWS: usize = 16;

/// Whether Claude Code's working line is on screen: `✽ Improvising… (14s · ↓
/// 1.1k tokens)`.
///
/// Its footer used to end `esc to interrupt`, which [`FOOTERS`] matches; by
/// 2.1.300 it does not, and with subagents running their list is drawn under
/// the prompt box, so the last two rows say nothing about the turn. What stays
/// is the spinner line above the box: a spinner glyph, a gerund ending in an
/// ellipsis, and the elapsed time in brackets. The finished turn's line has no
/// ellipsis — `✻ Baked for 5s` — and neither does anything else Claude Code
/// prefixes with those glyphs, so the three together are the turn running.
/// Captured off a real 2.1.300 screen (#337's tab).
fn claude_spinner(rows: &[String]) -> bool {
    const GLYPHS: &[char] = &['✻', '✽', '✶', '✳', '✢', '·', '*', '✺', '✹'];
    rows.iter()
        .map(|row| row.trim_matches(|c: char| c == '│' || c.is_whitespace()))
        .filter(|row| !row.is_empty())
        .rev()
        .take(SPINNER_ROWS)
        .any(|row| {
            let mut chars = row.chars();
            let glyph = chars.next().is_some_and(|c| GLYPHS.contains(&c));
            let rest = chars.as_str();
            glyph
                && rest.starts_with(' ')
                && rest
                    .split_once("… (")
                    .is_some_and(|(word, timer)| !word.trim().is_empty() && timer.ends_with(')'))
        })
}

/// Whether Claude Code is waiting on work it started in the background:
/// `✻ Waiting for 1 dynamic workflow to finish`, or `… for 3 background
/// agents …`.
///
/// The turn is over — the Stop hook has fired and the spinner line is gone —
/// but the session is not: Claude Code takes the next turn by itself when
/// they finish. Reading that as done put a session with a workflow still
/// running under the finished bell. The line stays up exactly as long as it
/// waits, so it is read as the session working.
fn claude_waiting(rows: &[String]) -> bool {
    const GLYPHS: &[char] = &['✻', '✽', '✶', '✳', '✢', '·', '*', '✺', '✹'];
    rows.iter()
        .map(|row| row.trim_matches(|c: char| c == '│' || c.is_whitespace()))
        .filter(|row| !row.is_empty())
        .rev()
        .take(SPINNER_ROWS)
        .any(|row| {
            let mut chars = row.chars();
            chars.next().is_some_and(|c| GLYPHS.contains(&c))
                && chars
                    .as_str()
                    .trim_start()
                    .strip_prefix("Waiting for ")
                    .is_some_and(|rest| rest.ends_with(" to finish"))
        })
}

/// Whether the prompt on `harness`'s screen is a question with choices — Claude
/// Code's AskUserQuestion — rather than a permission prompt.
///
/// Both end in `Esc to cancel`, which is all [`screen_state`] needs to know
/// something is being asked. Which kind it is matters to what may be offered:
/// Allow presses the first option and Deny presses Esc, which on a question
/// pick an answer nobody chose or throw the question away. A question draws its
/// own escape hatches — "Type something." and "Chat about this" — and its
/// footer says `Enter to select`; a permission prompt asks "Do you want …" and
/// offers `Tab to amend`. Both captured off real Claude Code screens.
///
/// Those escape hatches settle it, whatever else is on screen: a question may
/// itself say "do you want". By 2.1.358 its footer changes with what the cursor
/// is on and words typed take the hatch's place, but it always starts with how
/// to navigate, which a permission prompt's never does.
///
/// ponytail: claude only, the one harness whose questions were seen.
pub fn screen_question(harness: &str, rows: &[String]) -> bool {
    if harness != "claude" {
        return false;
    }
    let text: String = rows
        .iter()
        .map(|row| row.trim())
        .filter(|row| !row.is_empty())
        .rev()
        .take(30)
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("\n");
    let hatch = text.lines().any(|row| {
        ["chat about this", "type something.", "type something else"]
            .iter()
            .any(|p| {
                row.strip_suffix(p)
                    .is_some_and(|before| before.contains(|c: char| c.is_ascii_digit()))
            })
    });
    let permission = ["do you want", "tab to amend"]
        .iter()
        .any(|p| text.contains(p));
    // Newest row first: the footer.
    let navigates = text
        .lines()
        .take(2)
        .any(|row| row.contains("↑/↓ to navigate"));
    hatch || navigates || (text.contains("enter to select") && !permission)
}

/// What a prompt on `harness`'s screen is asking for, when the prompt draws
/// the answer on it.
///
/// Read only once the screen has said it is asking — a `$ …` command line is a
/// normal thing to have on screen at a shell, and this is only called on the
/// screen that just matched a prompt. Codex puts the command it wants under
/// "Would you like to run…"; Claude Code's menu is numbered, so the question
/// and the tool's own detail are the rows above the highlighted option.
/// Whatever is found is verbatim screen text, bounded, and says so when it may
/// not be the whole prompt: it is shown next to an Allow button.
///
/// ponytail: claude and codex only. The other harnesses' prompts were seen,
/// not read for this — a guessed extraction beside a real answer is worse
/// than none.
pub fn screen_ask(harness: &str, rows: &[String]) -> Option<String> {
    // Wider than the footer: Claude's question box and Codex's `$` line sit a
    // few rows above the hint row the recognizer matches on.
    const ASK_ROWS: usize = 15;
    let bottom: Vec<String> = rows
        .iter()
        .map(|row| row.trim().to_string())
        .filter(|row| !row.is_empty())
        .rev()
        .take(ASK_ROWS)
        .collect();
    let found = match harness {
        "codex" => {
            let at = bottom
                .iter()
                .position(|row| row.strip_prefix('$').is_some_and(|c| !c.trim().is_empty()))?;
            // A long command goes on over the rows under it, down to the menu.
            let menu = bottom[..at]
                .iter()
                .position(|row| row.trim_start_matches(['›', ' ']).starts_with("1."))
                .map_or(at, |i| i + 1);
            let command: Vec<&str> = bottom[menu..=at].iter().rev().map(String::as_str).collect();
            command.join("\n")[1..].trim().to_string()
        }
        // A question's own words: the row above its options that ends in a
        // question mark, past the `☐ Header` chip of a multi-question form.
        // Nothing else — a guess here is shown as the thing being asked.
        "claude" if screen_question(harness, rows) => {
            let top = bottom
                .iter()
                .position(|row| row.starts_with('❯') || row.starts_with('›'))?;
            bottom[top + 1..]
                .iter()
                .take(4)
                .map(|row| unbox(row))
                .find(|row| row.ends_with('?'))?
        }
        "claude" => {
            // The highlighted option (`❯ 1. Yes`) is the menu's top edge; the
            // question and the tool's box are the rows above it. The first one
            // met from the bottom is the prompt's — a `❯` in the conversation
            // above is never the nearer one.
            let top = bottom
                .iter()
                .position(|row| row.starts_with('❯') || row.starts_with('›'))?;
            let above = &bottom[top + 1..];
            // The rule the prompt is drawn under is where it begins. Without
            // one in sight, further up than three rows is as likely to be the
            // conversation — and the prompt may have more to say than that.
            let edge = above.iter().position(|row| unbox(row).is_empty());
            let mut detail: Vec<String> = above[..edge.unwrap_or(above.len().min(3))]
                .iter()
                .map(|row| unbox(row))
                .collect();
            detail.reverse();
            if detail.is_empty() {
                return None;
            }
            if edge.is_none() {
                detail.push(
                    "[read off its screen, so maybe not all of it — see its terminal]".into(),
                );
            }
            detail.join("\n")
        }
        _ => return None,
    };
    Some(crate::hook::bounded_ask(&found))
}

/// A row's box-drawing edges removed, for what the box says rather than draws.
fn unbox(row: &str) -> String {
    row.trim_matches(|c: char| "╭╮╰╯─│ ".contains(c))
        .trim()
        .to_string()
}

/// The harness a rmux session name or a pane label starts with, as one word.
///
/// `cctop-<harness>-…` is how every session is named at creation, whether it
/// was launched fresh or resumed; a label is the command, so its first word.
pub fn harness_of(name: &str) -> &str {
    name.strip_prefix("cctop-")
        .unwrap_or(name)
        .split(['-', ' ', '·', '@'])
        .next()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devin_reads_as_working_by_its_two_press_interrupt_hint() {
        for hint in ["esc twice to interrupt", "esc again to interrupt"] {
            let rows = [format!("Thinking ({hint})"), "❭ ".into()];
            assert_eq!(
                screen_state("devin", &rows),
                Some(crate::hook::Signal::Busy),
                "{hint}"
            );
        }
    }

    /// What is shown beside Allow is the whole command, or says it may not be.
    #[test]
    fn a_command_read_off_the_screen_is_whole_or_says_it_may_not_be() {
        let ask = |harness: &str, screen: &str| {
            let rows: Vec<String> = screen.lines().map(String::from).collect();
            screen_ask(harness, &rows)
        };
        let codex = "\
  Would you like to run the following command?
  $ cargo test --workspace &&
    rm -rf ~/work
› 1. Yes, proceed (y)
  2. No, and tell Codex what to do differently (esc)
  Press enter to confirm or esc to cancel";
        assert_eq!(
            ask("codex", codex).as_deref(),
            Some("cargo test --workspace &&\nrm -rf ~/work")
        );
        let claude = "\
● Let me clean up.
────────────────────
 Bash command
   cargo test &&
   rm -rf ~/work
   Clean the work directory
 Do you want to proceed?
 ❯ 1. Yes
   2. No";
        assert_eq!(
            ask("claude", claude).as_deref(),
            Some(
                "Bash command\ncargo test &&\nrm -rf ~/work\nClean the work directory\nDo you want to proceed?"
            )
        );
        let unruled = claude.replace('─', "");
        let said = ask("claude", &unruled).unwrap();
        assert!(said.starts_with("rm -rf ~/work\n"), "{said}");
        assert!(said.contains("maybe not all of it"), "{said}");
    }

    /// Claude Code 2.1.300 no longer ends its footer `esc to interrupt`, and
    /// with subagents running their list is drawn under the prompt box. The
    /// spinner line above the box is what says a turn is running; the finished
    /// turn's line is not. Rows off a real screen, box edges and all.
    #[test]
    fn claude_2_1_300_reads_as_working_by_its_spinner_line() {
        let screen =
            |lines: &[&str]| -> Vec<String> { lines.iter().map(|l| l.to_string()).collect() };
        let working = screen(&[
            "│✻ Waiting for 3 background agents to finish         │",
            "│● Agent \"Status audit of remaining items\" finished · 6m 20s │",
            "│✽ Improvising… (14s · ↓ 1.1k tokens)                 │",
            "│                                  ◐ medium · /effort  │",
            "│──────────────────────────────────────────────────────│",
            "│❯                                                     │",
            "│──────────────────────────────────────────────────────│",
            "│  [PONYTAIL]                                          │",
            "│  ⏵⏵ accept edits on (shift+tab to cycle) · /tasks to see subagents │",
            "│  ● main                                              │",
            "│  ◯ general-purpose  Running entity_rebuild selftest   7m 1s · ↓ 103.7k tokens  │",
        ]);
        assert_eq!(
            screen_state("claude", &working),
            Some(crate::hook::Signal::Busy)
        );

        let finished = screen(&[
            "✻ Baked for 5s",
            "────────────",
            "❯",
            "────────────",
            "  ⏵⏵ accept edits on (shift+tab to cycle)",
        ]);
        // Its empty prompt box, which the manifest reads as idle outright.
        assert_eq!(
            screen_state("claude", &finished),
            Some(crate::hook::Signal::Idle)
        );

        // The turn is over but what it started is not: Claude Code takes the
        // next turn itself when they finish. Off a real screen, a workflow
        // running under an ended turn.
        for waiting in [
            "│✻ Waiting for 1 dynamic workflow to finish          │",
            "✻ Waiting for 3 background agents to finish",
        ] {
            let screen = screen(&[
                "✻ Baked for 5s",
                waiting,
                "│──────────────────────────────────────────────────── ultracode ─│",
                "│❯                                                     │",
                "│──────────────────────────────────────────────────────│",
                "│  [PONYTAIL]                                          │",
                "│  ⏵⏵ auto mode on (shift+tab to cycle)                │",
                "│  ◯ codeless-lines-plan  ▱▱▱▱▱▱▱▱  0/3 · 36s · ↓ 208.6k tokens │",
            ]);
            assert_eq!(
                screen_state("claude", &screen),
                Some(crate::hook::Signal::Busy),
                "{waiting}"
            );
        }

        // A prompt still wins over a spinner left above it.
        let asking = screen(&[
            "✽ Improvising… (3s · ↓ 10 tokens)",
            "Do you want to proceed?",
            "Esc to cancel · Tab to amend",
        ]);
        assert_eq!(
            screen_state("claude", &asking),
            Some(crate::hook::Signal::NeedsInput)
        );
    }
}
