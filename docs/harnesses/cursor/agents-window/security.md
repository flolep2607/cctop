#### Security

# Security overview

Grok Build's access controls answer four questions: who a person is, what a credential can do, where a request comes from, and what happened afterward. Team and organization admins manage these controls from the dashboard and the APIs that back them.

Most of these controls live on the **Security** and **API Keys** pages of the organization or team [dashboard](https://grok.com/dashboard). You need the admin role on that team or organization to change them.

## How the controls fit together

| Layer | What it controls | Where to read more |
| :--- | :--- | :--- |
| **Identity** | Who can sign in, and how accounts are created and removed. | [SSO](/build/agents-window/account/teams/sso), [SCIM](/build/agents-window/account/teams/scim), [Identity and access management](/build/agents-window/enterprise/identity-and-access-management) |
| **Credentials** | What a script, service, or integration can do without a person present. | [API keys and service tokens](/build/agents-window/security/api-keys), [Service accounts](/build/agents-window/account/enterprise/service-accounts) |
| **Sessions** | Where each person is signed in, and how to end that access. | [Session management](/build/agents-window/security/sessions) |
| **Network** | Which addresses can reach Grok Build, and which destinations agents can reach. | [Network controls](/build/agents-window/security/network-controls) |
| **OAuth applications and trusted issuers** | Which third-party apps can act for users who approve them, and which of your own backends can mint tokens for your team and its members. | [OAuth applications](/build/agents-window/security/oauth-applications), [Trusted issuers](/build/agents-window/security/trusted-issuers) |
| **Workloads** | How machines prove who they are without a stored secret. | [Workload identity](/build/agents-window/security/workload-identity) |
| **Audit** | A record of security events and admin changes. | [Audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs) |

## Identity

Identity is the base layer. Connect your identity provider with [SSO](/build/agents-window/account/teams/sso) so people sign in with accounts you control, and provision them with [SCIM](/build/agents-window/account/teams/scim) so access ends when someone leaves. Roles decide who can change security settings. See [Members and roles](/build/agents-window/account/teams/members).

## Credentials

A credential acts without a person present, so each one should do one job. Grok Build API keys carry a set of permissions and an expiry date that you choose when you create them. Service accounts give automation its own identity that isn't tied to an employee.

Start with [API keys and service tokens](/build/agents-window/security/api-keys).

## Sessions

Every sign-in creates a session on one client: a browser, the desktop app, the TUI, or the mobile app. Members can review and revoke their own sessions. Admins can do the same for members of their team or organization.

See [Session management](/build/agents-window/security/sessions).

## Network

Two kinds of controls apply to network traffic, and they point in opposite directions:

* **Inbound.** The IP allowlist limits the addresses your members can sign in and call Grok Build from.
* **Outbound.** Network access settings limit the destinations that agents can reach.

See [Network controls](/build/agents-window/security/network-controls).

## OAuth applications and trusted issuers

Software outside Grok Build can act for a user within the scopes you allow. The two differ in who approves the access.

* **OAuth applications.** A partner or internal app sends the user to a Grok Build consent page and receives tokens for the access they approve. Use one when the app serves users outside your team or organization, or when each user must consent. See [OAuth applications](/build/agents-window/security/oauth-applications).
* **Trusted issuers.** Your own identity provider or backend signs a short JWT, and Grok Build exchanges it for an access token that lasts an hour at most. The token works only inside the team or organization that owns the issuer, for example to [sign a member in to the CLI](/build/agents-window/security/trusted-issuers/cli) on a machine you run. An admin chooses the scopes and token lifetime, and that setup is the approval: members don't see a consent page. See [Trusted issuers](/build/agents-window/security/trusted-issuers).

## Workloads

A machine can present a signed OIDC token in place of a stored key. Cloud Agents use one to reach your cloud, and a self-hosted pool controller uses one to sign in to Grok Build.

See [Workload identity](/build/agents-window/security/workload-identity).

## Audit

Audit logs record supported sign-in, credential, and security-setting events. Changes to trusted identities don't appear in audit logs yet. Review available events in the dashboard, pull them through the Admin API, or stream them to your SIEM. See [Audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs).

## Related

* [Security and privacy hardening](/build/agents-window/enterprise/security-hardening) for a recommended configuration across the whole product.
* [Privacy and data governance](/build/agents-window/enterprise/privacy-and-data-governance) for how Grok Build handles your code and data.
* [Tenancy restriction](/build/agents-window/enterprise/tenancy-restriction) for limiting your network to approved Grok Build teams.
* [Agentic settings](/build/agents-window/account/teams/agentic-settings) for viewing and updating team settings in chat with web approval and audit logs.
* [Agent security](/build/agents-window/agent/security) and [Cloud Agent security](/build/agents-window/cloud-agent/security) for how agents are sandboxed.
