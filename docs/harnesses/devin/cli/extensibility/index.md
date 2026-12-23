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

# Extensibility Overview

> Customize and extend Devin CLI with rules, skills, plugins, subagents, MCP servers, and hooks, or import configuration from other tools.

Devin CLI is designed to be deeply customizable. You can shape how the agent behaves, what tools it has access to, and how it responds to events — all through configuration files in your project or home directory.

> [card] [Rules & AGENTS.md](https://docs.devin.ai/cli/extensibility/rules.md)
>
> Provide always-on context and instructions that guide the agent's behavior across every session.

> [card] [Skills](https://docs.devin.ai/cli/extensibility/skills/overview.md)
>
> Create reusable prompts and workflows the agent can invoke as slash commands or use autonomously.

> [card] [Plugins](https://docs.devin.ai/cli/extensibility/plugins/overview.md)
>
> Install and share bundles of skills across projects.

> [card] [Custom Subagents](https://docs.devin.ai/cli/subagents.md#custom-subagents)
>
> Define specialized subagent profiles with their own system prompts, tools, and models.

> [card] [MCP Servers](https://docs.devin.ai/cli/extensibility/mcp/overview.md)
>
> Connect external tool servers to give the agent access to APIs, databases, and more.

> [card] [Hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md)
>
> Run shell commands or LLM prompts at key points in the agent's lifecycle to enforce policies and automate workflows.

***

## How It All Fits Together

These features work at different layers:

* **Rules** shape the agent's personality and constraints — they're always active.
* **Skills** give the agent new capabilities it can invoke on demand.
* **Custom Subagents** define specialized worker profiles the agent can delegate tasks to.
* **MCP Servers** provide entirely new tools the agent can call.
* **Hooks** run shell commands or LLM prompts at lifecycle events (e.g., before a tool runs) to enforce policies or trigger workflows.

You can combine all of these in a single project. For example, you might have an `AGENTS.md` file with coding standards, a `review` skill for code review, an MCP server for your issue tracker, and hooks to block destructive commands.

***

## Where Configuration Lives

All project-level extensibility configuration lives in the `.devin/` directory at your project root:

```
my-project/
├── .devin/
│   ├── config.json             # Project config (permissions, imports)
│   ├── config.local.json       # Personal overrides (gitignored)
│   ├── mcp_config.json         # Project MCP servers
│   ├── mcp_config.local.json   # Personal MCP servers and secrets (gitignored)
│   ├── hooks.v1.json           # Lifecycle hooks (Claude Code compatible)
│   ├── skills/
│   │   └── review/
│   │       └── SKILL.md        # A custom skill
│   └── agents/
│       └── reviewer.md         # A custom subagent profile (reviewer/AGENT.md also works)
├── AGENTS.md                   # Project rules
└── src/
```

User-level configuration lives in `~/.config/devin/` and applies to all projects. On Windows, this path is `%APPDATA%\devin\` instead.

> [!TIP]
>
> Files with `.local.` in the name are automatically excluded from git, so you can have personal overrides without affecting your team.

***

## Importing From Other Tools

Devin CLI can read configuration from other AI coding tools you may already use:

| Source | What's Imported |
| - | - |
| `AGENTS.md` / `AGENT.md` / `CLAUDE.md` | Rules (always-on context) |
| `.cursor/rules/*.md` / `.cursor/rules/*.mdc` | Rules |
| `.windsurf/rules/*.md` | Rules |
| `.claude/` directory | Commands, [custom subagents](https://docs.devin.ai/cli/subagents.md#custom-subagents), [hooks](https://docs.devin.ai/cli/extensibility/hooks/overview.md) |
| `.github/skills/` (GitHub Copilot) | Skills |
| `.codex/skills/` (Codex) | Skills |
| `.kiro/skills/` (Kiro) | Skills |
| `opencode.json` (OpenCode) | MCP servers |
| `.zed/settings.json` (Zed) | MCP servers |

This means you can start using Devin CLI without rewriting your existing configuration. Import is enabled by default and can be controlled in your config file:

```json theme={null}
{
  "read_config_from": {
    "cursor": true,
    "windsurf": true,
    "claude": true,
    "copilot": true,
    "codex": true,
    "kiro": true,
    "opencode": true,
    "zed": true
  }
}
```

Set any provider to `false` to disable importing from it. See [Configuration Import](https://docs.devin.ai/cli/reference/configuration/read-config-from.md) for every provider key and the full list of source files.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.