# IDE extensions

Antigravity IDE extensions bring Google’s agentic development platform directly into your favorite editor. Without switching your development environment, you can converse with agents in dedicated side panels, review granular inline diffs, inspect interactive plans, and execute multi-step engineering tasks natively within your daily workflow.

* * *

## Supported IDEs and editors

### Visual Studio Code

Lightweight extension in the VS Code Marketplace for macOS, Linux, and Windows.

[Install & VS Code Guide](/docs/ide/extensions/vscode/)

![Antigravity in Visual Studio Code](/assets/image/blog/vscode-extension-marketplace.png?v=1c2434db)

### Visual Studio

Official VSIX extension for Visual Studio 2026 and .NET solution architectures.

[Install & Visual Studio Guide](/docs/ide/extensions/visual-studio/)

![Antigravity in Visual Studio 2026](/assets/image/blog/visual-studio-extension-marketplace.png?v=df21f46c)

### JetBrains

One-click installation for IntelliJ IDEA, PyCharm, WebStorm, GoLand, CLion, Rider, and more.

[Install & JetBrains Guide](/docs/ide/extensions/jetbrains/)

![Antigravity in JetBrains IDEs](/assets/image/blog/jetbrains-extension-marketplace.png?v=f6fde823)

### Android Studio

Agentic coding with Google Antigravity inside the Android Studio Agent tool window via the ACP Registry.

[Install & Android Studio Guide](/docs/ide/extensions/android-studio/)

![Antigravity in Android Studio](/assets/image/blog/android-studio-extension-marketplace.png?v=22f845fd)

### Zed

High-performance, native agentic editing in the Zed editor.

[Install & Zed Guide](/docs/ide/extensions/zed/)

![Antigravity in Zed](/assets/image/blog/zed-extension-marketplace.png?v=e61d6346)

### Xcode

Native agentic development inside Xcode for macOS, iOS, iPadOS, watchOS, and visionOS.

[Install & Xcode Guide](/docs/ide/extensions/xcode/)

![Antigravity in Xcode](/assets/image/blog/xcode-extension-marketplace.png?v=6b889a1b)

### Eclipse

Agentic workflows, multi-step task execution, and diff reviews inside Eclipse on macOS, Linux, and Windows.

[Install & Eclipse Guide](/docs/ide/extensions/eclipse/)

### Other editors and tools (ACP)

Antigravity also works in other editors that support the [Agent Client Protocol (ACP)](https://agentclientprotocol.com). Antigravity CLI includes an ACP server, `agy acp`, that these editors launch to run the agent in their own chat panel. Available features depend on the editor.

[Other editors (ACP)](/docs/ide/extensions/acp)Connect VS Code, Zed, JetBrains IDEs, Android Studio, Xcode, and other ACP clients to Antigravity CLI.

* * *

## Authentication and licensing

Antigravity uses a unified authentication system across all IDE extensions, the Antigravity CLI, and the Antigravity App (desktop). Your sign-in determines your model entitlements, quota limits, and data privacy policies.

### Individual developers

If you are an individual developer, you can sign in with any personal Google Account:

1.  Click the Antigravity icon in your editor’s activity bar or tool window and click **Sign In**.
2.  Complete authentication in your default web browser.
3.  Your session automatically connects to your account to use your plan’s model credits and rate limits (including the free tier).

[Antigravity pricing and plans](/pricing)Explore available plans, credit limits, and developer pricing.

### Enterprise teams and organizations

For enterprise developers, Antigravity integrates directly with **[Gemini Enterprise](/docs/enterprise)**, **[Google Workspace pay-as-you-go](/docs/workspace)**, and Google Cloud governance:

1.  Open the Antigravity panel or agent view in your editor—VS Code, Visual Studio, Eclipse, IntelliJ-based IDEs, Android Studio, Zed (via `agy acp`), or **Xcode > Settings > Intelligence**—and choose your organization’s sign-in method:
    *   **Google Cloud, Google Workspace, or Cloud Identity accounts**: Click **Continue with Google** (or **Sign In**).
    *   **BYOID / Workforce Identity Federation (WIF)**: Expand **Use enterprise SSO (Workforce Identity Federation)**, paste your administrator’s sign-in URL or provider path into **Workforce Identity Federation URL**, and click **Sign in with SSO**.
2.  Complete browser authentication, then choose your assigned license under **Your plans** on **Select plan** (or select **Other plan options** to connect a Google Cloud project and choose **Global**, **United States**, or **Europe**). See [Enterprise authentication](/docs/business/authentication) and [Agent Client Protocol (ACP)](/docs/ide/extensions/acp) for headless/API key configuration.
3.  **Enterprise guarantees**: Review the following enterprise protections:
    *   **Data privacy**: Your code, prompts, and agent transcripts are **never** used to train Google foundation models.
    *   **Compliance**: Agent interactions on **Gemini Enterprise** and Google Cloud projects operate under the [Google Cloud Terms of Service](https://cloud.google.com/terms). Interactions on **Gemini Team plans** and **Google Workspace pay-as-you-go** operate under the [Antigravity Terms of Service](/terms).
    *   **Security**: For **Gemini Enterprise** and Google Cloud projects, Antigravity respects your organization’s IAM policies, VPC Service Controls (VPC-SC), and custom dual-region or sovereign cloud boundaries.

[Gemini Enterprise documentation](/docs/business)Learn more about enterprise deployment, IAM role mapping, VPC Service Controls, and data residency.