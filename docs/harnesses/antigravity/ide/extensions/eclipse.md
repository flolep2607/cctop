# Eclipse

The **Google Antigravity** extension, available on the [Eclipse Marketplace](https://marketplace.eclipse.org/content/google-antigravity), brings the Antigravity agent directly into Eclipse. Delegate complex coding tasks, run multi-step agentic workflows, and review proposed file changes without leaving your Eclipse workspace.

* * *

## Prerequisites

Ensure that you meet the following prerequisites before installing the extension:

*   **Eclipse**: [Eclipse](https://www.eclipse.org/downloads/) 2026-06 or later on macOS, Linux, or Windows.
*   **Antigravity entitlement**: a Google Account with any Antigravity plan (including the free tier) or an enterprise account enabled for **[Gemini Enterprise](/docs/enterprise)**.

* * *

## Installation and setup

Complete the following steps to install the Google Antigravity extension in Eclipse:

1.  Open Eclipse.
2.  Click **Help** in the top menu bar, then select **Eclipse Marketplace…** from the drop-down menu.
3.  Search for **Google Antigravity** (published by **Antigravity Eclipse Publisher**).
4.  Click **Install** and finish the installation wizard.
5.  Restart Eclipse when prompted. On first launch after installation, the **Antigravity** view opens automatically on the right side of the editor area. Confirm that you trust the project folders to continue.

To open or hide the **Antigravity** view at any time, select **Antigravity** > **Toggle Chat** in the top menu bar (or press Cmd + Option + E on macOS or Ctrl + Alt + K on Windows and Linux).

* * *

## Authentication and sign-in

On first launch, follow the sign-in prompt in the Antigravity panel to authenticate in your browser:

*   **Individual accounts**: sign in with your personal Google Account.
    
*   **Enterprise accounts**: Select **Use Business Account**, then under **Business Account Sign In**:
    
    *   **Standard Google Cloud, Google Workspace, or Cloud Identity accounts**: Click **Continue with Google Cloud**.
    *   **BYOID / Workforce Identity Federation (WIF)**: Skip **Continue with Google Cloud**, expand **Use Advanced SSO Config**, paste your administrator’s provider resource name into **WIF Config**, and click **Sign In with SSO**.
    
    After authenticating in your browser, select your billing model and license (or **Google Cloud Project** and **Region** when prompted).
    

To switch accounts, change authentication methods, or configure AI model and MCP server preferences later, select **Antigravity** > **Settings…** in the top menu bar.

[Gemini Enterprise authentication](/docs/enterprise)Learn how enterprise developers and administrators configure sign-in with Google Cloud credentials and IAM policies.

[Antigravity App overview](/docs/overview)Learn how sign-in and account entitlements work across the Antigravity App and developer surfaces.