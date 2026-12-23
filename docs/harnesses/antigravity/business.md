# Antigravity for business and enterprise

Deploy Google Antigravity across your team or organization, supporting the **Antigravity App**, **Antigravity CLI (`agy`)**, **[IDE extensions](/docs/ide/extensions)**, and **[Python SDK](/docs/sdk/overview)** with centralized administrator controls.

Choose the access path that matches your account and billing setup:

[Gemini Team plans](/docs/teams)Deploy Gemini Team Standard or Team Premium (up to 200 seats) for any team in the Gemini Admin Console with zero Google Cloud setup.

[Google Workspace accounts](/docs/workspace)Set up Workspace pay-as-you-go prepaid credits ($0/seat, no Google Cloud project required) or compare Workspace-compatible options.

[Gemini Enterprise plans](/docs/enterprise)Deploy Gemini Enterprise with pooled quotas and unlimited seats—in the Gemini Admin Console or Google Cloud console.

[Gemini API](/docs/gemini-api)Bill per token with $0 seat fees via the Gemini Platform API (Google Cloud) or a Gemini API key (Google AI Studio).

## Compare business access options

| Detail | [Gemini Team plans](/docs/teams) | [Google Workspace pay-as-you-go](/docs/workspace#set-up-pay-as-you-go) | [Gemini Enterprise plans](/docs/enterprise) | [Gemini API](/docs/gemini-api) |
| --- | --- | --- | --- | --- |
| **Seats & best for** | Up to **200 seats**  
_(any team or small business, with or without Workspace)_ | **No seat fee, no seat caps**  
_(existing Google Workspace orgs)_ | **Unlimited seats**  
_(large organizations)_ | **No seat fee**  
_(developers, CI/CD, CLI & SDK)_ |
| **Admin console** | [Gemini Admin Console](/docs/business/gemini-admin-console) | [Gemini Admin Console](/docs/business/gemini-admin-console) | [Gemini Admin Console](/docs/business/gemini-admin-console) _(no GCP setup)_  
or Google Cloud console _(BYOID, DRZ, VPC-SC, Audit Logs, HIPAA)_ | Google Cloud console (`Gemini Platform API`)  
or Google AI Studio (`Gemini API`) |
| **Included usage** | Per-user 5-hour and weekly quota shared with Gemini agent (**Team Standard**, or **Team Premium** with 5x more usage; see [Plans and pricing](/pricing?tab=business)) | Consumption-only | Pooled 7-day quota per Standard/Plus seat; consumption-only for Pay-as-you-go | Consumption-only |
| **Billing & terms** | Per-seat subscription  
[Antigravity Terms](/terms) _(company data not used for training by default)_ | Shared **prepaid credits** (optional auto-reload)  
[Antigravity Terms](/terms) _(company data not used for training by default)_ | Seat licenses + optional pay-as-you-go overages  
[Google Cloud Terms](https://cloud.google.com/terms) | Per-token Cloud Billing ([Google Cloud Terms](https://cloud.google.com/terms)) or Google AI Studio |
| **Models** | • **Gemini Neon**  
• **Gemini Carbon**  
• **Gemini Helium**  
• **Gemini Hydrogen**  
• **[Orchestrator](/docs/models#orchestrator)**  
• **Claude Sonnet 5.5 (thinking)**  
• **Claude Opus 5.5 (thinking)**  
_(Claude via pay-as-you-go prepaid credits; see [FAQ](/docs/faq#how-can-i-access-third-party-models-with-a-work-account))_ | • **Gemini Neon**  
• **Gemini Carbon**  
• **Gemini Helium**  
• **Gemini Hydrogen**  
• **[Orchestrator](/docs/models#orchestrator)**  
• **Claude Sonnet 5.5 (thinking)**  
• **Claude Opus 5.5 (thinking)**  
_(Claude managed via **Allowed models**)_ | • **Gemini Neon**  
• **Gemini Carbon**  
• **Gemini Helium**  
• **Gemini Hydrogen**  
• **[Orchestrator](/docs/models#orchestrator)**  
• **Claude Sonnet 5.5 (thinking)**  
• **Claude Opus 5.5 (thinking)**  
_(Claude via Google Cloud console [opt-in](/docs/business/models))_ | • **Gemini** & partner models enabled on your Google Cloud project or API key  
• **[Orchestrator](/docs/models#orchestrator)** |

No Google Cloud project required for most teams

**[Gemini Team plans](/docs/teams)** and **[Google Workspace pay-as-you-go](/docs/workspace#set-up-pay-as-you-go)** run in the Gemini Admin Console under the [Antigravity Terms of Service](/terms) with no Google Cloud setup (see [Plans and pricing](/pricing?tab=business)). **Gemini Enterprise** and **Google Cloud projects** add Google Cloud billing, identity, data residency, and governance under the [Google Cloud Terms of Service](https://cloud.google.com/terms). Workspace prepaid credits don’t cover Google AI Studio.

## How business plans relate to the rest of Antigravity

Business and enterprise accounts use the same core workflows documented across the main docs, with organization-level policies layered on top:

Same core agent features

Use [Projects](/docs/projects), Git worktrees, [Mentions](/docs/at-mentions), [Artifacts](/docs/artifacts), [Skills](/docs/skills), [Rules](/docs/rules), [Custom subagents](/docs/subagents), [Plugins](/docs/plugins), and multi-agent commands ([`/plan`](/docs/plan), [`/boost`](/docs/boost), [`/teamwork`](/docs/teamwork), [`/swarm`](/docs/swarm)).

Supported surfaces

Works in the **[Antigravity App](/docs/overview)**, **[CLI](/docs/cli/using)** (interactive and [headless `agy -p`](/docs/cli/headless)), **[IDE extensions](/docs/ide/extensions)**, and **[Python SDK](/docs/sdk/overview)**. Eligible Gemini Team plans and Workspace pay-as-you-go also support **[Remote Control](/docs/remote-control)** and **[Remote Agents](/docs/remote-agents#availability)** when enabled by an administrator (off by default).

Administrator policies

Control [MCP allowlists](/docs/mcp), [`/browser` access](/docs/browser), [file and terminal sandboxing](/docs/permissions), and [model availability](/docs/business/models) via the **[Gemini Admin Console](/docs/business/gemini-admin-console)** or Google Cloud console.

Terms and data privacy

Prompts and responses aren’t used to train AI models. Usage is governed by the [Antigravity Terms of Service](/terms) (Gemini Team plans and Workspace) or [Google Cloud Terms of Service](https://cloud.google.com/terms) (Enterprise and Gemini Platform API).

## Administration, security, and reference

Manage **Gemini Team plans**, **Workspace pay-as-you-go**, and certain **Gemini Enterprise** plans not managed in the Google Cloud console in the **[Gemini Admin Console](/docs/business/gemini-admin-console)**. For **Google Cloud–managed** deployments, use the reference guides below:

[Gemini Admin Console](/docs/business/gemini-admin-console)Configure permission presets, browser and MCP controls, Remote Control, Hosted remote agents, allowed models, and prepaid credits.

[Authentication](/docs/business/authentication)Sign in developers with Google Cloud SSO, Workforce Identity Federation (BYOID), headless ADC, or API keys.

[Google Cloud console](/docs/business/security)Configure sandbox, file, browser, MCP, and multi-agent controls, prompt audit logging, and VPC Service Controls.

[Models and hybrid execution](/docs/business/models)Review included Gemini models, enable Anthropic Claude partner models, and configure reasoning effort.

[Networking and endpoints](/docs/business/networking)Configure global, us, and eu regional endpoints, firewall/mTLS allowlists, and Private Service Connect.

[Troubleshooting](/docs/business/troubleshooting)Fix missing licenses, service agent errors, regional PSC certificate mismatches, and collect support logs.