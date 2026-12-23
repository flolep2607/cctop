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

# Hand Off to Cloud Devins

> Hand off a task from the Devin CLI to a cloud Devin session with /handoff, and bring a cloud session's pull request back to your machine.

When a task outgrows your local machine — or you want Devin to keep working while you step away — use the built-in `/handoff` command to transfer the current session to a cloud [Devin session](https://docs.devin.ai/get-started/first-run.md). The cloud session gets its own VM with a shell, browser, and full repo access, so it can keep going after you close your laptop.

```
/handoff fix the flaky integration tests in CI
```

The Devin CLI packages up the conversation context and your current git branch, then creates a cloud session that picks up where you left off. Track its progress from your terminal or in the [Devin web app](https://app.devin.ai).

If your terminal doesn't support clickable links, `/handoff` prints the cloud session URL.

> [!TIP]
>
> Run `/handoff` without a task description and the cloud session continues from where you left off automatically.

## When to hand off

Hand a task off when it needs more than your local terminal, or when you want it to run in the background:

* **VM or server** — running a dev server, hitting endpoints, Docker builds
* **Browser** — screenshots, OAuth flows, end-to-end tests, scraping
* **CI/CD** — pipeline debugging, deployments, infrastructure changes
* **Long-running work** — migrations, batch jobs, large refactors
* **Parallel execution** — offload work to the cloud while you keep coding locally

## What carries over

The cloud session starts in a fresh VM, so the CLI includes everything it needs to pick up the thread:

* **Repo and branch** — so the cloud session clones the right repo and checks out the branch you're on.
* **Conversation context** — what you and Devin have been working on in the current session.
* **Uncommitted changes** — your work-in-progress diff carries over, excluding local credential files. Commit or stash anything you don't want sent.

The cloud session clones the branch from `origin`, and the diff has a 100 KB limit. `/handoff` asks before it pushes anything, and only in these two cases:

* **Local commits that are not on `origin`** — `/handoff` asks to push your branch to `origin`.
* **Uncommitted changes larger than 100 KB** — `/handoff` asks to commit the changes on your branch as `WIP: handoff to Devin` and push the branch. The commit has your staged, unstaged, and untracked changes. Files that may hold credentials are not in the commit.

Your commit and push hooks run. The push never uses force. If you decline, or the commit or the push fails and you continue, the handoff sends the diff only.

## Hand off back to local

`/handoff` also works the other way. In a [cloud session](https://docs.devin.ai/cli/cloud.md) — started with `devin --cloud` or resumed with `devin --cloud --resume <url>` — use `/handoff` or `/pickup` to continue locally, even before the cloud session opens a pull request. If the session has a pull request, Devin fetches and checks out its branch before starting the local session.

> [!NOTE]
>
> Not using the Devin CLI? Claude Code, Codex, Cursor, or any coding agent can hand off through the Devin API. See [Hand off to Devin](https://docs.devin.ai/work-with-devin/devin-handoff.md) for setup and the prompt to use.

## Related resources

> [card] [Cloud CLI](https://docs.devin.ai/cli/cloud.md)
>
> Create, steer, and resume cloud sessions from the terminal

> [card] [Hand off to Devin](https://docs.devin.ai/work-with-devin/devin-handoff.md)
>
> Hand off from any coding agent, not just the Devin CLI


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.