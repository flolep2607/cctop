#### Enterprise

# Privacy and data governance

On the other surface: the Grok Build TUI's guarantee is [Zero Data Retention](/build/enterprise#zero-data-retention), enforced at the team level, so no prompts, code, or responses persist at the inference layer. In the Agents Window, Privacy Mode is a team setting, on by default for Enterprise, that routes requests under zero-data-retention agreements with model providers. Neither covers requests sent with your own API keys.

For a security review or compliance assessment, you need to know how data flows through Grok Build: what leaves your environment, which guarantees apply, and where that data is stored.

## Two data flows

There are two ways data leaves your local environment when using Grok Build:

### 1. LLM requests

When you use AI features, Grok Build sends prompts and code context to language model providers like Anthropic and Google. If you are using Grok Build's custom models (e.g. Composer), your data may also be processed by Grok Build's inference providers. See the list of [sub-processors](https://trust.cursor.com/subprocessors).

**With Privacy Mode enabled** your code is never used for training by Grok Build or other AI model providers.

Privacy Mode is on by default for Enterprise teams. See [Privacy Overview](https://cursor.com/privacy-overview) for details.

### 2. Cloud Agents

Cloud Agents are the only feature that requires Grok Build to store code. Unlike LLM requests, Cloud Agents need access to your repository over time to make changes.

**Architecture:**

* Agents run in isolated virtual machines
* Each agent has a dedicated environment
* Isolated from other agents and users

**What gets stored:**

* Encrypted copies of repositories that Cloud Agents work on

See [what data is stored, where, and for how long](/build/agents-window/cloud-agent/security#what-data-is-stored-where-and-for-how-long).

Cloud Agents are optional. If your security policy prohibits code storage, don't enable Cloud Agents. You can still use all other Grok Build features.

See [Cloud Agents](/build/agents-window/cloud-agent) for details.

## Models with data retention

Most models run under Grok Build's ZDR agreements, so providers don't store inputs or outputs or train on your data ([read more](https://cursor.com/data-use) about Grok Build's data use policies). A few models require data retention with the provider and fall outside these agreements. For Enterprise customers, Teams with Privacy Mode enabled, and individual customers with Privacy Mode enabled, Grok Build requires admin approval before use.

[Claude Fable 5.2](/build/agents-window/models/claude-fable-5-2), [Claude Fable 5.1](/build/agents-window/models/claude-fable-5-1), and [Claude Fable 5](/build/agents-window/models/claude-fable-5) work this way. Anthropic stores their inputs and outputs to run automatic and human harm-prevention reviews. This data is not used for training or product improvement. For Enterprise customers and customers with Privacy Mode enabled, requests to these models fail until the model's data retention policy is approved from the [dashboard](https://grok.com/dashboard/workspace-settings?openModelConsent=claude-fable-5). Opting in applies to the whole team. Enterprise admins can still limit which user groups can select the model with [model access control](/build/agents-window/enterprise/model-and-integration-management#model-access-control).

When a Fable request trips one of its security guardrails, Grok Build routes that request to Claude Opus automatically so your work continues.

## Voice chat

[Voice chat](/build/agents-window/agent/voice-chat) runs on Grok Voice with SpaceXAI as an authorized subprocessor under Grok Build's zero data retention (ZDR) agreement. See the [subprocessor list](https://trust.cursor.com/subprocessors) and [Data Processing Addendum (DPA)](https://cursor.com/terms/dpa) for subprocessor coverage and contractual commitments.

Team admins control availability with the **Enable voice chat** setting in [Team Settings](https://grok.com/dashboard/workspace-settings), separate from the text model allowlist under [model access control](/build/agents-window/enterprise/model-and-integration-management#model-access-control). Voice chat is automatically unavailable when an organization uses a custom LLM Gateway, enforces Private Inference, or restricts access to first-party models only.

## Privacy mode enforcement

Turn on Privacy Mode at the team level so every team member gets ZDR guarantees.

**Team-level enforcement:**

1. Go to your [team dashboard](https://grok.com/dashboard)
2. Navigate to Settings
3. Enable Privacy Mode for the team
4. Optionally enforce it so members can't disable it

**MDM enforcement:**
For additional assurance, use the Allowed Team IDs policy. This prevents users from logging into personal accounts (which might not have Privacy Mode enabled) on corporate devices.

See [Identity and Access Management](/build/agents-window/enterprise/identity-and-access-management#allowed-team-ids) for policy details and [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for MDM configuration.

## Compliance and contracts

The Grok Build [DPA](https://cursor.com/terms/dpa) includes data protection commitments that follow industry standards, including data minimization, access control, and secure processing.

All [sub-processors](https://trust.cursor.com/subprocessors) are covered by appropriate data processing agreements.

## Data encryption

Grok Build encrypts data for all infrastructure, including:

* TLS 1.2+ in transit
* AES-256 at rest

Enterprise customers can use Customer Managed Encryption Keys (CMEK) to encrypt data stored in Grok Build's infrastructure.

With CMEK enabled:

* Cloud Agent data is encrypted using your customer encryption key
* You control key rotation and access
* You get a layer of security beyond standard encryption

[Contact sales](https://cursor.com/contact-sales?source=docs-cmek) to enable CMEK for your organization.

## Data residency

Data residency controls where your code and data are processed and stored. When data residency is enabled for a team, model inference, data processing, and data storage for in-scope features stay in the selected region.

### What data residency covers

Data residency applies across three independent layers for supported features and models:

| Layer | Scope |
| :---- | :---- |
| **Inference** | Model inference runs entirely in the selected region. |
| **Data processing** | Data pipelines that touch your content run only in the selected region. |
| **Data storage** | Customer Data is stored only in the selected region, including backups. |

* **US-only data residency** keeps inference, processing, and storage in the US.
* Contact your account executive to enroll, or to ask about other regions.

### US data residency

#### What stays in-region

When US-only data residency is enabled for a team, the following stay on US-based infrastructure:

* Inference on inputs and suggestions for supported models
* Data processing pipelines that handle your content
* Storage of your Customer Data
* Use of Cloud Agents, including inference, processing, and storage
* Use of [Grok Bot](/grok-bot/overview), including inference, processing, and storage
* Tab, editing, and autocomplete

**Traveling users:** If a user on a US-only team is abroad, their requests still route to US-only infrastructure. This may add latency.

#### Pricing

US-only data residency incurs a 10% uplift on Model pricing for eligible Models.

#### How to enable

US-only data residency is available to Enterprise customers and is enabled per team. Your account team handles enablement. Plan for up to two weeks from the time the request comes in. Contact your account team to enroll a team.

#### FAQ

**Does US-only data residency apply to my whole organization?**

It's enabled per team, so you can scope it to the teams that need it.

**Does it cover Cloud Agents?**

Yes. Inference, processing, and storage for Cloud Agents can be US-only.

**Does it cover Grok Bot?**

Yes. Inference, processing, and storage for Grok Bot can be US-only. Grok Bot computers already run in the US.

**What happens if a user travels outside the US?**

Their requests still route to US-only infrastructure. Expect some added latency, but the US-only guarantee is preserved.

**Can I use any model I want?**

No. Only models marked as eligible in the US Data Residency column on [Models & Pricing](/build/agents-window/models-and-pricing) are supported. Choosing an unsupported model returns an error while US-only data residency is active, and Auto only selects from eligible models.

**What might leave the region?**

Some functionality depends on external services or on infrastructure Grok Build doesn't control, so US data residency can't be provided for it:

* **SSO / authentication**: Routes through Grok Build's identity provider regardless of region.
* **Bring your own key (BYOK)**: US data residency is not supported for BYOK.
* **Custom models**: A custom model reached via an OpenAI-compatible base URL override or a third-party gateway carries the region of that gateway or model, which may not be in the US.
* **MCPs and external integrations**: `@Web` and user-configured MCPs or connectors are separate services, each with its own region.
* **Bugbot / code review**: Runs against your repository's infrastructure, so its region depends on where your repositories are located.
* **Shared links**: If a link is shared outside a US-only team, US-only residency can't be guaranteed for the recipient.
* **Slack- or web-triggered Cloud Agents**: The region of the issuing command can't be guaranteed.

**Is data residency available outside the US?**

No. Data residency is US-only. To ask about other regions, reach out to your account manager.
