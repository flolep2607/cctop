#### Enterprise

# Organizations

Organizations are the top-level container for Enterprise customers. They sit above teams and give you one place to manage shared identity, administration, and organization-wide settings.

## Organizations model

An Organization can include multiple teams, created around departments, business units, regions, or roles. Each team defines its own membership, roles, usage views, privacy settings, and usage controls. The Organization adds shared identity, administration, and org-wide settings on top.

Each Organization has a default team that acts as a stable home team for login and routing.

Users can belong to multiple teams in the same Organization, with a different role in each. One person can be an admin on one team, a member on another, and absent from a third.

## Identity model

Organizations give you one shared identity layer across every team. Configure how people sign in and how directory data flows into Grok Build once, at the organization level, instead of repeating it per team.

### Single sign-on

Organizations support org-level SSO with your identity provider. This is the recommended model when you want one login setup across the company. Team-level SSO stays supported for team-specific identity requirements.

### Directory sync with SCIM

At the organization level, SCIM syncs directory groups and membership from your identity provider into Grok Build. Enable push group provisioning in your identity provider. Each identity provider connection has a **SCIM Directory** section in the Organization's **Settings**. Select **Sync Directory** to register that connection's directory. Membership changes in your identity provider sync automatically.

Admins choose which directory groups to sync in as [Organization Groups](/build/agents-window/enterprise/organization-groups). Those groups can then keep team membership aligned with your directory.

**Auto Add Users to Root Team** defaults on. Every synced user is added to the root team automatically. Turn it off in the Organization's **Settings** when group-to-team mappings should control team membership.

An identity provider connection supports one SCIM directory, so an Organization has one directory through its own identity provider. An Organization can still draw from more than one directory when linked teams run their own identity providers, since each of those connections can bring its own SCIM directory.

See [SCIM provisioning](/build/agents-window/account/teams/scim) for setup and [Identity & access management](/build/agents-window/enterprise/identity-and-access-management) for the full identity model.

### Consolidate team identity providers

Teams that set up their own identity provider before joining the Organization can consolidate into one shared setup. The result is a single organization identity provider instead of one configuration per team, and members keep signing in with the same corporate credentials.

Merging is optional. Keep a separate team identity provider when a team genuinely needs its own—for example, a team that runs its own Okta instance.

To merge, open the Organization's **Settings**, find the team identity provider under **Identity provider**, and select **Merge into default IDP** from the **⋯** menu on its card.

\[Figure: Organization settings showing a team identity provider used by the Production team, its ⋯ menu open on Merge into default IdP]

A confirmation dialog checks the prerequisites for your specific merge—for example, disconnecting SCIM on the team identity provider first, or verifying that the default provider's SSO covers the users being moved—and asks you to acknowledge that the merge can't be undone. Once merged, the team identity provider is retired and its teams use the organization default for sign-in and directory sync.

\[Figure: Confirmation dialog for merging a team identity provider into the organization default: what happens to its users, the prerequisites, and the box acknowledging that the merge can't be undone]

Grok Build runs the merge in the background, which can take a few minutes for large teams. While it runs, the team identity provider's card shows a **Merging…** badge and its settings are locked until the merge completes.

The identity model after consolidation:

1. Each team's own identity provider consolidates into one organization identity provider, which handles SSO and one SCIM directory for every team.
2. The organization identity provider syncs its directory groups into Organization Groups.
3. A linked team can keep its own identity provider. It contributes a second SCIM directory, whose groups also sync into Organization Groups.
4. Organization Groups map to teams, which sets each team's members and roles.

## Usage and contract boundaries

Usage is tracked at the team level for day-to-day reporting. With organization-pooled billing, teams can draw from a shared committed pool. See [Pooled usage](/build/agents-window/enterprise/pooled-usage) for details.

## Groups

Organization Groups organize users across teams into org-wide cohorts such as Engineering, Contractors, or Pilot Users. Because members can belong to multiple teams, org admins can apply settings to the same cohort regardless of each user's team membership.

Groups can also drive team membership. Map a group to a team, and Grok Build keeps that team's members and roles aligned with the cohort.

See [Organization Groups](/build/agents-window/enterprise/organization-groups) for the full walkthrough: SCIM-synced setup, membership management, group settings, and team mappings.

## How limits and permissions combine

Users can pick up settings, such as spend limits and allowed models, from Organization Groups and Team directory groups at once. Grok Build reconciles them with a most-permissive-wins model.

For example, if a user is in an organization-level group and a team, Grok Build uses the higher of the two spend limits.

| Layer | What it controls | How multiple sources combine |
| --- | --- | --- |
| Team default | Baseline per-user spend caps | Used only when nothing more specific is set |
| Per-user on team | Override for one user | Wins over team defaults and directory group settings |
| Directory Group(s) | SCIM-synced spend caps and team policies | Spend limits use the highest value; policy behavior is generally most permissive |
| Organization Group(s) | Org-level allowances and policy | Across org groups, highest value applies; compared with team baseline, highest value applies |

Work bottom-up from least to most permissive: set the strictest defaults at the team level, then use Organization Groups to give specific cohorts more permissive settings.

## Roles

Organizations add org-level administration on top of team-level roles. Org admins manage organization settings, organization membership, shared identity configuration, and can view the Organization's teams. Team admins and team owners manage settings and members for their own teams.

Team admin access doesn't grant org admin access, and roles can differ by layer. A user can be an org admin while only being a member of specific teams. On every team linked to their Organization, org admins can still manage Team MCP servers and team plugin variables, the same as team admins. See [Team MCP distribution](/build/agents-window/mcp#team-mcp-distribution).

Org admins can also create [custom roles](/build/agents-window/enterprise/custom-roles) for teams and for the Organization.

## Organization API

For org-level automation, use the [Organization API](/build/agents-window/account/organizations/organization-admin-api).

## Related docs

* [Enterprise overview](/build/agents-window/enterprise)
* [Organization Groups](/build/agents-window/enterprise/organization-groups)
* [Custom roles](/build/agents-window/enterprise/custom-roles)
* [Identity & access management](/build/agents-window/enterprise/identity-and-access-management)
* [SCIM](/build/agents-window/account/teams/scim)
* [Admin API](/build/agents-window/account/teams/admin-api)
* [Billing groups](/build/agents-window/account/enterprise/billing-groups)
