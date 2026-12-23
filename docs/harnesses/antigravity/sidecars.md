# Sidecars

Available on: Antigravity App

Sidecars are background processes that run alongside Antigravity. Antigravity manages the lifecycle of sidecars, automatically launching them and restarting them if they crash or error. They are useful for persistent background scripts, scheduled recurring tasks, and reacting to events.

In the Antigravity App, sidecars appear under **Automations**.

## Configuration

Antigravity discovers sidecars by searching for `sidecar.json` configuration files in two locations:

*   **Global sidecars**: Under `~/.gemini/config/sidecars/`
*   **Plugin sidecars**: Under `~/.gemini/config/plugins/<plugin-folder>/sidecars/`

Each sidecar has its own folder, and the folder name is used as the sidecar’s ID. Sidecars loaded from plugins have the ID `<plugin-name>/<sidecar-folder>`. For details, see [Sidecars in plugins](#sidecars-in-plugins).

Antigravity doesn’t run sidecars from workspace plugins in `.agents/plugins/`.

The sidecar’s folder must contain a `sidecar.json` file and may also contain other helper files such as scripts to run. The sidecar’s folder also acts as the current working directory for the sidecar’s command.

The following example illustrates the folder structure:

```text
~/.gemini/config/sidecars/
├── sidecar1/
│   ├── sidecar.json
│   └── script.py
└── sidecar2/
    └── sidecar.json

~/.gemini/config/plugins/
└── my-plugin/
      └── sidecars/
            └── plugin-sidecar/
                  └── sidecar.json
```

### Config schema (`sidecar.json`)

The `sidecar.json` file supports the following configuration fields:

*   **`command`** (string): Command or executable (for example, `python3` or `/bin/bash`). Mutually exclusive with `builtin`.
*   **`builtin`** (string): Built-in command to execute. Currently supports `schedule`. Mutually exclusive with `command`.
*   **`args`** (array of strings): Optional. Arguments passed to the command or built-in function.
*   **`restart_policy`** (string): Optional. Restart behavior. One of `always`, `on-failure`, or `never`. Defaults to `always`.
*   **`description`** (string): Optional. Human-readable description of what the sidecar does.
*   **`env`** (object): Optional. Map of environment variables to set for the sidecar process.
*   **`display_name`** (string): Optional. Display name used in the UI.
*   **`agent_permissions`** (object): Optional. Pre-approved access for agents that the sidecar creates with `agentapi new-conversation`. Supports:
    *   **`workspace_uris`** (array of strings): Folder URIs the agents can access.
    *   **`access_grants`** (array of strings): Scoped [permission rules](/docs/permissions), such as `command(git log)`, `read_file(/abs/path)`, `write_file(/abs/path)`, `mcp(<server>/<tool>)`, or `read_url(github.com)`.
*   **`arguments`** (array of objects): Optional. Values the user enters before the sidecar runs. Each entry supports:
    *   **`key`** (string): Name of the value, shown as the field’s label. Reference it as `${KEY}` in other string fields of `sidecar.json`, such as `args`, `env`, or `agent_permissions`. Cannot be `PLUGIN_ROOT` or `PLUGIN_DATA`, which are reserved for plugin directories.
    *   **`description`** (string): Optional. Help text shown under the label.
    *   **`string_arg`** (object): Optional. Shows a text field. Supports `default_value` (prefills the field) and `placeholder`.
    *   **`workspace_arg`** (object): Optional. Shows a folder picker whose value is the selected folder’s URI.

One of `command` or `builtin` must be set.

If a sidecar declares `agent_permissions` or `arguments`, the Antigravity App shows a review dialog before the sidecar runs—either when you turn on a global sidecar on the **Automations** page or when you enable a plugin that bundles the sidecar. Every argument must have a value before you can continue. Antigravity saves argument values under `sidecars.<sidecarId>.argumentValues` in `~/.gemini/config/config.json`. For the dialog steps and `config.json` behavior, see [Review and enable a plugin](#review-and-enable-a-plugin).

The following examples demonstrate `sidecar.json` configurations:

```json
{
  "description": "Background worker",
  "command": "python3",
  "args": ["worker.py"],
  "restart_policy": "on-failure"
}
```

```json
{
  "description": "Hourly agent to triage review requests.",
  "builtin": "schedule",
  "args": [
    "0 * * * *",
    "agentapi",
    "new-conversation",
    "Give me a summary of incoming review requests."
  ]
}
```

### User configuration (`config.json`)

Global sidecars are disabled until you turn them on in the Antigravity App (on the **Automations** page) or in `~/.gemini/config/config.json`. Turning a sidecar on by editing `config.json` directly skips the review dialog (see [Review and enable a plugin](#review-and-enable-a-plugin)). Sidecars bundled in a plugin follow the plugin’s enabled state instead, and Antigravity ignores their `enabled` flag under `sidecars`.

Each entry under `sidecars` supports the following fields:

*   **`enabled`** (boolean): Whether the global sidecar is enabled.
*   **`projectId`** (string): The ID of the sidecar’s dedicated project where `agentapi` creates conversations. Antigravity creates the project and writes this value when the sidecar is enabled.

The following example enables a global sidecar:

```json
{
  "sidecars": {
    "sidecar1": {
      "enabled": true
    }
  }
}
```

### Runtime data

Runtime data produced by sidecars is stored in `~/.gemini/antigravity/sidecar_data/<sidecarId>/`.

This folder includes the following subfolders:

*   **`data/`**: Subfolder for any persistent data. This path is available through the `ANTIGRAVITY_EXECUTABLE_DATA_DIR` environment variable.
*   **`logs/`**: Auto-generated timestamped logs from stdout and stderr.
*   **`events/`**: JSON files recorded for `agentapi` calls.

### `schedule` builtin

`schedule` is a built-in scheduler for running recurring commands:

```json
{
  "builtin": "schedule",
  "args": [
    "* * * * *",
    "<command>",
    "<arg1>",
    "<arg2>"
  ]
}
```

The first argument is a standard five-field cron expression. The remaining arguments are the command and arguments to run on the specified schedule. To pin the schedule to a timezone, prefix the expression with `CRON_TZ=<IANA zone>` (for example, `CRON_TZ=America/Los_Angeles 0 9 * * 1`).

For `"builtin": "schedule"`, keep `restart_policy` at `always` (the default). `on-failure` and `never` only apply to one-shot `command` sidecars.

### Automations

Automations are scheduled sidecars that run an agent prompt on a schedule, either continuing the automation’s latest unarchived conversation or starting a new conversation on each run. The [`/automation`](/docs/commands/automation) command creates them at `~/.gemini/config/sidecars/<automation-id>/sidecar.json`, and they appear in the **Automations** tab.

An automation combines the `schedule` builtin with `agentapi new-conversation` and optionally uses `arguments` and `agent_permissions` (described in [Config schema (`sidecar.json`)](#config-schema-sidecarjson)) to prompt for inputs and pre-approve unattended agent actions.

The following example checks open pull requests every Monday at 9:00 AM Pacific time in a workspace you choose when you turn it on:

```json
{
  "display_name": "Weekly PR check",
  "description": "Lists open pull requests with failing checks every Monday at 9:00 AM.",
  "builtin": "schedule",
  "args": [
    "CRON_TZ=America/Los_Angeles 0 9 * * 1",
    "agentapi",
    "new-conversation",
    "--",
    "In ${repo_dir}, list my open pull requests with failing checks and summarize what's failing."
  ],
  "arguments": [
    {
      "key": "repo_dir",
      "description": "Repository to check",
      "workspace_arg": {}
    }
  ],
  "agent_permissions": {
    "workspace_uris": ["${repo_dir}"],
    "access_grants": ["command(gh pr list)", "command(gh pr checks)"]
  }
}
```

### `agentapi`

Sidecars can use the `agentapi` CLI to programmatically interact with Antigravity. The executable is automatically added to the sidecar’s path and available as `agentapi` with the following subcommands:

*   **`agentapi new-conversation <prompt>`**: Creates a new conversation in the sidecar’s dedicated project.
*   **`agentapi send-message <conversation_id> <prompt>`**: Sends a message to an existing conversation.

## Sidecars in plugins

A [plugin](/docs/plugins) can bundle sidecars in its `sidecars/` folder, one folder per sidecar, each with a `sidecar.json` file. In the Antigravity App, bundled sidecars appear on the plugin’s **Automations** tab under **Plugins > Installed**. The Antigravity CLI doesn’t run sidecars.

Keep these rules in mind when bundling sidecars:

*   **Global plugins only**: Antigravity runs bundled sidecars only for plugins in `~/.gemini/config/plugins/<plugin-folder>/`. Sidecars in workspace plugins (`.agents/plugins/`) never run. In the Antigravity App, if a workspace plugin bundles a sidecar that requires review, the workspace plugin stays disabled, and the **Installed** tab doesn’t list workspace plugins.
*   **Sidecars follow their plugin**: A bundled sidecar runs while its plugin is enabled and stops when you disable the plugin. Its ID is `<plugin-name>/<sidecar-folder>`, where `<plugin-name>` is `name` from `plugin.json` (or the plugin’s folder name if `name` isn’t set).
*   **Declarations hold the plugin for review**: If any bundled `sidecar.json` sets `agent_permissions` (`workspace_uris` or `access_grants`) or declares `arguments`, the plugin starts **Disabled** when newly installed in the Antigravity App (just as when an MCP server needs configuration values). Until you review and enable the plugin, none of its components run—including skills, agents, rules, MCP servers, hooks, and sidecars. Because a Marketplace install from the Antigravity App records the plugin as disabled in `config.json`, it also stays disabled in the CLI until you enable it.
*   **`agent_permissions` scopes agents, not the sidecar**: `agent_permissions` applies to the agents that the sidecar creates with `agentapi new-conversation`, not to the sidecar process itself.

### Review and enable a plugin

To review and enable a plugin that’s waiting for review in the Antigravity App:

1.  Click **Plugins** in the left sidebar (labeled **Customizations** in earlier 2.x releases), then open the **Installed** tab. The plugin shows a **Disabled** label.
2.  Click **More actions** (**⋮**) on the plugin and select **Enable** (also available on the plugin’s detail page).
3.  Antigravity opens a dialog for each sidecar that needs review, one at a time, using the sidecar’s `display_name` (or its ID if `display_name` isn’t set):
    *   If the sidecar declares `arguments`, a **Set up** dialog asks for their values first. Fill in every field, then click **Next: Review Permissions**.
    *   In the **Review permissions** dialog, inspect the access the sidecar requests. Click **Save & Continue** to advance to the next sidecar, or **Enable** on the last one.

Antigravity enables the plugin only after you confirm the last dialog. Clicking **Cancel** in any dialog leaves the plugin disabled. If the plugin also has MCP servers that need configuration values, Antigravity prompts for those before the sidecar dialogs.

The **Review permissions** dialog explains that the sidecar’s agents run in a [dedicated project](/docs/projects) whose permissions you can change later in that project’s settings. It displays only the sections the sidecar declares:

*   **Workspaces**: The folders listed in `workspace_uris`.
*   **Access grants**: The rules listed in `access_grants`, grouped by action under headings such as **Commands**, **Read files**, **Write files**, **Read URLs**, **Browser actions**, and **MCP tools**.

The following example dialog shows a custom plugin whose Drive Digest sidecar declares one workspace, one URL grant, and one MCP tool grant:

![Review permissions dialog for the Drive Digest sidecar, listing a workspace, a URL grant, and an MCP tool grant](/assets/image/docs/plugins/plugin-sidecar-permissions-review.png)

When you enable the plugin, Antigravity saves the choice under `plugins` in `~/.gemini/config/config.json`, keyed by the plugin’s folder name (for example, `"plugins": { "google-drive-digest": { "enabled": true } }`). If you enable a plugin or global sidecar by editing `config.json` directly, Antigravity skips the review dialog but still enforces declared permissions, and a sidecar with a missing required argument (and no `default_value`) fails to start.

Note

After you enable a local plugin, it stays enabled when you edit its files, and changes to `agent_permissions` take effect without another review. Installing or updating a plugin from the Marketplace works differently: if the plugin declares agent permissions or arguments, it starts disabled until you review it, even if you enabled an earlier version.