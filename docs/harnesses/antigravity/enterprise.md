# Gemini Enterprise plans

Deploy Google Antigravity with **Gemini Enterprise** for unlimited seats, pooled model quotas (shared across Gemini and Antigravity) or usage-based pay-as-you-go billing, and centralized administrator controls under the [Google Cloud Terms of Service](https://cloud.google.com/terms).

Manage Gemini Enterprise in the **[Gemini Admin Console](https://gemini.admin.google.com)** (no Google Cloud project required) or in the **[Google Cloud console](https://console.cloud.google.com)** when you need BYOID, regional data residency, VPC Service Controls, CMEK, Cloud Audit Logs, or regulated compliance.

Looking for smaller team plans or $0-seat-fee usage billing?

You don’t need Gemini Enterprise to use Antigravity at work. Teams up to 200 seats can subscribe to **[Gemini Team plans](/docs/teams)**, Workspace organizations can enable **[Workspace pay-as-you-go](/docs/workspace#set-up-pay-as-you-go)**, and developers can bill per token via the **[Gemini API](/docs/gemini-api)**.

## Choose your deployment model

Compare the **Gemini Admin Console** (Google-hosted, no customer-managed GCP project) and **Google Cloud console** (full GCP governance) before setting up:

| Capability | Gemini Admin Console | Google Cloud console |
| --- | --- | --- |
| **Admin console and GCP setup** | Managed in `gemini.admin.google.com`—**no customer-managed GCP project required** | Managed in the Google Cloud console (requires a GCP project, API enablement, and IAM roles) |
| **Terms of Service** | [Google Cloud Terms of Service](https://cloud.google.com/terms) | [Google Cloud Terms of Service](https://cloud.google.com/terms) |
| **Pooled quotas and billing** | Pooled 7-day quota across seats (Standard/Plus) or Pay-as-you-go; invoiced or upgraded self-serve Cloud Billing | Pooled 7-day quota across seats (Standard/Plus) or Pay-as-you-go; invoiced or upgraded self-serve Cloud Billing |
| **Identity** | Google SSO (Google Workspace or Cloud Identity) _(BYOID/WIF not supported today)_ | Google Cloud SSO **and** Workforce Identity Federation (BYOID) |
| **Regional data residency (DRZ)** | **Not supported today** _(global endpoint only)_ | **Supported** (`global`, `us`, `eu` multi-regions; see [Gemini Enterprise locations](https://docs.cloud.google.com/gemini/enterprise/docs/locations)) |
| **VPC Service Controls (VPC-SC)** | **Not supported today** | **Supported** |
| **Audit logging and CMEK** | **Not self-serve today** _(prompt/response compliance logging enabled on request; no CMEK)_ | **Supported** (Cloud Audit Logs; CMEK applies to Cloud Logging buckets in your project, not inference) |
| **Regulated compliance** | **Not supported today** _(no HIPAA BAA)_ | **HIPAA** covered where eligible (see [Google Cloud compliance](https://cloud.google.com/security/compliance) for current certifications) |

## Supported editions

Antigravity is included with these Gemini Enterprise editions—no separate Antigravity add-on license is required:

| Edition | Licensing & quota | Billing account requirement |
| --- | --- | --- |
| **Gemini Enterprise Standard** or **Plus** _(per-seat subscriptions)_ | Per-seat monthly subscription with a **7-day rolling quota pool** across seats (for first-party Gemini models only) plus optional pay-as-you-go overages | Gemini Admin Console billing, an invoiced Cloud Billing account (or subaccount), or an upgraded self-serve Cloud Billing account with [prepaid credits](https://docs.cloud.google.com/gemini/enterprise/docs/manage-prepaid-credits) |
| **Gemini Enterprise Pay-as-you-go** | **$0 seat fee** and no included quota; all usage is billed by token consumption with centralized Gemini Enterprise admin controls | Invoiced Cloud Billing account, or an upgraded self-serve Cloud Billing account with [prepaid credits](https://docs.cloud.google.com/gemini/enterprise/docs/manage-prepaid-credits) |

Note

Upgrade Google Cloud Free Trial billing accounts to a paid Cloud Billing account before activating AI developer tools (free-trial Gemini Enterprise subscriptions include a limited AI developer tools quota only when linked to an invoiced billing account).

## Administrator setup workflow

Select where your organization administers Gemini Enterprise:

### Gemini Admin Console

If your organization manages Gemini Enterprise licenses in **[`gemini.admin.google.com`](https://gemini.admin.google.com)** with no customer-managed Google Cloud project:

*   **Included by default**: Antigravity access is included automatically with each assigned Gemini Enterprise Standard or Plus license—no separate Antigravity license required, and Antigravity is turned on by default.
*   **Shared weekly usage pool**: Antigravity shares a weekly usage pool with Gemini, and any single-user limit configured in the Gemini Admin Console applies across both. Pay-as-you-go licenses bill every request by consumption.
*   **Admin controls**: Configure permission presets (**Request Review**, **Auto** \[default\], or **Turbo**), browser use, MCP servers, and model availability under **Developer tools > Antigravity** (see [Gemini Admin Console](/docs/business/gemini-admin-console)). Policy changes apply organization-wide and take up to **5 minutes** to reach local clients, or apply immediately on restart. Built-in voice dictation is also included in the Antigravity App and CLI. Compliance logging is enabled per customer on request via Google Cloud Support or your account team.
*   **Models**: Allow all first-party Gemini models or select specific thinking levels across `Gemini Carbon`, `Gemini Neon`, `Gemini Helium`, and `Gemini Hydrogen` on the `global` endpoint. _(**Gemini Argon** is available in the Google Cloud console and Gemini Platform API only.)_
*   **When to use Google Cloud console**: **Gemini Argon**, third-party partner models (Anthropic Claude), regional endpoints (`us` or `eu`; see [Gemini Enterprise locations](https://docs.cloud.google.com/gemini/enterprise/docs/locations)), Workforce Identity Federation (BYOID), VPC Service Controls, self-serve Cloud Audit Logs (with CMEK on Cloud Logging buckets), and [Google Cloud compliance offerings](https://cloud.google.com/security/compliance) such as HIPAA require the **Google Cloud console** path.

### Google Cloud console

Complete these steps in the [Google Cloud console](https://console.cloud.google.com) before developers sign in:

1.  **Prepare your Google Cloud project and billing**:
    
    *   [Select or create a Google Cloud project](https://console.cloud.google.com/projectselector2) and link an eligible [Cloud Billing account](https://console.cloud.google.com/billing).
    *   If you’re purchasing a new subscription, enable **[Discovery Engine API (`discoveryengine.googleapis.com`)](https://console.cloud.google.com/apis/library/discoveryengine.googleapis.com)** and **[Business AI Code API (`businessaicode.googleapis.com`)](https://console.cloud.google.com/apis/library/businessaicode.googleapis.com)** and wait ~5 minutes before purchasing. For pay-as-you-go overages or third-party models, also enable **[Agent Platform API (`aiplatform.googleapis.com`)](https://console.cloud.google.com/apis/library/aiplatform.googleapis.com)** (the Gemini Platform API).
2.  **Grant required IAM roles**:
    
    *   **Administrators**: Grant **Gemini Enterprise Admin** (`roles/discoveryengine.agentspaceAdmin`) to configure settings and view metrics.
    *   **All Antigravity users (including admins)**: Explicitly grant **Gemini Enterprise User** (`roles/discoveryengine.agentspaceUser`). The Admin role alone doesn’t grant end-user access.
3.  **Turn on AI developer tools for your region**:
    
    *   Open **Gemini Enterprise > Settings > AI developer tools** and select your subscription’s multi-region (`global`, `us`, or `eu`).
    *   Turn on **AI developer tools** (this provisions the Google-managed service agent and enables `discoveryengine.googleapis.com` and `businessaicode.googleapis.com` if they aren’t already enabled).
    *   _New subscriptions enable this by default in their purchase region; existing subscriptions or additional regions must be toggled on manually._
4.  **Configure security, feature, and model policies**:
    
    *   Review **Outside of file access policy** _(defaults to `Deny`—switch to `Always ask` for approval prompts)_, **Sandbox mode**, **Browser access**, **MCP servers**, and **`/boost` / `/teamwork` / `/swarm`** toggles (see [Admin controls and security](/docs/business/security)).
    *   _(Optional)_ Set [single-user weekly quota limits](https://docs.cloud.google.com/gemini/enterprise/docs/quotas-and-pay-as-you-go-usage#single-user-quota-limits) or turn on **Pay-as-you-go usage above quota**—required on Standard and Plus before enabling **Anthropic Claude Opus 5.5** and **Claude Sonnet 5.5** under [Model availability](https://docs.cloud.google.com/gemini/enterprise/docs/ai-developer-tools-settings#enable-third-party-models).
5.  **Assign licenses and onboard developers**:
    
    *   Assign Standard or Plus seats on **Manage users** in Gemini Enterprise.
    *   Share [Enterprise authentication](/docs/business/authentication) so developers can sign in via Google Cloud SSO, BYOID/WIF, or ADC.

## How licenses appear at sign-in

When users sign in with **Continue with Google** (see [Enterprise authentication](/docs/business/authentication)), Antigravity selects their plan automatically if only one business plan is available.

When multiple plans are available, **Select plan** lists them under **Your plans**:

*   **Gemini Admin Console and Google Workspace**: Shows **`<Tier name> for <Organization>`** (for example, **Google Workspace Business Standard for acme.com** or **Gemini Enterprise Standard for acme.com**).
*   **Google Cloud console**: Shows **Gemini Enterprise <Edition> - <project-id>** (for example, **Gemini Enterprise Plus - acme-cloud-prod**) with **Location: Global**, **United States**, or **Europe**.
*   **Auto-assigned project licenses**: If your license isn’t listed yet, click **Other plans** → **Gemini Enterprise**, enter your **Google Cloud project ID** and location, and click **Next**.

![The Select plan screen in the Antigravity App, showing Google Workspace Business Standard for acme.com (Managed by acme.com) selected under Your plans alongside Gemini Enterprise Plus - acme-cloud-prod (Location: Global) and Other plan options](/assets/image/docs/enterprise/select-billing-model-subscription.png)

You can’t use a Gemini Admin Console license and a Google Cloud console license in the same session.

Google Cloud admin guide

Full Google Cloud prerequisites, custom IAM roles, and billing configuration. [Set up Gemini Enterprise](https://docs.cloud.google.com/gemini/enterprise/docs/before-you-begin)

AI developer tools overview

Supported editions, compliance scope, and regional data residency details. [Read the Google Cloud overview](https://docs.cloud.google.com/gemini/enterprise/docs/ai-developer-tools-overview)

## Next steps

[Authentication (SSO, WIF, ADC, API keys)](/docs/business/authentication)Sign in developers across Antigravity App, CLI, and IDE extensions.

[Admin controls and security](/docs/business/security)Configure file access, sandbox, browser, MCP allowlists, audit logging, and VPC-SC.