#### Getting started

# Terminal UI

**The Grok Build TUI runs Grok Build in your terminal as the `grok` command.** Use it interactively, headlessly in scripts or bots, or through the Agent Client Protocol (ACP) in other apps. For the desktop app, see the [Agents Window](/build).

* [Install](#install)
* [CLI reference](/build/cli/reference)

## Install

Run the command for your system. It downloads the latest stable release and adds `grok` to your `PATH`:

```bash customLanguage="bashMacLinux"
curl -fsSL https://x.ai/cli/unified/install.sh | bash
```

```bash customLanguage="powershell"
irm https://x.ai/cli/unified/install.ps1 | iex
```

## Run Grok

Start Grok in your project folder:

```bash customLanguage="bash"
cd your-project
grok
```

If your shell can't find `grok`, open a new terminal.

On first launch, Grok opens your browser to sign in, and keeps you signed in after that. If there is no browser, use another method:

| Where you're working | Sign in with | Command |
| -------------------- | ------------ | ------- |
| Your own machine | Browser | `grok` |
| SSH or a remote machine | Device code | `grok login --device-auth` |
| CI and scripts | API key | `export XAI_API_KEY="xai-..."` |

For every sign-in option, see [Authentication](/build/enterprise#authentication).

## Ask your first question

At the prompt, start with a question that works in any repository:

```text
Explain this repo.
```

Grok reads the files it needs, shows each step as it runs, and answers with a summary of the codebase. Once you see that, the install, sign-in and project are all working.

Then point it at a file with `@`:

```text
@src/main.rs Walk me through this file.
```

In a session, `/usage` shows your credit usage.

## Features

* [Modes](/build/modes-and-commands) — Shift+Tab cycles modes; in Plan, Grok edits only Markdown until you approve.
* [Agent Dashboard](/build/features/dashboard) — Sessions grouped by state, with prompts answered inline from the number keys.
* [Plugins and MCP](/build/features/skills-plugins-marketplaces) — Add an MCP server with one command, and its tools sit beside the built-in ones.

In depth: [CLI reference](/build/cli/reference) · [Headless and scripting](/build/cli/headless-scripting) · [MCP servers](/build/features/mcp-servers) · [Custom models](/build/settings/reference#modelid) · [Enterprise deployments](/build/enterprise) · [Grok 4.7 on the API](/developers/grok-4-7#using-the-api) · [Grok Bot](/grok-bot/overview)

## Run headlessly

Headless mode is ideal for scripts, automations, or integration into other apps:

```bash customLanguage="bash"
grok -p "Explain this codebase"
grok -p "Explain the architecture" --output-format streaming-json
```

For its flags and output formats, see [Headless and Scripting](/build/cli/headless-scripting).

## Update

One command updates Grok for both interactive and headless use:

```bash customLanguage="bash"
grok update
```

To see what each release changed, read the [Changelog](https://grok.com/product/build/changelog).

## Requirements

* macOS (Apple silicon or Intel) or Linux (x86\_64 or arm64) with glibc 2.28 or later. Alpine and other musl-based distributions aren't supported. On Windows, use PowerShell or WSL.
* A terminal, and a project folder to run Grok in.
* A SpaceXSI account to sign in with, or an API key.

## Explore the Terminal UI documentation

**Get started**

* [Getting started](/build/overview)
* [What’s new](/build/whats-new)
* [Changelog](https://grok.com/product/build/changelog)

**Everyday use**

* [Modes and commands](/build/modes-and-commands)
* [Keyboard shortcuts](/build/keyboard-shortcuts)
* [Plan mode](/build/features/plan-mode)
* [Sessions](/build/features/sessions)
* [Background tasks](/build/features/background-tasks)
* [Agent dashboard](/build/features/dashboard)
* [Remote control](/build/features/remote-control)

**Agents and automation**

* [Subagents](/build/features/subagents)
* [Agent messaging](/build/features/agent-messaging)
* [Workflows](/build/features/workflows)
* [Worktrees](/build/features/worktrees)
* [Cloud send](/build/features/cloud-send)
* [Headless and scripting](/build/cli/headless-scripting)

**Customize**

* [AGENTS.md](/build/features/project-rules)
* [Skills and plugins](/build/features/skills-plugins-marketplaces)
* [MCP servers](/build/features/mcp-servers)
* [Hooks](/build/features/hooks)
* [Status line](/build/features/status-line)
* [Theming](/build/features/theming)

**Security and enterprise**

* [Permissions](/build/features/permissions)
* [Sandbox](/build/features/sandbox)
* [Enterprise deployments](/build/enterprise)
* [ZDR video storage](/build/settings/zdr-video-storage)

**Reference**

* [Settings](/build/settings)
* [Settings reference](/build/settings/reference)
* [CLI reference](/build/cli/reference)
* [Terminal support](/build/cli/terminal-support)
