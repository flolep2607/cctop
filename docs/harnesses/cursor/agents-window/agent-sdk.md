#### Agent SDK

# Agent SDK

Agent SDK lets you define, test, evaluate, and deploy agents as code. It uses the Grok Build SDK harness
that powers Bugbot, Security Review, Approval Bot, and Rollouts.

An Agent's behavior is defined in a folder of Markdown and TypeScript that combines deterministic
code with model judgment. Agent SDK makes it easy to build useful agents, with APIs to interact on
Slack, pull requests, issue trackers, Grok Build, and the other places where you get work done.

After you deploy an agent, open [Deployed Agents](https://grok.com/dashboard/cloud-agents/deployed-agents) to
manage it.

## Get started with your coding agent

Paste this prompt into your coding agent. It installs the CLI, asks what your agent is for,
scaffolds and checks a first project, and tells you how to test and deploy it.

```text
Set up my first Agent SDK project.

Read https://docs.grok.com/build/agents-window/agent-sdk.md. Add .md to any page under
https://docs.grok.com/build/agents-window/agent-sdk/ to read it as Markdown.

1. Check that Node is 22.13 or newer, then run:
   npm install --global @grok/agent-sdk
2. Follow the agent-sdk-create-agent skill at
   "$(npm root -g)/@grok/agent-sdk/skills/create-agent/SKILL.md".
3. Do not deploy or push until I ask. End by telling me what the agent
   does, how to test it locally, and how to deploy it.
```

## Why Agent SDK

Your instructions, tools, and evals are files you review, test, and version like the rest of your
code. You write the instructions and tools, and Grok Build runs the model loop that calls them.

## When to use Agent SDK

| | Grok Build Automations | Grok Bot | Agent SDK |
| - | - | - | - |
| **You define** | A prompt, model, and trigger in the dashboard | Instructions, skills, and connected tools in the app | A versioned Markdown and TypeScript project |
| **Where it runs** | Grok Build-managed | Grok Build-managed | Grok Build-managed hosting or your infrastructure |
| **Choose it when** | The job fits a schedule or event trigger | You want to configure and talk to an agent without writing code | You want code around model judgment that your team can version control, review, test and hillclimb |

## Get started

Install `@grok/agent-sdk`, then scaffold and run a project. The package was `@cursor/bdk` before.

```bash
npm install --global @grok/agent-sdk
agent-sdk init ./my-bot
cd my-bot
agent-sdk dev
```

[Project layout](/build/agents-window/agent-sdk/reference/project-layout) explains every folder under `bot/`.

## Next steps

* [Build your first PR reviewer agent](/build/agents-window/agent-sdk/quickstart) step by step.
* Start from a [review or triage template](/build/agents-window/agent-sdk/templates/reviews) or the
  [owners-policy approver](/build/agents-window/agent-sdk/templates/agentic-owners).
* [Convert a Grok Build Automation](/build/agents-window/agent-sdk/guides/convert-automation) into an Agent SDK project.
* [Build agents with agents](/build/agents-window/agent-sdk/building-with-agents) using a coding agent.
* Look up commands in the [CLI reference](/build/agents-window/agent-sdk/reference/cli) and deployed-agent roles in
  [Access](/build/agents-window/agent-sdk/reference/access).

## Architecture

\[Figure: Agent SDK architecture]

You bring the agent as code: prompts as .md or .ts files, and deterministic code hooks. Grok Build-managed hosting or your infrastructure provides source control, issue tracker, and Slack triggers; model routing; evals; MCP connections; sessions, model loops, subagents, and tool calls; secret management; sandboxing; deployment; and storage and artifacts.
