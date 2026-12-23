#### Guides

# iOS & macOS (Swift)

Welcome to Swift development in Grok Build. This guide covers iOS apps, macOS applications, and server-side Swift. It helps you set up your Swift environment in Grok Build, starting with the basics and moving on to more advanced features.

## Xcode MCP integration

Xcode 26.3+ ships with a built-in [MCP server](/build/agents-window/mcp) that connects Grok Build directly to your Xcode environment. Grok Build's agent can build your project, run tests, capture SwiftUI previews, and search Apple's documentation without you switching windows.

Add the server to your [MCP config](/build/agents-window/mcp#configuration-locations):

```json
{
  "mcpServers": {
    "xcode-tools": {
      "command": "xcrun",
      "args": ["mcpbridge"]
    }
  }
}
```

Enable MCP in **Xcode > Settings > Intelligence > Model Context Protocol > Xcode Tools**, and you're set. See the full [Xcode integration guide](/build/agents-window/integrations/xcode) for setup options, available tools, and troubleshooting.

## Basic workflow

The simplest way to use Grok Build with Swift is to treat it as your primary code editor while still relying on Xcode for building and running your apps. You get features like:

* Smart code completion
* AI-powered coding assistance (select code and press `Cmd L` / `Ctrl L` or `Cmd K` / `Ctrl K` to send it to [Agent](/build/agents-window/help/ai-features/agent))
* Syntax highlighting
* Basic code navigation

When you need to build or run your app, switch to Xcode. This workflow works well for developers who want Grok Build's AI capabilities while sticking to familiar Xcode tools for debugging and deployment.

### Hot reloading

When using Xcode workspaces or projects (instead of opening a folder directly in Xcode), Xcode can often ignore changes to your files that were made in Grok Build, or outside of Xcode in general.

While you can open the folder in Xcode to resolve this, you may need to use a project for your Swift development workflow.

A great solution to this is to use [Inject](https://github.com/krzysztofzablocki/Inject), a hot reloading library for Swift that allows your app to "hot reload" and update as soon as changes are made in real time. This does not suffer from the side effects of the Xcode workspace/project issue, and allows you to make changes in Grok Build and have them reflected in your app immediately.

## Advanced Swift development

> [!NOTE]
>
> This section of the guide was heavily inspired by [Thomas
> Ricouard](https://x.com/Dimillian) and his
> [article](https://dimillian.medium.com/how-to-use-cursor-for-ios-development-54b912c23941)
> about using the editor for iOS development. Please check his article for more
> details and drop him a follow for more Swift content.

If you are looking to only need one editor open at a time, and want to avoid the need to switch between Xcode and Grok Build, you can use an extension like [Sweetpad](https://sweetpad.hyzyla.dev/) to integrate Grok Build directly with Xcode's underlying build system.

Sweetpad is an extension that lets you build, run and debug your Swift projects directly in Grok Build, without compromising on Xcode's features.

To get started with Sweetpad, you'll still need to have Xcode installed on your Mac; it's the foundation of Swift development. You can download Xcode from the [Mac App Store](https://apps.apple.com/us/app/xcode/id497799835). Once Xcode is set up, add a few tools to Grok Build.

Open your terminal and run:

```bash
# Builds your projects without needing Xcode open
brew install xcode-build-server

# Pretty prints the `xcodebuild` command output into Grok Build's terminal
brew install xcbeautify

# Allows for advanced formatting and language features
brew install swiftformat
```

Next, install the [Swift Language Support](cursor:extension/chrisatwindsurf.swift-vscode) extension in Grok Build. This will give you syntax highlighting and basic language features.

Then install the [Sweetpad](https://sweetpad.hyzyla.dev/) extension to integrate Grok Build with Xcode. Sweetpad wraps a bunch of shortcuts around the `xcodebuild` CLI (and much more), and allows you to scan your targets, select the destination, build, and run your app the way Xcode does. On top of that, it'll set up your project for Xcode Build Server so you get all the features mentioned above.

### Sweetpad usage

Once Sweetpad is installed, and you have a Swift project open in Grok Build, you should first run the `Sweetpad: Generate Build Server Config` command. This will generate a `buildServer.json` file in the root of your project that allows the Xcode Build Server to work with your project.

Then, from either the Command Palette or the Sweetpad sidebar, you can select the target you want to build and run.

> [!NOTE]
>
> You need to build your project once to enable auto-completion, jump to definition, and other language features.

You can also now hit F5 to build and run your project with a debugger - you might need to create a launch configuration first, but select Sweetpad from the list when prompted.

As with many extensions in Grok Build, you can bind many of the Sweetpad commands to keyboard shortcuts, to make your workflow even more efficient.

To learn more about Sweetpad, check out these resources:

[Sweetpad Website](https://sweetpad.hyzyla.dev/) — Official Sweetpad website with features and installation instructions

[Sweetpad Guide](https://sweetpad.hyzyla.dev/docs/intro) — Comprehensive guide covering configuration, usage and advanced features
