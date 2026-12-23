# Android Studio

In **Android Studio**, Antigravity is available directly from the [ACP Registry](https://agentclientprotocol.com/get-started/registry).

* * *

## Prerequisites

Ensure that you meet the following prerequisites before installing the agent:

*   **Android Studio**: An Android Studio release with [Bring Your Own Agent](https://developer.android.com/studio/releases#bring-your-own-agent) (ACP) support.
*   **Antigravity entitlement**: A Google Account with any Antigravity plan (including the free tier) or **Gemini Enterprise**.

* * *

## Installation and setup

To start a session:

1.  Open the **Agent** tool window.
2.  Click the agent picker at the top of the panel and choose **Google Antigravity**. If it isn’t installed yet, Android Studio installs it for you.
3.  Sign in when prompted.
4.  Type a prompt. The model and thinking level pickers appear below the prompt box.

You can also install and manage agents in **Settings > Tools > AI > Agents**, on the **Marketplace** tab. To learn more, refer to [Bring Your Own Agent](https://developer.android.com/studio/releases#bring-your-own-agent) in the Android Studio documentation.

Note

**Upgrading from an earlier ACP extension release?** Android Studio now runs on the Antigravity CLI ACP server (`agy acp`). Sign in once when prompted after updating; your existing conversations are imported automatically when you reopen them.

* * *

## Permissions and file access

Antigravity in Android Studio uses the Antigravity CLI permission model to control which files, directories, and tools the agent can access.

To configure allow/deny rules or restrict access to sensitive files, see [Permissions](/docs/permissions?tab=cli).

Note

`.aiexclude` files are not used by the Antigravity agent’s built-in tools. Use [Antigravity permission rules](/docs/permissions?tab=cli) to restrict file access instead.

* * *

## Next steps

*   **[Agent Client Protocol (ACP)](/docs/ide/extensions/acp)**: Learn about ACP sessions, hooks, flags, custom `agy acp` setup, and troubleshooting.
*   **[Hooks](/docs/hooks?tab=cli)**: Run custom scripts before or after tool calls, model invocations, and turns.
*   **[Gemini Enterprise](/docs/enterprise)**: Configure enterprise sign-in, license selection, and governance.