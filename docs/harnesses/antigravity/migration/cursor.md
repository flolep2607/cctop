# Migrate from Cursor

Import your Cursor MCP servers and `.cursor/rules/*.mdc` project rules directly inside the **Antigravity App**, with no CLI commands required, or install the Antigravity extension inside Cursor to keep your current editor.

Reversible and non-destructive

Antigravity writes imported Cursor settings into a single plugin at `~/.gemini/config/plugins/<plugin-name>/` and never modifies or deletes your `.cursor/` files. You can turn off or delete the plugin at any time.

## Import in the Antigravity App

1.  **Start the import**
    
    Open the **Antigravity App** (with your project workspace open if you also want to import `.cursor/mcp.json` or `.cursor/rules/*.mdc`) and start the built-in migration in any of three ways:
    
    *   **From the Home screen**: If you chose **Software Engineering** during [onboarding](/docs/getting-started), click **Bring over my setup from other Agentic Developer Tools** above the composer.
        
    *   **Built-in skill**: Type `/migrate-agent-settings` in any conversation to run the built-in migration [skill](/docs/skills).
        
    *   **Natural language**: Ask the agent directly:
        
        ```prompt
        Import my setup from Cursor into Antigravity.
        ```
        
2.  **Confirm what to import**
    
    The agent lists the MCP servers and `.mdc` rules it discovered without printing secret values in chat. If workspace-level `.cursor/mcp.json` or `.cursor/rules/` files are found, the agent notes that placing them in your global plugin applies them across every workspace so you can choose to exclude them or keep them workspace-scoped in `.agents/rules/`.
    
    Confirm what you want to import and choose a plugin name (defaults to `migrated-settings`).
    
3.  **Finish and configure MCP variables**
    
    Antigravity creates `~/.gemini/config/plugins/<plugin-name>/`, validates `plugin.json` and `mcp_config.json`, and gives you a direct link to the plugin in **Plugins**.
    
    *   Cursor `${env:VAR}` placeholders in `headers`, `url`, `args`, or `env` are converted to `${VAR}` with a matching `variables` entry (redundant pass-through entries like `"TOKEN": "${env:TOKEN}"` are dropped so stdio servers inherit from your environment).
    *   If no server declares `variables`, the plugin loads automatically and is ready on your next turn. Otherwise, it starts **disabled** until you fill in those values on the plugin page and toggle it on.

* * *

## What migrates automatically

The **Antigravity App**’s built-in `migrate-agent-settings` [skill](/docs/skills) imports everything below into `~/.gemini/config/plugins/<name>/`:

| Cursor source | Destination in plugin | Conversion details |
| --- | --- | --- |
| `~/.cursor/mcp.json` | `mcp_config.json` | Converts stdio and remote `url` servers; rewrites `${env:VAR}` placeholders into plugin `variables` |
| `<workspace>/.cursor/mcp.json` | `mcp_config.json` | Discovered when a workspace is open (agent warns that importing makes it global) |
| `<workspace>/.cursor/rules/*.mdc` | `rules/<rule>.md` | Maps `alwaysApply`, `globs`, and `description` frontmatter to Antigravity rule triggers |

Note

**`AGENTS.md` and `.agents/skills/` work in both Cursor and Antigravity**: Antigravity natively discovers `AGENTS.md` and `.agents/skills/` in your repository with no conversion required.

* * *

## How Cursor `.mdc` rules map to Antigravity rules

Antigravity converts each `.cursor/rules/<name>.mdc` file into `rules/<name>.md` and maps its trigger frontmatter as follows:

| Cursor `.mdc` frontmatter | Antigravity rule trigger | Notes |
| --- | --- | --- |
| `alwaysApply: true` | `trigger: always_on` | Loaded in every conversation |
| Non-empty `globs` | `trigger: glob` | YAML lists are flattened into a comma-separated string, brace globs (`**/*.{ts,tsx}`) are expanded, and relative paths are prefixed with `**/` |
| Non-empty `description` (no `globs`) | `trigger: model_decision` | Loaded automatically when relevant to the task |
| Neither `alwaysApply`, `globs`, nor `description` | `trigger: manual` | Invoked only when explicitly referenced |

**Before**

```markdown
---
description: TypeScript API route conventions
globs:
  - src/api/**/*.{ts,tsx}
alwaysApply: false
---

Always validate request payloads with Zod before calling service handlers.
```

**After**

```markdown
---
trigger: glob
globs: "**/src/api/**/*.ts, **/src/api/**/*.tsx"
description: TypeScript API route conventions
---

Always validate request payloads with Zod before calling service handlers.
```

* * *

## What does not migrate automatically

*   **Cursor user rules and settings in its app database**: Global user rules configured only inside Cursor’s UI settings database are not stored in `.cursor/` files and must be copied manually into [Rules](/docs/rules).
*   **Cursor skills (`.cursor/skills/` and `~/.cursor/skills/`)**: `/migrate-agent-settings` does not import `.cursor/skills/`. Copy workspace skill folders to `.agents/skills/<name>/SKILL.md` and global skills to `~/.gemini/config/skills/<name>/SKILL.md` (skills already under `.agents/skills/` work across both Cursor and Antigravity with no changes).
*   **Cursor subagents (`.cursor/agents/*.md`) and hooks (`.cursor/hooks.json`)**: Move custom subagents to `.agents/agents/*.md` or `~/.gemini/config/agents/*.md` with Antigravity’s `subagent` and `tools` frontmatter ([Custom subagents](/docs/subagents)), and recreate lifecycle hooks in `.agents/hooks.json` or `~/.gemini/config/hooks.json` ([Hooks](/docs/hooks)).
*   **Legacy SSE MCP servers**: Servers with `"type": "sse"` or a `/sse` URL without Streamable HTTP are flagged during discovery. Switch to Streamable HTTP or use the stdio bridge `npx -y mcp-remote <url>`.
*   **Rule files larger than 24 KB**: Each Antigravity rule file has a 24 KB cap; larger `.mdc` files are flagged so you can split them.

* * *

## Antigravity workflows for Cursor users

Map your day-to-day Cursor workflows to Antigravity’s built-in commands and agent surfaces:

| Cursor workflow | Antigravity equivalent | Notes |
| --- | --- | --- |
| `.cursor/rules/*.mdc` and `*.md` | `.agents/rules/*.md` | Supports the same activation modes (`always_on`, `glob`, `model_decision`, `manual`) in standard Markdown ([Rules](/docs/rules)) |
| `.cursor/skills/` and `.agents/skills/` | `.agents/skills/` and `~/.gemini/config/skills/` | Workspace `.agents/skills/` works identically in both Cursor and Antigravity ([Agent skills](/docs/skills)) |
| `AGENTS.md` | Native `AGENTS.md` | Loaded automatically in both Cursor and Antigravity without migration ([Rules](/docs/rules)) |
| Plan Mode (Shift + Tab) | `/plan` and `/grill-me` | Drafts a reviewable implementation plan before editing files ([`/plan`](/docs/plan), [`/grill-me`](/docs/commands/grill-me)) |
| Composer / Agent mode | Antigravity App, `/goal`, and `/swarm` | Run an autonomous single-agent loop with [`/goal`](/docs/commands/goal) or coordinate parallel workers with [`/swarm`](/docs/swarm) |
| Background Agents | Remote Agents and `/automation` | Delegate cloud-hosted sessions with [Remote Agents](/docs/remote-agents) or schedule recurring local tasks with [`/automation`](/docs/commands/automation) |
| Checkpoints and revert | `/rewind` (CLI) and Undo (App) | Roll back conversation and file edits in CLI with `/rewind` ([CLI conversations](/docs/cli/conversations)), or branch with [`/fork`](/docs/fork) |

### Should I keep using `.cursor/rules/*.mdc` or switch to `AGENTS.md`?

If your team uses both Cursor and Antigravity, put shared project instructions in `AGENTS.md` at the repository root and shared skills in `.agents/skills/` so both tools read the same files natively. Use `.agents/rules/*.md` when you need glob-scoped, model-decision, or manual rules inside Antigravity.

### What is the Antigravity equivalent of Cursor plan mode?

Start your prompt with [`/plan`](/docs/plan) to have the agent inspect your codebase, ask clarifying questions, and write a reviewable implementation plan before editing files. For open-ended design work where you want to settle trade-offs one question at a time, run [`/grill-me`](/docs/commands/grill-me).

### How do Cursor background agents compare to Antigravity Remote Agents?

[Remote Agents](/docs/remote-agents) runs isolated agent sessions in a Google-managed cloud environment that you can launch from the Antigravity App, CLI, or Web. If you want recurring scheduled tasks (such as daily doc or dependency checks) running against your local workspace, use [`/automation`](/docs/commands/automation) in the Antigravity App or [`/schedule`](/docs/commands/schedule) inside a conversation.

### Can I keep using Cursor while adopting Antigravity?

Yes. Install the [Antigravity VS Code extension](/docs/ide/extensions/vscode) inside Cursor so you can run Antigravity agents without leaving your editor. The extension shares your `~/.gemini/config/` plugins, rules, skills, and MCP servers with the Antigravity App and Antigravity CLI.

* * *

## Disable or revert a migration

Because all migrated items live inside `~/.gemini/config/plugins/<plugin-name>/`, reverting is a single action:

*   **Antigravity App**: Open **Plugins** > **Installed**, select your migrated plugin (for example, `migrated-settings`), and toggle it off or uninstall it.
*   **Antigravity CLI**: Run `agy plugin disable <plugin-name>` to pause it, or `agy plugin uninstall <plugin-name>` to remove it completely.

* * *

## Keep using Cursor with the Antigravity extension

If you want to use Antigravity without leaving Cursor, you can install the [Antigravity VS Code extension](/docs/ide/extensions/vscode) directly inside Cursor (which supports VS Code extensions). The extension shares your `~/.gemini/config/` plugins, rules, skills, and MCP servers with the Antigravity App and Antigravity CLI.

## Related documentation

*   **[Migrate from Claude Code](/docs/migration/claude-code)**: Import Claude Code MCP servers, skills, commands, subagents, `CLAUDE.md`, and plugins.
*   **[Migrate from Codex](/docs/migration/codex)**: Bring over Codex `config.toml` MCP servers, skills, prompts, and `AGENTS.md`.
*   **[Migrate from Gemini CLI](/docs/cli/gcli-migration)**: Import Gemini CLI extensions, skills, and MCP servers.
*   **[Rules](/docs/rules)** and **[MCP](/docs/mcp)**: Configure workspace and global rules and MCP servers in Antigravity.
*   **[VS Code and Cursor extension](/docs/ide/extensions/vscode)**: Run Antigravity directly inside VS Code-compatible editors.