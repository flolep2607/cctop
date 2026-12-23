#### Security and privacy

# Marketplace security

Every plugin in the [Grok Build Marketplace](https://cursor.com/marketplace) is manually reviewed before it's listed. Grok Build works with a small group of trusted partners and reviews each plugin for security, data handling, and quality.

## What risk does installing a plugin carry?

Plugins are lightweight by design. They're largely markdown files and supporting files for skills, such as templates and scripts. No binaries are shipped.

Plugins respect your MCP allowlist and blocklist, so they can only access the tools and servers you've explicitly permitted. If a plugin contains a blocked MCP server, it installs normally but the blocked server cannot make calls. Existing MCP governance policies carry over without additional configuration.

Plugins are third-party software, and installation is at the discretion and risk of the installing user. Since all plugins are open source, review a plugin's source code before installing.

## Are plugins open source?

Yes. All marketplace plugins must be open source. You can inspect the code yourself, and so can the broader community.

## Are plugin updates reviewed?

Yes. Plugins in the marketplace are not automatically updated from source code. Every plugin update is reviewed manually, so nothing gets into the marketplace without explicit approval.

## What happens if a security issue is found in a plugin?

If a plugin poses a risk to users, whether found through internal review, community reports, or ongoing monitoring, it is removed from the marketplace immediately while the issue is being resolved.

## Are plugin authors required to maintain their plugins?

Yes. Plugin authors are expected to respond to and resolve reported security or stability issues. Authors who don't meet this standard risk losing their good standing in the marketplace, which may result in their plugins being delisted.

## How do I report a plugin issue?

If you discover a security vulnerability in a marketplace plugin, report it through our [public bug bounty program on HackerOne](https://hackerone.com/spacexsi). For other plugin concerns, contact [security@cursor.com](mailto:security@cursor.com). Every report gets a prompt follow-up.

## How do you decide which plugins to list?

The marketplace is curated. Grok Build works directly with trusted plugin authors, and every submission goes through an internal review. The marketplace will open more broadly as vetting standards mature.

## Related

* [Plugins overview](/build/agents-window/plugins)
* [Building plugins](/build/agents-window/reference/plugins)
* [Privacy and data](/build/agents-window/help/security-and-privacy/privacy)
