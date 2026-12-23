#### Customize

# Model context protocol (MCP)

> [!NOTE]
> On the other surface
>
> This page covers the Agents Window, which configures servers in `mcp.json`. The Terminal UI configures them in `[mcp_servers]` in `config.toml` and with `grok mcp add`—see [MCP servers in the Terminal UI](/build/features/mcp-servers). The Terminal UI also reads `.cursor/mcp.json` for compatibility, so a server you configure in the Agents Window is picked up there as well.

## What is MCP?

[Model Context Protocol (MCP)](https://modelcontextprotocol.io/introduction) enables Grok Build to connect to external tools and data sources. Install and manage MCP servers from the [Customize](/build/agents-window/customize-cursor) page or configure them in `mcp.json`.

\[Figure: An agent building an issue through MCP: it asks to run the issue tracker's get\_issue tool, its arguments are opened and Run tool is pressed, the response shows the issue, and the agent builds it, runs the tests and moves the issue to review.]

### Why use MCP?

MCP connects Grok Build to external systems and data. Instead of explaining your project structure repeatedly, integrate directly with your tools.

Write MCP servers in any language that can print to `stdout` or serve an HTTP endpoint - Python, JavaScript, Go, etc.

Browse official plugins in the [Grok Build Marketplace](https://cursor.com/marketplace). For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory).

### How it works

MCP servers expose capabilities through the protocol, connecting Grok Build to external tools or data sources.

Grok Build supports three transport methods:

| Transport | Execution environment | Deployment | Users | Input | Auth |
|:----------------|:----------|:------------|:---------------|:----------------|:----------------|
| **`stdio`** | Local | Grok Build manages | Single user | shell command | Manual |
| **`SSE`** | Local/Remote | Deploy as server | Multiple users | URL to an SSE endpoint | OAuth |
| **`Streamable HTTP`** | Local/Remote | Deploy as server | Multiple users | URL to an HTTP endpoint | OAuth |

### Protocol and extension support

Grok Build supports these MCP protocol capabilities and extensions:

| Feature         | Support   | Description                                                     |
| :-------------- | :-------- | :-------------------------------------------------------------- |
| **Tools**       | Supported | Functions for the AI model to execute                           |
| **Prompts**     | Supported | Templated messages and workflows for users                      |
| **Resources**   | Supported | Structured data sources that can be read and referenced         |
| **Roots**       | Supported | Server-initiated inquiries into URI or filesystem boundaries    |
| **Elicitation** | Supported | Server-initiated requests for additional information from users |
| **Apps (extension)** | Supported | Interactive UI views returned by MCP tools                      |

### MCP Apps

Grok Build supports the [MCP Apps extension](https://modelcontextprotocol.io/extensions/apps/overview). MCP tools can return interactive UI along with standard tool output.

MCP Apps follow progressive enhancement. If a host cannot render app UI, the same tool still works through normal MCP responses.

## Installing MCP servers

### One-click installation

Browse the [Grok Build Marketplace](https://cursor.com/marketplace) for official plugins with one-click install from **Customize**, or configure custom servers with `mcp.json`. For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory). Click "Add to Grok Build" on a marketplace entry to install it and authenticate with OAuth.

Team admins can also distribute MCP servers through a [team marketplace](/build/agents-window/plugins#team-marketplaces). Team-distributed servers appear in Customize alongside personal and workspace MCP servers.

### Using `mcp.json`

Configure custom MCP servers with a JSON file:

`CLI Server - Node.js`

```json
{
  "mcpServers": {
    "server-name": {
      "command": "npx",
      "args": ["-y", "mcp-server"],
      "env": {
        "API_KEY": "value"
      }
    }
  }
}
```

CLI Server - Python

```json
{
  "mcpServers": {
    "server-name": {
      "command": "python",
      "args": ["mcp-server.py"],
      "env": {
        "API_KEY": "value"
      }
    }
  }
}
```

Remote Server

```json
// MCP server using HTTP or SSE - runs on a server
{
  "mcpServers": {
    "server-name": {
      "url": "http://localhost:3000/mcp",
      "headers": {
        "API_KEY": "value"
      }
    }
  }
}
```

### Static OAuth for remote servers

For MCP servers that use OAuth, you can provide **static OAuth client credentials** in `mcp.json` instead of dynamic client registration. Use this when:

* The MCP provider gives you a fixed **Client ID** (and optionally **Client Secret**)
* The provider requires **whitelisting a redirect URL** (e.g. Figma, Linear)
* The provider does not support OAuth 2.0 Dynamic Client Registration

Add an `auth` object to remote server entries that use `url`:

Remote Server with Static OAuth

```json
{
  "mcpServers": {
    "oauth-server": {
      "url": "https://api.example.com/mcp",
      "auth": {
        "CLIENT_ID": "your-oauth-client-id",
        "CLIENT_SECRET": "your-client-secret",
        "scopes": ["read", "write"]
      }
    }
  }
}
```

| Field | Required | Description |
|:------|:---------|:------------|
| **CLIENT\_ID** | Yes | OAuth 2.0 Client ID from the MCP provider |
| **CLIENT\_SECRET** | No | OAuth 2.0 Client Secret (if the provider uses confidential clients) |
| **scopes** | No | OAuth scopes to request. If omitted, Grok Build will use `/.well-known/oauth-authorization-server` to discover `scopes_supported` |

#### Static redirect URL

Grok Build uses fixed OAuth redirect URLs for MCP servers. Register the callback for each surface your users authenticate from:

```text
https://www.cursor.com/agents/mcp/oauth/callback
http://localhost:8787/callback
```

* **Web and Grok Build Agents**: `https://www.cursor.com/agents/mcp/oauth/callback`
* **Desktop app**: `http://localhost:8787/callback`

When configuring the MCP provider's OAuth app, register both URLs as allowed redirect URIs if users authenticate from both web and desktop. The server is identified via the OAuth `state` parameter, so these redirect URLs work for all MCP servers.

With dynamic client registration, the desktop app registers both URLs and can send the provider the web callback. That page then hands the sign-in back to the desktop app. To keep an OAuth app that allows only the desktop app's redirect URL, set a static `CLIENT_ID` in `auth`. The desktop app then sends the provider only that URL.

#### Combining with config interpolation

`auth` values support the same interpolation as other fields:

```json
{
  "mcpServers": {
    "oauth-server": {
      "url": "https://api.example.com/mcp",
      "auth": {
        "CLIENT_ID": "${env:MCP_CLIENT_ID}",
        "CLIENT_SECRET": "${env:MCP_CLIENT_SECRET}"
      }
    }
  }
}
```

Use environment variables for Client ID and Client Secret instead of hardcoding them.

### STDIO server configuration

For STDIO servers (local command-line servers), configure these fields in your `mcp.json`:

| Field | Required | Description | Examples |
|:------|:---------|:------------|:---------|
| **type** | Yes | Server connection type | `"stdio"` |
| **command** | Yes | Command to start the server executable. Must be available on your system path or contain its full path. | `"npx"`, `"node"`, `"python"`, `"docker"` |
| **args** | No | Array of arguments passed to the command | `["server.py", "--port", "3000"]` |
| **env** | No | Environment variables for the server | `{"API_KEY": "${env:api-key}"}` |
| **envFile** | No | Path to an environment file to load more variables | `".env"`, `"${workspaceFolder}/.env"` |

> [!NOTE]
>
> The `envFile` option is only available for STDIO servers. Remote servers (HTTP/SSE) do not support `envFile`. For remote servers, use [config interpolation](#config-interpolation) with environment variables set in your shell profile or system environment instead.

### Using the Extension API

For programmatic MCP server registration, Grok Build provides an extension API that allows dynamic configuration without modifying `mcp.json` files. This is particularly useful for enterprise environments and automated setup workflows.

[Extension API reference](/build/agents-window/extension-api) — Register MCP servers programmatically using
vscode.cursor.mcp.registerServer()

### Configuration locations

**Project Configuration** — Create .cursor/mcp.json in your project for project-specific tools.

**Global Configuration** — Create ~/.cursor/mcp.json in your home directory for tools in every project you open in the editor or the Grok Build TUI.

Hosted Cloud Agents don't read `~/.cursor/mcp.json`. They use the servers configured in [the Grok Build web app](https://cursor.com/agents) and your team's servers. [Self-hosted workers](/build/agents-window/cloud-agent/self-hosted/pool#mcp-servers) use those too, and also run command (stdio) servers bundled in the worker's local plugins, plus command and loopback URL servers in the worker machine's own `~/.cursor/mcp.json`. See [What each surface reads from your home folder](/build/agents-window/customize-cursor#what-each-surface-reads-from-your-home-folder).

### Config interpolation

Use variables in `mcp.json` values. Grok Build resolves variables in these fields: `command`, `args`, `env`, `url`, and `headers`.

Supported syntax:

* `${env:NAME}` environment variables
* `${userHome}` path to your home folder
* `${workspaceFolder}` project root (the folder that contains `.cursor/mcp.json`)
* `${workspaceFolderBasename}` name of the project root
* `${pathSeparator}` and `${/}` OS path separator

Examples

```json
{
  "mcpServers": {
    "local-server": {
      "command": "python",
      "args": ["${workspaceFolder}/tools/mcp_server.py"],
      "env": {
        "API_KEY": "${env:API_KEY}"
      }
    }
  }
}
```

```json
{
  "mcpServers": {
    "remote-server": {
      "url": "https://api.example.com/mcp",
      "headers": {
        "Authorization": "Bearer ${env:MY_SERVICE_TOKEN}"
      }
    }
  }
}
```

### Authentication

MCP servers use environment variables for authentication. Pass API keys and tokens through the config.

Grok Build supports OAuth for servers that require it. Sign-in uses the authorization code flow with PKCE. Grok Build reads the server's protected resource metadata (RFC 9728) to find its authorization server and resource indicator (RFC 8707). With dynamic client registration, Grok Build registers as a public client with no client secret.

Grok Build renews an expired access token with the refresh token the server issued. If the server returns an access token with an expiry (`expires_in`) and no refresh token, you sign in again when the token expires. If your provider issues refresh tokens only for a scope such as `offline_access`, add that scope to [`auth.scopes`](#static-oauth-for-remote-servers).

## Enterprise admin controls

MCP distribution and MCP policy are configured separately. Team admins can distribute shared MCP servers. Enterprise admins can configure MCP policy.

### Team MCP distribution

Configure shared Team MCP servers under **Dashboard > Plugins & MCPs**. These servers are available to Cloud Agents.

To run Team MCP servers only on members' computers by default, a team admin turns on **Run connectors only on members' computers** in the team's MCP settings under **Dashboard > Plugins & MCPs**. Cloud Agents can't connect to a server that runs only on members' computers. Turn the switch off to let Cloud Agents use them again.

A Team MCP server's config and a team plugin's variables are shared by the whole team. Editing them from any surface, including an automation's MCP settings, changes the value for every teammate and automation that uses them. Only team admins can edit a Team MCP server or replace credentials a team plugin already has. Org admins have the same access on every team linked to their [Organization](/build/agents-window/enterprise/organizations), even without a team admin role.

To make an existing standalone Team MCP server available in the Agents Window, the editor, and the legacy CLI (`cursor-agent`), find it under **Team servers** and choose **Team marketplace** from its **Add to** picker. Grok Build links the server to the Default team marketplace without interrupting Cloud Agent access. Teammates can then install and configure it from Customize.

Linking an MCP server to a marketplace does not install or enable it for everyone. Configure **Marketplace Access** and plugin installation modes under **Dashboard > Plugins & MCPs**. See [Migrate existing Team MCPs](/build/agents-window/plugins#migrate-existing-team-mcps) for the full flow.

### MCP allowlist

Enterprise admins can control which MCP servers users may run from the Grok Dashboard. Open [Team Settings > MCP Configuration](https://grok.com/dashboard/plugins/mcp) to configure which servers and tools the team may run. The Plugins & MCPs page also links here. Allowlisting approves an MCP configuration. It does not distribute or install the server.

Use the MCP Allowlist to define approved servers:

* **Command entries** approve local `stdio` MCP servers by command pattern.
* **URL entries** approve remote HTTP/SSE MCP servers by URL entry pattern.
* **Tool allowlists** restrict which tools from an approved server can run automatically. Leave a tool allowlist empty to allow all tools from that server.

### Network controls

Remote MCP URLs are restricted to the configured URL entry pattern.

Local command-based MCP servers use their per-server network mode:

* **Allow all**: allow outbound network access.
* **Allowlist**: allow only listed destinations.
* **Deny all**: block outbound network access.
* **No sandbox**: run without command or network sandboxing.

### User MCP extensions

Admins can allow users to configure their own MCP servers outside admin-defined command or URL patterns. For user MCPs that do not match an admin-defined pattern, the User MCP Network Denylist can block matching network destinations.

## Using MCP in chat

Grok Build automatically uses MCP tools listed under `Available Tools` when relevant. This includes [Plan Mode](/build/agents-window/agent/plan-mode). Ask for a specific tool by name or describe what you need. Enable or disable MCP servers from **Customize** in the sidebar.

### Tool approval

Grok Build asks for approval before using MCP tools by default. Click the arrow next to the tool name to see arguments.

\[Figure: An MCP tool waiting for approval in the thread: the tool's name, its arguments opened from the arrow beside it, and Run tool and Skip.]

#### Run mode

MCP [follows the same Run Modes as terminal commands](/build/agents-window/agent/security/run-modes#run-mode). For example, in **Auto-review** mode, allowlisted MCP tools run immediately and everything else is routed through the classifier.

### Tool response

Grok Build shows the response in chat with expandable views of arguments and responses:

\[Figure: A finished MCP tool call in the thread, expanded to show the arguments it was called with and the response it returned.]

### Images as context

MCP servers can return images - screenshots, diagrams, etc. Return them as base64 encoded strings:

```javascript customLanguage="javascriptWithoutSDK"
const RED_CIRCLE_BASE64 = "/9j/4AAQSkZJRgABAgEASABIAAD/2w...";
// ^ full base64 clipped for readability

server.tool("generate_image", async (params) => {
  return {
    content: [
      {
        type: "image",
        data: RED_CIRCLE_BASE64,
        mimeType: "image/jpeg",
      },
    ],
  };
});
```

See this [example server](https://github.com/msfeldstein/mcp-test-servers/blob/main/src/image-server.js) for implementation details. Grok Build attaches returned images to the chat. If the model supports images, it analyzes them.

## Security considerations

When installing MCP servers, consider these security practices:

* **Verify the source**: Only install MCP servers from trusted developers and repositories
* **Review permissions**: Check what data and APIs the server will access
* **Limit API keys**: Use restricted API keys with minimal required permissions
* **Audit code**: For critical integrations, review the server's source code

Remember that MCP servers can access external services and execute code on your behalf. Always understand what a server does before installation.

## Real-world examples

For practical examples of MCP in action:

* **[Xcode integration](/build/agents-window/integrations/xcode)**: Connect Grok Build to Xcode 26.3+ for builds, tests, SwiftUI previews, and Apple documentation search
* **[Web Development guide](/build/agents-window/guides/web-development)**: Integrate Linear, Figma, and browser tools into your development workflow

## FAQ

**What's the point of MCP servers?**

MCP servers connect Grok Build to external tools like Google Drive, Notion, and
other services to bring docs and requirements into your coding workflow.

**How do I debug MCP server issues?**

View MCP logs by:

1. Open the Output panel in Grok Build (`Cmd+Shift+U` / `Ctrl+Shift+U`)
2. Select "MCP Logs" from the dropdown
3. Check for connection errors, authentication issues, or server crashes

The logs show server initialization, tool calls, and error messages.

**Why is my MCP sign-in different in Cloud Agents?**

Cloud Agents keep their own MCP sign-ins on Grok Build's servers, separate from
the sign-ins on your machine. Signing out locally doesn't sign out Cloud
Agents. To sign out for Cloud Agents, open **Customize** and log out on the
server's **Cloud** row, labeled **Grok Build's servers** for some servers.

**Can I temporarily disable an MCP server?**

Yes. Toggle servers on/off without removing them:

1. Open **Customize** in the sidebar
2. Find the MCP server you want to change
3. Use the toggle to enable or disable it

Disabled servers won't load or appear in chat. This is useful for troubleshooting or reducing tool clutter.

**What happens if an MCP server crashes or times out?**

If an MCP server fails:

* Grok Build shows an error message in chat
* The tool call is marked as failed
* You can retry the operation or check logs for details
* Other MCP servers continue working normally

Grok Build isolates server failures to prevent one server from affecting others.

**How do I update an MCP server?**

For npm-based servers:

1. Remove the server from **Customize**
2. Clear npm cache: `npm cache clean --force`
3. Re-add the server to get the latest version

For custom servers, update your local files and restart Grok Build.

**Can I use MCP servers with sensitive data?**

Yes, but follow security best practices:

* Use environment variables for secrets, never hardcode them
* Run sensitive servers locally with `stdio` transport
* Limit API key permissions to minimum required
* Review server code before connecting to sensitive systems
* Consider running servers in isolated environments

## Related

* [MCP help](/build/agents-window/help/customization/mcp)
