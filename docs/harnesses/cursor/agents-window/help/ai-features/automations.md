#### AI features

# How do automations work?

Automations run [Cloud Agents](/build/agents-window/cloud-agent) in the background, either on a schedule or in response to events from GitHub, GitLab, Slack, webhooks, Linear, and more.

## What can automations do?

Automations let you run Cloud Agents without manual input. Common uses include:

* Reviewing pull requests when they're opened
* Cleaning up feature flags on a schedule
* Triaging bugs from Slack messages
* Running security scans after CI completes

Browse templates in the [Automations marketplace](https://cursor.com/marketplace/automations) to get started.

## How do I create an automation?

Create [a new automation in the web app](https://cursor.com/automations/new) or in the [Agents Window](/build/agents-window/agent/agents-window), or start from a template in the [Grok Build Marketplace](https://cursor.com/marketplace/automations).

1. Choose a trigger (e.g. every hour, when a PR is opened, or when a Slack message arrives)
2. Write a prompt telling the agent what to do
3. Select optional tools the agent can use (Comment on PR, Send to Slack, MCP, and more)
4. Choose whether the automation needs a repository, multiple repositories, or no repository at all
5. Save and activate the automation

The Automations page also includes three Grok Build-managed agents:

* [Bugbot](/build/agents-window/bugbot) reviews pull requests for bugs and code quality issues.
* [Security Review](/build/agents-window/security-review) reviews pull requests for vulnerabilities, and [Vulnerability Remediation](/build/agents-window/vulnerability-remediation) scans codebases and patches what it finds.
* [PR Routing & Approval](/build/agents-window/approval-agents) routes pull requests to reviewers and can approve low-risk changes.

## Can I create automations without connecting a repository?

Yes. Automations can run without any attached repos. These automations do not clone code. They work well for workflows that only use Slack, MCP, webhooks, Linear, or PagerDuty.

Repository settings control whether the agent has code access:

* **No repository**: The agent does not clone code. Use this for Slack, MCP, webhook, Linear, or PagerDuty workflows. It cannot edit code or open pull requests.
* **Single repository**: The agent works in one repository and branch. Use this when the automation should read, review, or change code in one codebase.
* **Multi-repo environment**: The agent works across the repositories in an environment. Use this when the task spans multiple codebases.

## Which triggers are available?

| Trigger | Fires when |
|---------|-----------|
| **Scheduled** | A recurring schedule or cron expression matches |
| **Source control: Draft opened** | A draft PR is created |
| **Source control: PR opened** | A non-draft PR is created or marked ready |
| **Source control: PR pushed** | New commits are pushed to an existing PR |
| **Source control: PR merged** | A PR is merged |
| **Source control: Push to branch** | Commits are pushed to a specific branch |
| **GitHub, GitLab, or Bitbucket: PR commented** | Someone leaves a top-level comment on a PR |
| **GitHub: CI completed** | A GitHub check finishes |
| **Slack: New message** | A message is sent to a connected public channel |
| **Slack: Channel created** | A new public channel is created |
| **Linear: Issue created** | A new Linear issue is created |
| **Linear: Status changed** | An issue's status changes |
| **Linear: End of cycle** | A Linear cycle completes |
| **PagerDuty** | An incident is triggered, acknowledged, or resolved |
| **Webhook** | An HTTP POST is sent to the automation's endpoint |

An automation can have more than one trigger. It runs when any of the triggers fire.

Source control triggers work with GitHub, GitLab, and Bitbucket Cloud. Provider support varies; GitHub supports the full set, and other providers support the core triggers plus a few extras. See the [automations reference](/build/agents-window/cloud-agent/automations#source-control-triggers) for the per-provider breakdown.

## Which tools can automations use?

* **Comment on pull request**: Posts review comments, inline code comments, or approvals on a target PR
* **Request reviewers**: Assigns reviewers on a target PR
* **Send to Slack**: Sends messages to a Slack channel
* **Read Slack channels**: Gives read access to public Slack channels
* **MCP server**: Connects external tools and data sources via [MCP](/build/agents-window/mcp)
* **Memories**: Stores and recalls persistent notes across runs as named entries (`MEMORIES.md` by default). Use with caution if your automation handles untrusted input; malicious inputs could write misleading memories that affect future runs.

## How are automations billed?

Automations create Cloud Agent runs. Each run is billed at [API pricing](/build/agents-window/models-and-pricing#model-pricing) for the selected model.

On a team, usage follows **Run as** in Share: **Me** bills to you, and **Service account** bills to the team. See [automation billing](/build/agents-window/cloud-agent/automations#billing).

## How do I control who can see my automation?

On a team account, open **Share** on the automation detail header. Personal accounts do not have this menu.

**Access** sets visibility:

* **Private**: Other team members cannot see it. Only you can manage it. Team admins can view and disable it.
* **Members can view**: Team members can view it. You manage it when it runs as you. Team admins manage it when it runs as the service account.
* **Members can edit**: Team members can view and edit it.

**Run as** sets identity and billing:

* **Me**: Runs with your auth. Billed to you. Other members see **Creator**.
* **Service account**: Runs as the team's shared account. Billed to the team. Only team admins can choose this.

See [Share in the automations reference](/build/agents-window/cloud-agent/automations#share) for details.

## How do I write a good automation prompt?

* Be specific about what the agent should check, change, or produce
* Reference the tools you've enabled
* Include decision rules for different cases (e.g. "if the PR touches migrations, request a review from the database team")
* Set a quality bar for when the agent should act vs. do nothing

Browse the [Automations marketplace](https://cursor.com/marketplace/automations) for examples.

## How do I get alerted when an automation's MCP server needs to reconnect?

Grok Build doesn't send a notification when an MCP server rejects an automation's credentials. The run keeps going without that server's tools, and the run's page shows an **MCP authentication failed** event. Reconnect the server under **Integrations** in your dashboard.

On Enterprise, set up an alert on the `cursor.cloud_agent.mcp_auth_error` log from [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export/wire).

## How do I make sure PR routing & approval uses Bugbot's findings?

PR Routing & Approval only uses Bugbot's findings when Bugbot has a check on the PR's latest commit. Bugbot skips draft PRs unless reviews on draft PRs are enabled, and when it runs only once per PR, it skips later commits.

1. Enable reviews on draft PRs in your [Bugbot settings](/build/agents-window/bugbot#configuration)
2. Wait for Bugbot to finish reviewing the draft
3. Mark the PR ready for review, which runs PR Routing & Approval
4. If Bugbot runs only once per PR, avoid pushing new commits after its review

See [PR Routing & Approval](/build/agents-window/approval-agents#ai-reviewer-awareness) for how the agent waits for reviewer checks.

## Related

* [Agents Window](/build/agents-window/agent/agents-window)
* [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents)
* [Automations reference](/build/agents-window/cloud-agent/automations)
* [Cloud Agent setup](/build/agents-window/cloud-agent/setup)
