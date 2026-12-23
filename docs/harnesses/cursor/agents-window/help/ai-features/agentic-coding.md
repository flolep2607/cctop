#### AI features

# What is agentic coding?

Agentic coding is building software by directing AI agents instead of writing every line yourself. You give an agent a goal, and it plans the work, edits code, runs commands, and verifies the result while you guide and review.

## How does agentic coding work?

You start with a prompt that describes the goal and any constraints. The agent uses tools to search code, edit files, and run the terminal, then reads each result before its next step. Grounding the prompt in real files and patterns produces better output. [Plan mode](/build/agents-window/help/ai-features/plan-mode) lets you review the approach before the agent writes any code.

## Where is agentic coding headed?

Agentic coding arrived in three steps:

1. **Tab autocomplete** handled repetitive edits one suggestion at a time.
2. **Synchronous agents** could hold more context and run longer, so developers directed them through prompt-and-response loops.
3. **Autonomous agents** now take on larger tasks over hours with less direction.

The [Developer Habits Report](https://cursor.com/insights/developer-habits) tracks how agentic coding is changing across millions of developer sessions.

\[Figure: Line chart of agent requests per Tab accept from January 2025 to February 2026. The ratio climbs from about 0.2 to 0.6 by mid-2025, passes 1 in December 2025, when agent requests overtook Tab accepts, and reaches about 1.6 by February 2026.]

Agents become mainstream and then the default. January to April 2025: models become usable and agent adoption scales. October 2025 to January 2026: models get smarter and agents become the default.

From here, agents are starting to run for hours and coordinate with each other. Developers use them to build larger software systems, and even [self-driving codebases](https://cursor.com/blog/self-driving-codebases) that keep improving with little intervention.

## What is agentic engineering?

Agentic engineering is the industry's way of working out what software engineering looks like when most code is written by coding agents, and engineering systems need to be redesigned to take advantage of AI. It's an evolution of the software engineering practices teams already rely on, aimed at cutting drudge work and shifting engineers' time toward higher-value tasks. One example is speeding up debugging and incident triage during on-call, so engineers can find the root cause faster.

## How do I start agentic coding in Grok Build?

Open [Agent mode](/build/agents-window/help/ai-features/agent) and describe a task in plain language. For larger work, use [Plan mode](/build/agents-window/help/ai-features/plan-mode) to review the approach first, then let the agent build. Hand long-running tasks to [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents) so they keep going while you do other work.

## Related

* [What are coding agents?](/build/agents-window/help/ai-features/coding-agents)
* [Agent mode](/build/agents-window/help/ai-features/agent)
* [Working with agents (Learn)](/build/agents-window/learn/working-with-agents)
* [The third era of AI software development](https://cursor.com/blog/third-era)
