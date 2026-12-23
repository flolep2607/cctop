#### Models

# Grok 4.5

* Model ID: grok-4.5

* Context window: 256k

* Max context: -

* Provider: SpaceXSI

* Capabilities: agent, thinking

* Speed: medium

* Cost: medium

* Intelligence: frontier

> [!NOTE]
>
> Grok Build recommends using [Grok 4.7](/build/agents-window/models/grok-4-7) for stronger self-verification and longer-running work. Grok 4.5 remains available.

Grok 4.5 is a joint model from SpaceXSI for long-running tasks across software engineering and knowledge work. It combines the Grok base with continued training on trillions of tokens of Grok Build data and reinforcement learning on difficult, realistic problems.

## Strengths

* Handles long-running tasks that require using tools, checking results, recovering from mistakes, and adjusting its approach.
* Applies broad knowledge to software engineering, data science, finance, research, legal work, and other computer-based tasks.
* Solves multistep tasks in under half the steps of comparable frontier models.

## Effort levels

Grok 4.5 supports three effort levels: high (the default), medium, and low. Higher effort gives the model more time to think through difficult tasks. Use high for the hardest work; drop to medium or low when you want faster, cheaper responses on simpler tasks.

On Plus and on the legacy [Start plan](/build/agents-window/account/pricing/legacy-cursor-plans#start-india-only) (India only), Grok 4.5 is fixed at medium effort in non-fast mode. Effort switching and Fast mode are available on Premium and higher, and on the legacy Pro, Pro+, and Ultra plans.

## Tools

Grok 4.5 has access to all agent tools in the Agents Window, including:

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

Grok 4.5 draws from the weekly pool of [included models](/build/agents-window/models-and-pricing#included-models) included with every paid plan, alongside Grok 4.7, Grok 4.6, and Composer 2.5. On [legacy plans](/build/agents-window/account/pricing/legacy-cursor-plans), it draws from the monthly included models pool.

Additional usage beyond the pool at standard speed is priced at $2/M input tokens and $6/M output tokens. The Fast variant is priced at $4/M input tokens and $18/M output tokens. All prices are per million tokens.

* Grok 4.5 (SpaceXSI): input $2/M, cache write -, cache read $0.5/M, output $6/M

* Grok 4.5 (Fast) (SpaceXSI): input $4/M, cache write -, cache read $1/M, output $18/M
