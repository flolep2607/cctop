#### Teams

# Dashboard

The dashboard lets you access billing, set up usage-based pricing, and manage your Team.

## Overview

Get a quick summary of your team's activity, usage statistics, and recent changes. The overview page provides at-a-glance insights into your workspace.

\[Figure: The dashboard's Overview: included usage used up for the cycle and on-demand usage against the team limit, then the week's active members, agent lines, Tabs accepted and chats, with active members charted day by day.]

## Settings

\[Figure: Team settings: privacy settings enforced for the team, usage-based pricing switched on with a $5,000 monthly team limit, and more settings, such as Grok Build Router and SSO, collapsed below.]

Configure team-wide preferences and security settings. Team and organization admins can also view and update supported team settings in chat with [Agentic settings](/build/agents-window/account/teams/agentic-settings). The settings page includes:

## Teams & Enterprise settings

**Privacy Settings**

Control data sharing preferences for your team. Configure whether your data can be used for training, and manage team-wide privacy enforcement.

**Usage-Based Pricing Settings**

Enable usage-based pricing and set spending limits. Configure monthly team
spending limits. Control whether only admins can modify these settings.

**Grok Build Router**

Enable model routing for Auto, choose which optimization modes team members
can select, control routed model visibility, and set Auto as the team
default. Learn more in [Grok Build Router](/build/agents-window/cursor-router).

**Team Marketplaces**

Import private marketplaces from GitHub or use the Default marketplace to
distribute shared Team MCP servers and member-published skills. Set
**Marketplace Access** for the whole team, selected Organization Groups, or
an existing SCIM directory-group configuration. On the Default marketplace,
**Allow Members to Publish** controls whether members can publish personal
skills. Teams plans can add up to 1 team marketplace. Enterprise plans can
add unlimited team marketplaces. Learn more in [Team
Marketplaces](/build/agents-window/plugins#team-marketplaces) and [Publish a skill to your
team](/build/agents-window/plugins#publish-a-skill-to-your-team).

**Sync Skills for Cloud Agents**

Let members opt in to sync `~/.cursor/skills/` so their own Cloud Agents can
use those personal skills. Synced skills stay private to the author. Admins
can turn the team setting off under **Security & Identity**, which disables
sync for everyone. Learn more in [Use personal skills with Cloud
Agents](/build/agents-window/skills#use-personal-skills-with-cloud-agents).

**Bedrock IAM Role**

Configure AWS Bedrock IAM roles for secure cloud integration.

**Single Sign-On (SSO)**

Set up SSO authentication for enterprise teams to streamline user access and
improve security.

**Protected Git Scopes**

Lock a Git organization, group, or namespace to your Grok Build organization so
only your teams can use its repositories with Cloud Agents, automations, and
Bugbot. Learn more in [Protected Git Scopes](/build/agents-window/enterprise/model-and-integration-management#protected-git-scopes).

**Admin API Keys**

Create and manage API keys for programmatic access to Grok Build's admin features.

**Active Sessions**

See where members are signed in and end sessions you don't recognize.

**Member sessions** on the team's **Security** page lists each member's
sessions, with the client, **Created**, **Last active**, **IP / location**,
and **Expires**. The expiry is shown in its own column or when you hover
**Created**. Admins can select **Revoke** to end one session, or
**Sign out everywhere** to end all of a member's sessions. That signs the
member out of every team, every organization, and personal use.

Removing a member from the team also ends every session on their account,
unless they still belong to another team in your organization.

Members manage their own sessions under **Active Sessions** or
**Sessions** in their settings. There, **Sign out everywhere** ends every
session on the account in one step.

Learn more in [Session management](/build/agents-window/security/sessions).

**Invite Code Management**

Create and manage invite codes for adding new team members.

**API Endpoints**

Access Grok Build's REST API endpoints for programmatic integration. All API endpoints are available on both Team and [Enterprise](/build/agents-window/enterprise) plans, except for the [AI Code Tracking API](/build/agents-window/account/teams/ai-code-tracking-api) which requires Enterprise plan.

## Enterprise-only settings

> [!NOTE]
>
> **Device-level enforcement:** In addition to dashboard settings, enterprises can enforce policies like allowed team IDs and allowed extensions on user devices through MDM. See [Identity and Access Management](/build/agents-window/enterprise/identity-and-access-management#mdm-policies) and [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for details.

**Grok Build Access**

Turn off Grok Build for your whole team, or limit it to selected team groups.
Find it under **Team settings → Grok Build → Enable Grok Build for your team** and
**Manage group access**.

**Model Access Control**

Control which AI models are available to team members from **Team Settings →
Models**. Organizations can also widen access per cohort from **Organization →
Groups → Models**. Team and group model access combine as a union
(most-permissive wins). Learn more in [Model and Integration
Management](/build/agents-window/enterprise/model-and-integration-management#model-access-control).

**Enhanced Spend Limits**

Set individual spending limits for each team member. Configure member-level overrides, group-based limits via directory sync, or default per-member caps.

**Auto Run Configuration**

Configure automatic command execution settings. Control which commands can be executed automatically and set security
policies for code execution.

**Blocklist / allowlist**

Choose which repositories and files Grok Build indexes: block listed repositories, or allow only listed ones. Learn more in [Repository blocklist and allowlist](/build/agents-window/enterprise/model-and-integration-management#repository-blocklist-and-allowlist).

**MCP Configuration**

Configure Model Context Protocol settings.
Manage how models access and process context from your development
environment. Learn more in [Model and Integration Management](/build/agents-window/enterprise/model-and-integration-management#mcp-server-trust-management).

**File Handling**

Control how `.cursorignore` files apply across your team: whether parent folders are searched, and whether symlinks
are skipped. Find it under **Team settings → File handling**. Learn more in [Security Guardrails](/build/agents-window/enterprise/llm-safety-and-controls#cursorignore).

**.cursor Directory Protection**

Protect the .cursor directory from unauthorized agent access. Ensure sensitive configuration and cache files remain secure. Learn more in [Security Guardrails](/build/agents-window/enterprise/llm-safety-and-controls#cursor-directory-protection).

**AI Code Tracking API**

Access detailed AI-generated code analytics for your team's repositories. Retrieve per-commit AI usage metrics and granular accepted AI changes through REST API endpoints. Requires Enterprise team plan. Learn more in [AI Code Tracking API](/build/agents-window/account/teams/ai-code-tracking-api).

**Audit Log**

View tamper-proof records of security events and administrative actions. Track authentication, team changes, permission updates, API key actions, settings modifications, and more. Filter by application. CSV export includes the application. Requires an Enterprise subscription. Learn more in [Compliance and Monitoring](/build/agents-window/enterprise/compliance-and-monitoring#audit-logs).

> [!NOTE]
>
> **SCIM** (System for Cross-domain Identity Management) provisioning is also
> available for [Enterprise](/build/agents-window/enterprise) plans. See the [SCIM
> documentation](/build/agents-window/account/teams/scim) for setup instructions.

## Members

Manage your team members, invite new users, and control access permissions. Set role-based permissions and monitor member activity.

\[Figure: Members & Groups on its Members tab: each member with their email, role and spend this month, a search field, and Invite.]

## Audit log

Track security events, administrative actions, and team changes with audit logs. View detailed records of who did what, when, and from where. Audit logs capture authentication events, membership changes, permission updates, API key actions, settings modifications, and more. Filter by application. CSV export includes the application.

\[Figure: The audit log: events newest first, each with its time, the user and what happened, such as a member removed or an admin API key created, with search, an event filter and a date range.]

> [!NOTE]
>
> **Audit Log** is available exclusively on [Enterprise](/build/agents-window/enterprise) plans and can only be viewed by admins.

## Integrations

\[Figure: Integrations: GitHub and Slack connected with Manage, and Linear, Microsoft Teams and GitLab ready to connect.]

Connect Grok Build with your favorite tools and services. Configure integrations with version control systems, project management tools, and other developer services.

## Cloud Agents

Monitor and manage cloud agents running in your workspace. View agent status, logs, and resource usage. See [Cloud Agent settings](/build/agents-window/cloud-agent/settings) for configuration details.

## Automations

Use [Automations](https://cursor.com/automations) to create recurring cloud agents and configure Grok Build-managed agents:

* [Bugbot](/build/agents-window/bugbot)
* [Security Review](/build/agents-window/security-review)
* [Vulnerability Remediation](/build/agents-window/vulnerability-remediation)
* [PR Routing & Approval](/build/agents-window/approval-agents)

## Active directory management

For enterprise teams, manage user authentication and access through Active Directory integration. Configure SSO and user provisioning.

## Usage

Track detailed usage metrics including AI requests, model usage, and resource consumption. Monitor usage across team members and projects.

\[Figure: Usage for the week: each request with its date, whether it was included, on-demand or errored and not charged, the model it ran on, and its cost.]

## Billing & invoices

Manage your subscription, update payment methods, and access billing history. Download invoices and manage usage-based pricing settings.

\[Figure: Billing & invoices: the upcoming December invoice line by line against the $5,000 spending limit, and past invoices marked paid.]
