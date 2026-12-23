#### Account and billing

# Bugbot usage-based billing

On May 11th, [Grok Build announced](https://cursor.com/blog/may-2026-bugbot-changes) that Bugbot is moving from per-seat billing to usage-based billing for Teams and Individual plans. The average Bugbot run costs between $1.00 and $1.50, depending on PR size and complexity.

## When does Bugbot usage-based billing take effect?

For new customers, Bugbot usage-based billing is available immediately.

For existing customers, the change applies at your **next billing renewal after June 8th, 2026**. Your current Bugbot billing stays the same until then.

Examples of when the change applies:

* If your monthly billing cycle starts on May 1st, 2026, the new billing model does not apply on June 1st. It applies to the cycle that starts on July 1st.
* If you purchased an annual subscription in May 2026, usage-based billing applies at your renewal in May 2027.

## How does Bugbot usage-based billing work for Teams?

For Teams, Bugbot reviews are charged from on-demand usage. You can turn on on-demand usage from your [Grok Dashboard](https://grok.com/dashboard/billing).

## How does Bugbot usage-based billing work for individual plans?

For Individual plans, Bugbot bills first from included usage. Once your included usage is consumed, Bugbot bills from on-demand usage if you've enabled it.

If on-demand usage is disabled, Bugbot pauses until your next billing cycle, when limits reset. You can turn on on-demand usage from your [Grok Dashboard](https://grok.com/dashboard/billing).

## What are Bugbot effort levels?

Alongside usage-based billing, Bugbot supports configurable effort levels for reviews:

* **Low:** Optimizes for cost, with quality close to Default. Reviews are cheaper and take longer.
* **Default:** Bugbot continues to use the same effort level as it does today. Optimized for efficiency and speed.
* **High:** Bugbot spends more time reasoning. Reviews are more expensive and take longer, but Bugbot may find more bugs.
* **Smart:** Describe in natural language when Bugbot should use low, default, or high effort. Grok Build will dynamically set effort levels based on your instructions.

You can configure effort levels from **Settings** in [Bugbot Automations](https://cursor.com/automations/from-cursor/bugbot).

## Do reviews Bugbot skips use Bugbot usage?

A review Bugbot skips because the PR is too large records no review usage. On the [legacy seat-based plan](/build/agents-window/bugbot/legacy-pricing), starting that review can still add a Bugbot seat before Bugbot checks the PR size.

## Does Bugbot learning use Bugbot usage?

Yes. When **Automatically Learn Rules** is on, Bugbot runs a learning pass each time a pull request is merged or closed. That pass uses Bugbot usage like a review and posts nothing on the pull request. `@cursor remember` and a manual backfill use Bugbot usage too.

To stop automatic learning, turn off **Automatically Learn Rules** for the organization in [Bugbot in Automations](https://cursor.com/automations/from-cursor/bugbot). A repository set to manual-only skips it. On a personal account, running Bugbot **only when mentioned** also skips it. A team member's personal setting doesn't stop learning for the team. See [Learned rules](/build/agents-window/bugbot#learned-rules).

## How to switch to usage-based Bugbot early

Existing customers can switch to usage-based Bugbot in their [Grok Dashboard](https://grok.com/dashboard/bugbot).

If you switch early, Grok Build will apply pro-rated credits for any pre-paid seat fees to your account.

## Related

* [Pricing and plans](/build/agents-window/help/account-and-billing/pricing)
* [Billing and payments](/build/agents-window/help/account-and-billing/billing)
* [Usage-based charges](/build/agents-window/help/account-and-billing/overages)
* [Bugbot](/build/agents-window/help/ai-features/bugbot)
