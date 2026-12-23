#### Models and usage

# When should I use Grok 4.7?

Grok 4.7 is a first-party model, built together with SpaceXSI for coding and other knowledge work. It builds on Grok 4.6 with a larger base, longer training on harder multi-hour tasks, and stronger self-verification.

## What is Grok 4.7?

Grok 4.7 is designed for difficult, long-running tasks that require creative tool use, whether in software engineering, data science, finance, legal work, or anything else you do on a computer. It stays with complex multi-step work and checks its own results more carefully than Grok 4.6.

* General model for coding and general knowledge work
* Larger base than Grok 4.6, trained on harder multi-hour tasks
* 256k standard context window, with 500k long context and long-context rates above 256k input tokens
* Stronger self-verification on long-running agent work
* Four effort levels: low, medium, high, and xhigh

While Composer remains available for everyday coding speed and cost, Grok 4.7 is the general model aimed at harder, longer sessions.

## What are Grok 4.7 effort levels?

Grok 4.7 supports four effort levels: **low**, **medium**, **high**, and **xhigh**, so you can match compute to how hard the task is. Higher effort lets the model think longer on difficult tasks. Effort levels are more separated than in Grok 4.6. The named-model default is **high**. When using Auto, Grok Build uses the same default (**high**) at launch.

On Plus and on the legacy [Grok Build Start](/build/agents-window/help/account-and-billing/cursor-start) plan, Grok 4.7 is fixed at medium effort in non-fast mode. You cannot change the effort level or enable Fast mode on those plans. Move to Premium or higher, or a legacy Pro or higher plan, to choose effort levels and Fast mode.

## When should I choose Grok 4.7 over Composer?

* Choose **Grok 4.7** for harder, longer-running work: multi-step agents, large codebases, and tasks that stalled or felt short on Grok 4.6.
* Choose **Composer** for everyday coding where speed and cost matter most. Composer is not being deprecated.

## Which plans include Grok 4.7?

Grok 4.7 uses the same first-party credit treatment as Grok 4.6. Credits that apply to Grok 4.6 also apply to Grok 4.7. Included plan usage from the first-party pool covers 4.7 the same way.

Every paid plan includes access to Grok 4.7: Plus, Premium, Super, Ultra, Teams, and Enterprise on The X Subscription, and the legacy Start (India), Pro, Pro+, and Ultra plans. Grok 4.7 draws from the usage pool for first-party models included with your plan. On Plus and on the legacy Start plan, Grok 4.7 runs at a fixed medium effort level in non-fast mode.

## Where can I use Grok 4.7?

Grok 4.7 is available everywhere you use Grok Build:

* Desktop app
* Web and cloud agents
* [Grok Build TUI](/build/overview) (`grok`)
* SDK
* Automations
* iOS app

## Which regions support Grok 4.7?

Grok 4.7 is available in every country where Grok Build normally offers models, including the EU. See [Regions and model availability](/build/agents-window/help/security-and-privacy/regions) for what to do if a model is unavailable in your region.

## Is Composer being deprecated?

No. Composer remains available for everyday coding speed and cost; Grok 4.7 is the general model for harder, longer work.

## Why can't I see Grok 4.7?

Enterprise team admins manage model access at [grok.com/dashboard/workspace-settings](https://grok.com/dashboard/workspace-settings?section=models). See [model and integration management](/build/agents-window/enterprise/model-and-integration-management) for details.

If first-party models or Grok / SpaceXSI models are blocked for your team, an admin must enable them before members can use Grok 4.7.

Grok 4.7 is served under the Grok Build vendor catalog, so teams that previously blocked the xAI provider can still enable 4.7.

## Related

* [Available models](/build/agents-window/help/models-and-usage/available-models)
* [Grok 4.6](/build/agents-window/help/models-and-usage/grok-4-6)
* [Grok 4.5](/build/agents-window/help/models-and-usage/grok-4-5)
* [Usage and limits](/build/agents-window/help/models-and-usage/usage-limits)
* [Regions and model availability](/build/agents-window/help/security-and-privacy/regions)
* [Models reference](/build/agents-window/models-and-pricing)
