# Models and hybrid execution

Configure which first-party Gemini and third-party partner models are available to developers in your organization, and understand how Antigravity coordinates reasoning and background tasks across models.

## Supported models across business and enterprise plans

All business plans

**[Gemini Team plans](/docs/teams)**, **[Workspace pay-as-you-go](/docs/workspace)**, and **[Gemini Enterprise](/docs/enterprise)**:

*   **First-party Gemini**: **Gemini Neon**, **Gemini Carbon**, **Gemini Helium**, **Gemini Hydrogen**, and **[Orchestrator](/docs/models#orchestrator)** _(dynamically pairs enabled planner and executor models)_.
*   **Third-party models**: **Claude Sonnet 5.5 (thinking)** and **Claude Opus 5.5 (thinking)** _(via pay-as-you-go prepaid credits in [Gemini Admin Console](/docs/business/gemini-admin-console), or Google Cloud console opt-in on Enterprise; see [FAQ](/docs/faq#how-can-i-access-third-party-models-with-a-work-account))_.

Gemini Enterprise only

Additional models exclusive to **[Gemini Enterprise plans](/docs/enterprise)** _(not available on Gemini Team plans or Workspace pay-as-you-go)_:

*   **Gemini Argon**
*   **Gemini 3.8 Flash**

### Gemini Enterprise model list

The table below lists all **Gemini Enterprise** models and their CLI / API identifiers:

| Model | CLI / API Identifier | Enterprise |
| --- | --- | --- |
| ![](/assets/image/icons/models/gemini.png)[Gemini Neon](/blog/gemini-4-neon-in-google-antigravity) | `gemini-4-neon` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini Carbon](/blog/gemini-4-carbon-in-google-antigravity) | `gemini-4-carbon` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini Helium](/blog/gemini-helium-in-google-antigravity) | `gemini-helium` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini Hydrogen](/blog/gemini-4-hydrogen-in-google-antigravity) | `gemini-4-hydrogen` | ✅ |
| [Orchestrator](/docs/models#orchestrator) | `gemini-pro-orchestrator` | ✅† |
| ![](/assets/image/icons/models/gemini.png)[Gemini Argon](/blog/gemini-4-argon-in-google-antigravity) | `gemini-4-argon` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini 3.8 Flash](/blog/gemini-3-8-flash-in-google-antigravity) | `gemini-3.8-flash` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini 3.7 Flash](/blog/gemini-3-7-flash-in-google-antigravity) | `gemini-3.7-flash` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini 3.6 Flash](/blog/gemini-3-6-flash-in-google-antigravity) | `gemini-3.6-flash` | ✅ |
| ![](/assets/image/icons/models/gemini.png)[Gemini 3.1 Pro](/blog/gemini-3-1-pro-in-google-antigravity) | `gemini-3.1-pro-preview` | ✅ |
| ![](/assets/image/icons/models/claude.svg)[Claude Sonnet 5.5 (thinking)](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/partner-models/claude/sonnet-5-5) | `claude-sonnet-5-5-<level>`\* | ✅\*\* |
| ![](/assets/image/icons/models/claude.svg)[Claude Opus 5.5 (thinking)](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/partner-models/claude/opus-5-5) | `claude-opus-5-5-<level>`\* | ✅\*\* |

\* Available at four thinking levels (<level>): low, medium (default), high, and max (for example, claude-opus-5-5-high or claude-sonnet-5-5-max).

\*\* Off by default; requires [administrator opt-in](https://docs.cloud.google.com/gemini/enterprise/docs/ai-developer-tools-settings#enable-third-party-models) and pay-as-you-go billing. Available on Gemini Enterprise managed in the **Google Cloud console** (with **Pay-as-you-go usage above quota** enabled first on Standard and Plus), Google Cloud project Pay As You Go via Model Garden, and on **Gemini Team plans** and **Google Workspace pay-as-you-go** via prepaid credits in the Gemini Admin Console. First-party Gemini models are enabled by default; Gemini Team plans, Workspace pay-as-you-go, and Gemini Admin Console deployments include Gemini Neon, Gemini Carbon, Gemini Helium, and Gemini Hydrogen (plus Orchestrator), while Gemini Argon and Gemini 3.8 Flash are available in the Google Cloud console and Gemini Platform API only.

† In Gemini Enterprise, Google Cloud project pay-as-you-go, ADC, Gemini Team plans, and Google Workspace pay-as-you-go, Orchestrator resolves planner and executor models dynamically from your administrator-enabled catalog (defaulting to Gemini Neon (High) and Gemini Helium (High), or Gemini Hydrogen (High) where Gemini Helium isn't available) and supports custom selection in local App and CLI sessions on App v2.40.0+ and CLI v1.5.28+. Earlier builds on Gemini Enterprise, Google Cloud project pay-as-you-go, and ADC fall back to Gemini Carbon (High) and Gemini Hydrogen (High).

## Selecting models and thinking levels

Once enabled by your administrator, models appear automatically in your client:

### Antigravity App and IDE

Open the **Model picker** in the chat composer and select your preferred model (third-party models appear under **Other Models**).

**Anthropic Claude Opus 5.5** and **Anthropic Claude Sonnet 5.5** offer four thinking levels—`Low`, `Medium` (default), `High`, and `Max`—shown as separate entries in the picker (for example, **Claude Opus 5.5 (High)**). Higher levels allow deeper reasoning on complex tasks and consume more tokens.

### Antigravity CLI

Start a session with `--model` or switch mid-session using `/model`:

```bash
agy --model claude-opus-5-5-medium
agy --model claude-sonnet-5-5-medium
```

Or specify a base model ID with `--effort` (or `/effort` mid-session, `agy v1.2.11+`) to set the reasoning level (`low`, `medium`, `high`, or `max` for Claude 5.5; `xhigh` is supported on Gemini Neon, Gemini Helium, and Gemini Hydrogen):

```bash
agy --model claude-opus-5-5 --effort high
agy --model claude-sonnet-5-5 --effort high
```

### Orchestrator

**[Orchestrator](/docs/models#orchestrator)** (`gemini-pro-orchestrator`) appears automatically in the **Antigravity App** and **Antigravity CLI** (`agy --model gemini-pro-orchestrator`) whenever your account has eligible planner and executor models enabled. It is supported across **Gemini Enterprise**, **Google Cloud project pay-as-you-go**, **[Application Default Credentials (ADC)](/docs/business/authentication#application-default-credentials-adc)**, **Gemini Team plans**, and **Google Workspace pay-as-you-go**.

Each role resolves dynamically from your administrator-enabled catalog, defaulting to the first enabled model at `High` thinking effort (or the highest enabled effort level if `High` isn’t available):

*   **Planner (Orchestrator Model)**: **Gemini Neon** _(default)_, **Gemini Carbon**, **Gemini Argon** _(Gemini Enterprise via Google Cloud console or Gemini Platform API only)_, or **Claude Opus 5.5**
*   **Executor Model**: **Gemini Helium** _(default)_, **Gemini Hydrogen** _(fallback when Gemini Helium isn’t available)_, **Gemini Neon**, or **Claude Sonnet 5.5**

In local App and CLI sessions on supported builds, customize planner and executor models and effort levels under **Settings** > **Models** _(labeled **Models & Usage** in `v2.42`)_ > **Orchestrator Settings** (or the composer **Orchestrator** submenu) in the App, or under the **Orchestrator** row in `/model` in the CLI. Standalone `--effort` and `/effort` don’t apply to Orchestrator because effort is set per role.

*   **Custom selection versions**: Requires **Antigravity App `v2.40.0+`** or **CLI `v1.5.28+`** across all business and enterprise plans listed above. Earlier builds on Gemini Enterprise, Google Cloud project pay-as-you-go, and ADC fall back to pairing **Gemini Carbon (`High`)** with **Gemini Hydrogen (`High`)**.
*   **Gemini Helium on Enterprise and Google Cloud pay-as-you-go**: Requires **Antigravity App `v2.41.1+`** or **CLI `v1.5.32+`** plus administrator enablement, and is currently available in `global` and `us` locations. Organizations pinned to other regions fall back to **Gemini Hydrogen** as the default executor.
*   **Hosted Remote Agents**: Custom Orchestrator selection isn’t available on hosted [Remote Agents](/docs/remote-agents) (`antigravity.google.com/remote`) for business and enterprise accounts.

## Architectural transparency: Hybrid execution

When you select **Anthropic Claude Opus 5.5** or **Anthropic Claude Sonnet 5.5**, your chosen third-party model executes all primary reasoning, planning, tool orchestration, and code generation turns.

Lightweight first-party Gemini models continue to run in the background for high-frequency client-side coordination—such as context management and summaries. These background models consume first-party tokens, which can incur charges.

## Related pages

[Choose a model (all plans)](/docs/models)Compare model availability and capabilities across individual and enterprise plans.

[Gemini Enterprise setup](/docs/enterprise)Enable third-party partner models in the Google Cloud console under AI developer tools.