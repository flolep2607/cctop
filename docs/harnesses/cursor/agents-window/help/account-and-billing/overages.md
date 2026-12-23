#### Account and billing

# Usage-based charges

If you see charges beyond your base subscription, they're for additional usage: top-ups on [The X Subscription](/x-subscription/overview), or on-demand usage on a [legacy plan](/build/agents-window/account/pricing/legacy-cursor-plans).

## How do top-ups work on The X Subscription?

Top-ups add prepaid credit to your subscription. Credit pays for:

* **Third-party models** in Grok Build, like Claude or Gemini, from the first request. They aren't part of your included weekly pool. Premium and above only.
* **First-party models beyond your weekly pool**, at the same per-model rates as included usage.

You're charged when you buy credit or when an automatic top-up runs, not in arrears.

* **Manual top-up:** buy credit whenever you choose under **Additional usage credits** at [grok.com/dashboard/billing](https://grok.com/dashboard/billing).
* **Auto Top-up:** off until you turn it on. When it's on, it charges your saved payment method and adds the amount you chose whenever your balance drops below your threshold.
* **Teams:** the team shares one prepaid balance. Only admins can buy credit or change Auto Top-up.
* Top-up charges appear under **Billing & invoices** › **Invoices** at [grok.com/dashboard/billing](https://grok.com/dashboard/billing), separate from your subscription charge.

On Teams and Enterprise plans, eligible third-party model requests also include the [Grok Build Token Rate](/x-subscription/cursor-token-rate). This includes when Grok Build Router (Balance or Intelligence) routes to a third-party model. Cost mode requests and first-party models, including Grok and Composer, are exempt. Third-party models are also exempt when their [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing).

## How does on-demand pricing work on legacy plans?

Each legacy plan includes a monthly usage budget. If you exceed your included usage, additional requests are billed at API rates with no markup, in arrears each month.

* **Individual plans (Pro, Pro+, Ultra):** On-demand usage must be explicitly enabled in your settings.
* **Teams Standard and Premium:** On-demand usage is enabled by default. Team admins can disable it or set spend limits in the dashboard.
* On-demand usage has its own invoices and line items, distinct from your subscription.
* Eligible third-party requests on Teams and Enterprise also include the [Grok Build Token Rate](/x-subscription/cursor-token-rate). Third-party models are exempt when their [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing).

## How do I check my usage?

* **The X Subscription:** open **Usage** at [grok.com/dashboard/usage](https://grok.com/dashboard/usage) for your weekly pool, and **Additional usage credits** at [grok.com/dashboard/billing](https://grok.com/dashboard/billing) for your prepaid credit and what it's been spent on.
* **Legacy plans:** go to [grok.com/dashboard/billing](https://grok.com/dashboard/billing). You'll see **Included Usage**, covered by your subscription, and **On-Demand Usage**, charged above it.

## How do I prevent additional charges?

**On The X Subscription:**

* **Leave Auto Top-up off**, or turn it off under **Additional usage credits** at [grok.com/dashboard/billing](https://grok.com/dashboard/billing). Additional usage then stops once your weekly pool and any credit you already bought are used up. Credit you've already bought stays available until used or until it expires (currently 365 days after purchase).
* **Set a monthly additional usage limit**: Cap how much paid additional usage you can consume each month. When you reach it, additional usage pauses until next month or until you raise the limit, even if credit remains. See [Spend limits](/x-subscription/spending-caps).
* **Use first-party models**: Grok and Composer draw from your included pool instead of prepaid credit.
* **[Upgrade your plan](/build/agents-window/help/account-and-billing/pricing#how-do-i-change-plans-on-the-x-subscription)**: Super and Ultra include larger weekly pools.

**On a legacy plan:**

* **Disable on-demand usage**: On individual plans, turn it off in your spending settings to stop requests once your included usage runs out. On Teams, admins disable it in the team dashboard.
* **Set a spend limit**: Cap how much on-demand usage you're willing to pay that billing cycle. On individual plans, set this in your spending settings. On Teams, admins set it in the team dashboard. Raising it mid-cycle can make previously credited overage billable.
* **[Upgrade your plan](/build/agents-window/help/account-and-billing/pricing#how-do-i-change-plans-on-a-legacy-plan)**: Pro+ or Ultra give you higher included usage limits for first-party models and Other Models.

## What if usage goes over my spend limit?

Enforcement is not instant, so usage can briefly exceed your spend limit. Once the system recognizes that you have reached your spend limit, additional usage stops until you increase the limit or a new period starts. If a higher plan is available, upgrading can add included usage without raising the limit.

On legacy plans, the limited overage that occurs prior to enforcement is credited as a temporary spend-limit credit. That is not a refund or a permanent credit. You are billed up to your current limit. If you raise the limit in the same cycle, some or all of that credit may be billed, up to the new limit. Leave the limit unchanged, or turn off on-demand usage, to keep the credit.

## Why did my usage costs increase after the Grok Build Router launch?

Grok Build Router introduced new Auto optimization modes. On Teams and Enterprise with Grok Build Router on, Balance and Intelligence bill at the routed model's list price, including third-party models. Cost mode keeps billing as a first-party-model request.

If you were using the former Auto mode before the launch, you will be defaulted to Auto **Cost** mode.

See [Grok Build Router](/build/agents-window/help/models-and-usage/cursor-router) for mode details and [pricing and plans](/build/agents-window/help/account-and-billing/pricing#why-is-the-old-auto-mode-now-called-cost-mode) for the Cost rename.

## Related

* [Grok Build Router](/build/agents-window/help/models-and-usage/cursor-router)
* [Usage and limits](/build/agents-window/help/models-and-usage/usage-limits)
* [Spend limits](/x-subscription/spending-caps)
* [Team Pricing](/build/agents-window/account/teams/pricing)
* [Legacy plans](/build/agents-window/account/pricing/legacy-cursor-plans)
* [On-demand usage for mobile subscriptions](/build/agents-window/help/account-and-billing/on-demand-usage-for-mobile-subscriptions)
* [Pricing and plans](/build/agents-window/help/account-and-billing/pricing)
* [Billing and payments](/build/agents-window/help/account-and-billing/billing)
* [Invoices](/x-subscription/invoices-and-refunds)
