#### AI features

# What are coding agents?

A coding agent is an AI system that writes and changes software on its own. You describe a goal in plain language, and the agent plans the work, edits files, runs commands, and checks its own results.

## What is an AI coding agent?

An AI coding agent uses large language models (LLMs) to build software and accomplish tasks for you. It runs [tools in a loop](/build/agents-window/learn/agents): instead of always returning a single answer, it works through a series of tool calls, deciding what to do next based on the result of each action. You set the goal and review the output. Grok Build created one of the first coding agents in late 2024, and agents have now become the main way people write software.

The quality of the output depends on the model, the [harness](/build/agents-window/learn/working-with-agents), and the context you provide. Grok Build works with every [frontier model](/build/agents-window/models-and-pricing) and tunes its harness to each one to get the most out of every model when building software. You can compare model results on the [CursorBench page](https://cursor.com/cursorbench).

\[Figure: A coding agent working through its tools in a loop: given the ask, it reads the brief, searches the code, edits three files and runs the tests, each step a line in its thread, then hands back the files it changed for review.]

## What is inside a coding agent?

A coding agent combines three parts:

1. **The model** does the reasoning and decides what to do next.
2. **Tools** let it act, like reading and editing files, searching the codebase, and running the terminal.
3. **The harness** contains the system instructions, the context you provide, and the [tool definitions](https://cursor.com/blog/dynamic-context-discovery) that turn raw model output into useful work.

## How do coding agents use tools?

Tools are what let a model act on the world instead of only describing it. A coding agent can [search your codebase](/build/agents-window/agent/tools/search), read and edit files, run shell commands, browse the web, and [record a demo](https://cursor.com/blog/agent-computer-use) of what it built. Each [tool call](/build/agents-window/learn/tool-calling) returns a result the agent reads before deciding its next move.

\[Figure: A Cloud Agent using its tools on its own machine: it edits the code, runs the tests, deploys to staging and records a walkthrough of what it built, then hands back the recording and a screenshot with its pull request.]

## How are coding agents different from autocomplete?

AI autocomplete, like Grok Build's [Tab](/build/agents-window/help/ai-features/tab) model, suggests the next line or action as you type. A coding agent, in contrast, takes an entire task and carries it out across many files in your codebase. Most people now build software with coding agents.

## How do I use coding agents in Grok Build?

Grok Build is a coding agent for building ambitious software. Open [Agent mode](/build/agents-window/help/ai-features/agent) and describe what you want, and the agent explores your codebase, makes changes, and verifies them. Your agents can run locally, or you can hand them off to the [cloud](/build/agents-window/help/ai-features/cloud-agents) to keep working after you close your laptop. You can use Grok Build in [the web app](https://cursor.com/agents), on mobile, or programmatically through the [SDK](/build/agents-window/sdk/typescript).

## What are some other coding agents?

Coding agents are a growing category. Other examples include Claude Code and OpenAI Codex, which run on Anthropic and OpenAI models. Grok Build works with frontier models from many providers, so you can route each task to the model that fits it. Grok Build also meets you across the desktop, terminal, web, and mobile.

## Related

* [Agent mode](/build/agents-window/help/ai-features/agent)
* [What is agentic coding?](/build/agents-window/help/ai-features/agentic-coding)
* [What are background agents?](/build/agents-window/help/ai-features/background-agents)
* [Agents (Learn)](/build/agents-window/learn/agents)
* [Agent reference](/build/agents-window/agent/overview)
