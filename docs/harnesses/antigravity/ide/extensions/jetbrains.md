# IntelliJ-based IDEs

Antigravity supports the full suite of **IntelliJ-based IDEs**—including IntelliJ IDEA, PyCharm, WebStorm, GoLand, CLion, Rider, and more—starting with version **2026.2.1+**.

* * *

## Prerequisites

Ensure that you meet the following prerequisites before installing the extension:

*   **IntelliJ-based IDE**: Any IntelliJ-based IDE version 2026.2.1 or later on macOS, Linux, or Windows.
*   **Antigravity entitlement**: A Google Account with any Antigravity plan (including the free tier) or **Gemini Enterprise**.

* * *

## Installation and setup

Complete the following steps to install the Antigravity extension:

1.  Open your IntelliJ-based IDE.
2.  Open **JetBrains AI** > **Settings** > **Agents**.
3.  Search for **Antigravity**.
4.  Click **Install**.
5.  Open the **AI Chat** tool window, select **Antigravity** from the agent selector, and sign in when prompted with your Google Account or **Gemini Enterprise** credentials.

![Antigravity in JetBrains IDEs](/assets/image/blog/jetbrains-extension-marketplace.png)

Note

**Upgrading from an earlier ACP extension release?** JetBrains IDEs now run on the Antigravity CLI ACP server (`agy acp`). Sign in once when prompted after updating; your existing conversations are imported automatically when you reopen them.

* * *

## Permissions and file access

Antigravity in JetBrains IDEs uses the Antigravity CLI permission model to control which files, directories, and tools the agent can access.

To configure allow/deny rules or restrict access to sensitive files, see [Permissions](/docs/permissions?tab=cli).

* * *

## Next steps

*   **[Agent Client Protocol (ACP)](/docs/ide/extensions/acp)**: Learn about ACP sessions, hooks, flags, custom `agy acp` setup, and troubleshooting.
*   **[Hooks](/docs/hooks?tab=cli)**: Run custom scripts before or after tool calls, model invocations, and turns.
*   **[Gemini Enterprise](/docs/enterprise)**: Configure enterprise sign-in, license selection, and governance.