#### Cloud Agents

# My machines

My Machines is the personal [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted) configuration. It lets a specific user run Cloud Agent tool calls on a machine they already use: a laptop, devbox, or remote VM. Use it when that machine is the desired execution environment for a repo.

A worker on your machine opens an outbound connection to Grok Build. The agent loop runs in Grok Build's cloud, but terminal commands, file edits, browser actions, and other tool calls execute on your machine. No inbound ports or firewall changes are required.

> [!NOTE]
>
> Managed Cloud Agents are the recommended path for most teams, including
> teams that need access to private networks. You can use network allowlists,
> Tailscale or similar clients, and private connectivity for supported source
> control paths without operating your own worker. See [Choose where Cloud
> Agents run](/build/agents-window/cloud-agent/self-hosted/choose-runtime).

Use My Machines when you want to:

* Use a devbox or remote workstation that already has your repo and tools
* Execute tool calls on one user's machine for a specific repo
* Reuse machine-local state that you do not want to recreate in a cloud environment
* Try the worker model before building a centrally managed pool

For org-wide worker fleets, see [pools](/build/agents-window/cloud-agent/self-hosted/pool).

## Quickstart

### 1. Install the CLI

```bash
# macOS, Linux, and WSL
curl https://cursor.com/install -fsS | bash

# Windows PowerShell
irm 'https://cursor.com/install?win32=true' | iex
```

Confirm the CLI is available:

```bash
cursor-agent --version
```

### 2. Sign in

For a personal machine, browser login is the easiest path:

```bash
cursor-agent login
```

### 3. Start the worker

```bash
cursor-agent worker start
```

Keep this process running while you use the machine. By default, a My Machines worker is long-lived: it stays connected until you stop it and can be reused for future Cloud Agent sessions.

### 4. Run an agent

1. Open [the Grok Build web app](https://cursor.com/agents).
2. In the menu that sets where the agent runs, select the machine under **My Machines**.
3. Send a task.

\[Figure: A new agent's Run in menu open under the composer: This Mac, New worktree and Cloud, then the machines under My Machines, with my-devbox highlighted.]

## Common options

### Name the machine

Use a friendly name when you have multiple machines for the same repo:

```bash
cursor-agent worker start --name "my-devbox"
```

### Run from a different repo directory

```bash
cursor-agent worker start --worker-dir /path/to/repo
```

Register multiple repository roots by repeating `--worker-dir`:

```bash
cursor-agent worker \
  --worker-dir "$HOME/repos/app" \
  --worker-dir "$HOME/repos/infra" \
  start
```

Each path must exist. For each root with a Git remote, the worker registers routing metadata so Grok Build can match requests to the correct checkout.

An agent you start on a machine with [`POST /v1/agents`](/build/agents-window/cloud-agent/api/endpoints#create-an-agent) (`env.type: "machine"`) gets one repo in `repos`. To start an agent with several repos, use an [any-repo pool](/build/agents-window/cloud-agent/self-hosted/pool#any-repo-pools).

On your machine, a Cloud Agent environment sets only which repositories a run uses. The machine keeps its own tools, credentials, and network, and gets no dashboard secrets. See [Environments on Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines).

### Use an API key

For devboxes or automation where browser login isn't practical, use a personal user API key from [Grok Dashboard → API Keys](https://grok.com/dashboard/api-keys):

```bash
cursor-agent worker start --api-key "your-user-api-key"
```

> [!NOTE]
>
> My Machines workers require a personal credential: browser login, a personal
> user API key, or a user-scoped token. [Service account API
> keys](/build/agents-window/account/enterprise/service-accounts) only start pool workers
> (`--pool`), and team Admin API keys and organization API keys can't start
> workers at all. See [Self-Hosted
> Pool](/build/agents-window/cloud-agent/self-hosted/pool#authenticate-workers) for
> team-shared workers.

### Use a user-scoped token

For self-managed per-user workers, mint a short-lived user-scoped token with [`POST /v1/sub-tokens`](/build/agents-window/cloud-agent/api/endpoints#create-a-user-scoped-worker-token), then start the worker with that token:

```bash
cursor-agent worker start --auth-token "your-user-scoped-token"
```

For long-lived workers, read the token from a file:

```bash
cursor-agent worker start --auth-token-file /var/run/cursor/token
```

This is useful in Kubernetes because environment variables from Secrets are fixed when the pod starts. Secret volumes update while the pod runs, while mounted token paths can be live updated within the pod giving you the chance to refresh the token while the pod is running.

### Mint identity tokens

Let claimed agents mint short-lived OIDC tokens by passing `--identity-socket` before `start`. The worker sets `CURSOR_AGENT_SOCKET` to the socket path. The token identifies the owner of that run. See [OIDC tokens](/build/agents-window/cloud-agent/identity#self-hosted-workers) for the socket contract, the trust model, and AWS.

```bash
cursor-agent worker --identity-socket start
```

### Enable computer use

Let the agent click, type, take screenshots, and drive apps on this machine by passing `--computer-use` before `start`:

```bash
cursor-agent worker --computer-use --name "my-mac" start
```

On macOS, the first start installs the **Cursor Computer Use** helper app. Grant it **Accessibility** and **Screen Recording** in System Settings → Privacy & Security, then test with a task that takes a screenshot. On Linux, install the desktop packages first.

On an x64 Windows machine, start the worker from PowerShell on the signed-in desktop with `cursor-agent.cmd worker --computer-use start`. The first start installs the same helper app, and there are no permissions to grant.

See [Computer use and desktop sharing](/build/agents-window/cloud-agent/self-hosted/computer-use) for the macOS permission steps, MDM guidance, the Linux display options, and the [Windows setup and requirements](/build/agents-window/cloud-agent/self-hosted/computer-use#windows).

### Open the live workspace

On a Linux machine, pass `--connect-workspace` before `start` to open an agent's files, changes, terminal, and forwarded ports from the Grok Build desktop app. It needs Grok Build 3.25 or later and runs as your OS user. See [Live workspace](/build/agents-window/cloud-agent/self-hosted#live-workspace) for who can open it and how to turn it off.

```bash
cursor-agent worker --connect-workspace start
```

## Trigger this machine from a chat surface

Use `worker=` or `machine=` when you want Slack, GitHub, or Linear requests to run on one of your named machines. These are the only trigger options that target My Machines.

Start the machine with [`--name`](#name-the-machine), then include that name in the request:

* In Slack, use `@Build worker=my-devbox fix the flaky test` or `@Build machine=my-devbox fix the flaky test`.
* In GitHub, comment `@cursor worker=my-devbox fix the flaky test` or `@cursor machine=my-devbox fix the flaky test`. You must be a trusted repo commenter, and the target machine must belong to the Grok Build user linked to your GitHub account.
* In Linear, mention `@Build` in a comment to start the run. Grok Build honors `worker=my-devbox` or `machine=my-devbox` in the issue body only when that comment triggers the run. Grok Build honors a parent label named `worker` or `machine` with a child label named `my-devbox` only for that same trigger. Assigning or delegating the issue to Grok Build ignores the issue body and those labels.

### How Grok Build picks your machine

A `worker=<name>` request runs on a machine only when all three are true:

1. The machine belongs to the Grok Build user who triggered the request.
2. The machine's `--name` matches the requested `<name>`.
3. The machine's registered repo matches the trigger's target repo.

The trigger's target repo comes from the surface, not from the machine name:

* **Slack** uses `repo=` in your message if present, then the channel default repo, your user default repo, then the team default repo.
* **Linear** uses the repo resolved from the issue or project (for example `[repo=]`, issue labels, project labels, or the dashboard default). See [Repository selection](/build/agents-window/integrations/linear#repository-selection).
* **GitHub** uses the repo of the issue, pull request, or review comment where `@cursor` was mentioned.

Each machine's registered repos come from the git remotes of its worker directories. To serve more than one repo from one machine, pass [`--worker-dir`](#run-from-a-different-repo-directory) once per checkout, or start a worker in each repo's checkout.

### When a `worker=` request can't run

If you have a machine with that name but it's registered for a different repo, Grok Build rejects the request rather than running it on the wrong checkout:

> `worker=<name>` is registered on your machine but for a different repository. Start the worker in a checkout of the target repo first.

The error appears as an ephemeral reply in Slack, an agent activity error in Linear, and a comment reply on GitHub for trusted commenters. The behavior is intentional: a request for repo A should never run on a machine checkout for repo B.

If no machine matches the linked user and target repo, the request fails instead of falling back to another environment. Confirm the machine name, your Grok Build account linking, and the worker directory's git remote.

> [!NOTE]
>
> `self_hosted`, `pool=`, and `repo=` on their own don't target My Machines. Use them with [pool](/build/agents-window/cloud-agent/self-hosted/pool#triggering-pool-agents) workers. When you pair `repo=` with `worker=`, it sets which repo Grok Build matches against your machines.

## Hooks

A My Machines worker runs the same hooks as other Self-Hosted Machines workers: command-based hooks from `.cursor/hooks.json` in the workspace you start the worker from, and from `~/.cursor/hooks.json` on your machine. On Enterprise, it also runs team hooks and enterprise-managed hooks.

[Hooks on Pools](/build/agents-window/cloud-agent/self-hosted/pool#hooks) covers what applies on workers, including `sessionStart` and `sessionEnd` when a session claims and releases the machine. The [Hooks reference](/build/agents-window/hooks) covers the schema, events, and examples.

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

## MCP servers

MCP servers are routed by transport type:

| Transport | Runs on | Use case |
|---|---|---|
| Command (stdio) | Your machine | The MCP process starts on your machine and can reach private networks, internal APIs, and local services. |
| HTTP / SSE (url) | Grok Build backend | Grok Build handles OAuth, session caching, and auth for HTTP-based MCP servers. |

If your MCP server needs to reach endpoints on your private network, use the command (stdio) transport. The process runs directly on your machine and shares its network. For HTTP-based MCP servers, Grok Build manages the connection from its backend.

Configure MCP servers for the worker in [the web app](https://cursor.com/agents), the same as for hosted Cloud Agents. Command servers bundled in your local plugins in `~/.cursor/plugins/local/` run on your machine, and URL servers in those plugins don't load. The worker also starts command and loopback URL servers from your `~/.cursor/mcp.json` when it starts. A My Machines worker reads the same home folder config as a pool worker. See [Home folder config](/build/agents-window/cloud-agent/self-hosted/pool#home-folder-config).

**Authenticate** (browser sign-in) works only for HTTP servers. Give a command server its credentials as environment variables in the server's [`env`](/build/agents-window/mcp#stdio-server-configuration) config. Edit personal servers from the MCP dropdown in [the web app](https://cursor.com/agents), and team servers under **Dashboard > Plugins & MCPs**. See [MCP tools](/build/agents-window/cloud-agent/capabilities#mcp-tools).

## Troubleshooting

Run a preflight debug report:

```bash
cursor-agent worker debug
```

This checks authentication, privacy routing, repo labels, and whether Grok Build can see matching workers. To print the same diagnostics before starting the worker, use `cursor-agent worker start --debug`.

If the machine does not appear in the picker:

* Confirm the worker process is still running.
* Confirm the Grok Build app and CLI use the same account.
* Check that the worker directory has the expected Git remote.
* Check outbound access to the hosts listed in [Networking](#networking).

If the live workspace doesn't open in the desktop app, see [Troubleshoot the live workspace](/build/agents-window/cloud-agent/self-hosted#troubleshoot-the-live-workspace).

If computer use fails on a Mac, the report confirms whether **Cursor Computer Use** is installed but not whether its permissions are granted. Grant **Accessibility** and **Screen Recording** to Cursor Computer Use in System Settings → Privacy & Security, then retry a screenshot task. See [macOS](/build/agents-window/cloud-agent/self-hosted/computer-use#macos).

If computer use fails on Windows, run `cursor-agent.cmd worker --computer-use debug` from the signed-in desktop. The warning at the end of the report gives the reason. See [Windows](/build/agents-window/cloud-agent/self-hosted/computer-use#windows).

## Next steps

* [Computer use](/build/agents-window/cloud-agent/self-hosted/computer-use): let agents drive a desktop and browser on your machine, and watch or control the agent desktop from Grok Build.
* [API reference](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools): endpoints for workers, pools, the pending-request queue, and worker tokens.
