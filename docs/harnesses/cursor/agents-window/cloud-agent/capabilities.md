#### Cloud Agents

# Capabilities

## Computer use

Each cloud agent runs in its own isolated VM with a full desktop environment. Agents can use a mouse and keyboard to control the desktop and browser, allowing them to interact with the software they build like a human developer.

This means agents can start dev servers, open the app in a browser, click through UI flows, and verify their changes work before pushing a PR. Read more in the [announcement blog post](https://cursor.com/blog/agent-computer-use).

A Cloud Agent's [subagents](/build/agents-window/subagents) run on their parent agent's computer unless they're placed on a machine of their own, such as a [cloud subagent](/build/agents-window/subagents#cloud-subagents) on its own VM. A subagent that shares its parent's computer also shares its screen: its screenshots show the parent's desktop, and its mouse and keyboard actions act on it.

On [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted), start the worker with `--computer-use` to let the agent drive that machine's desktop. macOS and x64 [Windows](/build/agents-window/cloud-agent/self-hosted/computer-use#windows) workers use the Cursor Computer Use helper app; Linux workers use an X11 display. See [Computer use and desktop sharing](/build/agents-window/cloud-agent/self-hosted/computer-use).

## Demos and artifacts

\[Figure: A Cloud Agent finishing its run: it edits the dashboard, runs the tests, deploys to staging and records a walkthrough, then hands back the recording and a screenshot and opens the pull request, while other Cloud Agents work in the sidebar.]

Agents create artifacts such as screenshots, videos, and log references to demonstrate their work. These artifacts are attached to the PR so you can quickly validate changes without checking out the branch locally.

### Artifacts in GitHub

You can opt-in to have Cloud Agents embed artifacts directly into GitHub pull request descriptions by enabling the **Post artifacts to GitHub** setting in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/preferences).

> [!NOTE]
>
> GitHub's [image proxy](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) requires public URLs, so artifacts in PR descriptions use long, unguessable URLs that are viewable without authentication. For context, GitHub used public URLs for all issue and PR attachments until [May 2023](https://github.blog/changelog/2023-05-08-more-secure-private-attachments).

## Remote desktop control

You can take control of the agent's remote desktop to interact with the software the agent is building. Hand control back to the agent at any time to let it keep working.

Cloud agents run in a remote VM that can be fully onboarded with your repo, dependencies, tooling, and setup scripts. This allows you to test changes directly in the agent's VM without checking out the branch on your local machine.

## MCP tools

Cloud agents can use [MCP (Model Context Protocol)](/build/agents-window/mcp) servers configured for your team. This gives agents access to external tools and data sources like databases, APIs, and third-party services during their runs.

Add and enable personal MCP servers through the MCP dropdown in [the Grok Build web app](https://cursor.com/agents). Team admins configure shared servers under **Dashboard -> Plugins & MCPs**.

Admins can link shared Team MCP servers to the [Default team marketplace](/build/agents-window/plugins#migrate-existing-team-mcps). Linking keeps the servers available to Cloud Agents and also makes them available for teammates to install and configure in the Agents Window, IDE, and CLI.

Cloud agents support OAuth for MCP servers that need it. OAuth is per-user, including for MCP servers shared at the team level.

### Custom MCP servers

You can add custom MCP servers using either **HTTP** or **stdio** transport. SSE and `mcp-remote` are not supported.

MCP configurations are encrypted at rest. Sensitive fields are redacted and cannot be read back by any user after saving:

* **`env`**: environment variables for stdio servers
* **`headers`**: request headers for HTTP servers
* **`CLIENT_SECRET`**: OAuth client secret for HTTP servers

### HTTP vs stdio

* **HTTP (recommended)**: server configurations are never present in the cloud agent's VM environment. The agent does not have access to refresh tokens, headers, or other credentials. Tool calls are proxied through the backend.
* **Stdio**: servers run inside the cloud agent's VM, so the agent has access to the server's configuration and environment variables. This is similar to how stdio MCPs work in the Grok Build IDE.

> [!NOTE]
>
> Stdio servers depend on the VM environment to execute. Grok Build can't verify that a stdio server will run until a cloud agent launches. Prefer HTTP MCP servers when possible, and configuring your [environment setup](/build/agents-window/cloud-agent/setup) correctly if you use stdio servers.

### Grok Build cloud MCP

The Grok Build Cloud MCP is a built-in diagnostics server available during Cloud Agent runs. It lets an agent inspect the current run, browse related runs in the same environment, and fetch transcripts, diff metadata, environment details, run events, and setup logs without manually collecting links and files.

Team admins can disable Grok Build Cloud MCP for their team from **MCP Configuration** in [team settings](https://grok.com/dashboard/workspace-settings?section=mcp-configuration). See [Team dashboard](/build/agents-window/account/teams/dashboard#integrations) for more on MCP admin controls.

#### Access and permissions

Cloud Agent conversations can include prompts, code, tool output, and secrets. All tools enforce access checks on every request.

| Role | What you can access |
| :-- | :-- |
| Team admin | List and fetch details (including transcripts) for Cloud Agent runs across the team, for repositories and environments they already have access to |
| Non-admin | Only your own runs and transcripts. You cannot view other team members' chats through this MCP |

Even when listing runs in a shared environment, non-admins only see agents they started or own. Service accounts follow the same rules as the user or team context they run under.

#### What you can inspect

| Category | Examples |
| :-- | :-- |
| Current run | Run ID, URL, repo, branch, model, owner, lifecycle status, and where the run was started (Grok Build, Slack, GitHub, API, and others) |
| Events | Setup, pull request, artifact, and MCP authentication outcomes shown on the run dashboard. Use `get-events` for the current run, or `batch-fetch-details` with `include_events` for other runs. See the event kinds under Tools. |
| Related runs | Other Cloud Agents in the same environment, or on the same repository when no saved environment is attached |
| Environment | Environment version, full environment config, dashboard URL, and effective egress network policy |
| Transcript | Full user-agent conversation, including tool calls when available |
| Diff metadata | Whether the agent changed code, how much changed, and whether it opened a PR |
| Setup logs | Raw logs from environment setup and image-build steps |

#### Tools

Depending on your MCP client, tool names may include a server prefix (for example, `cursor-cloud-run-info`). The underlying tools are:

| Tool | Purpose |
| :-- | :-- |
| `run-info` | Get the current run's identity, metadata, and URL. Start here. |
| `environment-info` | Get the current run's environment version, config, dashboard URL, effective egress policy, and the [Build](/build/agents-window/cloud-agent/builds) the run started from. |
| `get-events` | List the current run's dashboard events, oldest first. |
| `rename-chat` | Rename the current run's chat. The new title, up to 200 characters, shows in the agents list and the conversation header. |
| `list-cloud-agents` | Browse Cloud Agent runs visible to you in this environment. Filter by source, status, date, code changes, PR creation, and archived state. |
| `batch-fetch-details` | Fetch details for specific run IDs (`bcId`s). Optionally include transcripts, diff metadata, setup logs, environment info, and run events via `include_events` (writes `events.json` per run; up to 50 runs per batch). |
| `get-automation` | Get an automation's details like name and owner from its ID. |
| `list-environment-builds` | List recent [Builds](/build/agents-window/cloud-agent/builds) for the current environment and inspect their status. |
| `environment-build-logs` | Download the install and setup logs for a Build. |
| `trigger-environment-build` | Run a test Build with the current configuration or proposed install and start commands. |
| `propose-environment-json` | Present install and start commands for you to review before saving the environment. |
| `take-environment-snapshot` | Snapshot a machine after the agent verifies its environment setup. |
| `check-environment-snapshot` | Check whether an environment snapshot is ready. |
| `request-environment-setup-actions` | Request user actions that block environment setup, such as adding a secret. |

Dashboard event `kind` values from `get-events` and from `batch-fetch-details` with `include_events` are:

| `kind` | Meaning |
| :-- | :-- |
| `setup_started` | Environment setup began. |
| `setup_completed` | Environment setup finished. |
| `setup_failed` | Environment setup failed. |
| `pr_created` | Pull request opened. |
| `pr_creation_failed` | Pull request creation failed. |
| `artifact_created` | Walkthrough artifact uploaded. |
| `mcp_auth_error` | MCP server authentication failed; its tools were skipped, and the run continued. |

A typical diagnostics flow is `run-info` → `get-events` → `environment-info` → `list-cloud-agents` → `batch-fetch-details` (set `include_events` when you need other runs' dashboard events).

## Subscriptions

Agent tasks rarely end with the last commit. CI has to pass. Reviewers leave comments. A teammate needs to answer a question in Slack. Subscriptions let a cloud agent wait for those events and keep working when they happen, without you re-prompting it.

The agent subscribes to an event source, ends its turn, and wakes when a matching event arrives. Events land as follow-ups in the same conversation, so the agent continues with full context:

* Open a PR, then respond to review comments and CI failures
* Ask a question in Slack and continue once someone replies
* Check back on a long-running job with a timer

To subscribe, describe the wait in your prompt. For example, "open a PR and keep CI green" or "ask in #releases and wait for approval". You can also invoke the built-in `/subscribe` skill, which works the same way: tell it what to watch and the agent picks the right subscription.

Agents can subscribe to events from these integrations:

| Integration | Events |
| :-- | :-- |
| GitHub | Pull request activity (comments, reviews, and lifecycle changes) for one PR, and CI results on a branch. Uses the [GitHub integration](/build/agents-window/integrations/github). |
| Slack | Replies in a thread and messages in a channel. Uses the [Slack integration](/build/agents-window/integrations/slack). |
| Linear | Issues created or changing state, and new comments on issues. Uses the [Linear integration](/build/agents-window/integrations/linear). |
| Timers | A point in time: a one-off reminder after a delay, or a recurring cron schedule. Recurring loops are also available as the built-in [`/loop`](/build/agents-window/skills#built-in-grok-build-skills) skill. |

### How subscriptions work

* Subscriptions belong to a single agent conversation. Events wake that agent as follow-up messages.
* Bursts coalesce. Several events arriving close together can wake the agent once, and the agent re-reads the source (the PR, thread, or issue) before acting.
* A subscription lasts at most 180 days. Agents also unsubscribe on their own when the wait is over.
* Subscriptions need an agent that a person owns. Agents owned by a [service account](/build/agents-window/account/enterprise/service-accounts), including automations set to [Run as: Service account](/build/agents-window/cloud-agent/automations#run-as), don't get the `/subscribe` skill or the subscription tools.

### GitHub CI subscriptions

A CI subscription waits until every check on the commit has completed, then delivers one commit-wide result: success, or failure with the names of the failed checks.

Some checks stay pending for a long time, for example while a person approves them. A single pending check holds back the whole result, and the agent keeps waiting.

Finish those checks with GitHub's [`action_required`](https://docs.github.com/en/rest/checks/runs#create-a-check-run) conclusion instead of leaving them pending. The check completes, still requires action, and still blocks merge when it's a required check, so the CI subscription delivers while merge stays protected.

## Fixing CI failures

Cloud Agents automatically try to fix CI failures in PRs they create. This currently supports GitHub Actions only.

Cloud Agents skip automatic CI follow-ups if:

* You've pushed a new commit to the branch; cloud agents do not auto-fix CI failures on human commits.
* You've sent a follow-up message to the agent.
* The same check is already failing on the base commit of the PR.
* The PR has already had 10 CI-failure follow-ups.

To disable this feature on all your personal Cloud Agents, go to [Grok Dashboard → Cloud Agents → My Settings](https://grok.com/dashboard/cloud-agents) and disable the "Automatically fix CI Failures" option.

To disable this feature on a specific Cloud Agent PR, you can comment `@cursor autofix off` on the PR. To re-enable it, comment `@cursor autofix on`.

If you want cloud agents to fix CI failures in your own PRs, you can simply ask them by tagging Grok Build in a comment as normal. For example, `@cursor please fix the CI failures`, or `@cursor fix the CI lint check failure`.

> [!NOTE]
>
> Automatically fixing CI failures is available on Teams and Enterprise plans. On other plans, ask the cloud agent to monitor and fix CI failures on the PR.

## OIDC identity tokens

Managed Cloud Agent VMs can mint short-lived OIDC JWTs from a local socket. Agents use them to assume cloud roles or call internal APIs without storing long-lived keys. See [OIDC tokens](/build/agents-window/cloud-agent/identity).

## Agent metadata

The same socket also serves [agent metadata](/build/agents-window/cloud-agent/metadata). Agents, hooks, and scripts can read the agent id, owner, current turn, and workspace as plain text.
