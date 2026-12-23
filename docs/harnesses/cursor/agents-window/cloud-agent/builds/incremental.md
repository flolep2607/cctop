#### Cloud Agents

# Incremental builds

An incremental [Build](/build/agents-window/cloud-agent/builds#how-builds-work) starts from the snapshot of an earlier successful Build, called the source Build, instead of from scratch. It pulls new commits and reruns only `install`, so it finishes faster.

By default, the source Build is the environment's active Build, which is the newest successful Build that isn't a draft. A failed Build never becomes the source, so the Build after a failure still restores from the last successful Build.

## When to use incremental builds

Use incremental builds when you want Builds to finish faster and `install` can safely run again on top of the packages an earlier Build installed. Commands such as `npm install`, `pnpm install`, and `pip install` already work this way.

Until the next full Build:

* Packages you removed from your dependencies stay installed.
* Untracked files in your repository carry over.
* Changes to files your `baseInstall` commands read don't take effect.

If your environment needs a clean install every time, leave incremental builds off.

Even when **Incremental builds** is on, Grok Build may run a full Build when the **Full build interval** passes or when a change needs one. See [When a full build runs](#when-a-full-build-runs) for the full list.

## Turn on incremental builds

Incremental builds are off by default.

1. Go to your Cloud Agent environment settings in the [Grok Dashboard](https://grok.com/dashboard/cloud-agents).
2. Under **Environments**, select an environment.
3. In **Build settings**, turn on **Incremental builds**. The change saves right away.
4. Optional: change the [full build interval](#full-build-interval). **Full build interval** appears in **Build settings** once incremental builds are on.

The setting is per environment and follows the same permissions as other build settings. Grok Build still runs a full Build when a change needs one; see [which changes force a full Build](#when-a-full-build-runs).

## Full build interval

Incremental Builds keep every package earlier Builds installed, so Grok Build runs a full Build on the schedule set by **Full build interval** to clear out packages you no longer use.

Set it to any whole number of hours from 1 to 168. Until you set it, or after you select **Reset to default**, the environment uses Grok Build's default interval, which **Build settings** shows as **Default** with the number of hours.

Most environments can keep the default. Consider changing **Full build interval** when:

* **Full Builds are slow.** Raise the interval so full Builds run less often and more of your Builds finish fast.
* **You need changes to show up sooner.** Lower the interval if `install` isn't idempotent, dependencies change often, or your Dockerfile `COPY`s repository files that change often. Only a full Build clears removed packages and picks up those files.

## Trigger a build manually

### Trigger an incremental build

**Incremental build** appears only when **Incremental builds** is on and at least one successful Build still has an available snapshot.

1. Go to your Cloud Agent environment settings in the [Grok Dashboard](https://grok.com/dashboard/cloud-agents).
2. Under **Environments**, select an environment.
3. Select **Trigger build**.
4. Turn on **Incremental build**.
5. In **Restore from**, pick the source Build: any successful Build whose snapshot is still available. It defaults to **Active build** when the active Build's snapshot is still available.

### Trigger a full build

A full Build starts fresh. Trigger one from the dashboard or from an agent.

From the dashboard:

1. Go to your Cloud Agent environment settings in the [Grok Dashboard](https://grok.com/dashboard/cloud-agents).
2. Under **Environments**, select an environment.
3. Select **Trigger build**.
4. Leave **Incremental build** off.
5. Turn off **Draft build**.

**Draft build** is on by default, and a draft can still be incremental. Turning it off makes sure a full Build runs, and that Build becomes active as soon as it succeeds.

To keep the full Build from becoming active, or if **Draft build** won't turn off, trigger it from an agent instead.

From an agent:

1. Ask the agent to trigger a Build through the [Grok Build Cloud MCP](/build/agents-window/cloud-agent/capabilities#grok-build-cloud-mcp) with mode `FULL`.
2. When the Build succeeds, activate it. The agent's Build is a draft, so it doesn't become active on its own.

To stop incremental Builds altogether, turn off **Incremental builds**. Every Build after that is a full Build.

## See which build mode ran

Each Build's overview shows whether it runs as an incremental or a full Build. The mode appears a few seconds after the Build starts, while it's still running.

1. Go to your Cloud Agent environment settings in the [Grok Dashboard](https://grok.com/dashboard/cloud-agents).
2. Under **Environments**, select an environment.
3. Open a Build.
4. Find **Build mode** in its overview.
5. Hover its value for details.

**Incremental** links to the source Build, and hovering the link shows that Build's time and commit. Hovering **Full** shows the reason, for example, "The environment's config changed since the source build."

## When a full build runs

A Build is incremental when every change since the source Build matches an Incremental row and no Full row applies. An incremental Build skips `baseInstall` and reruns only `install`, so changing `baseInstall` starts a full Build.

| Change since the source Build | Mode |
| :-- | :-- |
| New commits on the branches the Build checks out, including branch overrides on a draft | Incremental |
| Changes only to `install`, `start`, `terminals`, `ports`, `chromeExecutablePath`, `disableAllMcpServers`, or `mcpServerAllowlist` | Incremental |
| A change to `baseInstall` | Full |
| Any other `environment.json` change, or a change to secrets, network settings, or the set of repositories | Full |
| A new base image: a different snapshot, an edited Dockerfile, or an update to Grok Build's default image | Full |
| The last full Build is older than the [full build interval](#full-build-interval) | Full |
| The environment has no successful Build yet, or the source Build's snapshot is gone | Full |
| Restoring from the source Build fails | Full |
| The snapshot encryption key changed since the source Build | Full |
| The environment inherits `baseInstall` from team or organization base configuration. A full Build runs every time, with the reason "Couldn't compare this build with the source build." | Full |
| The environment uses a custom registry `image` as its base | Full |

These rules apply to Recurring, Configuration change, and draft Builds, including Agent-requested ones, and to manual Builds with **Incremental build** on.

## Dockerfile environments

An incremental Build doesn't rebuild the Dockerfile, and a full Build runs after you edit the Dockerfile. Files the Dockerfile `COPY`s from your repository update only on a full Build, so trigger one after you change such a file, or shorten the full build interval.

## Windows environments

> [!NOTE]
>
> Windows environment Builds are rolling out.

Incremental builds work the same way on Windows. A Windows Build restores only from a source Build that saved a disk-only snapshot. When the source Build saved the whole VM, the Build runs full with the reason "Incremental builds don't support this environment's base image."

## Related

* [Cloud Agent builds](/build/agents-window/cloud-agent/builds)
* [Cloud Environment Setup](/build/agents-window/cloud-agent/setup)
