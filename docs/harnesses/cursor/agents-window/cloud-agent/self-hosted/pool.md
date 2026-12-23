#### Cloud Agents

# Pools

A pool is a named routing target that connects requests with [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted) workers. Requests wait in the pool until an available worker claims them. Create separate pools for different execution environments, such as one for work that needs GPUs and another for work that needs a Mac.

Pools are for Enterprise teams that want Cloud Agents to run inside company-managed infrastructure. Instead of each developer starting a worker on a personal machine, admins operate a pool of workers that can be assigned to agents across the organization.

Pools are an infrastructure-ownership choice. They do not move the agent loop out of Grok Build's cloud. The worker executes terminal commands, file edits, browser actions, and other tool calls in your infrastructure while Grok Build handles orchestration, model access, and the Cloud Agent experience.

> [!NOTE]
>
> Managed Cloud Agents are the recommended path for most teams, including
> teams that need private network access. Use managed environments with network
> controls, Tailscale or a similar client, or private connectivity for supported
> source control paths before taking on a worker fleet. See [Choose where Cloud
> Agents run](/build/agents-window/cloud-agent/self-hosted/choose-runtime).

Use a pool when you need:

* Centrally managed workers for a team or organization
* Service account authentication instead of individual browser logins
* Kubernetes, autoscaling, or centrally managed capacity
* Labels that route work to the right environment, team, repo, or hardware profile
* Company-owned hosts for tool execution, build outputs, worker logs, and monitoring

For a fast personal setup, see [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines). See [Requirements](/build/agents-window/cloud-agent/self-hosted#requirements) on the Self-Hosted Machines overview for the plan, credential, dashboard settings, and machine dependencies pools need.

## How it works

A worker opens a long-lived outbound HTTPS connection to Grok Build's cloud. The agent loop, including inference and planning, runs in Grok Build's cloud and sends tool calls over this connection. The worker executes those tool calls in your infrastructure: terminal commands, file edits, browser actions, and access to internal services.

Your repos, build caches, secrets, and tool execution stay in your environment while Grok Build handles orchestration, model access, and the Cloud Agent experience. Cloud Agent [artifacts](#artifacts), like screenshots and videos, are uploaded to Grok Build so you can view them in PRs and the dashboard.

Workers only need outbound access. No inbound ports, public IPs, or VPN tunnels are required. See [Networking](#networking) for the full list of required hosts.

> [!NOTE]
>
> Self-Hosted Machines support up to 200 workers per user and 1000 per team. For larger company-wide deployments, [contact us](https://cursor.com/contact-sales?source=self-hosted-agents) to discuss scaling.

## Prerequisites

* A **Grok Build Enterprise plan**
* Self-hosted settings configured by a team admin in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/machines):
  * **Enable self-hosted machines** lets users opt in to self-hosted runs.
  * **Require self-hosted and personal machines** keeps every Cloud Agent run on self-hosted or personal machines.
* A [service account API key](/build/agents-window/account/enterprise/service-accounts) for pool worker authentication
* A worker machine or image with:
  * `cursor-agent` installed from `https://cursor.com/install`
  * `git` installed and available on `PATH` (required when the worker serves git remotes or uses [`--clone-git-repos`](#any-repo-pools); optional for [any-repo pools](#any-repo-pools) if your own scripts handle SCM)
  * A workspace directory (a cloned repository with a configured remote, or an [any-repo](#any-repo-pools) directory)
  * Access to the build tools, package registries, secrets, and internal services your agents need

## Install the CLI

```bash
# macOS, Linux, and WSL
curl https://cursor.com/install -fsS | bash

# Windows PowerShell
irm 'https://cursor.com/install?win32=true' | iex
```

Windows workers need [Git for Windows](https://git-scm.com/download/win), including Git Bash. Without it, the worker doesn't start.

Confirm the CLI is available:

```bash
cursor-agent --version
```

## Authenticate workers

Pool workers authenticate with a [service account API key](/build/agents-window/account/enterprise/service-accounts), or with a [session token](#session-tokens) minted from that key for a single claim.

User, personal, team, and organization API keys can't start pool workers. Use personal or user API keys with personal workers on [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines).

```bash
export CURSOR_API_KEY="your-service-account-api-key"
```

You can also pass the key directly:

```bash
cursor-agent worker --api-key "your-service-account-api-key" start
```

## Start a pool worker

Run the worker from the workspace it should serve (a git repo root, or an [any-repo](#any-repo-pools) directory):

```bash
cd /path/to/repo
cursor-agent worker --pool start
```

`--pool` registers the worker for pool assignment. Pass an optional name to join a named pool (for example, `--pool my-pool`). When the name is omitted, the worker joins `default`. Each Cloud Agent session claims one worker at a time.

For orchestrated environments, combine it with `--idle-release-timeout` so the process exits cleanly after work completes:

```bash
cursor-agent worker --pool my-pool --idle-release-timeout 600 start
```

`--idle-release-timeout` keeps the worker alive for a window (in seconds) after a session ends to handle follow-up messages. The default is `3600` seconds. See [Session lifecycle](#session-lifecycle) for how release and reconnection work.

### Enable computer use

Pass `--computer-use` so claimed agents can click, type, take screenshots, and drive apps on the worker:

```bash
cursor-agent worker --pool my-pool --computer-use start
```

On macOS, the first start installs the **Cursor Computer Use** helper app. Grant it **Accessibility** and **Screen Recording**, verify with a task that takes a screenshot, then snapshot the machine so every worker restored from the image is ready. On Linux, bake the desktop packages into the worker image.

On an x64 Windows machine, start the worker from PowerShell in a signed-in desktop session, on a physical machine or VM, not in a container:

```powershell
cursor-agent.cmd worker --pool my-pool --computer-use start
```

A Windows pool worker waits for the helper app before it connects. If it can't download the helper from `downloads.cursor.com`, it gives up after about 10 minutes at most and connects without computer use.

See [Computer use and desktop sharing](/build/agents-window/cloud-agent/self-hosted/computer-use) for the macOS permission steps, MDM profile guidance, the Linux display options, and the [Windows setup and requirements](/build/agents-window/cloud-agent/self-hosted/computer-use#windows).

### Open the live workspace

Pass `--connect-workspace` on Linux workers so people who open their agents in the Grok Build desktop app get the agent's files, changes, terminal, and forwarded ports. It needs Grok Build 3.25 or later and gives those people a terminal as the worker's OS user. Read [Live workspace](/build/agents-window/cloud-agent/self-hosted#live-workspace) for who can open it before you turn it on.

```bash
cursor-agent worker --pool my-pool --connect-workspace start
```

## Register multiple repo roots

Register several roots when a worker should serve checkouts you clone before it starts. Pass `--worker-dir` once for each local repo root. The first root is the primary repository for assignment identity and dashboard display. All roots are exposed to the agent runtime, and roots with valid git origins register repository routing metadata.

Extra roots don't add repositories to a request. [Create an agent](/build/agents-window/cloud-agent/api/endpoints#create-an-agent) takes one repo for the `default` pool or a repo-backed pool. The agent can work in the other roots, but git there uses the credentials already on the worker. A minted GitHub token covers only the repos in the request. To start one agent with several repos, send them to an [any-repo pool](#any-repo-pools) whose workers run with `--clone-git-repos`.

`--worker-dir` is repeatable up to 20 paths. Each path must already exist and be a directory. If you don't pass `--worker-dir`, the CLI uses the current working directory.

Before you start, enable self-hosted workers in **Dashboard** > **Cloud Agents** > **Self-Hosted**. Use writable paths under `$HOME` unless your own machine image guarantees another writable location.

Example setup:

```bash
export WORKER_ROOT="$HOME/cursor-repos/my-org"
mkdir -p "$WORKER_ROOT"

git clone git@github.com:my-org/app.git "$WORKER_ROOT/app"
git clone git@github.com:my-org/infra.git "$WORKER_ROOT/infra"

export CURSOR_API_KEY="<key>"
```

Run a preflight check before starting the worker:

```bash
cursor-agent worker \
  --pool my-pool \
  --name app-infra-worker \
  --worker-dir "$WORKER_ROOT/app" \
  --worker-dir "$WORKER_ROOT/infra" \
  debug --json
```

Start the worker with the same roots:

```bash
cursor-agent worker \
  --pool my-pool \
  --name app-infra-worker \
  --worker-dir "$WORKER_ROOT/app" \
  --worker-dir "$WORKER_ROOT/infra" \
  start --verbose
```

Place worker options before `start` or `debug`. Leave the process running under a supervisor like `systemd`, `tmux`, `launchd`, Kubernetes, or your own process manager.

Verbose startup logs are the source of truth for registered roots. A successful multi-repo worker shows each derived repo label, the workspace paths, and the repository URLs:

```text
repo=my-org/app
repo=my-org/infra
workspacePaths: [app, infra]
x-repository-urls: ["git@github.com:my-org/app.git","git@github.com:my-org/infra.git"]
```

> [!NOTE]
>
> The dashboard currently displays a self-hosted worker under its primary repo.
> There is no named self-hosted multi-repo environment object in the portal yet.
> This can look like only the first repo is registered. Check `workspacePaths`
> and `x-repository-urls` in verbose logs to confirm all roots. To make another
> repo primary, put its `--worker-dir` first.

Use `--name` and `--pool <name>` to make multi-repo workers recognizable in the dashboard and triggers.

In pool mode, one Cloud Agent claims the worker at a time. Without `--pool`, shared assignment is allowed. Add `--management-addr 0.0.0.0:8080` before `start` when you need `/healthz`, `/readyz`, and `/metrics` for an orchestrator.

Non-git directories can be execution roots, but they don't contribute repo routing metadata. For a multi-repo worker, clone each repository before the worker starts. To start from an empty workspace and let the worker bootstrap source control after assignment, use an [any-repo pool](#any-repo-pools).

## Any-repo pools

Pools come in two repo configurations. A repo-backed pool ties the pool to one or more repositories: requests carry a `repo=<owner/repo>` label, match workers serving that repo, and appear under the repository in the dashboard. An any-repo pool leaves source control to you: requests match on the pool name alone, and the pool appears under **Any repo** in the dashboard.

If you prefer to manage source control yourself, create a pool without a repo attached. A pool worker does not require a git remote. Point `--worker-dir` at any existing directory when you want the agent (or your own image, hooks, and scripts) to manage cloning and git state:

```bash
mkdir -p "$HOME/cursor-sandboxes/default"
cursor-agent worker --pool my-pool --worker-dir "$HOME/cursor-sandboxes/default" start
```

To give every any-repo request repository instructions, create an `.mdc` file under `.cursor/rules` inside the directory passed to `--worker-dir`. The filename is arbitrary. This example uses `repo-info.mdc`:

```text title=".cursor/rules/repo-info.mdc"
---
alwaysApply: true
---

This any-repo worker can clone from `github.acme.internal` with the
pre-authenticated `gh` CLI.

- For requests about payments, billing, or checkout, use
  `platform/payments-service`. If it is missing, run:
  `GH_HOST=github.acme.internal gh repo clone platform/payments-service`
- For requests about the member portal or account settings, use
  `web/member-portal`. If it is missing, run:
  `GH_HOST=github.acme.internal gh repo clone web/member-portal`
- Clone only the repositories needed for the request. Run subsequent commands
  from the cloned repository.
- If no mapping matches the request, report that the repository is not
  configured. Do not guess a repository name, clone URL, or credentials.
```

[`alwaysApply: true`](/build/agents-window/rules#rule-anatomy) includes the rule in every request. Keep the file in the worker directory so it is available before cloning, and replace the example mappings with your repositories and SCM commands.

To have the worker check out the claimed agent's repos on claim, pass `--clone-git-repos`. This is opt-in. Default any-repo behavior does not clone.

```bash
cursor-agent worker --pool my-pool --clone-git-repos start
```

`--clone-git-repos` implies `--mint-scm-token`. Clones and fetches use the minted short-lived SCM token, which covers every repository in the request. A team admin must turn on **SCM token minting** in [Cloud Agents → Self-hosted Machines](https://grok.com/dashboard/cloud-agents/machines). The worker flag and the team setting are both required, and `git` must be on `PATH`.

Use this flag only on any-repo pool workers: a named `--pool` other than `default`, with no bound repository (`repo=`) and no bound machine (`name=`). The CLI exits with a clear error on a bound-repo worker, a named machine, the `default` pool, or a personal [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines) worker.

Branch names clone with `--branch`. A full 40-character commit SHA uses a detached checkout after clone. Use HTTPS GitHub remotes so the minted token can authenticate.

If the worker directory, or a folder directly inside it, already has a clean checkout of a claimed repo, the worker reuses it instead of cloning again. The checkout's `origin` remote must point to the same host and `owner/repo`. The worker fetches the requested branch, tag, or commit and checks it out, and only fast-forwards a local branch. It clones into a new folder beside the checkout instead when it can't update the checkout safely, for example when the checkout has:

* Uncommitted changes to tracked files
* Local commits on the requested branch that the remote doesn't have
* A merge, rebase, cherry-pick, revert, or bisect in progress
* Submodules set up
* Git config or hooks that a fresh clone wouldn't have

Reuse needs git 2.26 or later; with older git, the worker clones. The worker log says why it did or didn't reuse each checkout.

When a claim ends, the worker deletes the repos it cloned for that claim and keeps reused checkouts. To avoid cloning a large repo on every claim, clone it into the worker directory before you start the worker.

If clone fails, the request stays in the queue. Operators see a generic clone failure.

`--clone-git-repos`, `--mint-scm-token`, and `--sync-dashboard-secrets` assume one worker per container or OS user. Co-locating multiple credential-enabled workers under the same user is unsupported.

Any-repo pools omit `repo=` routing labels. Start agents against them with `env.type: "pool"` and `env.name` set to the pool name (see [Create an agent](/build/agents-window/cloud-agent/api/endpoints#create-an-agent)). Omit `repos`, or pass one or more repositories for the agent to work in. They don't narrow which worker claims the run. A worker started with `--clone-git-repos` checks out each of them. The agent can open and update pull requests on those repositories if you have write access to them. This doesn't apply to agents created by a service account. Pick the pool under **Any repo** in [the Grok Build web app](https://cursor.com/agents). In Slack, an any-repo pool set as the [team default pool](/build/agents-window/integrations/slack#team-default-pool) or a [channel default pool](/build/agents-window/integrations/slack#channel-default-pool) lets `@Build` start an agent even when no repository resolves from the message or defaults.

## Manage pools

Pools are durable. A pool stays registered and selectable after the last worker disconnects, so you can scale to zero and bring capacity back when requests arrive. Starting a worker with a new pool name creates the pool implicitly. Manage pools ahead of time with the [Cloud Agents API](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools):

* [`POST /v0/private-workers/pools`](/build/agents-window/cloud-agent/api/endpoints#register-a-pool) registers a pool up front, before any worker connects. Include `repoOwner`, `repoName`, and `repoUrl` for a repo-backed pool, or omit them for an any-repo pool.
* [`GET /v0/private-workers/pools`](/build/agents-window/cloud-agent/api/endpoints#list-pools) lists pools with connected and in-use worker counts.
* [`DELETE /v0/private-workers/pools`](/build/agents-window/cloud-agent/api/endpoints#deregister-a-pool) soft-deletes a pool. It does **not** disconnect machines currently connected to the pool, and it keeps a team pool's access setting and list, so [close the pool first](#retire-a-pool).

Use [List Pools](/build/agents-window/cloud-agent/api/endpoints#list-pools) and [pending requests](/build/agents-window/cloud-agent/api/endpoints#list-pending-pool-requests) to decide when to scale workers back up.

## Pool names

Group pool workers under a name when you want sessions to route to a specific subset, like GPU machines, a staging fleet, or a team's dedicated build boxes.

Pass the name to `--pool`:

```bash
cursor-agent worker --pool my-pool start
```

When the name is omitted, the worker joins the `default` pool. Older CLI versions that only supported a boolean `--pool` plus separate `--pool-name` continue to work; `--pool-name` is a deprecated alias for `--pool <name>`.

Set the pool name from the environment when an orchestrator injects config:

```bash
export CURSOR_WORKER_POOL_NAME=my-pool
cursor-agent worker --pool start
```

Multi-use workers (started without `--pool`) don't belong to a pool.

From the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents), pick a pool in the worker selector when starting a session or editing an automation. The selector lists only the pools you can use. See [Pool access](#pool-access). In the automation editor, the pool selector appears after you choose a specific environment or repository. You can also include `pool=<name>` in a Slack, GitHub, or Linear trigger. Sessions route only to workers registered with that pool name.

## Triggering pool agents

Use pool triggers when you want a Cloud Agent to run on your team's shared worker fleet. Pool workers are the right target for centrally managed capacity, autoscaling, CI-like runners, and repo-scoped infrastructure.

Team admins control self-hosted routing from the Self-hosted machines section of the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents). **Enable self-hosted machines** lets users opt in per request. Without opt-in, runs use Grok Build's managed infrastructure. **Require self-hosted and personal machines** keeps the team's runs off managed infrastructure. An agent keeps the placement it started with. Once the setting is on, Grok Build refuses follow-ups to the team's agents that ran on Grok Build's managed infrastructure and asks you to start a new agent to continue.

When Grok Build starts a pool agent, it matches workers with labels. Pool requests for a repository include a `repo=<owner/repo>` label; requests to an [any-repo pool](#any-repo-pools) without a repository omit it. Requests for a named pool also include `pool=<name>`.

Pool workers handle:

* Runs covered by **Require self-hosted and personal machines**, unless the request targets a specific My Machines worker with `worker=` or `machine=`
* Requests with `self_hosted=true` or its short form, `sh=1`
* Requests with `pool=<name>`, which also selects that named pool
* Self-hosted requests with repository selection from the trigger surface, such as `repo=<owner/repo>` where supported

When a run covered by **Require self-hosted and personal machines** names no pool or machine and no pool worker can take it, Grok Build runs it on one of your own connected [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines) workers instead. A teammate's machine is never used.

`repo=` selects the repository for the run. For pool runs, that repository becomes the `repo=<owner/repo>` worker label. It does not target a personal machine.

Use these options from integrations to start pool agents:

* **Slack**: Mention `@Build` with `self_hosted=true`, `sh=1`, or `pool=<name>`. Team admins can set a [team default pool](/build/agents-window/integrations/slack#team-default-pool) with `@Build pool set <name>` so members run on it without an option in each mention. Any team member can set a [channel default pool](/build/agents-window/integrations/slack#channel-default-pool) with `@Build pool set <name> channel`, which replaces the team default in that channel. Explicit `pool=`, `worker=`, `machine=`, or `self_hosted=false` override both defaults, and an any-repo default pool lets Slack launch without a resolved repository.
* **GitHub**: Comment `@cursor self_hosted=true ...`, `@cursor sh=1 ...`, or `@cursor pool=<name> ...` on an issue, pull request, or review comment.
* **Linear**: Mention `@Build` in a comment with `self_hosted=true`, `sh=1`, `pool=<name>`, or `[pool=<name>]`. Grok Build reads these options from that comment, not from the issue description. You can also use issue or project labels where the parent label is `pool` and the child label is the pool name. Labels are the only way to pick a pool when you [delegate an issue](/build/agents-window/integrations/linear#delegating-issues) to Grok Build, because there's no comment to read. A `pool=` in the comment wins over a pool label, and `self_hosted=false` skips pool labels.

Write each option as `key=value`. `self_hosted` and its short form `sh` accept `true`, `t`, or `1` to opt in and `false`, `f`, or `0` to opt out. Anything else stays in your prompt as text. That includes `self_hosted`, `selfhosted`, or `sh` with no value, and other values like `sh=/bin/bash`. Slack, GitHub, and Linear all ignore these options inside a code block, so pasted code doesn't change where the agent runs.

Policy handling depends on where the request starts:

* **Slack** rejects self-hosted opt-in when Enable self-hosted machines is off and replies in Slack. If Require self-hosted and personal machines is on, every Slack mention runs self-hosted.
* **GitHub** lets repo `OWNER` and `COLLABORATOR` users route runs to self-hosted workers. Other commenters run on managed infrastructure when they opt in, or are skipped if Require self-hosted and personal machines is on. This protects public repos where outside contributors can leave comments.
* **Linear** rejects explicit self-hosted requests when Enable self-hosted machines is off. The issue gets an agent activity error that asks an admin to turn on self-hosted workers or remove the hint to run on Grok Build's managed infrastructure.

To target one of your own machines by name, use [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines#trigger-this-machine-from-a-chat-surface) with `worker=` or `machine=`.

The Cloud Agent API uses the same resolver with `usePrivateWorker` and `labels` fields. See the [Cloud Agent API docs](/build/agents-window/cloud-agent/api/endpoints) for endpoint details.

### Default pool

Team admins can send self-hosted runs that don't name a pool to a default pool. Set **Default pool** in the Self-hosted machines section of the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/machines). It appears once **Enable self-hosted machines** is on. The picker lists your team's pools, minus pools with no worker connected in the last 30 days and repo-bound pools whose repository you can't access. A saved default stays listed. Choose **None** to turn it off. Without a default, routing works as before.

The default applies to self-hosted runs that name no pool or machine, whether they opted in or **Require self-hosted and personal machines** sent them there. Grok Build routes each run in this order:

1. **A pool or machine named in the request.** `pool=<name>`, `worker=`, and `machine=` always win.
2. **The default pool, when it serves the run's repository,** even if another pool serves it too.
3. **Another pool that serves the repository,** if one of its workers connected in the last 30 days.
4. **The default pool, when it's an [any-repo](#any-repo-pools) pool.** It takes runs for any other repository and runs with no repository.
5. **No match.** The run routes as if no default were set.

```text
flowchart TD
    named("Names a pool or machine?")
    defRepo("Default pool serves the repo?")
    otherRepo("Another pool with a worker in the last 30 days serves the repo?")
    defAny("Default pool is any-repo?")
    toNamed["Named pool or machine"]
    toDefault1["Default pool"]
    toOther["That pool"]
    toDefault2["Default pool"]
    asBefore["Routes as if no default"]
    named -->|yes| toNamed
    named -->|no| defRepo
    defRepo -->|yes| toDefault1
    defRepo -->|no| otherRepo
    otherRepo -->|yes| toOther
    otherRepo -->|no| defAny
    defAny -->|yes| toDefault2
    defAny -->|no| asBefore
```

A run the default takes waits a limited time for that pool's workers, then fails if none connects. It never falls back to your own My Machines workers. A pool named `default` qualifies only when it serves a repository, because workers started with `--pool` and no name join it too.

The default changes where a run goes, not who can start it: repository access checks, such as an API key's repository scope, still apply to the repository the request names. [Pool access](#pool-access) applies too. A restricted default pool refuses runs from people who aren't on its list instead of routing them elsewhere.

Slack's [team](/build/agents-window/integrations/slack#team-default-pool) and [channel](/build/agents-window/integrations/slack#channel-default-pool) default pools are separate settings and win for `@Build` mentions. When a Slack default doesn't serve the mention's repository, Slack refuses the mention instead of falling back to this setting.

## Pool access

Every team member and service account can use a pool until you restrict it. Restrict a pool when its workers reach production networks or sensitive data, when its hardware is scarce, or when one group pays for and operates it.

Each pool has one access setting. Every pool starts on **Follow team default**.

| Setting | Who can use the pool |
|---|---|
| **Follow team default** | Whoever the team default allows |
| **Everyone on the team** | All team members and the team's service accounts |
| **Restricted** | The people, groups, and service accounts on the pool's list |

The team default is **Everyone on the team** until a team admin changes it to **Restricted** on the pools page. A change applies at once to every pool set to **Follow team default**, new or existing. With a **Restricted** default, each of those pools admits only the entries on its own list.

Grok Build enforces access on its servers. It checks when a run starts, when a worker takes the run, when someone sends a follow-up, and when someone opens the agent's terminal, desktop, or files.

### Access list

A restricted pool's list holds three kinds of entries:

* **People.** Members of your team.
* **Groups.** Groups your team owns, whether or not they sync from your identity provider. A group admits its direct members. The list doesn't take [organization groups](/build/agents-window/enterprise/organization-groups).
* **Service accounts.** A service account needs its own entry. A group entry doesn't cover it.

Each entry has one role:

| Role | What it allows |
|---|---|
| **Can run** | Start runs on the pool |
| **Pool Admin** | Start runs on the pool, change its access setting, and add or remove **Can run** entries |

Team admins can change every pool's setting and list. Only team admins and API keys with **Manage pool access** can add or remove Pool Admins. Only team admins can set the team default. They can also add service accounts and groups other members can't see. A team admin still runs on a restricted pool only when they're on its list. An Unpaid Admin can manage access but can't run agents on any pool.

Members on a restricted pool's list see its setting and how many entries the list has, without the names.

Change access in the dashboard, or from a script with an API key that holds **Manage pool access**. See [Manage pool access with the API](#manage-pool-access-with-the-api). A Pool Admin's role works in the dashboard only; it gives no API access.

### Restrict a pool

Add everyone who uses the pool before you restrict it, so no one loses access between the two changes. Include the people who start or message agents on it, the service accounts behind API keys, and the person or service account each [automation runs as](/build/agents-window/cloud-agent/automations#run-as).

1. **Open the pool**

   Go to the [pools page](https://grok.com/dashboard/cloud-agents/machines/pools) in the Cloud Agents dashboard. The **Access** column shows each pool's setting. Open the pool you want to restrict.

2. **Build the list**

   Select **Add access**. Choose people, groups, and service accounts, then pick **Can run** or **Pool Admin** for them. While the pool is open to everyone, the list isn't in use, so building it affects no one.

3. **Restrict the pool**

   Under **Who can use this pool**, choose **Restricted** and confirm. The confirmation counts how many entries keep access.

To open the pool again, choose **Everyone on the team** or **Follow team default**. Grok Build keeps the list and applies it again if you switch back.

### When someone isn't on the list

For a person or service account who isn't on a restricted pool's list:

* **The pool is hidden.** It's missing from the pools page and from pool pickers. Team admins still see every pool so they can manage it. A pool controller's service account API key still lists every pool, so it can scale them.
* **Runs don't start.** Grok Build refuses the run before it creates an agent. Through the API, [Create an agent](/build/agents-window/cloud-agent/api/endpoints#create-an-agent) returns `400` with the code `validation_error` and a message that starts with "Pool access denied: ". The rest of the message names the pool, why the run went there, and who can fix it: "You're not on the gpu pool's list, so you can't use it. It was picked because it's your team's default pool. A Pool Admin or a team admin can add you."
* **Follow-ups don't run.** Grok Build refuses their messages to agents on the pool. Through the API, [Send a follow-up or steer](/build/agents-window/cloud-agent/api/endpoints#send-a-follow-up-or-steer) answers the same `400` for their own agent, and `404` for someone else's.
* **No terminal, desktop, or files.** Grok Build refuses requests to open them for an agent on the pool.
* **Their own agents stop there.** Grok Build refuses each later turn of an agent they own on the pool's workers, whoever starts the turn.
* **Agents stay readable.** The list doesn't hide an agent or its conversation from teammates who can otherwise read it.

A run that names no pool only gets workers from pools its owner can use. When no such pool can take it, the run ends with "You're not on the list of any pool whose workers could run this agent."

When Grok Build can't complete the check, it refuses the request and asks you to try again in a few minutes. This applies to people on the list too.

### After you remove someone

When you remove an entry, or restrict a pool someone isn't listed on:

* **The running turn finishes.** Grok Build doesn't stop work in progress.
* **Follow-ups don't run.** Grok Build refuses their next message to an agent on the pool, and the next turn of each agent they own there.
* **Open sessions close.** Grok Build refuses new requests for a terminal, desktop, or files. It closes a terminal or desktop they already have open within about a minute.

Add them back and their next request works.

### Service accounts, automations, and integrations

* **Service accounts.** Grok Build checks a request made with a service account's API key as that service account, and one made with a personal API key as that person. An archived service account can't use a restricted pool.
* **Automations.** Grok Build checks runs as the identity the automation [runs as](/build/agents-window/cloud-agent/automations#run-as): its owner or its service account. Team admins on Enterprise teams can add an automation's service account in **Add access**.
* **Slack and other integrations.** Grok Build checks a run as the person who asked for it. When it can't tell who asked, a restricted pool refuses the run. Jira is the exception: Grok Build checks a Jira run that names no one as the Jira integration's account.
* **Agents that start other agents.** Grok Build checks the people behind the work against the pool it would reach. When it can't tell who they are, for example after someone other than the agent's owner has messaged it, a restricted pool refuses the hand-off.

### Limits

* **An empty list admits no one.** That includes team admins and service accounts. A restricted pool never opens on its own.
* **List size.** A list holds at most 147 entries when every entry is **Can run**, or 105 when every entry is **Pool Admin**. A mixed list falls between the two. A group counts as one entry, so to admit more people, add a group.
* **Repository access is separate.** People on the list still need access to the repositories the pool serves.
* **Former members stay listed.** People who leave the team, deleted groups, and removed service accounts stay on the list, marked as such, until you remove them.
* **Default pools.** A restricted [default pool](#default-pool) or Slack default pool refuses runs from people who aren't on its list instead of routing them elsewhere.

Pool access limits who can run agents on a pool. It doesn't limit the [service account API key](#authenticate-workers) that starts workers. That key works for every pool on your team, so anyone who holds it can connect a worker to a restricted pool. Share it only with the people who operate your workers. See [Creating a service account](/build/agents-window/account/enterprise/service-accounts#creating-a-service-account) for how the key is created.

## Manage pool access with the API

Create a pool, set who can use it, change the list, and retire the pool from a script. Two [Admin API](/build/agents-window/account/teams/admin-api#self-hosted-pool-access) routes read and replace a pool's access: `GET` and `PUT /teams/private-workers/pools/access`. The [Cloud Agents API](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools) creates and deletes the pool itself.

Access belongs to the pool's name. A name registered for several repositories has one setting and one list.

### Choose the keys

Creating pools and setting who can use them take separate permissions, and they can sit on separate keys:

| Job | Key | Permission |
|---|---|---|
| Create and delete pools, start workers | A service account API key | **Run Cloud Agents** |
| Read who can use a pool | A team API key or a service account API key | **View pool access** |
| Change who can use a pool | A team API key or a service account API key | **Manage pool access**, and **View members** to name people by `email` |
| Read or change a pool that uses hidden groups | The key that reads or changes the pool | **Manage directory groups**, on top of the pool access permission |

Start with a team key that holds **View pool access**, **Manage pool access**, and **View members**. On the [API Keys](https://grok.com/dashboard/api-keys) page, create a key on the **Team** tab and select those three permissions; the first two are under **Self-hosted pools**. **Manage pool access** doesn't include **View pool access**, so a script that reads a list before it changes it needs both. Without **View members**, a save that names a person by `email` alone returns `403`, so name people by `userId` instead. To look up group IDs, add **View directory groups**.

A [directory group](/build/agents-window/account/teams/admin-api#team-directory-groups) starts out hidden: only team admins can see it. A pool that uses a hidden group needs **Manage directory groups** on the key that reads or changes it. That permission also lets the key create, change, and delete the team's groups. The [pool access reference](/build/agents-window/account/teams/admin-api#self-hosted-pool-access) has the full rule.

A key with **Manage pool access** can put any person or service account on any pool's list, so keep it off the machines that run agents. One service account key can hold **Run Cloud Agents** and the pool access permissions together. That key can then add its own service account to a restricted pool and run agents there.

The pool access routes refuse some keys whatever permissions they hold: a service account key limited to specific repositories, for example, and every API key on a team that has [**Require trusted identities**](/build/agents-window/security/workload-identity#require-trusted-identities) turned on. The [pool access reference](/build/agents-window/account/teams/admin-api#self-hosted-pool-access) lists them all.

The examples use `CURSOR_API_KEY` for the service account key and `POOL_ACCESS_KEY` for the key with the pool access permissions.

### Create a pool and set who can use it

A new pool follows the team default. With the default on **Everyone on the team**, the pool is open to the whole team until your first save. The register call can't close it: it ignores `mode` and `entries` in its body and still answers `200`. With the default on **Restricted**, a new pool admits no one until you give it a list, so set that default if you create pools from a script. A team admin sets it on the [pools page](https://grok.com/dashboard/cloud-agents/machines/pools); no API changes it.

Register the pool, set its access, then start workers. A run queued before your save is checked again when a worker takes it, and it ends with an error if its owner isn't on the list by then. A name you've used before isn't new: it comes back with the setting and list it had when it was deleted, so read its access before you start workers.

```bash
curl -X POST https://api.cursor.com/v0/private-workers/pools \
  -u "$CURSOR_API_KEY:" \
  -H "Content-Type: application/json" \
  -d '{
    "scope": "team",
    "poolName": "payments-gpu",
    "repoOwner": "acme",
    "repoName": "payments-service"
  }'
```

Then send the setting and the full list in one call:

```bash
curl -X PUT https://api.cursor.com/teams/private-workers/pools/access \
  -u "$POOL_ACCESS_KEY:" \
  -H "Content-Type: application/json" \
  -d '{
    "poolName": "payments-gpu",
    "mode": "restricted",
    "entries": [
      { "email": "platform-lead@example.com", "role": "pool_admin" },
      { "groupId": "team_group_01k2ja2000e0080000000000n2", "role": "can_run" },
      { "serviceAccountId": "sa_abc123", "role": "can_run" }
    ]
  }'
```

The response is the stored setting and list. The API's values match the dashboard's labels:

| Dashboard | API |
|---|---|
| **Follow team default** | `"mode": "team_default"` |
| **Everyone on the team** | `"mode": "everyone"` |
| **Restricted** | `"mode": "restricted"` |
| **Can run** | `"role": "can_run"` |
| **Pool Admin** | `"role": "pool_admin"` |

Each entry names one person, group, or service account:

| Entry | Field | Where the value comes from |
|---|---|---|
| Person | `email` or `userId` | The member's email, or their `id` from [Get team members](/build/agents-window/account/teams/admin-api#get-team-members). `email` needs **View members** on the key |
| Group | `groupId` | The group's `id`, with the `team_group_` prefix, from [List team directory groups](/build/agents-window/account/teams/admin-api#list-team-directory-groups). A hidden group needs **Manage directory groups**: see [Choose the keys](#choose-the-keys) |
| Service account | `serviceAccountId` | The **Service account ID** in the service account's edit dialog on the [API Keys](https://grok.com/dashboard/api-keys) page |

For a pool many people share, list a group and change the group's members instead of the pool's list. A group is one entry however many members it has, and a membership change needs no call to the pool access routes.

### Change who can use a pool

`PUT` replaces the pool's setting and its whole list, so a change is a read, an edit, and a write. Read the pool, edit `entries`, and send the full list back with the `stateToken` from the read as `expectedStateToken`:

```bash
current=$(curl -sS -G https://api.cursor.com/teams/private-workers/pools/access \
  -u "$POOL_ACCESS_KEY:" \
  --data-urlencode "poolName=payments-gpu")

echo "$current" | jq '{
    poolName,
    mode,
    entries: (.entries + [{ email: "release-engineer@example.com", role: "can_run" }]),
    expectedStateToken: .stateToken
  }' | curl -X PUT https://api.cursor.com/teams/private-workers/pools/access \
  -u "$POOL_ACCESS_KEY:" \
  -H "Content-Type: application/json" \
  -d @-
```

Every entry a read returns is valid to send back as it is. Leave `effectiveMode` and `stateToken` out of the body: they're read-only, and sending either returns `400`. With `expectedStateToken`, the save happens only if nothing changed since your read. When someone else saved first, the API answers `409` with the code `state_token_mismatch`: read again, apply your change, and send it again. Without `expectedStateToken` the call can still answer `409` if another change is saved while yours is in progress; read the pool again before you send yours again.

To remove someone, send the list without their entry. [After you remove someone](#after-you-remove-someone) describes when their access ends. To open the pool and keep its list for later, send `"mode": "everyone"` with the entries. `"mode": "everyone"` with an empty `entries` array deletes the stored list. `"mode": "restricted"` with an empty array closes the pool to everyone.

### Retire a pool

1. **Stop the pool's workers**

   Deleting a pool doesn't disconnect workers or stop running agents. A worker that stays connected keeps running agents for whoever is on the pool's list, even though the deleted pool is in no pool list. A worker that reconnects registers the pool again. If you reuse the name, workers that never stopped run the new users' agents on the old machines.

2. **Close the pool**

   With the pool access key, send `"mode": "restricted"` and an empty list:

   ```bash
   curl -X PUT https://api.cursor.com/teams/private-workers/pools/access \
     -u "$POOL_ACCESS_KEY:" \
     -H "Content-Type: application/json" \
     -d '{ "poolName": "payments-gpu", "mode": "restricted", "entries": [] }'
   ```

   A delete keeps the pool's access setting and list, and a pool registered again under the name has both back. A pool closed first comes back admitting no one.

3. **Delete the pool**

   Use the service account key. It needs no pool access permission for this call. Each call deletes the pool's entry for one repository, so send one for each:

   ```bash
   curl -X DELETE "https://api.cursor.com/v0/private-workers/pools?scope=team&pool_name=payments-gpu&repo_owner=acme&repo_name=payments-service" \
     -u "$CURSOR_API_KEY:"
   ```

After the delete, the name's access still reads `200` if it was ever saved. A save to it is stored, and applies when the pool is registered again.

### The whole job in one script

This script creates a pool, restricts it, adds one person, and retires the pool. It needs `curl` 7.76 or later and `jq`. Set `CURSOR_API_KEY` and `POOL_ACCESS_KEY` in your shell, and replace the repository owner and name, the two emails, the group ID, and the service account ID with your team's before you run it. With the example emails and IDs left in, step 2 stops with a `400` that names the entries to fix.

```bash
#!/usr/bin/env bash
set -euo pipefail

# CURSOR_API_KEY: service account API key with Run Cloud Agents.
# POOL_ACCESS_KEY: API key with View pool access, Manage pool access, and View members.
# It also needs Manage directory groups if the group in step 2 is hidden.
API="https://api.cursor.com"
POOL="payments-gpu"
REPO_OWNER="acme"
REPO_NAME="payments-service"

# 1. Create the pool.
jq -n --arg pool "$POOL" --arg owner "$REPO_OWNER" --arg repo "$REPO_NAME" \
  '{ scope: "team", poolName: $pool, repoOwner: $owner, repoName: $repo }' |
  curl -sS --fail-with-body -X POST "$API/v0/private-workers/pools" \
    -u "$CURSOR_API_KEY:" \
    -H "Content-Type: application/json" \
    -d @-

# 2. Set who can use it, before any worker starts.
jq -n --arg pool "$POOL" '{
    poolName: $pool,
    mode: "restricted",
    entries: [
      { email: "platform-lead@example.com", role: "pool_admin" },
      { groupId: "team_group_01k2ja2000e0080000000000n2", role: "can_run" },
      { serviceAccountId: "sa_abc123", role: "can_run" }
    ]
  }' |
  curl -sS --fail-with-body -X PUT "$API/teams/private-workers/pools/access" \
    -u "$POOL_ACCESS_KEY:" \
    -H "Content-Type: application/json" \
    -d @-

# Start workers here: cursor-agent worker --pool "$POOL" start

# 3. Change it: read the list, add one person, send the whole list back.
current=$(curl -sS --fail-with-body -G "$API/teams/private-workers/pools/access" \
  -u "$POOL_ACCESS_KEY:" \
  --data-urlencode "poolName=$POOL")

echo "$current" | jq '{
    poolName,
    mode,
    entries: (.entries + [{ email: "release-engineer@example.com", role: "can_run" }]),
    expectedStateToken: .stateToken
  }' |
  curl -sS --fail-with-body -X PUT "$API/teams/private-workers/pools/access" \
    -u "$POOL_ACCESS_KEY:" \
    -H "Content-Type: application/json" \
    -d @-

# 4. Retire it, after its workers have stopped: close the pool, then delete it.
jq -n --arg pool "$POOL" '{ poolName: $pool, mode: "restricted", entries: [] }' |
  curl -sS --fail-with-body -X PUT "$API/teams/private-workers/pools/access" \
    -u "$POOL_ACCESS_KEY:" \
    -H "Content-Type: application/json" \
    -d @-

curl -sS --fail-with-body -X DELETE \
  "$API/v0/private-workers/pools?scope=team&pool_name=$POOL&repo_owner=$REPO_OWNER&repo_name=$REPO_NAME" \
  -u "$CURSOR_API_KEY:"
```

`--fail-with-body` prints the error and stops the script on any refusal. The [pool access reference](/build/agents-window/account/teams/admin-api#self-hosted-pool-access) lists every field, every error with what to do about it, and the limits.

## Hooks

Self-Hosted Machines workers run command-based [hooks](/build/agents-window/hooks) during Cloud Agent sessions. They load configuration from the workspace the worker serves and from the worker machine itself.

* **Project hooks.** Commit `.cursor/hooks.json` and the scripts it references in the repository or workspace directory the worker uses. That is the git checkout, a `--worker-dir` root, or the directory you pass for an [any-repo pool](#any-repo-pools).
* **User hooks on the worker machine.** `~/.cursor/hooks.json` in the home folder of the account the worker runs as.
* **Machine-wide hooks.** `/etc/cursor/hooks.json` on Linux, `/Library/Application Support/Cursor/hooks.json` on macOS, or `C:\ProgramData\Cursor\hooks.json` on Windows.
* **Team and enterprise-managed hooks.** On Enterprise, workers also run hooks configured in the [web dashboard](https://grok.com/dashboard/rules/hooks).
* **Worker flags.** Pool workers also take `--on-session-start <command>` and `--on-session-end <command>`. Each adds one `sessionStart` or `sessionEnd` command without editing `.cursor/hooks.json`.

The [Hooks](/build/agents-window/hooks) reference covers the schema, events, and examples. [Cloud agent support](/build/agents-window/hooks#cloud-agent-support) lists which events the Cloud Agent loop runs.

The Cloud Agent limits that also apply on these tool-execution workers:

* **Command-based hooks only.** Prompt-based hooks do not run.
* **No IDE-only hooks.** Tab hooks (`beforeTabFileRead`, `afterTabFileEdit`) and `workspaceOpen` do not run on workers.

`sessionStart` and `sessionEnd` run on Self-Hosted Machines workers. They fire when a Cloud Agent session claims the worker and when that claim is released. Managed Cloud Agents skip those hooks.

On a claim, the `sessionStart` input also lists the run's repositories. `repo_urls` is an array of URLs. `repos` has one entry per repository with `repo_url`, `primary` (`true` for the repository the run routed on), and `ref` when the request pinned a branch or commit. Use them to check out a ref or a repository the worker doesn't clone itself. See [Environments on Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines) for the other environment settings hooks replace.

With agent CLI `2026.11.19` or later, tool, shell, and MCP hooks on workers receive `conversation_id`, `session_id`, `generation_id`, `model`, and `user_email`, and `stop` receives the turn's token counts. For which hooks fire on an MCP call, see [MCP servers](#mcp-servers).

Workers on [Kubernetes](#deploy-on-kubernetes) and other orchestrated platforms use this same hooks model.

## Labels

Labels are key-value pairs that describe a worker. They control how Cloud Agent sessions route to the right pool.

**CLI flags**

Good for quick testing or small pools:

```bash
cursor-agent worker \
  --pool \
  --label team=backend \
  --label env=production \
  start
```

**JSON file**

Better for production where labels are managed as config:

```json
{
  "team": "backend",
  "env": "production",
  "capabilities": ["docker", "gpu"]
}
```

```bash
cursor-agent worker --pool --labels-file labels.json start
```

**TOML file**

Same as JSON, different format:

```toml
team = "backend"
env = "production"
capabilities = ["docker", "gpu"]
```

```bash
cursor-agent worker --pool --labels-file labels.toml start
```

**Environment variable**

Useful when the path is injected by your orchestrator:

```bash
export CURSOR_WORKER_LABELS_FILE=/path/to/labels.json
cursor-agent worker --pool start
```

The `repo` and `pool` labels are reserved. `repo` comes from the worker directory's git remote when present. `pool` is set by [`--pool`](#pool-names). Don't set either manually.

## MCP servers

MCP servers on self-hosted workers are routed by transport type:

| Transport | Runs on | Use case |
|---|---|---|
| Command (stdio) | Worker | The MCP process starts on the worker and can reach private networks, internal APIs, and services behind your firewall. |
| HTTP / SSE (url) | Grok Build backend | Grok Build handles OAuth, session caching, and auth for HTTP-based MCP servers. |

If your MCP server needs to access private-network endpoints, use the command (stdio) transport. The process runs directly on the worker and shares its network. For HTTP-based MCP servers, Grok Build manages the connection from its backend, handling OAuth and session caching.

Configure MCP servers for workers in [the web app](https://cursor.com/agents), the same as for hosted Cloud Agents. Command (stdio) servers bundled in [local plugins](#home-folder-config) on the worker also run on the worker. URL servers in local plugins don't load.

A worker also starts the servers in its own `~/.cursor/mcp.json`: command servers, and URL servers on `localhost`, a `127.x.x.x` address, or `[::1]`. It reads the file when the worker starts, so restart the worker after you edit it. The worker doesn't start other URL servers in that file. Configure those in [the web app](https://cursor.com/agents) instead.

Which [hooks](#hooks) fire for an MCP call depends on where the server runs. For servers the worker runs, `preToolUse`, `beforeMCPExecution`, `afterMCPExecution`, and `postToolUse` fire. For URL servers that run on Grok Build's backend, only `preToolUse` and `postToolUse` fire, and `postToolUse` gets a redacted result, the same as on hosted Cloud Agents. See [Cloud Agent support](/build/agents-window/hooks#cloud-agent-support).

Grok Build doesn't connect to an HTTP server whose URL still contains an unfilled variable, so agents don't get its tools. Fill in the variable, or configure the server as a command server if it should run on the worker. Adding a server to the [MCP Allowlist](/build/agents-window/mcp#mcp-allowlist) approves it but doesn't distribute it to agents.

## Home folder config

A worker reads Grok Build config from the home folder of the account it runs as on the worker machine:

* **Skills** in `~/.cursor/skills/` reach the agent and appear in the `/` menu. Skills in `~/.agents/skills/` reach the agent but aren't listed in the menu.
* **Commands** in `~/.cursor/commands/` appear in the `/` menu.
* **Subagents** in `~/.cursor/agents/`. When two subagents share a name, the repository's wins, then the home folder's, then a plugin's.
* **Rules** in `~/.cursor/rules/` (`.mdc` files), with the same `alwaysApply`, `globs`, and `description` behavior as project rules. A glob rule attaches when the agent reads a matching file. Relative globs match paths from the home folder, so `**/*.ts` reaches a worker directory under home. For a worker directory outside home, use an absolute glob such as `/srv/repos/**/*.ts`.
* **Hooks** in `~/.cursor/hooks.json`. See [Hooks](#hooks).
* **Local plugins** in `~/.cursor/plugins/local/`, with their skills, rules, subagents, and command (stdio) MCP servers. URL MCP servers and hooks in local plugins don't load. Workers load local plugins only if your team allows [local plugin imports](/build/agents-window/plugins#test-plugins-locally), which are off by default on Enterprise. When a local plugin has the same name as a plugin installed for your account or team, the local plugin wins.

Home rules, subagents, local plugins, and the `/` menu entries for home skills and commands need agent CLI `2026.11.19` or later on the worker. A running worker doesn't update itself, so run `agent update` and restart the worker.

For MCP servers, see [MCP servers](#mcp-servers). See also [What each surface reads from your home folder](/build/agents-window/customize-cursor#what-each-surface-reads-from-your-home-folder).

The worker decides whether to load home rules, subagents, and local plugins once, when a claim starts, and it reads local plugins then. A change to a local plugin, or to the local plugin imports setting, applies from the next claim. The worker loads none of the three when it can't write its config folder (`CURSOR_CONFIG_DIR`, else `$XDG_CONFIG_HOME/cursor`, else `~/.cursor`), or when it hasn't saved fresh settings from Grok Build in the last few minutes.

A worker's home folder persists across claims, and its contents are trusted the same way as the rest of your team's worker setup. Anything an agent in one claim writes to `~/.cursor` on that machine, such as skills, commands, subagents, rules, hooks, or local plugins, applies to later claims the same machine serves. Local plugins can bundle command (stdio) MCP servers, so a plugin written in one claim can run commands in later claims. To keep claims apart, start a fresh worker for each claim with the [worker controller](#worker-controller).

## Artifacts

Artifact behavior is identical on self-hosted workers and managed agents. The agent produces the artifact inside the worker and the worker uploads it to managed storage over HTTPS. Everything downstream (PR embeds, dashboard previews, notification attachments) is handled by Grok Build's backend and doesn't depend on where the worker runs.

Artifacts are on by default. See [Capabilities](/build/agents-window/cloud-agent/capabilities#demos-and-artifacts) for what they look like in the UI.

To disable artifact uploads, block outbound traffic to `agent-stores.s3.us-east-1.amazonaws.com` and `cloud-agent-artifacts.s3.us-east-1.amazonaws.com`. Workers upload artifacts to the first host and use the second only when the agent's store isn't available, so blocking `cloud-agent-artifacts` alone doesn't stop uploads. The agent session keeps working; artifacts produced during the session fail to upload.

## Networking

Workers need outbound HTTPS access to:

* `api2.cursor.sh` and `api2direct.cursor.sh` for the agent session
* `api3.cursor.sh` for worker metrics
* `downloads.cursor.com` for the CLI installer, CLI updates, and the first-time [Cursor Computer Use](/build/agents-window/cloud-agent/self-hosted/computer-use) install on macOS and Windows
* `agent-stores.s3.us-east-1.amazonaws.com` for agent store sync and [artifact](#artifacts) uploads, including screenshots
* `cloud-agent-artifacts.s3.us-east-1.amazonaws.com` for artifact uploads when the agent's store isn't available
* `cursor.blob.core.windows.net` for the [live workspace](#open-the-live-workspace) server download, only on workers started with `--connect-workspace`

If your firewall can only match wildcards, `*.s3.us-east-1.amazonaws.com` covers both artifact hosts, but also opens every other bucket in the region. Prefer an exact-host rule when the firewall supports it.

No inbound ports, public IPs, or VPN tunnels are required. If you use a proxy, set `HTTPS_PROXY` or `https_proxy` in the worker environment.

To check connectivity, run this on the worker:

```bash
for h in api2.cursor.sh api2direct.cursor.sh api3.cursor.sh downloads.cursor.com cloud-agent-artifacts.s3.us-east-1.amazonaws.com agent-stores.s3.us-east-1.amazonaws.com; do printf '%-50s ' "$h"; curl -s -o /dev/null -m 10 -w '%{http_code}\n' "https://$h/" || echo BLOCKED; done
```

Any HTTP status means the host is reachable. The S3 buckets return `403`. `000` or `BLOCKED` means the host is blocked.

### Failure modes

| If you block... | Effect |
|---|---|
| `api2.cursor.sh` or `api2direct.cursor.sh` | The worker can't start or continue an agent session. |
| `downloads.cursor.com` | CLI updates and the first-time Cursor Computer Use install on macOS and Windows fail. A worker that already has both installed keeps running. A Windows worker retries the install while it runs. |
| `agent-stores.s3.us-east-1.amazonaws.com` and `cloud-agent-artifacts.s3.us-east-1.amazonaws.com` | Artifact and screenshot uploads fail without an error, even though the worker's API calls succeed. PR embeds, dashboard previews, and notification attachments that depend on artifacts are missing. The agent session and other tool calls keep working. |
| `cursor.blob.core.windows.net` | On workers started with `--connect-workspace`, the live workspace can't start. The agent keeps running. |
| An outbound host a specific tool or integration needs | Only that tool or integration fails. The agent continues. |

The [Prerequisites](#prerequisites) section covers the broader set of hosts a worker needs during agent runs (git hosts, package registries, internal APIs).

## Deploy on Kubernetes

Run pool workers on Kubernetes when you want the platform to handle scheduling, health checks, and Pod lifecycle. Start from [anysphere/k8s-workers](https://github.com/anysphere/k8s-workers): a Helm sample that runs the [worker controller](#worker-controller) in your cluster with `--spawn`. The spawn hook creates one worker Pod per claimed request, or the controller keeps warm idle Pods with `--warm-idle`. No CRD is required.

To give the spawn hook an [identity token](#identity-tokens), set the chart value `identity.audience` (chart 0.2.4 or later). The chart then runs the controller with `--identity-audience`, and it fails to render with `controller.warmIdle` above `0`, with `hibernation.enabled`, or with `controller.enabled=false`. The chart's hook spawns nothing without a token: it exits `3` on a wake and `1` on a claim without one. It unsets the three identity variables before it runs `kubectl`, so worker Pods never see the token. It doesn't verify the token. Add your checks to the hook as the [k8s-workers README](https://github.com/anysphere/k8s-workers#identity-tokens-opt-in) describes. Set the value instead of passing the flag in `controller.extraArgs`, which skips these checks; the chart warns when you do.

> [!NOTE]
>
> The Grok Build Kubernetes operator and `WorkerDeployment` Helm chart are
> deprecated. If your cluster already runs the operator, it keeps working, and
> the [operator reference](/build/agents-window/cloud-agent/self-hosted/kubernetes) stays
> available. New Kubernetes deployments should use the k8s-workers template.

Other hosts work the same way: any VM, container, or bare-metal machine that can install `cursor-agent` and reach Grok Build over outbound HTTPS can run a pool worker under `systemd`, Docker, or your own process manager. For partner guides and reference templates covering AWS Lambda, Cloudflare, Namespace, Modal, Daytona, E2B, Vercel, Tensorlake, Coder, Superserve, and Render, see [Integrations](/build/agents-window/cloud-agent/self-hosted/integrations).

## Worker controller

`cursor-agent worker controller` starts workers from a `--spawn` hook. The hook can fork a process, start a container, or create a Kubernetes Pod, as the [k8s-workers template](https://github.com/anysphere/k8s-workers) does. `--warm-idle` is the warm-capacity path: the controller runs the hook once per missing idle worker instead of patching a Deployment or HPA. `WorkerDeployment.spec.readyReplicas` belongs to the deprecated [Kubernetes operator](/build/agents-window/cloud-agent/self-hosted/kubernetes#scaling); only clusters that already run it need that control.

`--spawn <path>` is required. The hook runs once after a successful claim, or once per missing warm worker. Hook environment includes `CURSOR_API_KEY` (`CURSOR_AUTH_TOKEN` instead with [`--session-token`](#session-tokens)), `CURSOR_API_URL`, `CURSOR_API_ENDPOINT`, `CURSOR_AGENT_WORKER_ID`, and request fields. Authenticate with a [service account](/build/agents-window/account/enterprise/service-accounts) key via `--api-key` or `CURSOR_API_KEY`. The key binds the team. Session login is not used.

| Flag | Description |
|---|---|
| `--spawn <path>` | Script to run once after a successful claim, or once per missing warm worker. Required. |
| `--api-key <key>` | Service account API key. Also readable from `CURSOR_API_KEY`. Session login is not used. |
| `--pool <name>` | Pool to watch (repeatable). Mutually exclusive with `--all-pools`. Warm mode requires `--pool`. |
| `--all-pools` | Team-wide pending-requests list and stream. Does not register pools. Not allowed in warm mode. |
| `--warm-idle <count>` | Keep `count` idle workers per `--pool` and skip claiming. |
| `--session-token` | Claim mode only. Give the spawn hook a [session token](#session-tokens) for its claim instead of the API key. Can't be combined with `--warm-idle`. |
| `--identity-audience <aud>` | Claim mode only. Request a signed [identity token](#identity-tokens) with this audience on every claim and give it to the spawn hook. Can't be combined with `--warm-idle`. |
| `--repository <url>` | Filter pending requests by repository. Required for repo-scoped keys. In warm mode, also pins the pool idle-count to that repo's row. |
| `--endpoint <url>` | Public API base (default `https://api.cursor.com`). Also readable from `CURSOR_API_ENDPOINT`. |

The spawn hook receives everything it needs as environment variables:

| Variable | Set in | Description |
|---|---|---|
| `CURSOR_REQUEST_ID` | Claim mode | Agent id of the claimed request. |
| `CURSOR_USER_ID` | Claim mode | Grok Build user id that created the request. |
| `CURSOR_REPO_URL`, `CURSOR_REPO_OWNER`, `CURSOR_REPO_NAME` | Claim mode | Repository metadata when the request targets a repo. Unset for any-repo requests. |
| `CURSOR_REPO_URLS` | Claim mode | JSON array of repository URLs for multi-repo requests. |
| `CURSOR_POOL` | Both | Pool the worker should join. |
| `CURSOR_AGENT_WORKER_ID` | Both | Worker id the machine must start with. The worker CLI reads this automatically. |
| `CURSOR_WORKER_NAME` | Both | Display name for the worker. |
| `CURSOR_API_KEY` | Both | The controller's API key, for the worker process. Unset with `--session-token`. |
| `CURSOR_AUTH_TOKEN`, `CURSOR_AUTH_TOKEN_EXPIRES_AT` | Claim mode with `--session-token` | [Session token](#session-tokens) for this claim, and its expiry as an ISO 8601 timestamp. |
| `CURSOR_IDENTITY_TOKEN`, `CURSOR_IDENTITY_TOKEN_EXPIRES_AT` | Claim mode with `--identity-audience` | [Identity token](#identity-tokens) for this claim, and its expiry. |
| `CURSOR_IDENTITY_NONCE` | Claim mode with `--identity-audience` | Nonce the controller sent with this claim. Compare it with the token's `nonce`. |
| `CURSOR_API_URL`, `CURSOR_API_ENDPOINT` | Both | API base the controller is using. |

The spawn hook should start a worker with the same worker id:

```bash
#!/usr/bin/env bash
set -euo pipefail
cursor-agent worker --pool "$CURSOR_POOL" --worker-id "$CURSOR_AGENT_WORKER_ID" start
```

The worker CLI also reads `CURSOR_AGENT_WORKER_ID` from the environment, so a spawn hook that boots a container can pass the variables through instead:

```bash
#!/usr/bin/env bash
set -euo pipefail

docker run -d \
  -e CURSOR_API_KEY \
  -e CURSOR_AGENT_WORKER_ID \
  -e CURSOR_WORKER_POOL_NAME="$CURSOR_POOL" \
  your-worker-image \
  cursor-agent worker --pool start
```

### Claim-then-spawn

Default mode. The controller lists pending requests, watches `GET /v0/private-workers/pending-requests/stream`, claims each request, and execs `--spawn` once per claim.

```bash
cursor-agent worker controller --spawn ./spawn.sh --api-key "$CURSOR_API_KEY" --pool my-pool --pool default
```

### Warm pool

`--warm-idle <count>` keeps `<count>` idle workers connected in each `--pool` by pre-spawning unclaimed workers. It never calls claim. Grok Build assigns queued agents to those warm workers.

The controller reconciles against `GET /v0/private-workers/pools` every 60 seconds. The pending-requests SSE stream only accelerates backfill.

Warm mode requires `--pool`. You cannot combine it with `--all-pools`. Run one warm controller per pool: there is no server-side spawn lease, so concurrent controllers can transiently over-spawn.

```bash
cursor-agent worker controller --spawn ./spawn.sh --api-key "$CURSOR_API_KEY" --pool my-pool --warm-idle 5
```

### Session tokens

By default, every machine the spawn hook starts holds the service account API key. With `--session-token`, the controller asks each claim for a session token and hands the hook that token instead, so the key stays on the controller.

```bash
cursor-agent worker controller --spawn ./spawn.sh --api-key "$CURSOR_API_KEY" --pool my-pool --session-token
```

The hook gets `CURSOR_AUTH_TOKEN` and `CURSOR_AUTH_TOKEN_EXPIRES_AT` in place of `CURSOR_API_KEY`. Write the token to a file and start the worker with `--auth-token-file`:

```bash
#!/usr/bin/env bash
set -euo pipefail
printf '%s' "$CURSOR_AUTH_TOKEN" > /run/cursor/token
cursor-agent worker --pool "$CURSOR_POOL" --auth-token-file /run/cursor/token start
```

A session token:

* **Serves one claim.** It can connect only the claimed worker id, and Grok Build refuses it on every endpoint a worker doesn't call.
* **Ends with its claim.** It stops working when the claim is released, or when the service account key that minted it is deleted or expires. The 7-day expiry in `CURSOR_AUTH_TOKEN_EXPIRES_AT` is a backstop.
* **Can be replaced.** A worker that needs a token for a claim you already hold, such as a revived [hibernated](#hibernation) machine or a run that outlasts its token, gets one from [Create A Session Token](/build/agents-window/cloud-agent/api/endpoints#create-a-session-token). The controller does this for you when it wakes a hibernated machine. Write a replacement to the same file; the worker re-reads the file when it reconnects.

Warm workers start before any claim exists, so `--warm-idle` controllers still hand the hook the API key. When Grok Build refuses a session token, the worker exits and prints the reason, such as the token's expiry time or that its claim has ended.

### Identity tokens

With `--identity-audience`, the controller sends that audience and a fresh random nonce with every claim. The spawn hook then gets a [claim token](/build/agents-window/cloud-agent/identity#claim-tokens) naming the agent and its owner, so it can confirm who the run is for before it creates anything. Requires agent CLI `2026.10.14-941492e` or later.

```bash
cursor-agent worker controller --spawn ./spawn.sh --api-key "$CURSOR_API_KEY" --pool my-pool --identity-audience https://provisioner.example.com
```

The hook gets `CURSOR_IDENTITY_TOKEN`, `CURSOR_IDENTITY_TOKEN_EXPIRES_AT`, and `CURSOR_IDENTITY_NONCE`. Verify the token as described in [Verify a claim token](/build/agents-window/cloud-agent/identity#verify-a-claim-token): `nonce` must equal `CURSOR_IDENTITY_NONCE`, `cloud_agent_id` must equal `CURSOR_REQUEST_ID`, and `worker_id` must equal `CURSOR_AGENT_WORKER_ID`. Keep the token out of argv and logs.

* **Refusing.** When the hook exits non-zero, the controller keeps holding the claim and doesn't hand it to another worker. The run fails when the wait for its worker times out. A hook that has the API key can [fail the claim](#report-a-worker-that-cant-start) first, so the run ends right away with your reason.
* **Wakes.** A wake (`CURSOR_WAKE=1`) revives a claimed worker without a claim call, so it carries no token. A wake can arrive whenever the pool has a reconnect window (`workerReadyTimeoutSeconds` above `0`). To require a token, exit without starting a worker. The window then lapses, and the request comes back as a fresh claim with a token.
* **Warm workers** start before any claim, so `--identity-audience` can't be combined with `--warm-idle`.
* **Missing tokens.** If a claim succeeds without a token, the controller releases it and exits. The controller also exits if Grok Build rejects the field with `400`. If a claim response is lost, nothing is spawned, and the run fails when the wait for its worker times out.

To build a custom controller instead, use the [Cloud Agents API](#build-your-own-controller).

## Session lifecycle

Once a worker is matched to a request, Grok Build forwards all agent tool calls directly to the machine. The connection has an idle timeout that defaults to 1 hour. Configure it as needed:

```bash
cursor-agent worker --pool my-pool --idle-release-timeout 600 start
```

`--idle-release-timeout` (env var `CURSOR_WORKER_IDLE_RELEASE_TIMEOUT`) is the number of seconds the worker stays connected after a session ends, waiting for follow-up messages. If a follow-up arrives, the timer resets. When the timeout fires, the CLI exits with code 0 so a supervisor can recycle the machine. Pass `0` to disable idle-based release. [Releasing a claim](/build/agents-window/cloud-agent/api/endpoints#release-a-claim) is a separate API: it frees the worker for another agent right away and tells the worker CLI to exit. Grok Build refuses it while a turn is using the worker.

A pool worker process serves one agent. While it waits for follow-ups it refuses claims from other agents, and it exits instead of taking a new agent when its claim is released or reset, for example after it reconnects holding a claim Grok Build already ended.

Once a worker times out, Grok Build marks it as freed. The machine can reset and re-enter the pool. If a user restarts a chat that has disconnected from its machine, the chat reconnects to a fresh machine from the pool. Workspace state from the original machine does not carry over unless the pool uses [hibernation](#hibernation).

## Hibernation

A pool machine does not have to stay online while its agent is idle. After a session ends, the worker waits for follow-ups until its [idle timeout](#session-lifecycle) fires, and keeping every machine up between turns gets expensive.

The tradeoff is workspace locality. Without hibernation, a follow-up that arrives after the machine released reacquires from the pool: the agent lands on a fresh machine and may spend its first minutes reconstructing the workspace it already had. With hibernation, the machine comes back with its workspace intact and the follow-up resumes where the agent left off.

1. **Give the pool a reconnect window**

   `workerReadyTimeoutSeconds` controls how long Grok Build waits for a claimed machine to reconnect before assigning the request to another worker. The default is `0`: follow-ups reacquire immediately.

   ```bash
   curl --request POST \
     --url "https://api.cursor.com/v0/private-workers/pools" \
     -u "$CURSOR_API_KEY:" \
     --header 'Content-Type: application/json' \
     --data '{
       "scope": "team",
       "poolName": "my-pool",
       "workerReadyTimeoutSeconds": 900
     }'
   ```

2. **Snapshot machines when they go idle**

   Shorten the worker's [`--idle-release-timeout`](#session-lifecycle) so machines release soon after the agent goes idle. When the worker exits (code 0 on idle release), or while [Get An Agent](/build/agents-window/cloud-agent/api/endpoints#get-an-agent) reports a `status` of `IDLE`, snapshot the machine and stop it.

3. **Recognize the wake-up call**

   When a follow-up arrives for an agent whose claimed machine is offline, Grok Build waits up to the reconnect window and advertises the request as a claimed-but-offline queue entry. Your controller recognizes it two ways: [List Pending Pool Requests](/build/agents-window/cloud-agent/api/endpoints#list-pending-pool-requests) returns the entry with `claimedWorkerId` and `wakeTimeoutMs`, and the [event stream](/build/agents-window/cloud-agent/api/endpoints#watch-pending-pool-requests) emits a `claimed_offline` event with the same fields.

4. **Bring the machine back up**

   Restore the snapshot and start a worker with the same id before the window lapses:

   ```bash
   export CURSOR_AGENT_WORKER_ID="<claimedWorkerId>"
   cursor-agent worker --pool my-pool start
   ```

   The follow-up resumes on the machine with its workspace intact.

5. **Release the claim if you can't**

   If the machine is not coming back, for example the snapshot is gone, [release the claim](/build/agents-window/cloud-agent/api/endpoints#release-a-claim). The request returns to the queue immediately, and a replacement machine can [claim](/build/agents-window/cloud-agent/api/endpoints#claim-a-pending-request) it. If you do nothing, the window lapses on its own: the claim expires and the request is re-advertised as an unclaimed entry (a fresh `created` event) that any worker can serve.

## Build your own controller

The built-in controller covers most setups. If you need custom logic, for example your own scheduling, quotas, or machine placement, build a controller on the [Cloud Agents API](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools). A controller does three things: watch the request queue, claim a request, and start a worker for it. The same endpoints work for monitoring utilization and autoscaling outside Kubernetes.

Authenticate with the pool's service account API key via Basic auth or Bearer token. Other API key types can't manage pool worker capacity.

### Monitor the request queue

List the queue once to build your view of pending requests, then follow changes in real time over Server-Sent Events (SSE).

Start with [`GET /v0/private-workers/pending-requests`](/build/agents-window/cloud-agent/api/endpoints#list-pending-pool-requests). Add `?pool=<name>` to watch a single pool. Paginate to completion and keep the `streamCursor` from the response:

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers/pending-requests?pool=my-pool&limit=50" \
  -u "$CURSOR_API_KEY:"
```

Then open the event stream with [`GET /v0/private-workers/pending-requests/stream`](/build/agents-window/cloud-agent/api/endpoints#watch-pending-pool-requests), passing that `streamCursor` and the same filters. Keep your view current as events arrive: add requests from `created` and `claimed_offline` events, and drop requests when you see `claimed` or `expired`:

```bash
curl --request GET --no-buffer \
  --url "https://api.cursor.com/v0/private-workers/pending-requests/stream?pool=my-pool&cursor=$STREAM_CURSOR" \
  --header 'Accept: text/event-stream' \
  -u "$CURSOR_API_KEY:"
```

Cursors expire five minutes after the list that issued them. When the stream returns `410 Gone`, list again and reopen the stream from the fresh `streamCursor`. Better yet, list again every five minutes with some jitter instead of waiting for the `410`.

The number of requests in your view is the pool's queue depth. When it grows, add workers. Treat events as hints and the list as the source of truth: event delivery is best-effort, and each new list corrects any drift. See [Watch Pending Pool Requests](/build/agents-window/cloud-agent/api/endpoints#watch-pending-pool-requests) for the full delivery guarantees and cursor rules.

### List workers

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers?status=idle&scope=team_pool&limit=50" \
  -u "$CURSOR_API_KEY:"
```

| Parameter | Type | Default | Description |
|---|---|---|---|
| `status` | `all` | `in_use` | `idle` | `all` | Filter by worker status |
| `scope` | `all` | `team_pool` | `personal` | `all` | Filter by worker scope |
| `limit` | integer (1-100) | `50` | Results per page |
| `pageToken` | string | | Pagination cursor: the `nextPageToken` from the previous response |

Workers include `name`, `isInUse`, connection metadata, and repo fields (`repoOwner`/`repoName` are empty strings for any-repo workers). See the [API reference](/build/agents-window/cloud-agent/api/endpoints#list-workers) for the full response.

### List pools

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers/pools?scope=team_pool" \
  -u "$CURSOR_API_KEY:"
```

Returns durable pools with `connectedWorkerCount`, `inUseWorkerCount`, `isStale`, and optional repo fields. Any-repo pools omit repo fields. Use this for connected and in-use counts per pool; the team-wide worker summary below is not a substitute for pool-specific demand.

The list holds at most a team's newest 1,000 entries. To look up specific pools from a script, repeat `pool` up to 100 times, as in `?scope=team_pool&pool=gpu&pool=sandbox`; see [List pools](/build/agents-window/cloud-agent/api/endpoints#list-pools).

### Get worker summary

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers/summary" \
  -u "$CURSOR_API_KEY:"
```

Returns connected and in-use counts for your user and team. See [Get Worker Summary](/build/agents-window/cloud-agent/api/endpoints#get-worker-summary). Use this to size your response when queue depth grows, or to trigger scaling when utilization is high:

```typescript
const summary = await response.json();
const team = summary.teamSummary;
if (team && team.totalConnected > 0) {
  const utilization = team.inUse / team.totalConnected;
  if (utilization >= 0.9) {
    // Scale up: provision additional workers
  }
}
```

### Get worker by ID

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers/pw_123" \
  -u "$CURSOR_API_KEY:"
```

### Check many workers at once

To check whether your workers are still connected, read them by ID in batches of up to 100 instead of calling the endpoint above once per worker:

```bash
curl --request GET \
  --url "https://api.cursor.com/v0/private-workers?workerIds=pw_123,pw_456" \
  -u "$CURSOR_API_KEY:"
```

Each requested ID comes back once, in `workers` or in `notFoundWorkerIds`. Treat a not-found worker as gone: it's disconnected or your key can't see it. Each call counts once against a limit of 120 a minute, so one key can check a 1,000-worker pool every 30 seconds. Treat a `503` as unknown and back off; don't mark workers gone. See [List Workers By ID](/build/agents-window/cloud-agent/api/endpoints#list-workers-by-id).

### Claim a pending request

Ephemeral controllers can reserve a queued request before starting a worker:

```bash
curl --request POST \
  --url "https://api.cursor.com/v0/private-workers/claim" \
  -u "$CURSOR_API_KEY:" \
  --header 'Content-Type: application/json' \
  --data '{
    "id": "bc-00000000-0000-0000-0000-000000000002",
    "workerId": "pw_123"
  }'
```

Then start the worker with the same id (`CURSOR_AGENT_WORKER_ID=pw_123`). See [Claim A Pending Request](/build/agents-window/cloud-agent/api/endpoints#claim-a-pending-request).

To keep the service account key off the worker, add `"sessionToken": true` to the body. The response then also carries a [session token](#session-tokens) in `token`, with its expiry in `expiresAt`. Write the token to a file and start the worker with `--auth-token-file` instead of the key.

To confirm which agent and owner a claim is for before you start the machine, add `"identityToken": { "audience": "<your audience>" }`. The response then carries a 5-minute OIDC JWT in `identityToken.token` that your own services can verify. See [Claim tokens](/build/agents-window/cloud-agent/identity#claim-tokens).

### Mint a session token

Get a fresh session token for a claim your team already holds, for example to revive a hibernated machine:

```bash
curl --request POST \
  --url "https://api.cursor.com/v0/private-workers/tokens" \
  -u "$CURSOR_API_KEY:" \
  --header 'Content-Type: application/json' \
  --data '{
    "id": "bc-00000000-0000-0000-0000-000000000002",
    "workerId": "pw_123"
  }'
```

See [Create A Session Token](/build/agents-window/cloud-agent/api/endpoints#create-a-session-token).

### Release a claim

Free a worker from its agent so it can serve another one. Grok Build clears the claim, returns a waiting follow-up to the queue, and tells the worker CLI to exit:

```bash
curl --request POST \
  --url "https://api.cursor.com/v0/private-workers/claims/bc-00000000-0000-0000-0000-000000000002/release" \
  -u "$CURSOR_API_KEY:"
```

While a turn is using the worker, release returns HTTP `400` with `Worker in use` and changes nothing. Retry after the turn ends.

A second claim while a live claim exists is rejected; release first, then claim a new `workerId`. See [Release A Claim](/build/agents-window/cloud-agent/api/endpoints#release-a-claim).

### Report a worker that can't start

When your controller claims a request but can't start its worker, for example because the pool is out of quota, tell Grok Build why. Otherwise the agent waits for a worker that never connects until the wait times out.

```bash
curl --request POST \
  --url "https://api.cursor.com/v0/private-workers/claims/bc-00000000-0000-0000-0000-000000000002/fail" \
  -u "$CURSOR_API_KEY:" \
  --header 'Content-Type: application/json' \
  --data '{
    "message": "The gpu pool has reached its limit of 20 machines. Try again in a few minutes."
  }'
```

The agent's turn ends with your message as its error. When the agent runs from Slack, the thread gets the message with a **Try Again** button. Grok Build then frees the claim, so the agent's next turn returns to the queue. Write the message in plain text for the person who started the agent, in 500 characters or fewer.

Failing a claim works only while a turn is waiting on it. It returns HTTP `400` and changes nothing when the agent isn't `ACTIVE`, where you [release the claim](#release-a-claim) instead, or when the claimed worker is connected and serving the turn. See [Fail A Claim](/build/agents-window/cloud-agent/api/endpoints#fail-a-claim).

## Monitoring

The management server exposes `GET /metrics`, `GET /healthz`, and `GET /readyz` when you start a worker with `--management-addr`:

```bash
cursor-agent worker --pool --management-addr ":8080" start
```

Scrape metrics from your worker:

```bash
curl http://localhost:8080/metrics
```

### Available metrics

**Gauges**

| Metric | Type | Description |
|---|---|---|
| `cursor_self_hosted_worker_connected` | Gauge | `1` when the outbound connection to Grok Build's cloud is active, `0` otherwise. |
| `cursor_self_hosted_worker_session_active` | Gauge | `1` when a cloud agent session is running on this worker, `0` when idle. |
| `cursor_self_hosted_worker_last_activity_unix_seconds` | Gauge | Unix timestamp of the last frame or heartbeat from Grok Build's cloud. `0` if no activity yet. |

**Counters**

| Metric | Type | Description |
|---|---|---|
| `cursor_self_hosted_worker_connect_attempts_total` | Counter | Outbound connection attempts to Grok Build's cloud. |
| `cursor_self_hosted_worker_connect_retry_total` | Counter | Connection retries after a failed attempt. |
| `cursor_self_hosted_worker_session_ends_total` | Counter | Agent sessions ended on this worker, labeled by `reason`. |

### Session end reasons

The `cursor_self_hosted_worker_session_ends_total` counter includes a `reason` label with one of these values:

| Reason | Description |
|---|---|
| `stream_end` | Connection closed normally. |
| `stream_error` | Connection failed with an error. |
| `session_closed` | HTTP/2 session closed cleanly. |
| `session_error` | HTTP/2 session entered an error state. |
| `connection_timeout` | Initial connection timed out before streaming started. |
| `session_aborted` | Session was aborted, for example because the worker was stopped. |

## Security

Diagram: the Agents Window, the agent loop and inference run in Grok Build’s cloud; the worker and its terminal, filesystem and browser tools run inside your network, linked by one outbound HTTP/2 connection the worker opens.

**Data flow.** Two things leave your network: file chunks the model reads during inference, and Cloud Agent [artifacts](#artifacts) (screenshots, videos, and log references) the worker uploads to managed storage so they can appear in PRs and the dashboard. Your repos, build caches, and secrets stay on your machines.

**Outbound-only.** Workers connect outbound over HTTPS. No inbound ports or firewall changes required.

**Privacy mode.** Self-hosted Cloud Agents respect Grok Build's [Privacy Mode settings](https://cursor.com/data-use). When Privacy Mode is enabled, none of your code is used for training.

**Isolation.** Each agent session gets its own dedicated worker. Sessions are not shared across workers.

**Authentication.** Pool workers authenticate with a [service account API key](/build/agents-window/account/enterprise/service-accounts), or with a [session token](#session-tokens) that serves one claim so the key never reaches the worker. Other API key types are rejected.

**Dashboard visibility.** Team admins can see all connected workers. Team members see only workers assigned to them.

**Pool access.** Every team member can use a pool until you restrict it to a list of people, groups, and service accounts. See [Pool access](#pool-access).

## CLI reference

```bash
cursor-agent worker [options] start
```

| Flag | Description |
|---|---|
| `--worker-dir <path>` | Workspace root to expose to agents. Repeatable up to 20 paths. Each path must exist and be a directory. Git remotes are optional; see [any-repo pools](#any-repo-pools). Default: current directory. |
| `--management-addr <addr>` | Address for `/healthz`, `/readyz`, and `/metrics` endpoints, for example `:8080`. |
| `--label <key=value>` | Add a label. Repeatable. Mutually exclusive with `--labels-file`. |
| `--labels-file <path>` | Path to JSON or TOML labels file. Mutually exclusive with `--label`. Env var: `CURSOR_WORKER_LABELS_FILE`. |
| `--idle-release-timeout <sec>` | Seconds to stay connected after a session ends. Default: `3600`. Pass `0` to disable idle-based release. Env var: `CURSOR_WORKER_IDLE_RELEASE_TIMEOUT`. |
| `--computer-use` | Let claimed agents drive this machine's desktop. On macOS, installs Cursor Computer Use if needed; grant it Accessibility and Screen Recording. On x64 [Windows](/build/agents-window/cloud-agent/self-hosted/computer-use#windows), installs Cursor Computer Use if needed and drives the signed-in session's primary monitor. See [Computer use](/build/agents-window/cloud-agent/self-hosted/computer-use). |
| `--no-computer-use` | Turn computer use off on this worker. |
| `--display <display>` | Linux only. Existing X11 display to require for `--computer-use`, for example `:0`. When omitted, a reachable `DISPLAY` is reused or a managed desktop is started. In WSL, a worker without `--display` never uses a Linux desktop; see [Workers in WSL](/build/agents-window/cloud-agent/self-hosted/computer-use#workers-in-wsl). |
| `--share-desktop [mode]` | Linux and macOS. Let authorized viewers watch or control the worker's desktop: `view` (watch only) or `view_and_control`. Defaults to `view_and_control` on Linux, which shares an isolated agent desktop, and to `view` on macOS, which shares the real login session. Separate from computer use; see [Share the agent desktop](/build/agents-window/cloud-agent/self-hosted/computer-use#share-the-agent-desktop). |
| `--connect-workspace` | Linux only. Let the Grok Build desktop app open a [live workspace](/build/agents-window/cloud-agent/self-hosted#live-workspace) (files, changes, terminal, forwarded ports) for this worker's agents, as the worker's OS user. Requires Grok Build 3.25 or later. Off by default. |
| `--pool [name]` | Register for pool assignment. Optional pool name; defaults to `default`. Each session claims one worker at a time. Env var: `CURSOR_WORKER_POOL_NAME`. |
| `--single-use` | Legacy alias for `--pool`. |
| `--pool-name <name>` | Deprecated alias for `--pool <name>`. Env var: `CURSOR_WORKER_POOL_NAME`. |
| `--api-key <key>` | Service account API key for pool workers. Env var: `CURSOR_API_KEY`. |
| `--auth-token <token>` | Pre-minted access token. Used by the Kubernetes operator and other automation that exchanges an API key for a short-lived token externally. |
| `--auth-token-file <path>` | File containing an access token, such as a [session token](#session-tokens). The CLI re-reads this file when reconnecting after an auth failure or disconnect, which lets a controller rotate the mounted token without restarting the pod. |
| `--clone-git-repos` | On claim, check out the agent's GitHub repos in the workspace: reuse a clean checkout of the same repo already in the worker directory, and clone the rest. Any-repo named pools only (not `default`, and not a bound repo or named machine). Implies `--mint-scm-token`. Requires `git` on `PATH`. Default: off. |
| `--mint-scm-token` | Receive short-lived SCM tokens during claimed runs. Pool workers only. A team admin must turn on **SCM token minting** in [Cloud Agents → Self-hosted Machines](https://grok.com/dashboard/cloud-agents/machines). The flag and the setting are both required. At most one credential-enabled worker per OS user or container. |
| `--sync-dashboard-secrets` | Receive team and user Cloud Agent secrets for the run's repositories, plus API `envVars`, as environment variables during claimed runs. Any-repo pools get only secrets not limited to a repository. With `--clone-git-repos`, a user's runs also get the secrets limited to the repos the worker clones, as long as that user can read every one of them and each is a private GitHub repository. Environment-scoped secrets, Build Secrets, and [HTTP secrets](/build/agents-window/cloud-agent/http-secrets) aren't sent. Pool workers only. Requires team-admin enablement (**Secret sync**). Same one-worker-per-user rule. |
| `--on-session-start <command>` | Run a `sessionStart` command after each claim, in addition to [hooks](#hooks) from `.cursor/hooks.json`. Pool workers only. |
| `--on-session-end <command>` | Run a `sessionEnd` command before each claim is torn down. Pool workers only. |
| `--identity-socket` | Serve a per-claim [OIDC token](/build/agents-window/cloud-agent/identity#self-hosted-workers) socket to claimed agents. Sets `CURSOR_AGENT_SOCKET` to the socket's path in their shells. Off by default. |
| `--worker-id <id>` | Stable worker id used with [claim](/build/agents-window/cloud-agent/api/endpoints#claim-a-pending-request). Prefer the env var so older CLI builds ignore an unknown flag. Env var: `CURSOR_AGENT_WORKER_ID`. |
| `-e, --endpoint <url>` | API endpoint. Default: `https://api2.cursor.sh`. |

## FAQ

**How should I size workers?**

There is no fixed worker spec. Size each worker the same way you size a CI
runner or devbox for the repo it serves.

Each worker needs enough CPU, memory, disk, and network access to clone the
repo and run the builds, tests, and tools your agents need.

**How do I get skills onto self-hosted workers?**

Project-level skills in `.cursor/skills/` or `.agents/skills/` are
automatically available on self-hosted workers, and they appear in the `/`
menu. To share skills across a team, check them into the repo.

[Synced personal
skills](/build/agents-window/skills#use-personal-skills-with-cloud-agents) also load in
Cloud Agents you start on self-hosted workers. Skills in the worker
machine's own `~/.cursor/skills/` reach the agent and appear in the `/`
menu. See [Home folder config](#home-folder-config).

**Do MCP servers work on self-hosted workers?**

Yes. Configure MCP servers through the Cloud Agents dashboard. Command
(stdio) servers bundled in local plugins on the worker also run, and so do
command and loopback URL servers in the worker's `~/.cursor/mcp.json`. See the
[MCP servers](#mcp-servers) section for how routing works by transport type.

**Do hooks run on self-hosted workers?**

Yes. Self-Hosted Machines workers run project hooks from
`.cursor/hooks.json` and user hooks from the worker machine's
`~/.cursor/hooks.json`. On Enterprise, they also run team and
enterprise-managed hooks. See [Hooks](#hooks).

**Who can run agents on a pool?**

Everyone on the team, until you restrict the pool. A restricted pool admits
only the people, groups, and service accounts on its list. Team admins need
an entry too. See [Pool access](#pool-access).

**Can a script change who can use a pool?**

Yes. An API key with **Manage pool access** replaces a pool's setting and
list through the Admin API. See [Manage pool access with the
API](#manage-pool-access-with-the-api).

**Can multiple agents use one pool worker?**

A pool worker serves one agent at a time. Add workers or scale the pool when
requests wait for capacity.

**Can Mac pool workers run computer use?**

Yes. Start them with `--computer-use`. The first start installs the
**Cursor Computer Use** helper app; grant it Accessibility and Screen
Recording, verify with a task that takes a screenshot, then snapshot the
machine. Screen Recording can't be granted silently by MDM, so approve it
once on the template and image from there. See [Computer use and desktop
sharing](/build/agents-window/cloud-agent/self-hosted/computer-use#macos).

**Can Windows pool workers run computer use?**

Yes, on x64 machines. Start them from PowerShell with
`cursor-agent.cmd worker --pool <name> --computer-use start`, in a
signed-in desktop session on a physical machine or VM; a Windows container
has no desktop session. The first start installs the
**Cursor Computer Use** helper app, with no permissions to grant, and the
worker waits for it before it connects. See [Computer use and desktop
sharing](/build/agents-window/cloud-agent/self-hosted/computer-use#windows).

## Next steps

* [anysphere/k8s-workers](https://github.com/anysphere/k8s-workers): Kubernetes template built on `cursor-agent worker controller --spawn`, with claim-then-spawn and `--warm-idle` modes.
* [Integrations](/build/agents-window/cloud-agent/self-hosted/integrations): partner guides and reference templates for other platforms.
* [Kubernetes operator (deprecated)](/build/agents-window/cloud-agent/self-hosted/kubernetes): reference for clusters that already run the `WorkerDeployment` operator.
* [Computer use](/build/agents-window/cloud-agent/self-hosted/computer-use): let agents drive a desktop and browser on your workers.
* [API reference](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools): endpoints for workers, pools, the pending-request queue, and worker tokens.
