#### Models

# Grok 4.7

* Model ID: grok-4.7

* Context window: 256k

* Max context: 500k

* Provider: SpaceXSI

* Capabilities: agent, thinking

* Speed: medium

* Cost: medium

* Intelligence: frontier

Grok 4.7 is a frontier model from SpaceXSI for coding and knowledge work. It builds on Grok 4.6 with a larger base, longer training on harder multi-hour tasks, and stronger self-verification.

## Strengths

* Stays with difficult, long-running work and checks its own results more carefully than Grok 4.6.
* Manages longer context more reliably, with a 256k standard window and 500k long context.
* Stronger on complex coding and multi-hour knowledge work.

## Effort levels

Grok 4.7 supports four effort levels: xhigh, high (default), medium, and low. Higher effort gives the model more time to work through difficult tasks. Effort levels are more separated than in Grok 4.6, so harder tasks spend more time thinking.

Fast is the default speed tier on Premium and higher, and on the legacy Pro, Pro+, and Ultra plans. On Plus and on the legacy [Start plan](/build/agents-window/account/pricing/legacy-cursor-plans#start-india-only) (India only), Grok 4.7 is fixed at medium effort at standard speed.

## Tools

Grok 4.7 has access to all agent tools in the Agents Window, including:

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

Grok 4.7 draws from the weekly pool of [included models](/build/agents-window/models-and-pricing#included-models) included with every paid plan, alongside Grok 4.6, Grok 4.5, and Composer 2.5. On [legacy plans](/build/agents-window/account/pricing/legacy-cursor-plans), it draws from the monthly included models pool.

Additional usage beyond the pool at standard speed is priced at $2/M input tokens, $0.50/M cached input tokens, and $6/M output tokens. Fast is $4/M input, $1/M cached, and $12/M output. When input exceeds  tokens, standard requests bill at 2x those rates and Fast requests bill at 3x the standard rates, up to a 500k context window. Long-context billing uses the input length only: if input is at or below  tokens, the full request uses the standard or Fast rates. All prices are per million tokens. The Grok API bills long context from 200k tokens instead; see [API pricing](/developers/pricing).

* Grok 4.7 (SpaceXSI): input $2/M, cache write -, cache read $0.5/M, output $6/M

* Grok 4.7 (Fast) (SpaceXSI): input $4/M, cache write -, cache read $1/M, output $12/M

* Grok 4.7 500k (SpaceXSI): input $4/M, cache write -, cache read $1/M, output $12/M

* Grok 4.7 500k (Fast) (SpaceXSI): input $6/M, cache write -, cache read $1.5/M, output $18/M
