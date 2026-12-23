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

# Configuration File

> Complete reference for the Devin CLI config file format, including every user and project option such as permissions, proxy, sandbox, and read_config_from.

Devin CLI uses JSON files (with comment support) for configuration. This page documents all available options.

***

## File Locations

| File | Purpose |
| - | - |
| `~/.config/devin/config.json` | User-wide settings |
| `.devin/config.json` | Project settings (committed) |
| `.devin/config.local.json` | Project local overrides (gitignored) |
| `~/.config/devin/mcp_config.json` | User-wide MCP servers |
| `.devin/mcp_config.json` | Project MCP servers (committed) |
| `.devin/mcp_config.local.json` | Project local MCP servers (gitignored) |
| [System policy file](https://docs.devin.ai/cli/enterprise/system-config.md) | Machine-wide, administrator-managed settings (`system.json`) |

> [!NOTE]
>
> On Windows, the user config paths are `%APPDATA%\devin\config.json` and `%APPDATA%\devin\mcp_config.json` (e.g. `C:\Users\<you>\AppData\Roaming\devin\config.json`), not `~\.config\devin\`.

> [!NOTE]
>
> MCP servers moved to the dedicated `mcp_config.json` files in v3000.3 (the Local 3.6 release). Older versions store them in the `mcpServers` key of the main config files instead; newer versions migrate any `mcpServers` entries found there automatically on startup. See [mcpServers](#mcpservers).

***

## Full Config Reference

> [tab] User config
>
> ```json theme={null}
> // ~/.config/devin/config.json
> {
>   // Agent behavior
>   "agent": {
>     "model": "swe-1-6-fast",           // Default model
>     "subagent_model": "swe-1-6-fast",  // Model for subagents
>     "pinned_models": [],              // Models Alt+N cycles through (pin with Alt+P in /model)
>     "show_history_on_continue": true  // Show messages when resuming
>   },
>
>   // Permission mode new local sessions start in
>   "permission_mode": null,       // "normal", "accept-edits", "smart", or "dangerous"; null = normal
>
>   // Theme
>   "theme_mode": null,            // "light", "dark", "terminal-dark", "terminal-light", "nocolor", or null (auto)
>
>   // Permissions
>   "permissions": {
>     "allow": [],
>     "deny": [],
>     "ask": []
>   },
>
>   // Display
>   "show_path": true,              // Show CWD above the input
>   "unicode_mode": "auto",         // "auto", "unicode", or "ascii"
>   "show_hints": true,             // Show tips between turns
>
>   // File completion
>   "include_gitignored_files": false, // Include gitignored files in @ completions
>
>   // File access
>   "respect_gitignore": false,        // Block tool access to gitignored paths
>
>   // Commit & PR attribution
>   "attribution": true,            // Add "Generated with Devin" / Co-Authored-By to commits & PRs
>
>   // Subagents
>   "subagents_enabled": true,      // Allow the agent to spawn subagents
>
>   // Keybinding overrides, keyed by context then action
>   "keymap": {
>     "global": { "clear_screen": "ctrl-shift-k" }
>   },
>
>   // Updates
>   "auto_update": true,            // Install new versions in the background
>
>   // Keybinding overrides (context -> action -> key spec(s))
>   "keymap": {},
>
>   // Notifications
>   "notify": "smart",              // "never" | "smart" | "always" — terminal notifications
>
>   // Proxy settings for CLI HTTP traffic
>   "proxy": {
>     "mode": "system",           // "system" | "manual" | "off"
>     "url": null,                // Proxy URL (required for manual mode)
>     "no_proxy": null            // Comma-separated bypass list
>   },
>
>   // Sandbox network filtering
>   "sandbox": {
>     "allowed_domains": [],       // Domain allowlist (empty = no filtering)
>     "denied_domains": [],        // Domain denylist (takes precedence)
>     "network_mode": "full"       // "full" or "limited" (GET/HEAD/OPTIONS only)
>   },
>
>   // Import settings from other tools
>   "read_config_from": {
>     "agents_standard": true,
>     "cursor": true,
>     "windsurf": true,
>     "claude": true,
>     "copilot": true,
>     "codex": true,
>     "kiro": true,
>     "opencode": true,
>     "zed": true
>   }
> }
> ```

> [tab] Project config
>
> ```json theme={null}
> // .devin/config.json
> {
>   // Permissions
>   "permissions": {
>     "allow": [],
>     "deny": [],
>     "ask": []
>   },
>
>   // Import settings from other tools
>   "read_config_from": {
>     "agents_standard": true,
>     "cursor": true,
>     "windsurf": true,
>     "claude": true,
>     "copilot": true,
>     "codex": true,
>     "kiro": true,
>     "opencode": true,
>     "zed": true
>   }
> }
> ```

***

## Options Reference

> [!NOTE]
>
> Options marked with **User only** can only be set in the user config (`~/.config/devin/config.json`; `%APPDATA%\devin\config.json` on Windows). Only `permissions`, `read_config_from`, and `hooks` are available in project configs. `mcpServers` can also be set at both levels, but lives in the dedicated `mcp_config.json` files (see [mcpServers](#mcpservers)).

### agent (user only)

| Option | Type | Default | Description |
| - | - | - | - |
| `model` | string | `"swe-1-6-fast"` | Default AI model |
| `subagent_model` | string | unset | Model for subagents, used instead of your team's [default subagent model](https://docs.devin.ai/cli/subagents.md#which-model-does-a-subagent-use). Must be a model your team allows |
| `pinned_models` | string\[] | `[]` | [Pinned models](https://docs.devin.ai/cli/models.md#pinned-models), in the order `Alt+N` cycles through them. Edit with `Alt+P` in `/model` |
| `show_history_on_continue` | boolean | `true` | Show previous messages when resuming a session |

### permission\_mode (user only)

The [permission mode](https://docs.devin.ai/cli/reference/permissions.md) new local sessions start in: `"normal"` (the default), `"accept-edits"`, `"smart"`, or `"dangerous"`. `--permission-mode` overrides it for one launch, and `/clear` reads it so a new conversation keeps the configured mode.

```json theme={null}
{
  "permission_mode": "accept-edits"
}
```

### theme\_mode (user only)

| Value | Behavior |
| - | - |
| `null` | Auto-detect (asks on first run) |
| `"light"` | Light theme |
| `"dark"` | Dark theme |
| `"terminal-dark"` | Dark theme quantized to 16 ANSI colors (respects terminal color scheme) |
| `"terminal-light"` | Light theme quantized to 16 ANSI colors (respects terminal color scheme) |
| `"nocolor"` | No color output (monochrome, useful for VT100 terminals) |

### permissions

See [Permissions](https://docs.devin.ai/cli/reference/permissions.md) for full documentation.

```json theme={null}
{
  "permissions": {
    "allow": ["Read(**)", "Exec(git)"],
    "deny": ["Exec(sudo)"],
    "ask": ["Write(**/.env*)"]
  }
}
```

### mcpServers

Map of server name to server configuration. Supports both local command (stdio) and remote HTTP servers. See [MCP Configuration](https://docs.devin.ai/cli/extensibility/mcp/configuration.md).

Since v3000.3 (the Local 3.6 release), MCP servers live in dedicated files: `~/.config/devin/mcp_config.json` (`%APPDATA%\devin\mcp_config.json` on Windows), `.devin/mcp_config.json`, and `.devin/mcp_config.local.json`. In older versions, the `mcpServers` key lives directly in the main config files; newer versions migrate it to the dedicated files automatically on startup.

```json theme={null}
// mcp_config.json
{
  "mcpServers": {
    "server-name": {
      "command": "executable",
      "args": ["arg1", "arg2"],
      "env": { "KEY": "value" }
    },
    "remote-server": {
      "url": "https://mcp.example.com/mcp",
      "transport": "http"
    }
  }
}
```

### show\_path (user only)

Show the current working directory above the input in local sessions. When enabled, the row above the input box displays your prettified CWD (e.g. `~/projects/my-app`).

| Value | Behavior |
| - | - |
| `true` | Show CWD path above the input (default) |
| `false` | Hidden |

### show\_timestamps (user only)

Show the local time (`HH:MM`) each prompt was sent at the right of its row in the transcript. Changes take effect on the next launch.

| Value | Behavior |
| - | - |
| `true` | Show prompt timestamps in the transcript (default) |
| `false` | Hidden |

### unicode\_mode (user only)

Controls whether the terminal UI uses Unicode symbols or ASCII-safe fallbacks. Set to `"ascii"` if your terminal or font does not render Unicode glyphs correctly (e.g. the ⏺ symbol appearing as a box).

| Value | Behavior |
| - | - |
| `"auto"` | Detect Unicode support from environment (default) |
| `"unicode"` | Always use Unicode symbols |
| `"ascii"` | Always use ASCII-safe characters |

### local\_tools\_bypass\_permissions (user only)

Start every [Local Hands](https://docs.devin.ai/work-with-devin/local-hands.md) connection, such as `devin connect`, with **Bypass local permissions** on. Tool calls from the cloud session then run without a per-call prompt. `deny` and `ask` rules still apply, and so do the [calls that always ask](https://docs.devin.ai/work-with-devin/local-hands.md#calls-that-always-ask). When you turn bypass on or off from the cloud session, the CLI updates this setting.

| Value | Behavior |
| - | - |
| `false` | Ask before each local tool call (default) |
| `true` | Start each connection in bypass |

### show\_hints (user only)

Show occasional tips between turns (e.g. "Did you know: Use /model to switch between available models"). Useful for discovering CLI features; set to `false` to suppress them once you're familiar.

| Value | Behavior |
| - | - |
| `true` | Show tips occasionally (default) |
| `false` | Never show tips |

### include\_gitignored\_files (user only)

Include gitignored files in `@` tab completion results. When enabled, files matching `.gitignore` patterns will appear in `@` mention completions. This is useful if you store documentation or other files in gitignored directories that you want to reference.

| Value | Behavior |
| - | - |
| `false` | Exclude gitignored files from completions (default) |
| `true` | Include gitignored files in `@` completions |

### respect\_gitignore (user only)

Control whether the agent respects `.gitignore` when reading or writing files via tools. When enabled, tool calls that access gitignored paths are blocked. This is separate from `include_gitignored_files`, which only affects `@` tab completion.

| Value | Behavior |
| - | - |
| `false` | Agent can access all files regardless of `.gitignore` (default) |
| `true` | Block tool access to gitignored paths |

### attribution (user only)

Control whether the agent adds Devin attribution to the commits and pull requests it creates. When enabled, commit and PR bodies include a `Generated with [Devin]` line and a `Co-Authored-By: Devin` trailer. Set to `false` to omit both so no Devin attribution is added.

| Value | Behavior |
| - | - |
| `true` | Add the `Generated with [Devin]` line and `Co-Authored-By` trailer to commits and PRs (default) |
| `false` | Omit all Devin attribution from commits and PRs |

### subagents\_enabled (user only)

Control whether the agent can delegate work to [subagents](https://docs.devin.ai/cli/subagents.md). When disabled, the `run_subagent` and `read_subagent` tools are removed, so the agent does all the work itself. Changing this setting applies live — a running session picks it up without restarting.

| Value | Behavior |
| - | - |
| `true` | The agent can spawn subagents (default) |
| `false` | Subagents are disabled for this user |

> [!NOTE]
>
> Organization policy takes precedence: if an admin has disabled subagents for your org (via the **Default subagent model** setting), subagents stay off regardless of this setting.

### keymap (user only)

Override the CLI's built-in [keyboard shortcuts](https://docs.devin.ai/cli/reference/keyboard-shortcuts.md). The section is a table of contexts (`global`, `editor`, `input`, `list`, …), each mapping action names to the key(s) that trigger them. Actions you don't list keep their built-in defaults.

```json theme={null}
{
  "keymap": {
    "global": {
      "clear_screen": "ctrl-shift-k",
      "history_search": ["ctrl-r", "f3"]
    },
    "editor": {
      "beginning_of_line": "home"
    }
  }
}
```

| Value | Meaning |
| - | - |
| `"ctrl-shift-k"` | A single key spec bound to the action |
| `["ctrl-r", "f3"]` | Several key specs, any of which triggers the action |
| `[]` | Unbind the action |

A key spec is a `-`-separated list of modifiers (`ctrl`, `alt`, `shift`) followed by one key name (a character, or a named key like `enter`, `esc`, `tab`, `home`, `page-up`, `f5`). Modifier order does not matter and matching is case-insensitive, except that a single uppercase character binds the shifted key (`"K"` is the same as `"shift-k"`).

> [!TIP]
>
> Run `/shortcuts` to see every action with its `context.action` identifier — the same identifiers used here — and rebind interactively. Bindings you set there are saved back to this section.

> [!NOTE]
>
> `global.cancel` (`Ctrl+C`) cannot be unbound, so you can always interrupt a running agent. Invalid entries, unknown contexts or actions, and overrides that would collide with another shortcut in the same context are reported at startup and fall back to the built-in default.

### auto\_update (user only)

Control background auto-update on macOS and Linux. When enabled, new releases are downloaded and activated while Devin CLI runs, so the next invocation of `devin` picks up the latest version automatically. The currently running session is unaffected — a swap of the `current` symlink only takes effect on the next launch.

The update is designed to be safe against interruption: every filesystem step is staged to a temp path and promoted with an atomic rename, and concurrent updaters are serialized with a file lock. Quitting mid-update cannot leave the installation in a broken state — you'll just come back up on the old version.

Only applies to self-managed installations (`curl | bash` on macOS/Linux). Installations bundled with another product (e.g. Windsurf) ignore this setting and update through their parent application.

| Value | Behavior |
| - | - |
| `true` | Download and install new versions in the background (default) |
| `false` | Only check for new versions; install manually via `/update` |

### keymap (user only)

Override keyboard shortcuts. Overrides are keyed by context, then action — the `context.action` identifier shown for each shortcut in `/shortcuts` (e.g. `editor.insert_newline`):

```json theme={null}
{
  "keymap": {
    "global": {
      "clear_screen": "ctrl-shift-k",
      "history_search": ["ctrl-r", "f5"],
      "feedback_up": []
    },
    "editor": {
      "insert_newline": ["shift-enter", "alt-enter", "ctrl-j"]
    }
  }
}
```

| Value | Behavior |
| - | - |
| `"<spec>"` | Bind the action to a single key |
| `["<spec>", ...]` | Bind the action to several keys (all trigger it) |
| `[]` | Unbind the action |

Overrides fully replace the built-in defaults for that action; unlisted actions keep their defaults. `Ctrl+C` (cancel) cannot be unbound. Invalid entries (unknown names, bad key specs, wrong-typed values, or overrides that conflict with another binding in the same context) are reported as warnings at startup and skipped — the rest of the config still applies.

A key spec is zero or more `-`-separated modifiers followed by one key name (e.g. `ctrl-shift-p`, `alt-enter`, `f5`, `K`). Modifiers: `ctrl`/`control`/`c`, `alt`/`meta`/`option`/`opt`/`m`, `shift`/`s`, `cmd`/`super`/`win`. Named keys: `enter`, `esc`, `tab`, `backspace`, `delete`, `insert`, `up`, `down`, `left`, `right`, `home`, `end`, `page-up`, `page-down`, `space`, `f1`–`f24`. Any other single character binds that character key (case-sensitive: `K` binds Shift+K); use `-` for the minus key (`ctrl--`).

You can also rebind interactively: in `/shortcuts`, press `Enter` on a shortcut row, then press the new key — the change is saved to this `keymap` section. See [Customizing Keybindings](https://docs.devin.ai/cli/reference/keyboard-shortcuts.md#customizing-keybindings).

### notify

Control terminal notifications when the agent finishes or needs user input. The CLI writes a BEL character (triggers terminal bell / visual bell), an OSC 9 escape sequence (triggers a system notification in iTerm2 and compatible terminals), and an OSC 777 sequence (desktop notification in rxvt-unicode and other terminals). Terminals that do not recognize these sequences safely ignore them.

| Value | Behavior |
| - | - |
| `"never"` | No notifications |
| `"smart"` | Notify only when the terminal window is unfocused (uses OSC focus reporting) (default) |
| `"always"` | Notify on every qualifying event regardless of focus |

### read\_config\_from

Control importing from other AI tool configurations. See [Configuration Import](https://docs.devin.ai/cli/reference/configuration/read-config-from.md) for the exact source files each option reads.

| Option | Type | Default | Description |
| - | - | - | - |
| `agents_standard` | boolean/null | `true` | Import standard project rules from `AGENTS.md`, `AGENTS.local.md`, `AGENT.md`, and `.windsurfrules` |
| `cursor` | boolean/null | `true` | Import rules and MCP servers from Cursor config files |
| `windsurf` | boolean/null | `true` | Import rules, skills, and MCP servers from Windsurf |
| `claude` | boolean/null | `true` | Import rules, skills, and MCP servers from Claude Code |
| `copilot` | boolean/null | `true` | Import skills from GitHub Copilot's project and global skill directories |
| `codex` | boolean/null | `true` | Import skills from Codex's project and global skill directories |
| `kiro` | boolean/null | `true` | Import skills from Kiro's project and global skill directories |
| `opencode` | boolean/null | `true` | Import MCP servers from OpenCode config files |
| `zed` | boolean/null | `true` | Import MCP servers from Zed settings files |
| `cloud` | boolean/null | `true` | Load MCP servers and personal plugins from your Devin Cloud account. User config only; organization-required plugins still load. See [Devin Cloud](https://docs.devin.ai/cli/reference/configuration/read-config-from.md#devin-cloud) |

Set to `false` to disable a specific import. `null` is treated as `true`.

### proxy (user only)

Configure how the CLI routes its own outbound HTTP/HTTPS traffic (API calls, updates, MCP servers, etc.). This does not affect sandbox child-process networking (see `sandbox` below).

The `mode` field selects the proxy strategy:

| Mode | Behavior |
| - | - |
| `"system"` (default) | Respect environment variables (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`) and platform-native PAC (Proxy Auto-Configuration) on macOS and Windows |
| `"manual"` | Route all CLI traffic through the explicit `url` |
| `"off"` | Connect directly — no proxy |

| Option | Type | Default | Description |
| - | - | - | - |
| `mode` | string | `"system"` | Proxy strategy: `"system"`, `"manual"`, or `"off"` |
| `url` | string/null | `null` | Proxy URL. Required when `mode` is `"manual"`. Supports `http://`, `https://`, and `socks5://` schemes |
| `no_proxy` | string/null | `null` | Comma-separated list of hosts/domains that bypass the proxy. Uses the same syntax as the `NO_PROXY` environment variable (e.g. `"localhost,127.0.0.1,.corp.example.com"`). Applies in any mode |

**Example — corporate proxy:**

```json theme={null}
{
  "proxy": {
    "mode": "manual",
    "url": "http://proxy.corp.example.com:8080",
    "no_proxy": "localhost,127.0.0.1,.internal.corp"
  }
}
```

**Example — disable proxy:**

```json theme={null}
{
  "proxy": {
    "mode": "off"
  }
}
```

> [!NOTE]
>
> Administrators can set the same `proxy` block in the machine-wide [system configuration file](https://docs.devin.ai/cli/enterprise/system-config.md). The enterprise setting takes precedence: if your organization manages the proxy, the `proxy` section in your user config is ignored.

### sandbox (user only)

> [!WARNING]
>
> Sandbox network filtering is currently unstable. If you need this feature, please reach out to your account representative for stability timelines.

Configure domain-level network filtering for the sandbox. When `--sandbox` is active and domain filtering is configured, a managed network proxy starts on loopback and the sandbox restricts all child traffic to route through it.

> [!NOTE]
>
> For a complete overview of how the sandbox works — including enterprise enforcement and how enterprise and user settings interact — see the [Sandbox documentation](https://docs.devin.ai/cli/sandbox.md).

The `--sandbox` flag enforces writable paths and `deny` rules at the OS level. Writable roots are derived from granted `Write(...)` scopes plus workspace directories; everything else is readable except paths hidden by `Read(...)` deny rules. `Write(...)` scopes granted mid-session dynamically expand the sandbox for subsequent commands.

> [!NOTE]
>
> If `--sandbox` is passed but sandbox resolution fails (e.g., sandboxing tools are unavailable on the current platform), the CLI will refuse to start rather than running unsandboxed. This fail-closed behavior ensures the security intent of `--sandbox` is never silently bypassed.

| Option | Type | Default | Description |
| - | - | - | - |
| `allowed_domains` | string\[] | `[]` | Domain patterns allowed through the proxy. When non-empty, only matching domains are allowed (allowlist mode) |
| `denied_domains` | string\[] | `[]` | Domain patterns always blocked. Deny rules take precedence over allow rules |
| `network_mode` | string | `"full"` | `"full"` allows all HTTP methods; `"limited"` allows only GET/HEAD/OPTIONS |

**Domain pattern syntax:**

| Pattern | Matches |
| - | - |
| `example.com` | Exact match only |
| `*.example.com` | Any subdomain (not the apex) |
| `**.example.com` | Apex domain and any subdomain |

**Example:**

```json theme={null}
{
  "sandbox": {
    "allowed_domains": [
      "github.com",
      "**.npmjs.org",
      "**.crates.io",
      "**.pypi.org"
    ],
    "denied_domains": ["evil.example.com"],
    "network_mode": "full"
  }
}
```

> [!NOTE]
>
> Domain filtering applies when the sandbox is active (`--sandbox`). Without `--sandbox`, the sandbox section is ignored.

> [!NOTE]
>
> For enterprise teams, admins can override domain lists via [Team Settings](https://docs.devin.ai/cli/enterprise/team-settings.md#sandbox-enforcement). Enterprise allowlists are authoritative (they replace your local `allowed_domains`), while enterprise denylists are additive (merged with your local `denied_domains`).

***

## JSON with Comments

Config files support JavaScript-style comments:

```json theme={null}
{
  // Line comments
  "agent": {
    "model": "sonnet"  // Inline comments
  },
  /* Block
     comments */
  "permissions": {}
}
```


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.