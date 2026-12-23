# Migrate from Codex

Import your Codex `config.toml` MCP servers, skills, custom prompts, and global `AGENTS.md` instructions directly inside the **Antigravity App**, with no CLI commands or manual conversion required.

Reversible and non-destructive

Antigravity writes your imported Codex settings into one plugin at `~/.gemini/config/plugins/<plugin-name>/` and leaves `~/.codex/` untouched. You can disable or delete the plugin at any time.

## Import in the Antigravity App

1.  **Start the import**
    
    Open the **Antigravity App** and start the built-in migration in any of three ways:
    
    *   **From the Home screen**: If you selected **Software Engineering** during [onboarding](/docs/getting-started), click **Bring over my setup from other Agentic Developer Tools** above the composer.
        
    *   **Built-in skill**: Type `/migrate-agent-settings` in any conversation to run the built-in migration [skill](/docs/skills).
        
    *   **Natural language**: Ask the agent directly:
        
        ```prompt
        Import my setup from Codex into Antigravity.
        ```
        
2.  **Confirm what to import**
    
    The agent inspects `~/.codex/` and lists what it found by count and name (without printing secret values in chat), along with anything that will be skipped. Before writing any files, confirm:
    
    *   Whether to import everything or leave specific items out.
    *   What to name the generated plugin (defaults to `migrated-settings`).
3.  **Finish and configure MCP variables**
    
    Antigravity writes `~/.gemini/config/plugins/<plugin-name>/`, validates `plugin.json` and `mcp_config.json`, and returns a direct link to the plugin in **Plugins**.
    
    *   If no variables are needed, the plugin loads automatically and is ready on your next turn.
    *   If any migrated MCP server uses `bearer_token_env_var`, `env_http_headers`, or `${VAR}` placeholders, Antigravity declares those entries in `variables` and starts the plugin **disabled**. Open the plugin page, enter the values, and toggle the plugin on.

* * *

## What migrates automatically

The **Antigravity App**’s built-in `migrate-agent-settings` [skill](/docs/skills) imports everything below into `~/.gemini/config/plugins/<name>/`:

| Codex source | Destination in plugin | Conversion details |
| --- | --- | --- |
| `~/.codex/config.toml` (`[mcp_servers.<name>]`) | `mcp_config.json` | Maps `command`, `args`, `env`, `cwd`, `url`, `http_headers`, `env_http_headers`, and `bearer_token_env_var` |
| `~/.codex/skills/*/SKILL.md` | `skills/<skill>/SKILL.md` | Copies each skill folder whole, including `scripts/` and `references/` |
| `~/.codex/prompts/*.md` | `skills/<prompt>/SKILL.md` | Converts legacy Codex custom prompts to `/<name>` skills and rewrites `$ARGUMENTS` / `$1` |
| `~/.codex/AGENTS.md` | `rules/codex.md` | Adds `trigger: always_on` frontmatter (up to 24 KB per rule file) |

Note

**Workspace `AGENTS.md` and `.agents/skills/` work automatically**: Antigravity natively discovers and loads `AGENTS.md` and `.agents/skills/` inside your open project repositories, so you do not need to migrate per-project `AGENTS.md` files or workspace skills already stored in `.agents/skills/`.

* * *

## How Codex `config.toml` MCP servers convert

Antigravity converts `[mcp_servers.<name>]` tables from `~/.codex/config.toml` into `mcp_config.json` inside your migrated plugin:

*   **Stdio servers**: `command`, `args`, `env`, and `cwd` map directly. Relative or `~`/`$HOME` `cwd` paths are resolved to absolute paths.
*   **Remote HTTP servers**: `url` maps to `url`, and `http_headers` maps to `headers`.
*   **Environment-backed headers and bearer tokens**: Because plugin MCP configs substitute `${VAR}` values from declared `variables` rather than expanding arbitrary OS environment variables, Codex `bearer_token_env_var = "API_TOKEN"` becomes `"Authorization": "Bearer ${API_TOKEN}"` with an `API_TOKEN` entry in `variables`, and each `env_http_headers` entry `Header = "X"` becomes `"Header": "${X}"` plus an `X` entry in `variables`.

**Before**

```toml
[mcp_servers.github]
url = "https://api.githubcopilot.com/mcp/"
bearer_token_env_var = "GITHUB_MCP_TOKEN"

[mcp_servers.local_db]
command = "npx"
args = ["-y", "@acme/postgres-mcp"]
cwd = "~/projects/api"
```

**After**

```json
{
  "mcpServers": {
    "github": {
      "url": "https://api.githubcopilot.com/mcp/",
      "headers": {
        "Authorization": "Bearer ${GITHUB_MCP_TOKEN}"
      },
      "variables": [
        {
          "name": "GITHUB_MCP_TOKEN",
          "title": "GitHub MCP Token",
          "description": "Bearer token for the GitHub MCP server"
        }
      ]
    },
    "local_db": {
      "command": "npx",
      "args": ["-y", "@acme/postgres-mcp"],
      "cwd": "/Users/alex/projects/api"
    }
  }
}
```

* * *

## What does not migrate automatically

*   **Legacy SSE MCP servers**: Servers pointing to a legacy `/sse` endpoint without Streamable HTTP are flagged during discovery. Update them to Streamable HTTP or bridge them via `npx -y mcp-remote <url>`.
*   **Project-level `.codex/config.toml` and `AGENTS.override.md`**: `/migrate-agent-settings` reads your global `~/.codex/config.toml`. For workspace-specific MCP servers, add them to `.agents/mcp_config.json`. Antigravity loads `AGENTS.md` across your directory hierarchy up to the repo root, but does not read Codex-specific `AGENTS.override.md` files.
*   **Instruction files larger than 24 KB**: Antigravity caps each rule file at 24 KB. If `~/.codex/AGENTS.md` exceeds 24 KB, the agent informs you rather than truncating it so you can split it into smaller rules or skills.
*   **Name collisions**: If a Codex MCP server has the same name as an existing Antigravity server, the migrated entry is prefixed (for example, `codex-github`).

* * *

## Antigravity workflows for Codex users

After importing your Codex config, map your regular Codex CLI habits to their Antigravity counterparts:

| Codex workflow | Antigravity equivalent | Notes |
| --- | --- | --- |
| `AGENTS.md` hierarchy | Native `AGENTS.md` and `.agents/rules/*.md` | Antigravity loads workspace and global `AGENTS.md` natively; add `.agents/rules/*.md` for glob-scoped or model-decision rules ([Rules](/docs/rules)) |
| Agent skills (`.agents/skills/` and `~/.codex/skills/`) | Native `.agents/skills/` and `~/.gemini/config/skills/` | Workspace `.agents/skills/` works identically across Codex and Antigravity; `/migrate-agent-settings` imports `~/.codex/skills/` globally ([Agent skills](/docs/skills)) |
| Approval policies (`on-request`, `fully-automatic`) | Permissions presets and rules | Configure `allow`, `ask`, and `deny` tool rules or presets in [Permissions](/docs/permissions); [`/goal`](/docs/commands/goal) changes stopping behavior only and does not bypass approval prompts |
| Sandbox modes (`workspace-write`, read-only) | Terminal sandbox | OS-level container isolation for shell commands and network restrictions ([Sandbox](/docs/sandbox)) |
| Reasoning effort (`low`, `medium`, `high`, `xhigh`) | `/effort` (CLI) or model selector | Switch reasoning effort mid-session in Antigravity CLI with `/effort` ([Slash commands](/docs/slash-commands)) |
| Non-interactive `codex exec` | `agy -p` / `--print` | Run single-prompt headless jobs with `--output-format text|json|stream-json` and `--json-schema` ([Headless mode](/docs/cli/headless)) |
| Cloud tasks and remote execution | Remote Agents and Remote Control | Run sessions in a Google-managed cloud environment ([Remote Agents](/docs/remote-agents)) or drive a local session remotely ([Remote Control](/docs/remote-control)) |

### How do Codex approval modes and sandboxing map to Antigravity?

Antigravity splits execution safety into two layers. [Permissions](/docs/permissions) controls which tools run automatically, prompt for approval, or stay blocked using presets and `allow`, `ask`, and `deny` rules (`Deny > Ask > Allow` precedence). [Sandbox](/docs/sandbox) runs terminal commands inside an OS-level container with restricted filesystem and network access. If you also want the agent to keep iterating until a multi-step task is verified complete, prefix your prompt with [`/goal`](/docs/commands/goal); `/goal` only changes stopping behavior and does not bypass tool approval prompts.

### Does Antigravity support `AGENTS.md` and `AGENTS.override.md`?

Antigravity natively discovers and loads `AGENTS.md` from your workspace, parent directories up to the repository root, and `~/.gemini/AGENTS.md` or `~/.gemini/config/AGENTS.md`. It does not read Codex-specific `AGENTS.override.md` files. If a subdirectory needs scoped overrides, place a dedicated `AGENTS.md` in that directory or create a glob-triggered rule under `.agents/rules/`.

### What is the equivalent of `codex exec` for CI and scripts?

Use Antigravity CLI [headless mode](/docs/cli/headless) with `agy -p "<prompt>"` (or `--print`). Pass `--output-format json` or `--output-format stream-json` for machine-readable output, and add `--json-schema` when downstream scripts need structured JSON.

### How do I run recurring or multi-agent workflows in Antigravity?

Use [`/schedule`](/docs/commands/schedule) to trigger timed or cron-based wakeups inside an active conversation, or [`/automation`](/docs/commands/automation) in the Antigravity App for recurring background runs. For parallel changes across a codebase, use [`/swarm`](/docs/swarm) or [`/run-workflow`](/docs/dynamic-workflows).

* * *

## Disable or revert a migration

Once created, your migrated plugin works in both the **Antigravity App** and the **Antigravity CLI**:

*   **Antigravity App**: Open **Plugins** > **Installed** to inspect, toggle, configure MCP variables, or uninstall `migrated-settings`.
*   **Antigravity CLI**: Run `agy plugin list` to view staged components, `agy plugin disable migrated-settings` to pause it, or `agy plugin uninstall migrated-settings` to remove it.

## Related documentation

*   **[Migrate from Claude Code](/docs/migration/claude-code)**: Import Claude Code MCP servers, skills, commands, subagents, `CLAUDE.md`, and plugins.
*   **[Migrate from Cursor](/docs/migration/cursor)**: Convert Cursor `.mdc` rules and `mcp.json` configurations.
*   **[Migrate from Gemini CLI](/docs/cli/gcli-migration)**: Import Gemini CLI extensions, skills, and MCP servers.
*   **[Plugins](/docs/plugins)**, **[Agent skills](/docs/skills)**, and **[MCP](/docs/mcp)**: Manage and extend your Antigravity setup.