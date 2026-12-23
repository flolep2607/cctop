# Plans

Google Antigravity is available to individual accounts under [terms](/terms) derived from Google’s Terms of Service. For organizations, the [Antigravity Terms of Service](/terms) govern **[Gemini Team plans](/docs/workspace#gemini-team-plans)** (up to 200 seats, available to any team or business with or without Google Workspace) and **[Workspace pay-as-you-go](/docs/workspace#set-up-pay-as-you-go)** with prepaid credits. Google doesn’t use your company data to train AI models on these plans. The [Google Cloud Terms of Service](https://cloud.google.com/terms) govern Antigravity when you use a [Google Cloud project](/docs/gemini-api) or [Gemini Enterprise](/docs/enterprise). To learn more, refer to [Antigravity for business and enterprise](/docs/business).

The plans on this page apply to personal Google Accounts. Google Workspace subscriptions don’t include Antigravity usage or higher individual rate limits; Workspace organizations can subscribe to **Gemini Team plans** (Team Standard or Team Premium), enable pay-as-you-go with prepaid credits in the Gemini Admin Console, or deploy Gemini Enterprise. Refer to [Google Workspace accounts](/docs/workspace) for your options.

Rate limits and model availability differ based on your [Google AI](https://one.google.com/about/google-ai-plans/) plan. Refer to [Models](/docs/models) for a breakdown of model availability.

## Baseline quota

All plans receive the following baseline features:

*   Use of Gemini models, including Gemini Helium and Gemini Hydrogen, as the core agent model
*   Unlimited Tab completions
*   Access to core product surfaces, including the desktop App, CLI, IDE extensions, Antigravity Web, and [Antigravity Mobile](/docs/mobile/overview/) (**Remote Control** and **Remote Agents (Cloud)** work on every personal plan, and where available, eligible personal accounts can check **Plan** and **Usage** or tap **Upgrade** and **Manage subscription** directly in the Android and iOS apps)

**Google AI Ultra** subscribers receive the following benefits:

*   The highest, most generous quota, refreshed every five hours
*   The highest weekly rate limits
*   Full access to frontier Gemini models and third-party partner models

**Paid Google AI Pro** subscribers (and trials bundled with eligible premium devices) receive the following benefits:

*   A high, generous quota, refreshed every five hours until the weekly limit is reached
*   A higher weekly rate limit
*   Access to frontier Gemini models—including Gemini Neon, Gemini Carbon, Gemini Helium, and Gemini Hydrogen—within your shared Gemini quota, plus paid-tier third-party models (refer to [Models](/docs/models) for availability)

**Google AI Pro trial** subscribers (standard free and promotional trials) receive different entitlements from paid Google AI Pro plans:

*   A lower quota entitlement and a more limited set of models (including Gemini Helium and Gemini Hydrogen) than paid Google AI Pro subscriptions, subject to available capacity
*   Trial and promotional benefits and usage limits may differ from paid subscriptions under the [Google One Terms of Service](https://one.google.com/terms-of-service)
*   To get paid Google AI Pro quotas and full model availability right away, [submit a request](https://one.google.com/support) to cancel your trial and switch to a paid plan (see [How do I upgrade to a paid Google AI plan?](/docs/faq#how-do-i-upgrade-to-a-paid-google-ai-plan))

**Free and Google AI Plus** users (not on Google AI Pro or Ultra plans) receive the following benefits:

*   A meaningful quota, refreshed weekly
*   A weekly rate limit
*   Access to Gemini Helium and Gemini Hydrogen

The baseline rate limits are primarily determined by available capacity and exist to prevent abuse. Under the hood, the rate limits correlate with the amount of work done by the agent, which can differ from prompt to prompt. As a result, you receive more prompts when your tasks are straightforward and the agent can complete the work quickly, while more complex tasks consume more quota.

Usage limits for this service are subject to modification. These adjustments may be necessary to manage system capacity and maintain service stability.

## Overages

Users on Google AI Pro or Ultra plans can use [purchased AI credits](https://one.google.com/ai/credits) (or any one-time promotional credits) for additional overage usage above the baseline quota. AI credits are consumed at standard Gemini Enterprise consumption pricing.

Once you exhaust the baseline quota for a particular model, credit usage is controlled by the **Enable AI credit overages** switch under **Settings** > **Usage** _(labeled **Models & Usage** or **Models** in earlier releases)_ in the Antigravity App (or the **Use AI Credits** setting in `/config` in the Antigravity CLI):

*   **On**: Antigravity uses your AI credits once you’re out of model quota. It always uses your model quota first, and switches back to it once it refreshes.
*   **Off**: Antigravity doesn’t use AI credits. Wait until the baseline quota refreshes before using this model further.

## Check your usage and quota

Monitor your remaining model quota, reset countdowns, and AI credit balance from whichever surface you use:

| Surface | How to check usage |
| --- | --- |
| **Antigravity App (Desktop)** | Open **Settings** > **Usage** _(labeled **Models & Usage** or **Models** in earlier releases)_ to view per-model-group quota cards, reset timers, and AI credits. For quick checks inside a chat, open **Model selector** > **View Usage**, or turn on the opt-in **[Context and quota indicator](/docs/settings#context-and-quota-indicator)** (**Settings** > **Appearance** > **Advanced Settings** > **Chat Layout**). |
| **Antigravity Web** | Open **Settings** > **Usage** or **Model selector** > **View Usage** to view model quota _(the composer context and quota ring isn’t available in cloud sessions)_. |
| **VS Code, Visual Studio, and Eclipse extensions** | Open **Model selector** > **View Usage** in the chat panel, open **Antigravity Settings** > **Usage** _(labeled **Models & Usage** or **Models** in earlier releases)_, or enable the opt-in **[Context and quota indicator](/docs/settings#context-and-quota-indicator)** in Antigravity **Settings** > **Appearance** > **Advanced Settings** > **Chat Layout**. For VS Code shortcuts, refer to [Check quota and usage](/docs/ide/extensions/vscode#check-quota-and-usage). |
| **JetBrains IDEs, Android Studio, Zed, and Xcode (ACP)** | Run `/usage` in the editor’s chat panel to view session token usage and remaining model quota without sending a prompt (refer to [Model quotas (`/usage`)](/docs/cli/commands/usage#using-usage-in-acp-editors)). |
| **Antigravity CLI** | Run [`/usage`](/docs/cli/commands/usage) (alias `/quota`) in an interactive session, run `agy usage` (`--json`) from your shell, check AI credits with [`/credits`](/docs/cli/commands/credits), or enable live **Model quota** and **Quota reset time** indicators under **Usage Indicators** in `/config` ([Status line](/docs/cli/statusline#built-in-usage-indicators)). |
| **Antigravity Mobile (Android and iOS)** | Open **Settings** > **Usage** for per-model-group remaining quota and reset timers, and view your active plan on the **Plan** card in **Settings** _(for eligible personal accounts)_. |

Note

Account and billing differences:

*   **Gemini Enterprise and Google Cloud accounts**: Per-model quota bars are hidden by default on accounts governed by Google Cloud Terms of Service, and the composer indicator shows context window usage only (**Context window indicator**). Administrators monitor Gemini Enterprise usage in the **[Gemini Admin Console](/docs/business/gemini-admin-console)** (**Usage & spend**) or [Google Cloud Billing](https://console.cloud.google.com/billing), and monitor Google Cloud project pay-as-you-go usage in Cloud Billing.
*   **Gemini Team plans and Google Workspace pay-as-you-go**: Team members can check their per-user 5-hour and weekly Gemini quota in **Settings** > **Usage** _(or **Models & Usage** / **Models**)_, **Model selector** > **View Usage**, or CLI [`/usage`](/docs/cli/commands/usage); Workspace pay-as-you-go displays pay-as-you-go status cards instead of personal quota bars. Administrators track organization usage and prepaid credits under **Usage & spend** in the Gemini Admin Console.
*   **Personal Gemini API key**: Quota meters and `agy usage` don’t apply to local API-key conversations in the desktop App or CLI API-key sessions. Monitor key spend and rate limits in [Google AI Studio](https://aistudio.google.com/usage).

## Bring your own Gemini API key

If you have a personal Google Account, you can use your own Gemini API key from [Google AI Studio](https://aistudio.google.com/apikey) to bill local conversation model usage directly at Gemini Developer API pricing instead of using your Antigravity plan quota:

*   **Antigravity App (desktop, `v2.38.0+`)**: Add your key in **Settings** > **Models** > **API Keys** and relaunch the app. Applies to local conversations and commit message generation only (Gemini models); cloud conversations and other features continue using your Antigravity plan. Refer to [Bring your own Gemini API key](/docs/models#bring-your-own-gemini-api-key) for setup steps and limitations.
*   **Antigravity CLI**: Configure `modelProvider: "gemini"` and `GEMINI_API_KEY`. Refer to [Using a Gemini API key](/docs/install?tab=cli#using-a-gemini-api-key).

Personal Gemini API keys aren’t supported for Google Workspace, [Gemini Enterprise](/docs/business), or managed enterprise accounts.

## Other

Individual Google AI plans do not support the following options:

*   Bring-your-own-key (BYOK) for enterprise or Google Workspace accounts, third-party model providers, or cloud conversations _(to pay per token with an API key or Google Cloud project in the CLI or Python SDK, refer to [Pay as you go and API keys](/docs/gemini-api))_
*   Bring-your-own-endpoint in the Antigravity App (custom Gemini-compatible endpoints are supported in [Antigravity CLI](/docs/install?tab=cli#point-the-cli-to-a-custom-endpoint) only)
*   Organizational tiers through a custom contract _(for business and enterprise options, refer to [Antigravity for business and enterprise](/docs/business))_