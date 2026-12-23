---
agent:
  instructions: Use this search API to find relevant content across this site with keywords or natural-language queries, instead of crawling individual pages. Results are returned in Markdown.
  endpoint: https://docs.devin.ai/.well-known/search?q={query}
  method: GET
  documentation: https://developers.cloudflare.com/ai-search/how-to/search-for-agents/
---

> ## Documentation Index
> Fetch the complete documentation index at: https://docs.devin.ai/llms.txt
> Use this file to discover all available pages before exploring further.

# Quickstart: Team Marketplace

> Set up a shared Devin plugin marketplace for your team with reusable skills, rules, hooks, MCP servers, and governance.

This quickstart takes you from zero to a **team plugin marketplace**: one repo your org owns that bundles your skills, rules, hooks, and MCP servers, installed automatically for every Devin session and CLI user. For the full background, see [Set up your plugin ecosystem](https://docs.devin.ai/product-guides/plugin-ecosystem.md).

## 1. Fork the template

Fork [CognitionAI/team-marketplace-template](https://github.com/CognitionAI/team-marketplace-template). Its layout:

```
your-marketplace/
├── .devin-plugin/
│   └── plugin.json      # the meta-plugin: your baseline + policy
├── AGENTS.md            # always-on rule shipped with the baseline
├── plugins/
│   ├── engineering-baseline/   # each subfolder is its own plugin
│   ├── security-guardrails/
│   ├── frontend-standards/
│   └── docs-and-release/
└── scripts/validate-template.mjs   # CI validation
```

The repo root is itself a plugin — the **meta-plugin**. Installing the repo installs your whole baseline: its manifest's `requiredPlugins` pulls in the plugins every teammate should have, `optionalPlugins` endorses extras, and `forbiddenPlugins` blocks what you don't want.

## 2. Make it yours

* In the root `.devin-plugin/plugin.json`, change every `git-subdir` URL to point at **your fork**, and edit the required/optional/forbidden lists.
* Add a plugin per team or concern under `plugins/<name>/` — each needs its own `.devin-plugin/plugin.json` and typically a `skills/<name>/SKILL.md`. Starting a plugin from scratch? Use [CognitionAI/plugin-template](https://github.com/CognitionAI/plugin-template).
* Have an existing repo of skills? Drop each skill folder into a plugin's `skills/` directory — skills inside plugins are ordinary [skills](https://docs.devin.ai/cli/extensibility/skills/creating-skills.md), no format change.

## 3. Test locally with the CLI

```bash theme={null}
node scripts/validate-template.mjs      # structural validation (also runs in CI)

devin plugins install --local .         # install the meta-plugin from your checkout, on this machine only
devin plugins list                      # see everything it pulled in
```

Local installs are linked, so edits apply on your next session — iterate on a skill, then start a session and invoke it as `/<plugin>:<skill>`. (Without `--local`, `install` adds the plugin to your personal plugins in Devin Cloud, which is what you want once it's pushed to a repo.)

## 4. Distribute it to everyone

An org or enterprise admin installs the repo from [**Customize → Plugins**](https://app.devin.ai/customize): **Add plugin → From repository**, enter `your-org/your-marketplace`, and pick the organization or enterprise scope. That adds one required plugin to the scope's managed manifest:

```json theme={null}
{
  "requiredPlugins": ["your-org/your-marketplace"]
}
```

Everyone in scope gets the baseline automatically in cloud sessions, the CLI, and Devin Desktop. A private repo works as-is: cloud fetches through your Git integration; CLI users fetch with their own git credentials, so they need access to the repo too. See the [Plugins guide](https://docs.devin.ai/product-guides/plugins.md) for scopes, indexing, and MCP connections.

## 5. Evolve and govern

* Merging to your marketplace repo's default branch **is** the release — new sessions pick it up automatically, and **Reindex plugins** in Customize refreshes what the page shows. See [how updates roll out](https://docs.devin.ai/product-guides/plugins.md#how-updates-roll-out); pin to a `sha` when you want to control updates.
* Teams add plugins by PR to the marketplace repo; CI validates the layout.
* To lock the account down to your approved set only, add `"forbiddenPlugins": ["*"]` to the managed manifest (**Plugin settings → Edit manifest** in Customize) and list every approved plugin (including the meta-plugin's dependencies — transitive deps aren't exempt) in `requiredPlugins`/`optionalPlugins`. Full semantics: [dependencies and governance](https://docs.devin.ai/cli/extensibility/plugins/overview.md#dependencies).

## Next steps

* [Set up your plugin ecosystem](https://docs.devin.ai/product-guides/plugin-ecosystem.md) — the full org playbook
* [Plugins reference](https://docs.devin.ai/cli/extensibility/plugins/overview.md) — manifest format, install flows, governance levels
* [Plugins guide](https://docs.devin.ai/product-guides/plugins.md) — the web app side: Customize, scopes, indexing, MCPs


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.