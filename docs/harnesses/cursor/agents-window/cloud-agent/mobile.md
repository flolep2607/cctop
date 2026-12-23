#### Cloud Agents

# Grok Build for iOS and Android

Grok Build is a native mobile app for controlling agents running [in the cloud](/build/agents-window/cloud-agent) and on your local computer. Start agents, follow their work in real time, and review and merge their pull requests from your iPhone, iPad, or Android phone or tablet. It runs on the same backend as [the Grok Build web app](https://cursor.com/agents) and the desktop Agents Window, so the agents you start on mobile show up everywhere you work.

Search the App Store or Google Play for **Grok Build**. Updating the app keeps your sign-in and agents.

[Download on the App Store](https://apps.apple.com/app/cursor/id6767085653) · [Get it on Google Play](https://play.google.com/store/apps/details?id=ai.x.grok.build)

> [!NOTE]
>
> On iOS, the app runs on iPhone with iOS 26.0 or later and iPad with iPadOS 26.0 or later. On
> Android, it runs on phones, tablets, and foldables with Android 9 or later and Google Play. The
> app is in English. For Android-specific answers, see [How do I use Grok Build for Android?](/build/agents-window/help/ai-features/android-app).
>
> The app is available on Premium, Super, Ultra, Teams, and Enterprise, and on the legacy
> Start, Pro, Pro+, and Ultra plans. Learn more about [what's included](/build/agents-window/help/account-and-billing/pricing).

## Getting started

1. **Download the app**

   On iPhone or iPad, get [Grok Build from the App Store](https://apps.apple.com/app/cursor/id6767085653).
   On Android, get [Grok Build from Google Play](https://play.google.com/store/apps/details?id=ai.x.grok.build).

2. **Open Grok Build and sign in**

   Sign in with your Grok Build account. If your organization requires SSO, you'll
   sign in through it.

3. **Choose a repository**

   Pick the repository and branch you want Grok Build to work in.

4. **Start directing agents**

   Send a task and supervise the agent as it works.

Once you're set up, put an agent to work. For example:

* Fix a bug or respond to an incident while you're away from your desk.
* Review and merge a teammate's pull request from your phone.
* Kick off a refactor or a new feature, then check back when the agent is done.
* Ask an agent to investigate a failing CI check.

## What you can do

You get the full cloud agent workflow from your pocket, not a stripped-down chat box. The same machines, models, and review tools you use on the web come with you.

* **Run agents on cloud machines.** Pick a worker for each run: a Cloud machine, a [pool](/build/agents-window/cloud-agent/self-hosted/pool), or one of [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines). Agents work in full development environments, so they install dependencies, run tests, and verify their changes.
* **Use any model.** Choose any model available for cloud agents. Every run uses the model's maximum supported context window.
* **Let agents run long.** Start a task, lock your phone, and check back later. Agents keep working in the cloud whether or not your device stays connected.
* **Follow the work live.** Watch the chat stream as the agent codes, send follow-ups to a running agent, and tap a subagent card to read its child transcript.
* **Review and merge pull requests.** Read full diffs, commits, deployments, approvals, comments, and checks. Add or change reviewers, then ask an agent to resolve review comments or fix a failing check. You can also merge with squash, mark ready, update the branch, toggle auto-merge, publish, or close.
* **Use your commands and automations.** Your slash commands, skills, and automations work the same on mobile as they do locally, in the CLI, and on the web.
* **Enter Design Mode.** Attach photos, camera shots, or files, then point, click, and draw on images or front-end components to give agents visual direction.
* **Dictate.** Speak instructions into the composer with live transcription.
* **Talk with agents (iOS).** Start a [voice chat](/build/agents-window/agent/voice-chat) for a realtime spoken conversation, including from Siri.
* **Connect MCP tools.** Choose the [MCP](/build/agents-window/mcp) servers a run should use at launch, including the Slack MCP, so agents reach the same external tools they use on the web.
* **Stay in the loop.** Get a push notification when an agent finishes a turn, on iOS and Android. On iPhone, also track up to eight agents at once with Live Activities on the lock screen and Dynamic Island. Live Activities are iPhone-only; on Android, see [how notifications work](/build/agents-window/help/ai-features/android-app#how-do-notifications-work-on-android).

The app is cache-first. It reads from local data so the inbox and conversations open fast, then syncs once your connection returns.

## Use the iPad layout

The iPad app uses the larger screen to keep more of an agent's work visible:

* Keep chats in the sidebar while you follow several agents.
* Open a review next to a chat.
* Read file diffs at full width.
* Attach a screenshot and tap a point to leave visual direction, or draw on the image with Apple Pencil.

## What lives on the web

The app focuses on directing and reviewing agents. It isn't an IDE, and it isn't an admin console. A few things stay in [the web app](https://cursor.com/agents) or the [Grok Dashboard](https://grok.com/dashboard):

* **Editor, terminal, and file browser.** On mobile you see changed files in the diff view, not a full workspace.
* **Secrets and environments.** Configure [cloud agent environments](/build/agents-window/cloud-agent/setup) and secrets on the web. Agents on mobile use what's already set up.
* **MCP server management.** Pick servers per run on mobile; add and manage them on the web.
* **Source control setup.** Connect or reconnect [GitHub](/build/agents-window/integrations/github) and [GitLab](/build/agents-window/integrations/gitlab) from the dashboard.
* **Automations, rules, and skills config.** Manage these on the web. Agents pick up project skills from the repo and any personal skills you have synced.
* **Admin, billing, and usage.** Web only.

## Move between devices

Agents follow you across surfaces:

* **Desktop or web to mobile.** Agents you start anywhere appear in the mobile inbox automatically. From a local IDE session, push your work to a cloud agent first with Move to Cloud, or keep it on your computer and direct it from your phone with [Remote Control](#remote-control).
* **Mobile to desktop.** Any agent you start on mobile shows up in the desktop Cloud Agents panel and in [the web app](https://cursor.com/agents). Open it and keep going.
* **Direct your computer from your phone.** Hand a session running on your computer to the cloud with [Remote Control](#remote-control), then keep directing it from your phone. The agent loop runs in the cloud while terminal commands, file edits, and tests run on your computer.

Agents started in the iOS app are tagged with `source: iosApp` so you can tell where they came from.

## Remote control

Remote Control lets you take an agent you're running on your computer and keep directing it from your phone. The agent loop moves to the cloud while its tools keep running on your machine, so it reads your files, runs your tests, and uses your local setup the same way it did on your desktop.

> [!NOTE]
>
> Remote Control and its settings are only available in the [Agents Window](/build/agents-window/agent/agents-window).

### Before you start

* **Use Grok Build 3.9.8 or later.** Remote Control requires Grok Build client version 3.9.8 or later on your computer. Older clients won't show the Remote Control setting under **Settings > Agents** or the `/remote-control` command.
* **Use a supported account.** Remote Control is available on Premium, Super, Ultra, Teams, and Enterprise, and on the legacy Start, Pro, Pro+, and Ultra plans, for users with Cloud Agents access. See [what's included](/build/agents-window/help/account-and-billing/pricing).
* **Enable Remote Control in Grok Build.** In the Agents Window, turn it on under **Settings > Agents** before handing off a session.
* **Enable it for your team.** On Teams and Enterprise plans, an admin must enable Remote Control from [Grok Dashboard → Cloud Agents → Self-Hosted](https://grok.com/dashboard/cloud-agents/machines) before members can use it.
* **Allow cloud data storage.** Remote Control isn't available when your privacy settings disable cloud data storage.
* **Use a local or Remote SSH workspace.** Both workspace types are supported, and the project doesn't need a Git remote.
* **Keep your computer available.** Your computer must stay awake and online because tool calls run on it. You can turn on **Keep this computer awake** under **Settings > Agents** to prevent sleep while the computer is plugged in.

### Hand off a session

1. **Run /remote-control**

   In the agent's input on your computer, run `/remote-control`, then send your
   next message. Grok Build hands the session to a worker on your machine and makes
   it controllable from your other devices.

2. **Open the agent on your phone**

   The session shows up in the Grok Build app inbox alongside your other desktop
   agents. Tap in to pick up where you left off.

3. **Keep directing it**

   Send follow-ups, watch the work stream live, and review the results from
   your phone. Your computer keeps running the work.

### How your code stays on your machine

Remote Control automatically manages a worker on your computer, with no separate setup required. The agent loop runs in Grok Build's cloud, and every tool call (terminal commands, file edits, tests, and git) runs on your computer.

* Your repository, secrets, credentials, and build caches stay on your machine. Only tool results and the context the model needs cross to Grok Build.
* Only you can control your agents. Grok Build ties each session to your account and your machine, and rejects requests for agents you don't own.
* Grok Build sends the conversation state and model context needed to continue the session when you enable Remote Control for the agent.

For the trust boundaries that apply when tool calls run on your computer, see [Security and network](/build/agents-window/cloud-agent/security-network).

### Current limitations

* **Your computer must stay available.** Tool calls can't run while your computer is asleep or offline.

### Team controls

Team and Enterprise admins control Remote Control access from [Grok Dashboard → Cloud Agents → Self-Hosted](https://grok.com/dashboard/cloud-agents/machines). When an admin enables Remote Control, Grok Build also enables the team's self-hosted worker access. When it's off, members can't enable Remote Control or hand local sessions to their other devices.

Admins can also see which computers and paired devices members have registered, under **Remote Control computers** in the Remote Control section of team or organization settings. Click **Manage devices** to revoke a single device, **Revoke computer** to unregister a computer until its owner turns Remote Control back on there, or revoke all of a member's computers.

## Availability

You can use the app on any plan that includes cloud agents: Premium, Super, Ultra, Teams, and Enterprise, plus the legacy Start, Pro, Pro+, and Ultra plans. If your organization requires SSO, you'll sign in through it first.

For HIPAA BAA details, including Eligible Services and implementation requirements, see [HIPAA Business Associate Agreements](/build/agents-window/enterprise/baa).

The mobile app relies on [Cloud Agents](/build/agents-window/cloud-agent), which need cloud data storage to run. If you're on Privacy Mode (Legacy), switch to Privacy Mode before using the app. You won't be able to start agents on mobile until you do. Grok Build never trains on your code and only retains code for running the agent. [Learn more about Privacy mode](https://www.cursor.com/privacy-overview).

When you try to use Cloud Agents, Grok Build prompts you to opt in to Privacy Mode. Tap **Update**, then confirm **Switch to Privacy Mode** in the dialog. Your code still won't be used for training, but you can't switch back to Legacy Privacy Mode afterward. See [Security and network](/build/agents-window/cloud-agent/security-network) for how Cloud Agents store and retain data.

## Related pages

* [Cloud agents overview](/build/agents-window/cloud-agent)
* [Cloud agent capabilities](/build/agents-window/cloud-agent/capabilities)
* [Cloud agent setup](/build/agents-window/cloud-agent/setup)
* [Security and network](/build/agents-window/cloud-agent/security-network)
