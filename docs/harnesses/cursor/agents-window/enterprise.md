#### Enterprise

# Enterprise

These pages cover rolling out and governing the Agents Window for a team or an organization. They are grouped by the job you're doing. An  (Enterprise) badge marks a control that needs the Enterprise plan. To deploy the Grok Build TUI (`grok`), see [Enterprise Deployments](/build/enterprise).

[Teams vs Enterprise](/build/agents-window/enterprise/teams-vs-enterprise) — Every admin control by plan, on one page you can share.

[Admin setup guide](/build/agents-window/enterprise/admin-setup-guide) — What to decide before you roll Grok Build out.

[Controls by surface](/build/agents-window/enterprise/controls-by-surface) — Sign-in, policy, and data guarantees in the Agents Window and the Grok Build TUI.

## Set up your team

* [Get started with Teams](/build/agents-window/account/teams/setup): create the plan, name the team, and invite people
* [Members, roles, and seat types](/build/agents-window/account/teams/members): who can administer the team and what each seat includes
* [Organizations](/build/agents-window/enterprise/organizations)  (Enterprise): one container above your teams for shared identity and settings
* [Organization groups](/build/agents-window/enterprise/organization-groups)  (Enterprise): keep team membership in step with your directory
* [Single tenant deployment](/grok-bot/single-tenant): a dedicated environment for Grok Build and Grok Bot, isolated to your organization
* [Deployment patterns](/build/agents-window/enterprise/deployment-patterns): install both surfaces on developer machines with MDM or a package manager

## Identity and access

* [SSO](/build/agents-window/account/teams/sso): SAML 2.0 sign-in through your identity provider
* [SCIM](/build/agents-window/account/teams/scim)  (Enterprise): provision and deprovision members and directory groups
* [Identity and access](/build/agents-window/enterprise/identity-and-access-management): SSO, SCIM, roles, and MDM policies together
* [Service accounts](/build/agents-window/account/enterprise/service-accounts)  (Enterprise): non-human accounts for automation that don't take a seat

## Data and privacy

* [Privacy and data governance](/build/agents-window/enterprise/privacy-and-data-governance): data flows, Privacy Mode, and data residency
* [Security and privacy hardening](/build/agents-window/enterprise/security-hardening): one checklist of controls, each linked to its setting
* [HIPAA BAA](/build/agents-window/enterprise/baa)  (Enterprise): request a business associate agreement
* [Cyber safeguards](/build/agents-window/account/enterprise/cyber-safeguards)  (Enterprise): apply for Anthropic's Cyber Verification Program for an organization group

## Network and devices

* [Network configuration](/build/agents-window/enterprise/network-configuration): the combined network allowlist, proxies, and TLS inspection
* [Network controls](/build/agents-window/security/network-controls)  (Enterprise): the IP allowlist and team network access lists
* [Tenancy restriction](/build/agents-window/enterprise/tenancy-restriction): limit which teams and organizations your network can use
* [Endpoint security](/build/agents-window/enterprise/endpoint-security): antivirus, EDR, and DLP exclusions

## Agent and model controls

* [LLM safety and controls](/build/agents-window/enterprise/llm-safety-and-controls): run modes, enforcement hooks, sensitive files, and sandboxing
* [`.cursor` directory protection](/build/agents-window/enterprise/llm-safety-and-controls#cursor-directory-protection)  (Enterprise): stop agents from changing a repository's rules and settings
* [Browser origin controls](/build/agents-window/enterprise/llm-safety-and-controls#browser-origin-controls)  (Enterprise): which sites the agent's browser can open
* [Model access control](/build/agents-window/enterprise/model-and-integration-management#model-access-control)  (Enterprise): which models members can use
* [MCP allowlist](/build/agents-window/enterprise/model-and-integration-management#mcp-allowlist)  (Enterprise): which MCP servers members can run
* [Repository blocklist and allowlist](/build/agents-window/enterprise/model-and-integration-management#repository-blocklist-and-allowlist)  (Enterprise): the repositories and files Grok Build indexes in the editor and the CLI
* [Per-repository controls](/build/agents-window/enterprise/per-repository-controls): which controls apply to one repository, to a saved environment, or to the whole team
* [Security](/build/agents-window/security): API keys, sessions, OAuth applications, and workload identity

## Usage, audit, and billing

* [Dashboard](/build/agents-window/account/teams/dashboard): team settings in one place
* [Usage analytics](/build/agents-window/account/teams/analytics): usage and adoption across the team
* [Conversation Insights](/build/agents-window/account/teams/analytics#conversation-insights)  (Enterprise): the kinds of work your team does with agents
* [Admin API](/build/agents-window/account/teams/admin-api): members, usage, spending, and model access from code
* [AI Code Tracking API](/build/agents-window/account/teams/ai-code-tracking-api)  (Enterprise): per-commit AI usage metrics
* [Audit logs](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs)  (Enterprise): who changed what across the team and organization
* [OpenTelemetry export](/build/agents-window/enterprise/opentelemetry-export)  (Enterprise): usage metrics and logs in your observability stack
* [Grok Build Blame](/build/agents-window/integrations/cursor-blame)  (Enterprise): AI attribution in git blame
* [Billing groups](/build/agents-window/account/enterprise/billing-groups)  (Enterprise): spend by group for reporting and chargebacks
* [Pooled usage](/build/agents-window/enterprise/pooled-usage)  (Enterprise): one usage pool for the whole team

## Security reviews

For a security review or a compliance assessment, start with the [Trust Center](https://trust.cursor.com/) and the [Data Processing Agreement](https://cursor.com/terms/dpa). To deploy Grok Bot on managed devices, see [Grok Bot deployment](/grok-bot/deployment).
