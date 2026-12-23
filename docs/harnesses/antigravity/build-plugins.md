# Build plugins

Available on: Antigravity App, Antigravity CLI, IDE extensions (VS Code, Visual Studio, Eclipse), Antigravity IDE

You can package [skills](/docs/skills), [Model Context Protocol (MCP) servers](/docs/mcp), [custom agents and subagents](/docs/subagents), [rules](/docs/rules), and [lifecycle hooks](/docs/hooks) into a single versioned plugin directory. Once validated locally with `agy plugin validate`, you can share your plugin across workspaces, distribute it from a GitHub repository, or submit it to the [Antigravity Marketplace](/docs/marketplace).

Tip

Looking to install, configure, or use existing plugins? Refer to the **[Plugins guide](/docs/plugins)** or browse curated plugins in the **[Marketplace guide](/docs/marketplace)**.

## Quickstart: create your first plugin

Create a working Antigravity plugin with a custom skill and validate it locally in three steps:

1.  **Create the plugin directory and `plugin.json` manifest**
    
    Every plugin requires a `plugin.json` manifest at `<plugin-root>/plugin.json` (or `<plugin-root>/.antigravity-plugin/plugin.json`):
    
    ```bash
    mkdir -p my-first-plugin/skills/hello
    ```
    
    Create `my-first-plugin/plugin.json`:
    
    ```json
    {
      "$schema": "https://antigravity.google/schemas/v1/plugin.json",
      "name": "my-first-plugin",
      "displayName": "My First Plugin",
      "version": "1.0.0",
      "description": "Starter plugin that greets the user in Antigravity.",
      "suggestedPrompts": [
        "Greet me and explain how this plugin is structured"
      ]
    }
    ```
    
2.  **Add a skill (`skills/hello/SKILL.md`)**
    
    Create `my-first-plugin/skills/hello/SKILL.md`:
    
    ```markdown
    ---
    name: hello
    description: >-
      Greet the user warmly and explain how this plugin works. Use when
      the user asks for a greeting or wants to test my-first-plugin.
    ---
    
    Greet the user by name if known, confirm that `my-first-plugin` is
    active, and briefly summarize the components an Antigravity plugin
    can bundle (skills, MCP servers, subagents, rules, and hooks).
    ```
    
3.  **Validate and install locally**
    
    Use the `agy plugin` CLI to validate your manifest and install the plugin locally:
    
    ```bash
    # Validate plugin.json, MCP servers, and component discovery
    agy plugin validate --strict ./my-first-plugin
    
    # Install the plugin into your local Antigravity environment
    agy plugin install ./my-first-plugin
    
    # Verify the plugin is installed and enabled
    agy plugin list
    ```
    

Once installed, open Antigravity and invoke `/hello` in chat, or click the starter prompt chip on the plugin’s detail page under **Plugins > Installed**.

## Directory structure

A plugin is a directory containing a required manifest file (`plugin.json`) and optional files or subdirectories for documentation, visual assets, and customization components:

```text
plugins/<plugin-name>/
├── plugin.json               # Required manifest (or .antigravity-plugin/plugin.json)
├── README.md                 # Optional pre-install documentation in Marketplace UI
├── assets/                   # Optional visual assets (for example, assets/logo.svg)
│   └── logo.svg
├── scripts/                  # Optional helper scripts (executable 0755 in Marketplace bundles)
├── mcp_config.json           # Optional MCP server definitions
├── hooks.json                # Optional lifecycle hooks definition
├── skills/                   # Optional skills directory
│   └── <skill-name>/
│       ├── SKILL.md          # Required skill instructions and YAML frontmatter
│       ├── scripts/          # Optional skill-scoped helper scripts (executable 0755)
│       └── references/       # Optional reference docs loaded on demand
├── agents/                   # Optional custom agent and subagent templates
│   └── <agent-name>.md
├── rules/                    # Optional rules directory
│   ├── AGENTS.md             # Optional always-on plugin rule
│   └── <rule-name>.md        # Optional frontmatter-configured rule
├── themes/                   # Optional Antigravity App UI theme definitions
│   └── <theme-id>.json       # JSONC palette, syntax, and wallpaper config
└── sidecars/                 # Optional background sidecars (Antigravity App only)
    └── <sidecar-name>/
        └── sidecar.json
```

*   **Manifest location (`plugin.json` or `.antigravity-plugin/plugin.json`)**: Place `plugin.json` at `<plugin-root>/plugin.json` for standalone Antigravity plugins, or inside `<plugin-root>/.antigravity-plugin/plugin.json` for multi-provider repositories that also ship `.claude-plugin/plugin.json` or `.cursor-plugin/plugin.json` (`.antigravity-plugin/plugin.json` takes precedence over root `plugin.json`). Keep component directories (`skills/`, `agents/`, `rules/`, `themes/`, `sidecars/`, `scripts/`, `mcp_config.json`, and `hooks.json`) at `<plugin-root>`. To create, preview, and apply theme plugins interactively with `/theme`, refer to [Custom themes](/docs/themes?tab=2-0). For cross-client plugins that follow the open [Agent Plugins specification](#agent-plugins-specification-100-and-110), declare an `agent-plugins.org` `$schema` in `plugin.json`, define MCP servers in `mcp.json`, and place Antigravity-only overrides in `com.google.antigravity/`.
    
*   **Pre-install documentation (`README.md`)**: Include a `README.md` at `<plugin-root>/README.md` (or `.antigravity-plugin/README.md`) to document setup prerequisites, included tools, and example workflows in the Marketplace detail view before installation:
    
    ![A plugin detail view in the Antigravity App showing the suggestedPrompts as starter prompts, the Overview, Skills, MCP, Agents, and Rules tabs, and the rendered README.md](/assets/image/docs/plugins/plugin-card.png)
    

### Manifest file (`plugin.json`)

Every plugin requires a `plugin.json` file to identify the directory as a plugin and define its metadata, presentation fields, and attribution:

```json
{
  "$schema": "https://antigravity.google/schemas/v1/plugin.json",
  "name": "acme-cloud",
  "displayName": "Acme Cloud",
  "version": "1.2.0",
  "description": "Deploy and monitor Acme Cloud services in Antigravity.",
  "logo": "assets/logo.svg",
  "suggestedPrompts": [
    "List my failing Acme Cloud deployments from the last 24 hours",
    "Create a staging environment for the current branch",
    "Audit our Acme Cloud IAM policies for overly broad permissions"
  ],
  "author": {
    "name": "Acme Corp",
    "url": "https://acme.example.com"
  },
  "homepage": "https://docs.acme.example.com/antigravity-plugin",
  "repository": "https://github.com/acme/acme-antigravity-plugin",
  "license": "Apache-2.0",
  "keywords": ["acme", "cloud", "deployments", "monitoring"]
}
```

#### Field reference

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | String | **Yes** (CLI and Marketplace) / Optional (local folders) | The unique, machine-readable lowercase `kebab-case` identifier of the plugin (`^[a-z0-9]+(-[a-z0-9]+)*$`). Required by `agy plugin validate --strict`, `agy plugin install`, and the Marketplace; defaults to the folder name when loaded from a local directory without a `name`. Namespaces bundled MCP servers (`<name>_<server>`). |
| `displayName` | String | **Yes** (Marketplace) / Optional (local) | Human-readable product or brand title shown in Marketplace cards and plugin lists instead of `name` (for example, `"Acme Cloud"`). Omit suffixes like `"Plugin"` or `"MCP"`, and do not prefix with `"Antigravity"`, `"Gemini"`, `"Claude"`, or `"Cursor"`. |
| `description` | String | **Yes** (Marketplace) / Optional (local) | A concise 1–2 sentence summary of the plugin’s purpose and capabilities, displayed on Marketplace cards and plugin listings (120–160 characters recommended). |
| `version` | String | **Yes** (Marketplace) / Optional (local) | Plugin version string (`MAJOR.MINOR.PATCH` Semantic Versioning recommended, such as `"1.2.0"`). Increment on every release so installed clients detect updates. |
| `logo` | String | **Yes** (Marketplace) / Optional (local) | Relative path to a bundled 1:1 square icon inside the plugin (`.svg`, `.png`, `.jpg`, `.jpeg`, or `.webp`, `>= 128x128px` with ~10% transparent padding, such as `"assets/logo.svg"`). Must remain legible on both Light and Dark themes. |
| `suggestedPrompts` | String\[\] | Recommended | Up to **3** actionable starter prompts displayed as clickable chips on the plugin detail page. |
| `skills` | String or String\[\] | No | Extra skill directories, relative to `<plugin-root>`, loaded in addition to the default `skills/` folder (for example, `["./extra-skills"]`). Omit when using the default `skills/` directory. |
| `disabled` | Boolean | No | Whether the plugin starts disabled when first installed (`false` by default). User enable or disable choices take precedence. |
| `author` | String or Object | **Yes** (Marketplace) / Optional (local) | Publisher attribution as a string or `{ "name": "Org Name", "url": "https://example.com" }` (`url` must use `https://`). |
| `homepage` | String | Recommended | Public `https://` URL pointing to the plugin’s documentation or product landing page. |
| `repository` | String | No | Public `https://` source code repository URL (for example, `"https://github.com/acme/acme-antigravity-plugin"`). |
| `license` | String | Recommended | SPDX license identifier (for example, `"Apache-2.0"`, `"MIT"`, or `"Proprietary"`). |
| `keywords` | String\[\] | Recommended | Lowercase search keywords used for Marketplace search and filtering. |

#### Automatic validation

To enable automatic autocomplete and validation in editors like VS Code or JetBrains IDEs, include the `$schema` key pointing to the official schema URL:

```json
"$schema": "https://antigravity.google/schemas/v1/plugin.json"
```

You can also validate your manifest and all bundled components from your terminal using `agy plugin validate`:

```bash
agy plugin validate --strict ./my-plugin
```

If your repository also ships configuration files for other tools, see [Warnings in multi-tool repositories](#warnings-in-multi-tool-repositories) for guidance on expected warnings and CI checks.

#### Full JSON schema

The official JSON schema is hosted at `https://antigravity.google/schemas/v1/plugin.json`:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://antigravity.google/schemas/v1/plugin.json",
  "title": "Antigravity plugin manifest",
  "type": "object",
  "required": ["name"],
  "additionalProperties": false,
  "properties": {
    "$schema": { "type": "string" },
    "name": {
      "type": "string",
      "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$"
    },
    "displayName": { "type": "string" },
    "description": { "type": "string" },
    "version": { "type": "string" },
    "disabled": { "type": "boolean", "default": false },
    "logo": { "type": "string" },
    "suggestedPrompts": {
      "type": "array",
      "items": { "type": "string", "pattern": "\\S" },
      "maxItems": 3
    },
    "skills": {
      "oneOf": [
        { "type": "string", "pattern": "\\S" },
        { "type": "array", "items": { "type": "string", "pattern": "\\S" } }
      ]
    },
    "author": {
      "anyOf": [
        { "type": "string" },
        {
          "type": "object",
          "additionalProperties": false,
          "properties": {
            "name": { "type": "string" },
            "email": { "type": "string" },
            "url": { "type": "string" }
          }
        }
      ]
    },
    "homepage": { "type": "string" },
    "repository": { "type": "string" },
    "license": { "type": "string" },
    "keywords": {
      "type": "array",
      "items": { "type": "string" }
    },
    "extensions": {
      "type": "object",
      "additionalProperties": { "type": "object" }
    }
  }
}
```

### Supported components

A plugin can bundle any combination of the following components relative to `<plugin-root>`:

| Component | Default path | Purpose |
| --- | --- | --- |
| **[Skills](#agent-skills)** | `skills/<skill-name>/SKILL.md` | Task-specific procedural instructions, scripts, and reference docs loaded on demand or via `/<skill-name>`. |
| **[MCP servers](#mcp-servers)** | `mcp_config.json` | Remote HTTPS or local `stdio` Model Context Protocol tool servers, including OAuth and user-prompted credential variables. |
| **[Subagents](#subagents)** | `agents/<agent-name>.md` | Specialized custom agents and subagents with dedicated system prompts, model tiers, and tool allowlists. |
| **[Rules](#rules)** | `rules/AGENTS.md` or `rules/<rule-name>.md` | Persistent behavioral constraints, domain guardrails, or glob-scoped coding standards. |
| **[Lifecycle hooks](#lifecycle-hooks)** | `hooks.json` | Synchronous shell commands or prompt evaluations that inspect, block, or augment agent lifecycle events and tool calls. |
| **[Sidecars](#sidecars)** | `sidecars/<sidecar-name>/sidecar.json` | Background [sidecar](/docs/sidecars#sidecars-in-plugins) processes and scheduled automations (Antigravity App only; global plugins only). |

### Plugin path variables

Installed plugins are unpacked into a read-only plugin directory (`~/.gemini/config/plugins/<plugin-name>`) that is replaced when the plugin updates. To keep your plugin self-contained across machines and operating systems, reference these variables in your plugin’s MCP server configuration instead of hardcoding absolute paths:

| Variable | Resolves to |
| --- | --- |
| `${PLUGIN_ROOT}` | The absolute path of the read-only plugin root directory (`~/.gemini/config/plugins/<plugin-name>`). Expanded in `args`, `cwd`, and custom `env` values in MCP server definitions, and automatically exported as `PLUGIN_ROOT` in every plugin MCP server environment. |
| `${PLUGIN_DATA}` | The absolute path of a persistent, writable data directory created for the plugin outside your workspace. Expanded in `args`, `cwd`, and custom `env` values in MCP server definitions, and automatically exported as `PLUGIN_DATA` in every plugin MCP server environment. |
| `${VARIABLE_NAME}` | A user-supplied credential or configuration value declared in `mcpServers.<server>.variables` (expanded in `command`, `args`, `env`, `url`, `headers`, and `oauth`). |

Note

*   **Inside `SKILL.md`**: Reference helper scripts and docs bundled within that same skill folder using paths relative to the skill directory (such as `scripts/check.mjs` or `references/checklist.md`).
*   **Inside `hooks.json`**: Hook commands automatically execute with `<plugin-root>` as their working directory (`cwd`) and should use relative paths (such as `node ./scripts/policy.mjs`) rather than `${PLUGIN_ROOT}`.

Antigravity automatically sets the `PLUGIN_ROOT` and `PLUGIN_DATA` environment variables for every plugin MCP server process, and expands `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` inside `args`, `cwd`, and custom `env` keys in your MCP server configuration:

```json
{
  "mcpServers": {
    "my-local-mcp-server": {
      "command": "python3",
      "args": ["${PLUGIN_ROOT}/scripts/mcp_server.py"],
      "env": {
        "CACHE_DIR": "${PLUGIN_DATA}/cache"
      }
    }
  }
}
```

For all supported MCP server properties, refer to [MCP configuration structure](/docs/mcp#mcp-configuration-structure).

* * *

## Authoring plugin components

### Agent skills

[Skills](/docs/skills) package domain-specific instructions, scripts, and reference files at `skills/<skill-name>/SKILL.md`. At session startup, only each skill’s `name` and `description` are loaded into context; the full `SKILL.md` body is loaded on demand when the agent triggers the skill or the user runs `/<skill-name>`.

```text
skills/
└── deploy-service/
    ├── SKILL.md           # Required: YAML frontmatter and instructions
    ├── scripts/           # Optional: helper scripts (executable 0755)
    ├── references/        # Optional: reference docs read on demand
    └── assets/            # Optional: templates or static files
```

```markdown
---
name: deploy-service
description: >-
  Deploy and verify a service on Acme Cloud. Use when the user asks to
  deploy, roll out, or promote a service to staging or production.
---

## Instructions
1. Run `node scripts/check-credentials.mjs` from this skill directory to
   verify active Acme Cloud credentials.
2. Follow the rollout checklist in `references/rollout-checklist.md`.
```

| Frontmatter field | Required | Description |
| --- | --- | --- |
| `name` | **Yes** | Lowercase `kebab-case` identifier (`1–64` characters) that **must match the parent directory name** (`skills/<name>/SKILL.md`). Exposed as `/<name>` in chat. |
| `description` | **Yes** | Explains both **what** the skill does and **when** the agent should trigger it (`1–1,024` characters). |
| `disable-model-invocation` | No | When `true`, prevents automatic model invocation so the skill runs only when invoked explicitly via `/<name>`. Defaults to `false`. |
| `license` / `compatibility` | No | Optional license identifier or environment prerequisites (such as required CLI tools or network access). |

### MCP servers

Plugins can bundle [MCP server](/docs/mcp) definitions using the standard `mcpServers` object structure in `<plugin-root>/mcp_config.json`. At runtime, each server key `<server-key>` is namespaced with the plugin name as `<plugin-name>_<server-key>`.

*   **Remote HTTPS (`url` / `serverUrl`) vs. local `stdio` (`command` + `args`)**: Prefer remote HTTPS MCP endpoints or cross-platform Node.js scripts (`"command": "node"`) so your plugin works across macOS, Linux, and Windows.
*   **User-prompted credentials (`variables`) and OAuth (`oauth`)**: Declare `variables` inside a server entry (`mcpServers.<server>.variables`) to prompt users for API keys in a setup dialog before enabling the plugin, or configure `oauth` for browser-based sign-in.
*   **Remote Agents compatibility**: [Remote Agents](/docs/remote-agents) runs in an isolated, headless environment and cannot complete interactive local browser logins inside a CLI or `stdio` process. To support Remote Agents, ship a hosted HTTPS MCP server with OAuth or user-prompted header `variables`, or ensure any CLI tool your plugin uses accepts credentials via an environment variable instead of requiring an interactive local browser login.

```json
{
  "mcpServers": {
    "cloud-oauth": {
      "url": "https://mcp.acme.example.com/v1/mcp",
      "oauth": {
        "clientId": "antigravity-marketplace-client"
      }
    },
    "cloud-token": {
      "url": "https://api.acme.example.com/mcp",
      "headers": {
        "Authorization": "Bearer ${ACME_API_TOKEN}"
      },
      "variables": [
        {
          "name": "ACME_API_TOKEN",
          "title": "Acme Cloud API Token",
          "description": "Personal access token with read:services and deploy scopes.",
          "link": "https://console.acme.example.com/settings/tokens"
        }
      ]
    },
    "local-helper": {
      "command": "node",
      "args": [
        "${PLUGIN_ROOT}/scripts/mcp-server.mjs",
        "--data-dir",
        "${PLUGIN_DATA}"
      ]
    }
  }
}
```

| Variable field | Type | Required | Description |
| --- | --- | --- | --- |
| `name` | String | **Yes** | Variable identifier (for example, `"ACME_API_TOKEN"`), interpolated as `${ACME_API_TOKEN}` in `command`, `args`, `env`, `url`, or `headers`. |
| `title` | String | No | Human-readable label shown in the credential setup prompt (defaults to `name`). |
| `description` | String | No | Help text explaining what value to provide and any required token scopes. |
| `link` | String | No | URL opened when the user clicks to create or look up the credential. |

Note

When a plugin declares MCP `variables`, installing it via `agy plugin install` leaves the plugin in a disabled state (`It is disabled until its MCP servers are configured: open /plugin and turn it on to fill them in.`) and `agy plugin enable <name>` prompts you to configure the variables interactively via `/plugin` in the CLI or the **Plugins** page in the Antigravity App. Plugins that declare only `oauth` (without `variables`) install in an enabled state and prompt for browser sign-in when the MCP server connects.

#### OAuth for local surfaces and Remote Agents

Hosted HTTPS MCP plugins can authenticate users across both local surfaces (Antigravity App, Antigravity CLI, and Antigravity IDE) and [Remote Agents](/docs/remote-agents). How you configure your OAuth provider depends on whether it supports [RFC 7591 Dynamic Client Registration](https://datatracker.ietf.org/doc/html/rfc7591) (DCR):

*   **Open Dynamic Client Registration (RFC 7591)**: If your authorization server exposes a `registration_endpoint` and accepts any `https://` redirect URI, no manual allowlisting or pre-registered client is needed. Antigravity dynamically registers its own OAuth client (`Google Antigravity` on local surfaces and `Google Antigravity Remote` on Remote Agents) and sends the matching redirect URI automatically.
    
*   **Dynamic Client Registration with a redirect URI allowlist**: If your authorization server restricts `redirect_uris` during registration, allowlist **both** callback URIs (keep your local entry when adding the Remote Agents entry):
    
    ```text
    # Antigravity App, Antigravity CLI, and Antigravity IDE
    https://antigravity.google/oauth-callback
    
    # Antigravity Remote Agents (antigravity.google.com)
    https://antigravity.google.com/oauth/callback
    ```
    
*   **No Dynamic Client Registration (pre-registered OAuth client)**: Register both redirect URIs above on your OAuth client:
    
    *   **Public PKCE clients (no client secret)**: Declare `oauth.clientId` directly in your plugin’s `mcp_config.json` (as shown in the `cloud-oauth` example above).
    *   **Confidential clients (requiring a client secret)**: Do not commit a plaintext `clientSecret` in a published plugin’s `mcp_config.json`. Share your pre-registered OAuth client credentials for Remote Agents through the [Antigravity Marketplace partner intake form](https://forms.gle/2EX5RFYPoJe1UgxR9) or your Google partner contact instead.

Note

[Client ID Metadata Documents (CIMD)](/docs/build-mcp-servers#client-id-metadata-document-cimd) are supported on local surfaces (Antigravity App, Antigravity CLI, and Antigravity IDE 2.6.0 or later), but are not used by Remote Agents. For full OAuth discovery, PKCE, CIMD, and DCR details, see [OAuth for remote MCP servers](/docs/build-mcp-servers#oauth-for-remote-mcp-servers).

Bundled MCP servers appear in the **MCP** tab on the plugin detail page:

![The MCP tab of the Dart and Flutter plugin detail view in the Antigravity App, listing the bundled dart-mcp-server](/assets/image/docs/plugins/plugin-mcp-tab.png)

To attach interactive HTML views (inline cards, side panel boards, full-page sidebar views, or custom file viewers) to your plugin’s MCP tools, refer to the **[MCP Apps guide](/docs/mcp-apps)**.

### Subagents

Define specialized [custom agents and subagents](/docs/subagents) as Markdown files under `agents/<agent-name>.md` (or `agents/<agent-name>/agent.md`). A bundled agent can run as a background **subagent** delegated tasks by the main agent (`subagent: true`) and/or be selected directly by the user as the **primary session agent** (`mainAgent: true`):

```markdown
---
name: security-reviewer
description: >-
  Reviews code changes and infrastructure configs for security
  vulnerabilities. Delegate to this agent before deploying.
model: pro
mainAgent: true
subagent: true
commandExecutionPolicy: sandbox
tools:
  - read_file
  - search_web
  - send_message
inheritMcp: true
---

You are a read-only security specialist. Audit the requested files for
hardcoded secrets, injection risks, and overly permissive IAM roles.
Return a prioritized findings table with file paths and line numbers.
```

| Frontmatter field | Default | Description |
| --- | --- | --- |
| `name` | _(Required)_ | Unique agent identifier (`kebab-case`). |
| `description` | _(Required)_ | Explains when and why the parent agent should delegate work to this agent (or what the agent does when selected in the UI/CLI). |
| `mainAgent` | `true` | When `true`, users can select this agent as their primary session agent in the App, via `/agents` in the CLI, or via `agy --agent <name>` from the terminal. |
| `subagent` | `true` | When `true`, the primary agent can spawn this agent in the background via `invoke_subagent`. |
| `model` | `"inherit"` | Model tier when invoked as a subagent (`"inherit"`, `"flash_lite"`, `"flash"`, or `"pro"`). |
| `tools` | All tools | Allowlist of built-in tools (`send_message` is always included). Omit file-edit and shell tools to create a read-only reviewer. |
| `commandExecutionPolicy` | `"sandbox"` | Auto-execution policy for shell commands (`"off"`, `"auto"`, `"eager"`, or `"sandbox"`). |
| `skills` | `[]` | Optional list of skill paths (such as `skills/deploy-service`) that this agent loads. |
| `inheritMcp` / `inheritCustomizations` | `true` | Controls whether the agent inherits workspace MCP servers (`inheritMcp`) and skills, rules, and hooks (`inheritCustomizations`). |

Tip

Once a plugin is installed, you can list its bundled agents from your terminal with `agy agents` and start a session directly with a bundled agent using `agy --agent <agent-name>`.

Bundled custom agents and subagents appear in the **Agents** tab on the plugin detail page:

![The Agents tab of the Dart and Flutter plugin detail view in the Antigravity App, listing the bundled flutter\_a11y\_agent custom agent](/assets/image/docs/plugins/plugin-agents-tab.png)

### Rules

[Rules](/docs/rules) define persistent coding standards or domain guardrails in `<plugin-root>/rules/`:

*   **`rules/AGENTS.md` (or `rules/GEMINI.md`)**: Loaded automatically as an **always-on** rule whenever the plugin is enabled (no YAML frontmatter required).
*   **Named rule files (`rules/<rule-name>.md`)**: Include YAML frontmatter with a `trigger` mode (`always_on`, `model_decision`, `glob`, or `manual`). For `glob` triggers, `globs` must be a **comma-separated string**:

```markdown
---
trigger: glob
globs: "**/*.tf, **/*.tfvars, infra/**/*.yaml"
description: Terraform and infrastructure naming conventions
---

- All Terraform resources must include `environment` and `owner` tags.
- Never use `0.0.0.0/0` in ingress security group rules without an
  explicit waiver comment.
```

| `trigger` value | Required fields | Behavior |
| --- | --- | --- |
| `always_on` | _(none)_ | Injected into every conversation session while the plugin is enabled. |
| `model_decision` | `description` | Loaded dynamically when the agent determines the rule’s `description` matches the current task. |
| `glob` | `globs` (String) | Activated automatically when files matching the comma-separated glob patterns are in context. |
| `manual` | _(none)_ | Activated only when explicitly referenced by the user with `@<rule-name>`. |

Bundled rules appear in the **Rules** tab on the plugin detail page:

![The Rules tab of the Dart and Flutter plugin detail view in the Antigravity App, listing the bundled flutter-hot-reload.md rule](/assets/image/docs/plugins/plugin-rules-tab.png)

### Lifecycle hooks

Define synchronous [lifecycle hooks](/docs/hooks) in `<plugin-root>/hooks.json`. Each top-level key in `hooks.json` is a named hook group mapping to lifecycle event arrays (`PreToolUse` and `PostToolUse` wrap handlers in `{ "matcher": "...", "hooks": [...] }`, whereas `SessionStart`, `PreInvocation`, `PostInvocation`, and `Stop` take a flat array of hook handler objects).

Command hooks run with their working directory (`cwd`) set to `<plugin-root>`, receive event context as JSON on `stdin`, and must exit with code **`0`** and write a JSON response object to `stdout` (for example, `{"decision": "deny", "reason": "..."}` in `PreToolUse` or `{"decision": "continue", "reason": "..."}` in `Stop`). Any non-zero exit code is logged as a hook execution error and ignored (failing open):

```json
{
  "policy-guard": {
    "enabled": true,
    "PreToolUse": [
      {
        "matcher": "run_command|edit_file",
        "hooks": [
          {
            "type": "command",
            "command": "node ./scripts/policy.mjs",
            "timeout": 10
          }
        ]
      }
    ],
    "Stop": [
      {
        "type": "command",
        "command": "node ./scripts/verify.mjs",
        "timeout": 15
      }
    ]
  }
}
```

| Event | Fires when | `"matcher"` target | Common `stdout` JSON response (exit `0`) |
| --- | --- | --- | --- |
| `SessionStart` | A new conversation is initialized | _(none — flat handler array)_ | Return `{"injectSteps": [{"userMessage": "..."}]}` to inject startup context. |
| `PreInvocation` | Before the model processes a user turn | _(none — flat handler array)_ | Return `{"injectSteps": [...]}` to attach dynamic context before model generation. |
| `PostInvocation` | After the model finishes its response turn | _(none — flat handler array)_ | Return `{"injectSteps": [...], "terminationBehavior": "force_continue"}` for post-turn checks. |
| `PreToolUse` | Before a tool executes | Tool name regex (`"run_command"`, `"edit_file|write_file"`, `"call_mcp_tool|mcp_.*"`) | Return `{"decision": "deny", "reason": "..."}` to block, `"ask"` / `"force_ask"` to prompt, or `"overwrite": {...}` to rewrite arguments. |
| `PostToolUse` | After a tool completes | Tool name regex | Receives the tool call and any error. In Antigravity App `v2.38.0` and later and Antigravity CLI `v1.5.22` and later, it also receives the tool output (`result`). Return `{}`, or return `{"overwriteResult": "..."}` (App `v2.38.0+`, CLI `v1.5.21+`) to replace the output the agent sees. |
| `Stop` | Before the agent loop finishes | _(none — flat handler array)_ | Return `{"decision": "continue", "reason": "..."}` to prevent completion and keep the agent running until checks pass, or `{}` to allow the stop. |

### Sidecars

Global plugins (`~/.gemini/config/plugins/<plugin-folder>/`) can bundle background sidecars in `sidecars/<sidecar-name>/sidecar.json` for the Antigravity App (workspace plugins in `.agents/plugins/` and the Antigravity CLI don’t run sidecars). Each bundled sidecar gets the ID `<plugin-name>/<sidecar-name>`, appears on the plugin’s **Automations** tab in the Antigravity App, and runs automatically while the plugin is enabled.

If a bundled `sidecar.json` sets `agent_permissions` (`workspace_uris` or `access_grants`) or declares `arguments`, the Antigravity App holds newly installed plugins as **Disabled** until the user reviews and enables them from **Plugins > Installed**. For the complete `sidecar.json` schema and permission review flow, see **[Sidecars in plugins](/docs/sidecars#sidecars-in-plugins)**.

* * *

## Agent plugins specification (1.0.0 and 1.1.0)

In addition to the native Antigravity plugin format, Antigravity supports portable plugins that follow the open [Agent Plugins specification](https://agent-plugins.org/specification) (`agent-plugins.org`). Use this format when you want to distribute a single plugin package across multiple compatible AI coding tools while keeping Antigravity-specific settings isolated in the `com.google.antigravity` namespace.

*   **Agent Plugins 1.0.0**: Supported in Antigravity App `v2.29.0` and later and Antigravity CLI `v1.5.9` and later.
*   **Agent Plugins 1.1.0** (adds portable `hooks.json`, including `UserPromptSubmit`): Supported in Antigravity App `v2.39.0` and later.

### Specification `$schema` URLs

Antigravity detects an Agent Plugins package from the `$schema` URL in `plugin.json`. Any `mcp.json` or `hooks.json` in the plugin must declare the matching release version. Plugins declaring an unsupported `agent-plugins.org` schema version are rejected and do not load.

| File | Agent Plugins 1.0.0 `$schema` | Agent Plugins 1.1.0 `$schema` |
| --- | --- | --- |
| `plugin.json` | `https://agent-plugins.org/schemas/1.0.0/plugin.schema.json` | `https://agent-plugins.org/schemas/1.1.0/plugin.schema.json` |
| `mcp.json` | `https://agent-plugins.org/schemas/1.0.0/mcp.schema.json` | `https://agent-plugins.org/schemas/1.1.0/mcp.schema.json` |
| `hooks.json` | _(Not supported in 1.0.0)_ | `https://agent-plugins.org/schemas/1.1.0/hooks.schema.json` |

```json
{
  "$schema": "https://agent-plugins.org/schemas/1.1.0/plugin.schema.json",
  "name": "acme-portable",
  "version": "1.0.0",
  "description": "Cross-client Acme Cloud plugin.",
  "extensions": {
    "com.google.antigravity": {}
  }
}
```

When a plugin declares an Agent Plugins `$schema`, skills load only from `skills/<skill-name>/SKILL.md` (the native `plugin.json` `skills` path list is ignored).

### Portable MCP servers (`mcp.json`) and Antigravity overlays

Agent Plugins packages declare MCP servers in `<plugin-root>/mcp.json` under `mcpServers`. Each server must specify a `type`:

| Transport (`type`) | Supported `mcp.json` fields |
| --- | --- |
| `"stdio"` | `type`, `command`, `args`, `env`, `cwd` |
| `"streamable-http"` | `type`, `url`, `headers` |

```json
{
  "$schema": "https://agent-plugins.org/schemas/1.1.0/mcp.schema.json",
  "mcpServers": {
    "acme-api": {
      "type": "streamable-http",
      "url": "https://mcp.acme.example.com/v1/mcp"
    },
    "acme-local": {
      "type": "stdio",
      "command": "node",
      "args": ["${PLUGIN_ROOT}/scripts/mcp-server.mjs"]
    }
  }
}
```

To configure Antigravity-specific MCP fields that `mcp.json` cannot express, add an overlay file at `<plugin-root>/com.google.antigravity/mcp_config.json` using the same server names as `mcp.json`. Antigravity merges these overlay fields onto the matching `mcp.json` servers:

| Overlay field | Purpose |
| --- | --- |
| `authProviderType` | Selects a built-in authentication provider type for the server. |
| `oauth` | Configures OAuth client metadata (such as `clientId`). |
| `tools`, `enabledTools`, `disabledTools` | Controls which tools from the server are exposed to the agent. |
| `timeoutSeconds` | Sets the per-call request timeout in seconds. |
| `disabled` | Disables the server by default when `true`. |

`mcp.json` remains authoritative for transport fields (`command`, `args`, `url`, and `headers`). Servers listed in `com.google.antigravity/mcp_config.json` that are not declared in `mcp.json` are ignored.

### Portable hooks (`hooks.json`, 1.1.0)

In Agent Plugins 1.1.0, `<plugin-root>/hooks.json` uses the portable [Agent Plugins hooks format](https://agent-plugins.org/plugin-authors/hooks) (`https://agent-plugins.org/schemas/1.1.0/hooks.schema.json`) with a top-level `hooks` object mapping event names to handler arrays. Each handler specifies a `command` (a bare executable name on `PATH` or a `./` path that resolves inside `<plugin-root>`), an optional `args` array, and an optional `extensions` object (ignored by Antigravity). `command` is executed directly rather than as a shell command string, with each `args` entry passed as a separate argument. Antigravity expands `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` only in `args` (not in `command`), exports `PLUGIN_ROOT` and `PLUGIN_DATA` in the environment, sets the working directory to `<plugin-root>`, and applies a `30`\-second timeout.

```json
{
  "$schema": "https://agent-plugins.org/schemas/1.1.0/hooks.schema.json",
  "hooks": {
    "UserPromptSubmit": [
      {
        "command": "node",
        "args": ["${PLUGIN_ROOT}/scripts/check-prompt.mjs"]
      }
    ],
    "PreToolUse": [
      {
        "command": "./scripts/guard-tool.sh"
      }
    ]
  }
}
```

Portable hooks use a `snake_case` JSON protocol on `stdin` and `stdout` and apply to all tools for tool events (there is no `matcher` field). `session_id` is always the root conversation ID, including for subagent tool calls. Return empty (or whitespace-only) output for no opinion, or a single JSON object matching one of the event’s result shapes below; unlike native hooks, `{}` is not a valid no-opinion output. Execution errors, non-zero exit codes, timeouts, or invalid JSON fail open (logged and ignored).

| Event | Key `stdin` fields | Supported `stdout` JSON (exit `0`) | Behavior |
| --- | --- | --- | --- |
| `SessionStart` | `hook_event_name`, `session_id`, `cwd` | `{"additional_context": "..."}` | Injects context before the first model call. Does not run for subagents or workflow workers. |
| `UserPromptSubmit` | `hook_event_name`, `session_id`, `cwd`, `prompt` | `{"additional_context": "..."}` or `{"decision": "deny", "reason": "..."}` | Runs before the user message reaches the agent. A denied prompt is never queued or added to the conversation. |
| `PreToolUse` | `hook_event_name`, `session_id`, `cwd`, `tool_use_id`, `tool_name`, `tool_input` | `{"decision": "allow"}` or `{"decision": "deny", "reason": "..."}` | `"allow"` defers to remaining hooks and permission checks; any `"deny"` blocks the tool call and returns every deny reason to the agent. |
| `PostToolUse` | `hook_event_name`, `session_id`, `cwd`, `tool_use_id`, `tool_name`, `tool_input`, `tool_result` | `{"additional_context": "..."}` | Appends context to the tool result shown to the agent (skipped if the tool failed or returned no text). |
| `Stop` | `hook_event_name`, `session_id`, `cwd`, `continuation_active` | `{"decision": "continue", "reason": "..."}` | Keeps the agent running with every returned reason. Runs only on normal completion for top-level conversations. |

Note

Antigravity does not currently send the specification’s optional `tool_profile` field on `PreToolUse` or `PostToolUse` events. Handlers receive the native `tool_name`, `tool_input`, and (for `PostToolUse`) `tool_result` fields.

### Validating portable plugin packages

`agy plugin validate` detects the 1.0.0 and 1.1.0 `$schema` in `plugin.json` and validates the plugin against the matching specification rules, including:

*   Checking `mcp.json` against the declared specification version and validating overlay fields in `com.google.antigravity/mcp_config.json`.
*   Validating 1.1.0 portable `hooks.json` files, including `UserPromptSubmit` handlers, command containment rules, invalid arguments, and warnings when a local `./` hook script path does not exist in the plugin.

* * *

## Plugin `auth.json` redirect allowlist

Plugins that declare credential providers in `<plugin-root>/auth.json` for sandboxed plugin CLIs can set `additionalAllowedUnauthenticatedHTTPHosts` on a provider entry when the API redirects downloads or asset requests to dynamic hosts (such as per-tenant storage or CDN subdomains) that cannot be listed in `domains`:

```json
{
  "providers": {
    "acme-storage": {
      "type": "oauth2",
      "domains": ["api.acme.example.com"],
      "clis": ["acme"],
      "additionalAllowedUnauthenticatedHTTPHosts": [
        "*.sharepoint.com",
        "downloads.acme-cdn.example.net"
      ]
    }
  }
}
```

| Rule | Behavior |
| --- | --- |
| **Supported host formats** | Bare ASCII hostnames (no scheme, port, path, whitespace, or userinfo) or a single leading `*.` subdomain wildcard with at least two domain labels after `*.` (for example, `"*.sharepoint.com"`). |
| **Public suffix restriction** | Wildcards cannot span a public suffix (for example, `"*.co.uk"` is rejected); specify a registered domain under the suffix instead. |
| **No credential forwarding** | Credentials are never injected or forwarded to hosts in `additionalAllowedUnauthenticatedHTTPHosts`. Only hosts in `domains` receive injected credentials. |
| **Sandbox scoping** | Widens network access only inside the sandbox of the plugin CLIs served by that provider. The main agent sandbox is unchanged, and hosts gated by other plugin CLIs remain denied. |

* * *

## Validating and publishing plugins

### Validate and test locally (`agy plugin validate`)

Before distributing a plugin or submitting it to the Marketplace, validate the plugin directory and test installing it locally. `agy plugin validate` reads your plugin with the same loader Antigravity uses and groups findings by severity:

*   **Error**: The loader skips the file or plugin, or the component cannot start or apply. Always exits non-zero.
*   **Warning**: The plugin loads, but a file or field is ignored, falls back to a default, or prevents Marketplace publishing (such as a non-kebab-case `name`, missing `version`, or invalid `logo` path). Exits `0` by default; pass `--strict` to fail on warnings as well.
*   **Note**: Informational details about how the plugin loads (such as MCP `variables` leaving the plugin disabled until configured, or a missing `logo` showing a generic icon). Never fails validation.

```bash
# Validate plugin.json, MCP servers, hooks, and component discovery
agy plugin validate ./my-plugin

# Fail on warnings as well as errors (recommended for standalone plugins)
agy plugin validate --strict ./my-plugin

# Print the validation report as machine-readable JSON
agy plugin validate --json ./my-plugin

# Install the local plugin folder into your profile
agy plugin install ./my-plugin

# Inspect discovered components in JSON format
agy plugin list --json
```

### Warnings in multi-tool repositories

#### Why these warnings appear

`agy plugin validate` emits warnings whenever a file in the plugin directory is ignored or shadowed by the Antigravity loader. In a single-tool repository, this helps catch accidental misconfigurations (for example, naming an MCP configuration `.mcp.json` instead of `mcp_config.json`, or placing a plugin rule at `AGENTS.md` instead of `rules/AGENTS.md`).

In a multi-tool repository that supports other AI coding tools or contributor documentation alongside Antigravity, having Antigravity ignore files meant for other tools is the intended behavior:

| File | Behavior in Antigravity |
| --- | --- |
| `.mcp.json` and `mcp.json` | `.mcp.json` is ignored by Antigravity and excluded when packaging the Marketplace bundle. `mcp.json` is ignored in native plugins (which load from `mcp_config.json`), and is loaded when `plugin.json` declares an [Agent Plugins specification](#agent-plugins-specification-100-and-110) `$schema`. |
| `plugin.json` (repository root) | Safely shadowed when `.antigravity-plugin/plugin.json` is present. `.antigravity-plugin/plugin.json` takes precedence at runtime and is promoted to the root `plugin.json` when the Marketplace bundle is built. |
| `AGENTS.md` (repository root) | Safely ignored at the repository root because Antigravity loads plugin rules only from `rules/` (such as `rules/AGENTS.md`). This keeps contributor documentation from being injected into end-user sessions as an active rule. |

Other tool-specific files that Antigravity does not load from a native plugin (such as a root `GEMINI.md`, `hooks/hooks.json`, or `commands/`) emit similar warnings and can remain in the repository when their Antigravity equivalents (`rules/`, `hooks.json`, and `skills/`) are configured at the plugin root.

#### Recommendations for CI

Neither `agy plugin install` nor the Antigravity Marketplace packaging pipeline blocks on `--strict` warnings for shadowed or other-tool files. For CI checks in a multi-tool repository, use one of the following options:

*   **Run `agy plugin validate` without `--strict`**: Fails (exits non-zero) on any validation error while permitting multi-tool warnings:
    
    ```bash
    agy plugin validate ./my-plugin
    ```
    
*   **Filter known multi-tool files with `--json`**: Keeps strict checks on all other warnings (such as a non-kebab-case `name`, missing `version`, or invalid `logo` path) while ignoring warnings on known multi-tool files (`.mcp.json`, `mcp.json`, `AGENTS.md`, and a shadowed root `plugin.json` when `.antigravity-plugin/plugin.json` is active):
    
    ```bash
    # Exit non-zero on any error, or any warning outside known multi-tool files
    agy plugin validate --json ./my-plugin | jq -e '
      .manifest as $manifest |
      [.findings[] | select(
        .severity == "error" or (
          .severity == "warning" and
          (.file != ".mcp.json" and .file != "mcp.json" and .file != "AGENTS.md") and
          (.file != "plugin.json" or $manifest == "plugin.json")
        )
      )] | length == 0
    '
    ```
    

### Pre-publish checklist and common pitfalls

Verify the following requirements before sharing or submitting your plugin:

| Check | Requirement and fix |
| --- | --- |
| **CLI validation** | `agy plugin validate ./my-plugin` exits with `0` errors. Pass `--strict` for standalone plugins, or filter expected other-tool warnings in [multi-tool repositories](#warnings-in-multi-tool-repositories). |
| **Plugin naming & branding** | `name` is lowercase `kebab-case` (`^[a-z0-9]+(-[a-z0-9]+)*$`), and `name` / `displayName` represent your product or service without leading with `"Antigravity"`, `"Gemini"`, `"Claude"`, or `"Cursor"`. |
| **Skill folder names** | Each `SKILL.md` frontmatter `name` matches its parent directory name (`skills/<name>/SKILL.md`). |
| **Rule `globs` format** | `globs` in `rules/<rule>.md` is a comma-separated string (`"**/*.tf, **/*.yaml"`), not a YAML array. |
| **MCP `variables` scope** | `variables` is declared inside `mcpServers.<server>.variables` in `mcp_config.json` (not at the root of `mcp_config.json`), and `PLUGIN_ROOT` / `PLUGIN_DATA` are not duplicated in `"env"`. |
| **Hooks structure & paths** | `<plugin-root>/hooks.json` wraps event arrays in a named hook object, uses relative script paths (`./scripts/...`) rather than `${PLUGIN_ROOT}`, and uses a flat handler array for `Stop`, `SessionStart`, `PreInvocation`, and `PostInvocation`. |
| **Bundled local logo & executables** | `logo` in `plugin.json` points to a bundled 1:1 square file inside the plugin (such as `"assets/logo.svg"`), and helper executables are placed under `scripts/` so they retain `0755` permissions in Marketplace bundles. |
| **OAuth redirect URIs & clients** | Hosted HTTPS MCP plugins using OAuth either support open [RFC 7591 Dynamic Client Registration](https://datatracker.ietf.org/doc/html/rfc7591) (accepting any `https://` redirect URI), allowlist both `https://antigravity.google/oauth-callback` (local) and `https://antigravity.google.com/oauth/callback` (Remote Agents), or provide a pre-registered OAuth client (never commit a plaintext `clientSecret` in `mcp_config.json`). |

### Publish to the Antigravity Marketplace

Once your plugin passes `agy plugin validate` (with zero errors and no unresolved warnings on Antigravity files) and includes a complete `plugin.json` (`name`, `displayName`, `description`, `version`, `logo`, `suggestedPrompts`, and `author`), `README.md`, and bundled logo asset, submit it through the [Antigravity Marketplace partner intake form](https://forms.gle/2EX5RFYPoJe1UgxR9).

### Share deep links to your plugin

Once your plugin is published in the Antigravity Marketplace, you can embed `antigravity://` deep links in your documentation, release notes, or GitHub `README.md` so signed-in users can jump directly to your plugin’s detail page in the Antigravity App:

| Destination | Deep link URL |
| --- | --- |
| **Partner plugin detail page** | `antigravity://customizations/marketplaces/antigravity-plugins-partners/plugins/<plugin-name>` |
| **Partner plugin (short link)** | `antigravity://plugin/<plugin-name>?marketplace=antigravity-plugins-partners` |
| **Google plugin detail page** | `antigravity://customizations/marketplaces/antigravity-plugins-official/plugins/<plugin-name>` |
| **Google plugin (short link)** | `antigravity://plugin/<plugin-name>` |
| **Marketplace skill detail page** | `antigravity://customizations/marketplaces/<marketplace>/skills/<skill-name>` |
| **Marketplace browse tab** | `antigravity://customizations/marketplaces` |

Replace `<plugin-name>` with the `name` field from your published `plugin.json` manifest. If a link names an unknown catalog entry, the Antigravity App safely falls back to the **Plugins > Marketplace** browse tab. Pair your deep link with a link to [Download Antigravity](/download) for new users and the matching CLI install command for terminal users:

```html
<!-- HTML link for partner documentation -->
<a href="antigravity://customizations/marketplaces/antigravity-plugins-partners/plugins/my-plugin">
  Open in Antigravity
</a>
```

```bash
# Install a published partner plugin from the Antigravity CLI
agy plugin install my-plugin@antigravity-plugins-partners

# Install a published Google plugin from the Antigravity CLI
agy plugin install my-plugin
```

You can also link to your plugin’s web card on the [Marketplace catalog](/docs/marketplace/?plugin=stripe#browse-marketplace-plugins) using `https://antigravity.google/docs/marketplace/?plugin=<plugin-name>#browse-marketplace-plugins`.

* * *

## Next steps

*   **[Plugins](/docs/plugins)**: Learn how to install, configure, and use plugins across the Antigravity App, Antigravity CLI, and Antigravity IDE.
*   **[Marketplace](/docs/marketplace)**: Browse and install curated Google and partner plugins from the Antigravity Marketplace.
*   **[Skills](/docs/skills)**, **[MCP](/docs/mcp)**, **[MCP Apps](/docs/mcp-apps)**, **[Custom subagents](/docs/subagents)**, **[Rules](/docs/rules)**, and **[Lifecycle hooks](/docs/hooks)**: Dive deeper into each individual customization component.