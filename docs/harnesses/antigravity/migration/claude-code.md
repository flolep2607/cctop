# Migrate from Claude Code

Available on: Antigravity App, Antigravity CLI

Import your Claude Code MCP servers, skills, slash commands, custom subagents, and `CLAUDE.md` instructions directly inside the **Antigravity App**, with no CLI commands required. If you also have Claude Code plugins installed under `~/.claude/plugins/`, you can optionally import those with a single CLI command.

Reversible and non-destructive

Antigravity writes your imported settings into a single plugin at `~/.gemini/config/plugins/<plugin-name>/` and never edits or deletes your existing `~/.claude/` files. You can disable or delete the plugin at any time without affecting the rest of your setup.

## Import in the Antigravity App

The fastest way to migrate is directly inside the **Antigravity App**, with no terminal commands or manual file copying needed.

1.  **Start the import**
    
    Open the **Antigravity App** and trigger the built-in migration in any of three ways:
    
    *   **From the Home screen**: If you chose **Software Engineering** during [onboarding](/docs/getting-started), click **Bring over my setup from other Agentic Developer Tools** above the composer.
        
    *   **Built-in skill**: Type `/migrate-agent-settings` in any conversation to run the built-in migration [skill](/docs/skills).
        
    *   **Natural language**: Ask the agent directly:
        
        ```prompt
        Import my setup from Claude Code into Antigravity.
        ```
        
2.  **Confirm what to import**
    
    The agent scans your Claude Code paths (and your open workspace’s `.mcp.json`, if a workspace is open) and presents a summary grouped by category, along with anything it will skip and why. It never prints secret values such as API keys, tokens, or `Authorization` headers in chat.
    
    Before writing any files, confirm:
    
    *   Whether to import everything or leave specific items out (for example, workspace-only MCP servers that would otherwise apply globally inside the new plugin).
    *   The name for the new plugin (defaults to `migrated-settings`).
3.  **Finish and configure MCP variables**
    
    Antigravity creates `~/.gemini/config/plugins/<plugin-name>/` with `plugin.json`, `mcp_config.json`, `skills/`, `agents/`, and `rules/`, validates the JSON files, and gives you a direct link to the plugin in **Plugins**.
    
    *   If no MCP server declares `variables`, the plugin loads automatically and its skills, rules, agents, and MCP servers are ready on your next turn.
    *   If any server declares `${VAR}` placeholders in its `variables` list, the plugin starts **disabled**. Open the plugin page, fill in the requested values, and toggle the plugin on.

* * *

## What migrates automatically

The **Antigravity App**’s built-in `migrate-agent-settings` [skill](/docs/skills) imports everything below into `~/.gemini/config/plugins/<name>/` (except installed `~/.claude/plugins/`, which use the CLI):

| Claude Code source | Destination in plugin | How it imports |
| --- | --- | --- |
| `~/.claude.json` (`mcpServers`) | `mcp_config.json` | **Antigravity App** (built-in skill) |
| `<workspace>/.mcp.json` | `mcp_config.json` | **Antigravity App** (built-in skill) |
| `~/.claude/skills/*/SKILL.md` | `skills/<skill>/SKILL.md` | **Antigravity App** (built-in skill) |
| `~/.claude/commands/*.md` | `skills/<cmd>/SKILL.md` | **Antigravity App** (built-in skill) |
| `~/.claude/agents/*.md` | `agents/<agent>.md` | **Antigravity App** (built-in skill) |
| `~/.claude/CLAUDE.md` | `rules/claude.md` | **Antigravity App** (built-in skill) |
| `~/.claude/plugins/` _(optional)_ | `~/.gemini/config/plugins/<plugin-name>/` | **Antigravity CLI** (`agy plugin import claude`) |

### How Claude Code files are converted

*   **Skills (`~/.claude/skills/*/SKILL.md`)**: Copied whole, including `scripts/` and `references/`. Because Antigravity requires `name` and `description` YAML frontmatter on every `SKILL.md`, the migration fills in missing frontmatter automatically.
    
*   **Slash commands (`~/.claude/commands/*.md`)**: Converted to skills named after each file so you can still invoke them with `/<name>`. Placeholders such as `$ARGUMENTS` and `$1` are rewritten into natural-language instructions.
    
*   **Subagents (`~/.claude/agents/*.md`)**: Preserves the system prompt body, sets `subagent: true` and `mainAgent: false`, drops `model` and `color`, and maps Claude Code tool grants to Antigravity’s native tools:
    
    | Claude Code tool | Antigravity tool |
    | --- | --- |
    | `Read`, `Glob`, `Grep` | `read_file` |
    | `Edit`, `MultiEdit` | `edit_file` |
    | `Write` | `write_file` |
    | `Bash` | `run_command`, `manage_task` |
    | `WebSearch`, `WebFetch` | `search_web` |
    
*   **Global instructions (`~/.claude/CLAUDE.md`)**: Converted into `rules/claude.md` with `trigger: always_on`. Tool-specific lines that only apply to Claude Code are stripped and reported in the final summary.
    
*   **Name collisions**: If an imported MCP server or subagent clashes with an existing Antigravity server or built-in agent (`self`, `browser`, `research`), Antigravity prefixes it with `claude-` (for example, `claude-github` or `claude-reviewer`).
    

* * *

## Import plugins via CLI (optional)

You only need this step if you also have Claude Code plugins installed under `~/.claude/plugins/` (including user-scope marketplace installs tracked in `~/.claude/plugins/installed_plugins.json`). Everything else above is already handled inside the **Antigravity App**.

```bash
# Import all enabled user-scope Claude Code plugins
agy plugin import claude

# Verify imported plugins and component counts
agy plugin list
```

The walkthrough below imports a `release-tools` plugin from `~/.claude/plugins/`, verifies its converted skills and MCP server with `agy plugin list`, and launches `agy` to invoke the imported `/release-tools:deploy-check` skill from the slash-command menu:

End-to-end CLI walkthrough: inspecting ~/.claude/plugins/release-tools, importing it with agy plugin import claude, checking agy plugin list, and invoking /release-tools:deploy-check inside agy.

### CLI import options

```bash
# Import a single local Claude Code plugin directory
agy plugin import /path/to/my-claude-plugin

# Re-import plugins that were already imported earlier
agy plugin import claude --force

# Import from both Claude Code and Gemini CLI in one command
agy plugin import
```

When importing a Claude Code plugin, `agy plugin import claude` automatically:

*   Converts `.claude-plugin/plugin.json` into a native `plugin.json` manifest.
*   Copies `skills/` and any extra skill folders listed in the manifest’s `skills` field.
*   Converts `commands/*.md` into Antigravity skills.
*   Migrates `.mcp.json` server definitions and resolves `${CLAUDE_PLUGIN_ROOT}` paths.
*   Translates supported hook events and tool matchers into `hooks.json`.

Note

`agy plugin import claude` imports enabled **user-scope** installs and top-level directories under `~/.claude/plugins/`. Project-scope and local-scope installs are skipped because imported Antigravity plugins apply across all workspaces; pass a plugin’s directory path directly if you want to import it globally.

* * *

## What does not migrate automatically

Some Claude Code settings differ enough from Antigravity’s model that they are intentionally skipped and reported in your migration summary:

*   **Project-level `.claude/` directories (`rules/`, `skills/`, `commands/`, `agents/`) and workspace `CLAUDE.md`**: `/migrate-agent-settings` imports user-global `~/.claude/` settings plus `<workspace>/.mcp.json`. Rename workspace `CLAUDE.md` files to `AGENTS.md` (Antigravity loads `AGENTS.md` and `GEMINI.md` natively), move workspace skills to `.agents/skills/` and subagents to `.agents/agents/`, and convert `.claude/rules/*.md` (`paths:` frontmatter) into `.agents/rules/*.md` (`trigger: glob` with `globs:`).
*   **Auto memory (`~/.claude/projects/*/memory/MEMORY.md`)**: Dynamic per-project notes in Claude Code auto memory are not imported. Move durable team conventions into `AGENTS.md` or `.agents/rules/`.
*   **Hooks and permissions in `~/.claude/settings.json`**: Claude Code’s tool names and allow-list syntax differ from Antigravity’s. Configure these directly using [Lifecycle hooks](/docs/hooks) and [Permissions](/docs/permissions).
*   **Legacy SSE MCP servers**: Servers using `"type": "sse"` or a legacy `/sse` endpoint without Streamable HTTP are flagged rather than copied verbatim. Switch to the server’s Streamable HTTP URL, or wrap it with the stdio bridge `npx -y mcp-remote <url>`.
*   **Instruction files larger than 24 KB**: Each Antigravity rule file has a 24 KB limit. If your `CLAUDE.md` exceeds 24 KB, the agent reports it instead of truncating it silently so you can split it into focused rules or skills.

* * *

## Antigravity workflows for Claude Code users

Once your settings are imported, map your daily Claude Code habits to Antigravity’s built-in commands and orchestration features:

| Claude Code workflow | Antigravity equivalent | Notes |
| --- | --- | --- |
| `/loop [interval] [prompt]` | `/schedule` or `/automation` | Use [`/schedule`](/docs/commands/schedule) to wake the current conversation on a timer or cron, or [`/automation`](/docs/commands/automation) for standalone recurring background runs |
| `/batch` and `--worktree` | `/swarm` or `/run-workflow` | Split parallel work across named workers with [`/swarm`](/docs/swarm) or a Python orchestration script with [`/run-workflow`](/docs/dynamic-workflows) |
| `/plan` | `/plan` and `/grill-me` | Draft a reviewable plan before edits with [`/plan`](/docs/plan), or clarify requirements one question at a time with [`/grill-me`](/docs/commands/grill-me) |
| `/compact` and `/context` | `/compact` and `/context` | Summarize conversation history into a checkpoint with [`/compact`](/docs/commands/compact) (App and CLI), or inspect context usage with `/context` (CLI) |
| `/btw` | `/btw` | Ask a side question without adding it to the main conversation history ([`/btw`](/docs/commands/btw)) |
| `/rewind` | `/rewind` (CLI) or `/fork` | Roll back conversation history and file edits with `/rewind` in [CLI conversations](/docs/cli/conversations), or branch a thread with [`/fork`](/docs/fork) |
| Continuous autonomous loop | `/goal` | Keeps the agent iterating until the goal is verified complete; does not bypass tool approval prompts, which are controlled by [Permissions](/docs/permissions) ([`/goal`](/docs/commands/goal)) |
| Subagents (`~/.claude/agents/`) | Custom subagents (`agents/*.md`) | Spawn isolated child agents with their own context and optional branch workspace ([Subagents](/docs/subagents)) |

### I use `/loop` in Claude Code. What is the equivalent in Antigravity?

Pick the command that matches how long the loop needs to run:

*   **In-session polling or recurring checks**: Use [`/schedule`](/docs/commands/schedule) to set a one-shot timer or recurring cron expression that wakes your active conversation (for example, checking a deploy status or running a test suite every 10 minutes).
*   **Standalone daily or hourly tasks**: Use [`/automation`](/docs/commands/automation) in the Antigravity App to register a background scheduled automation managed in the **Automations** tab.
*   **Run until done without pausing**: If you use `/loop` to keep an agent iterating until tests pass, use [`/goal`](/docs/commands/goal) instead.

### How do I run parallel tasks like `/batch` or `--worktree`?

Use [`/swarm`](/docs/swarm) to assign slices of a refactor or migration to named parallel workers plus a verifier on a shared message board. For deterministic fan-out or multi-stage pipelines, use [`/run-workflow`](/docs/dynamic-workflows) so the agent writes and runs a Python orchestration script. Custom [subagents](/docs/subagents) also support isolated branch workspaces so concurrent edits do not collide on disk.

### Does Antigravity read workspace `CLAUDE.md` files automatically?

No. Antigravity natively discovers `AGENTS.md` and `GEMINI.md` files in your workspace root, parent directories, and `.agents/` folder, but it ignores workspace `CLAUDE.md` files. While `/migrate-agent-settings` converts your global `~/.claude/CLAUDE.md` into `rules/claude.md`, rename project-level `CLAUDE.md` files to `AGENTS.md` or move them into `.agents/rules/`.

### How do Claude Code hooks and permissions map to Antigravity?

Antigravity separates hooks and permissions from `~/.claude/settings.json`. Put lifecycle hooks (`SessionStart`, `PreInvocation`, `PostInvocation`, `Stop`) and tool hooks (`PreToolUse`, `PostToolUse`) in `hooks.json` ([Lifecycle hooks](/docs/hooks)). Define tool allowlists and denylists with unified `allow`, `ask`, and `deny` rules (`Deny > Ask > Allow` precedence) in [Permissions](/docs/permissions), paired with OS-level command isolation in [Sandbox](/docs/sandbox).

### What is the equivalent of `/btw` for quick side questions?

Antigravity supports [`/btw`](/docs/commands/btw) directly for side questions that do not pollute your main thread. When a side question turns into a separate line of work, use [`/fork`](/docs/fork) (or **Fork Conversation** in the Antigravity App) to branch the conversation history.

* * *

## Disable or revert a migration

Because all migrated items live inside `~/.gemini/config/plugins/<plugin-name>/`, reverting is a single action:

*   **Antigravity App**: Open **Plugins** > **Installed**, select your migrated plugin (for example, `migrated-settings`), and toggle it off or uninstall it.
*   **Antigravity CLI**: Run `agy plugin disable <plugin-name>` to pause it, or `agy plugin uninstall <plugin-name>` to remove it completely.

## Related documentation

*   **[Migrate from Codex](/docs/migration/codex)**: Bring over Codex `config.toml` MCP servers, skills, prompts, and `AGENTS.md`.
*   **[Migrate from Cursor](/docs/migration/cursor)**: Convert Cursor `.mdc` rules and `mcp.json` configurations.
*   **[Migrate from Gemini CLI](/docs/cli/gcli-migration)**: Import Gemini CLI extensions, skills, and MCP servers.
*   **[Plugins](/docs/plugins)**: Install, inspect, enable, disable, and validate Antigravity plugins.
*   **[Agent skills](/docs/skills)**, **[MCP](/docs/mcp)**, and **[Rules](/docs/rules)**: Learn how Antigravity discovers and loads customizations.