#### Guides

# Web development

Web development involves fast iterations and tight feedback loops between Grok Build and external tools like Figma or the browser. Some workflows tighten this loop. Clear task scoping, reusing components, and using design systems help keep things fast and consistent.

This guide covers how to set up Grok Build to support web development and tighten the feedback loop.

## Start orchestrating in Grok Build

**Chat** is great for bootstrapping changes. Once the major pieces are in place, switching to **Tab** and sending selected code to Agent with `Cmd L` / `Ctrl L` or `Cmd K` / `Ctrl K` helps maintain your flow state.

After setting up Grok Build, you'll be able to orchestrate workflows across different tools. The sections below connect Linear for planning, Figma for designs, and the integrated browser for testing.

## Connect to your project management tools

You can integrate Grok Build into your existing project management software using different tooling. This guide integrates Linear through its MCP server.

### Linear installation

Add the Linear MCP server to `mcp.json`:

```json
{
  "mcpServers": {
    "Linear": {
      "command": "npx",
      "args": [
        "-y",
        "mcp-remote",
        "https://mcp.linear.app/mcp"
      ]
    }
  }
}
```

Then:

1. Make sure to enable Linear from MCP settings
2. Web browser will open and you will be prompted to authorize with Linear

### Using Linear in Grok Build

Linear MCP servers expose different tools that Grok Build can use to read and manage issues. Go to MCP settings and locate the Linear server to see a list of all tools. To verify, try this prompt in Chat:

```text
list all issues related to this project
```

\[Figure: MCP settings with the Linear server connected and the tools it gives the agent listed, such as list\_issues, get\_issue and create\_issue]

It should return a list of issues if the integration is set up properly.

## Bring in your Figma designs

Designs and mockups are core to web development. Using the official MCP server for Figma, you can directly access and work with design files in Grok Build. To get started, follow the set up instructions at [Figma Dev Mode MCP Server](https://help.figma.com/hc/en-us/articles/32132100833559-Guide-to-the-Dev-Mode-MCP-Server).

### Figma installation

Add the Figma MCP server to `mcp.json`:

```json
{
  "mcpServers": {
    "Figma": {
      "url": "http://127.0.0.1:3845/sse"
    }
  }
}
```

### Usage

The server exposes multiple tools you can use in your prompts. For example, ask for the designs of the current selection in Figma. Read more in the [documentation](https://help.figma.com/hc/en-us/articles/32132100833559-Guide-to-the-Dev-Mode-MCP-Server).

\[Figure: MCP settings with the Figma server connected and its four tools listed: get\_code, get\_variable\_defs, get\_code\_connect\_map and get\_image]

## Keep your code scaffolding consistent

You probably have existing code, a design system, or established conventions you want to reuse. When working with models, it's helpful to reference patterns already in your codebase, such as dropdown menus or other common components.

In large web codebases, declarative code works especially well with agents, particularly React and JSX.

If you have a design system, you can help the agent discover it by providing a rule for it. This `ui-components.mdc` file asks the agent to reuse existing components when possible:

```text
---
description: Implementing designs and building UI
---
- reuse existing UI components from `/src/components/ui`. these are the primitives we can build with
- create new components by orchestrating ui components if you can't find any existing that solves the problem
- ask the human how they want to proceed when there are missing components and designs
```

As your component library grows, add new rules accordingly. When there are too many rules, consider splitting them into more specific categories, such as "only apply when working with user inputs."

\[Figure: A prompt that points the agent at the design system: dropdown-menu.tsx and the ui-components.mdc rule mentioned as chips, and @avat opening the files that match.]

## Use the integrated browser for testing

The integrated browser is a built-in browser tool that allows Grok Build to interact with web applications directly. With the integrated browser, the agent can navigate pages, fill forms, click elements, inspect console logs, and monitor network requests - all without leaving Grok Build.

This tight integration makes it easy to verify changes, debug issues, and iterate on your web application. You can ask Grok Build to test your implementation, check for console errors, or even perform multi-step user flows to ensure everything works as expected.

To use the integrated browser, reference the browser in your prompts. For example:

* "Open the app in the browser and check for console errors"
* "Navigate to the login page and test the form submission"
* "Take a screenshot of the current page"

For more details on browser capabilities, security settings, and advanced features, see the [Browser documentation](/build/agents-window/agent/tools/browser).

## Takeaways

* Tight feedback loops are essential in web development. Use Grok Build alongside tools like Figma, Linear, and the browser to move quickly and stay in flow.
* MCP servers let you integrate external systems directly into Grok Build, reducing context switching and improving task execution.
* Reusing components and design systems helps the model produce cleaner, more consistent code and outputs.
* Clear, scoped tasks lead to better results. Be intentional with how you prompt and what you ask for.
* If you're not getting good outputs, try adjusting instructions (use rules, prompts, and give access to more context like MCP servers) or systems (patterns, abstractions, and clarity help the model understand and work more autonomously).
* You can extend the model's context by including runtime info like console logs, network requests, and UI element data.
* Not everything needs to be automated. If your system becomes too complex, fall back to more surgical edits with Tab and targeted selections sent to Agent.
* Grok Build works best as a co-pilot, not an autopilot. Use it to improve, not replace, your own decision-making.
