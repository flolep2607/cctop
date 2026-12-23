# Antigravity features

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web

The Antigravity App, Antigravity Mobile, and Antigravity CLI run on the same agent harness, so core capabilities carry across surfaces. This page starts with shared features across surfaces, then covers features specific to the [Antigravity App](#antigravity-app-features), [Antigravity Mobile](#antigravity-mobile-features), and [Antigravity CLI](#antigravity-cli-features).

## Shared features across surfaces

Where a feature works differently across the App, Mobile, and CLI, select your surface in the tabs. Your choice applies to every tab on this page and is remembered across the docs.

### Projects

Agents work in **projects**, which define the folders an agent can access and the settings and permissions it uses.

### Antigravity App

*   **Worktree support**: Projects natively support Git worktrees, allowing agents to operate in isolated background folders.
*   **Scoped settings**: Settings are scoped, allowing you to have different security settings per project. This means you can have a more permissive setting for a trusted project and a more restrictive security setting for an untrusted folder. For the available presets, refer to [Permission presets](/docs/permissions#permission-presets).
*   **Scoped permissions**: Attach permission grants to projects to control what the agents are allowed to access. Permissions manually granted during a conversation can persist, allowing the agent to learn trusted actions over time.
*   **Multi-folder access**: You can configure a project to work in multiple folders, allowing agents to operate across different codebases within the same conversation.

### Antigravity Mobile

*   **Remote projects and standalone runs**: Select **Remote** in the composer to create a project from a connected GitHub repository (**From GitHub repo…**, on personal Google Accounts), launch a standalone cloud run without a project (**No project**, or **Empty project** in Android’s project picker), or continue an existing remote project.
*   **Remote Control repositories, folders, and worktrees**: Connect to a paired desktop, Googlebook, or CLI computer to pick a local repository and branch, select **Clone from GitHub…** or **Open Folder…** (including **New Folder**), or create an isolated Git worktree.
*   **Inherited project settings**: Per-project permissions and multi-folder layouts configured in the desktop App apply automatically over Remote Control, and you can adjust the permission preset per conversation.

### Antigravity CLI

*   **Default project**: Conversations run in the `default-cli-project` unless you start the CLI with `--project=<project_id>` or `--new-project`.
*   **Resumed conversations**: When you resume a conversation with `/resume` or `--conversation`, the CLI uses that conversation’s project.
*   **Fork a conversation**: Run [`/fork <project_id>`](/docs/fork?tab=cli) to continue a copy of the current conversation in another project.

[Learn more about projects](/docs/projects).

### Secure by default

By default, agents ask before sensitive actions and limit their file access to your project’s folders. The details differ by surface:

### Antigravity App

*   **Interactive approvals**: By default, commands run inside the isolated [Terminal sandbox](/docs/sandbox) without prompting, and agents request your explicit permission before running terminal commands outside it. Under the **Auto** preset, commands outside the sandbox are evaluated automatically so safe, reversible commands proceed while risky or irreversible actions ask for your approval. With the [previous permission settings](/docs/agent-settings#previous-permission-settings), agents ask before running any terminal command.
    
*   **Bounded access**: By default, your agent can only read and write within the provided folders of a project. If you broaden your permission settings (for example, by choosing the **Turbo** preset), the agent has read and write access over your full machine.
    
*   **Workspace trust**: Unfamiliar local repositories open in Restricted Mode, blocking repository-defined MCP servers, hooks, custom agents, Python workflows, executable plugin components, and workspace environment variables until you explicitly trust every folder in the project.

### Antigravity Mobile

*   **Interactive approval cards**: Review and approve terminal commands, file access, tool invocations, and external browser URLs with clear scopes—**Allow** (or **Allow once**), **Allow for this conversation**, or **Always allow** (with explicit confirmation before saving a rule).
*   **Private lock-screen notifications**: Separate **Needs you** and **Finished runs** push channels redact sensitive details on locked screens until you unlock your device.

### Antigravity CLI

*   **Interactive approvals**: The default `request-review` permission asks before the agent writes files, runs shell commands, or uses web tools, unless one of your allow rules matches. In [`auto` mode](/docs/cli/modes), the CLI approves workspace file edits, allows reading files outside your workspace (`v1.5.14+`), runs shell commands inside the [terminal sandbox](/docs/sandbox), and evaluates commands outside the sandbox so only risky or irreversible actions ask for your approval.
*   **Terminal sandbox**: The [terminal sandbox](/docs/sandbox) is off by default. Turn it on with `enableTerminalSandbox` in `settings.json` or the `--sandbox` flag. `auto` mode turns it on automatically.
*   **Files outside your workspace**: In `auto` mode (`v1.5.14+`), the agent can read files outside your workspace folders without prompting (subject to your `ask` and `deny` rules, protected configuration files, and organization policies), and asks before creating or editing files outside your workspace. In other modes, the agent asks before reading or editing files outside your workspace unless you turn on `allowNonWorkspaceAccess`.

[Learn more about permissions](/docs/permissions), [the terminal sandbox](/docs/sandbox), and [workspace trust](/docs/workspace-trust).

### Orchestrator

Select **Orchestrator** in the model selector (or `/model` in the CLI) to combine a larger planner model with a faster executor model for higher quality, faster turnaround, and lower token usage:

*   **How it works**: The planner explores the codebase, writes the plan, and reviews progress, while the executor (**Gemini Helium** by default, falling back to **Gemini Hydrogen**) runs searches, edits, builds, and tests—returning control to the planner whenever the plan needs repair.
*   **Customize roles**: In local sessions on supported builds, set default **Orchestrator Model** and **Executor Model** roles in **Settings** > **Models** > **Orchestrator Settings** (or the composer **Orchestrator** submenu) in the App, or on the **Orchestrator** row in `/model` in the CLI.
*   **Availability**: Included on Google AI Ultra, Google AI Pro (paid plans, or trials with eligible premium devices), [Gemini Team plans](/docs/teams), [Google Workspace pay-as-you-go](/docs/workspace), and [Gemini Enterprise](/docs/business/models#supported-models-in-gemini-enterprise).

[Learn more about Orchestrator](/docs/models#orchestrator).

### Subagents

The main agent can delegate work, such as research, builds, or test runs, to subagents. Each subagent starts with a clean context and runs in its own conversation, in parallel with your main conversation.

### Antigravity App

In the side panel’s **Overview**, open **Subagents** and select a subagent to follow its conversation.

### Antigravity Mobile

Track active child agents from the status pill above the composer, open **Subagents** from the conversation overflow menu to browse **Active** and **Previous** subagents, tap any inline subagent card to inspect its read-only transcript, or tap **Stop** to interrupt a subagent from your phone, foldable, tablet, or iPad.

### Antigravity CLI

*   **Monitor and approve**: Open the `/agents` panel to monitor subagents and approve their requests.
*   **Jump to approvals**: Press Alt + J to jump to the next subagent that’s waiting for approval.
*   **Approve in place**: Press Ctrl + K to approve a pending request without leaving the main conversation.

[Learn more about subagents](/docs/subagents).

### Dynamic Workflows

Run `/run-workflow <task>` to have the agent write a short Python script that orchestrates many agents, such as one reviewer per changed file or a test-then-fix pipeline. You approve the script, follow its phases and agents live, and can save the script to run it again later.

[Learn more about Dynamic Workflows](/docs/dynamic-workflows).

### Browser subagent

Let the `browser` subagent open pages, click through flows, inspect console and network errors, take screenshots, and verify visual fixes before completing a task:

### Antigravity App

*   **Built-in browser automation** (`v2.30.0+`, personal Google Accounts): Ask in plain language or run [`/browser`](/docs/commands/browser) to launch browser subagents directly inside the built-in browser—no Chrome install or setup required.
*   **Parallel tabs and live handoff**: Run multiple `browser` subagents simultaneously in isolated tabs with an animated live cursor, zero focus theft, a one-click **Stop** takeover button, and pause-and-resume sign-in handoff.
*   **Chrome DevTools on business and enterprise accounts**: Run [`/browser`](/docs/commands/browser) to drive your local Google Chrome (`v144+`) through Chrome DevTools MCP.

### Antigravity Mobile

*   **Live browser streaming**: Tap **Watch live** on a running `browser` subagent card to watch frames in real time on both Remote Agents (view-only) and paired Remote Control desktops.
*   **Interactive takeover on Remote Control**: Tap **Take control** / **Hand back** (Android) or **Take Control** / **Hand Back** (iOS and iPadOS) to tap, scroll, navigate, or sign in on your paired workstation’s browser and return control when ready.

### Antigravity CLI

*   **On-demand via `/browser`**: Run [`/browser`](/docs/commands/browser) to drive local Google Chrome (`v144+`) through Chrome DevTools MCP in an isolated subagent context.
*   **DevTools profiling and recordings**: Capture screenshots, console and network logs, performance traces, Lighthouse audits, and optional MP4 session recordings.

[Learn more about browser use](/docs/browser).

### Slash commands

Type `/` in the App’s message box or the CLI’s prompt box to run commands such as [`/plan`](/docs/plan), [`/grill-me`](/docs/commands/grill-me), [`/goal`](/docs/commands/goal), [`/boost`](/docs/boost), [`/schedule`](/docs/commands/schedule), [`/swarm`](/docs/swarm), and [`/teamwork`](/docs/teamwork). Some commands are available on only one surface, and `/boost` and `/teamwork` require a paid plan.

[Browse all slash commands](/docs/slash-commands).

### Mentions and quoting

Point the agent at the right context so it doesn’t have to search for it.

### Antigravity App

Type `@` in the message box to mention files, folders, rules, and past conversations, or select text in a response, file, diff, or artifact and click **Quote** to add it to your next message.

### Antigravity Mobile

Select any passage in an agent response and tap **Quote** to stage it above your composer, or type `@` on both Android and iOS to mention files, past conversations, and rules.

### Antigravity CLI

Type `@` in the prompt box to mention files and directories, or start your prompt with `@` and a subagent’s name to send that subagent a message.

[Learn more about mentions and quoting](/docs/at-mentions).

### Voice transcription

Antigravity features built-in live voice transcription, allowing you to prompt agents and leave feedback using natural speech.

### Antigravity App

*   **Start or stop**: Click the microphone button next to the message box to start recording, and click it again to stop. You can also press Ctrl + M to start recording, and press it again to stop.
*   **Live view**: As you speak, your words are transcribed in real time directly into the message box.
*   **Conversational awareness**: Antigravity gives the speech recognizer your recent conversation and the text around your cursor, so project-specific terms are more likely to come through correctly.
*   **Where it works**: Use voice in the message box to start conversations and send prompt updates, and in artifact comments to leave precise, inline feedback on plans, code diffs, and deliverables.
*   **Talk with the agent**: To have a spoken, two-way conversation with the agent instead of dictating, use [voice mode](/docs/voice-mode).

### Antigravity Mobile

*   **Built-in composer dictation**: Tap the microphone button in the composer on both **Android** and **iOS / iPadOS** to dictate prompts directly into a run.
*   **Android quick capture**: Add the **Voice run** Quick Settings tile on Android to start a dictated run from anywhere.
*   **Two-way Voice mode**: Real-time Gemini Live voice mode is not supported on mobile.

### Antigravity CLI

*   **Talk with the agent**: Run `/voice live` or press F6 to start [voice mode](/docs/voice-mode), a spoken, two-way conversation with the agent.
*   **Start dictation**: Run `/voice dictate` or `/record`, or press F5. Your words appear in the prompt box, where you can edit them before you send.
*   **Dictate over SSH**: When the CLI runs on a remote machine, run `agy mic-serve` on your local machine to stream your microphone to it.
*   **Availability**: Voice dictation in the CLI isn’t currently available for business or enterprise accounts.

[Learn more about voice dictation in the CLI](/docs/cli/commands/voice).

### Remote Control

Remote Control allows you to drive and monitor your Antigravity App sessions and Antigravity CLI instances across multiple machines from any web browser:

*   **Work from any device**: Start long-running agent work on your workstation, and then monitor it or approve actions from a phone or laptop.
*   **Keep your local setup**: Agents keep full access to your workstation’s files, toolchains, credentials, and Git worktrees, without a separate environment.
*   **Get notified**: Receive browser push notifications when tasks complete or when your input is needed.

To turn on Remote Control:

### Antigravity App

In **Settings**, open **Environments** (under **System**) and turn on **Enable Remote Control**. You can then enter a **Device name** to identify the computer and scan the QR code or click **copy link** (or click **Pair a new device** on supported work accounts).

### Antigravity Mobile

Sign in with the same [eligible Google Account](/docs/mobile/overview/#eligibility), scan your host QR code with the built-in in-app QR scanner or open a `/r/` link, or pick any online workstation (**Connected · Direct** or **Connected · Relayed**) from the **Devices** sheet to steer local repositories, branches, and Git worktrees over encrypted WebRTC.

### Antigravity CLI

*   **Current session**: Run `/remote-control` to turn on Remote Control for the active terminal session, and `/remote-control off` to turn it off.
*   **New session**: Start the CLI with the `--remote-control` flag.
*   **Always-on machine**: Run `agy remote-control start` to keep a headless CLI instance available in the background.

[Learn more about Remote Control](/docs/remote-control).

### Remote Agents

Remote Agents run your agent sessions and tools in an isolated, Google-managed remote environment so tasks continue executing even when your local machine is asleep or offline:

*   **Workspaces and resources**: Connect projects to GitHub repositories, Google Drive files, and uploaded files, and connect [Marketplace plugins](/docs/marketplace) such as GitHub, Google Workspace apps, and partner integrations.
*   **Repeatable environments, credentials, and skills**: Configure setup scripts via `/env-setup` (`.agents/environment.json` or **Project Settings** > **Environment**), store global or per-project **Network secrets** and **Environment variables**, and use repository rules (`AGENTS.md` / `GEMINI.md`), `.agents/skills`, and uploaded personal skills.
*   **Source control, terminal, previews, browser, and automations**: Stage, commit, and push Git changes, open an interactive terminal, inspect live app and interactive HTML previews, run browser automation, schedule recurring automations, and coordinate parallel `/swarm` teams.
*   **Access from anywhere**: Start and monitor remote conversations from the Antigravity App, the Antigravity CLI, or any desktop or mobile browser at [antigravity.google.com](https://antigravity.google.com).
*   **Availability**: Available on all personal Google Account plans (Free, Google AI Plus, Google AI Pro, and Google AI Ultra), and on eligible [Gemini Team plans](/docs/teams) and [Google Workspace pay-as-you-go](/docs/workspace#pay-as-you-go-eligibility) when enabled by an administrator (off by default; not available on **Gemini Enterprise**). Cloud scheduled Automations require Google AI Pro, Google AI Ultra, or an eligible work plan. See [Remote Agents availability](/docs/remote-agents#availability) for exclusions and minimum client versions.

To start a remote conversation:

### Antigravity App

In the left sidebar, click the new-project button next to **Projects** to create a remote project, or open [antigravity.google.com](https://antigravity.google.com) in any browser.

### Antigravity Mobile

Select **Remote** in the **Devices** sheet on any [eligible account](/docs/mobile/overview/#eligibility), pick a connected GitHub repository and branch (on personal Google Accounts)—or start a standalone cloud run—and follow progress with private push notifications.

### Antigravity CLI

Start the CLI with `agy --remote-agent`. Add `--project` to open a specific project, and run `/projects` to create projects and attach resources.

[Learn more about Remote Agents](/docs/remote-agents).

### Deploy and host apps

Build, deploy, and host live full-stack web apps on Google Cloud Run directly from [Remote Agents](/docs/remote-agents) across the **Antigravity App** (**Remote** mode), the web ([antigravity.google.com](https://antigravity.google.com)), [Antigravity Mobile](/docs/mobile/overview), and Antigravity CLI (personal Google Accounts on **Google AI Pro** and **Google AI Ultra** plans). Host up to **10 no-cost live apps** on an eligible Google Cloud Starter Tier project (or deploy to any standard billed Google Cloud project), map `.cloud.run` domains, wire up Cloud Firestore and Firebase Auth Google Sign-In, and manage live deployments from the **Apps** sidecar.

[Learn more about deploying and hosting apps](/docs/apps).

### Skills, rules, and MCP servers

Extend what the agent knows and can do. These customizations work in both the App and the CLI:

*   **[Skills](/docs/skills)**: Give the agent folders of instructions, each with a `SKILL.md` file, that it follows when working on specific tasks.
*   **[Rules](/docs/rules)**: Set persistent instructions, coding standards, and architectural constraints that apply to every conversation.
*   **[MCP servers](/docs/mcp)**: Connect the agent to local developer tools, databases, and remote APIs through the Model Context Protocol.
*   **[MCP Apps](/docs/mcp-apps)**: Extend MCP tools with interactive HTML views in the Antigravity App while running the same tools as plain-text MCP tools in the Antigravity CLI.

### JSON hooks

JSON hooks allow you to execute custom local shell scripts at critical stages of an Antigravity agent’s execution cycle. You can intercept and control the agent’s behavior before tool calls, after model responses, or at loop stopping conditions—configured globally or per workspace using simple JSON files.

[Learn more about hooks](/docs/hooks).

### Plugins

Plugins are namespaced bundles that can contain skills, agents, rules, MCP servers, and hooks as a single deployable unit.

### Antigravity App

In the left sidebar, click **Plugins**, and then open the **Marketplace** tab to browse and install plugins. Plugins that you install in the App also appear in the CLI.

### Antigravity Mobile

Open **Settings > Manage plugins** (Android) or **Settings > Plugins** (iOS and iPadOS) to browse and manage plugins for **Remote** (**Remote plugins** / **Remote Plugins**; OAuth Marketplace plugins require a personal Google Account, and **Google Cloud: Antigravity Apps** requires Google AI Pro or Google AI Ultra) or any paired Remote Control computer, check **Connected**, **Installed**, and **Needs reconnect** status, toggle installed plugins on or off, and complete OAuth or credential sign-in in-app.

### Antigravity CLI

*   **Plugin manager**: Run `/plugin` to open the plugin manager, and press Tab to switch between the **Installed** and **Discover** tabs.
*   **From your shell**: Run `agy plugin install <plugin-name>` to install a plugin, and use `agy plugin list`, `enable`, `disable`, and `uninstall` to manage your plugins.

[Learn more about plugins](/docs/plugins) and [the Marketplace](/docs/marketplace).

## Antigravity App features

These features are specific to the Antigravity App.

### Knowledge Work and interface layouts

With a personal Google Account, switch between the **Knowledge Work** layout (focused on conversation, documents, artifacts, and folder outputs) and the **Software Engineering** layout (with Git worktrees, change review, terminals, and subagent cards) in **Settings** > **General** > **Interface Layout** (`v2.30.0+`). Both interface layouts share the same agent, models, permissions, skills, MCP servers, and plugins.

Follow [Getting started with Knowledge Work](/docs/learn/knowledge-work) for a Day-1 walkthrough, or see [Interface layout settings](/docs/settings#interface-layout) for the full panel comparison.

### Conversations outside of projects

Start quick, one-off conversations outside of any project. These sessions run in a local scratch folder. They have their own settings and permissions in addition to inheriting from global permissions.

### Connect over SSH

Open a remote 64-bit Linux machine in a dedicated **`(SSH: <host>)`** window over OpenSSH (`v2.33.0+`):

*   **Automatic setup**: Click **Create New Project** (**+**) next to **Projects** and select **SSH Host…**, or run **Connect to SSH Host…** from the command palette. Antigravity installs its remote server automatically using your `~/.ssh/config`, keys, and `ProxyJump` hosts.
*   **Remote execution**: Projects, Git worktrees, agents, terminals, the [terminal sandbox](/docs/sandbox), and `~/.gemini/` customizations run on the host.
*   **Persistent agents**: Closing the window disconnects SSH while keeping running agents active until you reconnect or run **Stop SSH Server…**.

[Learn more about connecting over SSH](/docs/ssh).

### Search and command palette

Press Cmd + K (macOS) or Ctrl + K (Windows and Linux) to search past conversations by title, project, and full text, including your prompts and the agent’s responses. The same command palette also finds files in your project, runs app commands, and starts a conversation in another project.

[Learn more about search and the command palette](/docs/search).

### Left sidebar and conversation navigation

Organize active work across projects and move quickly through long conversations:

*   **Left sidebar**: Groups conversations by status, supports pinning workspaces and conversations, and includes an inline **Plugins** section. Open **Customize Sidebar** to configure **Auto Pin**, sorting, activity filters, and optional badges such as **Pull Requests**. To reorder a focused sidebar row, press Option + Shift + ↑ / ↓ on macOS or Alt + Shift + ↑ / ↓ on Windows and Linux.
*   **Conversation navigator**: In multi-turn conversations, a navigator rail displays turn groups with AI-generated chapter titles so you can jump between sections. When you scroll down, click **Scroll to Top** to return to the start of the thread.
*   **Conversation-only revert**: When reverting to an earlier turn, choose to revert only the conversation history while keeping your workspace file edits intact.
*   **Prompt deep links**: Open the app with a pre-filled prompt using `antigravity://open?prompt=<text>`.

### Side panel and Overview panel

Open artifacts, files, diffs, terminals, subagent conversations, and web pages as tabs in the side panel, next to your conversation. The **Overview** panel at the top right of each conversation lists the changes, artifacts, subagents, pull requests, and links that the conversation produced, so you can open any of them in one click. Maximize the side panel to work full-width with a floating composer pill at the bottom, or use **Split view** (**Split Right** or **Split Down**) to work in two conversations side by side.

[Learn more about the side panel and the Overview panel](/docs/side-panel).

### MCP Apps

Plugins and MCP servers can attach interactive HTML views to MCP tools using the open MCP Apps extension (SEP-1865). Views render inline in chat, in the side panel beside your conversation, full-page from the left sidebar, or as custom file viewers and editors for specific file extensions, while running inside an isolated iframe with a strict Content Security Policy.

[Learn more about MCP Apps](/docs/mcp-apps).

### Voice mode

Talk with the agent out loud, and hear it answer in real time. With voice mode in Antigravity, enabled by **Gemini Live**, click **Start Voice mode** in an empty message box to start a spoken conversation in which you can do the following:

*   **Give and steer tasks**: Ask for work, add details or corrections while the agent works, or tell it to stop.
*   **Answer by voice**: Allow or deny permission prompts and answer the agent’s questions without clicking. Destructive actions still need a click on screen.
*   **Hear progress when you want it**: The agent works quietly by default. Ask it to keep you posted, and how often.

[Learn more about voice mode](/docs/voice-mode).

### Automations

Automations (previously called scheduled tasks) let you plan ahead with your projects by sending messages to your agents on a schedule, even while you’re away. Open them from **Automations** in the left sidebar:

*   **Repeatable**: Set up time-based triggers to start conversations periodically.
*   **Model tier**: Each automation runs on the model tier you choose: Flash Lite, Flash (the default), or Pro.
*   **Approximate timing**: Runs start close to their scheduled time rather than on the exact minute. Antigravity spreads them out by up to 10% of the interval, and by no more than 15 minutes.
*   **Run on demand**: Run an automation right away with **Run Now** from its menu, or select **Create with Prompt** to have the agent walk you through setting up a new one.

For a timer or recurring check inside a single conversation, in either the App or the CLI, use the [`/schedule` command](/docs/commands/schedule).

### Built-in browser

Use the built-in browser to check your running app or read documentation in the side panel, next to your conversation, and to point the agent to exactly what you see on a page.

![The Antigravity App with a conversation on the left, where the agent summarizes the Gemini 4 Argon announcement and links to it, and the built-in browser in the side panel on the right showing that blog post on antigravity.google with its hero image](/assets/image/docs/browser/built-in-browser.png)

*   **Open pages and links**: Click any link in chat to open it in the built-in browser, or click **+** > **Browser** in the side panel (include `http://` for local HTTP servers such as `http://localhost:3000`).
*   **Navigate, capture, and manage cookies**: Use **Back**, **Forward**, **Reload**, **Downloads**, **Add screenshot to conversation**, or **Open in external browser** in the toolbar. Right-click images to **Save Image**, or click the address-bar security icon to inspect certificates and clear site cookies (`v2.30.0+`).
*   **Separate sign-in profile**: Cookies and sign-ins are stored per Antigravity account, separate from Chrome. Configure defaults and actuation rules in **Settings** > **Browser** (`v2.30.0+`).

| Action (`v2.30.0+`) | macOS | Windows and Linux |
| --- | --- | --- |
| Open link in background tab | Cmd + click (or middle-click) | Ctrl + click (or middle-click) |
| Open link in foreground tab | Cmd + Shift + click | Ctrl + Shift + click |
| Open link in external browser | Shift + click | Shift + click |
| New blank browser tab | Cmd + T | Ctrl + T |
| Find in page | Cmd + F | Ctrl + F |
| Comment / Quote selected text | C / Cmd + L | C / Ctrl + L |

On personal Google Accounts (`v2.30.0+`), the agent can also drive the built-in browser directly across single or parallel tabs—ask in plain language or run [`/browser`](/docs/commands/browser). On business and enterprise accounts, `/browser` connects to Google Chrome. [Learn more about browser use](/docs/browser).

### PDF viewer

PDF files open in the side panel, so you can read a spec or paper next to your conversation and point the agent to specific passages. To open a PDF from your project, click it in an agent response, or click **+** in the side panel, choose **Open File**, and search for the PDF. Links to PDFs on the web open in the built-in browser.

![A Bookmarks API guide PDF open in the side panel of the Antigravity App, with a toolbar at the bottom for page thumbnails, page navigation, zoom, and fit mode](/assets/image/docs/pdf/pdf-viewer.png)

*   **Navigate**: Use the toolbar at the bottom of the PDF to show page thumbnails, change pages, zoom, and fit the page or the width. To search the PDF, download it, or copy its path, use the **More actions** menu at the top.
*   **Comment or quote**: Select text and click **Comment** (C) or **Quote** (Cmd + L on macOS, Ctrl + L on Windows and Linux), the same as on a web page.

### Jupyter notebooks

Open `.ipynb` files in the side panel to view rendered Markdown cells, syntax-highlighted code cells with execution counts, and inline text, image, and error outputs. Use the **Preview** / **Raw** toggle in the header to inspect the underlying JSON, or add inline comments on cells to send feedback to the agent.

[Learn more about Jupyter notebooks](/docs/jupyter-notebooks).

### Integrated terminal

Open a terminal in the side panel: click **+** and choose **Terminal**. To show or hide the terminal at any time, press Cmd + J (macOS) or Ctrl + J (Windows and Linux).

### Version control system (VCS) panel

The Antigravity App provides a Git-native **Review** pane for the changes in your project. Open it from any conversation by clicking **Review** () in the **Overview** panel, and then perform the following actions:

*   **Compare views**:
    *   **Uncommitted**: View all staged and unstaged working tree changes.
    *   **Branch**: Review all changes made on the current branch.
    *   **Agent Edits**: Inspect the files that the agent modified in the conversation.
*   **File actions**: Stage, unstage, or discard unstaged changes per file.
*   **Repo actions**:
    *   **Commit**: Create local commits, with a generated commit message if you leave the message empty.
    *   **Amend**: Add changes to the latest commit.
    *   **Push**: Send branch commits to a remote repository.
*   **Feedback**: Comment on lines in a diff to send feedback to the agent.

[Learn more about reviewing changes](/docs/review-changes).

## Antigravity Mobile features

These features are tailored to native **Android 14+**, **iOS 26+**, and **iPadOS 26+** devices.

### Live agent dashboard and push triage

Open straight to a live dashboard grouped by **Status** (**Pinned**, **Unread**, **Running**, **Idle**) or **Project** with a badged **View options** menu (**Needs you** and **Archived** filters), device scoping (**All devices**, **Remote**, or a paired workstation), and separate **Needs you** and **Finished runs** push notification channels that redact sensitive code on locked screens.

### Adaptive foldable, tablet, iPhone Duo, and iPad split view

On unfolded Android foldables (`600dp+`, such as Pixel Fold), Android tablets, unfolded iPhone Duo, and iPad, Antigravity Mobile expands into a two-pane inspector so you can follow active turns on the left while reviewing unified **Review Changes** diffs, interactive artifact previews, inline PDFs, or HTML embeds on the right.

### Android

![Antigravity Mobile running side by side on Android across Pixel 11 Pro and unfolded Pixel 11 Pro Fold in two-pane split view](/assets/image/product/antigravity-mobile/form-factors-android.jpg)

### iOS and iPadOS

![Antigravity Mobile running side by side on iOS and iPadOS across iPhone 18 Pro, unfolded iPhone Duo, and landscape iPad Pro](/assets/image/product/antigravity-mobile/form-factors-ios.jpg)

### Live browser streaming and `localhost` previews

Watch `browser` subagents run live inside mobile (with interactive **Take control** / **Hand back** on paired Remote Control desktops) and tap `http://localhost:<port>` links started by an agent to inspect an isolated in-app preview.

### Native Android and iOS integrations

*   **Android**: Inline notification **Reply**, floating **Android Bubbles**, **New run** and **Voice run** Quick Settings tiles, launcher shortcuts, OS Share sheet and **Ask Antigravity** text selection, and built-in composer voice dictation.
*   **iOS and iPadOS**: Two-channel push alerts (**Needs you** and **Finished runs**) with lock-screen redaction, Universal Links (`/r/`, `/remote/`) and `antigravity://` deep links, built-in composer voice dictation, and inline PDFKit and video viewers.

[Explore Antigravity Mobile overview](/docs/mobile/overview) and [Mobile workflows and UI](/docs/mobile/workflows).

## Antigravity CLI features

These features are specific to the Antigravity CLI.

### Terminal UI and commands

Run `agy` to work with the agent in an interactive terminal UI. Besides the shared slash commands, the CLI has commands for managing your session, such as `/resume`, `/rewind`, `/model`, `/context`, `/tasks`, and `/usage`.

*   **Keyboard shortcuts**: Customize shortcuts with `/keybindings`, or edit prompts with modal Vim keybindings in [Vim editor mode](/docs/cli/vim-editor-mode).
*   **Execution modes**: [Choose an execution mode](/docs/cli/modes) to control whether the CLI pauses to ask before it modifies files or runs commands.

[Browse all CLI commands](/docs/cli/reference).

### Agent View and shared local server

Run `agy agentview` (or press Option + \[ on macOS or Alt + \[ on Windows and Linux) to monitor, search, and triage parallel conversations in a split terminal workspace (`v1.6.0+`). Conversations group automatically by urgency (**Pinned**, **Needs you**, **Working**, **Unread**, **Recent**, and **Older**), and you can preview the latest turn or approve pending requests inline without leaving your active chat.

A persistent shared local CLI server (`agy server`) backs Agent View so multiple terminals share live state. Run `/detach` to leave active turns running in the background, then reattach later with `agy agentview` or `agy --server -c`.

[Learn more about Agent View](/docs/cli/agent-view).

### Review changes with `/diff`

Run `/diff` to open the interactive diff viewer, where you can inspect workspace changes, commit history, and the changes from each agent turn, and add line-by-line comments to steer the agent’s next steps.

[Learn more about the diff viewer](/docs/cli/commands/diff).

### Headless mode

Run the CLI non-interactively to script agent tasks, integrate with CI pipelines, and capture machine-readable output. Pass a prompt with `-p` (or its aliases `--print` and `--prompt`) to run it once and exit.

[Learn more about headless mode](/docs/cli/headless).

### Customize with `settings.json`

Configure the CLI in `~/.gemini/antigravity-cli/settings.json`. For example, in addition to your permission mode, you can define specific commands that the agent is allowed or denied to run:

```json
{
  "permissions": {
    "allow": ["command(git)", "command(npm test)"],
    "deny": ["command(rm -rf)"]
  }
}
```

You can also pipe live agent metadata (JSON that contains the current working directory, active model, token usage, state, and more) into your own shell scripts to generate a custom [status line](/docs/cli/statusline) or [terminal window title](/docs/cli/title).

[Learn more about CLI settings](/docs/settings?tab=cli).