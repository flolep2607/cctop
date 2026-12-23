#### Enterprise

# Teams vs Enterprise

Grok Build has two business plans. Teams is self-serve and priced per seat. Enterprise adds pooled usage, invoicing, priority support, SCIM, and the advanced security controls marked below. Each row links to the page that documents it. Seat tiers, usage pools, and top-ups are explained on [Team pricing](/build/agents-window/account/teams/pricing). To move to Enterprise, [contact sales](https://cursor.com/contact-sales?source=docs-teams-pricing).

## Price, usage, and support

| | Teams | Enterprise |
| --- | --- | --- |
| Price | Per seat on [The X Subscription](/build/agents-window/models-and-pricing): Premium ($30/user/mo), Super ($100/user/mo), or Ultra ($200/user/mo), plus free seats | Custom |
| Included usage | A weekly pool for first-party models on each paid seat; seats don't share pools | [Pooled usage](/build/agents-window/enterprise/pooled-usage): one committed pool the whole team shares across the contract term |
| Spend controls | Team limits; usage past each seat's pool draws on a prepaid team balance, capped by a monthly limit | [Pooled usage and admin-only controls](/x-subscription/spending-caps#four-separate-controls) |
| Billing | Centralized team billing | Centralized billing with invoicing, and [billing groups](/build/agents-window/account/enterprise/billing-groups) for chargebacks |
| Technical support | [Community and standard support](https://forum.cursor.com/) | First human response in 8 hours (critical) or 24 hours (standard) |

## Identity and access

| Control | Teams | Enterprise |
| --- | --- | --- |
| [SSO (SAML or OIDC)](/build/agents-window/account/teams/sso) | ✓ | ✓ |
| [SCIM provisioning](/build/agents-window/account/teams/scim) | — | ✓ |
| [Organizations](/build/agents-window/enterprise/organizations) and [organization groups](/build/agents-window/enterprise/organization-groups) | — | ✓ |
| [Service accounts](/build/agents-window/account/enterprise/service-accounts) | — | ✓ |
| Restrict who can create [Cloud Agents](/build/agents-window/cloud-agent) | — | ✓ |
| Restrict who can run the legacy CLI (`cursor-agent`) | — | ✓ |
| [Disable personal API keys (BYOK)](/build/agents-window/enterprise/model-and-integration-management#restrict-personal-api-keys-byok-controls) | — | ✓ |

## Agent, model, and data controls

| Control | Teams | Enterprise |
| --- | --- | --- |
| [Privacy Mode](/build/agents-window/enterprise/privacy-and-data-governance#privacy-mode-enforcement) | Enforce org-wide | Enforce org-wide |
| [Team rules](/build/agents-window/rules#team-rules) | Enforceable or optional | Enforceable or optional |
| [Hooks](/build/agents-window/hooks) for logging, auditing, and more | MDM distribution | [MDM and server-side distribution](/build/agents-window/hooks#team-distribution) |
| [Agent sandbox mode](/build/agents-window/agent/security/run-modes#sandboxing) | ✓ | Enforce org-wide |
| [Model access restrictions](/build/agents-window/enterprise/model-and-integration-management#model-access-control) | — | ✓ |
| [MCP allowlist](/build/agents-window/enterprise/model-and-integration-management#mcp-allowlist) | — | ✓ |
| [Repository blocklist and allowlist](/build/agents-window/enterprise/model-and-integration-management#repository-blocklist-and-allowlist) | — | ✓ |
| [Auto-run, browser, and network controls](/build/agents-window/enterprise/llm-safety-and-controls) | — | ✓ |
| [`.cursor` directory protection](/build/agents-window/enterprise/llm-safety-and-controls#cursor-directory-protection) | — | ✓ |
| [IP allowlist and team network access lists](/build/agents-window/security/network-controls) | — | ✓ |
| [Cyber safeguards](/build/agents-window/account/enterprise/cyber-safeguards) | — | ✓ |
| [US-only data residency](/build/agents-window/enterprise/privacy-and-data-governance#us-data-residency) | — | ✓ |
| [HIPAA BAA](/build/agents-window/enterprise/baa) | — | ✓ |

## Visibility and audit

| Control | Teams | Enterprise |
| --- | --- | --- |
| [Usage analytics dashboard](/build/agents-window/account/teams/analytics) | ✓ | ✓ |
| Restrict the analytics dashboard to admins | — | ✓ |
| [Conversation Insights](/build/agents-window/account/teams/analytics#conversation-insights) | — | ✓ |
| [AI Code Tracking API](/build/agents-window/account/teams/ai-code-tracking-api) | — | ✓ |
| [Analytics API](/build/agents-window/account/teams/analytics-api) | — | ✓ |
| [Grok Build Blame](/build/agents-window/integrations/cursor-blame) | — | ✓ |
| [Audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs) | — | ✓ |
| [OpenTelemetry export](/build/agents-window/enterprise/opentelemetry-export) | — | ✓ |

## Team marketplace

| Control | Teams | Enterprise |
| --- | --- | --- |
| [Team marketplaces](/build/agents-window/plugins#team-marketplaces) | 1 | Unlimited |
| Community plugin import | On by default | Off by default |
| Marketplace edits | All teams can edit | Admins only |
| Distribution and access gating | No SCIM access gating | Scope distribution and gate access by identity provider group through SCIM |
