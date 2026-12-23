#### Plans and pricing

# Team pricing

There are two business plans: Teams and Enterprise (Custom). On [The X Subscription](/build/agents-window/models-and-pricing), Teams is priced per seat, and each seat is Premium ($30/user/mo), Super ($100/user/mo), or Ultra ($200/user/mo), the same prices and weekly usage as the matching individual plans.

Team plans provide additional features like:

* Centralized team billing and administration, with usage stats also available via the [Admin API](/build/agents-window/account/teams/admin-api)
* Team marketplace for internal rules, skills, and plugins
* Agentic code reviews with Bugbot
* Cloud agents and automations with shared team context
* Usage analytics to understand team behavior
* Team-wide privacy mode enforcement and custom Chat data retention
* SAML/OIDC SSO

Grok Build recommends Teams for any customer that is happy self-serving, and [Enterprise](/build/agents-window/enterprise) for customers that need priority support, pooled usage, invoicing, SCIM, or advanced security controls. [Contact sales](https://cursor.com/contact-sales?source=docs-teams-pricing) to get started.

> [!NOTE]
>
> Teams created before The X Subscription use Standard ($40/user/mo) and Premium ($120/user/mo) seats with two monthly usage pools and on-demand usage. Those teams keep working as they are. See [Legacy Teams seats](#legacy-teams-seats).

## How pricing works

Teams pricing is based on paid seats and usage. Each paid seat includes weekly usage for first-party models, and the team shares a prepaid balance for usage beyond that.

### Seat tiers

Teams has three paid seat tiers and one free seat:

* **Premium**: $30/user/mo with the Premium weekly usage pool
* **Super**: $100/user/mo with the Super weekly usage pool, 3.75x Premium
* **Ultra**: $200/user/mo with the Ultra weekly usage pool, 12.5x Premium
* **Free**: $0/user/mo. Any Member or Admin can hold a Free seat. It has no team usage allowance; the member's usage draws from their own personal plan, or the small free allowance if they have none. Free seats are assigned through email invites or the Seat menu, not invite links

Seat tier is separate from role. Members and Admins can have any seat tier, and one team can mix tiers, for example three Premium seats and one Super seat. Plus isn't available for teams.

### Included usage

Each paid seat has its own weekly pool for first-party models (Grok 4.7, Grok 4.6, Grok 4.5, and Composer 2.5), shared across Grok Build and Grok for that person. Seats don't share weekly pools with each other, and usage doesn't transfer between team members. The pool refreshes weekly.

Third-party models aren't included. They're billed at public list API prices plus the [Grok Build Token Rate](#grok-build-token-rate), paid from the team's prepaid balance from the first request.

Admins can see team usage under **Usage** at [grok.com/dashboard](https://grok.com/dashboard) and per-member spend through the [Admin API](/build/agents-window/account/teams/admin-api).

The [Enterprise plan](/build/agents-window/enterprise) offers pooled usage shared between all users in a team. [Get in touch](https://cursor.com/contact-sales?source=docs-teams-pricing) with the Grok Build team to learn more.

### Additional usage and top-ups

Additional usage is any third-party model usage, plus any Grok Build model usage after a seat's weekly pool runs out. It's paid from a prepaid balance the whole team shares.

* Admins buy credit with one-time top-ups, or turn on **Auto Top-up** to refill the balance when it drops below a threshold
* Third-party models are billed at public list API prices plus the Grok Build Token Rate unless their [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing#grok-build-token-rate)
* first-party models beyond the weekly pool are billed at their token rates with no Grok Build Token Rate
* Cost mode (classic Auto) bills as a first-party model request. With Grok Build Router on, Balance and Intelligence bill at the routed model's list price, and a third-party route also incurs the Grok Build Token Rate unless that model is exempt
* No interruption in service or quality
* Tracked per user in your admin dashboard (see [spending data API](/build/agents-window/account/teams/admin-api#get-spending-data))
* Capped with a monthly additional usage limit

Additional usage stops when the prepaid balance is empty or the team's monthly additional usage limit is reached, whichever comes first. Manage the balance, Auto Top-up, and the limit under **Additional usage credits** at [grok.com/dashboard/billing](https://grok.com/dashboard/billing). Only admins can change these settings.

### Grok Build token rate

The Grok Build Token Rate is $0.25 per million tokens and is charged on eligible third-party model requests. This covers:

* Custom model execution (Tab, Apply, etc.)
* Infrastructure and processing costs

The Grok Build Token Rate applies to input tokens, output tokens, and cached tokens on eligible third-party model requests. This includes when Grok Build Router (Balance or Intelligence) routes to a third-party model. This applies to [BYOK](/build/agents-window/help/models-and-usage/api-keys) as well. Cost mode requests and first-party models, including Grok and Composer, are exempt. Third-party models are also exempt when their [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing#grok-build-token-rate), including for BYOK.

See [Auto modes](/build/agents-window/models-and-pricing#auto-modes) for Auto pricing.

## Active seats

Grok Build bills per active paid seat, not pre-allocated seats. Add, remove, upgrade, or downgrade users anytime and billing will adjust based on seat tier.

* Adding a member mid-cycle creates a pro-rated charge for the rest of the billing period
* Upgrading a seat applies right away and charges the pro-rated difference; downgrading applies at the end of the billing period
* Removing a member frees their seat for the next person who joins. Reduce seats in billing to stop paying for it at the end of the period
* Your renewal date stays the same

## Spending controls

Admins set one monthly additional usage limit for the whole team (no limit or a fixed amount), plus a default monthly limit per member and per-member overrides from the Members page. When the team limit is reached, paid additional usage pauses until next month or until an admin raises it, even if prepaid credit remains.

Contact [support@x.ai](mailto:support@x.ai) for volume discounts on larger teams.

## Legacy Teams seats

Teams created before The X Subscription have two paid seat types, Standard ($40/user/mo) and Premium ($120/user/mo, with 5x the Standard allowance), plus a free Unpaid Admin seat. Each paid seat includes monthly usage across two pools, first-party models and other models, and keeps working with on-demand usage after included usage is consumed. On-demand usage is on by default, billed in arrears, and capped with a team-wide spend limit.

Existing teams can keep adding seats and changing seat types without switching. A team owner or admin can move the team to The X Subscription from [the team Unify page](https://cursor.com/unify/team). See [Legacy Grok Build plans](/build/agents-window/account/pricing/legacy-cursor-plans) for the full comparison and [Team plans on The X Subscription](/x-subscription/overview) for what happens when a team switches.

## Model pricing

All prices are per million tokens. Per-model prices are listed on [Models and pricing](/build/agents-window/models-and-pricing).

## Plan comparison

Teams and Enterprise are compared side by side, with every admin control and a link to each, on [Teams vs Enterprise](/build/agents-window/enterprise/teams-vs-enterprise).
