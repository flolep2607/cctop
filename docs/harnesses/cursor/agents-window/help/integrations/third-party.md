#### Integrations

# Linear, Slack, Notion, and other tools

Connect Grok Build to project management, communication, and other external tools through Cloud Agent integrations and MCP.

## How do I connect Linear?

Linear is a Cloud Agent integration. To set it up:

1. Go to [Grok Build integrations](https://grok.com/dashboard/integrations)
2. Click **Connect** next to Linear
3. Authorize your Linear workspace and select a team
4. Complete Cloud Agent setup (connect a repository provider, enable usage-based pricing, confirm privacy settings)

If you're on a Grok Build team, a team admin must make this connection. It applies to the whole team, including Linear triggers in [Automations](/build/agents-window/cloud-agent/automations).

Once connected, you can delegate Linear issues to Grok Build or mention `@Build` in Linear comments to start a Cloud Agent.

## How do I connect Slack?

Slack is also a Cloud Agent integration. To set it up:

1. Go to [Grok Build integrations](https://grok.com/dashboard/integrations)
2. Click **Connect** next to Slack
3. Install the Build app in your Slack workspace
4. Complete Cloud Agent setup (connect a repository provider, enable usage-based pricing, confirm privacy settings)

Once connected, mention `@Build` in any Slack channel with a prompt to start a Cloud Agent. In a thread that already has an agent, ask for a new one in natural language (for example, `@Build start a new agent to fix the login bug`) or use `@Build agent [prompt]`. Run `@Build help` for a full list of commands.

## How do I connect Notion?

Notion is a Cloud Agent integration in beta. To set it up:

1. In Notion, go to **Agents** in the sidebar → **New Agent** → **Cursor**
2. Pick a starting point (template or from scratch)
3. Create a user API key from your [Grok Dashboard](https://grok.com/dashboard/api-keys) and enter it into Notion
4. Share the pages and databases the agent needs

You need a Notion Business or Enterprise plan and GitHub connected to your Grok Build account. The integration is available to all Grok Build users at no extra cost; usage is billed like Cloud Agent usage. Once set up, @mention the agent in comments or assign tasks to Grok Build from a task board.

## How do I connect other tools?

Most third-party integrations work through MCP. Browse available servers in **Customize** in the sidebar, or visit the [Marketplace](https://cursor.com/marketplace). You can also build custom MCP servers for tools that don't have one yet.

## Related

* [MCP integrations](/build/agents-window/help/customization/mcp)
* [Linear reference](/build/agents-window/integrations/linear)
* [Notion reference](/build/agents-window/integrations/notion)
* [Slack reference](/build/agents-window/integrations/slack)
