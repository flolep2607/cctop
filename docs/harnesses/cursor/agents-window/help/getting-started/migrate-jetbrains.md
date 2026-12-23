#### Getting started

# Migrate from JetBrains

Moving from IntelliJ, WebStorm, PyCharm, or another JetBrains IDE to Grok Build.

## How do I get JetBrains keybindings?

Install the JetBrains keymap extension to keep your muscle memory:

1. Open the Extensions panel (`Cmd+Shift+X` / `Ctrl+Shift+X` on Mac, `Ctrl+Shift+X` on Windows/Linux)
2. Search for "IntelliJ IDEA Keybindings"
3. Install the extension
4. Reload Grok Build

Your familiar shortcuts now work in Grok Build.

## What differences should I expect?

Grok Build uses a file-and-folder project model instead of JetBrains' project system. Open a folder with **File** > **Open Folder** instead of creating a project.

Language support comes from extensions rather than built-in plugins. For most languages, install the relevant extension from the marketplace (e.g., "Python" for Python, "Go" for Go).

## Can I use Grok Build without switching editors?

Yes. Grok Build supports [ACP (Agent Client Protocol)](/build/agents-window/integrations/jetbrains), which lets you connect Grok Build's agent to JetBrains IDEs. You keep your IntelliJ or WebStorm setup and access Grok Build's agent through the protocol.

## Related

* [Extensions](/build/agents-window/help/customization/extensions)
* [JetBrains integration](/build/agents-window/integrations/jetbrains)
* [ACP in the Terminal UI](/build/cli/headless-scripting#acp)
