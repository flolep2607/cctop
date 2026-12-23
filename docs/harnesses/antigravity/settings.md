# Settings

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web, IDE extensions (VS Code, Visual Studio, Eclipse), Antigravity IDE

Configure preferences, execution boundaries, command permissions, and tool telemetry across Antigravity surfaces. Choose your surface below: **Antigravity App** covers the desktop app (macOS, Windows, and Linux), while **Antigravity Mobile** covers the native Android and iOS / iPadOS apps.

## Antigravity App

### Accessing settings

Open the **Settings** panel in the desktop Antigravity App (macOS, Windows, and Linux) using any of the following methods:

*   **Keyboard shortcut**: Press Cmd + , on macOS or Ctrl + , on Windows and Linux from any active view.
*   **Settings search**: Type in **Search settings** in the Settings sidebar, or press Option + Cmd + , on macOS or Ctrl + Alt + , on Windows and Linux to jump directly to a setting. Matching settings also appear in the [command palette](/docs/search).
*   **Sidebar navigation**: Click **Settings** at the bottom of the left sidebar.
*   **Project settings**: Click the gear icon next to a specific project.

Note

If you have an active project open, clicking **Settings** opens that project’s settings by default. Otherwise, it opens global settings. To install or manage plugins, MCP servers, skills, rules, and custom agents, open **Plugins** (labeled **Customizations** in earlier 2.x releases) in the left sidebar instead of **Settings**.

### Settings areas

Global settings in the Antigravity App are grouped into three sidebar sections—**Preferences**, **Agent**, and **System**—along with **Account** and **Give Feedback** at the bottom of the sidebar and per-project overrides for individual workspaces. Switch tabs below and select any region to highlight what it controls:

### General

![Settings > General in the Antigravity App showing the Preferences, Agent, and System sidebar alongside Input Box and Application controls](/assets/image/docs/settings/settings-general.png?v=fa0c2a85)

General settings cover composer send shortcuts, queued message behavior, and desktop application controls.

* **Settings sidebar:** Groups global preferences under Preferences, Agent, and System. ([Settings areas](#preferences))
* **Input box:** Configure queued messages and choose Enter or Cmd/Ctrl + Enter to send. ([Common settings](#common-app-settings))
* **Application behavior:** Keep your computer awake, run in the menu bar, and check for updates. ([Common settings](#common-app-settings))
* **Account and feedback:** Switch plans, hide name and email, toggle telemetry, or send feedback. ([Data collection](#data-collection-settings))

### Appearance

![Settings > Appearance in the Antigravity App showing Chat conversation steps, Theme, Contrast, Font, Font size, and Dark Theme preset controls](/assets/image/docs/settings/settings-appearance.png?v=35720305)

Appearance controls conversation step verbosity, theme, contrast, typography, and built-in or custom theme presets.

* **Conversation steps:** Switch between Default summaries and Verbose tool step detail. ([Preferences](#preferences))
* **Theme, contrast, and font:** Set system, light, or dark mode, contrast level, font family, and UI font size. ([Custom themes](/docs/themes?tab=2-0))
* **Theme presets:** Pick a built-in dark or light preset or select a custom theme plugin. ([Theme docs](/docs/themes?tab=2-0))

### Permissions

![Settings > Permissions in the Antigravity App showing Global Permissions with Permission preset, Tool permissions, and Network access rules](/assets/image/docs/settings/settings-permissions.png?v=775363c2)

Global permissions set the default autonomy preset and open granular tool and network allow/deny lists.

* **Permission preset:** Choose Request Review, Auto, or Turbo as your global default. ([Permission presets](/docs/permissions))
* **Tool permissions:** Manage allow and deny rules for file, terminal, and MCP tools. ([Agent permissions](/docs/permissions))
* **Network access rules:** Allow or block specific URLs when the agent reads web content. ([Network rules](/docs/permissions))

### Browser

![Settings > Browser in the Antigravity App showing Built-in Browser preferences and Browser Subagent execution policy and actuation rules](/assets/image/docs/settings/settings-browser.png?v=dda6d0de)

Browser settings separate built-in link and download behavior from Browser Subagent JavaScript and URL actuation rules.

* **Built-in browser:** Choose where clicked links open, set your download folder, and clear history. ([Browser docs](/docs/browser#configure-browser-settings))
* **Browser subagent:** Control JavaScript execution policy and allowed or denied actuation URLs. ([Browser subagent](/docs/browser#configure-browser-settings))

### Environments

![Settings > Environments in the Antigravity App showing the Remote Control section with Enable Remote Control toggled on, Device name, and the pairing QR code](/assets/image/docs/remote-control-settings-environments.png?v=4f20d628)

System > Environments hosts Remote Control pairing, cloud network secrets, environment variables, and WSL setup on Windows.

* **Enable Remote Control:** Allow Antigravity Mobile or a browser to steer sessions running on this computer. ([Remote Control](/docs/remote-control))
* **Device name and link:** Name this workstation and copy a direct Remote Control URL. ([Remote Control](/docs/remote-control))
* **Pairing QR code:** Scan with Antigravity Mobile to connect directly to this device. ([Mobile setup](/docs/mobile/getting-started))

### Preferences

| Page | Controls |
| --- | --- |
| **General** | **Knowledge Work** / **Software Engineering** [interface layouts](#interface-layout) (personal accounts), **Input Box** (**Queued messages**, **Send message** shortcut), and **Application** (**Prevent sleep**, **Keep in menu bar**, **Automatic check for updates**). |
| **Appearance** | **Conversation steps**, **Theme** (system, light, dark), **Contrast**, **Font**, **Font size**, built-in or [custom themes](/docs/themes?tab=2-0), and **Advanced Settings** ([context and quota indicator](#context-and-quota-indicator) under **Chat Layout**, **Screen reader mode** under **Accessibility**). |
| **Voice** | **Voice mode** voice, microphone, volume, and dictation preferences ([Voice mode](/docs/voice-mode)). |
| **Keyboard Shortcuts** | View and customize app keyboard shortcuts. |
| **Notifications** | **Enable notifications for agent**, **Enable sounds for agent**, and alert **Volume**. |

### Agent

| Page | Controls |
| --- | --- |
| **Usage** _(or **Models & Usage** / **Models**)_ | Plan details, model quota, AI credit overages ([Plans and quotas](/docs/plans)), personal Gemini API key under **API Keys** (`v2.38.0+`, personal accounts; [BYOK guide](/docs/models#bring-your-own-gemini-api-key)), and default **Orchestrator Model** / **Executor Model** thinking levels under **Orchestrator Settings** ([Choose a model](/docs/models#orchestrator)). |
| **Permissions** | Global **Permission preset** (**Request Review** default in `v2.39.0+`, **Auto** `v2.23.0+` macOS/Linux & `v2.26.0+` Windows, or **Turbo**), **Tool permissions**, and **Network access rules** ([Agent permissions](/docs/permissions)). Override per conversation in the composer picker and select **From settings** to reset. |
| **Browser** (`v2.30.0+`) | **Built-in Browser** (**Open links in**, **Download location**, **Browsing history** / **Browsing data**) and **Browser Subagent** (**Browser JavaScript execution policy**, **Browser actuation rules**; [Browser use](/docs/browser#configure-browser-settings)). |

Enterprise and managed accounts

Google Cloud console–managed [Gemini Enterprise](/docs/business/security) accounts (**Settings > AI developer tools**) show individual file, terminal, and sandbox settings instead of **Permission preset**. [Google Cloud pay-as-you-go](/docs/gemini-api) (`v2.30.0+`) and [Gemini Admin Console](/docs/workspace#configure-antigravity-settings) (`v2.37.0+`, capped at org ceiling) use **Permission preset**.

### System

Configure remote access, shared environment credentials, and local runtime integrations:

*   **Environments**:
    *   **Remote Control**: Toggle **Enable Remote Control**, set a **Device name**, and scan the pairing QR code or click **copy link** (or **Pair a new device** on supported work accounts) to steer local sessions from [Antigravity Mobile](/docs/mobile/overview) or [antigravity.google.com](https://antigravity.google.com) (refer to **[Remote Control](/docs/remote-control)**).
    *   **Network secrets** and **Environment variables**: Store global credentials for [Remote Agents](/docs/remote-agents) cloud environments.
    *   **Windows Subsystem for Linux (WSL)** _(Windows)_: Connect the app to an installed WSL distribution or switch back to your local Windows environment.

#### Account and feedback

At the bottom of the Settings sidebar:

*   **Account** _(your profile card)_: Switch plans or Google Cloud projects, sign out, toggle **Hide name and email**, and manage telemetry settings.
*   **Give Feedback**: Send product feedback and optional server logs directly to the team (or submit `/feedback` in the message box composer).

### Project settings and standalone conversations

Project settings apply exclusively within a single project and can override global defaults:

*   **Folders**: Manage the local folders associated with the project. Antigravity detects Git repositories so you can start conversations in **Local** mode (working directly in the folder) or **Worktree** mode (creating an isolated Git worktree).
*   **Permissions and agent settings**: Override your global **Permission preset** (**Inherit Global**, **Request Review**, **Auto**, or **Turbo**) and manage project-scoped tool permissions and environment settings (refer to **[Agent permissions](/docs/permissions)** and **[Agent settings](/docs/agent-settings)**).
*   **Standalone conversations**: Conversations started outside a project run in a local scratch directory and can carry their own per-conversation permission overrides independently of any project.

### Common app settings

Use this quick reference to locate frequently adjusted preferences:

| Setting | Section | Description |
| --- | --- | --- |
| **Send message** | **Preferences** > **General** | Choose whether Enter or Cmd + Enter (macOS) / Ctrl + Enter (Windows and Linux) sends a message in the composer. |
| **Queued messages** | **Preferences** > **General** | Choose **Queue** to hold mid-turn messages until the active turn finishes, or **Send Immediately** to deliver them after the current tool call. |
| **Prevent sleep** and **Keep in menu bar** | **Preferences** > **General** | Keep your computer awake while the app runs and keep Antigravity accessible from the menu bar when all windows are closed. |
| **Font**, **Font size**, and **Theme** | **Preferences** > **Appearance** | Choose your interface theme, contrast, font family, and UI font size (`12px`, `14px`, or `16px`). |
| **Conversation width**, **Markdown artifact width**, and **Screen reader mode** | **Preferences** > **Appearance** > **Advanced Settings** | Configure maximum panel width (including **Fill**) and optimize the interface and terminal output for screen readers. |
| **Enable notifications for agent**, **Enable sounds for agent**, and **Volume** | **Preferences** > **Notifications** | Show system notifications and play audio chimes when your action is needed or the agent finishes. |
| **Permission preset** | **Agent** > **Permissions** | Choose your global default (**Request Review**, **Auto**, or **Turbo**) and configure **Tool permissions** and **Network access rules**. |
| **Enable Remote Control** and **Device name** | **System** > **Environments** | Enable remote access from Antigravity Mobile or a browser, name this computer, and open the pairing QR code. |
| **Hide name and email** | **Account** | Hide your name, email address, and profile photo from the greeting, settings, and feedback screens. |

### Interface layout

When signed in with a personal Google Account, **Settings** > **General** > **Interface Layout** (`v2.30.0+`) lets you choose between two interface configurations for the Antigravity App:

*   **Knowledge Work**: _Simplified interface for research, writing, and everyday tasks._ Keeps focus on conversation, documents, artifacts, and folder outputs while hiding Git, terminal, and code-diff controls.
*   **Software Engineering**: _Full interface for coding, developer tools, and managing agents._ Exposes Git worktrees and branch controls, inline diffs and change review, integrated terminals, subagent cards, and full customization lists.

During [first-launch setup](/docs/getting-started) with a personal Google Account, Antigravity picks an initial layout based on the role you select (**Knowledge Work** for _Knowledge Work_, _Science_, _Design_, and _Other_; **Software Engineering** for _Software Engineering_ and _Data & Analytics_), or starts in **Software Engineering** if you click **Skip**. Business and [Gemini Enterprise](/docs/business) accounts always use the **Software Engineering** layout, and **Interface Layout** is not shown in settings.

Switching layouts updates open and new conversations immediately without restarting the app. Both layouts run the exact same agent and support the same [models](/docs/models), [permission presets](/docs/permissions), [skills](/docs/skills), [rules](/docs/rules), [MCP servers](/docs/mcp), and [plugins](/docs/plugins)—switching only changes which controls are shown in the interface:

| Area | Software Engineering | Knowledge Work |
| --- | --- | --- |
| **Projects and folders** | Prompts for **Local** or **New worktree** mode on Git repos; shows Git branch pickers, GitHub controls, and **Open in IDE**; forks can target a new worktree. | Runs directly in your project’s folders without worktree or Git branch prompts; hides GitHub and **Open in IDE** controls; forks stay in the current folder (_Fork conversation in this folder_). |
| **Conversation and approvals** | Keeps expandable `Worked for` tool groups, inline code diffs, line counts, and subagent cards in the thread; permission prompts include raw command-rule editors. | Shows a live progress line while the agent works that clears once the response finishes, keeping focus on replies and artifacts; permission prompts present plain-language summaries. |
| **Side panel and Overview panel** | **Overview** includes **Review**, **Files**, **Terminal**, and **Plugins** rows, a **Customize Sections** menu, and sections for **Subagents**, **Background Tasks**, **Goals**, **Documents**, **Artifacts**, **Links**, **Modified Files**, and **Uploads**. | **Overview** stays hidden until the conversation produces output, omits **Review**, **Terminal**, and **Customize Sections**, labels the **Files** sidebar tree **Folders**, and focuses on **Documents**, **Artifacts**, **Links**, **Uploads**, and **Background Tasks**. |
| **Plugins (`Installed` tab)** | Lists installed **Plugins**, **Skills & Rules**, **Custom Agents**, and **MCP Servers**. | Lists installed **Plugins** only (installed skills, rules, custom agents, and MCP tools remain active in the background; switch to **Software Engineering** layout to view, add, or authenticate custom MCP servers). |
| **Settings** | Displays developer subsections (**Terminal**, **Workspaces**, and **Labs**) and detailed permission rules directly. | Tucks advanced permission rules and developer subsections behind **Advanced Settings** in **Settings** > **General** and project settings, and hides the **Appearance** > **Conversation Steps** toggle and code syntax preview. |

For a guided Day-1 walkthrough of the Knowledge Work workspace, see [Getting started with Knowledge Work](/docs/learn/knowledge-work).

### Context and quota indicator

You can enable an opt-in live usage indicator in the conversation composer to monitor context window usage and model quota without leaving your conversation:

1.  Open **Settings** > **Appearance** and expand **Advanced Settings**.
2.  Under **Chat Layout**, turn on **Context and quota indicator** (off by default).

Once enabled—and after a conversation has at least one model response—a circular progress ring appears next to the send button. The ring turns a warning color when context usage reaches 80% or higher.

Click the ring to open the usage popover:

*   **Context Window**: Displays the percentage used, token count, a segmented progress bar, and a breakdown across **Instructions and tools**, **Conversation**, and **Free** capacity. If the conversation was compacted since the last response, the popover notes that token counts will refresh after the next response.
*   **Usage**: Shows remaining quota across your model groups (for example, 5-hour and weekly limits). You can also view full model quota cards and turn AI credit overages on or off at any time under **Settings** > **Usage** (or **Models**; refer to **[Plans and quotas](/docs/plans)**).

![Antigravity App composer showing the context and quota ring next to the send button with the usage popover open, displaying Context Window token breakdown and Usage model quota limits](/assets/image/docs/settings-context-quota-indicator.png)

Note

On [Gemini Enterprise](/docs/business) and other accounts under Google Cloud Terms of Service (such as Google Cloud project pay-as-you-go and ADC), this option appears as **Context window indicator** and shows context window usage only; model quota isn’t displayed. **Gemini Team** users can view their live 5-hour and weekly quota usage under **Settings** > **Models** (or **View Usage** in the model selector).

### Data collection settings

The **Enable Telemetry** setting is located in the Settings panel under the **Account** section. When toggled on, Antigravity collects interactions for use in evaluating, developing, and improving Antigravity and models that support Antigravity.

## Antigravity Mobile

### Mobile settings

The native **Antigravity Mobile** apps use mobile-tailored Settings screens focused on cloud runs, paired desktop computers, plugins, notifications, and biometric security—separate from the desktop Antigravity App’s **Preferences / Agent / System** sidebar. Open **Settings** from the profile or gear button in the top bar, and jump to [Android](#android) or [iOS and iPadOS](#ios-and-ipados) below.

### Android

Switch between **Settings** and **Connected machines** below and select any region to inspect what it controls on Android:

### Settings

![Antigravity Mobile Settings on Android showing the Google Account card, Manage plugins, Appearance, Data & privacy telemetry and Terms of Service, and About diagnostics](/assets/image/docs/settings/mobile-settings-android-overview.jpg?v=5cce4342)

Settings on Android opens as a full-screen sheet with dedicated cards for Account, Manage plugins, Appearance, Data & privacy, Connected machines, and About.

* **Google Account and sign out:** Switch Google Accounts or sign out from the Google Account menu at the top of Settings. ([Mobile setup](/docs/mobile/getting-started))
* **Manage plugins and Appearance:** Connect Remote or per-computer plugins and pick your color scheme and logo finish. ([Mobile workflows](/docs/mobile/workflows))
* **Data & privacy:** Toggle Enable telemetry and review Terms of Service. ([Mobile overview](/docs/mobile/overview))
* **About and diagnostics:** Check Version, open How Remote Agents work, send feedback, copy debug info, or view open source licenses. ([Mobile workflows](/docs/mobile/workflows))

### Connected machines

![Connected machines section inside Android Settings showing the QR scanner button, Require authentication toggle, and paired computers with Retry actions](/assets/image/docs/settings/mobile-settings-android-connected.jpg?v=225b8670)

Connected machines appears inline inside Settings on Android so you can scan pairing QR codes, toggle biometric lock, and manage paired computers.

* **Connected machines and QR scanner:** Tap the QR icon in the Connected machines header to pair a new desktop computer. ([Remote Control](/docs/remote-control))
* **Require authentication:** Requires Android biometrics or your device screen lock before connecting to paired computers. ([Mobile workflows](/docs/mobile/workflows))
* **Paired computers:** Shows connection status (Direct, Relayed, or Offline), inline Retry actions, and the per-machine menu. ([Remote Control](/docs/remote-control))

*   **Account and plan**: Switch Google Accounts or sign out from the Google Account card at the top, and view plan details or **Usage** limits (with in-app upgrade or **Manage subscription** where available).
*   **Manage plugins**: Open **Settings** > **Manage plugins** to connect or reconnect **Remote plugins** or per-computer plugins.
*   **Permissions, Appearance, and Environment**: Set your cloud **Permissions** preset (**Request review** or **Turbo**), pick your **Appearance** color scheme and logo finish, and manage cloud **Environment** credentials where enabled.
*   **Notifications**: Tap **Turn on notifications** in Settings when system alerts are disabled; Android also supports **New run** and **Voice run** Quick Settings tiles and floating Bubbles.
*   **Connected machines**: Shown inline inside Settings with a QR scanner button in the section header, **Require authentication** (Android biometrics or device screen lock), and per-computer status and **Retry** actions.
*   **Data & privacy and About**: Toggle **Enable telemetry**, open **Terms of Service**, check **Version**, view **How Remote Agents work**, send feedback, copy debug info, or open **Open source licenses**.

### iOS and iPadOS

Switch between **Settings** and **Connected Machines** below and select any region to inspect what it controls on iOS and iPadOS:

### Settings

![Antigravity Mobile Settings on iOS showing the Account card, grouped Usage, Plugins, Appearance, and Notifications rows, Data & privacy, About, and Sign out](/assets/image/docs/settings/mobile-settings-ios-overview.jpg?v=523b1cc2)

Settings on iOS and iPadOS groups Usage, Plugins, Appearance, and Notifications in one card with Done in the top right and Sign out at the bottom.

* **Account:** View your signed-in Google Account, plan summary, and subscription options. ([Mobile setup](/docs/mobile/getting-started))
* **Usage, Plugins, Appearance, and Notifications:** Open per-model quota, connect plugins, pick light/dark mode and logo finish, and toggle Needs you or Finished runs alerts. ([Mobile workflows](/docs/mobile/workflows))
* **Data & privacy:** Toggle Enable telemetry for interaction, usage, and diagnostic data. ([Mobile overview](/docs/mobile/overview))
* **About and Sign out:** Check the Antigravity version, view How Remote Agents work, send feedback, copy debug info, or sign out. ([Mobile workflows](/docs/mobile/workflows))

### Connected Machines

![Connected Machines sub-screen in iOS Settings showing the top-right + pairing button, Require authentication toggle for Face ID, Touch ID, or passcode, and paired computers with Reconnect and Retry buttons](/assets/image/docs/settings/mobile-settings-ios-connected.jpg?v=5b29cb99)

Connected Machines opens as a dedicated sub-screen on iOS and iPadOS with a + QR scanner button, Face ID / Touch ID lock, and inline Reconnect or Retry actions.

* **Pair a computer (+):** Tap + in the top-right corner to scan a Remote Control QR code from your desktop app. ([Remote Control](/docs/remote-control))
* **Require authentication:** Asks for Face ID, Touch ID, or passcode before connecting to your computers. ([Mobile workflows](/docs/mobile/workflows))
* **Paired computers:** Inspect Direct, Relayed, or Offline status, tap any computer to manage authorized devices, or tap Reconnect / Retry. ([Remote Control](/docs/remote-control))

*   **Account and Usage**: View your signed-in Google Account, plan summary, per-model **Usage** limits, and in-app upgrade or **Manage subscription** controls where available.
*   **Connected Machines**: Opens a dedicated **Connected Machines** screen with a **+** QR pairing button in the top bar, **Require authentication** (Face ID, Touch ID, or device passcode), and inline **Reconnect** / **Retry** actions for each paired computer.
*   **Plugins, Permissions, Environment, and Appearance**: Open **Settings** > **Plugins** for **Remote Plugins** or per-computer plugins, set your cloud **Permissions** preset (**Request Review** or **Turbo**), manage cloud **Environment** credentials where enabled, and choose your **Appearance** mode and logo finish.
*   **Notifications**: Open **Settings** > **Notifications** to manage separate **Needs you** and **Finished runs** push toggles.
*   **Data & privacy, About, and Sign out**: Toggle **Enable telemetry**, check the app version, open **How Remote Agents work**, send feedback, copy debug info, or tap **Sign out** at the bottom of Settings.

For pairing steps and mobile-specific workflows, refer to **[Antigravity Mobile getting started](/docs/mobile/getting-started)** and **[Mobile workflows](/docs/mobile/workflows)**.

## Antigravity Web

### Web settings

On [antigravity.google.com](https://antigravity.google.com), click **Settings** at the bottom of the left sidebar (or press Cmd + , on macOS / Ctrl + , on Windows and Linux) to manage cloud environments, permissions, appearance, and account preferences in your browser. Select a region below to inspect how cloud environments are configured:

![Cloud environment settings showing global Network secrets and Environment variables sections with Add secret and Add variable actions](/assets/image/docs/remote-agents/environment-settings.png?v=5ee8b52f)

Antigravity Web manages global cloud credentials and variables under Settings > Environments for Remote Agents runs.

* **Network secrets:** Injected by the proxy on requests to allowed hosts without exposing secret values inside the container. ([Remote Agents](/docs/remote-agents))
* **Environment variables:** Global key-value pairs made directly readable to code running inside your cloud environment. ([Remote Agents](/docs/remote-agents))

### Differences from the desktop app

Antigravity Web shares the same core **General**, **Appearance**, **Permissions**, **Usage**, and **Account** layout as the desktop Antigravity App, with cloud-first differences:

| Area | Antigravity Web (`antigravity.google.com`) | Desktop Antigravity App |
| --- | --- | --- |
| **Cloud environments and projects** | Adds host-managed **Projects** and **Environments** screens for configuring [Remote Agents](/docs/remote-agents) cloud workspaces, global **Network secrets**, and **Environment variables**, plus **Devices** to inspect connected computers when Remote Control is enabled. | Configures local project folders, Git worktrees, WSL (Windows), and global **Network secrets** / **Environment variables** under **System** > **Environments**. |
| **Permissions** | Uses a single global **Permission preset** for remote and cloud conversations (plus granular tool and network rules). | Configures global and per-project **Permission preset** values for both local (**This computer**) and **Remote** runs. |
| **Desktop-only controls** | Omits local OS controls (**Prevent sleep**, **Keep in menu bar**, **Automatic check for updates**, **Built-in Browser**, **WSL**, personal **API Keys**, and custom theme plugins). | Includes full desktop **Application**, **Built-in Browser**, **Browser Subagent**, **API Keys**, and custom theme plugin controls. |
| **Remote Control sessions** | When steering a desktop computer over [Remote Control](/docs/remote-control), the **Remote Control** section shows a read-only notice because pairing and host toggles must be changed on the host computer itself. | Manages **Enable Remote Control**, **Device name**, and pairing QR codes directly under **System** > **Environments**. |

## Antigravity CLI

Configure persistent preferences, customize keyboard shortcuts, toggle terminal display buffers, and manage runtime CLI parameter overrides.

### Setting up preferences

Antigravity CLI stores user preferences in a minimal, forward-compatible JSON configuration profile.

#### Configuration file location

The persistent settings are saved in a plain JSON format:

```text
~/.gemini/antigravity-cli/settings.json
```

The CLI leverages **sparse persistence** by writing only values to disk that differ from their system defaults. This keeps your configuration file clean, minimal, and fully forward-compatible with future updates.

#### Editor autocomplete and validation

Antigravity publishes a [JSON Schema](/schemas/v1/settings.json) for `settings.json`. Editors that support JSON Schema, such as VS Code and JetBrains IDEs, use it for autocomplete, hover descriptions, and validation. To turn it on, add a `$schema` key at the top of the file:

```json
{
  "$schema": "https://antigravity.google/schemas/v1/settings.json",
  "agentMode": "accept-edits",
  "colorScheme": "tokyo night",
  "notifications": true
}
```

The CLI ignores `$schema` and keeps it when it saves the file.

#### Other configuration files

Keyboard shortcuts, hooks, MCP servers, and plugins are configured in their own files:

*   **Keyboard shortcuts**: `~/.gemini/antigravity-cli/keybindings.json`. `/keybindings` opens the file in your editor. Refer to [Keybindings configuration](#keybindings-configuration).
*   **Hooks**: `~/.gemini/config/hooks.json` for all workspaces, or `<workspace>/.agents/hooks.json` for one workspace. `/hooks` adds, edits, and turns hooks on or off, and saves new hooks to the global file. Hooks don’t go in `settings.json`: the CLI keeps a `hooks` key there but never loads it. Refer to [Hooks](/docs/hooks?tab=cli).
*   **MCP servers**: `~/.gemini/config/mcp_config.json` for all workspaces, which you can manage with `/mcp`, or `<workspace>/.agents/mcp_config.json` for one workspace. Use names that differ from your global servers: when two files use the same name, the server that is already running keeps it. Refer to [MCP](/docs/mcp?tab=cli).
*   **Plugins**: Installed in `~/.gemini/config/plugins/<plugin>/`, or in `<workspace>/.agents/plugins/<plugin>/` for one workspace. Each plugin can have a `plugin.json` manifest, described by the [plugin manifest schema](/schemas/v1/plugin.json). Refer to [Plugins](/docs/plugins?tab=cli).

#### How the CLI reads and saves settings.json

*   **Only non-default values are saved.** When you change a setting with `/config`, `/model`, `/effort`, `/thinking`, `/statusline`, `/title`, or `/permissions`, or choose to always allow or deny an action at a permission prompt, the CLI saves only the keys whose values differ from the defaults. Setting an option back to its default removes its key. The CLI replaces the file in one step and makes it readable only by your user (`0600`).
*   **The file is normalized at startup.** When the CLI starts with a valid file, it rewrites the file in its own format, which also removes keys that are set to their default values.
*   **Unknown keys are kept.** The CLI ignores keys it doesn’t recognize, such as `$schema` or a setting from a newer version, and keeps them when it saves the file.
*   **Problems are reported before your session starts.** If a key has the wrong type or an unrecognized value, or the file isn’t valid JSON, the CLI opens a **Settings Error** screen that names the file and the problem. The file isn’t changed until you choose what to do.

For example, an unrecognized `colorScheme` value opens this screen:

![The Settings Error screen for an unrecognized colorScheme value, with options to exit, continue with defaults, or overwrite the file](/assets/image/docs/cli/settings-error-invalid-value.png)

The screen offers three choices:

*   **Exit and fix manually**: Quits the CLI so you can edit the file.
*   **Continue with defaults this session**: Starts the session without changing the file. For an invalid value, the CLI uses the default for that key and applies the rest of your settings, and the next time it saves a setting, it drops the invalid value. If the file isn’t valid JSON, the CLI uses all defaults and doesn’t save any setting changes until you fix the file.
*   **Overwrite the file with defaults**: After you confirm, saves a copy of the file next to it as `settings.json.corrupted.<timestamp>` and resets every setting to its default, including the permission rules in the file.

#### The interactive settings panel

To edit settings directly inside your active terminal session without opening raw JSON files:

1.  Type `/config` (or its alias `/settings`) inside the prompt panel and press Enter. The **Settings** panel opens below the prompt and lists each setting with its current value.
2.  Navigate between available options using ↑/↓, or start typing to filter the list in **Search**.
3.  Press ←/→ to change the highlighted setting, or press Enter to open its options, highlight a value, and press Enter to save. Changes are saved right away.
4.  Press Esc to close the panel. If you’ve typed in **Search**, the first Esc clears it. In an open option list, Esc cancels.

Select any region below to inspect how the interactive `/config` panel is laid out:

![Antigravity CLI interactive /config settings panel showing the Search filter, settings list with Agent Mode highlighted, live value description, and keyboard shortcut bar](/assets/image/docs/cli/settings-interactive-panel.png?v=360a8bfb)

Run /config (or /settings) in any CLI session to filter, inspect, and save non-default settings without editing JSON manually.

* **Search filter:** Start typing immediately to filter all 20+ settings by name. ([CLI reference](/docs/cli/reference#configuration-keys-settingsjson))
* **Settings list and values:** Shows each option alongside its active value, including Agent Mode, Artifact Review, and Color Scheme. ([Configuration options](#configuration-options-reference))
* **Live value description:** Explains every valid value for the highlighted option and tracks your position in the list. ([Execution modes](/docs/cli/modes))
* **Keyboard controls:** Move with arrows, cycle values with Left/Right, press Enter to choose, or Esc to clear and exit. ([Keybindings](#keybindings-configuration))

### Command-line overrides

You can temporarily override persistent preferences for individual terminal sessions using CLI command flags:

```bash
agy --sandbox --model="Gemini 4 Hydrogen"
```

When a flag overrides a setting, `/config` names the flag after that setting’s value. For example, with `--sandbox`:

```text
Sandbox Mode                 on (overridden by --sandbox)
```

Flag overrides apply only to the current session and aren’t saved to `settings.json`.

To override arbitrary `settings.json` keys for a single session without editing the file on disk, pass `--settings` with an inline JSON object (starting with `{`) or a path to a JSON file:

```bash
agy --settings '{"showThinking": true, "usageIndicators": ["context"]}'
agy --settings ./session-settings.json
```

Values supplied with `--settings` are validated against the `settings.json` schema, apply for the current session only, and are never saved back to disk.

### Visual rendering modes

The TUI renders in one of two visual modes, set by the **Rendering Mode** (`altScreenMode`) option in `/config`.

#### Alt-screen mode (`always`)

This mode opens a dedicated display screen using the terminal’s alternate buffer, creating an immersive, standalone app interface:

*   **Key features**: Integrated scrollback, mouse-wheel scrolling support, custom rendered scrollbar, and clean terminal state restoration on exit.
*   **Best used for**: Standard local development sessions in advanced terminal emulators (such as iTerm2, Ghostty, or WezTerm).

#### Inline mode (`never`)

This mode renders output sequentially directly within your terminal’s standard stdout pipeline:

*   **Key features**: Preserves entire session history inside your emulator’s native scrollback buffer, does not capture mouse inputs, and works seamlessly alongside standard command outputs.
*   **Best used for**: Remote SSH terminals, terminal multiplexers such as `tmux` or `screen`, and low-bandwidth remote sessions.

Note

**Default rendering**: With Rendering Mode set to `default` (**native terminal (inline)** in `/config`), the conversation renders inline, and full-screen views such as the diff viewer, the artifact viewer, and `/help` open in the alternate screen. Setting `altScreenMode` to `never` in `settings.json` keeps those views inline too. If your terminal doesn’t support the alternate screen, the CLI always renders inline.

### Configuration options reference

The interactive settings panel (`/config`) and `settings.json` allow you to customize the CLI’s behavior across several categories. Each option lists its `settings.json` key in parentheses. For one table of every key with its type and default, refer to the [CLI reference](/docs/cli/reference#configuration-keys-settingsjson).

#### Safety and permissions

Manage how the agent interacts with your system and codebase:

*   **Agent Mode (`agentMode`)**: Controls the session execution mode for file edits, command evaluation, and planning (can also be set per session with `--mode` or cycled with Shift + Tab; refer to [Choose an execution mode](/docs/cli/modes)):
    *   `auto` (the default since `v1.5.7` where `auto` mode is available): Automatically approves workspace file edits, allows reading files outside your workspace without prompting in `v1.5.14+`, automatically approves safe edits in other VCS repositories and non-replacing additions on safe non-hidden, non-system paths (other outside-workspace writes still ask for approval), runs terminal commands inside the [terminal sandbox](/docs/sandbox) by default, and automatically evaluates commands that need to run outside the sandbox so safe, reversible commands run without prompting while risky or irreversible commands pause for approval (shown as `auto` in the bottom-right status bar and `Auto mode: edits & safe commands auto-approved (shift+tab to cycle)` in the prompt input box).
    *   `default` (select `default` in `/config`, or set `agentMode` to `""`): Prompts for interactive diff review before modifying or creating files, and follows `toolPermission` for commands.
    *   `accept-edits`: Automatically approves workspace file edits and creations while continuing to follow `toolPermission` for commands.
    *   `plan`: Prepends `/plan` so the agent analyzes the codebase and outlines a plan before making edits.
*   **Tool Permission (`toolPermission`)**: Controls when the agent asks for your approval before it uses a tool outside `auto` mode (and for `strict` and `always-proceed` overrides). Deny rules in your [permissions](#permissions) block an action in every mode:
    *   `request-review` (default `toolPermission` value): Prompts for your approval before running write, bash, web, or MCP tools, unless an allow rule covers the action.
    *   `proceed-in-sandbox`: Runs terminal commands without prompting when Sandbox Mode is on and the command runs inside the terminal sandbox; otherwise prompts for review.
    *   `strict`: Prompts before every tool action, including file reads, even when an allow rule matches (overrides `auto` mode).
    *   `always-proceed`: Runs terminal commands, web requests, and MCP tools without prompting, except actions that match an ask or deny rule (highest risk, use with caution; overrides `auto` mode).
*   **Artifact Review (`artifactReviewPolicy`)**: Controls whether the agent stops for your review when it asks for feedback on an artifact, such as an implementation plan, before it continues. It doesn’t affect file edits, which Agent Mode controls:
    *   `asks-for-review` (default; **asks for review** in `/config`): The agent always waits for your review.
    *   `agent-decides` (**agent decides**): Currently works the same as `asks-for-review`.
    *   `always-proceed` (**always proceeds**): The agent continues without waiting for your review.
*   **Sandbox Mode (`enableTerminalSandbox`)**: When enabled (`on`), restricts all agent-initiated terminal commands to a secure OS container. When `auto` mode is active, the terminal sandbox is enabled automatically and only commands that need to run outside the sandbox are evaluated for automatic approval.
*   **Non-Workspace Access (`allowNonWorkspaceAccess`)**: When enabled (`on`), lets the agent read and edit files outside your workspace folders, subject to your Tool Permission, Agent Mode, and permission rules (in `auto` mode in `v1.5.14+`, reading outside-workspace files is already allowed by default, and safe edits in other VCS repositories as well as non-replacing additions on safe non-hidden, non-system paths are automatically approved; other outside-workspace writes still ask unless this setting is enabled or a `write_file` allow rule matches). Set to `off` by default for safety.

Note

`auto` mode is available in `v1.3.5+` on **macOS and Linux** and `v1.4.4+` on **Windows** for individual accounts, and in `v1.5.6+` for [Google Cloud project pay-as-you-go](/docs/gemini-api) (it isn’t available on organization-managed [Google Workspace](/docs/workspace) or [Gemini Enterprise](/docs/business/security) accounts yet). If `agentMode` is set to `auto` where `auto` isn’t available, the CLI starts in `default` mode. Starting in `v1.4.4`, if the sandbox isn’t available on your machine (for example, on Windows 10, earlier Windows 11 builds, or Linux hosts and some containers that block unprivileged user namespaces), Sandbox Mode has no effect, `/config` hides it along with `proceed-in-sandbox` and `auto`, and a saved `proceed-in-sandbox` behaves like `request-review`.

#### Display and rendering

Customize the visual experience of the TUI:

*   **Rendering Mode (`altScreenMode`)**: Controls how the TUI uses your terminal:
    
    *   `default` (**native terminal (inline)**): Renders the conversation inline in your terminal’s scrollback and opens full-screen views, such as the diff viewer, in the alternate screen.
    *   `always` (**full screen (altscreen)**): Runs the whole TUI in the alternate screen, with its own scrollback, mouse-wheel scrolling, and scrollbar.
    *   `never` (`settings.json` only): Never uses the alternate screen for standard full-screen views. [Agent View](/docs/cli/agent-view#full-screen-mode) still uses the alternate screen whenever your terminal supports it.
*   **Color Scheme (`colorScheme`)**: Selects the visual theme: `terminal` (default; uses your terminal’s colors), `light`, `solarized light`, `colorblind-friendly light`, `dark`, `solarized dark`, `colorblind-friendly dark`, `tokyo night`, `adaptive` (`v1.5.23+`), or any custom theme stored in `~/.gemini/antigravity-cli/themes/`. With `adaptive`, the CLI switches between a light scheme (`lightColorScheme`, default `light`) and a dark scheme (`darkColorScheme`, default `dark`) when your terminal’s background changes. Until your terminal reports its background, `adaptive` uses `terminal`. Choosing `adaptive` in `/config` opens a **Color Scheme** page where you pick both. To import or create custom themes, run `/theme` or refer to [Custom themes](/docs/themes?tab=cli).
    
*   **Animation Speed (`runningLightSpeed`)**: Adjusts the speed of the progress indicator animation (`fast`, `medium` (default), `slow`, or `off`).
    
*   **Verbosity (`verbosity`)**: Controls how much of the agent’s work the conversation shows:
    
    *   `high`: Shows every tool call, command, and thought in full.
    *   `medium` (default): Groups related tool calls and thoughts into short summaries while keeping commands and responses visible.
    *   `low`: Shows only the agent’s responses and collapses tool activity into a token usage summary.
*   **Show Active Tasks (`hideActiveItems`)**: Shows active subagents and background tasks below the prompt box. On by default; turning it off saves `"hideActiveItems": true`.
    
*   **Copy on Select (`copyOnSelect`)**: In alt-screen mode, copies text to the clipboard when you release a mouse selection. On by default. When it’s off, the artifact viewer uses your terminal’s own text selection.
    
*   **Usage Indicators (`usageIndicators`)**: Opt-in live usage readouts around the prompt (off by default, `[]`). In `/config`, select **Usage Indicators**, toggle checkboxes with Space to preview them live around the prompt, and press Enter to save (press Esc to cancel and clear the preview, or uncheck all items / set `"usageIndicators": []` to turn them off):
    
    *   `context` (**Context window**): Shows active conversation context window usage as a rounded percentage aligned with the model’s auto-compaction ceiling (for example, `ctx 42%`) on the right side of the bottom prompt divider, including when a custom `statusLine` command is configured.
    *   `quota` (**Model quota**): Shows the active model’s remaining quota bar and percentage (for example, `▇ 82%`) after the model in the built-in status line.
    *   `reset` (**Quota reset time**): Shows time until the active model’s quota resets (for example, `(3h)` alongside quota, or `resets 3h` standalone) in the built-in status line. `quota` and `reset` are omitted when a custom `statusLine` command replaces the built-in status line unless `stack_with_default` is `true`.
    
    ![Antigravity CLI showing opt-in usage indicators with ctx 25.4k/1M on the bottom prompt divider and a 78% quota bar with a 6h reset countdown in the status line](/assets/image/docs/cli/usage-indicators-statusline.png)
    

#### Editor and notifications

Configure integrations with your host environment:

*   **Editor (`editor`)**: The external editor the CLI opens for artifacts and files, and for composing prompts (Ctrl + G). Defaults to `auto`, which uses `$EDITOR` and, if it isn’t set, falls back to `vim` on macOS and Linux or to `edit` and then `notepad` on Windows. You can also choose `vim` or `emacs`, or enter another command with **other…**.
*   **Editor Mode (`editorMode`)**: The editing model used inside the CLI prompt itself. Defaults to `default` (flat text editing); set it to `vim` for modal editing. Refer to [Vim editor mode](/docs/cli/vim-editor-mode). This is independent of the `editor` setting above, which only selects an external program.
*   **Editor Mode › Insert First (`vimInsertFirst`)**: Appears when Editor Mode is `vim`. When enabled, the prompt starts in Insert mode and a bare Enter submits. Off by default.
*   **Notifications (`notifications`)**: When enabled (`on`), rings the terminal bell and shows a desktop notification when the agent needs your approval or an answer, or finishes its turn. Off by default.
*   **Terminal progress bar (`AGY_CLI_OSC94`)**: Automatically emits OSC 9;4 progress bar sequences in supported terminals (**Ghostty**, **iTerm2 3.6.6+**, **Windows Terminal**, and **ConEmu** locally; **Ghostty** and **iTerm2 3.6.6+** over SSH) so your terminal tab or taskbar shows when a session needs input, hits an error, or is capturing voice. Skipped inside terminal multiplexers (`tmux`, `screen`, Zellij, `shpool`) and unknown terminals. There is no `/config` setting; override auto-detection with `AGY_CLI_OSC94=on` or `AGY_CLI_OSC94=off`. Refer to [Terminal progress bar (OSC 9;4)](/docs/cli/statusline#terminal-progress-bar-osc-94) for the full state mapping.
*   **Terminal graphics (`AGY_CLI_GRAPHICS`)**: Overrides auto-detection for inline terminal graphics (replaces the older `CLI_GRAPHICS` variable). Set `AGY_CLI_GRAPHICS=kitty` or `AGY_CLI_GRAPHICS=iterm2` to force a graphics protocol, or set `off`, `none`, `false`, or `0` to disable inline graphics. Inside `tmux` 3.3+, auto-detection leaves inline graphics off; to enable opt-in Kitty graphics passthrough, add `set -g allow-passthrough on` to your `tmux` configuration and launch with `AGY_CLI_GRAPHICS=kitty`.

#### Conversations

Control how follow-up messages are sent and how past conversations are listed:

*   **Queued Messages (`queuedMessages`)**: Controls what happens to a message you send while the agent is working. `queue` (default, **Queue**) holds it until the current turn ends, and `send-immediately` (**Send Immediately**) sends it into the current turn so the agent reads it after its current step finishes. Press Alt + M to send one message the other way.
*   **Conversation Picker Grouping (`pickerGrouping`)**: Controls how the [`/resume`](/docs/cli/commands/resume) picker lists conversations. `none` (default) shows one list, most recent first, and `grouped` groups conversations by workspace. Press Ctrl + F in the picker to switch views for that session only.
*   **Agent View on Start (`agentViewOnStart`)**: When enabled (`on`), opens bare interactive sessions directly in [Agent View](/docs/cli/agent-view) without passing the `agentview` subcommand (`v1.6.0+`). Off by default; takes effect on the next launch. Local sessions attach to or start the shared local CLI server unless you pass `--no-server`. Launches that resume or continue a conversation (`-c`, `-r`, `--conversation`, `--resume`), pass an initial prompt (`-i`), or pass `--remote-control` stay in single-conversation view.
*   **Shared Server (`sharedServer`)**: Controls whether local interactive sessions attach to or start the [shared local CLI server](/docs/cli/agent-view#shared-local-cli-server) by default (`v1.6.0+`). Takes effect on the next launch and is hidden in `--remote-agent` sessions. Launching in Agent View (`agy agentview` or `agentViewOnStart`) attaches to or starts a shared server unless you pass `--no-server`:
    *   `off` (default): Keeps regular interactive sessions standalone unless you pass `--server` or launch in Agent View.
    *   `attach`: Attaches to a running shared CLI server when one is active; otherwise stays standalone.
    *   `auto-start`: Attaches to a running shared CLI server, or starts one in the background when inactive (falling back to standalone if startup fails).

#### AI credits and feedback

Manage usage, tips, and telemetry:

*   **Use AI Credits (`useG1Credits`)**: When enabled (`on`), allows the CLI to use your AI credits for model requests after your plan’s quota runs out. Off by default. This option isn’t shown for business accounts.
*   **Enable Telemetry**: When enabled (`on`), the CLI collects usage data to help Google improve Antigravity. This choice is saved with your account instead of in `settings.json`, and it’s always off for business accounts.
*   **Show Tips (`showTips`)**: Toggles the display of helpful usage tips while the agent is generating responses. On by default.
*   **Show Feedback Survey (`showFeedbackSurvey`)**: Enables periodic brief surveys after task completions to help improve the experience. On by default.

### Settings available only in settings.json

The following keys don’t have a `/config` option. Add them to `settings.json` to change them:

*   **`clearScrollbackOnResize`** (boolean, default `true`): In inline rendering, clears your terminal’s scrollback when the CLI redraws the conversation, such as after you resize the window. Set to `false` to keep earlier terminal output.
*   **`disableSlashCommands`** (boolean, default `false`): In [headless mode](/docs/cli/headless) (`-p`), sends prompts that start with `/` to the model as typed instead of running them as slash commands or skills. Same as the `--disable-slash-commands` flag.
*   **`historySize`** (integer, default `2000`): Number of prompt history entries kept on disk. The CLI trims the history when it exits: `-1` keeps every entry, and `0` clears the history.
*   **`model`** (string, default `""`): The model you chose with `/model`, saved by its label. If that model is no longer available, the CLI uses the default model and shows a warning.
*   **`modelProvider`** (string, default `""`): Set to `"gemini"` to send model requests directly to the Gemini API with the key in `GEMINI_API_KEY`. Refer to [Using a Gemini API key](/docs/install#using-a-gemini-api-key).
*   **`showThinking`** (boolean, default `false`): Streams the model’s full thinking in the transcript while it thinks and keeps it expanded when done. Toggled with `/thinking [on|off]`.
*   **`trustedWorkspaces`** (string\[\], default `[]`): Folders you chose to trust when the CLI asked. The CLI adds entries for you.
*   **`useTerminalCursor`** (boolean, default `false`): Uses your terminal’s own cursor shape instead of a block cursor.

For the keys that take an object, such as `permissions`, refer to [Object settings](#object-settings).

### Object settings

These keys take a JSON object as their value.

#### `permissions`

Allow, ask, and deny rules for the agent’s tools. Each rule is an `action(target)` string, such as `command(git status)` or `read_url(github.com)`, with no space before the opening parenthesis. A deny rule takes precedence over an ask rule, and an ask rule takes precedence over an allow rule. The CLI ignores rules it can’t parse. For the supported actions and how targets match, refer to [Agent permissions](/docs/permissions?tab=cli).

```json
{
  "permissions": {
    "allow": ["command(git status)", "read_url(github.com)"],
    "ask": ["command(git push)"],
    "deny": ["write_file(.env)"]
  }
}
```

These are the rules in the **Global** scope of [`/permissions`](/docs/cli/commands/permissions). The CLI combines them with the rules in the **Project** and **Shared** scopes.

#### `statusLine` and `title`

Run your own script to draw the status line below the prompt box, or to set the terminal window title. Both keys take an object with these properties:

*   **`command`** (string): Shell command to run, through `sh -c` (`cmd /c` on Windows). It receives the session state as JSON on `stdin`. A leading `~` expands to your home directory.
*   **`type`** (string, default `"command"`): Optional. `"command"` is the only supported type.
*   **`enabled`** (boolean, default `true`): `false` stops running `command` but keeps it in `settings.json`. For `statusLine`, the built-in status line shows instead.
*   **`padding`** (integer, default `0`): `statusLine` only. Blank lines above the status line.
*   **`stack_with_default`** (boolean, default `false`): `statusLine` only. When `true`, shows your status line below the built-in one instead of replacing it.

Don’t set these keys to `true` or `false`. The CLI reads a boolean as `{"enabled": true}` or `{"enabled": false}` without a `command`, so no script runs. To turn a script off and keep it, set `"enabled": false` inside the object. For script examples and the JSON that scripts receive, refer to [Status line customization](/docs/cli/statusline) and [Terminal title customization](/docs/cli/title).

#### `sandboxProxy`

Sends network traffic from sandboxed terminal commands through your own HTTP proxy instead of the CLI’s built-in proxy. It applies only while the [terminal sandbox](/docs/sandbox?tab=cli) is on, and your proxy then has to enforce any `read_url` rules.

```json
{
  "sandboxProxy": {
    "http": {
      "address": "proxy.example.com:3128",
      "certFile": "/etc/ssl/certs/proxy-ca.pem"
    }
  }
}
```

Set `address` (the proxy’s `host:port`) together with `certFile` (the proxy’s CA certificate), and `username` together with `password` if your proxy needs them. If either pair is incomplete, the CLI ignores `sandboxProxy`.

#### `customModelsConfig` and `gcp`

*   **`customModelsConfig`**: Adds models to `/model` when you use a [Gemini API key](/docs/install#using-a-gemini-api-key). The CLI reads it only when `modelProvider` is `"gemini"` and `GEMINI_API_KEY` is set, and ignores it when you sign in with a Google Account. Each entry under `customModels` needs a `modelName` in the form `gemini-api://<base_url>/models/<model>`, and can set a `label` for `/model`.
*   **`gcp`**: Saved by the **Use a Google Cloud project** sign-in option: `project` is the project ID, and `location` is `global`, `us`, or `eu`. The CLI uses them to fill in the next sign-in, so you don’t need to edit them.

#### `orchestrator`

Configures the models that Orchestrator mode uses for planning and execution. Leave a field empty (`""`) to use that role’s default model:

```json
{
  "orchestrator": {
    "planner": "",
    "executor": ""
  }
}
```

*   **`planner`** (string, default `""`): Model label or ID for the Orchestrator planner role.
*   **`executor`** (string, default `""`): Model label or ID for the Orchestrator executor role.

#### `voice`

Stores preferences for [`/voice`](/docs/cli/commands/voice) across sessions. If an older configuration uses the legacy `live` key instead of `voice`, the CLI reads it when `voice` is absent and replaces it with `voice` the next time it saves `settings.json`:

```json
{
  "voice": {
    "voiceMode": "auto",
    "voice": "Fola",
    "fullDuplex": false,
    "volume": 80,
    "playbackSpeed": 1
  }
}
```

*   **`voiceMode`** (string, default `"auto"`): What a bare `/voice` command starts: `"auto"` (starts live voice mode when available, otherwise dictation), `"live"` (starts live voice mode), or `"dictation"` (starts dictation).
*   **`voice`** (string, default `""`): Spoken voice name (`Fola`, `Arlo`, `Cleo`, `Finn`, `Gero`, `Lora`, `Neno`, `Olin`, or `Tari`). When unset, uses `Fola` or the voice shared with Antigravity App.
*   **`fullDuplex`** (boolean, default `false`): Leaves the microphone open while the agent speaks.
*   **`volume`** (integer, `0`–`100`): Voice output volume percentage (`0` for silent). Omit to use the volume shared with Antigravity App.
*   **`playbackSpeed`** (number, default `0`): Voice playback speed multiplier. Omit or set to `0` for `1x`.

### Custom status lines and terminal titles

For advanced TUI environment integrations, you can toggle active metrics or deploy custom scripts to generate dynamic status bars and modify your terminal window titles:

*   **[Status line customization](/docs/cli/statusline)**: Learn how to manage the status indicator panel and construct custom formatted status line shell scripts.
*   **[Terminal title customization](/docs/cli/title)**: Learn how to toggle window title outputs and pipe live agent states into your window headers.

### Keybindings configuration

You can customize almost all keyboard shortcuts in the TUI by mapping keys to specific workspace commands.

#### Keybindings file location

Custom maps are stored alongside your primary settings profile:

```text
~/.gemini/antigravity-cli/keybindings.json
```

#### Format and customization

The JSON structure maps a single TUI command action to an array of hotkey sequences:

```json
{
  "cli.clear_screen": ["ctrl+l"],
  "prompt.insert_newline": ["shift+enter", "ctrl+j"],
  "edit.open_editor": ["ctrl+g"]
}
```

To completely disable a default hotkey, map its action to an empty array `[]`. If your JSON schema is malformed or invalid, the CLI falls back to system defaults for those specific actions and loads the remaining valid mappings.

Note

**Protected keys**: The system protects three navigation actions, which you can’t disable: `cli.exit` (Ctrl + D), `cli.escape` (Esc / Ctrl + C), and `cli.enter` (Enter).

#### Restoring defaults

To revert all keys back to system defaults, delete the keybindings profile:

```bash
rm ~/.gemini/antigravity-cli/keybindings.json
```

### Next steps

Now that you configured your environment, review security controls and extensibility options:

*   **[Permissions and sandbox](/docs/sandbox)**: Manage secure execution containment boundaries.
*   **[Plugins and skills](/docs/plugins)**: Create your own custom skills and import legacy plugins.
*   **[CLI reference](/docs/cli/reference)**: Access quick reference sheets listing all configuration options, commands, and default key maps.

## Antigravity IDE

Configure how the Antigravity agent interacts with your environment, executes commands, and secures your workspace.

### Command execution and file access

#### Terminal command auto execution

Controls how the agent executes generated shell commands:

*   **Request Review**: The agent always prompts for confirmation before executing any terminal command (except those explicitly added to your configurable allowlist).
*   **Always Proceed**: The agent executes commands automatically without prompting (except those explicitly added to your configurable denylist). High autonomy, high risk.

#### Agent non-workspace file access

Allows the agent to view and edit files outside active project folders:

*   By default, the agent only has access to the folders inside your project and the local app data directory `~/.gemini/antigravity-ide/` (which contains artifacts, knowledge items, and configuration files).
*   Enforcing this boundary protects your local sensitive data. Enable non-workspace access with caution.

### Strict mode

Strict mode provides enhanced security controls for the agent, allowing you to restrict its access to external resources and sensitive operations. When strict mode is enabled, several security measures are enforced to protect your environment.

#### Browser URL allowlist and denylist

In strict mode, the agent’s ability to interact with external websites is governed by the browser’s allowlist and denylist. This applies to:

*   **External Markdown images**: The agent only renders images from URLs that are allowed.
*   **Read URL tool**: The Read URL tool only auto-executes for allowed URLs.

#### Terminal, browser, and artifact review policies

Strict mode enforces the following behavior for terminal, browser, and artifact interactions:

*   **Terminal auto execution**: Set to “Request Review”. The agent always prompts for permission before executing any terminal command. The terminal allowlist is ignored when strict mode is enabled.
*   **Browser JavaScript execution**: Set to “Request Review”. The agent always prompts for permission before executing JavaScript in the browser.
*   **Artifact review**: Set to “Request Review”. The agent always prompts for confirmation before acting on plans laid out in artifacts.

#### File system access

Strict mode restricts the agent’s access to the file system to ensure it only interacts with authorized files:

*   **Respect .gitignore**: The agent respects `.gitignore` rules, preventing it from accessing ignored files.
*   **Workspace isolation**: Access to files outside the workspace is disabled. The agent can only view and edit files within the designated workspace.

### Terminal sandboxing

Sandboxing provides kernel-level isolation for terminal commands executed by the agent. When enabled, commands run in a restricted environment with limited file system and network access, protecting your system from unintended modifications.

Sandboxing is currently disabled by default, but this may change in future releases. It is supported on macOS and Linux. On macOS, it leverages Seatbelt (`sandbox-exec`), Apple’s kernel-level sandboxing mechanism. On Linux, it uses kernel namespaces for process isolation.

#### Enabling sandboxing

You can enable or disable sandboxing in Antigravity user settings. Toggle “Enable Terminal Sandbox” to turn sandboxing on or off. When enabled, you can also control network access separately using the “Sandbox Allow Network” toggle.

![Sandbox settings toggles](/assets/image/docs/sandbox-settings-toggle.png)

#### Restrictions

When sandboxing is enabled, the agent’s terminal commands are subject to the following restrictions:

*   **File system**: Commands can only write to your designated workspace directory and essential system locations. This prevents the agent from accidentally deleting or modifying files outside your project.
    
    ![File system operation blocked by sandbox](/assets/image/docs/sandbox-filesystem-denied.png)
    
*   **Network access**: Network connectivity can be independently controlled. Use the “Sandbox Allow Network” toggle in Antigravity user settings to allow or deny network access while maintaining file system restrictions.
    

Here’s an example of a command being blocked due to network restrictions:

![Sandbox network denial example](/assets/image/docs/sandbox-network-denied.png)

#### Interaction with strict mode

When strict mode is enabled, sandboxing is automatically activated with network access denied. This ensures maximum protection when operating in a strict environment.

![Sandbox settings in strict mode](/assets/image/docs/sandbox-secure-mode-settings.png)