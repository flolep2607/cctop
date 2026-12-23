#### Enterprise

# Security and privacy hardening

Harden your Grok Build deployment with these security and privacy controls. Each control has a recommendation and a link to the doc where you configure it.

## Shared responsibility

Grok Build and your team share responsibility for a secure deployment. Grok Build builds, secures, and operates the platform. You decide how to configure and adopt it for your environment. For Grok Build's own posture, see the [Trust Center](https://trust.cursor.com/), [Security page](https://cursor.com/security), and [Data Use](https://cursor.com/data-use) policies.

* **Grok Build handles** platform security, encryption, infrastructure, certifications, and the contractual commitments documented in the Trust Center.
* **You configure** identity, privacy enforcement, agent controls, extensibility trust, and monitoring.
* Layer controls for defense in depth: pair best-effort guardrails (Auto-review, allowlists, `.cursorignore`) with deterministic ones (approvals, hooks, sandboxing) rather than relying on a single layer.
* Most **enforcement** levers here (org-wide policies, MDM, SIEM streaming) are **Enterprise** features set in the [team dashboard](/build/agents-window/account/teams/dashboard) or through MDM. Per-user controls such as `.cursorignore` and Run Mode defaults apply more broadly.

## Admin quickstart

Do these first. Regulated orgs have more to set, like Cloud Agent retention windows under [Data retention and deletion](#data-retention-and-deletion).

1. Enforce **[Privacy Mode](/build/agents-window/enterprise/privacy-and-data-governance#privacy-mode-enforcement)** org-wide so members can't disable Privacy Mode or its zero data retention commitments for Grok Build-routed models.
2. Set the org **[Run Mode policy](/build/agents-window/agent/security/run-modes#run-mode)** to **Auto-review** (not Run Everything) and enable [sandboxing](/build/agents-window/agent/security/run-modes#sandboxing).
3. Distribute **[hooks](/build/agents-window/hooks#team-distribution)** for enforcement and logging across the team.
4. Apply **[network allowlisting](/build/agents-window/enterprise/network-configuration#ip-allowlisting)** and exclude Grok Build domains from [SSL inspection](/build/agents-window/enterprise/network-configuration#ssl-inspection-and-dlp). For Grok Bot, apply those exclusions on every [proxy profile](/grok-bot/proxies). Set **[Cloud Agent network egress](/build/agents-window/cloud-agent/security-network#network-access)** if you use Cloud Agents.
5. Set a **[Rules](/build/agents-window/rules#team-rules)** baseline for steering, knowing rules are non-deterministic.
6. Govern **[plugins](/build/agents-window/plugins)** and **[MCP servers](/build/agents-window/enterprise/model-and-integration-management#mcp-allowlist)** by reviewing what they install and approving trusted sources.
7. Add **[`.cursorignore`](/build/agents-window/reference/ignore-file)** entries for secrets and regulated paths.
8. Lock identity with **[SSO](/build/agents-window/account/teams/sso)**, **[SCIM](/build/agents-window/account/teams/scim)**, and **[Allowed Team IDs](/build/agents-window/enterprise/identity-and-access-management#allowed-team-ids)** (MDM); restrict **[extensions](/build/agents-window/enterprise/identity-and-access-management#allowed-extensions)**, set an **[install cooldown](/build/agents-window/help/customization/extensions#marketplace-install-cooldown)** (and optional [signature verification](/build/agents-window/help/customization/extensions#extension-signature-verification)), and keep clients on a [supported version](/build/agents-window/enterprise/deployment-patterns#minimum-versions).
9. Decide which **[models](/build/agents-window/enterprise/model-and-integration-management#model-access-control)** your organization allows and restrict the rest; restrict **[personal API keys (BYOK)](/build/agents-window/enterprise/model-and-integration-management#restrict-personal-api-keys-byok-controls)** if you rely on Grok Build's ZDR agreements.
10. Periodically review and stream **[audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs)** to your SIEM.
11. For encryption with your own keys, enable **[CMEK](/build/agents-window/enterprise/privacy-and-data-governance#data-encryption)** when your compliance program requires it (Cloud Agent data).
12. If you use Grok Bot, apply its **[recommended configuration](/grok-bot/teams-and-enterprises#recommended-configuration)**: an allowlist [network policy](/grok-bot/security/network-and-connectivity#network-access) with **Apply to MCP servers**, [Enforce Auto-review](/grok-bot/teams-and-enterprises#rules-and-approvals) with team rules, [Execution on Local Computer](/grok-bot/teams-and-enterprises#agent-capabilities) set to **Never allow**, and [Action Recording](/grok-bot/teams-and-enterprises#logging-and-audit). Details are in the [Grok Bot](#grok-bot) section.

## Identity and access

Control who signs in and on which device.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **SSO and SCIM** | Centralize authentication and automate user deprovisioning. | [SSO](/build/agents-window/account/teams/sso), [SCIM](/build/agents-window/account/teams/scim) |
| **Member sessions** | Review where members are signed in and use **Sign out everywhere** to end all of a member's sessions during offboarding or an incident. | [Sessions](/build/agents-window/security/sessions#manage-member-sessions) |
| **Fine-grained API keys** | Give each key only the permissions its job needs and set an expiry. Replace legacy keys that carry broad access. | [API keys](/build/agents-window/security/api-keys#fine-grained-and-legacy-keys) |
| **Allowed Team IDs** | Block personal accounts on corporate devices via MDM so Privacy Mode always applies. | [Identity](/build/agents-window/enterprise/identity-and-access-management#allowed-team-ids) |
| **Tenancy restriction** | Send `x-cursor-allowed-tenants` from a TLS-terminating proxy so this network only accepts listed organizations and teams. | [Tenancy restriction](/build/agents-window/enterprise/tenancy-restriction) |
| **Allowed Extensions** | Allowlist trusted publishers; any entry blocks the rest unless you add `"*": true`. | [Extensions](/build/agents-window/enterprise/identity-and-access-management#allowed-extensions) |
| **Extension install cooldown** | Defer extension installs and updates until a marketplace version has been public for a set number of hours (enforced fleet-wide), with optional signature verification, to blunt short-lived malicious uploads. | [Cooldown](/build/agents-window/help/customization/extensions#marketplace-install-cooldown), [Signatures](/build/agents-window/help/customization/extensions#extension-signature-verification) |
| **Supported version** | Keep clients current and manage updates with the `UpdateMode` MDM policy. | [Versions](/build/agents-window/enterprise/deployment-patterns#minimum-versions) |
| **Workspace Trust** | Enforce through MDM so untrusted folders open in restricted mode. Restricted mode limits AI features; use it for truly untrusted trees, not day-to-day repos. | [Workspace Trust](/build/agents-window/enterprise/identity-and-access-management#workspace-trust) |

## Privacy and data

Control how your code and data are handled.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Privacy Mode** | Enforce org-wide so members can't disable Privacy Mode or its ZDR commitments for Grok Build-routed models; on by default for Enterprise. See exceptions under BYOK and models with provider retention. | [Privacy](/build/agents-window/enterprise/privacy-and-data-governance#privacy-mode-enforcement) |
| **Personal API keys (BYOK)** | Restrict them; with your own keys, zero data retention is subject to your own agreement with the model provider, not Grok Build's. | [BYOK](/build/agents-window/enterprise/model-and-integration-management#restrict-personal-api-keys-byok-controls) |
| **CMEK** | Encrypt Cloud Agent data with your own key when your compliance program requires customer-managed keys. | [CMEK](/build/agents-window/enterprise/privacy-and-data-governance#data-encryption) |
| **Model access** | Approve specific models for use by your organization. Non-ZDR models require admin approval. | [Models](/build/agents-window/enterprise/model-and-integration-management#model-access-control) |
| **Repository blocklist or allowlist** | Keep sensitive repos out of the editor and the CLI, or allow only approved ones. | [Blocklist and allowlist](/build/agents-window/enterprise/model-and-integration-management#repository-blocklist-and-allowlist) |
| **Protected Git Scopes** | Add an organization-level lock on top of the per-user Git check so only your teams use those repos with [Cloud Agents](/build/agents-window/cloud-agent), [automations](/build/agents-window/cloud-agent/automations), and [Bugbot](/build/agents-window/bugbot). | [Scopes](/build/agents-window/enterprise/model-and-integration-management#protected-git-scopes) |

Also see [HIPAA BAA](/build/agents-window/enterprise/baa) and [Cyber Safeguards](/build/agents-window/account/enterprise/cyber-safeguards) when those apply to your deployment.

## Data retention and deletion

You and your users have several ways to manage your data.

| Mechanism | What it covers | How |
| :--- | :--- | :--- |
| **Individual account deletion** | That user's account and associated data; removed within 30 days. Does not by itself complete enterprise tenant offboarding. | [My Settings](https://grok.com/dashboard/my-settings) → Danger zone → Delete account ([guide](/build/agents-window/help/account-and-billing/delete-account)) |
| **Data subject requests** | Personal Data access, correction, or deletion requests (DSAR). | Email [support@x.ai](mailto:support@x.ai) to exercise privacy rights ([Privacy Policy](https://cursor.com/privacy)) |
| **Shared chats and canvases** | Published share links. | Delete from the dashboard ([shared chats](https://grok.com/dashboard/shared-resources/chats), [shared canvases](https://grok.com/dashboard/shared-resources)) |
| **Shared transcript retention (Enterprise)** | Your team's shared transcripts older than the period you choose (30 to 365 days). Their links stop working. Off by default. | [Team Settings](https://grok.com/dashboard/workspace-settings) → **Sharing** → **Shared transcript retention** |
| **Cloud Agent deletion** | An agent's conversation transcript and artifacts, on demand. | [Delete Agent API](/build/agents-window/cloud-agent/api/endpoints#delete-an-agent-permanently) |
| **Automatic expiry** | Cloud Agent snapshots (30 days inactivity). | Automatic, no action needed ([snapshots](/build/agents-window/cloud-agent/security-network#data-retention)) |
| **Enterprise retention windows** | Cap Cloud Agent data retention (Indefinite or 90 days). | [Cloud Agent retention](/build/agents-window/cloud-agent/security-network#cloud-agent-retention-policies); contact sales for other windows |
| **Contract termination (Enterprise)** | Return or deletion of personal data for the enterprise engagement. | Governed by the [DPA](https://cursor.com/terms/dpa); coordinate with your account team |

## Agent runtime and deterministic controls

The hard boundaries on what agents can do. Steering belongs with these, never instead of them.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Auto-review (Run Mode)** | Prefer it over Run Everything; it runs allowlisted calls, sandboxes shell commands when it can, and routes the rest through a best-effort classifier, so combine it with hooks. | [Run Modes](/build/agents-window/agent/security/run-modes#run-mode), [Sandboxing](/build/agents-window/agent/security/run-modes#sandboxing) |
| **Network allowlisting** | Allowlist Grok Build domains and set per-server MCP network policy; exclude those domains from SSL inspection so users don't disable security to "make it work." | [Network](/build/agents-window/enterprise/network-configuration#ip-allowlisting), [SSL inspection](/build/agents-window/enterprise/network-configuration#ssl-inspection-and-dlp), [MCP network](/build/agents-window/enterprise/model-and-integration-management#per-server-network-controls), [Proxies](/grok-bot/proxies) |
| **Cloud Agent network egress** | Restrict Cloud Agents' outbound access with Default + allowlist or Allowlist-only modes; Enterprise admins can lock the policy org-wide. | [Cloud Agent network](/build/agents-window/cloud-agent/security-network#network-access) |
| **Cloud Agent OIDC tokens** | Federate Grok Build-managed Cloud Agent VMs into AWS, GCP, Azure, or custom OIDC verifiers with short-lived JWTs instead of long-lived cloud keys. | [OIDC tokens](/build/agents-window/cloud-agent/identity) |
| **Private connectivity** | Reach private source control through PrivateLink or Cloudflare Tunnel, and align Grok Build traffic with your endpoint security (AV/EDR/DLP). | [Connectivity](/build/agents-window/cloud-agent/private-connectivity), [Endpoint](/build/agents-window/enterprise/endpoint-security) |
| **Hooks** | Enforce and observe at agent lifecycle points (block commands, scrub secrets, audit); distribute by MDM or cloud and set `failClosed` for critical hooks. | [Hooks](/build/agents-window/hooks#team-distribution) |
| **Integrate your own tools** | Call your SIEM, DLP, allowlist, or policy APIs from hooks instead of relying only on defaults. | [Examples](/build/agents-window/enterprise/llm-safety-and-controls#enforcement-hooks), [Partners](/build/agents-window/hooks#partner-integrations) |
| **`.cursorignore`** | Block agent read and context for secrets and regulated trees; terminal and MCP tools can't honor it, so pair with approvals and file permissions. | [Ignore files](/build/agents-window/reference/ignore-file) |
| **Other protections** | Keep Browser, File-Deletion, External-File, and `.cursor` directory protection enabled so risky actions still require approval. | [Protections](/build/agents-window/agent/security/run-modes#other-protections), [.cursor](/build/agents-window/enterprise/llm-safety-and-controls#cursor-directory-protection) |

## Steering and extensibility

Guidance and add-ons shape behavior and expand capability. Both are non-deterministic and are trust decisions.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Rules** | Steer behavior org-wide with Team Rules, but treat them as suggestions and pair them with the deterministic controls above. | [Rules](/build/agents-window/rules#team-rules) |
| **Plugins** | A plugin can bundle MCP servers, skills, subagents, rules, and hooks, so review what it installs and favor private team marketplaces. Use **Allow Members to Publish** on the Default marketplace if you want to limit who can share personal skills. | [Plugins](/build/agents-window/plugins), [Marketplace security](/build/agents-window/help/security-and-privacy/marketplace-security) |
| **Skills** | Members can publish personal skills to the team marketplace or sync `~/.cursor/skills/` for their own Cloud Agents. Publishing stores a team-hosted copy. Sync stays private to the author. Both have admin opt-outs. | [Publish a skill](/build/agents-window/plugins#publish-a-skill-to-your-team), [Skill sync](/build/agents-window/skills#use-personal-skills-with-cloud-agents) |
| **MCP** | Approve servers with the allowlist, restrict per-server tools, and apply network modes; review each server before enabling. | [MCP allowlist](/build/agents-window/enterprise/model-and-integration-management#mcp-allowlist), [Security](/build/agents-window/mcp#security-considerations) |

## Monitor and respond

Review output, verify controls, and keep an audit trail.

| Practice | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Pre-production review** | Have Bugbot and Security Agents review Grok Build-generated code before it ships to production. | [Bugbot](/build/agents-window/bugbot), [Security Review](/build/agents-window/security-review) |
| **Audit logs** | Periodically review them and stream to SIEM, webhooks, or S3 for authentication and admin events. | [Compliance](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs) |
| **API key activity** | Check **Last used** on the API Keys page and remove keys that nothing uses. Use **View audit logs** on a key's row to see what that key did. | [Key activity](/build/agents-window/security/api-keys#review-key-activity), [Members' keys](/build/agents-window/account/teams/members#review-members-api-keys) |
| **OpenTelemetry Export** | Stream usage and activity telemetry to your own collector over OTLP. This is separate from [audit-log SIEM streaming](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs). | [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export), [Compliance](/build/agents-window/enterprise/compliance-and-monitoring#usage-telemetry-over-opentelemetry) |
| **Compliance logging** | Use hooks to capture development-activity metadata beyond Grok Build's audit logs. | [Hooks logging](/build/agents-window/enterprise/compliance-and-monitoring#using-hooks-for-compliance-logging) |
| **Responsible disclosure** | Report vulnerabilities through our [public bug bounty program](https://hackerone.com/spacexsi). | [Disclosure](/build/agents-window/agent/security#responsible-disclosure) |

## Grok Bot

Grok Bot controls live on the [Grok Bot page](https://grok.com/dashboard/grok-bot) of the dashboard, separate from the editor and Cloud Agent settings above. The organization-wide enable switch, Network Controls, Enforce Auto-review, Auto-review rules, Inference Hooks, Team Setup Scripts, Team Secrets, Allow Sudo on Bot Computers, Allow Local Egress Routing, Action Recording, and computer management are **Enterprise only**; the rest apply on Teams and Enterprise. Start from the [recommended configuration](/grok-bot/teams-and-enterprises#recommended-configuration).

### Access and network

Who can use Grok Bot, how members sign in, and where computers and member devices can connect.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Enable and group access** | On Enterprise, turn Grok Bot on and scope it with **Manage Group Access** before members start. | [Enabling Grok Bot](/grok-bot/teams-and-enterprises#enabling-grok-bot-for-your-team) |
| **Identity and sign-in** | Grok Bot uses your Grok Build SSO and SCIM. Assign the Agents Window to the people who need access and add a sign-in rule for the computer's browser. | [Identity and access](/grok-bot/identity-and-access), [Identity and sign-ins](/grok-bot/security#identity-and-access) |
| **Gateway and TLS inspection** | Allow `*.cursor.sh`, `*.cursorvm.com`, and `*.*.cursorvm.com`, exempt them from TLS inspection, and apply the rules to every profile, including off-network. | [Proxies](/grok-bot/proxies#allow-these-domain-patterns), [Every profile](/grok-bot/proxies#apply-to-every-profile-including-off-network) |
| **Network Controls** | Pick an allowlist mode; teams without a policy default to allow-all. Turn on **Apply to MCP servers** so connected apps follow the same list, and lock the team policy. | [Network policy](/grok-bot/security/network-and-connectivity#network-access), [MCP servers](/grok-bot/security/network-and-connectivity#connectors-and-the-allowlist), [Network Controls](/grok-bot/teams-and-enterprises#computers-and-network) |
| **Connector policy** | Audit the Team Marketplace before you enable Grok Bot; any permitted connector is available to every Bot a member runs. | [Connector policy](/grok-bot/teams-and-enterprises#agent-capabilities), [MCP allowlist](/build/agents-window/enterprise/model-and-integration-management#mcp-server-trust-management) |
| **Egress and private networks** | Hosted computers use shared static egress ranges. To reach private services, route through a member's desktop or install your networking client with Team Setup Scripts. | [Static egress IPs](/grok-bot/security/network-and-connectivity#where-traffic-comes-from), [Private networks](/grok-bot/private-networks) |

### Approvals and capabilities

What Bots may do on behalf of members, and the review layers that stop actions and model requests.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Enforce Auto-review** | Turn it on before you rely on team Auto-review rules. Auto Review doesn't cover every side effect, so keep approvals and the network policy beside it. | [Enforce Auto-review](/grok-bot/teams-and-enterprises#rules-and-approvals), [Approvals and Auto Review](/grok-bot/security/approvals-and-auto-review) |
| **Auto-review rules** | Add **Ask first** rules for production deployments, external email, payments, and legal terms. Keep **Allow automatically** rules narrow. | [Auto-review rules](/grok-bot/teams-and-enterprises#rules-and-approvals) |
| **Team Rules** | Keep them short and few. Rules guide a Bot; use Auto-review rules for approval behavior. | [Team Rules](/grok-bot/teams-and-enterprises#rules-and-approvals) |
| **Execution on Local Computer** | Set **Never allow** unless Bots have a specific reason to work on member machines. | [Local execution](/grok-bot/teams-and-enterprises#agent-capabilities), [Security](/grok-bot/security/approvals-and-auto-review#local-execution) |
| **Cloud Agents** | Turn off Cloud Agent delegation if your team doesn't need it. | [Cloud Agents](/grok-bot/teams-and-enterprises#agent-capabilities) |
| **Template sharing** | Controls where members can publish Bot templates. Keep sharing team-only if you don't want templates shared outside your team. | [Template sharing](/grok-bot/teams-and-enterprises#agent-capabilities), [Share a Bot](/grok-bot/bots#share-a-bot) |
| **Sudo and local egress routing** | Both are on by default. Decide whether Bots may run as root and whether members may route Bot traffic through their own desktops. | [Sudo](/grok-bot/teams-and-enterprises#computers-and-network), [Local egress](/grok-bot/teams-and-enterprises#agent-capabilities) |
| **Inference hooks** | Have your own AI security server screen each model request, including against your data loss prevention policy. Start in Shadow mode, then move to **Allow the Request** or **Block the Request**. | [Inference hooks](/grok-bot/inference-hooks) |
| **Endpoint tooling** | Admins can install the security or networking tools they consider appropriate on every team computer with Team Setup Scripts. | [Endpoint tooling](/grok-bot/security/bot-computers), [Private networks](/grok-bot/private-networks#install-a-networking-client-with-team-setup) |
| **Team Setup Scripts and Team Secrets** | Setup Scripts and Check Scripts run as the non-root computer user with passwordless `sudo` when **Allow Sudo on Bot Computers** is on, and directly as `root` when it is off, on start and roughly daily; verify them on a pilot computer first. Keep secret values out of the manifest and store them as Team Secrets. | [Setup Scripts](/grok-bot/private-networks#how-team-setup-runs-your-scripts), [Team Secrets](/grok-bot/teams-and-enterprises#computers-and-network) |
| **Group settings** | Tighten controls on the Grok Bot page and widen them per group; except for network policy, group settings only widen. | [Group settings](/grok-bot/teams-and-enterprises#group-settings) |

### Logging, data, and lifecycle

What gets recorded, where it goes, and how you clean up computers.

| Control | Recommendation | Learn more |
| :--- | :--- | :--- |
| **Action Recording** | Turn it on; it is off by default. Configure OpenTelemetry Export to receive the events, since they don't appear on the Audit Log page. | [Action Recording](/grok-bot/teams-and-enterprises#logging-and-audit), [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export) |
| **Audit logs** | Filter the Audit Log by application to review Grok Bot control-plane events, and stream them to your SIEM. | [Audit logs](/grok-bot/teams-and-enterprises#logging-and-audit), [Logging and audit](/grok-bot/security/logging-and-audit) |
| **Privacy Mode** | Enforce Privacy Mode; your team's setting governs Grok Bot. | [Models and data](/grok-bot/security/data-and-privacy), [Privacy Mode](/build/agents-window/enterprise/privacy-and-data-governance#privacy-mode-enforcement) |
| **Computer lifecycle** | Set **Retention Period for Computers** so a member's computer and its files are deleted after a period without a message to their Bots. Deleting a computer doesn't remove access; remove the member or revoke their IdP sessions for that. | [Computers](/grok-bot/computers), [Inactive computers](/grok-bot/computers#delete-inactive-computers-automatically) |
| **Data retention and deletion** | Set retention periods for inactive Bots and old messages under **Data Retention**. For one-off deletion, members reset their own computer and clean up files, sessions, and routines, and Enterprise admins use **Manage Member Computers and Data** to delete members' computers or all of their Grok Bot data. | [Data retention](/grok-bot/teams-and-enterprises#logging-and-audit), [Retention and deletion](/grok-bot/security/data-and-privacy#retention), [Delete all Grok Bot data](/grok-bot/computers#delete-all-grok-bot-data) |
| **Desktop deployment** | Deploy the installer version you tested through MDM, and move devices to the current release on a regular cadence. | [Deployment](/grok-bot/deployment#choose-a-version), [Rollout checklist](/grok-bot/deployment#rollout-checklist) |

### Member guidance

Admin controls set the ceiling. Share these habits with members at rollout.

| Practice | Recommendation | Learn more |
| :--- | :--- | :--- |
| **State boundaries in the request** | Say what a Bot may change and where it must stop. Clear instructions guide the Bot; approvals and the network policy enforce the limits. | [Approvals](/grok-bot/security/approvals-and-auto-review) |
| **Credential handling in Bot** | Store logins and cards in **Vault** or connect 1Password, and add API keys and other secrets through the secure secret card, so Bots use them without seeing the values. Keep credentials out of chat, Shell, and ordinary files. | [Vault](/grok-bot/vault#what-vault-holds), [1Password](/grok-bot/computer-and-apps#connect-1password), [Add a secret](/grok-bot/vault#api-keys-and-other-secrets) |
| **Prefer Allow once over Always allow** | Approve each action that touches accounts, money, or shared resources. | [Approvals](/grok-bot/security/approvals-and-auto-review) |
| **Check the audience before a Bot shares data** | Before a Bot posts, sends, or publishes to a connected app, email, or an external site, confirm that only the intended audience can read that destination. Keep sending and publishing behind approval, including in routines. | [Approvals](/grok-bot/security/approvals-and-auto-review), [Routines](/grok-bot/skills-routines-and-automations#manage-routines) |
| **Size browser sign-ins to the task** | Every Bot a member runs shares one computer, so sign out of accounts a Bot no longer needs. | [How users are isolated](/grok-bot/teams-and-enterprises#how-users-are-isolated) |
| **Start new roles read-only** | Begin with read-only tasks and draft outputs; keep sending, publishing, purchasing, and production changes behind approval. | [Recommended configuration](/grok-bot/teams-and-enterprises#recommended-configuration) |
| **Review connected apps and routines** | Check them regularly, re-test a routine after a website, app, or source format changes, and when work completes pause or delete its routines, remove connected apps, and remove sensitive files from `/workspace`. | [Identity and sign-ins](/grok-bot/security#identity-and-access), [Routines](/grok-bot/skills-routines-and-automations#manage-routines) |

Security reviewers can start with [Grok Bot security](/grok-bot/security) and the [security FAQ](/grok-bot/security#faq). Settings can also be managed through the [Admin API](/build/agents-window/account/teams/admin-api#grok-bot).

## Further reading

Background and product context. For each control, the linked doc is the authority.

* [Cloud Agent security overview](/build/agents-window/cloud-agent/security)
* [Governing agent autonomy with Auto-review](https://cursor.com/blog/agent-autonomy-auto-review)
* [Implementing a secure sandbox for local agents](https://cursor.com/blog/agent-sandboxing)
* [Hooks for security and platform teams](https://cursor.com/blog/hooks-partners)

## Platform commitments

These controls cover your own environment. Grok Build's platform security and contractual commitments cover the rest:

* [Trust Center](https://trust.cursor.com/) for certifications, security architecture, and subprocessors
* [Master Services Agreement](https://cursor.com/terms/msa) and [Data Processing Agreement](https://cursor.com/terms/dpa) for contractual and data-protection terms
* [Grok Bot Terms](https://cursor.com/terms/grok-bot), which supplement your agreement when you enable or access Grok Bot; Enterprise admins accept them when they [enable Grok Bot](/grok-bot/teams-and-enterprises#enabling-grok-bot-for-your-team) from the dashboard

Subscribe in the [Trust Center](https://trust.cursor.com/) to get notified when [subprocessors](https://trust.cursor.com/subprocessors) or Grok Build's security posture change. Grok Build sends a confirmation email to the address you enter, and you must verify it before updates start arriving.
