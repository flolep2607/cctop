#### Models

# Composer 2.5

* Model ID: composer-2.5

* Context window: 200k

* Max context: -

* Provider: SpaceXSI

* Capabilities: agent, thinking, images

* Speed: fast

* Cost: low

* Intelligence: frontier

Composer 2.5 is Grok Build's own agentic model. It builds on [Composer 2](https://cursor.com/blog/composer-2) with stronger intelligence on long agentic tasks, better effort calibration, tool selection, intent understanding, and reliability.

## Strengths

* Strong on long-horizon tasks via [reinforcement learning](https://cursor.com/blog/real-time-rl-for-composer) on [long-horizon coding tasks](https://cursor.com/blog/self-driving-codebases).
* Default fast variant for interactive sessions; standard tier further optimized for cost per token.
* Tuned for tool use, file edits, and terminal operations inside Grok Build.

## Tools

Composer 2.5 has access to all agent tools in the Agents Window including:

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

A **faster variant** with the same intelligence is also available at $3/M input and $15/M output tokens. Fast is the default in the product and is priced lower than other fast models at similar speeds.

Composer 2.5 draws from the weekly pool of [included models](/build/agents-window/models-and-pricing#included-models) included with every paid plan, alongside Grok 4.7, Grok 4.6, and Grok 4.5. On [legacy plans](/build/agents-window/account/pricing/legacy-cursor-plans), it draws from the monthly included models pool. Additional usage beyond the pool is charged at the rates below. All prices are per million tokens.

* Composer 2.5 (SpaceXSI): input $0.5/M, cache write -, cache read $0.2/M, output $2.5/M

* Composer 2.5 (Fast) (SpaceXSI): input $3/M, cache write -, cache read $0.5/M, output $15/M
