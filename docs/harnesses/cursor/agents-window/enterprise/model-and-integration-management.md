#### Enterprise

# Model and integration management

Control which AI models your team can use, manage MCP server trust, and set up integrations with tools like Slack, GitHub, and Linear.

## Model access control

Enterprise admins control which AI models team members can use. If you're not on Enterprise, [contact sales](https://cursor.com/contact-sales?source=docs-model-controls). Model access control helps you manage costs, keep usage appropriate, and comply with organizational policies.

Configure model access in two places:

1. **Team Settings → Models** in the [team dashboard](/build/agents-window/account/teams/dashboard) (Enterprise only). Turn models on or off under **First-party models** and **Other Models**, set defaults for new providers and models under **Model Defaults**, and control whether members can use their own API keys under **Personal API Keys (BYOK)**. This is the team baseline.
2. **Organization → Groups → \[group] → Models**, when you use [Organization Groups](/build/agents-window/enterprise/organization-groups#model-access). Use this to widen access for specific cohorts.

You can also manage the team baseline programmatically with the [Admin API model access](/build/agents-window/account/teams/admin-api#model-access) routes, or across linked teams with the [Organization API](/build/agents-window/account/organizations/organization-admin-api#model-access).

### How team and group model access combine

Grok Build reconciles team and Organization Group model settings with a **most-permissive (union)** model. Neither layer fully overrides the other:

* A model is allowed if the **team** or **any of the user's Organization Groups** allows it.
* A group setting cannot make a model more restrictive than what another allowing source already grants. Groups are for widening access, not tightening it below an allow from the team or another group.
* Put your strictest defaults on the **team**. Use Organization Groups only to grant additional models to selected cohorts.

Personal API key (BYOK) controls remain on **Team Settings → Models** only. Organization Group Models settings do not configure BYOK.

See [Organization Groups](/build/agents-window/enterprise/organization-groups#how-group-and-team-settings-combine) and [How limits and permissions combine](/build/agents-window/enterprise/organizations#how-limits-and-permissions-combine) for the full merge rules across settings.

### How enterprise model rollout works

When new models become available, Grok Build doesn't immediately enable them for all enterprise teams. Instead, Enterprise teams can opt in to new models for their organization.

See [Models](/build/agents-window/models-and-pricing) for the current list of available models.

### Auto-review and model access

[Auto-review](/build/agents-window/agent/security/run-modes#run-mode) uses a background classifier that runs on [Gemini 3.5 Flash Lite](/build/agents-window/models/gemini-3-5-flash-lite), with Haiku as the fallback. Keep Claude 4.5 Haiku allowed. Blocking it can disable Auto-review in the IDE, even when team Run Modes includes it. See [Auto-review classifier requirements](/build/agents-window/agent/security/run-modes#auto-review-model-requirements).

Gemini 3.5 Flash Lite is only available in Grok Build as a model for Auto-review. For that reason, enabling it for an organization will not make it available for coding agents.

### Bugbot and model access

[Bugbot](/build/agents-window/bugbot) reviews only with models your team allows. When your model settings block every model Bugbot can use, the review stops instead of running on a blocked model. On a pull request, the [Bugbot check](/build/agents-window/bugbot#ci-check-statuses) finishes as `neutral`.

### Voice chat and model access

[Voice chat](/build/agents-window/agent/voice-chat#turn-voice-chat-off) uses the **Enable voice chat** setting in [Team Settings](https://grok.com/dashboard/workspace-settings) rather than the text model allowlist. See [Privacy and data governance](/build/agents-window/enterprise/privacy-and-data-governance#voice-chat) for automatic organization policy restrictions and subprocessor details.

## Restrict personal API keys (BYOK controls)

Enterprise teams can prevent team members from using their own API keys with third-party providers (OpenAI, Anthropic, Azure, AWS Bedrock) in Grok Build. All usage goes through Grok Build's included models and usage pool.

Configure this in the [team dashboard](/build/agents-window/account/teams/dashboard) under **Team Settings → Models** (Enterprise only).

## MCP server trust management

The Model Context Protocol (MCP) lets you connect external tools and data sources to Grok Build. MCP servers can:

* Read files from external systems
* Execute operations on your behalf
* Access databases and APIs
* Integrate with third-party services

MCP servers are designed and implemented by external vendors, not Grok Build. Grok Build works with partners to provide a [vetted marketplace](https://cursor.com/marketplace) of trusted servers, but you should review each server's capabilities and permissions before enabling it for your team.

Because MCP servers have significant capabilities, you need to manage which servers your team can use.

### MCP allowlist

Enterprise teams can control which MCP servers team members are allowed to use. Configure this in the [team dashboard](/build/agents-window/account/teams/dashboard) under "MCP Configuration" (Enterprise only).

Add each approved server as a command or URL entry, then configure its tool controls and network policy. Approving a trusted set of servers and domains is usually enough; apply stricter tool and network controls per server when you need them.

You can also distribute `~/.cursor/permissions.json` through MDM to set the per-user MCP auto-run allowlist from a managed file.

In that file, `mcpAllowlist` must be a JSON array of strings using `server:tool` syntax:

| Entry | Meaning |
| :---- | :------ |
| `server:tool` | One specific tool on one specific MCP server |
| `server:*` | All tools from one MCP server |
| `*:tool` | One tool name from any MCP server |
| `*:*` | All MCP tools |

Grok Build resolves the effective MCP allowlist in this order:

1. Team dashboard or other admin-controlled settings
2. `~/.cursor/permissions.json`
3. The MCP allowlist in editor settings and inline **Add to allowlist**

Higher-priority sources replace lower-priority ones. They do not merge.

When an allowlist is active, only servers matching an allowlist entry can run. Servers that don't match are blocked.

A group can have its own MCP configuration, set in the group's settings under **Members** → **Groups**. A group's rules add servers to the team's allowlist for its members. A rule for a server the team already has a rule for has no effect. So does a rule for a server the team denies or sets to **Off**, unless it's an organization group's rule for that exact server.

Adding a server to the allowlist does not push it to users' machines. Team members still need to configure the server in their own [Grok Build Settings](/build/agents-window/mcp).

To distribute an approved server, add it to a [team marketplace](/build/agents-window/plugins#team-marketplaces). Admins can link existing standalone Team MCP servers to the Default marketplace so teammates can install and configure them in the Agents Window, IDE, and CLI.

All allowlist entries support wildcards using `*` to match any sequence of characters.

#### Command-based servers (stdio)

For local MCP servers configured with `command` and `args`, the allowlist matches against the **full command string**: the `command` value and all `args` values joined with spaces.

Given this `mcp.json` config:

```json
{
  "mcpServers": {
    "my-tool": {
      "command": "npx",
      "args": ["-y", "@acme/mcp-tool@latest"]
    }
  }
}
```

The full command string is `npx -y @acme/mcp-tool@latest`. On most systems, the shell resolves `npx` to a full path like `/usr/local/bin/npx` or `/opt/homebrew/bin/npx`, so the actual string becomes `/usr/local/bin/npx -y @acme/mcp-tool@latest`.

Use a leading `*` wildcard to match regardless of the install path:

| Allowlist entry | Matches |
|:----------------|:--------|
| `*npx -y @acme/mcp-tool@latest` | `npx` at any path, with these exact arguments |
| `/usr/local/bin/npx -y @acme/mcp-tool@latest` | Only this exact path |
| `*npx -y @acme/*` | Any `@acme`-scoped MCP package |
| `*python */scripts/mcp-server.py*` | A Python server at any matching path, with any trailing arguments |

#### URL-based servers (HTTP/SSE)

For remote MCP servers configured with `url`, the allowlist matches against the URL.

Given this `mcp.json` config:

```json
{
  "mcpServers": {
    "acme-tools": {
      "url": "https://mcp.acme.com/sse"
    }
  }
}
```

The allowlist entry matches against the full URL `https://mcp.acme.com/sse`:

| Allowlist entry | Matches |
|:----------------|:--------|
| `https://mcp.acme.com/sse` | This exact URL |
| `https://*.acme.com/*` | Any subdomain and path under `acme.com` |
| `https://mcp.acme.com/*` | Any path on this host |

### Local and cloud lists

The **Team MCP Allowlist** in MCP Configuration has two halves. The **Local list** covers local agents in the Agents Window and CLI. The **Cloud list** covers Cloud Agents and Grok Bot. Each rule applies to **Local only**, **Cloud only**, or **Local and Cloud**. Click **Use one list** to have Cloud Agents follow the Local list again. Group MCP rules add servers to either list for the group's members. A Cloud list with no rules allows no MCP server, and group rules don't add to it.

To allow a server your team already uses, click **Add** and pick it under **Team servers**. The list shows MCP servers an admin added for the team and servers from team plugins, each with its exact URL or command. A server the rules already allow for local and cloud agents reads **Already allowed**. Picking a server opens **New rule** with its name and URL or command filled in, set to **Local and Cloud** with all tools allowed. You can still edit every field.

The allowlist doesn't check MCP servers that a [self-hosted worker](/build/agents-window/cloud-agent/self-hosted) loads from its own `mcp.json`.

Agents that run in the cloud, including Cloud Agents and agents hosted with the [Agent SDK](/build/agents-window/agent-sdk/deployment), follow the tool controls of the list that applies to Cloud Agents. A tool outside those controls isn't offered to the agent, and calling it fails with an error that names the list, for example "This tool is outside the tool limit in your team's MCP allowlist for cloud agents, which applies because this agent runs in the cloud." Local Agent SDK and CLI runs follow the Local list.

### Per-server tool controls

Tool controls live in the MCP Configuration section and are set per server, not in a separate auto-run list. For each approved server, restrict which tools can run by listing them in that server's Tools field. Leave the field empty to allow all tools from that server.

### Per-server network controls

Each approved server has its own network policy, so you control what it can reach.

Remote (URL) MCP servers are restricted to the configured URL entry pattern.

Grok Bot has its own switch for this, **Apply to MCP servers**, under **Network** on the Grok Bot page. It holds remote MCP servers to the Grok Bot network allowlist, it's off by default, and it doesn't change the MCP settings here. See [MCP servers and the network policy](/grok-bot/security/network-and-connectivity#connectors-and-the-allowlist).

Local command-based (`stdio`) servers run in a sandbox with one of these network modes:

| Network mode | Behavior |
| :----------- | :------- |
| **Allow all** | No egress restrictions. |
| **Allowlist** | Only listed destinations are reachable. |
| **Deny all** | Run the server locally with no outbound network access. |
| **No sandbox** | Run without command or network sandboxing. |

## Repository blocklist and allowlist

Choose which repositories and files Grok Build indexes and uses as context. Enterprise team admins set this under **Blocklist / allowlist** on the team's **Security** page.

The lists apply to the editor and the CLI. They don't apply to Cloud Agents, automations, or Bugbot.

### Choose a mode

The **Repository list** runs in one of two modes. Select **Change** to switch.

| Mode | What Grok Build indexes |
| :--- | :--- |
| **Blocklist** | Every repository, except the files and directories you block in the listed repositories |
| **Allowlist** | Only the files and directories you allow in the listed repositories |

An allowlist with no repositories enforces nothing, so every repository is indexed.

The team keeps one list at a time. Switching modes removes every listed repository and its patterns, and can't be undone.

### Add a repository

Select **Add repository** and enter a repository URL, or a URL glob such as `https://github.com/org/*` for every repository in an organization. In blocklist mode, `*` matches every repository.

Turn on **Block all files** or **Allow all files** to cover the whole repository. Leave it off to set file patterns instead.

### Set file patterns

Each listed repository has its own file patterns. A pattern is a glob relative to the repository root, such as `secrets/**` or `src/**`. The `**` pattern matches every file.

A listed repository covers only the files its patterns match:

* In blocklist mode, matching files are never indexed. A blocked repository with no patterns blocks nothing.
* In allowlist mode, only matching files are indexed. An allowed repository with no patterns allows nothing.

To change a repository's patterns, select **Edit** on its row.

### How an allowlist applies

With an allowlist, a file is available only when it's in an allowed repository and matches one of that repository's patterns. Grok Build blocks everything else:

* Files in a repository that isn't on the list.
* Files in a repository with no Git remote.
* A repository cloned inside an allowed repository, unless the nested repository is also allowed.
* Files outside any Git repository.

## Protected Git scopes

Lock a Git organization, group, or namespace to your Grok Build organization so only your teams can use its repositories with [Cloud Agents](/build/agents-window/cloud-agent), [automations](/build/agents-window/cloud-agent/automations), and [Bugbot](/build/agents-window/bugbot). Grok Build always verifies that a user can access a repository's connected source before it runs an agent or Bugbot check. Protected Git Scopes adds an organization-level guarantee on top of that per-user check, so enterprises can be confident their code can't be reached through unsanctioned ("shadow IT") Grok Build accounts or outside teams, even ones that already have legitimate Git access.

Protect or remove a scope from the [Integrations](https://grok.com/dashboard/integrations) tab of your dashboard (Teams and Enterprise). Claiming a scope requires a Grok Build team admin who is also a Git provider admin. Works with cloud and self-hosted GitHub and GitLab.

## Integration: Slack

The Slack integration enables Cloud Agents to run directly from Slack. Team members can mention `@Build` with a prompt and get automated code changes delivered as pull requests.

Grok Build requires permissions to read messages, post responses, and access channel metadata. See the [Slack integration documentation](/build/agents-window/integrations/slack#permissions) for the full list.

See [Slack integration](/build/agents-window/integrations/slack) for detailed setup and usage instructions.

## Integration: GitHub, GHES, and GitLab

Connect Grok Build to your version control system to work with Cloud Agents.

Grok Build requires read access to repositories and write access to create PRs. You control which repositories the Agents Window can access.

See [GitHub integration](/build/agents-window/integrations/github) for setup.

## Integration: Linear

Connect Linear to start Cloud Agents from issues.

Grok Build requires read access to issues and write access to update issue status.

See [Linear integration](/build/agents-window/integrations/linear) for details.
