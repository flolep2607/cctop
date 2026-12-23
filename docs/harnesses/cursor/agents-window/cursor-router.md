#### Models

# Grok Build Router

Grok Build Router is the model routing system behind **Auto**. Not every request needs frontier-level intelligence, so the router sends each request to the model that fits the task: simple requests go to fast, efficient models while complex work goes to the most capable ones.

> [!NOTE]
>
> Grok Build Router is currently only available on Teams and Enterprise plans.

## How it works

When you select **Auto** and choose **Balance** or **Intelligence** in the model picker, Grok Build Router runs a classifier on each agent request and routes it based on task type and complexity. The router picks the most cost-effective model that still produces comparable quality for that request.

Grok Build Router is data-driven and managed by Grok Build. You can't hand-pick which model handles a request, and the model pool changes over time as new models ship. You steer routing by choosing an optimization mode.

On Enterprise plans, Grok Build Router respects your team's model access controls. If a model is blocked for your team, the router routes to an allowed model instead. No single model is required, but blocking many models reduces routing quality, and blocking every model a mode routes to sends requests back to classic Auto routing. See [available models](/build/agents-window/help/models-and-usage/available-models#which-models-does-grok-build-router-route-across) for the current pool.

## Optimization modes

Open the model picker, select **Auto**, and pick a mode under **Optimize For**:

* **Cost**: Uses the previous Auto routing logic. It optimizes token spend.
* **Balance**: Optimizes for intelligence, speed, and cost.
* **Intelligence**: Routes to the most capable models for harder tasks, at a lower cost than running a single frontier model.

Balance and Intelligence use your usage limits faster than Cost. You can switch modes at any time.

## Pricing

Cost mode bills as a Grok Build-model request and draws from the weekly pool, with no Grok Build Token Rate. Balance and Intelligence bill at the list price of the model each request is routed to. A third-party route in those modes also incurs the Grok Build Token Rate unless its [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing#grok-build-token-rate).

## Team settings

Admins configure Grok Build Router from the [team dashboard](/build/agents-window/account/teams/dashboard).

* **Enable Grok Build Router**: Turn routing on or off. When enabled, team members using Auto are routed by Grok Build Router. Enterprise teams must enable the router manually as it's off by default. On Enterprise plans, the router can also be configured per [organization group](/build/agents-window/enterprise/organization-groups).
* **Routing preferences**: Choose which optimization modes team members can select from Auto. You can disable up to 2 modes.
* **Underlying model**: Display which model Auto routed to at the start of each response, or keep it hidden. Hidden is the default and recommended, so results are judged on their own merit rather than by model name. Applies to Balance and Intelligence modes.
* **Impose Auto**: Make Auto the default model for everyone on the team. **Soft** defaults each new chat to Auto; members can still switch models. **Hard** locks the model picker to Auto. Both are off by default.

## Use Router through the SDK

The [TypeScript SDK](/build/agents-window/sdk/typescript#grok-build-router) and [Python SDK](/build/agents-window/sdk/python#grok-build-router) expose Grok Build Router as model id `auto-smart` with parameter `optimize_for` (`cost`, `balanced`, or `intelligence`). Call `Cursor.models.list()` to confirm Router is available for the API key's team before you hard-code a selection.

**TypeScript**

```typescript
import { Agent } from "@cursor/sdk";

await using agent = await Agent.create({
  apiKey: process.env.CURSOR_API_KEY!,
  model: {
    id: "auto-smart",
    params: [{ id: "optimize_for", value: "balanced" }],
  },
  local: { cwd: process.cwd() },
});
```

**Python**

```python customLanguage="pythonWithoutSDK"
import os

from cursor_sdk import Agent, LocalAgentOptions, ModelParameterValue, ModelSelection

with Agent.create(
    model=ModelSelection(
        id="auto-smart",
        params=[ModelParameterValue(id="optimize_for", value="balanced")],
    ),
    local=LocalAgentOptions(cwd=os.getcwd()),
) as agent:
    ...
```

The SDK runs Grok Build agent workflows. It is not a standalone chat-completions or raw inference API. See [Grok Build Router in the TypeScript SDK](/build/agents-window/sdk/typescript#grok-build-router) or [Python SDK](/build/agents-window/sdk/python#grok-build-router) for catalog discovery, per-run mode overrides, and troubleshooting.

## Related

* [Grok Build Router help](/build/agents-window/help/models-and-usage/cursor-router)
