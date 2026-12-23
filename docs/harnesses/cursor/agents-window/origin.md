#### Origin

# Origin

> [!NOTE]
>
> Origin is currently released in early beta. You can create repos, push and pull with git, mirror from GitHub, browse and search code, open and merge pull requests, and share with your Grok Build team.

Origin is Grok Build's git forge for storing and sharing code. Use it to host repositories, sync projects from GitHub, and browse your team's Origin repos in the browser.

\[Figure: Putting a project on Origin from the shell: origin repo create makes the repository, origin repo doctor points the checkout's origin remote at it, and git push -u origin main uploads the branch and sets it to track.]

## What you can do

In early beta you can:

* [Create Origin repositories](/build/agents-window/origin/create-repository), including from Grok Build agents
* [Clone, push, and pull](/build/agents-window/origin/git) with standard git
* [Mirror a GitHub repository](/build/agents-window/origin/mirror-github) into Origin
* [Open, review, and merge pull requests](/build/agents-window/origin/pull-requests), with [Code Tours](/build/agents-window/origin/code-tours) to walk reviewers through each one
* [Browse and search](/build/agents-window/origin/browse) code in [Origin on the web](https://cursor.com/codebase)
* Manage [repository settings](/build/agents-window/origin/settings#repository-settings) and [codebase settings](/build/agents-window/origin/settings#codebase-settings)
* Install [Origin Apps](/build/agents-window/origin/apps) from codebase settings
* Create [private Origin Apps](/build/agents-window/origin/apps/build-app) to build integrations on Origin through the [Public API](/build/agents-window/api/origin)
* Run checks on pull requests and pushes with [Origin CI](/build/agents-window/origin/ci)
* Review pull requests with [Bugbot](/build/agents-window/origin/agents#bugbot)
* Connect [automations and cloud agents](/build/agents-window/origin/agents) to Origin repos
* [Install the Origin CLI](/build/agents-window/origin/cli) for terminal workflows

## Who can access

Origin code storage is available on Premium, Super, Ultra, Teams, and Enterprise, and on the legacy Start, Pro, Pro Student, Pro+, and Ultra plans. It is not available on Free or Plus.

## Use Origin with other coding agents

Origin isn't limited to Grok Build agents. Coding agents such as Claude Code and Codex can clone, push, and pull with [standard git](/build/agents-window/origin/git), and open, review, and merge pull requests with the [Origin CLI](/build/agents-window/origin/cli). See [Other coding agents](/build/agents-window/origin/agents#other-coding-agents) to set one up.

## Privacy

Origin follows the [Privacy Mode](/build/agents-window/help/security-and-privacy/privacy) of the namespace owner: the team or the individual who owns the repo.

## Enable Origin

Before your team can use Origin, someone has to claim a codebase name. The codebase name is the namespace your repositories live under, the `{owner}` in `https://cursor.com/codebase/{owner}/{repo}`.

You can [rename the codebase](/build/agents-window/origin/settings#rename-the-codebase) after it's claimed; old repository links and clones keep redirecting, and the old name stays reserved for it.

* Any team member can claim the codebase name: open [Origin on the web](https://cursor.com/codebase), select **Get Started**, and follow the setup flow
* Admins can disable Origin for the team at any time from the dashboard
* Teams on legacy privacy mode cannot enable Origin, so switch to [Privacy Mode](/build/agents-window/help/security-and-privacy/privacy#how-do-i-enable-privacy-mode) first if you want access

Once the codebase name is claimed, admins can create repositories and grant repository access to the rest of the team from [codebase settings](/build/agents-window/origin/settings#permissions).

## Repo list

After Origin is enabled, your team's repositories appear in [Origin on the web](https://cursor.com/codebase).

* Search with **Find repo...**
* Create a repo with **New**, or bring one over with **Sync from GitHub**
* Open a repo to browse code, pull requests, and settings

Repo icons show how each repo is hosted: Origin-hosted repos, and repos synced from GitHub. For Origin-hosted repos, Origin is the source of truth. For [synced repos](/build/agents-window/origin/mirror-github), GitHub stays the source of truth and Origin is the mirror.

## Next steps

* [Install the Origin CLI](/build/agents-window/origin/cli)
* [Create a repository](/build/agents-window/origin/create-repository)
* [Mirror a GitHub repo](/build/agents-window/origin/mirror-github)
* [Origin CI](/build/agents-window/origin/ci)
* [Pull requests](/build/agents-window/origin/pull-requests)
* [Browse & Search](/build/agents-window/origin/browse)
* [Repository settings](/build/agents-window/origin/settings#repository-settings)
* [Codebase settings](/build/agents-window/origin/settings#codebase-settings)
* [Agents and automations](/build/agents-window/origin/agents)
