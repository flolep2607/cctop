#### Origin

# Agents and automations

> [!NOTE]
>
> Origin is currently released in early beta. You can create repos, push and pull with git, mirror from GitHub, browse and search code, open and merge pull requests, and share with your Grok Build team.

Origin works with Bugbot, Grok Build Automations, and cloud agents so agents can review, change, and push code on your Origin repos.

## Bugbot

[Bugbot](/build/agents-window/bugbot) reviews pull requests on repositories hosted on Origin. There's no account to connect: your codebase already appears in Bugbot.

1. **Open Bugbot**

   Go to [Bugbot in Automations](https://cursor.com/automations/from-cursor/bugbot). Select the team that owns the codebase, or your personal account for a personal codebase.

2. **Open your codebase**

   Under **Organizations**, select the row whose **Source** is **Origin**. **Account** shows your codebase name.

3. **Turn on repositories**

   Turn on Bugbot for each repository you want reviewed.

On a team's codebase, repositories start off. Members who can't change Bugbot settings see **Request access**, which asks a team admin to turn the repository on. On a personal codebase, repositories you haven't changed are on once Bugbot is on for your account, so turn off the ones you don't want reviewed.

Bugbot posts a check named **Grok Build / Grok Build Bugbot** on each pull request it reviews. To start a review by hand, comment `bugbot run` on the pull request.

Repositories [mirrored from GitHub](/build/agents-window/origin/mirror-github) aren't listed, because their pull requests stay on GitHub. Set Bugbot up for them through the [GitHub integration](/build/agents-window/integrations/github).

## Automations

[Automations](/build/agents-window/cloud-agent/automations) run cloud agents on a schedule or when source-control events fire. Point an automation at an Origin repository the same way you would at a connected GitHub or GitLab repo.

Common triggers for Origin repos:

* **New push to branch**: for example push to `main` or `master`
* **Pull request opened**, **Pull request pushed**, and related PR events
* **Label change**, when a label is added to or removed from a pull request

Create automations from [Automations in the web app](https://cursor.com/automations), the Agents Window, or the `/automate` skill. Choose the Origin repository (or a multi-repo environment that includes it), set the trigger and prompt, then save and activate.

See [Automations](/build/agents-window/cloud-agent/automations) for [billing](/build/agents-window/cloud-agent/automations#billing), [sharing](/build/agents-window/cloud-agent/automations#share), and the full trigger list.

## Cloud Agents

[Cloud agents](/build/agents-window/cloud-agent) can work against Origin repositories: clone, branch, commit, and push.

On a repository created on Origin, agents can open Origin pull requests. On a repository [mirrored from GitHub](/build/agents-window/origin/mirror-github), agents open GitHub pull requests.

Attach a cloud agent to an Origin repo from your team's codebase the same way you attach one to other connected source control. Agents use your Grok Build account's Origin access.

### Local agents

A local agent in the Agents Window can also [create Origin repositories](/build/agents-window/origin/create-repository#create-with-a-grok-build-agent) with the [Origin CLI](/build/agents-window/origin/cli): install, sign in, `origin repo create`, set the remote, and push.

## Other coding agents

Coding agents outside Grok Build, such as Claude Code and Codex, work with Origin through git and the Origin CLI. [Install the CLI](/build/agents-window/origin/cli) on the machine where the agent runs, then sign in:

```bash
origin auth login
```

Sign-in also configures git's credential helper, so the agent can clone, push, and pull Origin repos over HTTPS with [standard git](/build/agents-window/origin/git).

Then install the Origin skill for your agent:

```bash
origin agent setup --harness claude-code
```

Pass `--harness codex` for Codex. For any other agent, `origin agent setup --print` prints the skill so you can add it wherever that agent reads skills.

The skill tells the agent to run `origin agent prompt` before its first `origin` command. The prompt is a guide to the installed CLI version, with topics for pull requests, reviews, CI, and stacks, so the agent can open, review, and merge pull requests. The agent uses your Origin access. For every option, see [Agents](/build/agents-window/origin/cli/reference/commands#agents) in the CLI reference.

> [!NOTE]
>
> The [Origin MCP server](/build/agents-window/api/origin/mcp) is available only in the Agents Window and Grok Bot for now.

## Related

* [Bugbot](/build/agents-window/bugbot)
* [Create a repository](/build/agents-window/origin/create-repository)
* [Pull requests](/build/agents-window/origin/pull-requests)
* [Origin API](/build/agents-window/api/origin)
