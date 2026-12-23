#### Security

# Trusted issuers

A trusted issuer is your own identity provider or backend, registered with Grok Build by an admin. Use one to sign your members in to the legacy CLI (`cursor-agent`) and the SDK on machines you run, such as self-hosted VMs, without storing an API key on them.

For each access token, your issuer signs one JWT with its private key, and Grok Build exchanges it for a short-lived access token. The assertion proves the request comes from your issuer and names who the token is for (`sub`), the scopes, and the mint mode. It lasts at most 60 seconds.

Three rules apply to every issuer:

* **Same tenant only.** An issuer belongs to one team or organization. It mints tokens only for that owner and its members, never for another team's users.
* **No consent step.** Setting up the issuer is the approval. Members don't see a consent page.
* **Admin-set limits.** An admin chooses who the issuer can act as, the scopes, and the token lifetime. No access token lasts longer than one hour.

Grok Build holds only your public keys. Your private key never leaves your server.

## When to use a trusted issuer

Use a trusted issuer when your backend and the people it acts for belong to the same team or organization. Access that crosses tenants, or that needs a user's consent, belongs to an [OAuth application](/build/agents-window/security/oauth-applications).

| | Trusted issuer | [OAuth application](/build/agents-window/security/oauth-applications) | [Trusted identity](/build/agents-window/security/workload-identity) |
| :--- | :--- | :--- | :--- |
| **Best for** | Your backend, minting tokens for your own team and its members | An app that users from any team can connect | A self-hosted pool controller with no stored key |
| **Who approves access** | An admin, once, at setup | Each user, on a consent page | An admin, once, at setup |
| **Who it acts as** | A member, a team, or a service account of the owner | Any user who approves the app | One service account, for one pool controller |
| **Proof** | JWTs signed with a key you register | A client secret | An OIDC token from your platform |
| **Renewal** | Sign and exchange again, or opt in to refresh tokens | Rotating refresh tokens | Present a new OIDC token |

## How it works

1. An admin creates the issuer, chooses its scopes and lifetimes, and registers its public key.
2. Your backend authenticates the member its own way, then signs one assertion that names the member, the scopes, and the mint mode.
3. Your backend posts it to the token endpoint. Grok Build verifies it, checks the member against the issuer's owner, and returns an access token.
4. The member's CLI or SDK uses the token as its API key. Before it expires, your backend signs a new assertion and exchanges again.

See [Token exchange](/build/agents-window/security/trusted-issuers/token-exchange) for the assertion, the request, and the errors, and [CLI sign-in](/build/agents-window/security/trusted-issuers/cli) for renewal.

## Mint modes

A mint mode decides who a token acts as. An issuer allows one or more modes, and each mode has its own scopes and maximum token lifetime.

| Mode | The token acts as | Scopes it can carry |
| :--- | :--- | :--- |
| **On behalf of a member** | One active member of the team or organization that owns the issuer | Team scopes, organization scopes on an organization's issuer, and `cli:session` on a team's issuer |
| **Team-level** | A team that is the owner, or that belongs to the owning organization | Team API key scopes |
| **Admin-owned service token** | A team service account inside the owner | Team API key scopes |

Most issuers need only **On behalf of a member**. It's the only mode that can sign in to the CLI and SDK, and the only one that can issue refresh tokens. CLI and SDK sign-in needs an issuer that a team owns: an organization's issuer can't mint `cli:session`.

A member-mode token is scoped to one member:

* **Membership is required.** On a team's issuer, the member must belong to that team, or be an admin of the organization the team belongs to. On an organization's issuer, the member must belong to that organization. A CLI session checks this again while it runs.
* **The team comes from the issuer.** A token from a team's issuer always works in that team, whatever other teams the member belongs to. A CLI session can't switch to another team.
* **Team policy applies.** If a team the member belongs to turns off **Allow personal API key creation**, the issuer can't mint tokens on behalf of that member.

## Before you start

* **Role.** You need permission to manage API keys for the owner: a team admin for a team's issuers, or an organization admin for an organization's issuers.
* **A signing key.** Create an RSA or EC key pair on your server. See [Signing keys](/build/agents-window/security/trusted-issuers/token-exchange#signing-keys).
* **A way to identify members.** Your backend names each member by their user ID: the `user_…` value that the Admin API's [Get Team Members](/build/agents-window/account/teams/admin-api#get-team-members) endpoint returns as `id`. Map your own user records to these IDs before the first exchange.

## Set up an issuer

Issuers live under **Trusted issuers** on the [API Keys](https://grok.com/dashboard/api-keys) page of the team or organization dashboard. Grok Build may ask you to sign in again before you create or change an issuer.

1. **Open the create page**

   Under **Trusted issuers**, select **Create issuer** or **New trusted issuer**. On the **Create trusted issuer** page, enter a **Name**.

2. **Choose mint modes and lifetimes**

   Under **Allowed mint modes**, select each mode the issuer needs. Set the maximum token lifetime for each one. To let clients renew without your backend, turn on **Issue refresh tokens** for member mode.

3. **Choose scopes**

   Under **Scopes**, select the scopes each mode can mint. For CLI and SDK sign-in, select `cli:session` for member mode. Only a team's issuer offers it.

4. **Create the issuer and copy the client key**

   Select **Create issuer**, then copy the **Client key** into your backend's configuration. Client keys start with `authority_client_`.

5. **Register a public key**

   Select **Manage keys** or **Register key** in the issuer's menu. Paste one public JWK or upload a JWK file, then select **Register key**.

### Issuer settings

| Setting | Default | Rules |
| :--- | :--- | :--- |
| **Name** | None | Identifies the issuer in the dashboard. |
| **Allowed mint modes** | None | At least one. See [Mint modes](#mint-modes). |
| **Maximum token lifetime** | 3,600 seconds | Set for each mode, in seconds. At most 3,600. |
| **Scopes** | None | 1 to 32 for each mode. A token can carry only its mode's scopes. |
| **Issue refresh tokens** | Off | Member mode only. See [Refresh tokens](/build/agents-window/security/trusted-issuers/cli#use-a-refresh-token). |
| **Maximum refresh token lifetime** | 2,592,000 seconds (30 days) | Shown when refresh tokens are on. At most 30 days. |
| **Grant lifetime** | 7,776,000 seconds (90 days) | How long Grok Build keeps the record that lets the issuer act for one member. An exchange with a signed assertion renews a grant that is close to expiry. At most 365 days. |
| **Public keys** | None | Up to 5 active keys. Required before the first exchange. |

Grok Build verifies your JWTs against the keys you register. It doesn't fetch keys from a JWKS URL, and there is no issuer URL or claim mapping to configure. To rotate a key, register the new one before you stop signing with the old one.

### Edit an issuer

Open the issuer's menu and select **Edit issuer**, or select **Edit** on the issuer. The client key stays the same. Most changes apply to new exchanges. These apply to tokens that are already issued:

* **Removing team-level or service token mode, or one of its scopes.** Tokens that relied on it are refused at their next use.
* **Turning off refresh tokens, or removing member mode.** Refreshes are refused while it's off. If you turn it back on, refresh tokens that haven't expired work again. To end them for good, select **Revoke grants**.
* **Removing a member scope.** The next refresh leaves that scope out. If no scope is left, the refresh is refused.

Member-mode access tokens that are already issued keep working until they expire, up to an hour later. To stop them sooner, select **Revoke grants**.

### Disable or delete an issuer

Each issuer has these actions in its menu. **Revoke key** is in the issuer's key list.

| Action | Effect on the issuer | Effect on existing tokens |
| :--- | :--- | :--- |
| **Disable issuer** | Exchanges are refused. Keys are kept. **Enable issuer** turns it back on. | Tokens stop working while the issuer is disabled. |
| **Revoke grants** | The issuer stays enabled, and the next exchange for a member starts a new grant. | Every access token and refresh token is revoked. |
| **Revoke key** | The key stops verifying JWTs. | Every access token and refresh token is revoked, including tokens from exchanges signed with its other keys. |
| **Revoke issuer** | Permanent. This is how you delete an issuer. It can't be edited or enabled again. | Every access token and refresh token is revoked. |

A disabled or revoked issuer can take up to 30 seconds to stop a CLI session that is already running.

## Token lifetime and scopes

| Limit | Value |
| :--- | :--- |
| Access token lifetime | 1 hour at most, and never longer than the mode's maximum. Set `expires_in` in the request to ask for less. |
| Refresh token lifetime | 30 days at most for each refresh token. Member mode only, and off by default. |
| Scopes for each mode | 1 to 32 |
| Active signing keys | 5 for each issuer |
| Scopes that are never available | `agent:*`, Cloud Agent scopes, `grok-bot:connect`, and `grok-bot:session` |

Agent scopes aren't available yet. A request for one is refused with `invalid_scope`, in every mode.

A token can't do more than the member, team, or service account it acts as.

## Operate an issuer safely

* **Keep the private key in a KMS or HSM.** Sign through the key service, and never export the key. Anyone who holds it can mint tokens for any member of the owner. If a key is exposed, revoke it and register a new one.
* **Authenticate the member first.** Grok Build trusts the member your backend names. Sign an assertion only for a member your backend has verified.
* **Allow only what you use.** Turn on the mint modes and scopes one job needs.
* **Keep tokens short.** Choose a short maximum lifetime, and let a [token command](/build/agents-window/security/trusted-issuers/cli#use-a-token-command) renew tokens.
* **Treat refresh tokens as secrets.** A refresh token is a bearer credential: anyone who holds it can get access tokens for that member. Leave refresh tokens off unless a client can't run a token command.
* **Call from known addresses.** Exchanges are checked against [IP allowlists](/build/agents-window/security/network-controls#ip-allowlist). Make sure your backend's egress addresses are on them.
* **Review the audit log.** Each exchange and refresh is recorded for the issuer's owner, with who the token acts as. See [Audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs).

## Related

* [Token exchange](/build/agents-window/security/trusted-issuers/token-exchange)
* [CLI sign-in](/build/agents-window/security/trusted-issuers/cli)
* [OAuth applications](/build/agents-window/security/oauth-applications)
* [API keys and service tokens](/build/agents-window/security/api-keys)
* [Workload identity](/build/agents-window/security/workload-identity)
* [Security overview](/build/agents-window/security)
