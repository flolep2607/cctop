#### Features

# Terminal UI plan mode

This page covers the Terminal UI. For the Agents Window, see [Plan Mode in the Agents Window](/build/agents-window/agent/plan-mode).

In plan mode the agent explores the codebase and drafts a plan for your approval before it edits anything.

## When to use

| | |
| --- | --- |
| **Use for** | Ambiguous architecture, unclear requirements, or high-impact restructures |
| **Skip for** | Clear one-path changes, obvious bug fixes, renames, formatting, pure research ([explore](/build/features/subagents) instead) |

## Enter plan mode

* **`/plan`**: Enter plan mode (active on your next prompt). `/plan <description>` enters and starts a turn.
* **`Shift+Tab`**: Cycle modes. From Agent, one press lands on Plan (then Ask, Auto when available, then Always-approve).

The agent can enter plan mode on its own when a task looks ambiguous. That is not a permission prompt. Leave with `Shift+Tab` when idle, or with `q` on the approval screen.

## Review and approve

When planning finishes, the TUI opens a plan preview. Auto and always-approve do not skip this review. Use **`/view-plan`** (aliases `/show-plan`, `/plan-view`) to reopen a saved preview.

| Shortcut | Action |
| -------- | ------ |
| `a` | Approve and start building (or approve with pending comments) |
| `s` | Request changes (type notes, then Enter) |
| `c` | Comment on the selected line or range |
| `q` | Quit plan and turn plan mode off |
| `Tab` | Focus between plan preview and prompt |

An empty plan still opens this surface. Plan mode stays on until you approve or quit.

## Caveats

* Only Markdown files may be edited until you approve. Other edits are rejected, including under auto or always-approve. Reads, bash, and MCP still follow [permission mode](/build/features/permissions). Plan mode gates edit tools, not the shell—bash can still write via redirection.
* Edits by [subagents](/build/features/subagents) are refused the same way. They inherit permission mode (including auto and always-approve).
* Status shows `plan` while planning and `plan approval` on the review screen. `Shift+Tab` always reaches plan mode with auto-review and always-approve off. After `/plan` in an open session, or when the agent enters plan mode itself, the `auto-review` or `always-approve` flag stays beside `plan` and `plan approval`.
