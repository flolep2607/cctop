---
agent:
  instructions: Use this search API to find relevant content across this site with keywords or natural-language queries, instead of crawling individual pages. Results are returned in Markdown.
  endpoint: https://docs.devin.ai/.well-known/search?q={query}
  method: GET
  documentation: https://developers.cloudflare.com/ai-search/how-to/search-for-agents/
---

> ## Documentation Index
> Fetch the complete documentation index at: https://docs.devin.ai/llms.txt
> Use this file to discover all available pages before exploring further.

# Essential Commands

> The must-know Devin CLI commands: starting and resuming sessions, cloud sessions, slash commands, and keyboard shortcuts.

New to Devin CLI? Watch [Introducing Devin CLI](https://docs.devin.ai/cli/introducing-devin-cli.md) for a two-minute tour, then come back here for the commands you'll use every day.

## Starting Devin CLI

By default, sessions happen in a REPL, a graphical terminal interface where you can chat back and forth and observe Devin's actions.

```bash theme={null}
devin                            # Start interactive REPL (no prompt)
devin -- your prompt here        # Start REPL with initial prompt
devin -p "prompt"                # Single-turn, no REPL: print response to stdout and exit
devin -p -- prompt words here    # Same, using -- separator (still works)
```

> [!NOTE]
>
> Use `--` before your prompt so it is interpreted as a prompt and not a subcommand.

> [!TIP]
>
> Single-turn mode (`-p`) is great for scripts and automations.

> [!NOTE]
>
> Type `@` in the prompt input to open autocomplete for local files/directories. Selecting one adds it as context for your message.

> [!TIP]
>
> You can paste images from your clipboard with **Ctrl+V** (**Alt+V** on Windows). Each image appears as an `[Image #1]` token in your draft at the cursor; delete the token to remove the image.

## Running shell commands

Devin may run shell commands while working. If a command is still running after the default wait period, Devin moves it to the background and shows how long it waited along with the background shell ID. Devin can then continue working and check the command's output later.

***

## Modes

Devin CLI has 5 built-in permission modes: **Normal**, **Accept Edits**, **Smart**, **Bypass**, and **Autonomous**, and 3 agent-modes: **Normal**, **Plan**, and **Ask**. For plan and ask, use `/plan` and `/ask`.

> [accordion] Normal
>
> Auto-approves read-only tools within the current directory, and asks for permission for write/execute operations.
>
> ```bash theme={null}
> /normal
> # or
> /mode normal
> ```
>
> This is the default mode.

> [accordion] Accept Edits
>
> Auto-approves file edits within the workspace while still prompting for shell commands and other actions. We expect people to spend most of their time here.
>
> ```bash theme={null}
> /accept-edits
> # or
> /mode accept-edits
> ```

> [accordion] Smart
>
> Auto-approves file edits within the workspace like Accept Edits, and for every other action — shell commands, web fetches, MCP tools — a fast model decides whether it is safe to run without asking. Anything it does not judge clearly safe still prompts, and high-risk categories (package installs, mutating `git`, `rm`, `sudo`, destructive cloud CLI operations, sensitive files) always prompt.
>
> ```bash theme={null}
> /smart
> # or
> /mode smart
> ```
>
> You can also start in smart mode:
>
> ```bash theme={null}
> devin --permission-mode smart
> ```
>
> > [!NOTE]
> >
> > Your organization's policy can remove Smart mode from the available modes. See [Smart Mode](https://docs.devin.ai/cli/reference/permissions.md#smart-mode) for the full behavior.

> [accordion] Bypass
>
> > [!WARNING]
> >
> > Auto-approves **all** tool calls, including writes and shell commands.
>
> ```bash theme={null}
> /bypass
> # or
> /mode bypass
> ```
>
> You can also start in bypass mode:
>
> ```bash theme={null}
> devin --permission-mode bypass
> ```
>
> Aliases: `/yolo`, `/dangerous`
>
> > [!NOTE]
> >
> > Bypass mode **never** overrides organization-level permissions configured by your admin via [Team Settings](https://docs.devin.ai/cli/enterprise/team-settings.md). Admin-enforced deny and ask rules **always** take priority.

> [accordion] Autonomous
>
> Roughly equivalent to Accept Edits in the current workspace, with the additional ability to run any shell command within an [OS-level sandbox](https://docs.devin.ai/cli/reference/configuration/config-file.md#sandbox) (to contain what those commands can actually touch).
>
> ```bash theme={null}
> devin --sandbox --permission-mode autonomous
> ```
>
> Autonomous is the **only** permission mode available when running with `--sandbox`, and it is selected automatically — Normal, Accept Edits, Smart, and Bypass are hidden in sandbox sessions.
>
> In Autonomous mode...
>
> * You are prompted for **capabilities rather than commands**.
>   * Commands respect `Write` scopes and `Read(...)` deny rules via a filesystem sandbox.
>   * Commands prompt you when they try to connect to network resources.
>
> * Read-only operations within the current directory auto-approve.
>
> > [!NOTE]
> >
> > Autonomous relies on the sandbox for safety. Without `--sandbox`, the mode is unavailable — use Bypass if you want unattended execution without OS-level isolation. See [Bypass vs Autonomous](#bypass-vs-autonomous) below for a direct comparison.

### Bypass vs Autonomous

Bypass and Autonomous both reduce approval prompts, but they rely on different safety mechanisms:

| | Bypass | Autonomous |
| - | - | - |
| Requires `--sandbox` | No | Yes (only available in sandbox sessions) |
| Shell commands | Auto-approved, unrestricted | Auto-approved, contained by the sandbox |
| File writes via `edit`/`write` tools | Auto-approved anywhere | Still prompt (granting a scope expands the sandbox) |
| Network access | Unrestricted | Filtered by the sandbox's [domain allow/deny lists](https://docs.devin.ai/cli/reference/configuration/config-file.md#sandbox) |
| Respects admin [Team Settings](https://docs.devin.ai/cli/enterprise/team-settings.md) | Yes | Yes |

Pick Bypass when you trust the agent with your whole machine. Pick `--sandbox` (which selects Autonomous) when you want unattended execution with OS-enforced limits on what files and domains the agent can touch. If you like the feel of bypass but want the agent to have its own computer, try cloud Devin!

## Session History

Your conversation history is saved so you can resume a session later.

```bash theme={null}
devin -c              # Continue the most recent session in the current directory
devin --continue

devin -r              # Pick from recent sessions
devin --resume
devin -r brisk-otter  # Resume a specific session by ID
```

## Devin Cloud

Run Devin in the cloud instead of on your machine, and steer it from the same terminal. See [Cloud CLI](https://docs.devin.ai/cli/cloud.md) and [SSH](https://docs.devin.ai/cli/ssh.md).

```bash theme={null}
devin --cloud                                      # Start a cloud session
devin --cloud -r https://app.devin.ai/sessions/…   # Resume a cloud session by URL
devin ssh <session-id-or-url>                      # SSH into the session's VM
```

Inside a session, `/cloud` switches a fresh local session to the cloud, `/open` opens the cloud session in the web app (`/open desktop` for Devin Desktop), `/handoff` moves work between local and cloud, and `/archive` archives it.

***

## Slash Commands

You can use these commands while in an active session.

### Navigation & Control

| Command | Description |
| - | - |
| `/help` | See all available commands |
| `/exit` or `/quit` | Exit the application |
| `/clear` or `/new` | Clear conversation history (start fresh) |

> [!TIP]
>
> You can also type `exit` or `quit` as plain text (without the `/` prefix) to exit.

### Mode Switching

| Command | Description |
| - | - |
| `/mode` | Show current mode |
| `/mode <name>` | Switch mode (`normal`, `accept-edits`, `smart`, `plan`, `bypass`; `autonomous` in sandbox sessions) |
| `/normal` | Switch to Normal mode (default) |
| `/accept-edits` | Switch to Accept Edits mode |
| `/smart` | Switch to Smart mode |
| `/plan` | Switch to Plan mode |
| `/ask <question>` | Ask a question without making code changes (oneshot) |
| `/bypass` | Switch to Bypass mode (aliases: `/yolo`, `/dangerous`) |

### Model Switching

| Command | Description |
| - | - |
| `/model` | Show model selector |
| `/billing` | Choose whether a provider plan, such as [your ChatGPT plan](https://docs.devin.ai/admin/billing/chatgpt.md), pays for its models (`/billing on`, `/billing off`) |

### Session Management

| Command | Description |
| - | - |
| `/resume` | Open the interactive session picker: all sessions, newest first, with the project directory and age of each. `Alt+G` narrows the list to the current directory |
| `/resume <id>` | Resume session by ID |
| `/ls` | List recent sessions in current directory (alias: `/list-sessions`) |
| `/ls --all` | List all sessions across all directories |
| `/continue` | Resume most recent session |
| `/continue <id>` | Resume session by ID |
| `/rm-session <id>` | Irreversibly delete a session by ID |

### Workspace

| Command | Description |
| - | - |
| `/workspace` | List workspace directories (alias: `/workspaces`) |
| `/add-dir [path]` | Add an additional workspace directory. With no path, list the directories you have added |
| `/undo-add-dir <path>` | Remove a workspace directory |

### Extensibility

| Command | Description |
| - | - |
| `/hooks` | List all loaded hooks with their IDs, event types, and source paths |

### Account & System

| Command | Description |
| - | - |
| `/login` | Authenticate with Devin |
| `/logout` | Clear stored credentials and exit |
| `/update` | Check for and install updates |
| `/upgrade` | Upgrade your subscription plan |
| `/bug` | Report a bug to the Devin CLI developers |
| `/compact` | Force conversation compaction |

> [!NOTE]
>
> If you installed Devin for Terminal via Homebrew, `/update` will direct you to use `brew upgrade devin` instead of performing a self-update.

***

## Keyboard Shortcuts

Here are the most important keyboard shortcuts. See [Keyboard Shortcuts](https://docs.devin.ai/cli/reference/keyboard-shortcuts.md) for more shortcuts.

| Shortcut | Description |
| - | - |
| `Shift+Tab` | Cycle between modes (Normal, Accept Edits, Smart, Bypass, Autonomous) |
| `Ctrl+C` | Clear the draft (text and attachments); cancel the running agent when the draft is empty |
| `Esc` `Esc` | Cancel the running agent (press `Esc` twice within three seconds) |
| `Shift+Enter` | Insert a newline (multi-line input) |
| `Ctrl+V` or `Shift+Insert` | Paste from clipboard |
| `Ctrl+G` | Open external editor |
| `Ctrl+O` | Open full-screen viewer for the thinking trace and full tool cards |
| `@` | Mention files to add as context |


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.