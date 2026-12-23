#### Code review

# PR routing & approval

PR Routing & Approval routes pull requests to the right reviewers and can approve low-risk changes.

Configure PR Routing & Approval in [Automations](https://cursor.com/automations/from-cursor/pr-routing-and-approval).

## How it works

PR Routing & Approval runs on your pull requests. It assigns reviewers based on code ownership and commit history, and can approve low-risk PRs when your criteria are met.

It does not replace a full code review. It uses risk scoring, approval policy files, AI review agent findings, and your configuration to decide whether to route or approve.

## Core capabilities

### Reviewer assignment

PR Routing & Approval can assign reviewers to pull requests based on code ownership and commit history.

Use reviewer assignment to describe when the agent should request reviewers. The agent also considers applicable policy files, risk settings, AI reviewer findings, and the current review state.

On GitHub, the agent requests a reviewer only when it has evidence for them: a CODEOWNERS entry for a changed path, read from the PR's base branch, or a recent commit on the base branch to a changed file. A reviewer named as `@login` in the **Custom Prompt** is always accepted. CODEOWNERS teams aren't expanded to their members. When no one qualifies, the agent requests no reviewers.

### Risk-based approval

PR Routing & Approval can approve low-risk pull requests when your approval criteria are met.

Use approval criteria to describe the conditions a PR must meet before the agent approves it. The agent also considers applicable policy files, risk settings, AI reviewer findings, and the current review state.

## Core features

### AI reviewer awareness

PR Routing & Approval can use findings from other Grok Build review systems:

* **Bugbot Review Context** uses Bugbot findings in the approval decision.
* **Security Review Context** uses Security Agent findings in the approval decision.

When these contexts are enabled, the agent waits for the relevant agentic reviewer checks to finish and uses their findings as approval signals.

The agent waits up to about 8 minutes. If a check still hasn't finished by then, the agent doesn't approve the PR. With the **PR pushed / updated** trigger on, the next push runs the agent again.

The agent only waits for checks on the PR's latest commit. If a reviewer hasn't started a check there, or skipped it, the agent decides without that reviewer's findings. Bugbot skips draft PRs unless reviews on draft PRs are enabled, and when it's set to run only once per PR, it skips commits after its first review. See [Bugbot configuration](/build/agents-window/bugbot#configuration).

If Bugbot or Security Agents report findings that need human review, PR Routing & Approval will not approve the PR.

> [!NOTE]
>
> Security Agents require a team or enterprise plan.

### Risk scoring

PR Routing & Approval can classify a PR by risk and enforce a maximum approval threshold.

* **Use Risk Score** enables risk classification which can be customized further with prompting.
* **Maximum Risk Threshold** sets the highest risk level the agent may approve.

If a PR exceeds the configured threshold, the agent will not approve it.

### Approval policy files

PR Routing & Approval can discover repository policy files and apply them before deciding whether to approve.

For each changed file, the agent checks the file's directory and each ancestor directory for this exact filename:

```text
APPROVAL_POLICY.md
```

Only exact basename matches are trusted. Files such as `POLICY.md`, `approval_policy.md`, `APPROVAL_POLICY.md.bak`, and `team_APPROVAL_POLICY.md` are ignored during directory policy discovery.

The closest applicable `APPROVAL_POLICY.md` has the highest priority for files under that directory. Ancestor policies still apply unless they conflict with a more specific policy.

### Routing policies

PR Routing & Approval also checks for a top-level routing file:

```text
.cursor/approval-policies/ROUTING.md
```

`ROUTING.md` is a YAML list of product entries. Each entry contains:

* `product`: the product or area name.
* `boundary`: a semantic boundary or explicit repository-relative path or glob.
* `policies`: policy prompt pointers, either explicit file paths or semantic descriptions.

If `ROUTING.md` is missing, directory-based `APPROVAL_POLICY.md` discovery still runs. Missing routing does not weaken policy discovery.

### Policy precedence

Applicable approval policy prompts override generic approval criteria, risk thresholds, reviewer-selection guidance, custom approval instructions, and the default automated-review posture.

If policies conflict, the agent follows the most specific policy. If specificity is unclear, it follows the stricter instruction and avoids auto-approval.

If a PR changes an approval policy, routing file, routed policy file, or reviewer-specific policy file, the agent does not use the changed content to relax review requirements for that same PR. It uses the base-branch version when available, or requires human review when the base version cannot be determined.

## Setup

Open [PR Routing & Approval in Automations](https://cursor.com/automations/from-cursor/pr-routing-and-approval) to configure it.

### Enable routing and approval

Turn on the capabilities you want:

* **Enable PR Routing and Requests for Review** assigns reviewers based on code ownership and commit history.
* **Automatically Approve PRs** approves low-risk PRs after you configure approval criteria.

Choose the organizations and repositories where the agent should run.

> [!NOTE]
>
> PR Routing & Approval supports GitHub and [Origin](/build/agents-window/origin) repositories only. Remove any GitLab, Bitbucket, or Azure DevOps repositories from the agent before you save it.

### Configure triggers

Triggers decide when the agent runs. PR Routing & Approval supports pull request events such as:

* **PR opened** runs the agent when a non-draft pull request is created or a draft is marked ready for review.
* **PR pushed / updated** runs the agent when new commits are pushed to an existing PR.
* **PR commented** runs the agent when a comment matching a regex is posted on an existing PR.
* **PR stacked** runs the agent when a GitHub pull request is added to a stack, including draft PRs. Add it with **Pull request stacked** in the trigger menu. It's available for GitHub repositories only.

Triggers can be scoped to repositories or organizations. For team-owned repositories, team admins can configure broader team scopes.

### Configure review signals

In **Configuration**, choose which signals the agent should use:

* **Use Bugbot Review Context**
* **Use Security Review Context**
* **Fail Check When Not Approved**
* **Use Risk Score**
* **Maximum Risk for Approval**

Use these signals to decide whether the agent should rely on AI reviewer output, security findings, and risk thresholds before approving.

**Fail Check When Not Approved** is off by default, so a finished run reports a successful status check. Turn it on to fail the check unless the run approves the pull request: the check fails when the agent declines, approves a different PR, errors, times out, or never starts. A later run that approves the PR within the check's deadline, 30 minutes by default, marks the check successful.

**Mode**, the first option in **Configuration**, sets how the agent trades speed for cost. **Default** is faster. **Low** costs less and runs slower.

### Customize approval rules

Use the **Custom Prompt** to add approval criteria for your team. You can describe local review expectations, examples of PRs that are safe to approve, or cases that require human review. To have the agent request a specific reviewer, name them as `@login`.

Policy files still take precedence over the custom prompt for applicable files.

If the custom prompt is not set, the agent will use the default Grok Build managed criteria.

### Configure tools and MCPs

The agent must have at least one primary action enabled:

* **Request Reviewers**
* **Approve PR**

Optional integrations can include:

* Slack notifications.
* Microsoft Teams notifications.
* MCP servers for additional tool access.

Use the custom prompt to guide how the agent should use MCP tools.

### Save and enable

After configuring, save the agent. Existing agents can be enabled or disabled from the detail page.

On Team plans, every team member can create and edit PR Routing & Approval. On Enterprise plans, only team admins can edit it; other members can view it.
