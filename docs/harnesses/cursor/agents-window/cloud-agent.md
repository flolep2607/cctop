#### Cloud Agents

# Cloud Agents

\[Figure: Cloud Agents in the Agents Window: several agents work on their own machines down the sidebar, their rings filling, while the open one deploys to staging, hands back a walkthrough and a screenshot, and opens the pull request.]

Cloud agents use the same [agent fundamentals](/build/agents-window/learn/agents) but run in isolated VMs in the cloud with full development environments instead of on your local machine. The development environment is similar to the setup on your laptop: cloned repos, installed dependencies, secrets, startup commands, and network access.

Effective development environments give agents full context on your codebase and organization, so they can test and verify their work.

## Why use Cloud Agents?

You can run as many agents as you want in parallel, and they do not require your local machine to be connected to the internet. Cloud Agents are built to be multiplayer, so teammates can collaboratively steer the same agent from shared surfaces like Slack, Microsoft Teams, Jira, Linear, and GitHub.

Because they have access to their own virtual machine, cloud agents can build, test, and interact with the changed software. They can also use computers to control the desktop and browser. Cloud agents support [MCP servers](/build/agents-window/mcp), giving them access to external tools and data sources like databases, APIs, and third-party services.

Cloud agents can also run in multi-repo environments. Use one when a task spans separate frontend, backend, infrastructure, or shared-library repositories. The agent can inspect the full workspace, make coordinated changes, and open pull requests in the repos it changes.

## How to access

> [!NOTE]
>
> Before anyone can start a cloud agent from a repository, a Grok Build account admin needs to connect source control for the account. Set up [GitHub (Cloud and Enterprise Server)](/build/agents-window/integrations/github), [GitLab (Cloud and Self-Hosted)](/build/agents-window/integrations/gitlab), [Bitbucket Cloud](/build/agents-window/integrations/bitbucket), or [Azure DevOps](/build/agents-window/integrations/azure-devops). To start without a repository, use [Start from scratch](/build/agents-window/cloud-agent/setup#start-from-scratch).

You can kick off cloud agents from wherever you work:

1. **Grok Build for iOS and Android**: Start and manage agents from the [Grok Build mobile app](/build/agents-window/cloud-agent/mobile) on iPhone, iPad, or Android
2. **Web**: Start and manage agents in [the Grok Build web app](https://cursor.com/agents) on any device
3. **Grok Build Desktop**: Select **Cloud** in the dropdown under the agent input
4. **Slack**: Use the `@Build` command to kick off an agent
5. **GitHub or Bitbucket**: Comment `@cursor` on a GitHub PR or issue, or `@build` on a Bitbucket PR, to kick off an agent
6. **Linear**: Use the `@Build` command to kick off an agent
7. **API**: Use the API to kick off an agent

> [!TIP]
>
> Get the native app from the [App Store](https://apps.apple.com/app/cursor/id6767085653) or
> [Google Play](https://play.google.com/store/apps/details?id=ai.x.grok.build). On Android, you can
> also open [the web app](https://cursor.com/agents) in Chrome and tap **Install App** for a
> Progressive Web App (PWA). See [Grok Build for iOS and Android](/build/agents-window/cloud-agent/mobile)
> for install steps and what the app can do.

[Use Grok Build in Slack](/build/agents-window/integrations/slack) — Learn more about setting up and using the Slack integration, including
triggering agents and receiving notifications.

## How it works

### Repository provider connection

Cloud agents clone your repo from GitHub, GitLab, Azure DevOps Services, or Bitbucket Cloud and work on a separate branch, then push changes to your repo for handoff.

You need read-write privileges to your repo and any dependent repos or submodules.

### Environments

Agents are only as capable as the environments they run in. An agent that can write code but can't run tests, query services, or reach APIs cannot close the loop on its work.

Not setting up a development environment for your cloud agents is like not giving your engineers a computer. This is why environment setup is the most important step to improve the effectiveness of cloud agents. It lets cloud agents work like engineers do: write code, test and verify work, and ship software.

You can configure environments with agent-led setup, a saved snapshot, or a Dockerfile in `.cursor/environment.json`. See [Cloud agent setup](/build/agents-window/cloud-agent/setup) to get started. [Builds](/build/agents-window/cloud-agent/builds) prepare each environment in the background so agents start with repositories and dependencies ready.

The Cloud Agents dashboard shows which environment and Build an agent used, along with environment details and version history. On the agent page, hover over the repository name at the top of the page to inspect the environment used for that run. See [Cloud agent setup](/build/agents-window/cloud-agent/setup) for configuration details.

### Runtime and environment controls

Grok Build manages VM provisioning, isolation, snapshots, startup, artifacts, and capacity for every Cloud Agent. You can add secrets, restrict outbound domains, connect to private networks with Tailscale or a similar client, and use private connectivity for supported source control paths.

See [Cloud Agent security and network](/build/agents-window/cloud-agent/security-network) for the full set of environment and network controls. To run tool execution on hardware you manage, see [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted).

## Models

Cloud Agents use a curated selection of models. You can select the context window size for supported models.

## MCP support

Cloud agents can use [MCP (Model Context Protocol)](/build/agents-window/mcp) servers configured for your team. Add and manage MCP servers through the MCP dropdown in [the web app](https://cursor.com/agents).

Both HTTP and stdio transports are supported. OAuth is supported for MCP servers that need it. See [Cloud Agent capabilities](/build/agents-window/cloud-agent/capabilities) for setup details.

Cloud Agents also include a built-in [Grok Build Cloud MCP](/build/agents-window/cloud-agent/capabilities#grok-build-cloud-mcp) for run diagnostics, including transcripts, run events, environment details, and setup logs.

## Hooks support

Cloud agents run command-based hooks from `.cursor/hooks.json` in your repository. On Enterprise plans, they also run team hooks and enterprise-managed hooks.

This keeps formatters, audit scripts, and policy checks active when work runs in the cloud. Supported hooks include tool and file hooks (`preToolUse`, `beforeShellExecution`, `afterFileEdit`), plus lifecycle hooks (`beforeSubmitPrompt`, `subagentStart` / `subagentStop`, `preCompact`, `afterAgentResponse` / `afterAgentThought`, and `stop`).

Hooks do not run during early exploratory turns in a read-only environment; they start once the agent has a writable environment. Some hooks are IDE-specific (Tab hooks, `workspaceOpen`). User-level hooks from `~/.cursor/hooks.json` are also not available since cloud VMs don't have access to your local home directory.

See [Hooks: Cloud agent support](/build/agents-window/hooks#cloud-agent-support) for the full support matrix and details.

## Artifacts and remote desktop control

Cloud agents produce merge-ready PRs with artifacts to demo their changes. You can also control the agent's remote desktop to use the modified software.

* **Artifacts**: Agents produce screenshots, videos, and logs so you can see exactly what changed and how the agent verified its work.
* **Remote desktop control**: Take control of the agent's desktop to test the software yourself in a full development environment without checking out the branch locally. Release control back to the agent for it to keep working.

See [Cloud agent capabilities](/build/agents-window/cloud-agent/capabilities) for details on artifacts, computer use, and remote desktop control.

## Share agents with your team

Teammates can collaborate on Cloud Agents directly in multiplayer surfaces like [Slack](/build/agents-window/integrations/slack), [Microsoft Teams](/build/agents-window/integrations/microsoft-teams), and [Jira](/build/agents-window/integrations/jira), or open a shared agent URL to view its conversation, code changes, and artifacts.

Agents started from multiplayer surfaces run under a team-owned service account by default, so personal secrets stay off the machine while teammates steer the same thread together. Every message uses the sender's own MCP connections, approvals, PR and commit credit, and billing.

Agents are visible to members of the Grok Build team they were started under. Grok Build also verifies each person's repository access: to view or follow up on a teammate's agent, connect your own source control account under [Integrations](https://grok.com/dashboard/integrations) and make sure you have access to the repository the agent worked in. Team membership alone doesn't grant access.

Who can send follow-up messages to an agent is controlled by [team follow-ups](/build/agents-window/cloud-agent/settings#team-follow-ups).

## Related pages

* Learn more about [Cloud agent capabilities](/build/agents-window/cloud-agent/capabilities).
* Learn more about [Cloud agent setup](/build/agents-window/cloud-agent/setup).
* Learn more about [Cloud Agent Builds](/build/agents-window/cloud-agent/builds).
* Learn more about [Apps](/build/agents-window/cloud-agent/apps).
* Learn more about [Cloud agent security](/build/agents-window/cloud-agent/security-network).
* Learn more about [OIDC tokens](/build/agents-window/cloud-agent/identity).
* Learn more about [Agent metadata](/build/agents-window/cloud-agent/metadata).
* Learn more about [Cloud agent settings](/build/agents-window/cloud-agent/settings).

## Billing

Cloud Agents use your plan's usage like other agent work, at the selected model's [rate](/build/agents-window/models-and-pricing#model-pricing). On [legacy request-based plans](/build/agents-window/account/pricing/request-based-legacy), they're priced at API rates plus the [Max Mode](/build/agents-window/help/ai-features/max-mode) upcharge against your included requests. You can select the context window size, and a larger context window can increase token usage and costs. You'll be asked to set a spend limit when you first start using them.

## Troubleshooting

**Agent runs are not starting**

* Ensure you're logged in and have connected your GitHub, GitLab, Azure DevOps, or Bitbucket account.
* Check that you have the necessary repository permissions.
* You need a plan that includes Cloud Agents: Premium and higher, Teams, Enterprise, or a legacy paid plan. Free and Plus don't include them.

**My secrets aren't available to the cloud agent**

* Ensure you've added secrets in [grok.com/dashboard/cloud-agents](https://grok.com/dashboard/cloud-agents)
* Secrets are workspace/team-scoped; make sure you're using the correct account
* Secrets are injected when an agent starts. Agents already running won't pick up new secrets, so start a new agent after adding them

**Can't find the Secrets tab**

* If you don't see it, ensure you have the necessary permissions

**Do snapshots copy .env.local files?**

Snapshots save your base environment configuration (installed packages, system dependencies, etc.).
If you include `.env.local` files during snapshot creation, they will be saved. However, using the Secrets tab
in Grok Build Settings is the recommended approach for managing environment variables.

**A teammate can't open my agent**

* The teammate must belong to the same Grok Build team as you.
* They need to connect their own source control account under [Integrations](https://grok.com/dashboard/integrations) and have access to the repository the agent worked in.
* See [Share agents with your team](#share-agents-with-your-team) for details.

**Slack integration not working**

Verify that your workspace admin has installed the Grok Build Slack app and that
you have the proper permissions.

## Naming history

Cloud Agents were formerly called Background Agents.
