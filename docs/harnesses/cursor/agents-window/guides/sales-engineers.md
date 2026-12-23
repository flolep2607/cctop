#### Guides

# Grok Build for sales engineers

Sales engineering requires deep technical knowledge across your product, your prospects' environments, and the competitive landscape. Grok Build helps you build custom demo environments in hours instead of weeks, answer technical questions by querying your product's codebase directly during calls, respond to RFPs with code-grounded answers, and build internal tools that pull from your existing data sources.

## Building custom demos

Sales engineers at software companies use Grok Build to generate demo environments tailored to specific prospects. Instead of maintaining static demo repos that may not match a prospect's industry or tech stack, you can generate a fresh environment that reflects their situation.

If you sell an analytics platform and have a prospect in retail, you might generate sample data and dashboards that reflect retail KPIs:

**Agent example: Build an industry-specific demo**

> Set up a demo environment for our analytics platform. Generate sample retail data: inventory levels, sales by region, customer segments. Create three dashboards showing metrics a retail VP would care about.

**Agent example: Build a compliance-focused demo**

> Create a demo showing our data pipeline product handling PII. Include masking rules, audit logs, and a compliance dashboard. Use sample healthcare data to make it concrete.

Use [Plan Mode](/build/agents-window/agent/plan-mode) to generate comprehensive demo environments. The agent creates files, sample data, and configuration that reflects the prospect's requirements.

## Answering technical questions

Open your company's codebase and use it as living documentation. During calls, you can answer questions in real-time rather than following up later.

**Agent example: Answer a technical question**

> How does the data export feature handle large files? Is there a size limit?

**Agent example: Check deprecation status**

> Was the legacy authentication system deprecated? What replaced it?

Use [Ask mode](/build/agents-window/agent/overview) during calls to prevent accidental changes while exploring. Press `Shift+Tab` and select Ask. The agent reads files and explains without modifying anything.

Grok Build also generates [Mermaid diagrams](/build/agents-window/learn/understanding-your-codebase) from any codebase, which can help orient prospects on system architecture before diving into specifics.

**Agent example: Generate architecture diagram**

> Create a Mermaid diagram showing how data flows through our system: ingestion, processing, storage, and the API layer.

See [Understanding Unfamiliar Code](/build/agents-window/guides/code-understanding) for exploration workflows that work well during live calls.

## Responding to RFPs

Technical RFPs often ask about implementation details: encryption methods, data handling, security controls. Querying the codebase directly produces answers grounded in actual implementation rather than assumptions about what was built.

**Agent example: Answer security question**

> How is user data encrypted at rest? Find the encryption implementation and explain the algorithm, key management, and any relevant compliance certifications.

**Agent example: Document rate limiting**

> Document our API rate limiting approach. Include the limits, how they're configured, and what happens when a client exceeds them.

This builds credibility when prospects ask follow-up questions. You can show them the specific file and function that handles their concern.

## Building internal tools

Sales teams often need tools that do not exist in their standard stack: ROI calculators tailored to their product, account research dashboards, pipeline analyzers that pull from multiple data sources.

**Agent example: Build an ROI calculator**

> Create an ROI calculator that takes a prospect's current metrics and shows projected improvements based on our customer benchmarks.

**Agent example: Build an outreach tool**

> Build a tool that takes a company name, pulls their recent news and financials, and generates a personalized outreach email based on their current priorities.

**Agent example: Build a pipeline analyzer**

> Build a dashboard that connects to Salesforce and shows which campaigns are influencing win rates and conversion by segment.

These tools can connect to your existing data sources (Salesforce, marketing automation, customer databases) via [MCP integrations](/build/agents-window/mcp). Browse the [Marketplace](https://cursor.com/marketplace) for available connectors.

## Background agents for async work

[Cloud Agents](/build/agents-window/cloud-agent) run tasks asynchronously. Combined with the [Slack integration](/build/agents-window/integrations/slack), you can kick off research or updates without opening the editor.

**Agent example: Research a prospect**

> Research this prospect's tech stack based on their job postings and public engineering blog. Summarize what technologies they use and where our product fits.

Start research before a call and have answers ready when you need them. Team members can see the research in Slack, building a shared knowledge base for the sales team.

Background Agents also handle simple updates. If you notice outdated copy on your website or documentation, you can request changes from Slack. The agent creates a PR for engineering to review.

## Getting started

1. **Build a demo from scratch.** Open an empty workspace, describe a prospect's scenario, and use Plan mode to generate the environment.

2. **Open your product's codebase.** Use Ask mode for real-time Q\&A during calls. See [Understanding Unfamiliar Code](/build/agents-window/guides/code-understanding) for exploration techniques.

3. **Build an internal tool.** Start with something you do repeatedly: account research, ROI calculations, pipeline analysis.

4. **Use Background Agents for async research.** Kick off investigations before calls so you have answers ready. Team-visible research in Slack builds a shared knowledge base.
