#### Enterprise

# Identity and access management

On the other surface: the Grok Build TUI signs in with `grok login`, enterprise OIDC, or an API key, and pins sign-in to your team with `force_login_team_uuid`. See [Enterprise Deployments](/build/enterprise#authentication).

Identity and access management controls who can use Grok Build in your organization and what they can do. You'll set up authentication, automate user provisioning, and enforce policies through device management.

Set up identity controls in this order:

1. **Set up SSO**: Get centralized authentication working first
2. **Enable SCIM**: Automate user lifecycle management
3. **Deploy MDM policies**: Enforce allowed team IDs and extensions
4. **Assign roles**: Grant admin access to the right people

## Single sign-on (SSO) and SAML

SSO lets your users authenticate to Grok Build with your existing identity provider. Instead of creating separate Grok Build passwords, users log in with their corporate credentials.

Grok Build supports SAML 2.0 with providers like Okta, Azure AD, Google Workspace, and OneLogin. When you enable SSO, you can require it for all team members and block password-based authentication entirely.

If your company runs multiple linked teams, use shared org-level SSO through [Organizations](/build/agents-window/enterprise/organizations). Team-level SSO stays supported for team-specific identity requirements.

See [SSO and SAML setup](/build/agents-window/account/teams/sso) for detailed configuration instructions.

## SCIM provisioning

SCIM 2.0 provisioning automatically manages your team members and directory groups through your identity provider. Available on Enterprise plans with SSO enabled.

Without SCIM, you add users to your Grok Build team by hand and remove them when they leave. With SCIM:

* New employees get Grok Build access automatically when added to the right group
* Departing employees lose access when removed from your identity provider
* Group membership changes propagate automatically

See [SCIM provisioning](/build/agents-window/account/teams/scim) for setup instructions. If you run multiple linked teams, you can also sync directory groups at the organization level and reuse them across teams. See [Organization-level identity](#organization-level-identity).

## Organization-level identity

If you run multiple linked teams, manage identity once at the organization level through [Organizations](/build/agents-window/enterprise/organizations). This gives you one shared setup instead of a separate identity configuration per team.

* **Org SSO**: one login setup for every team. See [Organizations](/build/agents-window/enterprise/organizations#identity-model).
* **Org SCIM**: sync directory groups from your identity provider into Grok Build, then use them across teams through [Organization Groups](/build/agents-window/enterprise/organization-groups).
* **Team membership from groups**: sync a directory group into an Organization Group, then map that group to a team so membership and team roles stay aligned with the cohort. See [Use groups to power teams](/build/agents-window/enterprise/organization-groups#use-groups-to-power-teams).
* **Consolidate team identity providers**: org admins can merge separate team-level identity providers into one shared organization identity provider from the dashboard. See [Consolidate team identity providers](/build/agents-window/enterprise/organizations#consolidate-team-identity-providers).

## Role-based access control (RBAC)

Grok Build teams have three roles: Members, Admins, and Unpaid Admins.

See [Members, Roles, and Seat Types](/build/agents-window/account/teams/members) for more information.

When the built-in team roles don't fit, create [custom roles](/build/agents-window/enterprise/custom-roles) that allow a chosen set of scopes.

## MDM policies

Mobile Device Management (MDM) systems let you enforce policies on user devices. Grok Build supports MDM-based policies on macOS and Intune / Group Policy on Windows to ensure users comply with organizational requirements.

See [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for platform-specific MDM configuration instructions.

### Allowed team IDs

The most important MDM policy prevents users from logging into personal Grok Build accounts on corporate devices. Device management enforces this policy on the computer. The [tenancy restriction header](/build/agents-window/enterprise/tenancy-restriction) limits organizations and teams on traffic from your network.

When you set an allowed team ID policy, Grok Build only permits authentication to those specific team IDs. If a user tries to log in with a different team ID (like a personal account), Grok Build logs them out.

For example, if your employees have corporate laptops, you can set the allowed team ID to your enterprise team ID. This prevents them from accidentally using personal accounts that might not have Privacy Mode enabled.

The `cursorAuth.allowedTeamId` Grok Build setting controls which team IDs are permitted to log into Grok Build. This setting accepts a comma-separated list of team IDs that are authorized for access.

For example, setting `cursorAuth.allowedTeamId` to `"1,3,7"` allows users from those specific team IDs to log in.

When a user tries to log in with a team ID that is not in the allowed list:

* They are forcefully logged out
* An error message is displayed
* The application prevents further authentication attempts until a valid team ID is used

To centrally manage allowed team IDs for your organization, configure the `AllowedTeamId` policy using your device management solution. This policy overrides the `cursorAuth.allowedTeamId` setting on users' devices. The value of this policy is a string containing the comma-separated list of authorized team IDs.

See [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for platform-specific MDM configuration instructions.

### Allowed extensions

Control which extensions users can install in Grok Build. Extensions can access your workspace, so you want to ensure only trusted extensions run.

**How it works:**

The `extensions.allowed` Grok Build setting controls which extensions can be installed. This setting accepts a JSON object where keys are publisher names or full extension IDs, and values are booleans indicating whether they are allowed.

> **Important:** `extensions.allowed` uses an allowlist model. Once you add any entries, only explicitly allowed entries are permitted, and everything else is blocked. There is no implicit "allow all" fallback. For example, setting `extensions.allowed` to `{"anysphere": false}` does not only block Anysphere extensions; it blocks every other publisher too, because nothing else is on the allowlist.

To block specific extensions while keeping everything else allowed, use the `"*": true` wildcard alongside the entries you want to deny. The wildcard is the least specific match, so publisher and extension ID entries override it:

```json
{
  "*": true,
  "untrusted-publisher": false
}
```

To restrict installs to an approved set of publishers and extensions, omit the wildcard and list only what you trust. You can include full extension IDs, pin to specific versions, or pin to a release channel:

```json
{
  "anysphere": true,
  "github": true,
  "esbenp.prettier-vscode": true,
  "ms-azuretools.vscode-containers": false,
  "dbaeumer.vscode-eslint": ["3.0.0"],
  "github.vscode-pull-request-github": "stable"
}
```

**Admin Portal Configuration:**

Team admins can configure allowed extensions through the [team dashboard](/build/agents-window/account/teams/dashboard) in the Security & Identity section. The configuration is applied automatically to all team members' Grok Build clients. Leave the field empty to stop pushing a value to clients.

> **Resetting clients to "allow all":** Clearing the admin portal field stops pushing a new value, but it does not remove the policy that clients already applied locally. Users keep enforcing the last value they received. To reset everyone back to allowing all extensions, deploy `{"*": true}` first, wait for clients to pick it up, and then clear the field if you no longer want to manage the setting centrally.

> **Note:** Admin portal configuration for this feature requires Agents Window version 2.1 or later. Users on older versions will not have extension restrictions applied.

**MDM Configuration:**

To centrally manage allowed extensions, configure the `AllowedExtensions` policy through your device management solution. This policy overrides both the admin portal setting and user-configured `extensions.allowed` settings on users' devices. The value is a JSON string that defines the allowed publishers and extensions.

See [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for platform-specific MDM configuration instructions.

### The .cursor folder

When you open a project in Grok Build, the editor creates a `.cursor` folder at the root of your repository. This folder contains:

* Project-specific settings
* Project rules and context

This folder can be checked into source control. Your team members benefit from shared rules and settings, but be aware that these configurations are visible to anyone with repository access.

For repositories you don't control access to, review the `.cursor` folder contents before committing. Don't put sensitive information in rules files.

You can also manage rules and commands through the server on the [team dashboard](/build/agents-window/account/teams/dashboard).

### Workspace trust

The `security.workspace.trust.enabled` Grok Build setting controls whether the Workspace Trust feature is enabled. This setting accepts a boolean value that determines if users will be prompted to trust workspaces before full functionality is enabled.

For example, setting `security.workspace.trust.enabled` to `true` enables workspace trust prompts, while setting it to `false` disables the feature entirely (all workspaces are automatically trusted).

When workspace trust is enabled:

* Users are prompted to trust each new workspace when opening it for the first time
* Untrusted workspaces run in a restricted mode with limited functionality
* Trust decisions are saved and remembered for each workspace

To centrally manage workspace trust for your organization, configure the `WorkspaceTrustEnabled` policy using your device management solution. This policy overrides the `security.workspace.trust.enabled` setting on users' devices. The value of this policy is a boolean (`true` or `false`).

See [Deployment Patterns](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for platform-specific MDM configuration instructions.
