# Agent permissions

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web, IDE extensions (VS Code, Visual Studio, Eclipse, JetBrains, Android Studio, Zed), Antigravity IDE

Antigravity uses a unified fine-grained permission engine to evaluate sensitive tool operations across Deny, Ask, and Allow access lists. If you are using Antigravity with Gemini Enterprise, see [Admin controls and security](/docs/business/security#autonomous-tool-permissions-and-human-in-the-loop-controls).

Remote Agents

Remote Agents use separate global permission settings (**Settings** > **Permissions** > **Remote**, or `/config` > **Remote Agent** in the CLI), default to **Always proceed (Turbo)**, and don’t support the **Auto** permission preset yet. [Learn more](/docs/remote-agents#permissions-and-settings).

## Antigravity App

### Updated permission settings

Antigravity uses a robust, unified permission engine to secure your environment while enabling autonomous workflows. Every sensitive operation the agent performs is represented as a **permission resource** formatted as `action(target)`.

Permissions are evaluated across three distinct access lists:

*   **Deny**: The action is blocked immediately.
*   **Ask**: The agent pauses and prompts for your explicit approval before proceeding.
*   **Allow**: The action is allowed without prompting.

Note

**Precedence rule**: Conflicting rules are strictly evaluated in priority order: **Deny > Ask > Allow**. For example, if you configure `command(*)` in Ask and `command(git)` in Allow, the Ask rule takes precedence and prompts before every command.

#### Permission presets

The **permission preset** controls how agent actions are approved. Your configured allow, deny, and ask rules are layered on top of the preset and always take precedence:

| Preset | [Terminal sandbox](/docs/sandbox) | Terminal Commands | File Access | MCP & Web |
| --- | --- | --- | --- | --- |
| **Request Review** _(default)_ | Enabled when available | Allowed in sandbox; ask outside _(every command asks if no sandbox)_ | Workspace + temp dirs _(workspace only if no sandbox)_ | Ask |
| **Auto** | Enabled | Allowed in sandbox; checked automatically outside | Workspace, temp dirs, safe VCS repos, and non-replacing additions | Ask |
| **Turbo** | Disabled | Allowed (unrestricted) | Full filesystem | Allowed |

How the two sandboxed presets behave when an action reaches outside the sandbox:

*   **Request Review** _(default)_: Runs commands inside the isolated [Terminal sandbox](/docs/sandbox) (workspace and temp directories, **no network access**), and asks before commands that need network or host access unless covered by a `command(...)` allow rule. Without a sandbox (_“Every command requires approval.”_), every terminal command asks.
*   **Auto** (_“Automatically decide if commands run.”_): Runs commands in the sandbox by default and auto-evaluates commands outside it so safe, reversible ones proceed while risky or irreversible ones ask. Outside your project, it also approves safe edits in other VCS repos and non-replacing additions (new files, appends, pure insertions) on safe, non-hidden, non-system paths; overwriting non-VCS files or editing hidden/system/config paths (`.git`, `.vscode`, `hooks.json`, `mcp_config.json`) still asks.

See **[Agent settings](/docs/agent-settings)** for preset details and **[Workspace trust](/docs/workspace-trust)** for repository-level MCP servers, hooks, custom agents, and plugins.

Preset availability and `v2.39.0` consolidation

*   **Consolidated default (`v2.39.0+`)**: The separate **Default** and **Request Review** presets are merged into **Request Review** (earlier builds labeled the sandboxed preset **Default**).
*   **Auto availability**: Requires the [Terminal sandbox](/docs/sandbox)—available in `v2.23.0+` (macOS/Linux) and `v2.26.0+` (Windows) for personal accounts, `v2.30.0+` for [Google Cloud pay-as-you-go](/docs/gemini-api), and `v2.37.0+` when enabled in [Gemini Admin Console](/docs/workspace#configure-antigravity-settings) (shown as **Auto (Preview)** in `v2.29.0` and earlier).
*   **Gemini Enterprise**: Google Cloud console–managed accounts ([Admin controls](/docs/business/security)) configure individual file, terminal, and sandbox settings instead of bundled presets (no **Auto**).

#### Change your permission preset

You can set a preset for all projects, override it for a single project, or switch presets from the message box.

##### For all projects

To change the preset for all projects, open **Settings** > **Permissions** > **Permission Preset** (**This Computer** if remote agents are available to you):

![The Permission Preset list open under Global Permissions in Settings > General, with Default checked and the options Request Review, Default, Auto, and Turbo](/assets/image/docs/permissions-preset-settings.png)

_The checkmark marks your current global preset. Screenshot shows the menu prior to `v2.39.0`, before the separate **Default** row was consolidated into **Request Review**._

##### For a single project

To override the global preset for a single project, change the project’s preset under **Settings** > **Projects**. New projects default to **Inherit Global**, which follows your global preset.

##### From the message box

In `v2.23.0+`, you can also choose a preset from the permissions picker in the message box:

![The permissions picker open above the message box, with Default checked and the options Request Review, Default, Auto, and Turbo](/assets/image/docs/permissions-composer-picker.png)

_Screenshot shows the picker prior to `v2.39.0`, before the separate **Default** row was consolidated into **Request Review**._

Picking a preset from the message box applies to the **active conversation** (or the next conversation started from the home screen) without changing your global or project default. The picker marks your configured default with **From settings** and switches its header to **This Conversation** while overridden. To return the conversation to your configured default, select the preset marked **From settings**.

#### Supported actions and matching rules

The following table lists the supported permission actions, their target formats, and their default behavior:

| Action | Target Format | Default Fallback |
| --- | --- | --- |
| `read_file` | `read_file(/path)`, `read_file(dir)`, or `read_file(*)` | **Ask** (Allowed in workspace) |
| `write_file` | `write_file(/path)` or `write_file(*)` | **Ask** (Allowed in workspace) |
| `read_url` | `read_url(domain)` or `read_url(*)` | **Ask** |
| `execute_url` | `execute_url(domain)` or `execute_url(*)` | **Ask** |
| `download_url` | `download_url(domain)` or `download_url(*)` | **Ask** |
| `command` | `command(prefix)`, `command(regex:pattern)`, or `command(*)` | **Ask** (Allowed in sandbox under Request Review and Auto when the sandbox is available) |
| `mcp` | `mcp(server/tool)`, `mcp(server/*)`, or `mcp(*)` | **Ask** |

Each action matches its target as follows:

*   **`read_file`**: Matches absolute paths or paths relative to project workspace roots (when the [terminal sandbox](/docs/sandbox) is enabled, use absolute paths or `*` in `allow` and `deny` rules). Grants recursive read access to all contained files and folders. Using `read_file(*)` matches all files on the system.
*   **`write_file`**: Same as `read_file`. Implicitly grants `read_file` for the exact same target path.
*   **`read_url`**: Matches hostnames and subdomains (for example, `google.com` covers `mail.google.com`). Ignores URL path segments. Using `read_url(*)` matches any domain.
*   **`execute_url`**: Covers the [browser subagent](/docs/browser) opening or redirecting to a page on a domain. Matches hostnames and regular subdomains and ignores URL path segments, while isolating `localhost` by `:port` (for example, `localhost:3000` is separate from `localhost:8080`) and requiring explicit rules for sensitive Google subdomains (such as `mail.google.com`, `docs.google.com`, `drive.google.com`, and `console.cloud.google.com`). A `read_url` grant doesn’t cover it.
*   **`download_url`**: Covers the built-in browser agent in the Antigravity App downloading files from a domain (configurable under **Browser Actuation Rules** in `v2.30.0+`, with interactive download prompts in `v2.31.0+`). Uses the same domain, `localhost:port`, and sensitive Google subdomain matching rules as `execute_url` (`data:` and `blob:` downloads always ask once, and executable or active-markup file types are blocked). Refer to [Browser use permissions and safety guardrails](/docs/browser#permissions-and-safety-guardrails).
*   **`command`**: Matches by exact word or token prefix literally by default on POSIX shells. To match by regular expression, start the target with the `regex:` prefix (each whitespace-separated token is evaluated as an anchored regular expression `^(?:pattern)$`, for example, `command(regex:npm run (build.*))`). Covers execution both inside and outside the sandbox.
*   **`mcp`**: Matches exact MCP tools or all tools on a specified server (applies equally to local and remote MCP servers). Using `mcp(*)` matches any tool.

Note

**Global wildcard syntax (`*`)**: Across all supported action types (such as `read_file(*)`, `command(*)`, and `mcp(*)`), passing the global wildcard `*` matches all targets within that entire action namespace.

##### When commands require an exact match

Antigravity disables prefix matching—and requires a **character-for-character** match (or a full-line `regex:` rule such as `command(regex:git( .*)?)`) or falls back to **Ask**—whenever a command uses constructs that can hide arbitrary execution or cannot be cleanly parsed:

| Category | Triggers requiring an exact match |
| --- | --- |
| **Shell expansions and redirects** | Command/process substitution (`$(...)`, backticks, `<(...)`), arithmetic (`$((...))`), brace expansion (`{a,b}`), non-literal command names, and network or file-descriptor redirections. |
| **Subcommand-executing flags** | Developer-tool flags that run nested commands, such as `git -c core.pager=<cmd>` or `tar --to-command`. |
| **Execution-hijacking env vars (POSIX)** | Setting or exporting `PATH`, `HOME`, `LD_*`, `DYLD_*`, `BASH_ENV`, `GIT_CONFIG*`, `GIT_SSH_COMMAND`, `GIT_EXTERNAL_DIFF`, `NODE_OPTIONS`, `PYTHONPATH`, or `LESSOPEN` directly or through wrappers such as `env`. |
| **Windows shells (`v2.33.0+`)** | All commands in `PowerShell`, `pwsh`, and Command Prompt (due to differing quoting and chaining rules). |

Standard shell composition still prefix-matches normally: pipelines, `&&`/`||`/`;` chains, quoted literals, benign env assignments, plain `$VAR` arguments, simple file redirects, and transparent wrappers (`timeout`, `nohup`, `nice`, `env` without hijacking vars). For example, with `command(git)` allowed, `git status && git log` runs automatically while `git log $(whoami)` or `GIT_SSH_COMMAND=/tmp/script.sh git fetch` prompts.

##### Understanding read\_url and execute\_url across the platform

| Surface / capability | Permission checked |
| --- | --- |
| **Web page reading** | Checks `read_url` grants when fetching web page Markdown for research. |
| **Browser subagent** | Checks `execute_url` and `download_url` grants, not `read_url` (every file upload asks once, even in **Turbo**). See [Browser use](/docs/browser#permissions-and-safety-guardrails) and [Allowlist and denylist](/docs/ide/allowlist-denylist). |
| **Terminal sandboxing** | Compiles `read_url` domains into the sandbox outbound network allowlist so commands such as `curl` or `npm` can reach authorized hosts. |

##### Cross-platform command and path matching

Antigravity ensures your permission rules work consistently whether you’re developing on macOS, Linux, or Windows. On macOS and Linux, paths use standard forward slashes (`/`). On Windows, Antigravity automatically normalizes paths prior to rule evaluation by stripping drive letters (for example, `C:`) and converting all backslashes (`\`) to forward slashes (`/`).

#### Implicit permission rules

Antigravity applies the following implicit permission rules:

*   **Write implies read**: Allowing `write_file` on a path automatically grants `read_file` on that path.
*   **Deny read implies deny write**: Denying `read_file` on a path immediately blocks `write_file` on that path.

#### Interactive permission prompts

When the agent encounters an operation requiring approval (**Ask** mode), an interactive card appears in your editor. Before clicking **Allow** for file, URL, or MCP permissions, you can directly edit the target string in the prompt card to expand the granted scope (for example, broadening a single file request like `/project/file.txt` to the parent directory `/project`). Antigravity validates that your edited target safely covers the operation and applies the expanded grant for the remainder of the turn, preventing repeated prompts for related operations. _(Note: Scope editing isn’t supported for terminal commands)._

#### Terminal commands and the sandbox

When the [Terminal sandbox](/docs/sandbox) is available under the **Request Review** and **Auto** presets, the agent runs terminal commands inside an isolated sandbox, which by default has access only to your workspace and system temp directories, and no network access. Commands can run without manual approval in the sandbox, and your permission grants can further shape what the sandbox can reach:

*   Paths granted under `read_file` dynamically populate the sandbox’s read-only filesystem allowlist.
*   Paths granted under `write_file` dynamically populate the sandbox’s read-write filesystem allowlist.
*   Domains granted under `read_url` define outbound network access policies.

Because some commands cannot run in the sandbox—for example, those requiring network access—the agent can still choose to run commands outside the sandbox:

*   **Request Review** _(default)_: Commands outside the sandbox prompt for your approval unless already allowed or denied by a `command` rule. On hosts without a terminal sandbox, every command requires approval.
*   **Auto**: Antigravity automatically evaluates commands that need to run outside the sandbox so safe, reversible commands proceed without prompting, while risky or irreversible commands still require approval.

#### Plugin permissions and trusted CLIs

Antigravity scopes plugin permissions to avoid unnecessary prompts while isolating plugin credentials:

*   **Marketplace plugin upgrades**: Upgrading an installed Marketplace plugin only re-prompts for setup or permission review if the updated version adds or modifies `hooks.json`, declares additional MCP server environment variables, or changes declared sidecar permissions (arguments, argument types or defaults, workspaces, or access grants).
*   **Pinned trusted CLIs for personal Google Accounts**: On macOS, Linux, and Windows (`v2.38.0+`) with the terminal sandbox enabled, authenticated plugins—including Google Workspace plugins—run their pinned, digest-verified CLIs as **trusted CLIs**. Each trusted CLI runs in its own isolated sandbox with access only to that plugin’s credentials, while the main terminal sandbox is denied direct access to those credentials and provider domains. If a pinned binary is missing or fails its digest check, Antigravity withholds its credentials and hosts. Granular permission rules control the operations these trusted CLIs perform.

#### Default system behaviors and guardrails

When an action isn’t explicitly listed in your Allow, Deny, or Ask lists, Antigravity falls back to these defaults:

| Area | Default behavior |
| --- | --- |
| **Commands** | Under **Request Review**, commands run in the sandbox when available and ask outside it (or ask for every command without a sandbox). Under **Auto**, safe commands outside the sandbox proceed while risky or irreversible commands ask. |
| **Workspace files** | Reading and writing inside your project directory is allowed. Non-workspace files ask, except under **Auto**, which approves safe edits in other VCS repos and non-replacing additions on safe, non-hidden, non-system paths. |
| **Web browsing** | `read_url` and `execute_url` default to **Ask** until allowed. |
| **MCP tools** | Unconfigured MCP tool calls default to **Ask**. |

Note

Explicit rules always take precedence over defaults. An Ask rule such as `command(rm)` prompts for approval even when the command would otherwise run without prompting in the sandbox.

#### Configuration examples

The following examples show rules for the **Allow list**, which defines actions that run without prompting:

```text
command(git)                             # Standard git commands
command(regex:npm run (build|lint|test)) # Allow safe npm scripts using regex
command(git push)                        # Allow git push, inside or outside the sandbox
read_file(/var/log/app)                  # Read external log paths
write_file(/tmp/build-output)            # Write to external build directory
read_url(google.com)                     # Fetch Google subdomains
mcp(linter/*)                            # Run linter MCP tools
```

The following examples show rules for the **Deny list**, which defines actions that are permanently blocked:

```text
command(rm -rf)                    # Block destructive deletions
command(regex:curl .*)             # Block unvetted curl downloads
command(sudo)                      # Block sudo privileges
read_file(/home/user/.aws)         # Block AWS credentials
write_file(/home/user/.ssh)        # Safeguard SSH keys
```

The following examples show rules for the **Ask list**, which defines actions that pause for manual confirmation:

```text
command(*)                         # Prompt all commands
execute_url(aws.amazon.com)        # Prompt before opening AWS pages
mcp(sql/execute_mutation)          # Prompt modifying SQL queries
```

### Previous permission settings

Note

Business and enterprise accounts use the permission system described in this section.

Antigravity uses a robust, unified permission engine to secure your environment while enabling autonomous workflows. Every sensitive operation the agent performs is represented as a **permission resource** formatted as `action(target)`.

Permissions are evaluated across three distinct access lists:

*   **Deny**: The action is blocked immediately.
*   **Ask**: The agent pauses and prompts for your explicit approval before proceeding.
*   **Allow**: The action is allowed without prompting.

Note

**Precedence rule**: Conflicting rules are strictly evaluated in priority order: **Deny > Ask > Allow**. For example, if you configure `command(*)` in Ask and `command(git)` in Allow, the Ask rule takes precedence and prompts before every command.

#### Supported actions and matching rules

The following table lists the supported permission actions in the previous permission settings, their target formats, and their default behavior:

| Action | Target Format | Default Fallback |
| --- | --- | --- |
| `read_file` | `read_file(/path)`, `read_file(dir)`, or `read_file(*)` | **Ask** (Allowed in workspace) |
| `write_file` | `write_file(/path)` or `write_file(*)` | **Ask** (Allowed in workspace) |
| `read_url` | `read_url(domain)` or `read_url(*)` | **Ask** |
| `execute_url` | `execute_url(domain)` or `execute_url(*)` | **Ask** |
| `download_url` | `download_url(domain)` or `download_url(*)` | **Ask** |
| `command` | `command(prefix)`, `command(regex:pattern)`, or `command(*)` | **Ask** |
| `unsandboxed` | `unsandboxed(prefix)`, `unsandboxed(regex:pattern)`, or `unsandboxed(*)` | **Ask** |
| `mcp` | `mcp(server/tool)`, `mcp(server/*)`, or `mcp(*)` | **Ask** |

Each action matches its target as follows:

*   **`read_file`**: Matches absolute paths or paths relative to project workspace roots (when the [terminal sandbox](/docs/sandbox) is enabled, use absolute paths or `*` in `allow` and `deny` rules). Grants recursive read access to all contained files and folders. Using `read_file(*)` matches all files on the system.
*   **`write_file`**: Same as `read_file`. Implicitly grants `read_file` for the exact same target path.
*   **`read_url`**: Matches hostnames and subdomains (for example, `google.com` covers `mail.google.com`). Ignores URL path segments. Using `read_url(*)` matches any domain.
*   **`execute_url`**: Covers the [browser subagent](/docs/browser) opening or redirecting to a page on a domain. Matches hostnames and regular subdomains and ignores URL path segments, while isolating `localhost` by `:port` (for example, `localhost:3000` is separate from `localhost:8080`) and requiring explicit rules for sensitive Google subdomains (such as `mail.google.com`, `docs.google.com`, `drive.google.com`, and `console.cloud.google.com`). A `read_url` grant doesn’t cover it.
*   **`download_url`**: Covers the built-in browser agent in the Antigravity App downloading files from a domain (configurable under **Browser Actuation Rules** in `v2.30.0+`, with interactive download prompts in `v2.31.0+`). Uses the same domain, `localhost:port`, and sensitive Google subdomain matching rules as `execute_url` (`data:` and `blob:` downloads always ask once, and executable or active-markup file types are blocked). Refer to [Browser use permissions and safety guardrails](/docs/browser#permissions-and-safety-guardrails).
*   **`command`**: Matches by exact word or token prefix literally by default on POSIX shells. To match by regular expression, start the target with the `regex:` prefix (each whitespace-separated token is evaluated as an anchored regular expression `^(?:pattern)$`, for example, `command(regex:npm run (build.*))`).
*   **`unsandboxed`**: Matches command prefixes word-by-word literally by default on POSIX shells (or with `regex:`). Commands matching this grant execute outside container isolation when terminal sandboxing is enabled.
*   **`mcp`**: Matches exact MCP tools or all tools on a specified server (applies equally to local and remote MCP servers). Using `mcp(*)` matches any tool.

Note

**Global wildcard syntax (`*`)**: Across all supported action types (such as `read_file(*)`, `command(*)`, and `mcp(*)`), passing the global wildcard `*` matches all targets within that entire action namespace.

##### When commands require an exact match

Certain shell constructs can hide arbitrary command execution behind an otherwise benign prefix, such as command or process substitution (`$(...)`, backticks, `<(...)`), arithmetic contexts (`$((...))`), brace expansion (`{a,b}`), non-literal command names, network or file descriptor redirections, developer-tool flags that execute subcommands (such as `git -c core.pager=<cmd>` or `tar --to-command`), and commands on POSIX shells that set or export execution-hijacking environment variables (such as `PATH`, `HOME`, `LD_*`, `DYLD_*`, `BASH_ENV`, `GIT_CONFIG*`, `GIT_SSH_COMMAND`, `GIT_EXTERNAL_DIFF`, `NODE_OPTIONS`, `PYTHONPATH`, or `LESSOPEN`) directly or through wrappers such as `env`. All commands executed in Windows shells (`PowerShell`, `pwsh`, and Command Prompt) also require an exact match (`v2.33.0+`), because their quoting and statement-chaining rules differ from POSIX shells. When Antigravity detects any of these, it disables prefix matching for the entire command line: the command runs without prompting only if a rule matches the full line **character-for-character** (or across the full raw line for `regex:` rules, such as `command(regex:git( .*)?)`), and otherwise falls back to **Ask**.

Standard shell composition still prefix-matches normally: pipelines, `&&`/`||`/`;` chains, quoted literals, benign environment variable assignments, plain `$VAR` arguments, simple file redirects, and transparent wrappers (`timeout`, `nohup`, `nice`, `env`, whose inner command is evaluated on its own unless it sets an execution-hijacking variable). For example, with `command(git)` in your Allow list, `git status && git log` runs without prompting, while `git log $(whoami)` or `GIT_SSH_COMMAND=/tmp/script.sh git fetch` prompts for approval.

##### Understanding read\_url and execute\_url across the platform

Antigravity checks `read_url` and `execute_url` in three areas:

1.  **Web page reading**: When the agent fetches web page Markdown for research, it checks your `read_url` grants.
2.  **Browser subagent**: When the browser subagent opens a page or triggers a file download, it checks your `execute_url` and `download_url` grants for that domain, not `read_url` (and every file upload requires one-time approval, even in **Turbo**). For details, refer to [Browser use](/docs/browser#permissions-and-safety-guardrails) and [Allowlist and denylist](/docs/ide/allowlist-denylist).
3.  **Terminal sandboxing**: In sandbox mode, any domain granted under `read_url` is compiled directly into the container’s outbound network allowlist (`AllowedDomains`), permitting commands like `curl` or `npm` to connect to authorized hosts.

##### Cross-platform command and path matching

Antigravity ensures your permission rules work consistently whether you’re developing on macOS, Linux, or Windows. On macOS and Linux, paths use standard forward slashes (`/`). On Windows, Antigravity automatically normalizes paths prior to rule evaluation by stripping drive letters (for example, `C:`) and converting all backslashes (`\`) to forward slashes (`/`).

#### Implicit permission rules

Antigravity applies the following implicit permission rules:

*   **Write implies read**: Allowing `write_file` on a path automatically grants `read_file` on that path.
*   **Deny read implies deny write**: Denying `read_file` on a path immediately blocks `write_file` on that path.

#### Interactive permission prompts

When the agent encounters an operation requiring approval (**Ask** mode), an interactive card appears in your editor. Before clicking **Allow** for file, URL, or MCP permissions, you can directly edit the target string in the prompt card to expand the granted scope (for example, broadening a single file request like `/project/file.txt` to the parent directory `/project`). Antigravity validates that your edited target safely covers the operation and applies the expanded grant for the remainder of the turn, preventing repeated prompts for related operations. _(Note: Scope editing isn’t supported for terminal commands)._

#### Terminal sandboxing (preview)

Permission grants also apply to commands when the sandbox is enabled:

*   Paths granted under `read_file` dynamically populate the sandbox’s read-only filesystem allowlist.
*   Paths granted under `write_file` dynamically populate the sandbox’s read-write filesystem allowlist.
*   Domains granted under `read_url` define outbound network access policies.

Note

Refer to **[Terminal sandbox](/docs/sandbox)** for architecture, preset configurations, and security details.

#### Default system behaviors and guardrails

When an action isn’t explicitly listed in your Allow, Deny, or Ask lists, Antigravity falls back to secure system defaults:

1.  **Commands default to Ask**: Unconfigured terminal commands (`command` and `unsandboxed`) require manual approval unless configured to run without prompting in your settings.
2.  **Workspace files**: Reading and writing files inside your active project directory is allowed without prompting, while non-workspace files require approval.
3.  **Web browsing defaults to Ask**: Actions for `read_url` and `execute_url` default to **Ask**. Before the agent reads or opens a web page, it pauses and prompts for your explicit approval unless an allow rule is configured.
4.  **MCP tools default to Ask**: Unconfigured MCP tool calls prompt for approval.

Note

Explicit rules always take precedence over defaults.

#### Configuration examples

The following examples show rules for the **Allow list**, which defines actions that run without prompting:

```text
command(git)                             # Standard git commands
command(regex:npm run (build|lint|test)) # Allow safe npm scripts using regex
unsandboxed(git push)                    # Allow git push outside sandbox
read_file(/var/log/app)                  # Read external log paths
write_file(/tmp/build-output)            # Write to external build directory
read_url(google.com)                     # Fetch Google subdomains
mcp(linter/*)                            # Run linter MCP tools
```

The following examples show rules for the **Deny list**, which defines actions that are permanently blocked:

```text
command(rm -rf)                    # Block destructive deletions
command(regex:curl .*)             # Block unvetted curl downloads
command(sudo)                      # Block sudo privileges
read_file(/home/user/.aws)         # Block AWS credentials
write_file(/home/user/.ssh)        # Safeguard SSH keys
```

The following examples show rules for the **Ask list**, which defines actions that pause for manual confirmation:

```text
command(*)                         # Prompt all commands
execute_url(aws.amazon.com)        # Prompt before opening AWS pages
mcp(sql/execute_mutation)          # Prompt modifying SQL queries
```

## Antigravity Mobile

### Interactive approvals on Android and iOS

Antigravity Mobile enforces the same permission boundaries as Remote Agents or your paired Remote Control workstation, surfacing pending decisions as native approval cards and **Needs you** push notifications:

![Antigravity Mobile Home dashboard triage on iOS and Android showing Needs you pending approvals and live runs across Remote and paired computers](/assets/image/product/antigravity-mobile/dashboard-needs-you.jpg)

*   **Action-scoped approvals**: Approve or deny terminal commands, file access, tool calls, and external browser URLs using **Allow** (or **Allow once**), **Allow for this conversation**, and **Always allow** (iOS and iPadOS) / **Allow always** (Android) where offered for that action (with explicit confirmation before persisting a saved rule), or select **Deny** or **Deny with instructions…**.
*   **Clarifying questions**: Answer structured multi-choice or free-text agent questions directly inside the thread—or from the Android notification shade after unlocking your device.
*   **Lock-screen privacy**: Sensitive approval payloads, commands, and repository names are automatically redacted on locked screens until you unlock your phone or iPad.
*   **Configuring presets and rules**: Choose **Request Review** (iOS and iPadOS) / **Request review** (Android; runs sandboxed commands automatically and asks before sensitive actions, or asks before every command when unsandboxed) or **Turbo** (runs all commands without asking)—plus **Auto** on paired Remote Control hosts where sandboxed Auto is supported—per conversation in the mobile composer (with your inherited default badged **From settings**), or set your default **Remote** preset under **Settings > Permissions** (new **Remote** conversations default to **Turbo**; Remote Control sessions inherit your paired host’s default). Manage explicit `allow`, `ask`, and `deny` rule lists in the desktop **Antigravity App** or **Antigravity CLI** (`settings.json`).

See [Mobile workflows and UI](/docs/mobile/workflows/) for more on mobile approvals and notification channels.

## Antigravity CLI

### CLI fine-grained permissions

To secure your workstation while enabling autonomous workflows, Antigravity CLI integrates a robust **fine-grained permissions engine**. These rules also apply to ACP-based IDE integrations (JetBrains IDEs, Android Studio, Zed, and custom [`agy acp`](/docs/ide/extensions/acp) clients). Every sensitive operation the agent performs is represented as a **permission resource** formatted as `action(target)`.

Permissions are evaluated across three distinct access lists configured inside your global settings (`~/.gemini/antigravity-cli/settings.json`):

*   **`deny`**: The action is blocked immediately.
*   **`ask`**: The agent pauses and prompts for your explicit approval before proceeding.
*   **`allow`**: The action is auto-approved without prompting.

Note

**Precedence rule**: Conflicting rules are strictly evaluated in priority order: **Deny > Ask > Allow**. For example, if you configure `command(*)` in your `ask` list and `command(git)` in your `allow` list, the `ask` rule takes precedence and prompts before every command.

### Supported CLI actions and matching rules

Fine-grained permissions follow a standard schema pattern:

```text
action(target)
```

The supported actions, target format specifications, and default fallbacks are listed in the following table:

| Action | Target Format | Default Fallback |
| --- | --- | --- |
| **`read_file`** | `read_file(/path)`, `read_file(dir)`, or `read_file(*)` | **Ask** (Auto-allowed in workspace, and outside workspace in `auto` mode in `v1.5.14+`) |
| **`write_file`** | `write_file(/path)` or `write_file(*)` | **Ask** (Auto-allowed in workspace) |
| **`read_url`** | `read_url(domain)` or `read_url(*)` | **Ask** |
| **`execute_url`** | `execute_url(domain)` or `execute_url(*)` | **Ask** |
| **`command`** | `command(prefix)`, `command(regex:pattern)`, or `command(*)` | **Ask** |
| **`unsandboxed`** | `unsandboxed(prefix)`, `unsandboxed(regex:pattern)`, or `unsandboxed(*)` | **Ask** |
| **`mcp`** | `mcp(server/tool)`, `mcp(server/*)`, or `mcp(*)` | **Ask** |

The matching algorithm for each action is as follows:

*   **`read_file`**: Matches absolute paths or paths relative to workspace roots (when the [terminal sandbox](/docs/sandbox) is enabled, use absolute paths or `*` in `allow` and `deny` rules). Grants recursive read access to all contained files and folders. `read_file(*)` matches all files on the system.
*   **`write_file`**: Same as `read_file`. Implicitly grants `read_file` for the exact same target path.
*   **`read_url`**: Matches hostnames and subdomains (for example, `google.com` covers `mail.google.com`). Ignores URL path segments. `read_url(*)` matches any domain.
*   **`execute_url`**: Covers the browser subagent opening a page on a domain, for example when it navigates to a URL or opens a new page. Matches hostnames and subdomains and ignores URL path segments. A `read_url` grant doesn’t cover it.
*   **`command`**: Matches command prefixes word-by-word literally by default on POSIX shells. If you want to use a regular expression, add the `regex:` prefix (for example, `command(regex:npm run (build|lint|test))`). Covers the command whether it runs inside or outside the terminal sandbox.
*   **`unsandboxed`**: Business and enterprise accounts only. Other accounts ignore `unsandboxed` rules and show a warning; use `command` instead. Matches command prefixes word-by-word literally by default on POSIX shells (or with `regex:`). Commands matching this grant execute outside container isolation when terminal sandboxing is enabled.
*   **`mcp`**: Matches exact MCP tools or all tools on a specified server (applies to local and remote MCP servers). `mcp(*)` matches any tool.

#### CLI global wildcard syntax

Across all supported action types, passing the global wildcard `*` (such as `read_file(*)`, `command(*)`, and `mcp(*)`) matches all targets within that entire action namespace.

#### CLI implicit permission rules

Antigravity CLI applies the following implicit permission rules:

*   **Write implies read**: Allowing `write_file` on a path automatically grants `read_file` on that path.
*   **Deny read implies deny write**: Denying `read_file` on a path immediately blocks `write_file` on that path.

#### CLI cross-platform path normalization

Antigravity ensures your permission rules work consistently whether you’re developing on macOS, Linux, or Windows. On macOS and Linux, paths use standard forward slashes (`/`). On Windows, Antigravity automatically normalizes paths prior to rule evaluation by stripping drive letters (for example, `C:`) and converting all backslashes (`\`) to forward slashes (`/`).

#### CLI cross-platform command matching

On POSIX shells, prefix allow rules require a full-line exact match whenever a command sets or exports execution-hijacking environment variables (such as `PATH`, `HOME`, `LD_*`, `DYLD_*`, `BASH_ENV`, `GIT_CONFIG*`, `GIT_SSH_COMMAND`, `GIT_EXTERNAL_DIFF`, `NODE_OPTIONS`, `PYTHONPATH`, or `LESSOPEN`) directly or through wrappers such as `env`, while benign variable assignments continue to prefix-match normally.

On Windows shells (`PowerShell`, `pwsh`, and Command Prompt), all commands require a full-line exact match by default (`v1.5.8+`), because their quoting and statement-chaining rules differ from POSIX shells. To match a command and its subcommands on Windows, use the `regex:` prefix across the full command line (for example, `command(regex:git( .*)?)` to allow `git` and any `git` subcommand).

* * *

### Default CLI system behaviors and guardrails

When an action isn’t explicitly listed in your `allow`, `deny`, or `ask` lists, the system falls back to secure system defaults:

1.  **Workspaces are auto-allowed**: In standard operation, reading and writing files inside your active project directory is automatically allowed (and approved without interactive diff prompts in `auto` and `accept-edits` modes).
2.  **Commands run in the sandbox in `auto` mode**: When `auto` mode is active, commands run inside the [Terminal sandbox](/docs/sandbox) without prompting, and commands that need to run outside the sandbox are evaluated automatically so only risky or irreversible actions pause for approval.
3.  **Web browsing defaults to Ask**: Actions for `read_url` and `execute_url` default to **Ask**. Before the agent reads or opens a web page, it pauses and prompts for your approval unless an allow rule is configured.
4.  **Other unconfigured actions default to Ask**: Unconfigured `mcp` tools, non-workspace file writes (and non-workspace file reads outside `auto` mode in `v1.5.14+`), and commands outside `auto` mode default to **Ask**, subject to your active execution mode and `toolPermission` setting.

### Execution modes and the terminal sandbox

Your fine-grained `allow`, `ask`, and `deny` rules always take precedence (`Deny > Ask > Allow`). For operations not covered by an explicit rule, Antigravity CLI evaluates your active [execution mode](/docs/cli/modes) (`--mode` or `agentMode` in `settings.json`) and `toolPermission` policy:

| Mode or setting | Behavior |
| --- | --- |
| **`auto` mode** (`--mode=auto`, default where available in `v1.5.7+`) | Auto-approves workspace edits, outside-workspace reads (`v1.5.14+`), safe edits in other VCS repos, and non-replacing additions on safe, non-hidden, non-system paths. Overwriting non-VCS files, touching hidden/protected paths (`.git`, `hooks.json`, `mcp_config.json`), accessing other projects’ conversations, or triggering org review policies still asks. Runs commands in the [Terminal sandbox](/docs/sandbox) and auto-evaluates commands outside it (status bar shows `auto`; prompt reads `Auto mode: edits & safe commands auto-approved (shift+tab to cycle)`). |
| **`accept-edits` mode** (`--mode=accept-edits`) | Auto-approves workspace file edits and creations; evaluates shell commands against `toolPermission` and fine-grained rules. |
| **`default` mode** (`agentMode: ""` or `default` in `/config`) | Prompts for interactive diff review before editing/creating files; evaluates shell commands against `toolPermission` (`request-review` by default). |
| **`toolPermission` overrides** | `strict` and `always-proceed` (`--dangerously-skip-permissions`) override `auto` mode. Outside `auto`, `proceed-in-sandbox` runs sandboxed commands without prompting and asks outside the sandbox (behaves like `request-review` when no sandbox is available in `v1.4.4+`; see [Terminal sandbox](/docs/sandbox)). |

Refer to **[Choose an execution mode](/docs/cli/modes)** for details on switching modes with Shift + Tab, `--mode`, or `/config`.

Note

Since `v1.5.7`, the CLI starts in `auto` mode where `auto` mode is available, and in `default` mode (`request-review`) otherwise, unless you choose another mode. `auto` mode is available when the terminal sandbox is available (`v1.3.5+` on **macOS and Linux** and `v1.4.4+` on **Windows** for individual accounts, and `v1.5.6+` for [Google Cloud project pay-as-you-go](/docs/gemini-api); it isn’t available on organization-managed [Google Workspace](/docs/workspace) or [Gemini Enterprise](/docs/business/security) accounts yet).

* * *

### Interactive CLI permission prompts

When the agent encounters an operation requiring approval (**Ask** mode), an interactive prompt card appears in your TUI.

Before confirming **Allow** for file, URL, or MCP permissions, you can directly edit the target string in the prompt card to expand the granted scope (for example, broadening a single file request like `/project/file.txt` to the parent directory `/project`). The CLI validates that your edited target safely covers the operation and applies the expanded grant for the remainder of the turn, preventing repeated prompts for related operations. _(Note: Scope editing isn’t supported for terminal commands)._

* * *

### CLI configuration examples

Add these rules to your `~/.gemini/antigravity-cli/settings.json` file:

```json
{
    "permissions": {
        "allow": [
            "command(git)",
            "command(regex:npm run (build|lint|test))",
            "read_file(/var/log/app)",
            "write_file(/tmp/build-output)",
            "read_url(google.com)",
            "mcp(linter/*)"
        ],
        "deny": [
            "command(rm -rf)",
            "command(regex:curl .*)",
            "command(sudo)",
            "read_file(/home/user/.aws)",
            "write_file(/home/user/.ssh)"
        ],
        "ask": ["command(*)", "execute_url(aws.amazon.com)", "mcp(sql/execute_mutation)"]
    }
}
```

## Related resources

Explore related documentation and guides:

*   **[Verification and guardrails](/docs/learn/verification-and-guardrails)**: Combine permission rules, sandboxing, unit tests, and live browser checks.
*   **[Permissions command](/docs/cli/commands/permissions)**: Manage rules interactively in the TUI.
*   **[Sandbox customization](/docs/sandbox)**: Enforce OS-level container isolation boundaries.
*   **[Plugins and skills](/docs/plugins)**: Create your own custom skills and slash commands.
*   **[Settings, rendering, and keybindings](/docs/settings)**: Customize keyboard hotkeys and buffers.