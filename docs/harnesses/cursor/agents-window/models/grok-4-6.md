#### Models

# Grok 4.6

* Model ID: grok-4.6

* Context window: 256k

* Max context: -

* Provider: SpaceXSI

* Capabilities: agent, thinking

* Speed: medium

* Cost: medium

* Intelligence: frontier

> [!NOTE]
>
> Grok Build recommends using [Grok 4.7](/build/agents-window/models/grok-4-7) for stronger self-verification and longer-running work. Grok 4.6 remains available.

Grok 4.6 is a frontier model from SpaceXSI for complex coding and knowledge work. It builds on Grok 4.5 with improved instruction following and long-horizon agentic work.

## Strengths

* Handles long-running tasks that require using tools, checking results, and adjusting its approach.
* Works across code, documents, spreadsheets, and PDFs.
* Follows detailed instructions more reliably than Grok 4.5.

## Effort levels

Grok 4.6 supports four effort levels: xhigh, high (default), medium, and low. Higher effort gives the model more time to work through difficult tasks.

Fast is the default speed tier on Premium and higher, and on the legacy Pro, Pro+, and Ultra plans. On Plus and on the legacy [Start plan](/build/agents-window/account/pricing/legacy-cursor-plans#start-india-only) (India only), Grok 4.6 is fixed at medium effort at standard speed.

## Tools

Grok 4.6 has access to all agent tools in the Agents Window, including:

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

Grok 4.6 draws from the weekly pool of [included models](/build/agents-window/models-and-pricing#included-models) included with every paid plan, alongside Grok 4.7, Grok 4.5, and Composer 2.5. On [legacy plans](/build/agents-window/account/pricing/legacy-cursor-plans), it draws from the monthly included models pool.

Additional usage beyond the pool at standard speed is priced at $2/M input tokens, $0.50/M cached input tokens, and $6/M output tokens. The Fast variant is priced at $4/M input tokens, $1/M cached input tokens, and $12/M output tokens. All prices are per million tokens.

* Grok 4.6 (SpaceXSI): input $2/M, cache write -, cache read $0.5/M, output $6/M

* Grok 4.6 (Fast) (SpaceXSI): input $4/M, cache write -, cache read $1/M, output $12/M
