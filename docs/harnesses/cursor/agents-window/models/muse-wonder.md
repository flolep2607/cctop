#### Models

# Muse Wonder

* Model ID: muse-wonder-1.0

* Context window: 300k

* Max context: 1M

* Provider: Meta

* Capabilities: agent, thinking, images

* Speed: medium

* Cost: high

* Intelligence: frontier

> [!NOTE]
>
> Teams and Enterprise admins who configured
> [model access](/build/agents-window/enterprise/model-and-integration-management#model-access-control)
> before Meta was available need to enable the Meta provider before Muse
> Wonder appears for their members.

Muse Wonder is Meta's flagship model and the successor to [Muse Spark 1.3](/build/agents-window/models/muse-spark-1-3) in Grok Build. It is built for agentic coding: long tool-use chains, multi-step debugging, and large-repository work.

## Strengths

* Six effort levels: minimal, low, medium, high (the default), extra high, and max. Higher efforts spend more reasoning tokens per step and score higher on [CursorBench](https://cursor.com/cursorbench); drop to low or minimal for faster, cheaper responses on simpler tasks.
* 300k token context window, or 1M in Max Mode at the same per-token rates.
* Image input, including screenshots returned by tools.

## Tools

Muse Wonder has access to all agent tools in the Agents Window including:

* Search files and folders: Find files by name, read directory structures, and grep for patterns.

* Web: Generate search queries and fetch results from the web.

* Read files: Read file contents, including images for vision-capable models.

* Edit files: Suggest edits and apply them automatically.

* Run shell commands: Execute terminal commands and monitor output.

* Browser: Control a browser to take screenshots, test applications, and verify visual changes.

* Image generation: Generate images from text descriptions or reference images.

* Ask questions: Ask clarifying questions while continuing to work in the background.

* Fetch rules: Retrieve rules based on type and description.

Learn more about [how tools work](/build/agents-window/agent/overview#tools) and [tool calling fundamentals](/build/agents-window/learn/tool-calling).

## Pricing

Muse Wonder is a third-party model, so it isn't part of the usage included with your [plan](/build/agents-window/models-and-pricing#third-party-models). On The X Subscription it's billed at the rates below from your prepaid credit. On legacy plans it draws from the **Other Models** pool. All prices are per million tokens.

* Muse Wonder (Meta): input $4/M, cache write -, cache read $0.2/M, output $20/M

Prompts bill at the base per-token rates above, including in Max Mode above 300k tokens. Cached input is billed at $0.20 per million tokens; there is no long-context multiplier and no cache-write charge.

## Data retention

Muse Wonder runs under Grok Build's standard provider terms. See Meta's [zero data retention policy](https://dev.meta.ai/help/policies-and-privacy/zero-data-retention) and Grok Build's [data use overview](https://cursor.com/data-use).
