---
agent:
  instructions: Use this search API to find relevant content across this site with keywords or natural-language queries, instead of crawling individual pages. Results are returned in Markdown.
  endpoint: https://docs.devin.ai/.well-known/search?q={query}
  method: GET
  documentation: https://developers.cloudflare.com/ai-search/how-to/search-for-agents/
---

> ## Documentation Index
> Fetch the complete documentation index at: https://docs.devin.ai/llms.txt
> Use this file to discover all available pages before exploring further.

# Adaptive

> Adaptive is Cognition's intelligent model router that automatically selects the best AI model for each task.

## Selecting Adaptive

To select Adaptive, run `/model adaptive` during a session, pass `--model adaptive` when launching, or set it as your default in `~/.config/devin/config.json` (on Windows, `%APPDATA%\devin\config.json`):

```json theme={null}
{
  "agent": {
    "model": "adaptive"
  }
}
```

You can switch away from Adaptive to a specific model at any time with `/model`.

Adaptive is an intelligent model router that automatically selects the best model for each task. Instead of manually choosing between dozens of models, Adaptive analyzes your prompt and routes it to the model that will deliver the best result.

## How it works

When you select **Adaptive**, Devin evaluates each request and dynamically chooses the right underlying model. Simple tasks get routed to fast, efficient models. Complex tasks get routed to more capable ones.

This means you get the right level of intelligence for every prompt without overspending on premium models for routine work. Adaptive helps your usage allowance last longer by avoiding unnecessary use of expensive models.

> [!TIP]
>
> For most users we recommend Fusion — it pairs a frontier lead model with a cost-efficient sidekick. See [Fusion in Devin CLI](https://docs.devin.ai/cli/fusion.md) and [Fusion in Devin Desktop](https://docs.devin.ai/desktop/fusion.md).

## Enterprise availability

For enterprise organizations, Adaptive is disabled by default. An admin must enable the Adaptive setting on the enterprise settings page. Team members can then select Adaptive in the model picker.

* **Devin Desktop**: Go to **Settings > Devin Desktop > Models**. In the **Model routing** section, turn on **Adaptive**.
* **Windsurf**: Go to **Team Settings > Models** and toggle **Adaptive model router** on.

> [!NOTE]
>
> If Adaptive shows as unavailable after it is enabled, check your model restrictions. Adaptive routes across a pool of models, so it needs those models to be allowed for your team.

## Pricing

Adaptive pricing depends on your billing plan.

> [tab] Self-serve
>
> Adaptive draws down your quota at a **fixed per-token rate**, regardless of which underlying model is selected for a given request.
>
> | Token type | Cost per 1M tokens |
> | :- | :- |
> | Input tokens | \$0.50 |
> | Output tokens | \$2.00 |
> | Cache read tokens | \$0.10 |
>
> These rates also apply to extra usage beyond your included quota.
>
> Because Adaptive routes simpler tasks to lighter models, it typically consumes fewer tokens overall than manually selecting a frontier model for every request. This makes it the most cost-effective option for most users.

> [tab] Enterprise (Cognition Platform - ACUs)
>
> For customers on the Cognition platform, Adaptive usage is metered in **ACUs** (Agent Compute Units). ACU consumption scales with the tokens used and the model selected by the router for each request.

> [tab] Enterprise (Legacy Credits)
>
> For enterprise customers on credit-based billing, Adaptive uses **variable-token credit pricing**. Each request consumes credits based on the actual tokens used and the model that Adaptive selects for that request according to your credit rate.
>
> This means cheaper models cost fewer credits per request, and Adaptive's routing naturally favors cost-efficient choices — so your credit pool lasts longer compared to always selecting a premium model.

## Tips for getting the most out of Adaptive

* **Be specific with your prompts.** Clear, focused instructions help Adaptive route to the right model and reduce unnecessary token usage.
* **Leverage prompt caching.** Staying on the same model across turns in a conversation enables caching, which significantly reduces input token costs. Adaptive takes this into account when routing.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.