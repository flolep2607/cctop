#### Customization

# MCP integrations

MCP (Model Context Protocol) connects Grok Build to external tools and data sources. Integrate with databases, APIs, and services like GitHub, Linear, or Notion so Agent can use them during conversations.

## What is an MCP server?

An MCP server exposes tools and data sources to Grok Build through the Model Context Protocol. Agent can call those tools directly during a chat.

## Does Grok Build support MCP Apps?

Yes. Grok Build supports the [MCP Apps extension](https://modelcontextprotocol.io/extensions/apps/overview), so MCP tools can return interactive UI in chat.

If app UI is unavailable, the same tool still works through normal MCP responses.

## How do I install an MCP server (one-click)?

1. Open **Customize** in the sidebar
2. Click **MCPs**
3. Browse available servers or search for the one you want
4. Click **Add to Grok Build** next to the server
5. Follow the authentication prompts if required

The server is now connected. Agent uses its tools when relevant to your requests.

## How do I install an MCP server manually?

Create a file called `mcp.json` in one of these locations:

* **Project-specific** (shared with your team): `.cursor/mcp.json` in your project folder. Commit this to git so teammates get the same tools.
* **Global** (personal, all projects): `~/.cursor/mcp.json` in your home directory

Both files are merged. If the same server name appears in both, the project-level config takes priority.

For local servers, add your server config with a `command`:

```json
{
  "mcpServers": {
    "server-name": {
      "command": "npx",
      "args": ["-y", "mcp-server"],
      "env": {
        "API_KEY": "your-key-here"
      }
    }
  }
}
```

Some MCP servers (like hosted databases or custom APIs) provide a URL instead of a local command. Add them using the `url` field:

```json
{
  "mcpServers": {
    "my-service": {
      "url": "https://mcp.example.com/sse"
    }
  }
}
```

If the server requires authentication headers, add them under `headers`:

```json
{
  "mcpServers": {
    "my-service": {
      "url": "https://mcp.example.com/sse",
      "headers": {
        "Authorization": "Bearer your-token-here"
      }
    }
  }
}
```

Save the file and restart Grok Build.

## How do I use MCP tools in chat?

Agent picks up MCP tools automatically and uses them when relevant. Toggle tools on or off by clicking the tool name in the tools list at the top of the chat panel.

By default, Agent asks for your approval before using an MCP tool. In Grok Build 3.6 and above, the default **Auto-review** mode in **Grok Build Settings > Agents > Execution and Approvals** lets allowlisted MCP tools run immediately and routes the rest through a safety classifier; **Allowlist** keeps the older allowlist-only behavior. To pre-configure which tools can run without approval or to steer the **Auto-review** classifier from outside the UI, see [`permissions.json`](/build/agents-window/reference/permissions).

## How do I troubleshoot MCP servers?

* **View logs**: Open the Output panel (`Cmd+Shift+U` / `Ctrl+Shift+U` on Mac, `Ctrl+Shift+U` on Windows/Linux) and select **MCP Logs**
* **Toggle servers**: Open **Customize** > **MCPs**. Click the toggle next to any server.
* **Restart**: Remove the server from **Customize** > **MCPs**, then re-add it
* **Environment variables**: If your server relies on environment variables set in your shell profile, make sure those variables are available to Grok Build. Restart Grok Build after updating your shell profile.

## How do I run command MCP servers on Windows with MCP network controls?

When your admin enables MCP Network Controls, Grok Build starts command (stdio) servers inside a sandbox if their Command entry uses **Allow all**, **Allowlist**, or **Deny all**. Your own servers that don't match a Command entry also run in the sandbox. Windows doesn't support this sandbox, so those servers don't start there, and MCP Logs say the server requires sandboxing.

To run a command server on Windows, ask your admin to add a Command entry for it with the **No sandbox** network mode. See [Network controls](/build/agents-window/mcp#network-controls).

## Do MCP servers work with Cloud Agents?

Yes. Cloud Agents support MCP servers configured in the [Cloud Agents dashboard](https://cursor.com/agents). On a Team plan, admins can configure shared servers under [Dashboard -> Plugins & MCPs](https://grok.com/dashboard/plugins).

Admins can find a server under **Team servers** and choose **Team marketplace** from its **Add to** picker, which makes the same servers available in the Agents Window and the IDE. This keeps them available to Cloud Agents. See [Cloud Agent MCP tools](/build/agents-window/cloud-agent/capabilities#mcp-tools) and [Migrate existing Team MCPs](/build/agents-window/plugins#migrate-existing-team-mcps) for details.

## Where can I find MCP servers to install?

Browse the [Grok Build Marketplace](https://cursor.com/marketplace) for official plugins and one-click installation. For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory).

## Related

* [MCP reference](/build/agents-window/mcp)
* [Grok Build Marketplace](https://cursor.com/marketplace)
* [Community-run directory](https://cursor.directory)
* [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents)
