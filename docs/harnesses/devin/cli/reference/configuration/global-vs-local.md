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

# Configuration Precedence

> How Devin CLI resolves permissions, MCP servers, and other settings across organization, user, project, and project-local config.

Devin CLI loads settings from organization policies, your personal user config, and repository-level project files. Only five settings can be configured at multiple levels, and **the precedence order depends on the setting**.

> [!NOTE]
>
> **Windows paths:** Paths shown as `~/.config/devin/` resolve to `%APPDATA%\devin\` on Windows (typically `C:\Users\<YourUser>\AppData\Roaming\devin\`).

***

## Precedence at a Glance

Organization / Team policies always come first and cannot be overridden. Below them, **your user config overrides the repository** for permissions and import flags, while **the repository overrides your user config** for MCP servers and `devin.org_id`.

| Setting | Config files | Precedence (highest → lowest) | How it resolves |
| - | - | - | - |
| `permissions` | `config.json` / `config.local.json` | **Org / Team** → **Session & User** → **Project Local** → **Project** | Higher layer wins; within a layer, `deny` > `ask` > `allow` |
| `mcpServers` | `mcp_config.json` / `mcp_config.local.json` | **Org / Team** → **Project Local** → **Project** → **User** | Merged by server name; higher priority overrides |
| `read_config_from` | `config.json` / `config.local.json` | **User** → **Project** → **Project Local** | Merged per key; first boolean wins (`cloud` is User-only) |
| `devin.org_id` | `config.json` / `config.local.json` | **Project** → **Project Local** → **User** | First file that sets `devin.org_id` wins |
| `hooks` | `config.json` / `config.local.json` | *(none)* | Collected from every level; all hooks run |

***

## How Each Setting Resolves

### Permissions

**Order:** Organization / Team → Session (interactive approvals) & User (`~/.config/devin/config.json`) → Project Local (`.devin/config.local.json`) → Project (`.devin/config.json`).

* **Across layers, higher priority wins:** An explicit rule at a higher layer overrides any rule at a lower layer — including an `allow` overriding a `deny` or `ask`. For example, an `allow` rule in your user config takes effect even if `.devin/config.json` has a `deny` or `ask` rule for the same action. Conversely, an organization `deny` or `ask` cannot be overridden by any user or project config.
* **Within the same layer, the strictest rule wins (`deny` > `ask` > `allow`):** Because interactive session approvals and your user config share a layer, a `deny` in your user config still blocks an action even in Bypass or Autonomous mode.
* **Non-conflicting rules combine:** Rules at lower layers that no higher layer contradicts (such as `Read(**)` in a project config) remain active.

### MCP Servers

**Order:** Organization / Team → Project Local (`.devin/mcp_config.local.json`) → Project (`.devin/mcp_config.json`) → User (`~/.config/devin/mcp_config.json`).

MCP servers are merged by server name, so repository-specific servers override your global defaults of the same name. For example, if both your user config and `.devin/mcp_config.json` define a `github` server, the project definition wins — and `.devin/mcp_config.local.json` overrides both (useful for injecting personal API tokens).

> [!NOTE]
>
> In CLI versions before v3000.3 (the Local 3.6 release), MCP servers were stored under the `mcpServers` key in `config.json` files instead of dedicated `mcp_config.json` files. Newer versions migrate them automatically on startup.

### Configuration Import (`read_config_from`)

**Order:** User (`~/.config/devin/config.json`) → Project (`.devin/config.json`) → Project Local (`.devin/config.local.json`).

Each provider key is resolved independently, so a project file still controls any key your user config leaves unset. Two details to keep in mind:

* `cloud` is read from your user config only — setting it in a project file has no effect (see [Configuration Import](https://docs.devin.ai/cli/reference/configuration/read-config-from.md#options)).
* Within the same `.devin/` directory, `.devin/config.json` is read before `.devin/config.local.json`, so the committed file wins if both set the same key.

### Organization Binding (`devin.org_id`)

**Order:** Project (`.devin/config.json`) → Project Local (`.devin/config.local.json`) → User (`~/.config/devin/config.json`).

The first file that sets `devin.org_id` wins. As with `read_config_from`, `.devin/config.json` is read before `.devin/config.local.json` in the same directory.

### Hooks

Hooks have **no precedence**. Devin CLI collects hooks from every level (user, project, and project local) and runs all of them — a hook in your user config runs alongside hooks defined in the project config.

***

## When to Use Each Level

> [accordion] User config
>
> **Path:** `~/.config/devin/config.json` (MCP servers in `~/.config/devin/mcp_config.json`)
>
> Use for personal preferences that apply across all repositories:
>
> * Default model and UI preferences (`agent`, `theme_mode`, etc.)
> * Personal MCP servers (e.g., with your own API keys)
> * Global permission rules (note: these override project permission rules)
>
> ```json theme={null}
> {
>   "agent": { "model": "opus" },
>   "permissions": {
>     "allow": ["Read(**)", "Exec(git)"]
>   }
> }
> ```

> [accordion] Project config
>
> **Path:** `.devin/config.json` (MCP servers in `.devin/mcp_config.json`)
>
> Use for team standards committed to the repository:
>
> * Shared MCP servers without secrets (in `.devin/mcp_config.json`)
> * Team permission defaults
> * Import settings and organization binding
> * Lifecycle hooks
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

> [accordion] Project local config
>
> **Path:** `.devin/config.local.json` (MCP servers in `.devin/mcp_config.local.json`)
>
> Use for personal, per-project overrides that shouldn't be committed:
>
> * API keys and secrets for project MCP servers (in `.devin/mcp_config.local.json`)
> * Per-project permission overrides for `.devin/config.json` (note: your user config still ranks above project local for permissions)
>
> ```json theme={null}
> // .devin/mcp_config.local.json
> {
>   "mcpServers": {
>     "github": {
>       "command": "npx",
>       "args": ["-y", "@modelcontextprotocol/server-github"],
>       "env": {
>         "GITHUB_TOKEN": "ghp_my_personal_token"
>       }
>     }
>   }
> }
> ```
>
> > [!TIP]
> >
> > Local config files are automatically excluded from git via `.git/info/exclude`.

> [accordion] Organization settings
>
> Managed by your enterprise admin through the team settings dashboard. These settings cannot be overridden by individual users and enforce organization-wide policies like model restrictions, permission rules, and MCP server allowlists.

***

## What's Available at Each Level

Project configs (`.devin/config.json` and `.devin/config.local.json`) only support a subset of settings (`mcpServers` lives in the dedicated `mcp_config.json` files at each level):

| Setting | User config | Project config |
| - | :-: | :-: |
| `permissions` | ✓ | ✓ |
| `mcpServers` (in `mcp_config.json`) | ✓ | ✓ |
| `read_config_from` | ✓ | ✓ |
| `devin.org_id` | ✓ | ✓ |
| `hooks` | ✓ | ✓ |
| `agent` (model) | ✓ | ✗ |
| `theme_mode` | ✓ | ✗ |
| `unicode_mode` | ✓ | ✗ |
| `show_path` | ✓ | ✗ |
| `show_hints` | ✓ | ✗ |
| `include_gitignored_files` | ✓ | ✗ |
| `sandbox` | ✓ | ✗ |

Settings marked as user-config only can only be set in `~/.config/devin/config.json` and do not participate in the precedence orders above.

***

## Project Root Detection

Devin CLI finds your project root by looking for a `.git` or `.jj` directory, walking up from your current working directory. Project config (`.devin/`) is loaded from the project root.

> [!NOTE]
>
> If you have nested `.devin/` directories (e.g., in a monorepo), subdirectory configs take precedence over ancestor configs.

***

## File Discovery Summary

| File | Found by | Shared? |
| - | - | - |
| `~/.config/devin/config.json` | XDG path | No |
| `.devin/config.json` | Walking up from cwd | Yes (committed) |
| `.devin/config.local.json` | Walking up from cwd | No (gitignored) |
| `~/.config/devin/mcp_config.json` | XDG path | No |
| `.devin/mcp_config.json` | Walking up from cwd | Yes (committed) |
| `.devin/mcp_config.local.json` | Walking up from cwd | No (gitignored) |
| `.devin/skills/*/SKILL.md` | Project root | Yes (committed) |
| `~/.config/devin/skills/*/SKILL.md` | XDG path | No |
| `AGENTS.md` | Project root | Yes (committed) |
| `~/.config/devin/AGENTS.md` | XDG path | No |


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.