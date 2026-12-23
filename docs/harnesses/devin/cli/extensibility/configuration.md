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

# Configuration

> How to configure Devin CLI behavior with config files

Devin CLI is configured through JSON files (with comment support) at the user and project level. These config files control the agent's model, permissions, MCP servers, and more.

***

## Config File Locations

> [tab] User config
>
> **Path:** `~/.config/devin/config.json`
>
> Your personal defaults that apply across all projects. This is where you set your preferred model, theme, and global permissions.
>
> You can also place an `AGENTS.md` file in this directory (`~/.config/devin/AGENTS.md`) to define [global rules](https://docs.devin.ai/cli/extensibility/rules.md#global-rules) that apply to every project.
>
> > [!NOTE]
> >
> > On Windows, this path is `%APPDATA%\devin\config.json` (typically `C:\Users\<you>\AppData\Roaming\devin\config.json`).
>
> ```json theme={null}
> {
>   "agent": { "model": "claude-sonnet-4.5" },
>   "permissions": {
>     "allow": ["Read(**)", "Exec(git)"]
>   }
> }
> ```

> [tab] Project config
>
> **Path:** `.devin/config.json` (at your project root)
>
> Shared team configuration committed to version control. Use this for permission policies and import settings. Project-specific MCP servers go in `.devin/mcp_config.json` alongside it.
>
> ```json theme={null}
> // .devin/config.json
> {
>   "permissions": {
>     "allow": ["Exec(npm run)", "Read(src/**)"],
>     "deny": ["Exec(sudo)"]
>   }
> }
> ```
>
> ```json theme={null}
> // .devin/mcp_config.json
> {
>   "mcpServers": {
>     "github": {
>       "command": "npx",
>       "args": ["-y", "@modelcontextprotocol/server-github"]
>     }
>   }
> }
> ```

> [tab] Local overrides
>
> **Path:** `.devin/config.local.json`
>
> Personal overrides for this project that aren't committed to git (automatically gitignored). Use this for secrets, API keys, and personal preference overrides. Personal MCP servers go in `.devin/mcp_config.local.json`.
>
> ```json theme={null}
> // .devin/mcp_config.local.json
> {
>   "mcpServers": {
>     "github": {
>       "env": { "GITHUB_TOKEN": "ghp_your_token" }
>     }
>   }
> }
> ```

***

## What You Can Configure

> [card] [Model](https://docs.devin.ai/cli/models.md)
>
> Choose which AI model powers the agent — from Claude Opus to GPT 5.2 to Gemini 3.

> [card] [Permissions](https://docs.devin.ai/cli/reference/permissions.md)
>
> Pre-approve safe actions, block dangerous ones, and control what the agent can do without asking.

> [card] [MCP Servers](https://docs.devin.ai/cli/extensibility/mcp/configuration.md)
>
> Connect external tool servers for GitHub, Linear, databases, and any custom APIs.

> [card] [External Tool Imports](https://docs.devin.ai/cli/extensibility/rules.md)
>
> Import rules, skills, and configuration from Cursor, Windsurf, and Claude Code.

***

## Quick Start

The fastest way to get started is to create a `.devin/config.json` in your project root:

```json theme={null}
{
  "permissions": {
    "allow": [
      "Read(**)",
      "Exec(git)",
      "Exec(npm run)"
    ]
  }
}
```

This pre-approves file reads and common commands so the agent doesn't prompt you for every action.

> [!TIP]
>
> You can also configure Devin CLI interactively: when the agent asks for permission, choose to save the decision to your project or user config for next time.

***

## Project vs User Settings

Not all settings are available at every level. Project configs (`.devin/config.json` and `.devin/config.local.json`) support:

* **`permissions`** — allow, deny, and ask rules
* **`mcpServers`** — MCP server definitions (in the dedicated `.devin/mcp_config.json` / `.devin/mcp_config.local.json` files since v3000.3, the Local 3.6 release; in `config.json` in older versions)
* **`read_config_from`** — import settings from Cursor, Windsurf, and Claude
* **`hooks`** — lifecycle hooks ([see Hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md))

All other settings — including `agent` (model), `theme_mode`, `unicode_mode`, `show_path`, `sandbox`, and other display/behavior options — are **user-config only** and can only be set in the user config (`~/.config/devin/config.json`; `%APPDATA%\devin\config.json` on Windows).

***

## Configuration Precedence

For settings that support multiple levels, higher-priority sources win:

| Priority | Source | Shared? |
| - | - | - |
| 1 (highest) | Organization / Team settings | Yes (enterprise) |
| 2 | Session grants (interactive approvals) | No (in-memory) |
| 3 | Project local (`.devin/config.local.json`) | No (gitignored) |
| 4 | Project (`.devin/config.json`) | Yes (committed) |
| 5 (lowest) | User (`~/.config/devin/config.json`; `%APPDATA%\devin\config.json` on Windows) | No (personal) |

Permissions are merged across levels, while MCP servers are merged by name (higher-priority source wins for same-named servers).

> [!NOTE]
>
> Organization-level (enterprise) settings can **never** be overridden by project or user config. See [Configuration Precedence](https://docs.devin.ai/cli/reference/configuration/global-vs-local.md) for full details on how merging works.

***

## Limitations

> [!WARNING]
>
> When run standalone, Devin CLI only respects `.gitignore` by default — it does not enforce `.devinignore`, `.codeiumignore`, or `.windsurfignore` files. When Devin CLI runs inside Devin Desktop, all four ignore files are enforced.

***

## Learn More

> [card] [Full Config Reference](https://docs.devin.ai/cli/reference/configuration/config-file.md)
>
> Complete list of every configuration option and its format.

> [card] [Configuration Precedence](https://docs.devin.ai/cli/reference/configuration/global-vs-local.md)
>
> How global, project, and local settings interact and merge.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.