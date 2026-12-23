#### Cloud Agents

# HTTP secrets

HTTP secrets keep API tokens and other HTTP credentials off the Cloud Agent VM. Inside the VM, environment variables hold inert placeholders; when the agent sends a request carrying that placeholder to the configured host, the egress proxy outside the VM replaces the placeholder with the real credential before forwarding the request. For non-HTTP secrets or short-lived cloud roles, see [Secrets & network](/build/agents-window/cloud-agent/security-network#secret-protection) and [OIDC tokens](/build/agents-window/cloud-agent/identity).

> [!NOTE]
> Early access
>
> HTTP secrets are rolling out to early-access teams. To request access for your team, email [support@x.ai](mailto:support@x.ai) or contact your Grok Build account team.

## How it works

1. You add an HTTP secret in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/secrets) with a variable name, target host, authentication scheme, and credential value.
2. When a managed Linux Cloud Agent starts, Grok Build populates the variable with an inert placeholder (`cursor-http-secret-<26 base32 characters>`). The real value never enters the VM.
3. When a process in the VM sends an HTTPS request to the secret's exact host with that placeholder in the configured header, the egress proxy outside the VM replaces it with the real credential and forwards the request.
4. If the agent prints the variable, logs a header, commits it to Git, or sends it to another domain, only the placeholder is exposed.

The egress proxy terminates TLS only for hosts that have an HTTP secret rule, using a managed interception CA installed in the VM's trust store. Traffic to all other hosts remains end-to-end encrypted. Clients that pin TLS certificates for a target host fail verification while an HTTP secret is attached to that host.

## Add an HTTP secret

HTTP secrets appear in the **Secrets** table alongside environment variables, runtime secrets, and build secrets across team, personal, and environment scopes. Search the table by secret name or host.

1. **Open the Secrets tab**

   Open [Grok Dashboard → Cloud Agents → Secrets](https://grok.com/dashboard/cloud-agents/secrets) for team or personal secrets, or open an environment's **Secrets** tab for an environment-scoped secret. Select **New HTTP secret**.

2. **Choose a scheme and host**

   Select **Bearer**, **Basic**, or **Custom header**. Enter the environment variable **Name** and exact **Host** (for example, `api.vendor.example.com`), then confirm the outgoing format in **Sent as**.

3. **Save the credential**

   Enter the **Value** (or **Username** and optional **Password** for `Basic`) and select **Add secret**. Grok Build encrypts the value and never displays it again.

Open a row's `...` menu and select **View details** to inspect and copy the secret's name, scheme, host, outgoing header format, and placeholder values. Read-only viewers can also open **View details**.

Scheme and host can't be changed after creation, and an HTTP secret can't be converted back to another secret type. Delete the secret and create a new one to change either setting.

### Migrate an existing secret

To convert an existing runtime secret or environment variable to an HTTP secret without re-entering its value, open its `...` menu and select **Migrate to HTTP secret**. Pick the scheme and target host, and Grok Build re-encrypts the stored value as an HTTP secret. Build secrets can't be migrated.

## Authentication schemes

| Scheme | Outgoing header | Environment variables in VM | Requirements |
| :--- | :--- | :--- | :--- |
| `Bearer` | `Authorization: Bearer <value>` | `$NAME` | Value required. |
| `Basic` | `Authorization: Basic base64(<username>:<password>)` | `$NAME` and `$NAME_USERNAME` | Username required (1–255 printable ASCII characters, no `:`). Password optional. |
| `Custom header` | `<Header-Name>: <prefix><value>` | `$NAME` | Header name required (1–128 HTTP token characters). Optional prefix up to 64 printable ASCII characters (no leading space or `{{`). |

Inside the VM, pass the placeholder environment variable to your HTTP client as if it were the real credential:

```bash
# Bearer
curl -H "Authorization: Bearer $VENDOR_API_TOKEN" https://api.vendor.example.com/v1/status

# Basic
curl -u "$ARTIFACT_REGISTRY_USERNAME:$ARTIFACT_REGISTRY" https://registry.acme.example.com/packages

# Custom header
curl -H "X-Api-Key: $ACME_API_KEY" https://api.acme.example.com/v1/projects
```

### Validation rules

* Host must be an exact fully qualified domain name (1–253 characters, at least two DNS labels). Wildcards, IP literals, schemes, ports, and paths aren't accepted.
* Secret values must be 1–4,096 printable ASCII characters with no leading or trailing spaces, and the formatted outgoing header value must stay within 4,096 characters.
* Custom header names can't use hop-by-hop or framing headers: `host`, `content-length`, `transfer-encoding`, `connection`, `keep-alive`, `te`, `trailer`, `upgrade`, or any `proxy-*` header.
* HTTP secrets apply to all repositories in their scope and can't be narrowed to specific repositories. Bulk **Change repositories** is disabled when an HTTP secret is selected, while bulk **Delete** works across mixed secret types.

## Network access and precedence

HTTP secrets work under every [network access mode](/build/agents-window/cloud-agent/security-network#access-modes): **Allow all network access**, **Default + allowlist**, and **Allowlist only**.

In **Default + allowlist** and **Allowlist only** modes, an HTTP secret doesn't widen your egress allowlist. Add the secret's host to your allowlist as well, or outbound requests to that host are blocked before credential injection runs.

Scope precedence matches other Cloud Agent secrets: environment secrets override personal secrets, and personal secrets override team secrets for the same variable name.

## Limitations

* Managed Linux Cloud Agents only. Windows Cloud Agent VMs don't receive HTTP secret rules.
* Environment builds and Dockerfile builds exclude HTTP secrets. Use [Build Secrets](/build/agents-window/cloud-agent/security-network#build-secrets) for Dockerfile `RUN` steps, or runtime secrets when an environment `install` script requires a credential.
* [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted/pool#cli-reference) exclude HTTP secrets when syncing secrets with `--sync-dashboard-secrets`, because traffic from self-hosted workers doesn't pass through Grok Build's egress proxy.
* Running agents keep the HTTP secrets they started with. Start a new agent to pick up added, deleted, or rotated HTTP secrets.
* The Cloud Agents API can't create or update HTTP secrets yet: [`GET /v1/secrets`](/build/agents-window/cloud-agent/api/endpoints#list-secrets) lists them with `type: "http_secret"` and `DELETE` removes them, while `PUT` endpoints reject setting or modifying HTTP secrets.

## FAQ

**Why does a client with certificate pinning fail on an HTTP secret host?**

To replace the placeholder in the HTTP header, the egress proxy terminates TLS for hosts with an HTTP secret rule using a managed CA installed in the VM's system trust store. Standard TLS clients trust that CA, while clients with pinned certificates reject the proxied certificate. Hosts without an HTTP secret rule aren't intercepted.

**What happens if an agent sends the placeholder to another domain?**

The egress proxy injects the real credential only on requests to the secret's exact configured host. Requests to any other domain—as well as logs, transcripts, and commits—contain only the `cursor-http-secret-...` placeholder.

**Can I change an HTTP secret's host or scheme after creating it?**

No. Scheme and host are immutable after creation, and an HTTP secret can't be converted back to a runtime secret or environment variable. Delete the secret and add a new one instead.

## Related pages

* [Secrets & network](/build/agents-window/cloud-agent/security-network) for environment variables, runtime secrets, build secrets, and network egress modes.
* [Security overview](/build/agents-window/cloud-agent/security) for Cloud Agent isolation, encryption, and prompt-injection defenses.
* [OIDC tokens](/build/agents-window/cloud-agent/identity) for short-lived JWTs and cloud role federation.
* [Cloud Agents settings](/build/agents-window/cloud-agent/settings) for workspace admin settings and environment management.
