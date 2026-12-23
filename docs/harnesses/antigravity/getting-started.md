# Get started

Welcome to Google Antigravity! Follow the instructions in this guide to get started on your preferred surface.

Using a `@yourcompany.com` Google Workspace or work account? See [Google Workspace onboarding](/docs/workspace#sign-in-with-a-workspace-account) or [Enterprise setup](/docs/business).

## Setup

### Antigravity App

1.  Download the Google Antigravity installer for your operating system (or view all builds at [antigravity.google/download](/download)):
    
    **macOS:**
    
    [Download for Apple Silicon](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/darwin-arm/Antigravity.dmg) · [Download for Intel](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/darwin-x64/Antigravity.dmg)
    
    **Requirements:** macOS 13 (Ventura) or later (Apple Silicon or 64-bit Intel)
    
    Open the downloaded `Antigravity.dmg` disk image and drag **Antigravity** into your **Applications** folder. If you are upgrading an existing installation, select **Replace** when prompted instead of **Keep Both**.
    
    **Windows:**
    
    [Download for x64](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/windows-x64/Antigravity-x64.exe) · [Download for ARM64](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/windows-arm/Antigravity-arm64.exe)
    
    **Requirements:** Windows 10 (64-bit) or Windows 11
    
    Run the downloaded `.exe` installer and follow the guided setup wizard.
    
    **Linux:**
    
    [Download .deb (x64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-x64/Antigravity.deb) · [Download .deb (ARM64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-arm/Antigravity.deb)
    
    Installs **Antigravity App** (`antigravity-app`) and configures automatic APT updates on Debian, Ubuntu, and ChromeOS.
    
    **Or install via APT repository in terminal:**
    
    ```bash
    sudo mkdir -p /etc/apt/keyrings
    curl -fsSL https://us-central1-apt.pkg.dev/doc/repo-signing-key.gpg | \
      sudo gpg --dearmor --yes -o /etc/apt/keyrings/antigravity-repo-key.gpg
    echo "deb [signed-by=/etc/apt/keyrings/antigravity-repo-key.gpg] https://us-central1-apt.pkg.dev/projects/antigravity-auto-updater-dev/ antigravity-app-debian main" | \
      sudo tee /etc/apt/sources.list.d/antigravity-app.list > /dev/null
    sudo apt update && sudo apt install antigravity-app
    ```
    
    [Download .AppImage (x64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-x64/Antigravity.AppImage) · [Download .AppImage (ARM64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-arm/Antigravity.AppImage)
    
    Universal package with built-in auto-updates for Fedora, Arch, and other Linux distros.
    
    ```bash
    chmod +x Antigravity.AppImage && ./Antigravity.AppImage
    ```
    
    [Download .tar.gz (x64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-x64/Antigravity.tar.gz) · [Download .tar.gz (ARM64)](https://storage.googleapis.com/antigravity-public/antigravity-hub/2.43.0-5263520628080640/linux-arm/Antigravity.tar.gz)
    
    Standalone archive with manual updates.
    
    ```bash
    tar -xzf Antigravity.tar.gz && ./Antigravity-*/antigravity-app
    ```
    
    **Requirements:** Linux (glibc >= 2.28, glibcxx >= 3.4.25) or ChromeOS ([setup guide](/docs/getting-started/#chromeos))
    
    **Googlebook:**
    
    [Get it on Google Play](https://play.google.com/store/apps/details?id=com.google.android.apps.antigravity)
    
    **Requirements:** Googlebook OS (pre-installed on Googlebooks; update or reinstall via Google Play)
    
    Google Antigravity comes pre-installed on Googlebooks. Open Google Play to install updates or reinstall the application.
    
    **Web:**
    
    [Open web app](https://antigravity.google.com) · [Remote Agents guide](/docs/remote-agents/)
    
    **Requirements:** Any modern desktop or mobile browser (personal Google Account on any plan, or an eligible Gemini Team plan or Google Workspace pay-as-you-go account when enabled by an administrator, for cloud Remote Agents)
    
    Open [antigravity.google.com](https://antigravity.google.com) to start cloud [Remote Agents](/docs/remote-agents/) with no local install, or connect to your desktop and CLI sessions via [Remote Control](/docs/remote-control/).
    
    **Installing on ChromeOS (Chromebooks):**
    
    1.  Turn on the [Linux development environment](https://support.google.com/chromebook/answer/9145439) in ChromeOS **Settings** > **About ChromeOS** > **Developers**, then open **Terminal**.
        
    2.  Check your architecture (`x86_64` for **x64**, `aarch64` for **ARM64**):
        
        ```bash
        uname -m
        ```
        
    3.  Download the matching `.deb` installer (`x64` or `ARM64`) from the **Linux** tab above or the [Linux download page](/download/?os=linux).
        
    4.  Install `Antigravity.deb` using either option:
        
        *   **Recommended:** Open the ChromeOS **Files** app, right-click `Antigravity.deb`, and select **Install with Linux**.
            
        *   Move `Antigravity.deb` into **Linux files** and from a terminal, run:
            
            ```bash
            sudo apt install ./Antigravity.deb
            ```
            
    5.  Launch **Antigravity App** using either option:
        
        *   Open **Linux apps** in the ChromeOS **Launcher** and select **Antigravity App**.
            
        *   From the terminal, run:
            
            ```bash
            antigravity-app
            ```
            
    
    Installing the `.deb` handles required Linux dependencies and adds the `antigravity-app-debian` APT repository so future updates arrive with `sudo apt update && sudo apt upgrade`.
    
    **Alternative (no local setup):** Open [antigravity.google.com](https://antigravity.google.com) in Chrome—useful if Linux is disabled on a managed Chromebook. _(The Google Play app isn’t available on Chromebooks.)_
    
    Prefer the terminal? Follow the [CLI install steps](/docs/getting-started/?tab=cli). Hitting a display error? See [ChromeOS display troubleshooting](/docs/troubleshooting/#chromeos-display-errors).
    
    **Upgrading from an older Linux install:**
    
    *   **Debian and Ubuntu:** Download the `.deb` above and install it once to turn on automatic APT updates via `antigravity-app-debian` (cleanly replaces older Antigravity App `.deb` installs and leaves **Antigravity IDE** (`antigravity`) untouched side by side; delete your old `.tar.gz` folder if you used one previously):
        
        ```bash
        sudo apt install ./Antigravity.deb
        ```
        
    *   **Fedora, Arch, and other Linux:** Switch to the auto-updating `.AppImage`:
        
        ```bash
        chmod +x Antigravity.AppImage && ./Antigravity.AppImage
        ```
        
    
2.  Launch **Google Antigravity** from your applications launcher or menu (on Linux, look for **Antigravity App** or run `antigravity-app` in a terminal).
    
3.  Sign in and choose your workspace setup:
    
    *   **Personal Google Accounts** (`v2.30.0+`): Sign in through your browser, select what best describes your work (**Software Engineering**, **Knowledge Work**, **Data & Analytics**, **Science**, **Design**, or **Other**—or click **Skip** for **Software Engineering**), and confirm **Terms & Data Use**.
    *   **Business, Google Workspace, and Gemini Enterprise**: Click **Continue with Google** (or **Use enterprise SSO (Workforce Identity Federation)**) during [sign-in](/docs/install) and confirm your plan on **Select plan**, or choose **Use a Google Cloud project ID**. See [Google Workspace accounts](/docs/workspace).

![First-launch role selection screen in Antigravity App asking What best describes your work? with Knowledge Work selected and a Continue button](/assets/image/docs/onboarding-role-selection.png)

| Role setting | What it configures |
| --- | --- |
| **Initial layout** | **Knowledge Work** (_Knowledge Work_, _Science_, _Design_, _Other_; see [Knowledge Work guide](/docs/learn/knowledge-work)) or **Software Engineering** (_Software Engineering_, _Data & Analytics_). Change anytime in **Settings** > **General** > **[Interface Layout](/docs/settings#interface-layout)**. |
| **Starter prompts** | Shows up to 3 dismissible prompts on **Home**. Clicking one installs its [Marketplace](/docs/marketplace) plugin on demand and prefills an editable prompt (connected apps prompt for sign-in on first run). |
| **Import setup** | Choosing **Software Engineering** offers to import MCP servers, skills, rules, and instructions from [Claude Code](/docs/migration/claude-code), [Codex](/docs/migration/codex), [Cursor](/docs/migration/cursor), and [Gemini CLI](/docs/cli/gcli-migration). |

![Home message box in Antigravity App with three starter prompts for Google Calendar, Google Drive, and Google Slides](/assets/image/docs/onboarding-starter-suggestions.png)

### Antigravity Mobile

1.  Install **Google Antigravity** on Android or iOS and iPadOS (or explore all mobile capabilities at [Antigravity Mobile](/docs/mobile/overview/)):
    
    **Android:**
    
    [Get it on Google Play](https://play.google.com/store/apps/details?id=com.google.android.apps.antigravity) · [Mobile setup guide](/docs/mobile/getting-started/)
    
    **Requirements:** Android 14 or later (phones, foldables, and tablets; personal Google Account or eligible Google Workspace account)
    
    Supports Android phones, foldables, and tablets (including adaptive two-pane split view on 600dp+ unfolded foldable and tablet displays). Google Play also serves Googlebook desktop from the same listing.
    
    **iOS and iPadOS:**
    
    [Download on the App Store](https://apps.apple.com/app/google-antigravity/id6825611661) · [Mobile setup guide](/docs/mobile/getting-started/?os=ios)
    
    **Requirements:** iOS 26 or later / iPadOS 26 or later (iPhone, iPhone Duo, and iPad; personal Google Account or eligible Google Workspace account)
    
    Native SwiftUI experience for iPhone, iPhone Duo, and iPad—with Face ID / Touch ID-secured Remote Control, private Needs you and Finished runs push alerts, and adaptive two-pane split view on iPad and unfolded iPhone Duo.
    
2.  Open **Google Antigravity**, sign in with your personal Google Account or an eligible [Google Workspace](/docs/workspace) account, and turn on notifications so the separate **Needs you** and **Finished runs** channels can alert you (with sensitive details redacted on locked screens by default) while runs continue in the background:
    
    ![Google Antigravity welcome screen side by side on iPhone and Android Pixel ready to sign in with a Google Account](/assets/image/docs/mobile-welcome-ios-android-dec6.jpg)
    
3.  Choose how you want to run sessions from mobile (or switch anytime):
    
    *   **Remote Agents (cloud)**: Runs in an isolated, Google-managed cloud environment that keeps progressing when you lock your phone or switch devices. Available on all personal Google Account plans (higher limits and expanded models on **Google AI Pro** and **Google AI Ultra**, with in-app **Manage subscription** upgrades) and on eligible Google Workspace accounts with **Hosted remote agents** enabled ([availability](/docs/remote-agents#availability)).
    *   **Remote Control (connected machines)**: Pairs with **Antigravity App** `2.11.0+` (`2.40.0+` work), **Antigravity CLI** `1.1.18+` (`1.5.28+` work), or **Antigravity on Googlebook** `2026.11.30+` with [Remote Control](/docs/remote-control/?tab=mobile) enabled. Machines signed in to the same personal or admin-enabled Google Workspace account appear automatically (or pair from **All devices**, QR scanner, or **Settings** > **Connected machines** / **Connected Machines**), protected by device biometric or screen lock by default.

Note

For supported accounts (including Google Workspace eligibility), host versions, and regional availability, see [Antigravity Mobile eligibility](/docs/mobile/overview/#eligibility) and the **[Mobile setup guide](/docs/mobile/getting-started/)**.

### Antigravity Web

1.  Open **[antigravity.google.com](https://antigravity.google.com)** in any modern desktop or mobile browser—no local installation required:
    
    [Open web app](https://antigravity.google.com)
    
    **Requirements:** Any modern desktop or mobile browser. [Remote Agents](/docs/remote-agents#availability) cloud sessions are available on all personal Google Account plans (including Free) and on eligible [Gemini Team plans](/docs/teams) or [Google Workspace pay-as-you-go](/docs/workspace#pay-as-you-go-eligibility) accounts when enabled by an administrator (off by default); [Remote Control](/docs/remote-control) connects to any local Antigravity App or CLI session.
    
2.  Sign in with your Google Account to open the Antigravity Web workspace:
    
    ![Antigravity Web workspace showing the left navigation rail, cloud project selector, Set up my environment shortcut, and Gemini 4 Neon Medium in the message box](/assets/image/docs/getting-started-redesign/web-cloud-workspace.webp)
    
3.  Choose how you want to run sessions from the browser:
    
    *   **Remote Agents (cloud environment)**: Start a prompt right away or create a cloud project—sessions keep running in an isolated, Google-managed cloud environment even if you close your browser tab or switch devices.
    *   **Remote Control (connected machines)**: If you already run the desktop **Antigravity App** or **Antigravity CLI**, use the instance switcher (below **Settings** in the desktop sidebar, or in the top bar on mobile) to switch between **Remote Conversations** and your connected local machines. On mobile devices, you can also install the web app to your home screen for push notifications.

### Antigravity CLI

1.  Install the Antigravity CLI (`agy`) binary using the automated installer for your operating system:
    
    **macOS / Linux / ChromeOS / Googlebook:**
    
    ```bash
    curl -fsSL https://antigravity.google/cli/install.sh | bash
    ```
    
    Default binary location: `~/.local/bin/agy`. On ChromeOS, run this command in the Linux Terminal after enabling the [Linux development environment](https://support.google.com/chromebook/answer/9145439).
    
    **Windows (PowerShell):**
    
    ```powershell
    irm https://antigravity.google/cli/install.ps1 | iex
    ```
    
    Default binary location: `C:\Users\<username>\AppData\Local\agy\bin`
    
    **Windows (CMD):**
    
    ```cmd
    curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd && del install.cmd
    ```
    
    Default binary location: `C:\Users\<username>\AppData\Local\agy\bin`
    
2.  Open a terminal window and verify the installation:
    
    ```bash
    agy --version
    ```
    
3.  Complete the interactive terminal configuration on initial launch:
    
    *   **Color scheme**: Select your visual preference (Dark, Solarized Dark, Solarized Light, or terminal default).
    *   **Rendering mode**: Choose **Alt-Screen** mode (full-screen buffer) or **Inline** mode (sequential output in terminal history).
    *   **Workspace trust**: Confirm that you trust the repository directory before the agent begins file indexing.

Note

For authentication options or work accounts, see the **[Authenticate guide](/docs/install?tab=cli)**, **[Google Workspace onboarding](/docs/workspace#sign-in-with-a-workspace-account)**, and **[Enterprise setup](/docs/business)**.

### For IDEs

1.  Install the official Google Antigravity extension for your preferred editor, or download the standalone **Antigravity IDE**:
    
    **VS Code:**
    
    [Install from VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=Google.google-antigravity)
    
    **Requirements:** Visual Studio Code 1.90 or later on macOS, Linux, or Windows.
    
    Open the Extensions sidebar (Cmd + Shift + X on macOS or Ctrl + Shift + X on Windows/Linux), search for **Google Antigravity**, and click **Install**. See the [VS Code extension guide](/docs/ide/extensions/vscode).
    
    **JetBrains:**
    
    **Requirements:** Any IntelliJ-based IDE (IntelliJ IDEA, PyCharm, WebStorm, GoLand, CLion, Rider) version 2026.2.1 or later.
    
    Open **JetBrains AI** > **Settings** > **Agents**, search for **Antigravity**, and click **Install**. See the [IntelliJ-based IDEs guide](/docs/ide/extensions/jetbrains).
    
    **Android Studio:**
    
    **Requirements:** An Android Studio release with [Bring Your Own Agent](https://developer.android.com/studio/releases#bring-your-own-agent) (ACP) support.
    
    Open the **Agent** tool window, click the agent picker at the top of the panel, and choose **Google Antigravity** (or install it from **Settings** > **Tools** > **AI** > **Agents** on the **Marketplace** tab). See the [Android Studio guide](/docs/ide/extensions/android-studio).
    
    **Visual Studio:**
    
    [Download from Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=Google.GoogleAntigravity)
    
    **Requirements:** Visual Studio 2026 (version 17.8 or higher) on Windows 10/11.
    
    Navigate to **Extensions** > **Manage Extensions**, search for **Google Antigravity**, click **Download**, and restart Visual Studio to complete the VSIX installation. See the [Visual Studio guide](/docs/ide/extensions/visual-studio).
    
    **Zed:**
    
    **Requirements:** Zed version 0.140.0 or later on macOS or Linux.
    
    Open the Command Palette (Cmd + Shift + P / Ctrl + Shift + P), run `agent: open settings`, and navigate to **External Agents** > **Add** > **Install from Registry** to install **Antigravity**. See the [Zed guide](/docs/ide/extensions/zed).
    
    **Xcode:**
    
    **Requirements:** Xcode 27 beta 6 or later on macOS.
    
    Open **Xcode** > **Settings** (Cmd + ,), select the **Intelligence** panel, and click **Get** next to **Antigravity**. See the [Xcode guide](/docs/ide/extensions/xcode).
    
    **Eclipse:**
    
    [Install from Eclipse Marketplace](https://marketplace.eclipse.org/content/google-antigravity)
    
    **Requirements:** Eclipse 2026-06 or later on macOS, Linux, or Windows.
    
    Select **Help** > **Eclipse Marketplace…**, search for **Google Antigravity**, click **Install**, and restart Eclipse when prompted. Check out the [Eclipse guide](/docs/ide/extensions/eclipse).
    
    **Antigravity IDE:**
    
    [Download Antigravity IDE](/download#antigravity-ide)
    
    **Requirements:** macOS 12 (Monterey)+, Windows 10 (64-bit)+, or Linux / ChromeOS (Linux development environment) / Googlebook (glibc >= 2.28, glibcxx >= 3.4.25).
    
    Download the standalone **Antigravity IDE** installer for your platform from [antigravity.google/download](/download). When a new version is available on macOS or Windows, Antigravity IDE downloads it in the background and prompts you to click **Restart to Update** (a system-wide Windows installation shows **Install Update** instead). On Linux, an **Update Available** button appears in the title bar and a badge appears on your account icon. Click **Update Available** for instructions: if you installed Antigravity IDE with a package manager such as apt, update it through your system’s update process; if you installed it from the tarball, download the new tarball yourself:
    
    ![The Antigravity IDE title bar on Linux, with a 1 badge on the account icon and an Update Available button next to it](/assets/image/docs/ide-update-badge-linux.png)
    
    **Basic navigation (Editor & Agent panel):** The agent runs in the **Agent** side panel on the right side of the editor. Press Cmd + L (Ctrl + L on Windows/Linux) to move to the panel. From the editor, this also adds the selected lines (or the current line) to your prompt as context. Press Cmd + Shift + L (Ctrl + Shift + L) to start a new conversation. To show or hide the panel, click **Toggle Agent** in the title bar:
    
    ![The Antigravity IDE editor with the Agent side panel open on the right, showing a new conversation with Gemini 4 Argon Medium selected in the model picker](/assets/image/docs/editor-open-agent-manager.png)
    
2.  Sign in with your personal Google Account, [Google Workspace account](/docs/workspace#sign-in-with-a-workspace-account), or **Gemini Enterprise** credentials (business and enterprise sign-in is available in IDE extensions for VS Code, Visual Studio, JetBrains, Android Studio, Zed, Xcode, and Eclipse) when prompted in the Antigravity panel or settings.

### Antigravity SDK

1.  Install `google-antigravity` from PyPI inside a Python 3.10+ virtual environment. Always install from PyPI rather than cloning the repository directly, because the platform wheels for macOS, Linux, and Windows bundle the compiled local runtime binary:
    
    ```bash
    pip install google-antigravity
    ```
    
    To use Poetry or uv, or to include optional OpenTelemetry tracing dependencies:
    
    ```bash
    # Poetry
    poetry add google-antigravity
    
    # uv
    uv add google-antigravity
    
    # Optional OpenTelemetry extra
    pip install "google-antigravity[otel]"
    ```
    
2.  Configure authentication before starting an agent (see [SDK authentication](/docs/sdk/authentication)):
    
    For the Gemini Developer API, export `GEMINI_API_KEY` (or pass `LocalAgentConfig(api_key="...")`):
    
    ```bash
    export GEMINI_API_KEY="your_api_key_here"
    ```
    
    On Windows PowerShell, run `$env:GEMINI_API_KEY = "your_api_key_here"`.
    
    Other authentication options
    
    For the **Gemini Platform API** (Express Mode with `LocalAgentConfig(vertex=True, api_key=...)` or Standard Mode with `GOOGLE_GENAI_USE_VERTEXAI=True` and ADC), see [SDK authentication](/docs/sdk/authentication). To run offline without an API key (`LiteRTAgentConfig` or `LocalOpenAIAgentConfig`), see [Local models](/docs/sdk/local-models).

## Start a project

### Antigravity App

Agents operate within **Projects**, which define the repository boundaries, file scopes, and security permissions for your workspaces.

1.  Click the **New Project** icon (folder with a plus sign) in the left sidebar.
    
2.  Click **Add Folder** to select one or more local Git repositories or working directories.
    
3.  Click **Create**.
    
4.  Type your instruction in the prompt input (for example: `Add unit tests for the authentication handlers`) and press Enter.
    
5.  Choose a **Mode** in the setup modal to boot up your agent (in the **Software Engineering** [interface layout](/docs/settings#interface-layout)):
    
    *   **Local mode**: The agent operates directly in your active folders.
    *   **New worktree mode**: The agent operates in an isolated Git worktree.
    
    In the **Knowledge Work** [interface layout](/docs/settings#interface-layout), conversations run directly in your project’s folders without prompting for a Git worktree—or you can start chatting directly from **Home** without creating a project first.

### Antigravity Mobile

Start a new cloud run or steer a repository on a connected computer directly from the **Home** dashboard:

1.  Tap the message bar (**Ask anything, or start a run**) at the bottom of **Home**.
    
2.  Choose **Remote** for a [Remote Agents](/docs/remote-agents/?tab=mobile) session or pick a paired [Remote Control](/docs/remote-control/?tab=mobile) computer. On **Remote**, select an existing project (including projects with Google Drive or uploaded files configured on desktop or web), create one from **GitHub** (on personal Google Accounts), or start a standalone run without a project; on a paired computer, open or clone a repository and choose a Git branch or worktree.
    
3.  _(Optional)_ Attach photos or files, mention workspace files, folders, runs, or rules with `@`, trigger commands, skills, and workflows with `/`, or dictate with the microphone button (auto-finalizes on **Send**). Open **Plugins** anytime to connect Google Workspace, Build with Google, GitHub, and partner developer plugins.
    
4.  Select your model and [permission preset](/docs/permissions/?tab=mobile) (**Turbo** by default or **Request review** on new cloud runs; Remote Control sessions inherit the host computer’s default and also support **Auto** where available) and tap **Send**.
    
5.  Follow live tool calls, active subagents, and **Watch live** browser cards as the agent works, then open interactive HTML previews (**Preview** and **Code**), preview `localhost` servers, and inspect unified **Review Changes** diffs—automatically arranged side by side on unfolded foldables, Android tablets, iPhone Duo, and iPad:
    
    ![Antigravity Mobile on iPhone and Android Pixel showing a live interactive API status and latency monitor artifact preview alongside a Review Changes unified diff](/assets/image/docs/mobile-live-run-dec6.jpg)

### Antigravity Web

Projects in Antigravity Web mount external **Resources** directly into your isolated cloud workspace:

1.  Open the project selector above the message box and choose **Create Project**.
    
2.  Click **\+ Add Resource** to connect **GitHub** repositories, **Google Drive** files, or **Upload Files** from your device (or click **Skip** to start with an empty cloud environment):
    
    ![Antigravity Web Create Project dialog with Add Resource open showing Google Drive, Upload Files, and GitHub connections](/assets/image/docs/getting-started-redesign/web-create-project.webp)
    
3.  Enter a project name and click **Create**.
    
4.  _(Optional)_ Click **Set up my environment** (or run `/env-setup`) to automatically configure project packages, runtimes, and `.agents/environment.json`, or browse **Plugins** in the left sidebar to add Google Workspace and Build with Google integrations:
    
    ![Antigravity Web Customizations Marketplace showing Featured Firebase alongside Google Workspace and Build with Google plugins](/assets/image/docs/getting-started-redesign/web-plugins-marketplace.webp)
    
5.  Type your instruction in the message box, confirm your model (such as **Gemini 4 Neon**) and permissions preset, and press Enter.

### Antigravity CLI

Navigate to any codebase directory in your terminal and start a session:

1.  Create or navigate to a project directory and launch the TUI:
    
    ```bash
    mkdir agy-demo
    cd agy-demo
    agy
    ```
    
2.  Enter your first task prompt and press Enter:
    
    ```prompt
    Write a simple python script to fetch web page text
    ```
    
    The agent indexes the workspace and creates `main.py` in your workspace. Press Y when prompted to approve the file creation (in `auto` mode, workspace edits and sandboxed commands run automatically).
    
3.  Inspect diffs or review artifacts at any time:
    
    *   Run `/diff` to open the interactive diff viewer and inspect the changes made in each turn, or press Ctrl + R when notified to review generated artifacts such as implementation plans (press Esc to return to the prompt).
    *   Press Shift + Tab inside the prompt box if you want to switch between `auto`, `plan`, `default`, and `accept-edits` [execution modes](/docs/cli/modes).
4.  Execute a test command with the agent to verify the output:
    
    ```text
    Run the python script and show me the output
    ```
    
    Press Y to confirm and run `python3 main.py` (in `auto` mode, the agent runs it inside the terminal sandbox automatically). Once finished, press Ctrl + D (or type `/exit`) to close the TUI session.

### For IDEs

1.  Open your workspace folder, repository, or solution in your preferred editor.
2.  Open the Antigravity panel or agent view in your IDE (for example, click the Antigravity icon in the VS Code Activity Bar, press Ctrl + \\, Ctrl + Alt + L in Visual Studio, select **Antigravity** > **Toggle Chat** in Eclipse, or select Antigravity in JetBrains AI, Android Studio’s **Agent** tool window, Zed External Agents, or Xcode Intelligence).
3.  Enter a task prompt in the conversation panel to start an agent session that shares context and [customizations](/docs/skills) with the rest of the Antigravity ecosystem.
4.  Inspect interactive implementation plans, review granular inline diffs, and execute multi-step engineering tasks directly inside your editor.

### Antigravity SDK

1.  Create a file named `hello_agent.py` to initialize `LocalAgentConfig` and run an `Agent` session (see the [SDK quickstart](/docs/sdk/quickstart)):
    
    ```python
    import asyncio
    from google.antigravity import Agent, LocalAgentConfig
    
    
    async def main():
        config = LocalAgentConfig()
        async with Agent(config) as agent:
            response = await agent.chat(
                "Summarize README.md and highlight the main entry points."
            )
            print(await response.text())
    
    
    if __name__ == "__main__":
        asyncio.run(main())
    ```
    
2.  Run the agent script in your terminal:
    
    ```bash
    python hello_agent.py
    ```
    
3.  Configure declarative tool policies:
    
    By default, `LocalAgentConfig` applies `policy.confirm_run_command()`, which allows built-in tools except `run_command` (denied unless you pass an approval handler). Use `from google.antigravity import policy` to tighten or customize access:
    
    ```python
    from google.antigravity import LocalAgentConfig, policy
    
    config = LocalAgentConfig(
        policies=[
            policy.deny_all(),
            policy.allow("view_file"),
        ]
    )
    ```

## Shortcuts and commands

### Antigravity App

#### Navigation shortcuts

| Action | macOS | Windows / Linux | Description |
| --- | --- | --- | --- |
| **Conversation picker** | Cmd + K | Ctrl + K | Search past conversations by title or full text and switch to one |
| **File search** | Cmd + P | Ctrl + P | Search files in the current project by name and open one |
| **Commands** | Cmd + Shift + P | Ctrl + Shift + P | Search and run app commands |
| **Find** | Cmd + F | Ctrl + F | Find text in the current conversation or open file |
| **Focus input** | Cmd + L | Ctrl + L | Jump cursor focus directly into the message box |
| **New conversation** | Cmd + N | Ctrl + N | Start a fresh autonomous agent session |
| **Previous or next conversation** | Option + ↑ / ↓ | Alt + ↑ / ↓ | Move to the previous or next conversation in the sidebar |

For more about searching conversations, files, and commands, see [Search and command palette](/docs/search).

#### Core slash commands

| Command | Description |
| --- | --- |
| [`/goal`](/docs/commands/goal) | Runs the task autonomously until completion without pausing for intermediate input. |
| [`/grill-me`](/docs/commands/grill-me) | Prompts the agent to interview you about requirements before beginning implementation. |
| [`/schedule`](/docs/commands/schedule) | Runs an instruction as a one-time delayed task or recurring cron schedule. |
| [`/browser`](/docs/commands/browser) | Delegates live UI testing, screenshots, and web inspection to the [browser subagent](/docs/browser) (built-in browser on personal accounts `v2.30.0+`, or Google Chrome). |
| [`/plugin`](/docs/plugins) | Manages installed [Marketplace](/docs/marketplace) plugins or creates and configures custom plugin bundles. |

### Antigravity Mobile

#### Mobile controls and quick actions

| Control / Feature | Description |
| --- | --- |
| **Needs you** filter and alerts | Filter **Home** to runs awaiting approval or input, receive private alerts across independent **Needs you** and **Finished runs** push channels, and reply inline or pop runs into floating **Bubbles** on Android. |
| **All devices** switcher | Switch between **All devices**, cloud [Remote Agents](/docs/remote-agents/?tab=mobile), and biometric-protected [Remote Control](/docs/remote-control/?tab=mobile) desktop App, CLI, or Googlebook hosts (or tap **Connect a Computer…**). |
| `@` mentions, `/` menu, and attachments | Reference files, folders, past runs, and rules with `@`, browse commands, skills, and workflows with `/`, attach camera photos or files, or capture prompts with built-in voice dictation. |
| **Plugins** | Browse and connect Google Workspace, Build with Google, GitHub, and partner plugins with in-app OAuth for **Remote** (on personal Google Accounts) and paired Remote Control computers. |
| **Review Changes** and artifact previews | Inspect syntax-highlighted unified diffs, toggle interactive artifacts between **Preview** and **Code**, and quote or comment feedback directly into the run. |
| **Watch live** and **Take Control** | Stream active browser subagent steps live on Cloud and Remote Control, and take interactive control (for sign-ins or manual steps) on paired Remote Control hosts before handing control back. |
| Quick launch and handoff links | Open `antigravity.google.com` `/r/` and `/remote/` handoff links or scan pairing QR codes on Android and iOS (plus `antigravity://open` and `antigravity://plugin/<id>` on iOS and iPadOS); on Android, capture from the Share sheet, launcher shortcuts, **New run** and **Voice run** Quick Settings tiles, and the **Ask Antigravity** text action. |

Explore all gestures, two-pane foldable, tablet, and iPad layouts, and notification controls in [Mobile workflows](/docs/mobile/workflows/).

### Antigravity Web

#### Core web commands and controls

| Feature / Command | Description |
| --- | --- |
| [`/env-setup`](/docs/remote-agents#setup-scripts-and-env-setup) | Inspects attached repositories or files and configures `.agents/environment.json` or your cloud project setup script. |
| [`/automation`](/docs/commands/automation) | Configures a recurring scheduled automation that runs in the cloud under **Automations**. |
| [`/swarm`](/docs/swarm) | Splits a complex task across a coordinated team of parallel agents on a shared message board in the cloud environment. |
| **Plugins** | Browse and add curated Google Workspace and Build with Google integrations directly from the left sidebar. |
| **Instance switcher** | Switch between cloud **Remote Conversations** and connected local desktop App or CLI machines via [Remote Control](/docs/remote-control). |

### Antigravity CLI

#### Common CLI commands

| Command | Description |
| --- | --- |
| `agy` | Launches the interactive TUI in the current directory. |
| `agy -i "prompt"` | Launches an interactive session with an initial prompt. |
| `agy -p "prompt"` | Runs a single prompt non-interactively and prints the response. |
| `/agents` | Switches between active background subagents. |
| `/statusline` | Toggles or configures the terminal status line display. |
| `/usage` | Displays current model credit consumption and quota limits. |
| `/exit` | Closes the TUI and restores your original shell session. |

#### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl + R | Open the **Artifact Review** screen to inspect plans and diffs |
| Tab | Inspect file diffs and tool execution details |
| Ctrl + C | Interrupt current agent generation |
| Ctrl + O | Expand or collapse active tool execution pill |
| Ctrl + D | Exit the active Antigravity CLI session |
| Esc | Exit diff inspector or close active overlay |

### For IDEs

#### Editor commands and shortcuts

| IDE | Shortcut / Command | Action |
| --- | --- | --- |
| **VS Code** | Cmd + Shift + X / Ctrl + Shift + X | Open Extensions sidebar to install or manage **Google Antigravity** |
| **Visual Studio** | Ctrl + \\, Ctrl + Alt + L | Open the Antigravity tool window |
| **Zed** | Cmd + Shift + P / Ctrl + Shift + P → `agent: open settings` | Open Agent settings to configure **External Agents** |
| **JetBrains** | **JetBrains AI** > **Settings** > **Agents** | Install or configure the **Antigravity** agent |
| **Android Studio** | **Agent** tool window | Select **Google Antigravity** from the agent picker |
| **Xcode** | Cmd + , → **Intelligence** | Manage and authenticate **Antigravity** in Xcode Settings |
| **Eclipse** | Cmd + Option + E / Ctrl + Alt + K | Toggle the **Antigravity** chat view |

#### Authentication configuration

Sign in directly from your editor’s Antigravity panel or AI agent settings using a personal Google Account, [Google Workspace or Gemini Team plan account](/docs/workspace#sign-in-with-a-workspace-account), or **Gemini Enterprise** credentials. For editor-specific setup and business sign-in steps, see [Authentication and licensing](/docs/ide/extensions#authentication-and-licensing) and [Enterprise authentication](/docs/business/authentication).

### Antigravity SDK

#### Common SDK methods and configuration

| Method / Configuration | Description |
| --- | --- |
| `await agent.chat(prompt)` | Starts a turn and returns a streamable `ChatResponse` (`async for token in response` or `await response.text()`). |
| `LocalAgentConfig(model=..., workspaces=...)` | Configures the target model (`str` or `ModelTarget`) and workspace directories (defaults to the current directory). |
| `LocalAgentConfig(policies=...)` | Sets declarative tool policies with `google.antigravity.policy` (defaults to `policy.confirm_run_command()`). |
| `LocalAgentConfig(system_instructions=...)` | Sets a plain string, `TemplatedSystemInstructions`, or `CustomSystemInstructions` persona. |
| `LocalAgentConfig(vertex=True, ...)` | Connects to the Gemini Platform API using `api_key` (Express Mode) or `project` and `location` (Standard Mode with ADC). |
| `LiteRTAgentConfig` / `LocalOpenAIAgentConfig` | Runs agents offline with on-device `.litertlm` checkpoints or local OpenAI-compatible servers. |

Continue with the [SDK quickstart](/docs/sdk/quickstart), [authentication](/docs/sdk/authentication), [models and configuration](/docs/sdk/models), and the [API reference](/docs/sdk/reference).

## Additional resources

### Antigravity App

[

Learn

Learn with Antigravity

AI engineering fundamentals and hands-on build guides with runnable prompts.

](/docs/learn/)[

Core

Features guide

Autonomous subagents, visual artifacts, and tool integrations.

](/docs/features/)[

Security

Permissions

Local security boundaries, sandboxing, and execution gates.

](/docs/permissions/)[

Models

Choose a model

Reasoning effort levels, thinking budgets, and supported frontier models.

](/docs/models/)

### Antigravity Mobile

[

Mobile

Mobile overview

Explore supported Android, iOS, and iPadOS devices, form factors, and mobile capabilities.

](/docs/mobile/overview/)[

Workflow

Mobile workflows

Triage approvals, review diffs and live previews, connect plugins, and steer browser runs.

](/docs/mobile/workflows/)[

Cloud

Remote Agents

Launch isolated cloud runs with connected GitHub repositories, live previews, and existing cloud projects.

](/docs/remote-agents/?tab=mobile)[

Remote

Remote Control

Pair desktop App, CLI, and Googlebook machines with biometric protection and instant handoff.

](/docs/remote-control/?tab=mobile)

### Antigravity Web

[

Cloud

Remote Agents

Run cloud agent sessions with GitHub repos, Google Drive files, and live previews.

](/docs/remote-agents/)[

Remote

Remote Control

Connect from desktop or mobile browsers to active local App and CLI sessions.

](/docs/remote-control/)[

Plugins

Plugin Marketplace

Add Google Workspace and Build with Google integrations inside Antigravity Web.

](/docs/marketplace/)[

Models

Choose a model

Compare Gemini 4 models, reasoning levels, and plan availability.

](/docs/models/)

### Antigravity CLI

[

Learn

Learn with Antigravity

Prompting, context hygiene, and hands-on build guides you can run in the CLI.

](/docs/learn/)[

Workflow

Best practices

Verification loops, rule files, and session checkpoints.

](/docs/cli/best-practices/)[

Debug

CLI troubleshooting

Path resolution, keyring authentication, and SSH forwarding.

](/docs/cli/troubleshooting/)[

Reference

CLI reference

Catalog of commands, keybindings, and JSON schemas.

](/docs/cli/reference/)

### For IDEs

[

Extensions

IDE extensions overview

Supported editors, unified authentication, and enterprise licensing across IDEs.

](/docs/ide/extensions/)[

VS Code

Visual Studio Code

Install from the VS Code Marketplace and configure your local workspace.

](/docs/ide/extensions/vscode/)[

JetBrains

IntelliJ-based IDEs

Set up the Antigravity agent in IntelliJ IDEA, PyCharm, WebStorm, GoLand, and Rider.

](/docs/ide/extensions/jetbrains/)[

Enterprise

Enterprise governance

Configure Gemini Enterprise sign-in, IAM policies, and VPC Service Controls.

](/docs/enterprise/)

### Antigravity SDK

[

Start here

SDK quickstart

Install google-antigravity and run your first single-turn, streaming, or interactive agent.

](/docs/sdk/quickstart/)[

Auth

Authentication

Configure Gemini API keys, Gemini Enterprise Express and Standard modes, or offline execution.

](/docs/sdk/authentication/)[

Configuration

Models and configuration

Select models, endpoints, thinking levels, service tiers, and LocalAgentConfig options.

](/docs/sdk/models/)[

Reference

API reference

Look up exported classes, configuration types, tools, policies, hooks, triggers, and errors.

](/docs/sdk/reference/)

## Explore by use case

Jump from setup into end-to-end engineering, research, and team workflows across Antigravity App, CLI, IDE, and SDK.

[All 21 use cases→](/use-cases/)

*   *   App
    *   CLI
    *   IDE
    
    ### Frontend and live browser QA
    
    Build responsive UIs, then have the browser subagent click through flows, capture screenshots, and report console errors.
    
    Uses
    
    *   Browser subagent
    
    [View use case→](/use-cases/frontend/)[Browser use guide](/docs/browser/)
    
*   *   App
    *   CLI
    *   IDE
    *   SDK
    
    ### Full-stack and implementation plans
    
    Coordinate multi-file backend and frontend changes with reviewable implementation plans and inline diff reviews.
    
    Uses
    
    *   Implementation plan
    
    [View use case→](/use-cases/fullstack/)[Implementation plan guide](/docs/implementation-plan/)
    
*   *   App
    *   CLI
    *   SDK
    
    ### Legacy migrations and agent swarms
    
    Split framework upgrades and multi-module refactors across named swarm workers, with a verifier that runs your tests.
    
    Uses
    
    *   /swarm
    
    [View use case→](/use-cases/legacy-migrations/)[Swarm guide](/docs/swarm/)
    
*   *   App
    *   CLI
    *   IDE
    
    ### Automated testing and sandboxing
    
    Run test suites in an OS-level terminal sandbox that keeps agent commands away from your sensitive files.
    
    Uses
    
    *   Terminal sandbox
    *   /goal
    
    [View use case→](/use-cases/automated-testing/)[Terminal sandbox guide](/docs/sandbox/)
    
*   *   App
    *   CLI
    *   SDK
    
    ### Data pipelines and SQL engineering
    
    Write BigQuery SQL and dbt transformations with the Data Agent Kit bundle, then analyze results in Jupyter notebooks.
    
    Uses
    
    *   Notebooks
    *   MCP
    
    [View use case→](/use-cases/data-pipelines/)[Build with Google guide](/docs/build-with-google/)
    
*   *   App
    *   CLI
    *   IDE
    *   SDK
    
    ### Enterprise governance and team workflows
    
    Roll out across teams with a Gemini Enterprise license, centralized admin controls, and VPC Service Controls on Google Cloud.
    
    Uses
    
    *   Google Cloud
    
    [View use case→](/business/)[Enterprise guide](/docs/enterprise/)