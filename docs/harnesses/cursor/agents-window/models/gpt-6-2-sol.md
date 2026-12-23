#### Models

# GPT-6.2 Sol

* Model ID: gpt-6.2-sol

* Context window: 272k

* Max context: 1M

* Provider: OpenAI

* Capabilities: agent, thinking, images

* Speed: medium

* Cost: medium

* Intelligence: frontier

GPT-6.2 Sol is an OpenAI model in the GPT-6 family, built for complex coding, computer use, and professional work. It supports a 272k standard context window, up to 1M tokens in long context, image inputs, and configurable reasoning effort.

## Reasoning effort

GPT-6.2 Sol supports five reasoning effort levels: `low`, `medium` (default), `high`, `xhigh`, and `max`.

## Tools

GPT-6.2 Sol has access to all agent tools in the Agents Window including:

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

GPT-6.2 Sol is a third-party model, so it isn't part of the usage included with your [plan](/build/agents-window/models-and-pricing#third-party-models). On The X Subscription it's billed at the rates below from your prepaid credit. On legacy plans it draws from the **Other Models** pool. All prices are per million tokens.

* GPT-6.2 Sol (OpenAI): input $2/M, cache write $2.5/M, cache read $0.1/M, output $10/M

* GPT-6.2 Sol (Fast Mode, Long Context (>272k)) (OpenAI): input $8/M, cache write $10/M, cache read $0.4/M, output $30/M

* GPT-6.2 Sol (Fast Mode) (OpenAI): input $4/M, cache write $5/M, cache read $0.2/M, output $20/M

* GPT-6.2 Sol (Long Context (>272k)) (OpenAI): input $4/M, cache write $5/M, cache read $0.2/M, output $15/M

A **Fast mode** tier (`gpt-6.2-sol-fast`) is available for priority processing at 2x the standard rates in both 272k standard context and 1M long context.

Requests over 272k input tokens use long-context pricing (up to 1M tokens) at 2x standard input, cache-write, and cache-read rates and 1.5x output rates. The same multipliers apply in Fast mode: long-context requests bill at 2x the Fast input, cache-write, and cache-read rates, and 1.5x the Fast output rate. Cache writes are billed at 1.25x the uncached input rate. Global endpoints use the rates above; regional and US-only endpoints are priced 10% higher. See [Privacy and Data Governance](/build/agents-window/enterprise/privacy-and-data-governance) for data residency details.
