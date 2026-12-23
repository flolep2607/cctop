#### Customize

# Plugins

> [!NOTE]
> On the other surface
>
> This page covers the Agents Window. For the Terminal UI, see [Skills, plugins, and marketplaces in the Terminal UI](/build/features/skills-plugins-marketplaces).

Plugins package rules, skills, agents, commands, MCP servers, and hooks into distributable bundles.

Grok Build supports the [Agent Plugins](https://agent-plugins.org) open standard alongside its own plugin format. Install and manage them from the [Customize](/build/agents-window/customize-cursor) page or browse official plugins in the [Grok Build Marketplace](https://cursor.com/marketplace). For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory). You can also [build your own](#creating-plugins) to share with other developers.

\[Figure: Plugins in the marketplace on the Customize page: Atlassian and Hex with their canvases, Linear installed, and Figma, GitHub and Notion each with Install.]

## What plugins contain

A plugin can bundle any combination of these components:

| Component | Available in | Description |
|:----------|:-------------|:------------|
| **Rules** | Grok Build Plugins | Persistent AI guidance and coding standards (`.mdc` files) |
| **Skills** | Both formats | Specialized agent capabilities for complex tasks |
| **Agents** | Grok Build Plugins | Custom agent configurations and prompts |
| **Commands** | Grok Build Plugins | Agent-executable command files |
| **MCP Servers** | Both formats | Model Context Protocol integrations |
| **Hooks** | Grok Build Plugins | Automation scripts triggered by events |

## The agent plugins standard

Plugins bundle reusable components an agent can use. [Agent Plugins](https://agent-plugins.org)
is the open standard for packaging portable skills and MCP servers, much like
[Agent Skills](/build/agents-window/skills) defines a standard for individual skills. Grok Build
supports Agent Plugins alongside Grok Build Plugins.

* **Agent Plugins**: spec-conformant plugins with a `plugin.json` manifest at the plugin root, packaging skills and MCP servers
* **Grok Build Plugins**: plugins with a `.cursor-plugin/plugin.json` manifest, which add rules, agents, commands, hooks, and [variables](/build/agents-window/reference/plugins#variables)

A plugin that follows the Agent Plugins specification loads in Grok Build. Grok Build does not expand the standard's `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` variables in `mcp.json`; use `${CURSOR_PLUGIN_ROOT}` for the plugin root. See [MCP servers](/build/agents-window/reference/plugins#mcp-servers) in the reference. Grok Build Plugins continue to develop in parallel with the standard, so Grok Build-specific components and marketplace features keep working as they do today.

Learn more at [agent-plugins.org](https://agent-plugins.org) or read the [specification on GitHub](https://github.com/agentplugins/agent-plugins-spec).

## Grok Build plugin canvases

Plugins now ship with prebuilt **canvases**: shared setup templates your team can open and reuse.

* **Hex Canvas**: Build data visualizations. The Grok Build team uses the Hex Canvas to explore and share analytics.
* **Atlassian Canvas**: See a realtime view of your issues, projects, and documents from Jira and Confluence.

Open a canvas from an installed plugin in Customize to get a guided starting point instead of configuring everything from scratch.

## The marketplace

The [Grok Build Marketplace](https://cursor.com/marketplace) is where you discover and install official Grok Build Plugins. Plugins are distributed as Git repositories and submitted through the Grok Build team.

Every plugin is [manually reviewed](/build/agents-window/help/security-and-privacy/marketplace-security) before it's listed. Browse official plugins in [the Grok Build Marketplace](https://cursor.com/marketplace) or search by keyword in **Customize**. For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory).

## Team marketplaces

\[Figure: A team marketplace imported from GitHub in Plugins & MCPs: each of its plugins set to Required or Available for the team, and Marketplace access open to all members]

Team marketplaces are available on Teams and Enterprise plans.
They can distribute Agent Plugins and Grok Build Plugins through the same
marketplace.

* Teams plan: up to 1 team marketplace
* Enterprise plan: unlimited team marketplaces

On the Teams plan, the [Default marketplace](#default-team-marketplace) doesn't count toward the imported marketplace limit, so a team can also import one team marketplace.

[Contact sales](https://cursor.com/contact-sales?source=docs-plugins) for unlimited team marketplaces and Enterprise admin controls.

Open **Dashboard -> Plugins & MCPs** to manage Team Marketplaces.

> [!NOTE]
>
> On Enterprise plans, only admins can add team marketplaces from **Dashboard
> -> Plugins & MCPs**.

### Default team marketplace

The **Default** team marketplace connects shared plugins and MCP servers across Grok Build. Admins can add Team MCP servers that are already available to Cloud Agents, then make the same servers available for teammates to install and configure in the Agents Window, IDE, and Grok Build TUI.

The Default marketplace can't be renamed or deleted. If a legacy Default marketplace has a different name, it still keeps the Default role.

Adding a Team MCP server to the Default marketplace does not install or enable it for every developer. Admins still control marketplace access and plugin installation modes. Each developer may also need to authenticate with the MCP provider.

### Migrate existing team MCPs

Admins can link standalone Team MCP servers to the Default marketplace:

1. Open **Dashboard -> Plugins & MCPs**.
2. Find the server under **Team servers**.
3. Open its **Add to** picker and choose **Team marketplace**.
4. Review the Default marketplace, its access, and plugin installation modes on the same page.

Grok Build creates the Default marketplace if needed and links the existing MCP servers to it. The servers remain available to Cloud Agents while teammates gain the option to install and configure them locally.

> [!WARNING]
>
> Removing a linked MCP plugin from the marketplace or deleting the marketplace
> can delete the Team MCP server. This removes it for local users and Cloud
> Agents. Review the confirmation message before continuing.

### Marketplace access

Team marketplaces are available to everyone in their team by default. Under **Marketplace Settings -> Marketplace Access**, admins can restrict a marketplace to selected [Organization Groups](/build/agents-window/enterprise/organization-groups). Only members of the marketplace's team who belong to a selected group receive access. Team admins retain access.

### How does SCIM work?

Organization Groups can sync membership from your identity provider through [SCIM](/build/agents-window/account/teams/scim). Manage membership in your identity provider, and Grok Build syncs those updates to the Organization Group.

Existing marketplaces that use team-level SCIM directory groups keep that configuration. Grok Build does not migrate those assignments automatically. Organizations without Organization Groups continue to use SCIM directory groups.

### Plugin installation modes

After setting marketplace access, choose how each plugin is distributed to that audience:

* **Default Off**: Developers can find the plugin and choose whether to install it.
* **Default On**: The plugin is installed by default, but developers can opt out.
* **Required**: The plugin is always installed and cannot be uninstalled.

### Add a plugin from its marketplace page

Team admins can add a plugin to a team marketplace from the plugin's page in the [Grok Build Marketplace](https://cursor.com/marketplace):

1. Open the plugin's page and click **Add to Grok Build**.
2. Select **Add to Team**.
3. Under **Available Marketplaces**, select the team marketplaces to add it to.
4. Under **Access Settings**, set **Plugin Installation** to **Default Off**, **Default On**, or **Required**.
5. Click **Add Plugin**.

**Add to Team** appears only when your team has at least one team marketplace. Members who aren't team admins can add the plugin for themselves only.

### Configure a plugin's variables

Some plugins need values from your team before members can use them, such as an MCP server URL or an OAuth client ID and secret. Team admins set them once:

1. Open [Dashboard → Plugins & MCPs](https://grok.com/dashboard/plugins) and open the plugin in your team marketplace.
2. Click **…** and choose **Configure variables**.
3. Enter the values and click **Save**.

The values apply to everyone who installs the plugin from that marketplace. Members still sign in with their own account.

### Allow members to publish

On the **Default** marketplace, admins control whether members can publish personal skills:

1. Open [Dashboard → Plugins & MCPs](https://grok.com/dashboard/plugins).
2. Open the **Default** team marketplace, then **Marketplace Settings**.
3. Turn **Allow Members to Publish** on or off.

The setting is on by default. When it is off, only team admins can publish new skills. Skills members already published stay available, and those authors can still update or unpublish them.

See [Publish a skill to your team](#publish-a-skill-to-your-team).

### Serve marketplace from Grok Build

On a GitHub-imported team marketplace, admins can turn on **Serve from a synced copy** under **Marketplace Settings**. Grok Build keeps a synced copy of this repository and serves plugins from it, so team members can use the marketplace without GitHub access to the source repo. Access is controlled by [Marketplace access](#marketplace-access).

While the first sync is in progress, the setting shows **Syncing** and stays locked. If repo sync cannot complete, access continues being served from GitHub.

This setting applies to GitHub-imported marketplaces. Imports from GitLab, Bitbucket, or Azure DevOps keep serving from the source repository.

## Add a team marketplace

Use this flow to import a repository as a team marketplace. **Import from a repository** accepts GitHub, GitLab, Bitbucket, and Azure DevOps URLs. Connect that provider if Grok Build asks.

1. Go to **Dashboard -> Plugins & MCPs**.
2. In **Team marketplaces**, click **New marketplace**.
3. In the **Add marketplace** dialog, choose **Create here** to start from scratch, or **Import from a repository** and paste the repository URL.
4. Open **Manage marketplace**, then use **Add plugins from a repository** to add and review plugins.
5. In the same dialog, set **Marketplace access**, optionally turn on **Enable auto refresh**, then save.

Example repository to try:

* [fieldsphere/cursor-team-marketplace-template](https://github.com/fieldsphere/cursor-team-marketplace-template)

## Keep plugins up to date

Plugins are indexed when you first import the repository. You can refresh them in two ways:

* **Automatically**: On GitHub imports, turn on **Enable Auto Refresh** to update plugins whenever changes are pushed to the branch the marketplace tracks. This requires the [Cursor GitHub App](/build/agents-window/integrations/github) installed on the repository. Grok Build re-indexes a marketplace at most once every 10 minutes, batching rapid pushes to the latest commit.
* **Manually**: Click **Refresh** to update from the repository.

A running Cloud Agent, including each agent in a [Project](/build/agents-window/agent/projects), keeps the plugin versions it started with. Start a new agent to pick up an update.

> [!NOTE]
>
> For marketplaces created with "Import from a repository", auto refresh re-reads the full manifest on each push, so new plugins added to the repository are picked up automatically.
>
> For marketplaces where plugins were added individually, Auto Refresh only updates existing plugins. Re-import the repository URL to pick up newly added plugins.

## Where developers find team marketplaces

Developers can find team marketplaces in Customize.

* Open **Customize** in the sidebar
* Look for plugins from your team marketplace.
* Install Default Off plugins directly from that panel.
* Default On plugins are installed automatically, but developers can opt out.
* Required plugins are installed automatically and cannot be uninstalled.
* Install and configure marketplace MCP servers for use in the Agents Window, the editor, and the legacy CLI (`cursor-agent`).

## Publish a skill to your team

On Teams and Enterprise plans, members can publish a personal skill from `~/.cursor/skills/` to the team's **Default** marketplace.

1. Open **Customize** and go to **Skills**.
2. Open the personal skill you want to share.
3. Choose **Publish** and confirm.

Grok Build packs the skill into a plugin, stores a copy in a repository hosted for your team, and adds it to the Default marketplace. The skill then loads from that plugin instead of your local folder.

After you publish:

* **Installs are opt-in.** Teammates find the skill in the team marketplace and install it themselves. Publishing does not install it for anyone else. The author gets it automatically.
* **Authors stay in control.** Publishing moves the skill out of `~/.cursor/skills/` into the plugin's install folder on your machine. To update it, open the skill from **Customize → Skills**, edit it there, then choose **Sync changes** from the skill's menu or **Sync** from the **Published** menu on the open `SKILL.md`. **Unpublish** returns the skill to your machine.
* **One skill, one plugin.** The plugin is named after the skill. Publishing does not bundle other skills the published skill references.

Access follows your existing [marketplace access](#marketplace-access) settings. Admins can turn member publishing off with [Allow Members to Publish](#allow-members-to-publish).

To use personal skills with your own Cloud Agents without sharing them, [sync them](/build/agents-window/skills#use-personal-skills-with-cloud-agents) instead.

## Installing plugins

Install Agent Plugins and Grok Build Plugins from a marketplace. Grok Build detects the
format from the plugin manifest, so the installation flow is the same for both:

1. Open **Customize** in the sidebar.
2. Find the plugin you want to use.
3. Select **Install** and choose a project or user scope.

An Agent Plugin has a `plugin.json` manifest at its root. A Grok Build Plugin has a
`.cursor-plugin/plugin.json` manifest. Team marketplaces can distribute either
format using the same access and installation modes described above.

You can also develop either format from `~/.cursor/plugins/local`. See
[Test plugins locally](#test-plugins-locally) for the folder layout and when
Grok Build loads it.

### MCP Apps deeplinks

Share MCP server configurations using install links:

```text
cursor://anysphere.cursor-deeplink/mcp/install?name=$NAME&config=$BASE64_ENCODED_CONFIG
```

See [MCP install links](/build/agents-window/mcp/install-links) for details on generating these links.

## Managing installed plugins

Open **Customize** in the sidebar to manage installed Agent Plugins, Grok Build
Plugins, MCP servers, rules, and skills from one page. Filter by user, workspace,
or team scope to see what is installed.

### MCP servers

Toggle personal and team-distributed MCP servers on or off from Customize:

1. Open **Customize** in the sidebar
2. Find the MCP server you want to change
3. Use the toggle to enable or disable it

Disabled servers won't load or appear in chat.

### Rules and skills

Manage rules and skills from Customize. Toggle individual rules between **Always**, **Agent Decides**, and **Manual** modes. Skills appear in the **Agent Decides** section and can be invoked manually with `/skill-name` in chat.

## Using the workspaceOpen hook

A `workspaceOpen` hook can return plugin paths to load on workspace open, which is useful when the set of plugins depends on the workspace itself.

[Hooks reference](/build/agents-window/hooks#workspaceopen) — Register plugin paths from a workspaceOpen hook script

## Creating plugins

A plugin is a directory with a manifest and its components. Choose Agent Plugins
when you want to package portable skills and MCP servers. Choose Grok Build Plugins
when you also need Grok Build-specific components such as rules, agents, commands,
hooks, or variables.

**Agent Plugin**

```text
my-plugin/
├── plugin.json
├── skills/
│   └── code-reviewer/
│       └── SKILL.md
└── mcp.json
```

Agent Plugins require a root `plugin.json` with the standard's schema identifier:

```json
{
  "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
  "name": "my-plugin",
  "description": "Portable code review tools",
  "version": "1.0.0",
  "author": { "name": "Your Name" }
}
```

**Grok Build Plugin**

```text
my-plugin/
├── .cursor-plugin/
│   └── plugin.json
├── rules/
│   └── coding-standards.mdc
├── skills/
│   └── code-reviewer/
│       └── SKILL.md
└── mcp.json
```

Grok Build Plugin manifests only require a `name`. Components are discovered from
their default directories, or you can specify custom paths in the manifest.

```json
{
  "name": "my-plugin",
  "description": "Custom development tools",
  "version": "1.0.0",
  "author": { "name": "Your Name" }
}
```

Start from the [Grok Build Plugin template repository](https://github.com/cursor/plugin-template),
or read the [Agent Plugins authoring guide](https://agent-plugins.org/plugin-authors)
to create an Agent Plugin.

### Test plugins locally

Before you publish, put either plugin format in `~/.cursor/plugins/local`:

1. Create a folder for your plugin:
   `~/.cursor/plugins/local/my-plugin`
2. Copy your plugin files into that folder. Include either a root `plugin.json`
   for an Agent Plugin or `.cursor-plugin/plugin.json` for a Grok Build Plugin.
3. Restart Grok Build, or run **Developer: Reload Window**.
4. Open **Customize** and confirm the plugin components you expect, such as
   rules, skills, or MCP servers.

After a reload, Grok Build discovers plugins in this folder if local plugin
imports are allowed.

> [!NOTE]
>
> On Enterprise, admins control this with **Allow local plugin imports** under
> **Dashboard -> Settings -> Marketplace and plugins**.
> The setting is off by default on Enterprise, and it also controls **Import
> from Disk** in **Customize**. The first-party plugin allowlist lives in the
> same Enterprise-only section.

In the editor and the legacy CLI (`cursor-agent`), if a marketplace plugin with the same name is also installed, Grok Build loads both. Neither copy replaces the other, so remove or rename one while you test.

Plugins in `~/.cursor/plugins/local` load in the editor, the legacy CLI (`cursor-agent`), and on [self-hosted workers](/build/agents-window/cloud-agent/self-hosted/pool#home-folder-config), wherever local plugin imports are allowed. On workers, a local plugin wins over an installed plugin with the same name, and only its command (stdio) MCP servers run. Hosted Cloud Agents load only the plugins installed for your account and team. The Grok Build Terminal UI (`grok`) loads local plugins from `.grok/plugins/` and `~/.grok/plugins/` instead (see [Skills, plugins, and marketplaces](/build/features/skills-plugins-marketplaces)).

Symlinks in `~/.cursor/plugins/local` load only when the target resolves to a directory inside that folder. Grok Build skips a symlink that points to a plugin repository elsewhere on disk.

When your plugin is ready, submit it for review on [the Marketplace's publish page](https://cursor.com/marketplace/publish).
Grok Build Plugins can use `.cursor-plugin/marketplace.json` for multi-plugin
repositories.

See the [Plugins reference](/build/agents-window/reference/plugins) for the full manifest schema, component formats, and submission checklist.

## FAQ

**Are marketplace plugins reviewed for security?**

Yes. Every plugin is manually reviewed before it's listed. All plugins must be open source, and Grok Build reviews each update before publishing. See [Marketplace security](/build/agents-window/help/security-and-privacy/marketplace-security) for details on vetting, update reviews, and how to report issues.

**How do I create a plugin?**

For a portable Agent Plugin, add a root `plugin.json` manifest and package
skills or MCP servers. For a Grok Build Plugin, add a
`.cursor-plugin/plugin.json` manifest and any Grok Build components you need.
See the [Plugins reference](/build/agents-window/reference/plugins) for examples of both
formats.

**How do Grok Build Plugins relate to the Agent Plugins standard?**

[Agent Plugins](https://agent-plugins.org) is an open, vendor-neutral specification for packaging skills and MCP servers into portable plugins. Grok Build supports the standard, so spec-conformant plugins load in Grok Build. Grok Build does not expand the standard's `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` variables in `mcp.json`; use `${CURSOR_PLUGIN_ROOT}` for the plugin root. Grok Build Plugins are developed in parallel and add Grok Build-specific components like rules, agents, commands, hooks, and variables.

**How do I publish a personal skill to my team?**

Open **Customize → Skills**, open a personal skill in `~/.cursor/skills/`, and choose **Publish**. Grok Build adds it to your team's Default marketplace. See [Publish a skill to your team](#publish-a-skill-to-your-team).

**Does publishing a skill install it for everyone?**

No. Teammates choose whether to install it from the marketplace. The author gets it automatically. Admins can later change the plugin to Default On or Required.

## Related

* [Plugins help](/build/agents-window/help/customization/plugins)
* [Skills](/build/agents-window/skills)
