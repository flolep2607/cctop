# Zed

Antigravity integrates directly into the **Zed** editor for high-performance, agentic editing within your native Rust-powered workflow.

* * *

## Prerequisites

Ensure that you meet the following prerequisites before installing the extension:

*   **Zed**: Version 0.140.0 or later on macOS or Linux.
*   **Antigravity entitlement**: A Google Account with any Antigravity plan (including the free tier) or **Gemini Enterprise**.

* * *

## Installation and setup

Complete the following steps to install Antigravity in Zed:

1.  Open Zed.
2.  Open the Command Palette (Cmd + Shift + P on macOS, Ctrl + Shift + P on Linux and Windows).
3.  Enter `agent: open settings` and press Enter.
4.  Navigate to **External Agents** > **Add** > **Install from Registry**.
5.  Search for **Antigravity**.
6.  Click **Install**.
7.  Open the **Agent Panel**, click **+**, choose **Antigravity** under **External Agents**, and sign in when prompted with your Google Account or **Gemini Enterprise** credentials.

![Antigravity in Zed](/assets/image/blog/zed-extension-marketplace.png)

Note

**Upgrading from an earlier ACP extension release?** Zed now runs on the Antigravity CLI ACP server (`agy acp`). Sign in once when prompted after updating; your existing conversations are imported automatically when you reopen them.

* * *

## Permissions and file access

Antigravity in Zed uses the Antigravity CLI permission model to control which files, directories, and tools the agent can access.

To configure allow/deny rules or restrict access to sensitive files, see [Permissions](/docs/permissions?tab=cli).

* * *

## Next steps

*   **[Agent Client Protocol (ACP)](/docs/ide/extensions/acp)**: Learn about ACP sessions, hooks, flags, custom `agy acp` setup, and troubleshooting.
*   **[Hooks](/docs/hooks?tab=cli)**: Run custom scripts before or after tool calls, model invocations, and turns.
*   **[Gemini Enterprise](/docs/enterprise)**: Configure enterprise sign-in, license selection, and governance.