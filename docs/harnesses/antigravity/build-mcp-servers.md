# Build MCP servers

Available on: Antigravity App, Antigravity CLI, IDE extensions (VS Code, Visual Studio, Eclipse), Antigravity IDE

Build a custom [Model Context Protocol (MCP)](https://modelcontextprotocol.io) server when you want Antigravity to connect to internal APIs, databases, or developer tools that aren’t already in the [Marketplace](/docs/marketplace).

*   If you want to **connect and use** an existing MCP server, see the [MCP guide](/docs/mcp).
*   If you want to **attach interactive HTML views** to your MCP tools, see [MCP Apps](/docs/mcp-apps).
*   If you want to **package and distribute** your MCP server alongside skills, rules, or custom agents, see [Build plugins](/docs/build-plugins).

## Supported transports

Antigravity supports two MCP transports:

| Transport | When to use | Antigravity config key | Notes |
| --- | --- | --- | --- |
| **Local (`stdio`)** | CLI wrappers, local databases, or workspace tools running on the user’s machine. | `command` (+ optional `args`, `env`, `cwd`) | Write all logs to `stderr`, never `stdout`—non-JSON-RPC output on `stdout` corrupts the protocol stream. |
| **Remote (`Streamable HTTP`)** | Shared team services, SaaS APIs, or servers used by [Remote Agents](/docs/remote-agents). | `serverUrl` (`url` also works) | Legacy HTTP+SSE (`httpUrl` / `sseUrl`) is not supported. Use HTTPS for remote endpoints. |

For the full protocol specification and official TypeScript and Python SDKs, see [Build an MCP server on modelcontextprotocol.io](https://modelcontextprotocol.io/docs/develop/build-server).

## OAuth for remote MCP servers

Antigravity automatically handles OAuth 2.0 with PKCE (`S256`) for remote MCP servers.

When connecting to an OAuth-protected MCP server, Antigravity discovers the server’s Protected Resource Metadata (`/.well-known/oauth-protected-resource`, whose `resource` value must match the MCP server URL) and the first entry in `authorization_servers` (`/.well-known/oauth-authorization-server` or `/.well-known/openid-configuration`), then resolves client credentials in the following order:

1.  **Manual or pre-registered client credentials**: Uses `oauth.clientId` (and optional `oauth.clientSecret`) if specified in `mcp_config.json`, or a pre-registered OAuth client configured for a built-in or Marketplace integration.
2.  **Client ID Metadata Document (CIMD)** _(local surfaces only)_: Uses Antigravity’s hosted metadata URL as the `client_id` if the authorization server metadata includes `"client_id_metadata_document_supported": true` (supported in Antigravity App, Antigravity CLI, and Antigravity IDE 2.6.0 or later; not used by [Remote Agents](/docs/remote-agents)).
3.  **Dynamic Client Registration (DCR)**: Registers a client dynamically via [RFC 7591](https://datatracker.ietf.org/doc/html/rfc7591) if the authorization server metadata includes a `registration_endpoint`.

### Redirect URIs and Dynamic Client Registration

Antigravity uses different OAuth redirect URIs and DCR client names on local surfaces versus [Remote Agents](/docs/remote-agents):

| Antigravity surface | OAuth redirect URI | DCR `client_name` | Supported client registration |
| --- | --- | --- | --- |
| **Antigravity App, CLI, and IDE** (local) | `https://antigravity.google/oauth-callback` | `Google Antigravity` | Manual `oauth` credentials, CIMD, or DCR |
| **[Remote Agents](/docs/remote-agents)** (`antigravity.google.com`) | `https://antigravity.google.com/oauth/callback` | `Google Antigravity Remote` | Pre-registered OAuth client or DCR |

Configure your OAuth authorization server based on how it handles client registration and redirect URIs:

*   **Open Dynamic Client Registration (RFC 7591)**: If your authorization server exposes a `registration_endpoint` and accepts any `https://` redirect URI, no manual allowlist entry or pre-registered client is needed. Antigravity dynamically registers its own client (`Google Antigravity` locally and `Google Antigravity Remote` on Remote Agents) and sends the matching callback URI automatically.
*   **Dynamic Client Registration with a redirect URI allowlist**: If your authorization server restricts `redirect_uris` during registration, allowlist **both** `https://antigravity.google/oauth-callback` (local surfaces) and `https://antigravity.google.com/oauth/callback` (Remote Agents) so sign-in succeeds across every surface.
*   **No Dynamic Client Registration**: Register **both** redirect URIs (`https://antigravity.google/oauth-callback` and `https://antigravity.google.com/oauth/callback`) on your OAuth client. On local surfaces, you can alternatively support [CIMD](#client-id-metadata-document-cimd) or let users supply manual `oauth` credentials in `mcp_config.json`. Because Remote Agents does not use CIMD, servers without DCR require a pre-registered OAuth client for Remote Agents (for published Marketplace plugins, see [OAuth for local surfaces and Remote Agents](/docs/build-plugins#oauth-for-local-surfaces-and-remote-agents)).

### Client ID Metadata Document (CIMD)

Antigravity publishes its [OAuth Client ID Metadata Document](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document) for local surfaces (Antigravity App, Antigravity CLI, and Antigravity IDE 2.6.0 or later) at the following URL (Remote Agents uses Dynamic Client Registration or a pre-registered OAuth client instead of CIMD):

```text
https://antigravity.google/oauth/client-metadata.json
```

MCP servers and OAuth authorization servers can use CIMD to authenticate local Antigravity clients without requiring dynamic client registration or manual per-user `clientId` setup:

1.  Advertise `"client_id_metadata_document_supported": true`, `"code_challenge_methods_supported": ["S256"]` (PKCE is required), and a non-empty `issuer` in your authorization server metadata (`/.well-known/oauth-authorization-server` or `/.well-known/openid-configuration`).
2.  When initiating the OAuth flow, Antigravity sends `client_id=https://antigravity.google/oauth/client-metadata.json`, `redirect_uri=https://antigravity.google/oauth-callback`, an `S256` PKCE challenge, and the RFC 8707 `resource` parameter in the authorization and token requests.
3.  Your authorization server can either fetch and validate the JSON document from `https://antigravity.google/oauth/client-metadata.json` dynamically, or pre-allowlist that URL as a public client ID with `https://antigravity.google/oauth-callback` as the redirect URI.

**View served `client-metadata.json`:**

```json
{
  "client_id": "https://antigravity.google/oauth/client-metadata.json",
  "client_name": "Google Antigravity",
  "client_uri": "https://antigravity.google",
  "logo_uri": "https://antigravity.google/assets/image/brand/antigravity-icon__full-color.png",
  "redirect_uris": [
    "https://antigravity.google/oauth-callback"
  ],
  "grant_types": [
    "authorization_code",
    "refresh_token"
  ],
  "response_types": [
    "code"
  ],
  "token_endpoint_auth_method": "none"
}
```

## Tool design and runtime behavior

Keep these Antigravity runtime behaviors in mind when designing your server’s tools:

*   **Lazy loading by default:** Antigravity caches each tool’s schema to disk and sends only tool names in the system prompt until the agent needs a tool. Give every tool a clear, descriptive name so the agent picks the right tool on the first try (see [Tool loading: lazy vs. eager](/docs/mcp#tool-loading-lazy-vs-eager)).
*   **Dynamic tool updates:** If your server adds, removes, or updates tools at runtime, emit `notifications/tools/list_changed`—Antigravity automatically re-fetches `tools/list` without requiring a restart.
*   **Timeouts:** By default, Antigravity waits up to 5 minutes to connect and 3 minutes per tool call. For longer-running operations, return progress or document a higher `timeoutSeconds` value (see [MCP server timeouts](/docs/mcp#mcp-server-timeouts)).
*   **Plain-text fallbacks for UI tools:** If your tools return [MCP App](/docs/mcp-apps) `ui://` views, also return clear plain-text `content` so non-UI surfaces like Antigravity CLI work cleanly.

## Test and distribute your server

*   **Test locally in Antigravity App:** Open **Plugins** > **Installed** > **MCP Servers** > **Add MCP Server** (**+**) > **\+ Custom** for remote servers, or edit `~/.gemini/config/mcp_config.json` for local `stdio` servers.
*   **Test locally in Antigravity CLI:** Run `agy mcp add <name> <commandOrUrl>` and inspect connection state and tool calls interactively with `/mcp`.
*   **Package as a plugin:** Bundle `mcp_config.json` with skills, rules, and hooks so teammates or Marketplace users can install your server in one click. See [Build plugins](/docs/build-plugins#mcp-servers).

## Next steps

*   [Model Context Protocol (MCP)](/docs/mcp): Connect, authenticate, and configure MCP servers across Antigravity surfaces.
*   [MCP Apps](/docs/mcp-apps): Attach interactive HTML views to MCP tools in the Antigravity App.
*   [Build plugins](/docs/build-plugins): Package your MCP server into a shareable or Marketplace plugin.