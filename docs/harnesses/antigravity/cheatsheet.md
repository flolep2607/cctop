# Commands and keyboard shortcuts cheat sheet

Available on: Antigravity App, Antigravity CLI, Web

Use this page as a quick reference for keyboard shortcuts, CLI launch commands, prompt prefixes, [slash commands](#common-slash-commands), and [customization building blocks](#customize-and-extend) (skills, rules, subagents, plugins, hooks, and MCP) in the **Antigravity App** and **Antigravity CLI**. Select a tab to see shortcuts for each surface.

 

## Antigravity App

To view or customize shortcuts for your operating system, open **Settings** (Cmd + , on macOS or Ctrl + , on Windows and Linux) and select **Shortcuts**, or open **Shortcuts** directly with Cmd + Option + / on macOS (Ctrl + Shift + / on Windows and Linux). In the [command palette](/docs/search), the **Commands** category also displays the shortcut next to each command that has one.

### Essentials

Start with these six everyday shortcuts:

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Search conversations | Cmd + K | Ctrl + K |
| Search files | Cmd + P | Ctrl + P |
| Focus the message box | Cmd + L / Cmd + I | Ctrl + L / Ctrl + I |
| Open model selector | Cmd + / | Ctrl + / |
| New conversation | Cmd + N | Ctrl + N |
| Cancel active response | Ctrl + C | Ctrl + D |

### Search and navigation

The first four shortcuts open the command palette with the **Conversations**, **Files**, **Commands**, or **Projects** category selected:

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Search conversations | Cmd + K | Ctrl + K |
| Search files | Cmd + P | Ctrl + P |
| Search commands | Cmd + Shift + P | Ctrl + Shift + P |
| Search projects | Cmd + Shift + K | Ctrl + Shift + K |
| Search across workspace code | Cmd + Shift + F | Ctrl + Shift + F |
| Find in conversation or file | Cmd + F | Ctrl + F |
| Go back | Cmd + \[ | Ctrl + \[ |
| Go forward | Cmd + \] | Ctrl + \] |
| Open **Settings** | Cmd + , | Ctrl + , |
| Search **Settings** | Cmd + Option + , | Ctrl + Alt + , |
| Open **Shortcuts** | Cmd + Option + / | Ctrl + Shift + / |

Inside **Settings**, pressing Cmd + F (Ctrl + F on Windows and Linux) focuses the Settings search box and selects any existing query. **Automations** has no default shortcut, but you can assign one in **Settings** > **Shortcuts**.

### Conversations

Use these shortcuts to start, navigate, split, pin, and archive conversations:

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| New conversation | Cmd + N | Ctrl + N |
| Previous conversation | Option + ↑ | Alt + ↑ |
| Next conversation | Option + ↓ | Alt + ↓ |
| Jump to previous turn | Cmd + Option + \[ (or \[) | Ctrl + Alt + \[ (or \[) |
| Jump to next turn | Cmd + Option + \] (or \]) | Ctrl + Alt + \] (or \]) |
| Split right | Cmd + D | Ctrl + D |
| Split down | Cmd + Shift + D | Ctrl + Shift + D |
| Pin or unpin conversation | Cmd + Option + P | Alt + Shift + P |
| Archive conversation | Cmd + Option + A | Ctrl + Alt + A |

Previous and next follow the order of conversations in the sidebar. Plain \[ and \] jump between turns when focus is outside a text input. The split shortcuts open a second conversation next to or below the current one.

### Message box and agent control

In the message box, type `@` to [mention context](/docs/at-mentions), such as a file or a [rule](/docs/rules), and type `/` to run a [slash command](/docs/slash-commands) or [skill](/docs/skills).

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Focus the message box | Cmd + L / Cmd + I | Ctrl + L / Ctrl + I |
| Send your message | Enter | Enter |
| Start a new line | Shift + Enter | Shift + Enter |
| Cancel active response | Ctrl + C | Ctrl + D |
| Accept waiting agent step | Option + Enter | Alt + Enter |
| Reject waiting agent step | Option + Shift + Backspace | Alt + Shift + Backspace |
| Open model selector | Cmd + / | Ctrl + / |
| Open project selector | Cmd + ; | Ctrl + ; |
| Open environment selector | Cmd + . | Ctrl + . |
| Start or stop voice input | Ctrl + M | Ctrl + M |
| Mute or unmute voice mic | Option + M | Alt + M |
| Mute or unmute voice speaker | Option + Shift + M | Alt + Shift + M |

You can also click **Cancel** (the red square) in an empty message box to stop the agent while it is working, or run [`/btw`](/docs/commands/btw) to ask a read-only side question without interrupting the active turn. When you have text selected in an agent response, an artifact, a file, or a diff, Cmd + L (Ctrl + L) quotes that selection instead of only focusing the input. On some plans, voice input records only while you hold Ctrl + M.

### Selected text

Use these shortcuts to quote, comment on, or ask a side question about text you select:

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Quote selected text | Cmd + L / Cmd + I | Ctrl + L / Ctrl + I |
| Comment on selected text | c / Cmd + Option + M | c / Ctrl + Alt + M |
| Ask a side question about selection | Cmd + E | Ctrl + E |

To quote text, select it in an agent response, an artifact, a file, or a diff, and press the shortcut. To comment, select text in an artifact, a file, or a diff, and press c or select **Comment** next to the selection.

### Panels and layout

Use these shortcuts to control the sidebar, [side panel](/docs/side-panel), terminal, and zoom level:

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Show or hide sidebar | Cmd + B | Ctrl + B |
| Show or hide side panel | Cmd + Shift + B | Ctrl + Shift + B |
| Maximize or restore side panel | Cmd + Shift + M | Ctrl + Shift + M |
| New side panel tab | Cmd + T | Ctrl + T |
| Reopen last closed tab | Cmd + Shift + T | Ctrl + Shift + T |
| Next side panel tab | Ctrl + Tab | Ctrl + Tab |
| Previous side panel tab | Ctrl + Shift + Tab | Ctrl + Shift + Tab |
| Close current side panel tab | Cmd + W | Ctrl + W |
| Show or hide terminal | Cmd + J / Ctrl + \` | Ctrl + J / Ctrl + \` |
| Show or hide **Overview** | Cmd + Option + O | Ctrl + Alt + O |
| Zoom in | Cmd + \= | Ctrl + \= |
| Zoom out | Cmd + \- | Ctrl + \- |
| Reset zoom | Cmd + 0 | Ctrl + 0 |

The terminal opens as a tab in the side panel. **Overview** is the panel at the top right of a conversation that links to views such as [**Review**](/docs/review-changes), **Files**, and **Terminal**.

If the side panel is closed, Cmd + W (Ctrl + W) closes the focused split pane instead, or leaves the conversation if the view isn’t split.

Note

**Using Antigravity on the web**: Installing as a standalone desktop PWA uses the same shortcuts above. In a regular browser tab, browser-reserved keys switch to these alternates:

| Action | macOS (browser tab) | Windows and Linux (browser tab) |
| --- | --- | --- |
| Focus, quote, or mention | Cmd + I | Ctrl + I |
| New conversation | Cmd + Shift + O / L | Ctrl + Shift + O / L |
| Show or hide side panel | Cmd + Option + B | Ctrl + Alt + B |
| Next or previous side panel tab | Cmd + Shift + . / , | Ctrl + Shift + . / , |

Browser tab management (new, reopen, or close tab), maximize side panel, back/forward navigation, and zoom stay handled by your browser.

### Antigravity App slash commands

These slash commands are available in the **Antigravity App** (not the CLI), generated from the shared command registry. For commands shared with the Antigravity CLI, refer to [Common slash commands](#common-slash-commands).

| Command | What it does | Available on |
| :-- | :-- | :-- |
| [`/automation`](/docs/commands/automation) | Sets up a recurring background task that you manage in the Automations tab. | App, Web |
| [`/generative_ui`](/docs/commands/generative-ui) | Builds an interactive widget, such as a diagram, chart, or explainer, in the side panel or inline in the conversation. | App |
| [`/mcp-app-development`](/docs/commands/mcp-app-development) | Loads the MCP Apps development guide so the agent can build, theme, package, or debug interactive MCP App plugins. | App |

### Customize Antigravity App shortcuts

In Antigravity App `v2.29.0` and later, you can edit shortcuts directly in **Settings** > **Shortcuts**. The list groups shortcuts into **Recommended**, **Navigation**, **Conversation**, and **Layout Controls**. Select any command to record a new key combination, add or remove bindings, or reset shortcuts back to their defaults. If a combination conflicts with another command, the recorder highlights the conflict before saving.

![The Shortcuts page in Antigravity App settings on Linux, showing the Recommended shortcuts Open Conversation Picker (Ctrl+K), Open File Search (Ctrl+P), Focus Input (Ctrl+L), and New Conversation (Ctrl+N), followed by the start of the Navigation section](/assets/image/docs/cheatsheet/app-settings-shortcuts.png)

## Antigravity CLI

To see the active list of shortcuts, press ? in an empty prompt box. The **Keyboard Shortcuts** list reflects the keys currently bound, including any that you changed, except for basic navigation keys such as arrow keys. Press ↑ and ↓ to scroll the list, and press Esc to close it.

CLI shortcuts use the same Ctrl bindings on macOS, Windows, and Linux (macOS terminals reserve Cmd for terminal actions, though Cmd + V also pastes clipboard images alongside Ctrl + V). On macOS, Alt shortcuts use the Option key and work out of the box without enabling **Use Option as Meta key** in your terminal (set `AGY_CLI_MAC_OPTION_AS_ALT=0` to restore default macOS Option symbols).

### Launch commands and flags

Run `agy` from your shell to start an interactive session, resume work, or run a one-off prompt non-interactively:

| Command | What it does |
| --- | --- |
| `agy` | Start an interactive CLI session in the current directory. |
| `agy -i "fix the failing test"` | Run an initial prompt interactively and keep the session open. |
| `agy -p "summarize git diff"` | Run a single prompt in [headless mode](/docs/cli/headless) and print the response (`--output-format json` for JSON). |
| `agy -c` | Continue the most recent conversation (`--continue`). |
| `agy --conversation <id>` | Resume a specific saved conversation by ID. |
| `agy --mode plan` | Launch in a specific [execution mode](/docs/cli/modes) (`accept-edits`, `auto`, or `plan`). |
| `agy --model <name> --effort high` | Pick a [model](/docs/models) (`agy models`) and [reasoning effort](/docs/cli/commands/effort) on launch. |
| `agy --sandbox` | Enable the OS terminal sandbox for the session. |
| `agy mcp` / `agy plugin` / `agy update` | Manage [MCP servers](/docs/mcp?tab=cli), manage [plugins](/docs/plugins?tab=cli), or update the CLI. |

For the full list of startup flags and subcommands, refer to [CLI commands](/docs/cli/reference#command-line-flags).

### Prompt box prefixes

Type these characters in the prompt box:

| Type | Result |
| --- | --- |
| `/` | Opens the list of [slash commands](/docs/slash-commands) and [skills](/docs/skills). |
| `@` | Suggests files and directories to [mention](/docs/at-mentions), [rules](/docs/rules), and [subagents](/docs/subagents) at the start of a prompt. |
| `!` | In an empty prompt box, turns on bash mode. |
| `?` | In an empty prompt box, opens the **Keyboard Shortcuts** list. |
| `\` then Enter | Inserts a new line. |

In bash mode, the CLI runs what you type as a shell command and shows the output in the conversation. Press Esc to leave bash mode. Use `\` then Enter if your terminal doesn’t send Shift + Enter.

### While the agent is working

Use these mid-turn controls without losing your place:

| Key | Action |
| --- | --- |
| Esc | Interrupt the agent, or close the open panel. |
| Alt + M | Send with the opposite **Queued Messages** setting. |
| Ctrl + B twice | Move a running shell command to the background. |
| Alt + J | Jump to the subagent waiting for approval. |
| Ctrl + K | Approve the waiting subagent’s request. |
| [`/btw`](/docs/commands/btw) | Ask a read-only side question without interrupting the active turn or adding to history. |

With Alt + M, a message sent while the agent is working is queued if your **Queued Messages** setting sends messages immediately, and sent immediately if the setting queues them.

### Writing prompts

Use these keys while writing a prompt:

| Key | Action |
| --- | --- |
| Enter | Send your prompt. |
| Shift + Enter / Ctrl + J | Insert a new line (also Alt + Enter). |
| ↑ / ↓ | Browse your prompt history. |
| Ctrl + A / Ctrl + E | Move the cursor to the start or end of the line. |
| Esc twice | Clear a non-empty prompt. On an empty idle prompt, open transcript mode (full-screen) or the chat-only rewind picker (inline mode, `v1.5.19+`). |
| Ctrl + G | Edit your prompt in your external editor (`$EDITOR`). |
| Ctrl + V / Alt + V | Paste an image or video from the clipboard. |
| Ctrl + \_ / Ctrl + Shift + \- | Undo your last edit. |
| Ctrl + Shift + Z | Redo the last undone edit. |
| Ctrl + Y | Yank (paste from the kill ring). |

### Agent and session control

Use these keys to control modes, views, voice mode, swarms, and the CLI session:

| Key | Action |
| --- | --- |
| Esc twice | On an empty idle prompt, open transcript mode (full-screen) or chat-only rewind picker (inline mode, `v1.5.19+`; workspace files stay untouched). |
| Ctrl + C | Interrupt the agent. When it’s idle, press twice to exit. |
| Ctrl + D | In an empty prompt box, exit the CLI. On non-empty text, forward delete. |
| Shift + Tab | Cycle through [execution modes](/docs/cli/modes). |
| Ctrl + O | Expand or collapse details of the agent’s steps. |
| Ctrl + R | Open or close artifact review. |
| Alt + S | Open the [live swarm board](/docs/swarm#live-board) full screen. |
| Alt + X | Dismiss a finished swarm’s [status row](/docs/swarm#live-status-line). |
| F5 | Start or stop [voice dictation](/docs/cli/commands/voice). |
| F6 / Shift + F6 | Start or mute a live voice call (Shift + F6 toggles mute only). |
| F7 | End a live voice call. |
| Ctrl + L | Clear and refresh the screen. |
| Ctrl + Z | Suspend the CLI on macOS and Linux. Run `fg` in your shell to return. |

### Lists, panels, and confirmations

Use these keys in lists, panels (such as `/resume` and the **Keyboard Shortcuts** list), and confirmation prompts:

| Key | Action |
| --- | --- |
| ↑ / ↓ | Move the selection up or down. |
| ← / → | Switch tabs or pages. |
| Tab | Complete the highlighted suggestion, or switch to the next tab. |
| PgUp / PgDn | Scroll one page up or down. |
| Shift + ↑ / Shift + ↓ | Scroll up or down half a page. |
| Ctrl + Home / Ctrl + End | Jump to the top or bottom. |
| F2 | Rename the selected conversation in [`/resume`](/docs/cli/commands/resume). |
| F4 | Delete the selected conversation in `/resume`. |
| y / n | Approve or reject a tool, command, or artifact confirmation prompt. |
| Shift + A | Approve all generated artifacts in the Review panel. |

### Antigravity CLI slash commands

These slash commands are available in the **Antigravity CLI** (not the App), generated from the shared command registry. **Available on** notes when a command also works in IDE extensions. For commands shared with the Antigravity App, refer to [Common slash commands](#common-slash-commands).

| Command | What it does | Available on |
| :-- | :-- | :-- |
| [`/codesearch`](/docs/cli/commands/codesearch) | Removed from Antigravity CLI; ask the agent to search your workspace instead. | CLI |
| [`/voice`](/docs/cli/commands/voice) | Talks with the agent out loud in voice mode, or dictates a prompt with a live transcript. | CLI |
| [`/diff`](/docs/cli/commands/diff) | Shows workspace changes, commit history, and the agent’s turns in an interactive diff viewer. | CLI |
| [`/context`](/docs/cli/commands/context) | Shows how much of the model’s context window the conversation uses. | CLI |
| [`/resume`](/docs/cli/commands/resume) | Finds and reopens a past conversation. | CLI |
| [`/agents`](/docs/cli/commands/agents) | Switches between custom agents and monitors background subagents. | CLI |
| [`/permissions`](/docs/cli/commands/permissions) | Manages the agent’s permission rules in an interactive panel. | CLI |
| [`/effort`](/docs/cli/commands/effort) | Sets how much reasoning effort the model spends, trading speed for depth. | CLI |
| [`/statusline`](/docs/cli/commands/statusline) | Turns the status line on or off, or sets a command that renders it. | CLI |
| [`/title`](/docs/cli/commands/title) | Turns live terminal window titles on or off. | CLI |
| [`/usage`](/docs/cli/commands/usage) | Shows how much of your model quota you’ve used. | CLI, IDE extensions (JetBrains, Android Studio, Zed, Xcode) |
| [`/credits`](/docs/cli/commands/credits) | Shows your AI credit balance, with links to buy more. | CLI |
| [`/changelog`](/docs/cli/commands/changelog) | Opens the Antigravity CLI release notes in your terminal. | CLI |

### Customize CLI shortcuts

To change a shortcut, run `/keybindings` to open `~/.gemini/antigravity-cli/keybindings.json` in your editor. For the file format and remappable actions, refer to [Keybindings configuration](/docs/settings?tab=cli#keybindings-configuration). For the full list of default bindings and flags, refer to [CLI commands](/docs/cli/reference#default-keybindings).

![The Keyboard Shortcuts list in the Antigravity CLI, open on the shortcuts tab below the prompt box, showing keys such as alt+m (Send with opposite Queued Messages setting), ctrl+g (Open prompt in $EDITOR), ctrl+o (Toggle trajectory view), and ctrl+r (Review artifact)](/assets/image/docs/cheatsheet/cli-shortcuts-panel.png)

## Common slash commands

Type `/` in the message box or prompt box to filter available [slash commands](/docs/slash-commands) and [skills](/docs/skills). All commands below work in both the **Antigravity App** and **Antigravity CLI**, pulled directly from the shared command registry. For surface-specific commands, switch tabs above.

| Command | What it does | Available on |
| :-- | :-- | :-- |
| [`/plan`](/docs/plan) | Explores the codebase, clarifies requirements, and drafts a reviewable implementation plan before any edits. | App, CLI, IDE extensions (all editors) |
| [`/grill-me`](/docs/commands/grill-me) | Interviews you one question at a time, with a recommended answer for each, before the agent starts work. | App, CLI, IDE extensions |
| [`/goal`](/docs/commands/goal) | Keeps working, without pausing for confirmation, until the goal is verified complete. | App, CLI, IDE extensions |
| [`/swarm`](/docs/swarm) | Splits a task between named agents and a verifier that coordinate on a shared message board. All plans. | App, CLI, Web |
| [`/run-workflow`](/docs/dynamic-workflows) | Writes and runs a script that orchestrates many agents in parallel and sequential phases. All plans. | App, CLI |
| [`/browser`](/docs/commands/browser) | Hands UI testing, screenshots, and web checks to a browser subagent, in the App’s built-in browser or in Chrome. | App, CLI, IDE extensions |
| [`/schedule`](/docs/commands/schedule) | Wakes the agent later in the same conversation, once or on a recurring schedule. | App, CLI, IDE extensions |
| [`/teamwork`](/docs/teamwork) | Starts a team of agents for multi-day projects, migrations, and research. Paid plans only. | App, CLI, IDE extensions |
| [`/boost`](/docs/boost) | Runs multi-agent deep reasoning on hard bugs, race conditions, and algorithms. Paid plans only. | App, CLI, IDE extensions |
| [`/btw`](/docs/commands/btw) | Answers a side question in a read-only fork of the conversation, without interrupting the agent or adding to its history. | App, CLI, IDE extensions |
| [`/antigravity-guide`](/docs/commands/antigravity-guide) | Answers questions about using and configuring Antigravity from the official documentation. | App, CLI |
| [`/compact`](/docs/commands/compact) | Summarizes the conversation so far into a checkpoint to free up space in the model’s context window. | App, CLI |
| [`/learn`](/docs/commands/learn) | Turns corrections from the session into rules or skills, through a proposal you approve. | App, CLI, IDE extensions |
| [`/agy-customizations`](/docs/commands/agy-customizations) | Loads the customization reference so the agent can create, fix, or explain rules, skills, plugins, hooks, and MCP servers. | App, CLI, IDE extensions |
| [`/plugin`](/docs/plugins) | Manages your plugins and browses the Marketplace. | App, CLI, IDE extensions |
| [`/theme`](/docs/themes) | Creates or customizes theme plugins in Antigravity App, or switches and manages color schemes in Antigravity CLI. | App, CLI |

For task-grouped descriptions with example prompts across every surface, refer to the [slash commands overview](/docs/slash-commands) and [CLI commands](/docs/cli/reference). For **IDE extensions**, the **Available on** column above shows which slash commands your editor supports; keyboard shortcuts follow each host editor’s keymap (see [IDE extensions](/docs/ide/extensions)).

## Customize and extend

Use these building blocks to tailor Antigravity to your codebase and workflow. Paths below live inside `.agents/` (workspace) or `~/.gemini/config/` (personal defaults). Run [`/agy-customizations`](/docs/commands/agy-customizations) or see [Customization discovery](/docs/customization-discovery) for full loading priority.

| Feature | Path (`.agents/` or `~/.gemini/config/`) | How to use or configure | What it does |
| --- | --- | --- | --- |
| [Skills](/docs/skills) | `skills/<name>/SKILL.md` | Type `/` or let the agent load automatically | Reusable task instructions, scripts, and references loaded on demand. |
| [Rules](/docs/rules) | `rules/*.md`, `AGENTS.md`, `GEMINI.md` | Always on, file-scoped, or `@`\-mentioned | Persistent coding conventions, style guidelines, and repo constraints. |
| [Subagents](/docs/subagents) | `agents/<name>.md` or `agents/<name>/agent.md` | Mention with `@` or manage with [`/agents`](/docs/cli/commands/agents) (CLI) | Specialized agents with their own prompts and tools for delegated tasks. |
| [Plugins](/docs/plugins) | `plugins/<plugin-folder>/` | Manage with [`/plugin`](/docs/plugins) | Installable bundles of skills, rules, subagents, hooks, and MCP servers. |
| [Hooks](/docs/hooks) | `hooks.json` | Edit hooks JSON | Shell commands triggered on agent lifecycle events (such as before or after tool calls). |
| [MCP servers](/docs/mcp) | `mcp_config.json` | Connect with MCP configuration | External tools, APIs, and data sources exposed to the agent. |
| [Dynamic workflows](/docs/dynamic-workflows) | — | Run with [`/run-workflow`](/docs/dynamic-workflows) | Python scripts that orchestrate multiple agents in parallel or staged pipelines. |
| [`@` mentions](/docs/at-mentions) | — | Type `@` in the prompt or message box | Attach files, directories, rules, and other context directly to a prompt. |

## Next steps

*   [Quickstart](/docs/getting-started): Set up the Antigravity App or Antigravity CLI and run your first task.
*   [Slash commands overview](/docs/slash-commands): Explore all slash commands by task and surface availability.
*   [Skills](/docs/skills) and [Rules](/docs/rules): Create reusable workflows and persistent instructions for your team.
*   [CLI commands](/docs/cli/reference): Look up every CLI command, default keybinding, and command-line flag.
*   [Settings](/docs/settings?tab=cli): Configure preferences, including `keybindings.json`.