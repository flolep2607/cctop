#### Code review

# Security review

Security Review checks pull requests for security bugs, risky patterns, and vulnerabilities before they merge. Security Reviewer agents run on [Automations](/build/agents-window/cloud-agent/automations), and the `/review-security` skill runs the same review from your own agent before you push.

To scan code that's already merged and patch what you find, use [Vulnerability Remediation](/build/agents-window/vulnerability-remediation).

## Setup

Open the [Security Review page in Automations](https://cursor.com/automations/from-cursor/security-review) to create and configure Security Reviewer agents. Security Reviewer agents require Cloud Agents.

### Source control support

Security Reviewer supports repositories on Origin, GitHub, GitLab, and Bitbucket Cloud.

| Source control provider | Security Review | Bugbot |
| :---------------------- | :-------------- | :----- |
| [Origin](/build/agents-window/origin) | Supported | Supported |
| [GitHub](/build/agents-window/integrations/github) | Supported | Supported |
| [GitLab](/build/agents-window/integrations/gitlab) | Supported | Supported |
| [Bitbucket Cloud](/build/agents-window/integrations/bitbucket) | Supported | Supported |
| [Bitbucket Data Center](/build/agents-window/integrations/bitbucket#setup) | Not supported | Supported on Teams and Enterprise; automatic reviews only; no `bugbot run`, `cursor review`, or Autofix |
| [Azure DevOps Services](/build/agents-window/integrations/azure-devops) | Not supported | Supported (public beta) |

### Triggers

Security Reviewer agents support Git-based Automations triggers, including pull request and merge request events. Use these triggers to run security checks when code changes.

\[Figure: Security Reviewer Git-based trigger configuration: pull request opened and pull request pushed, each in 4 repositories by anyone, with Add trigger below]

### Security checks

Security Reviewer includes built-in security checks. Enable or disable individual checks based on what you want each agent to review.

### Custom instructions

Use custom instructions to give each agent more context. You can describe the types of issues to prioritize, explain project-specific security expectations, or define how the agent should behave.

### Custom threat models

Check in threat model files to describe the threat model for parts of your repository, such as trust boundaries, which inputs are untrusted, or behavior that's safe by design. Put them in a `.grok/` folder: a `SECURITY_REVIEW.md` file, Markdown files under `security_review/` at any depth, or both. The files cover the directory that holds the `.grok/` folder. Security Reviewer always includes the root's files, plus the files of any directory above a changed file.

```text
.grok/SECURITY_REVIEW.md                # Always included
.grok/security_review/auth.md           # Always included
services/
  payments/
    .grok/SECURITY_REVIEW.md            # Included when reviewing payments files
```

Security Reviewer still reads `.grok_build/`, the folder it used before, in a directory whose `.grok/` folder holds no threat model files.

Security Reviewer reads these files from the tip of the pull request's target branch, never from the pull request itself, so a pull request can't change the threat model it's reviewed under. An edit to a threat model file applies to open pull requests once it merges.

A review includes at most 100,000 characters across all files. Files load from the root down. The file that crosses the cap is cut to fit, and later files are left out.

### Tools and MCPs

A Security Reviewer needs at least one tool or MCP before you can save it. Use tools and MCPs to connect it to the systems where your team tracks security work.

* Send vulnerabilities to a Slack channel, issue tracker, or another connected system.
* Add custom instructions that explain when and how the agent should use each MCP.
* Give the agent extra context from tools or MCPs before it reports a finding.

### Environment setup

Both Grok Build-managed hosting and Cloud Agents are used in this solution. If a team [requires Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted/pool#triggering-pool-agents) then scans remain on Cloud Agents.

## Run in your agent

Use the `/review-security` or `/review` skills to run Security Review from your agent before you push the code.

**What diff is reviewed:** By default, `/review-security` reviews your branch changes: every change relative to the base branch, including committed and uncommitted changes. Ask it to review only your uncommitted changes when you want narrower feedback.

**Against which branch:** `/review-security` compares against your default base branch. When your base branch isn't the default (such as `main`), tell the agent which branch to compare against or let it infer from the context.

\[Figure: Running a review skill from the agent input: /review typed, and /review-security picked from the review skills.]

> [!NOTE]
>
> `/review` and `/review-security` are available in Grok Build 3.7+, in [the Grok Build web app](https://cursor.com/agents), and in the legacy CLI (`cursor-agent`).

## Billing

Security Reviewer agents are billed at the team usage level:

* Usage is charged to the team's usage pool.
* Agents run under a shared team service account, so they don't affect any individual user's usage.

## Analytics

The [Security Review page in Automations](https://cursor.com/automations/from-cursor/security-review) tracks three key metrics across agent runs:

* **Vulnerabilities found**: the number of security findings reported by agents.
* **Issues fixed**: the number of findings that were resolved after they were reported.
* **Resolution rate**: the percentage of reported findings that were fixed.

To determine whether an issue was fixed, Grok Build uses LLMs to review incremental diffs and assess whether the flagged issue was resolved.

## Viewing runs

The Security Review page in Automations lists **Recent Runs** for your Security Reviewer agents. Use the run history to see when an agent ran, which tools it used, its final status, and how long it took.

Open a run to inspect the underlying Cloud Agent for more detail about what the agent did. A review that ran on Grok Build-managed hosting has no Cloud Agent; opening it shows a read-only view of the review session.

\[Figure: Security Reviewer run history in Automations: recent runs with when each was triggered, the tools it used, whether it's running or succeeded, and how long it took]

## Related pages

* [Vulnerability Remediation](/build/agents-window/vulnerability-remediation) scans your codebase at rest and patches confirmed vulnerabilities.
* [Bugbot](/build/agents-window/bugbot) reviews pull requests for bugs before they merge.
* [Rollouts](/build/agents-window/rollouts) monitors each pull request as it deploys and reports its health in every environment.
