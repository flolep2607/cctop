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

# Skills Overview

> Skills are reusable SKILL.md prompts and workflows for Devin CLI, invoked with a slash command or by the agent, with their own permissions.

Skills are self-contained units of functionality that you can teach to Devin CLI. They bundle prompts, tool access, permissions, and workflows into a reusable package that can be invoked by either the agent or the human operator.

***

## What Are Skills?

Think of skills as expert knowledge you give the agent. A skill might teach it how to:

* Review code according to your team's standards
* Generate a specific type of component
* Run a deployment workflow
* Perform a security audit
* Set up a new service from a template

> [card] Slash command invocation
>
> Users can invoke skills with `/skill-name` in the chat.

> [card] Agent autonomy
>
> The agent can invoke skills on its own when relevant.

> [card] Scoped permissions
>
> Skills can have their own permission grants and restrictions.

> [card] Auto-approved tools
>
> Pre-approve the tools a skill needs so it runs without permission prompts.

> [card] Subagent execution
>
> Run skills as independent [subagents](https://docs.devin.ai/cli/subagents.md) with their own context window.

> [card] Model override
>
> Use a different [model](https://docs.devin.ai/cli/models.md) for specific skills.

***

## Quick Example

Create a code review skill at `.devin/skills/review/SKILL.md` (or `.windsurf/skills/review/SKILL.md`):

```markdown theme={null}
---
name: review
description: Review code changes before committing
allowed-tools:
  - read
  - grep
  - glob
  - exec
---

Review the current git diff and provide feedback:

1. Run `git diff --staged` (or `git diff` if nothing is staged)
2. Check for:
   - Logic errors or bugs
   - Missing error handling
   - Security issues
   - Style inconsistencies
3. Summarize findings and suggest improvements
```

Now you can invoke it with `/review` in any session.

***

## How Skills Work

When a skill is invoked:

1. The skill's prompt is injected into the conversation
2. Tools listed in the skill's `allowed-tools` (if specified) are auto-approved, so they run without a permission prompt. Unlisted tools stay available and go through the normal permission checks
3. The skill's `permissions` (`allow`, `deny`, `ask`) are applied. Use `permissions.deny` to block a tool while the skill runs
4. The specified model is used (if different from the current one)

> [!NOTE]
>
> `allowed-tools` and `permissions` apply to skills that run inline. A skill that runs as a [subagent](https://docs.devin.ai/cli/extensibility/skills/creating-skills.md#running-skills-as-subagents) (`subagent: true` or `agent:`) gets its tool access from the subagent profile instead.

***

## Skill Triggers

Skills can be invoked in two ways:

| Trigger | Description | Default |
| - | - | - |
| `user` | User can invoke with `/skill-name` | Enabled |
| `model` | Agent can invoke autonomously when relevant | Enabled |

```yaml theme={null}
---
name: security-check
triggers:
  - user
  - model
---
```

Set `triggers: [user]` to prevent the agent from invoking a skill on its own.

***

## Third-party Skills

We support the `.agents` skills standards, so third-party skill installation tools work with Devin CLI.

> [!WARNING]
>
> Third-party skills can execute arbitrary code, so install them at your own risk.

***

## Where Skills Live

Skills can be scoped to a single project or shared across all projects:

| Location | Scope | Committed to git? |
| - | - | - |
| `.agents/skills/<name>/SKILL.md` | Project-specific | Yes |
| `.devin/skills/<name>/SKILL.md` | Project-specific | Yes |
| `.windsurf/skills/<name>/SKILL.md` | Project-specific | Yes |
| `.kiro/skills/<name>/SKILL.md` | Project-specific | Yes |
| `~/.agents/skills/<name>/SKILL.md` | Global (all projects) | No |
| `~/.config/devin/skills/<name>/SKILL.md` | Global (all projects) | No |
| `~/.codeium/<channel>/skills/<name>/SKILL.md` | Global (all projects, channel-dependent) | No |
| `~/.kiro/skills/<name>/SKILL.md` | Global (all projects) | No |

**Project skills** live in the `.devin/skills/` or `.windsurf/skills/` directory at your project root and are committed to version control, making them shareable with your team. Both locations use the same `SKILL.md` format.

**Global skills** live in `~/.config/devin/skills/` (following [XDG conventions](https://specifications.freedesktop.org/basedir-spec/latest/)) or `~/.codeium/<channel>/skills/` (where `<channel>` is `windsurf`, `windsurf-next`, or `windsurf-insiders` depending on your CLI channel) and are available in every project on your machine.

Devin CLI also reads skills that other tools keep in their own directories, such as `.claude/skills/`, `.github/skills/`, `.codex/skills/`, and `.kiro/skills/`. See [Configuration Import](https://docs.devin.ai/cli/reference/configuration/read-config-from.md) for each tool's locations and how to turn one off.

> [!NOTE]
>
> **Windows:** The global skills path follows your system's application data directory. On Windows, use `%APPDATA%\devin\skills\<name>\SKILL.md` (typically `C:\Users\<YourUser>\AppData\Roaming\devin\skills\<name>\SKILL.md`) instead of `~/.config/devin/skills/`.

***

## Next Steps

> [card] [Creating Skills](https://docs.devin.ai/cli/extensibility/skills/creating-skills.md)
>
> Learn the full skill format including frontmatter options, dynamic content, and examples.

> [card] [Plugins](https://docs.devin.ai/cli/extensibility/plugins/overview.md)
>
> Bundle skills into a plugin you can install and share across projects.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.