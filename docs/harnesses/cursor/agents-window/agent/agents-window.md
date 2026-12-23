#### Agent

# Agents Window

The Agents Window is Grok Build's agent-first interface. It gives you one workspace to build with agents across repos and environments, including your machine, the cloud, and remote SSH hosts. It combines parallel agents with the depth and control of a development environment.

You can switch back to the editor anytime, or keep both open.

\[Figure: The Agents Window: repositories and their agents down the sidebar, and one agent's thread, where it takes the ask, reads, edits and tests step by step, and hands back the files it changed for review while another agent finishes in the cloud.]

## Open the Agents Window

In the editor, press `Cmd+Shift+P` / `Ctrl+Shift+P` and run **Open Agents Window**.

\[Figure: The editor with the command palette open: Open typed, and Open Agents Window first among the matches.]

## Switch back to the editor

To return to the editor, press `Cmd+Shift+P` / `Ctrl+Shift+P` and run **Open IDE**. The current workspace opens in the editor.

\[Figure: The Agents Window with the command palette open over an agent's thread, and Open IDE found.]

To view or edit files without leaving the Agents Window, press `Cmd+P` / `Ctrl+P` to find a file, or `Cmd+Shift+F` / `Ctrl+Shift+F` to search across all files.

\[Figure: The Agents Window with currency.ts open in the editor panel, and Cmd+P finding the files that match invoice.]

## What only the Agents Window has

* **Multi-workspace:** work with agents across all your projects from one place.
* **Diffs view:** review and commit changes, and manage pull requests, without leaving the app.
* **Parallel agents:** run many agents in the cloud, and follow them from your phone, the web, Slack, GitHub, and Linear.
* **Local and cloud handoff:** move an agent from the cloud to your machine to iterate quickly, then back to the cloud so it keeps working on its own.
* **Cloud subagents:** hand a task to a [cloud subagent](/build/agents-window/subagents#cloud-subagents) with `/in-cloud`, or put a pull request on `/autopilot`. Long-running work then runs on its own VM and branch while you keep working locally.
* **Worktrees:** [run agents in isolated Git checkouts](/build/agents-window/configuration/worktrees) so each task has its own files and changes.

## Choose between the Agents Window and the editor

Use the Agents Window to run and manage many agents in parallel. If agents write most of your code, it lifts you to a higher level of abstraction.

Use the editor for the classic IDE, with VS Code extensions and flexible splits that show many files at once.

Both stay supported, and you can move between them anytime.

## Availability

Every user has the Agents Window by default, including members of Enterprise teams.
