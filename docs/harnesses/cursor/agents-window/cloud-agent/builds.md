#### Cloud Agents

# Cloud Agent builds

Builds prepare your Cloud Agent environment in the background. Each agent starts from a pre-built machine with your repositories, tools, and dependencies ready.

With Builds, you get:

* **Faster starts**: Clone, install, and dependency work happen ahead of time, so agents boot from a ready environment instead of waiting on every start.
* **Reliable starts**: Agents always start from the latest successful Build. A failed install or bad config doesn't replace the working one.
* **Observable environments**: You can see every Build, inspect its logs and commits, and trace which Build each agent used.

## How builds work

A Build is a bootable snapshot of a prepared Cloud Agent environment. Grok Build creates Builds ahead of agent runs and keeps the latest successful one ready to start.

Each Build follows this lifecycle:

1. **Trigger**: A Build starts on a schedule, after you save an environment version, from a manual request, or at an agent's request. See [When Builds occur](#when-builds-occur).
2. **Prepare**: Grok Build starts from your base image, runs any organization and team `baseInstall`, clones every repository in the environment at its default branch with any [clone settings](/build/agents-window/cloud-agent/setup#clone-settings), then runs the environment's `baseInstall` and `install`. An [incremental Build](/build/agents-window/cloud-agent/builds/incremental) starts from an earlier Build instead and skips `baseInstall`. See [What runs during a build and an agent start](#what-runs-during-a-build-and-an-agent-start) for the full order.
3. **Snapshot**: Grok Build saves the environment's disk state with the environment version and exact commit SHA for each repository.
4. **Activate**: A successful Build becomes active.
5. **Start agents**: New agents, automations, and code reviews start from the active Build. Grok Build then runs `start` and `terminals`.

Grok Build keeps pre-warmed copies of active Builds ready. This removes repository cloning and dependency installation from the agent startup path.

If a new Build fails, agents continue to use the last successful Build. A broken dependency update, install command, or Dockerfile doesn't replace the active environment.

Builds are for managed Cloud Agents. Runs on [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines) start on your machine as is and never boot a Build.

Builds are turned off for teams that [require Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted/pool#triggering-pool-agents), because Builds run on managed machines. Grok Build doesn't build the team's environments or the personal environments of its members. The Builds tab says environment builds are turned off and doesn't offer **Trigger build**. Saving an environment snapshot is refused for the same teams and members, and from any run on a Self-Hosted Machine.

## When builds occur

Grok Build starts a Build for four reasons. The Builds tab labels each one with its trigger type.

| Trigger | When it runs |
| :-- | :-- |
| Recurring | On a regular schedule for every environment |
| Configuration change | When you save the environment configuration or change its secrets |
| Manual | When you select **Trigger build** in the Builds tab |
| Agent-requested | When an agent runs a test Build, for example during environment setup |

### Recurring builds

Grok Build regularly checks each environment and rebuilds it when something changed. This keeps the active Build close to the head of each repository's default branch, so agents start with fresh code and warm dependency caches instead of pulling and reinstalling at startup.

### Skipped builds

A recurring check skips the Build when nothing changed since the last completed one: no new commits on the default branch of any repository in the environment, and no configuration or secret changes. A skipped check runs no install commands and leaves the active Build in place. It doesn't appear in the Builds tab.

Quiet repositories show few Recurring Builds. Active repositories rebuild more often.

Grok Build only skips recurring Builds. Manual, agent-requested, and configuration-change Builds always run.

## Incremental builds

An incremental Build starts from the last successful Build's snapshot and reruns only `install`, so it finishes faster. See [Incremental builds](/build/agents-window/cloud-agent/builds/incremental) to turn it on and to learn when a full Build still runs.

## What runs during a build and an agent start

A Build sets up the environment your agents start from, in these steps. Organization and team `baseInstall` run before the clone on Ubuntu and Windows:

| Step | What runs | Runs from | Use it for |
| :-- | :-- | :-- | :-- |
| 1 | Organization `baseInstall` | `/` (Ubuntu) or `C:/` (Windows), before the clone | Shared tools for every environment in the organization |
| 2 | Team `baseInstall` | `/` (Ubuntu) or `C:/` (Windows), before the clone | Shared tools for every environment in the team |
| 3 | Clone your repositories | n/a | n/a |
| 4 | Environment `baseInstall` | Workspace root | Long-lived system dependencies, as you'd put in a Dockerfile |
| 5 | Environment `install` | Workspace root | Work that should rerun when git state changes, such as `pnpm install` |
| 6 | Save the snapshot | n/a | A successful Build becomes the active Build |

Environment `baseInstall` and `install` (steps 4 and 5) share the Build's [Install timeout](#manage-builds).

When an agent starts from the active Build, `start` and `terminals` run. Use each environment command for a distinct phase:

| Command | When it runs | Use it for |
| :-- | :-- | :-- |
| `install` | During each Build (step 5) | Installing dependencies, generating code, compiling artifacts, and warming disk caches |
| `start` | At the start of each agent run | Starting Docker, databases, tunnels, and other services |
| `terminals` | At the start of each agent run | Starting app processes in `tmux` terminals shared with the agent |

Make `install` complete and idempotent. It can run repeatedly and may run on top of previously prepared disk state. Commands such as `npm install`, `pnpm install`, and `pip install` already support this pattern.

> [!NOTE]
>
> Builds preserve disk state only. Running processes, shell exports, and
> in-memory caches stop when Grok Build snapshots the environment. Put services and
> other session-specific work in `start` or `terminals`. Disk state includes
> the repository checkout and Docker's data directory (`/var/lib/docker`), so
> images and stopped containers persist.

Your existing environment inputs still apply. Builds use saved snapshots, `.cursor/environment.json`, Dockerfiles, install and startup commands, secrets, and network settings.

## How builds handle Git state

A Build records the commit checked out for each repository when it runs.

* **Default branch runs** start from the commit recorded in the active Build. Scheduled Builds refresh that commit in the background. When **Update stale builds** is on and a Build is older than your **Staleness threshold**, agents pull the latest default-branch code at start. When that setting is off, agents use the Build's recorded commit as-is. The default threshold is 24 hours. Set it to `0` to always pull.
* **Feature branch runs** start from the active Build's prepared disk, then Grok Build checks out the requested branch. The source code matches the branch you selected while reusing dependencies from the Build.
* **Multi-repo environments** record one commit per repository and prepare the complete workspace together.

If a feature branch changes dependencies, the agent receives your environment context and install command so it can refresh the environment before testing.

## How secrets work with builds

Builds can access team and environment secrets. Use these for private package registries, artifact stores, and other credentials required by `install`.

User secrets are added only when an agent starts. They aren't available during Builds and don't become part of a shared snapshot.

Saving environment configuration or changing its secrets triggers a new Build.

## Manage builds

Open an environment's **Builds** tab to:

* See every Build's type, status, and start time
* Open a Build to see its status, trigger, **Started** and **Completed** times, **Build mode**, and logs
* Select **Trigger build** to run a Build on demand
* Activate a draft Build or deactivate a Build
* Cancel an in-progress Build
* Start an agent from a specific Build
* Configure **Update stale builds** and the **Staleness threshold**
* Turn on [**Incremental builds**](/build/agents-window/cloud-agent/builds/incremental) and set the **Full build interval**
* Set the **Install timeout**, how many minutes environment `baseInstall` and `install` can run (shared) before the Build fails. Enter a whole number from 5 to 300, or leave it blank to use the default of 90 minutes

**Trigger build** runs as the person who selects it. Their connected source control account needs access to every repository in the environment. For GitHub repositories, that means Write access or higher.

Every agent run records the Build it started from. Use this provenance to compare environment behavior with the exact configuration and repository commits in the Build. To see it, ask the agent to call the [Grok Build Cloud MCP](/build/agents-window/cloud-agent/capabilities#grok-build-cloud-mcp) `environment-info` tool. Its `build` field has the Build ID (`bld-...`) and whether the run reused the Build's checkout or fetched the latest code. A run on a feature branch, or one that pulled newer code because its Build was stale, can have a different Git `HEAD` than the commit the Build recorded.

## Debug a build

Open a failed Build to inspect its events and logs. Agents continue to start from the active successful Build while you diagnose the failure.

For an exact reproduction, start an agent from the failed Build. The agent opens the machine in its failed state, where it can inspect logs, update the environment, run a test Build, and verify the result.

You can also ask a Cloud Agent to inspect and manage Builds through the built-in [Grok Build Cloud MCP](/build/agents-window/cloud-agent/capabilities#grok-build-cloud-mcp). For example:

```text
Inspect the latest failed Build for this environment. Fix the environment
configuration, run a test Build, and verify it before proposing the final
install and start commands.
```

## Build behavior reference

### Which build does an agent use?

By default, an agent uses the latest successful active Build for its environment.

You can also start an agent from a specific Build when testing or debugging.

### What happens before the first successful build?

Until an environment has a successful Build, agents start on Grok Build's default image without the environment's setup, such as its snapshot, Dockerfile, or `install` command. A failed Build doesn't interrupt existing agent workflows.

### How fresh is the source code?

Feature branch runs check out the requested branch after the Build starts. Default branch runs begin at the commit recorded by the active Build. If **Update stale builds** is on and the Build is older than your **Staleness threshold**, agents pull the latest default-branch code at start.

### Do builds replace snapshots or dockerfiles?

No. A saved snapshot or Dockerfile defines the base machine used to create a full Build. Grok Build then clones the repositories, runs `install`, and creates a fresh bootable snapshot.

### Do builds support multiple repositories?

Yes. One Build prepares all repositories in the environment and records the commit used for each one.

### Do builds cost extra?

No. Builds are included with Cloud Agents.

## Related

* [Cloud Environment Setup](/build/agents-window/cloud-agent/setup)
* [Cloud Agent capabilities](/build/agents-window/cloud-agent/capabilities)
* [Cloud Agents settings](/build/agents-window/cloud-agent/settings)
