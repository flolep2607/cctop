# Model Context Protocol (MCP)

Available on: Antigravity App, Antigravity CLI, IDE extensions (VS Code, Visual Studio, Eclipse, JetBrains, Android Studio, Zed, Xcode), Antigravity IDE

Antigravity supports the [Model Context Protocol (MCP)](https://modelcontextprotocol.io), an open standard that lets AI agents and editors securely connect to local developer tools, databases, file parsers, and external remote APIs. This integration provides the AI model with real-time context and execution capabilities beyond your immediate workspace.

In this guide, you’ll learn how to connect and configure MCP servers across Antigravity products.

## What is MCP?

MCP connects Antigravity directly to your databases, APIs, and tools so you don’t have to copy-paste context into chat:

*   **Live context:** Inspect Supabase, Cloud SQL, or AlloyDB schemas while writing SQL, or pull build logs from Netlify or Heroku.
*   **Custom actions:** Create Linear issues, or search Notion and GitHub for patterns.
*   **Interactive UIs ([MCP Apps](/docs/mcp-apps)):** Render rich HTML views inline in chat, in the side panel, full-page from the sidebar, or as custom file viewers in the Antigravity App (non-UI surfaces like CLI use plain-text tool output).

## Getting started by surface

### Antigravity App

Manage MCP servers under **Plugins** > **Installed** > **MCP Servers** (labeled **Customizations** in earlier 2.x releases).

Note

*   **Knowledge Work layout:** The **Installed** tab shows **Plugins** only and hides **MCP Servers** (configured tools still run in the background). Switch **Settings > General > Interface Layout** to **Software Engineering** to view, add, or authenticate custom MCP servers, or use `/mcp` in the Antigravity CLI.
*   **Marketplace plugins:** Official Marketplace plugins (like Google Drive or Gmail) manage sign-in under **Plugins > Installed**, not under **MCP Servers** or `mcp_config.json`.

#### Install from the catalog

1.  Open **Plugins** > **Installed**, scroll to **MCP Servers**, and click **Add MCP Server** (**+**).
2.  Search or scroll to a server and click **Add**.

#### Add a custom remote server

1.  Under **MCP Servers**, click **Add MCP Server** (**+**), then click **\+ Custom** next to the search field.
2.  Enter the server’s `https://` URL in **Server URL** and click **Continue**.
3.  Confirm or edit the **Name** (saved as the server ID in `~/.gemini/config/mcp_config.json`), then optionally adjust:
    *   **OAuth client**: Leave on **Automatic** for most servers (supports Dynamic Client Registration, CIMD, and servers without OAuth). Choose **Your own OAuth client** only if you need to enter a **Client ID** and optional **Client secret** (register `https://antigravity.google/oauth-callback` as the redirect URI).
    *   **Other options**: Click **\+ Add extra header** to send custom HTTP headers such as an API key or bearer token.
4.  Click **Add**. If the server requires OAuth, it appears as unauthenticated in **MCP Servers**—click **Authenticate** next to it and follow [Authenticate a server](#authenticate-a-server).

![The Add custom MCP server dialog in the Antigravity App showing Server URL, Name, OAuth client set to Automatic, and Add extra header](/assets/image/docs/tools/mcp-add-custom-server.png)

For local `stdio` servers (or direct JSON editing), click **Copy Config File Path** in the **MCP Servers** header to open `~/.gemini/config/mcp_config.json`. Click **More actions** (**⋮**) next to any server to **Restart**, **Disable**, or **Delete** it. Repository-level `mcp_config.json` files stay blocked in Restricted Mode until you trust the workspace ([Workspace trust](/docs/workspace-trust)).

### Antigravity CLI

Antigravity CLI supports both local `stdio` processes and remote Streamable HTTP MCP servers. You can manage MCP servers interactively with `/mcp`, from your terminal with `agy mcp`, or by editing your global or workspace `mcp_config.json` directly.

#### Interactive MCP manager

Type `/mcp` inside the prompt panel and press Enter to open the interactive **MCP Manager** panel. The panel reloads your configuration and lists servers grouped under **Configured** (`~/.gemini/config/mcp_config.json`) and **Plugins** (`~/.gemini/config/plugins`), displaying each server’s connection status (`✓` connected, `initializing...`, `✗` error, or `-` disabled), authentication badge (`[Authed]` or `[Auth Needed]`), and enabled tools.

Use the following keyboard controls inside `/mcp`:

*   ↑ / ↓: Select a configured or plugin MCP server.
*   Enter: Open the inline action menu for the selected server, or confirm the highlighted action.
*   ← / →: Cycle through the available actions for the selected server:
    *   **Restart**: Reconnect and reload the server (or enable and start a disabled server).
    *   **Disable** / **Enable**: Toggle the server’s `disabled` state in `mcp_config.json` without removing its configuration.
    *   **Authenticate**: Start the interactive [OAuth](/docs/mcp#oauth) sign-in flow in your browser (or copy the authorization URL in remote terminals) and paste the authorization code directly in the CLI.
    *   **Sign Out**: Clear the stored OAuth token for an authenticated server (confirm with y or cancel with n).
*   Esc: Close the inline action menu or exit the `/mcp` panel.

#### Manage MCP servers from the terminal (`agy mcp`)

You can also add, inspect, enable, disable, or remove MCP servers in `~/.gemini/config/mcp_config.json` directly from your shell using `agy mcp`:

| Subcommand | Description |
| --- | --- |
| **`agy mcp add [flags] <name> <commandOrUrl> [args...]`** | Add or update an MCP server in `~/.gemini/config/mcp_config.json`. |
| **`agy mcp remove <name>`** | Remove a configured MCP server. |
| **`agy mcp list`** | List all configured MCP servers with their transport type, status, and command or URL. |
| **`agy mcp enable <name>`** | Enable a disabled MCP server. |
| **`agy mcp disable <name>`** | Disable an MCP server (including plugin-provided servers) without deleting its entry. |

`agy mcp add` accepts the following flags before `<name>`:

| Flag | Description |
| --- | --- |
| **`-t`, `--type <stdio|http>`** | Transport type (`stdio` by default). Targets starting with `http://` or `https://` are detected as `http` automatically. |
| **`-e`, `--env <KEY=value>`** | Set an environment variable for a local `stdio` server (repeatable). |
| **`-H`, `--header <Key: Value>`** | Attach an HTTP request header to a remote `http` server (repeatable; accepts `Key: Value` or `Key=Value`). |
| **`--`** | Stop flag parsing so commands or arguments starting with `-` are passed to the `stdio` server executable. |

For example, to register a local `stdio` server with environment variables and flags, or a remote Streamable HTTP server with a bearer token:

```bash
# Add a local stdio server (use -- before server arguments that start with -)
agy mcp add -e GITHUB_PERSONAL_ACCESS_TOKEN=ghp_xxx github -- npx -y @modelcontextprotocol/server-github

# Add a remote Streamable HTTP server with a custom header
agy mcp add --type http -H "Authorization: Bearer YOUR_API_TOKEN" my-remote-server https://api.example.com/mcp/
```

#### Global and workspace server configs

Antigravity CLI loads MCP server definitions from two configuration files:

*   **Global configuration**: `~/.gemini/config/mcp_config.json`, which applies to all your projects.
*   **Workspace configuration**: `<workspace>/.agents/mcp_config.json`, which applies only to that workspace.

Enabled [plugins](/docs/plugins) can also add MCP servers (defined in a plugin’s `<plugin-root>/mcp_config.json` file; see [Build plugins](/docs/build-plugins#mcp-servers)).

Edit either file directly using the standard [MCP server configuration structure](/docs/mcp#mcp-configuration-structure). For example, the following entry connects to a remote server and raises its [timeout](/docs/mcp#mcp-server-timeouts) to 600 seconds (10 minutes) for long-running tools:

```json
{
  "mcpServers": {
    "my-remote-server": {
      "serverUrl": "https://api.example.com/mcp/",
      "headers": {
        "Authorization": "Bearer YOUR_API_TOKEN"
      },
      "timeoutSeconds": 600
    }
  }
}
```

Remote servers

Remote MCP servers must use the Streamable HTTP transport. Set the server’s endpoint in `serverUrl` (`url` also works). The legacy HTTP+SSE transport and the `httpUrl` and `sseUrl` fields aren’t supported.

### Antigravity IDE

In Antigravity IDE, the easiest way to manage MCP servers is through the built-in MCP Store. In the MCP Store, you can browse, discover, and install supported MCP servers. You can also install custom servers by updating your `mcp_config.json`.

To use the MCP Store:

1.  Click **…** at the top of the editor’s agent side panel and select **MCP Servers**.
2.  Hover over any supported server and click **Install** (or click a server to view details and then click **Install**).
3.  Follow any on-screen prompts.

Once installed, resources and tools from the server are automatically available to the editor.

To connect to a custom MCP server not listed in the store:

1.  Click **…** at the top of the editor’s agent side panel and select **MCP Servers**.
2.  Click **Manage MCP Servers**.
3.  Click **View raw config**.
4.  Modify the `mcp_config.json` file with your custom [MCP server configuration](/docs/mcp#mcp-configuration-structure).

The configuration file is located globally at `~/.gemini/config/mcp_config.json` (or locally in your workspace under `.agents/mcp_config.json`).

## Supported MCP servers

The easiest way to add popular MCP servers across databases, developer tools, CI/CD, design, security, cloud, and productivity services is through [Antigravity Marketplace plugins](/docs/marketplace/#browse-marketplace-plugins)—each [plugin](/docs/plugins) bundles the pre-configured MCP server alongside companion skills and setup prompts, and syncs automatically between the Antigravity App and CLI:

[Open Marketplace in Antigravity](antigravity://customizations/marketplaces "Open Customizations > Marketplace in the Antigravity App")[Browse all Marketplace plugins](/docs/marketplace/#browse-marketplace-plugins)

### Example: connect Firebase

The official [Firebase](https://firebase.google.com/docs/cli/mcp-server) plugin bundles the Firebase MCP server and companion skills so Antigravity can inspect your Firebase projects, Firestore data, security rules, Authentication users, and Crashlytics issues without leaving your workspace.

Install the **Firebase** plugin from the Marketplace in the Antigravity App or run its CLI install command below—the plugin configures the MCP server automatically:

[Open in Antigravity](antigravity://customizations/marketplaces/antigravity-plugins-official/plugins/firebase "Open Firebase in the Antigravity App")

Once connected, you can ask the agent to inspect live project configuration alongside your local code. For example:

```prompt
Inspect the active Firebase project's Firestore security rules and flag any collection that allows unauthenticated writes.
```

## MCP authentication

Connected MCP servers can authenticate against external services using OAuth, Google credentials, or custom HTTP headers.

### OAuth

Antigravity automatically handles OAuth 2.0 with PKCE for supported remote MCP servers—no extra OAuth client configuration is needed in `mcp_config.json`:

```json
{
  "mcpServers": {
    "oauth-server": {
      "serverUrl": "https://api.example.com/mcp/"
    }
  }
}
```

_(Building an OAuth-protected MCP server for Antigravity? See [Build MCP servers](/docs/build-mcp-servers#oauth-for-remote-mcp-servers) for redirect URIs, Dynamic Client Registration, and Client ID Metadata Documents.)_

#### Authenticate a server

To connect to an OAuth-enabled server:

1.  In the Antigravity App, click **Plugins** in the sidebar, and then click **Installed**. (If you use the **Knowledge Work** [interface layout](/docs/settings#interface-layout), switch **Settings > General > Interface Layout** to **Software Engineering** so the **MCP Servers** section is visible.)
    
2.  Under **MCP Servers**, click **Authenticate** next to the server.
    
    ![The MCP Servers section of the Plugins page with the bookmarks-docs server, a red status dot, an Authenticate button, and an Unauthorized error](/assets/image/docs/tools/mcp-oauth-authenticate.png)
    
3.  Complete authentication in your browser and copy the authorization code.
    
    ![Copy authorization code](/assets/image/docs/tools/mcp-oauth-copy-code.png)
    
4.  Paste the code into the **Enter authorization code** field and click **Submit**.
    
    ![The bookmarks-docs server in the MCP Servers section with an Enter authorization code field and Submit and Cancel buttons](/assets/image/docs/tools/mcp-oauth-paste-code.png)
    

Once authenticated, the server reconnects automatically.

![The bookmarks-docs server in the MCP Servers section with a green status dot, a Sign out button, and 2 tools enabled](/assets/image/docs/tools/mcp-oauth-authenticated.png)

In **Antigravity CLI**, run `/mcp`, select the server marked `[Auth Needed]`, press Enter, and choose **Authenticate** to launch the browser flow and paste the authorization code directly in your terminal.

Access tokens are stored in `~/.gemini/antigravity/mcp_oauth_tokens.json`. Expired tokens are refreshed automatically, and invalid tokens are removed.

#### Manual client credentials

If a remote server requires you to supply your own OAuth client ID (for example, in **Add custom MCP server** > **Your own OAuth client**, or directly in `mcp_config.json`), add an `oauth` block:

```json
{
  "mcpServers": {
    "oauth-server": {
      "serverUrl": "https://api.example.com/mcp/",
      "oauth": {
        "clientId": "your-client-id",
        "clientSecret": "your-client-secret"
      }
    }
  }
}
```

Ensure the matching redirect URI is registered on your OAuth client (register both if the server is also used with [Remote Agents](/docs/remote-agents)):

```text
# Antigravity App, Antigravity CLI, and Antigravity IDE
https://antigravity.google/oauth-callback

# Antigravity Remote Agents (antigravity.google.com)
https://antigravity.google.com/oauth/callback
```

### Google credentials

Set `authProviderType` to `"google_credentials"` to use Google Application Default Credentials (ADC):

```json
{
  "mcpServers": {
    "my-gcp-service": {
      "serverUrl": "https://example.googleapis.com/mcp/",
      "authProviderType": "google_credentials"
    }
  }
}
```

This requires Application Default Credentials to be configured locally. To set them up, run:

```bash
gcloud auth application-default login
```

If you previously logged in, ensure your quota project is set by running:

```bash
gcloud auth application-default set-quota-project {QUOTA_PROJECT}
```

To protect your credentials, Antigravity only attaches Google Application Default Credentials when `serverUrl` points to a trusted Google domain (such as `*.googleapis.com` or `*.google.com`), `localhost`, or a local `unix://` socket.

### Custom headers

For remote servers that require custom HTTP headers (such as API keys or bearer tokens), add them to the `headers` object. For example:

```json
{
  "mcpServers": {
    "my-remote-server": {
      "serverUrl": "https://api.example.com/mcp/",
      "headers": {
        "Authorization": "Bearer YOUR_API_TOKEN"
      }
    }
  }
}
```

## MCP permissions and access control

Access to Model Context Protocol tools and resources is governed by Antigravity’s [permissions system](/docs/permissions). By default, unconfigured MCP tools run in **Ask** mode, requiring your approval before execution. You can allow specific tools or entire servers in your policy configuration:

*   **`mcp(server/tool)`**: Matches a specific tool on a specific server.
*   **`mcp(server/*)`**: Matches all tools on a specified server.
*   **`mcp(*)`**: Global wildcard matching any MCP tool across all connected servers.

## MCP configuration structure

Whether configuring custom servers for the Antigravity App, Antigravity IDE, Antigravity CLI, or a [plugin](/docs/plugins) (`<plugin-root>/mcp_config.json`), `mcp_config.json` follows a standardized JSON schema. The root object contains an `mcpServers` map where each key is a unique server identifier:

```json
{
  "mcpServers": {
    "sqlite-explorer": {
      "command": "node",
      "args": ["/usr/local/bin/sqlite-mcp-server.js"],
      "env": {
        "SQLITE_DB_PATH": "/var/data/app.db"
      }
    },
    "my-remote-server": {
      "serverUrl": "https://api.example.com/mcp/",
      "headers": {
        "Authorization": "Bearer YOUR_API_TOKEN"
      }
    }
  }
}
```

### MCP configuration properties

Each server entry under `mcpServers` must specify **one transport property** (`command` for a local `stdio` server, or `serverUrl` for a remote Streamable HTTP server) and can include any of the optional properties below:

| Property | Type | Default | Description |
| --- | --- | --- | --- |
| **`command`** | `string` | _Required for `stdio`_ | Executable path or command name used to launch a local `stdio` MCP server process. |
| **`serverUrl`** | `string` | _Required for remote_ | Endpoint URL of a remote MCP server that uses the Streamable HTTP transport. You can also use `url`. |
| **`args`** | `string[]` | `[]` | Command-line arguments passed to the `command` executable (`stdio` transport only). |
| **`env`** | `object` | `{}` | Key-value map of environment variables injected into the local `stdio` server process. |
| **`cwd`** | `string` | — | Working directory used when spawning a local `stdio` server process. |
| **`headers`** | `object` | `{}` | Custom HTTP request headers sent with remote `serverUrl` connections (for example, `Authorization` or API key headers). |
| **`authProviderType`** | `string` | — | Built-in authentication provider. Set to `"google_credentials"` to attach Google Application Default Credentials (ADC). |
| **`oauth`** | `object` | — | Manual OAuth 2.0 client credentials (`clientId` and optional `clientSecret`) for remote servers that do not support Client ID Metadata Documents (CIMD) or Dynamic Client Registration (DCR). |
| **`disabled`** | `boolean` | `false` | When `true`, suspends the server connection without removing its configuration from `mcp_config.json`. |
| **`enabledTools`** | `string[]` | — | Allowlist of tool names exposed to the agent from this server. When set, all other tools on the server are hidden. |
| **`disabledTools`** | `string[]` | `[]` | Denylist of tool names withheld from the agent. |
| **`tools`** | `object` | — | Per-tool settings keyed by tool name (`tools.<toolName>`). `eager` (boolean) registers the tool upfront instead of lazily (see [Tool loading](/docs/mcp#tool-loading-lazy-vs-eager)). `background` (`"off"` or `"always"`) controls background execution: `"always"` runs the tool’s calls as background tasks, and `"off"` runs them in the foreground. |
| **`timeoutSeconds`** | `integer` | `180` per tool call, `300` to connect | Timeout, in seconds, for connecting to the server and listing its tools, and for each tool call. A negative value, such as `-1`, turns both off. See [MCP server timeouts](/docs/mcp#mcp-server-timeouts). |

### MCP server timeouts

By default, Antigravity waits up to 5 minutes for an MCP server to connect and list its tools, and up to 3 minutes for each tool call. A tool call that runs longer fails with an error that names the server and the limit, for example:

```text
MCP tool call to server "sqlite-explorer" timed out after 3m0s
```

If a server’s tools need more time, set `timeoutSeconds` in that server’s entry:

*   A positive value, in seconds, replaces both limits. For example, `600` lets each tool call run for up to 10 minutes.
*   A negative value, such as `-1`, turns off both limits.
*   `0`, or leaving `timeoutSeconds` unset, keeps the defaults.

Because the same value limits how long the server has to connect, a small value can stop a slow-starting server from connecting.

The following example lets each tool call on the `sqlite-explorer` server run for up to 10 minutes:

```json
{
  "mcpServers": {
    "sqlite-explorer": {
      "command": "node",
      "args": ["/usr/local/bin/sqlite-mcp-server.js"],
      "timeoutSeconds": 600
    }
  }
}
```

Antigravity SDK

In Python applications built with the [Antigravity SDK](/docs/sdk/overview), configure MCP servers programmatically using `mcp_servers=[...]` on `LocalAgentConfig` (or other `AgentConfig` subclasses). The SDK supports local `stdio` servers (`McpStdioServer`) and remote Streamable HTTP servers (`McpStreamableHttpServer`) in the same tool execution pipeline as built-in tools and custom Python functions, and does not automatically load user (`~/.gemini/config/mcp_config.json`) or workspace (`.agents/mcp_config.json`) files. For configuration options, tool filtering, and policy rules, see the [Antigravity SDK MCP guide](/docs/sdk/mcp).

## Tool loading: lazy vs. eager

Connected MCP servers can expose dozens of tools with large JSON schemas. Loading every tool definition into the model’s context window on every turn consumes tokens and increases latency, even when those tools aren’t used. To keep context usage low, Antigravity supports both **lazy** and **eager** tool loading.

### Lazy loading (default)

By default, all enabled MCP tools are **lazy-loaded**:

1.  **Schema caching on disk**: When an MCP server connects, Antigravity writes each tool’s JSON schema (`name`, `description`, and `parameters`) to `<app-data-dir>/mcp/<serverName>/<toolName>.json` (`~/.gemini/antigravity/mcp/<serverName>/` in the Antigravity App and Antigravity IDE, or `~/.gemini/antigravity-cli/mcp/<serverName>/` in the Antigravity CLI), along with an optional `instructions.md` file if the server provides instructions during initialization.
2.  **Compact system prompt**: Antigravity includes the exact `<app-data-dir>/mcp/<serverName>` directory path in the agent’s system prompt (so you don’t need to know the path for the agent to work) and lists each server’s tool names, grouped under `Eager` and `Lazy`, instead of full declarations.
3.  **On-demand invocation**: When the agent needs a lazy-loaded tool, it reads `<app-data-dir>/mcp/<serverName>/<toolName>.json` to inspect the tool’s parameters and then invokes the tool through the built-in `call_mcp_tool` tool (passing `ServerName`, `ToolName`, and `Arguments`).

### Eager loading

When an enabled tool is configured with `"eager": true`, Antigravity registers its full description and parameter schema upfront in the model’s native tool declarations as `mcp_<serverName>_<toolName>` (listed under `Eager` in the system prompt).

*   **Direct invocation**: The agent calls `mcp_<serverName>_<toolName>` directly in a single turn without reading the schema file from disk or calling `call_mcp_tool`.
*   **Higher token footprint**: Because the tool’s full schema is sent to the model on every turn, reserve eager loading for frequently used core tools where saving an extra file-read step outweighs the per-turn token cost.

Note

If Antigravity is unable to write a server’s tool schema files to disk during initialization, it automatically falls back to eagerly loading all enabled tools for that server.

### Configure eager tools

To eagerly load specific tools from an MCP server, add a `tools` map to the server’s entry in `mcp_config.json` and set `"eager": true` for each tool you want pre-registered:

```json
{
  "mcpServers": {
    "sqlite-explorer": {
      "command": "node",
      "args": ["/usr/local/bin/sqlite-mcp-server.js"],
      "env": {
        "SQLITE_DB_PATH": "/var/data/app.db"
      },
      "tools": {
        "read_query": {
          "eager": true
        },
        "list_tables": {
          "eager": true
        }
      }
    }
  }
}
```

Any enabled tools on the server not listed with `"eager": true` remain lazy-loaded by default. Eager vs. lazy loading is evaluated after `enabledTools` and `disabledTools` are applied, so `"eager": true` only affects enabled tools; a tool marked `"eager": true` that is also in `disabledTools`, or missing from a non-empty `enabledTools` list, stays hidden.

## Next steps

*   [Build MCP servers](/docs/build-mcp-servers): Build local `stdio` or remote Streamable HTTP MCP servers with OAuth (DCR and CIMD).
*   [MCP Apps](/docs/mcp-apps): Attach interactive HTML views to MCP tools in the Antigravity App.
*   [Build with Google](/docs/build-with-google): Enable curated Google ecosystem bundles that combine skills and MCP servers.
*   [How AI agents work](/docs/learn/how-agents-work): See how MCP tool calls fit into the agent loop alongside built-in tools and swarms.