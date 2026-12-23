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

# Models

> Available models in Devin CLI and how to configure them, including Adaptive routing and Fusion pairings.

Devin CLI supports multiple AI models. You can choose the best model for your task to optimize for maximum capability, speed, or cost efficiency.

## Recommended

> [card] [Fusion](https://docs.devin.ai/cli/fusion.md)
>
> For most users, we recommend **Fusion** — it delivers frontier intelligence for cheaper by pairing a frontier lead model with a cost-efficient sidekick.

***

## Available Models

Models release frequently. We typically support the latest and greatest models from **Anthropic**, **OpenAI**, **Google**, and **Cognition** within minutes of their launch. We also support a number of **leading open source models** like **DeepSeek**, **Kimi**, and **GLM**.

To stay up-to-date on model releases, consider following the [**Cognition** X account](http://x.com/cognition).

> [!NOTE]
>
> Short names like `opus`, `sonnet`, `swe`, `codex`, and `gemini` always resolve to the latest version in that model family.

### Reasoning / Thinking Levels

Some models support configurable reasoning levels, which control how much compute the model spends "thinking" before responding. You can cycle the thinking level with `Alt+T` (macOS: `Opt+T`) during a session.

***

## Setting the Model

> [tab] Command flag
>
> ```bash theme={null}
> devin --model opus -- refactor this module
> devin --model sonnet -- explain this code
> ```

> [tab] Slash command
>
> Switch models during a session:
>
> ```text theme={null}
> /model opus
> /model sonnet
> /model codex
> ```
>
> Run `/model` with no argument to open the model selector.

> [tab] Config file
>
> Set a default in `~/.config/devin/config.json` (on Windows, `%APPDATA%\devin\config.json`):
>
> ```json theme={null}
> {
>   "agent": {
>     "model": "swe-1-6-fast"
>   }
> }
> ```

***

## Pinned Models

Pin the models you switch between most often so you can cycle through them without opening the picker.

1. Run `/model` and highlight a model.
2. Press `Alt+P` (macOS: `Opt+P`) to pin or unpin it. Pinned models are listed first under a **Pinned** header.
3. From the input, press `Alt+N` (macOS: `Opt+N`) to switch to the next pinned model. Pins that are disabled for your team, hidden, or no longer available are skipped.

Pins are stored as model IDs in `agent.pinned_models` in your [config file](https://docs.devin.ai/cli/reference/configuration/config-file.md#agent), in the order you cycle through them:

```json theme={null}
{
  "agent": {
    "pinned_models": ["gpt-5", "swe-1-6-fast"]
  }
}
```

## Model Selection Tips

The correct choice of language model varies wildly from person-to-person and task-to-task. Many engineers working on the same project are convinced that their model is the best for the task, despite using different models. The fact of the matter is, AI can perform differently depending on your personal usage and writing style!

**As such, we strongly recommend trying multiple models to see which one you prefer.** At minimum we recommend trying `swe`, `gpt`, and `opus`. We find that the vast majority of use-cases can be covered by these three.

> [card] Complex refactoring
>
> Use `opus` or `gpt` for multi-file refactors, architecture changes, and tasks requiring deep reasoning.

> [card] Quick edits / cost-sensitive
>
> Use `swe` (fast) for straightforward edits, bug fixes, and questions. It's both fast and cheap at a reasonable level of intelligence.

> [!TIP]
>
> Enterprise teams can restrict which models are available through [Team Settings](https://docs.devin.ai/cli/enterprise/team-settings.md).


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.