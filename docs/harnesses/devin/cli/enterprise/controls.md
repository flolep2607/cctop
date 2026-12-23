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

# Devin CLI Controls

> Enterprise controls for Devin CLI and the Devin Local agent: which legacy Cascade controls carry over, are replaced by permissions, or are unsupported.

Devin CLI is a local agent that runs on your machine with access to your local files, tools, and environment — similar to Cascade in Devin Desktop. It shares the same agent harness as the [Devin Local agent](https://docs.devin.ai/desktop/devin-local/overview.md).

Because it is a newer agent, Devin CLI does not yet implement all of the same features and controls as Cascade. Many of Cascade's controls are replaced by more flexible mechanisms — for example, [permissions](https://docs.devin.ai/cli/reference/permissions.md), [hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md), and [team settings](https://docs.devin.ai/cli/enterprise/team-settings.md).

## Conversation sharing

In Devin Desktop, choose **Share conversation** from the actions menu below a completed turn; in Devin CLI or another ACP client, run `/share`. The agent uploads a sanitized transcript (secrets redacted, system prompts and tool definitions dropped) and returns a link to share with your team. Sharing is only offered when your organization allows conversation sharing, you are signed in with a Devin account (not a Windsurf-only account), and the client supports sharing.

## Analytics

Devin Local activity is reported in the [`cascade_runs`](https://docs.devin.ai/desktop/accounts/api-reference/cascade-analytics) data source (model usage, messages sent, and credit consumption), the [`cascade_tool_usage`](https://docs.devin.ai/desktop/accounts/api-reference/cascade-analytics) data source (per-tool call counts such as Code Edit, Run Command, Search Web, and MCP Tool), the [`cascade_lines`](https://docs.devin.ai/desktop/accounts/api-reference/cascade-analytics) data source (daily lines of code written by the agent), and the [Cascade Data source](https://docs.devin.ai/desktop/accounts/analytics-api.md#cascade-data) of the Custom Analytics API.

Devin Local does not track suggested lines or "modes": an edit only runs after you approve it, so accepted lines equal suggested lines, and the `mode` field in `cascade_runs` is not populated.

The Devin CLI does not report analytics for [hybrid deployments](https://devin.ai/blog/self-hosted-deployment-maintenance-mode).

## Enterprise controls

Enterprise admins can configure the Devin Local agent through [team settings](https://windsurf.com/team/settings), including [new controls only available with the Devin Local agent](https://cli.devin.ai/docs/enterprise/team-settings):

* **Sandbox enforcement** - Require sandbox mode for all users and configure organization-wide domain filtering rules
* **Granular permissions** - Control which actions the agent can take with more fine-grained permissions
* **Network enforcement** - Control network access with allowed and denied domains

The organization's conversation sharing control is honored: when sharing is disabled for the organization, the Devin Local agent does not offer **Share conversation** or `/share`.

Additionally, the "Enable Cascade" control can be used to disable the legacy Cascade agent entirely to ensure your team follows the new controls available with Devin CLI.

### Unsupported enterprise controls

The following legacy enterprise controls are not available with the Devin Local agent:

* **Restrict Tool Calls to Workspace** - by default, the Devin Local agent can only read/edit files within the workspace.
  Custom [permissions](https://cli.devin.ai/docs/reference/permissions) are a more flexible replacement that can be used to replicate the same rules.
* **Global tool calling disabled** - If you previously disabled tool calling entirely, write an equivalent [permission policy](https://cli.devin.ai/docs/reference/permissions) for Devin CLI instead.

The following legacy controls will still be enforced as a fallback if you haven't yet implemented an enterprise CLI permission config:

* **Auto Run Terminal Commands** - The Devin Local agent uses its own [permissions model](https://cli.devin.ai/docs/reference/permissions) instead of auto-execution levels; we recommend using this instead, but the old control will still be enforced as a fallback.
* **Terminal allow lists** - Implement an equivalent [permission policy](https://cli.devin.ai/docs/reference/permissions) for Devin CLI to allow specific terminal commands.
* **Terminal deny lists** - Implement an equivalent [permission policy](https://cli.devin.ai/docs/reference/permissions) for Devin CLI to deny specific terminal commands.

## Further reading

* [Team settings](https://docs.devin.ai/cli/enterprise/team-settings.md)
* [System configuration](https://docs.devin.ai/cli/enterprise/system-config.md)
* [Permissions](https://docs.devin.ai/cli/reference/permissions.md)
* [Hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md)
* [Devin Local agent](https://docs.devin.ai/desktop/devin-local/overview.md)


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.