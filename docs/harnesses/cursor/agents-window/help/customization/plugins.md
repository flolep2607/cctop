#### Customization

# How do I install and publish plugins?

Plugins give your agent reusable tools and capabilities.

## What are plugins?

A plugin packages one or more components:

* **Skills** and **MCP servers**, supported by Agent Plugins and Grok Build Plugins
* **Rules**, **commands**, and **hooks**, available in Grok Build Plugins

Plugins work across the desktop app and the web. Grok Build also supports [Agent Plugins](https://agent-plugins.org), the open standard for packaging skills and MCP servers, so spec-conformant plugins load in Grok Build without changes. Browse official plugins in the [Grok Build Marketplace](https://cursor.com/marketplace). For community plugins and MCP servers, browse [the community-run directory](https://cursor.directory). You can also [build your own](/build/agents-window/reference/plugins).

## How do I install a plugin?

Browse the [Grok Build Marketplace](https://cursor.com/marketplace) or search by keyword in the
marketplace panel inside Grok Build. Agent Plugins and Grok Build Plugins use the same
installation flow. Install either format at the project or user level.

Marketplace plugins are distributed as Git repositories. All listed plugins are
open source and [manually reviewed](/build/agents-window/help/security-and-privacy/marketplace-security).

## Are plugins reviewed for security?

Yes. Every plugin is open source and manually reviewed before it appears in the marketplace. Each update is re-reviewed before publishing.

## How do I publish a skill to my team's marketplace?

On Teams and Enterprise plans, open **Customize → Skills**, open a personal skill, and choose **Publish**. Grok Build adds it to your team's Default marketplace. Teammates install it from there. See [Publish a skill to your team](/build/agents-window/plugins#publish-a-skill-to-your-team).

## Can I stop members from publishing skills?

Yes. Admins can turn off **Allow Members to Publish** on the Default marketplace under [Dashboard → Plugins & MCPs](https://grok.com/dashboard/plugins). When it is off, only team admins can publish new skills.

## Related

* [Plugins reference](/build/agents-window/plugins)
* [Building plugins](/build/agents-window/reference/plugins)
* [Marketplace security](/build/agents-window/help/security-and-privacy/marketplace-security)
