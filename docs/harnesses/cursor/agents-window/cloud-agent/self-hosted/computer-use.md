#### Cloud Agents

# Computer use and desktop sharing

Computer use lets an agent on a [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted) worker click, type, take screenshots, and drive applications with a UI. Agents can also drive a browser when the worker has Chrome or Chromium installed. It works on macOS, Linux, and x64 [Windows](#windows) workers, for both [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines) and [pools](/build/agents-window/cloud-agent/self-hosted/pool). Desktop sharing lets authorized viewers watch or take control of a Linux agent desktop from Grok Build. For the product behavior on managed Cloud Agents, see [Capabilities](/build/agents-window/cloud-agent/capabilities).

> [!NOTE]
>
> The commands on this page use `cursor-agent worker`, installed from
> `https://cursor.com/install`. Run `cursor-agent update` before you follow this guide. `grok worker`
> doesn't always accept `--computer-use`, `--display`, or `--share-desktop`, so don't substitute it.
> Every other worker option is documented under [Worker command
> reference](/build/agents-window/cloud-agent/self-hosted/worker-reference).

> [!NOTE]
>
> Both features are explicit opt-ins and are never enabled by the server.
> Computer use and desktop sharing (`--share-desktop`) both run on macOS and
> Linux workers. Computer use also runs on x64 Windows workers; desktop
> sharing doesn't. On macOS, sharing shows the machine's real desktop and is
> watch-only unless you allow control.

## Enable computer use

Start the worker with `--computer-use`. Worker flags go before `start`:

```bash
cursor-agent worker --computer-use start
```

Pool workers take the same flag:

```bash
cursor-agent worker --pool gpu --computer-use start
```

What happens next depends on the operating system. On macOS, the worker drives the signed-in desktop session through a helper app called **Cursor Computer Use**, and you grant it two macOS privacy permissions. On Linux, the worker uses an X11 display and needs desktop packages installed first. On Windows, the worker drives the signed-in desktop session through the same helper, with no permissions to grant; see [Windows](#windows).

On Enterprise teams, an admin can turn computer use off with the **Computer Use** switch under **MCP Configuration** in [team settings](https://grok.com/dashboard/workspace-settings?section=mcp-configuration). The switch is on by default. While it's off, or while all MCP servers are disabled for the team, agents on your workers start without computer use, even when the worker runs with `--computer-use`.

## macOS

On macOS, computer use runs through **Cursor Computer Use**, a small helper app the CLI manages for you. It clicks, types, and captures the screen of the desktop session the worker runs in. The Grok Build desktop app is not required on the worker.

* **Installed by the CLI.** The first `cursor-agent worker --computer-use start` on a Mac downloads Cursor Computer Use from `downloads.cursor.com` and installs it as `~/.cursor/cursor-computer-use/Cursor Computer Use.app` when it is missing.
* **One app identity.** Bundle identifier `co.anysphere.cursor-computer-use`, signed with Apple Team ID `DCNK4UB866`. This is a different app from **Cursor Agent Helper** (`co.anysphere.cursor.agent-helper`), which `--share-desktop` uses.
* **Needs a signed-in desktop.** The worker uses the login GUI session of the macOS user that runs it. `--display` and virtual displays are Linux only.
* **Needs two permissions.** macOS requires **Accessibility** (to move the mouse and type) and **Screen Recording** (to take screenshots) for Cursor Computer Use. The worker doesn't check or request these for you. Until you grant them, the agent's clicks and screenshots fail.

### Install Cursor Computer Use

1. **Start the worker with computer use**

   Sign in to the Mac as the user that will run the worker, then start it:

   ```bash
   cursor-agent worker --computer-use --name "build-mac-01" start
   ```

   For a pool worker, add `--pool`:

   ```bash
   cursor-agent worker --pool --computer-use start
   ```

   The first start installs Cursor Computer Use if it is missing, then macOS prompts for permissions.

2. **Grant Accessibility and Screen Recording to Cursor Computer Use**

   Open **System Settings → Privacy & Security**. Under **Accessibility**, turn on **Cursor Computer Use**. Under **Screen & System Audio Recording** (called **Screen Recording** on older macOS versions), turn on **Cursor Computer Use**.

   Grant the permissions to **Cursor Computer Use**, not to Terminal, your shell, or the Grok Build app. Permissions you already granted to those apps don't carry over. If macOS asks you to quit and reopen the app after granting Screen Recording, stop and restart the worker.

3. **Verify the install and the permissions**

   ```bash
   cursor-agent worker debug
   ```

   The report confirms Cursor Computer Use is installed. It doesn't report permission state, so test that too: start the worker and send a task from [the Grok Build web app](https://cursor.com/agents) that asks the agent to open a browser, visit a page, and take a screenshot. The screenshot shows up in the chat when both permissions are in place.

> [!NOTE]
>
> macOS 15 (Sequoia) and later periodically ask the logged-in user to
> re-confirm Screen Recording for apps that capture the screen directly. If
> screenshots stop working on a long-running worker, look for a pending
> "Allow For One Month" prompt in the GUI session and approve it, then run
> `cursor-agent worker debug` again.

### Grant permissions the right way

Both permissions are granted to a specific app by the signed-in user. A few rules keep the setup working across restarts, updates, and fleets:

* **Grant to Cursor Computer Use.** macOS keys each permission to the app's bundle identifier (`co.anysphere.cursor-computer-use`) and code signing requirement. Granting Accessibility or Screen Recording to Terminal, iTerm, `agent`, Grok Build, or Cursor Agent Helper does nothing for computer use.
* **Grant as the worker's user.** Sign in as the macOS account that runs the worker before you grant permissions or take a snapshot. Screen Recording approvals belong to that user account.
* **Keep a desktop session alive.** The worker needs a signed-in GUI session. On machines that reboot unattended, turn on automatic login for the worker's user and keep the display awake in **System Settings → Lock Screen** and **Energy**.
* **Let the CLI manage the app.** Install and update Cursor Computer Use only through `cursor-agent worker --computer-use start`. Don't copy, re-sign, or rebuild the app; a changed signing identity makes macOS treat it as a new app and your grants stop applying.
* **Re-test after changes.** After a macOS upgrade or a CLI update that replaces Cursor Computer Use, run a screenshot task again.

> [!WARNING]
>
> Don't script around the prompts. Editing the macOS privacy database or
> disabling System Integrity Protection breaks the protections your Mac relies
> on and isn't supported. Use System Settings or an MDM profile instead.

### Use an app bundle you deploy

If your MDM or imaging process already places Cursor Computer Use on the machine, point the worker at that bundle instead of letting the CLI download one. Set `CUA_SERVICE_APP` in the environment of the `cursor-agent worker` process (for example, in the launchd plist that starts it) to the path of the `.app` bundle. The worker uses that bundle and skips the download.

Grants follow the app's code-signing identity and install location. If you point `CUA_SERVICE_APP` at a bundle in a different location, or swap in a build signed with a different identity, macOS treats it as a new app and asks for Accessibility and Screen Recording again.

### Manage permissions with MDM

If your Macs are enrolled in an MDM, build a Privacy Preferences Policy Control (PPPC) profile for Cursor Computer Use. Grok Build doesn't ship a `.mobileconfig` today. Apple limits what a profile can do for each permission:

| Permission | Profile support | What to do |
|---|---|---|
| Accessibility | A profile can allow it silently on most macOS versions. Apple deprecates silent allow for Accessibility starting with macOS 26.2. | Set `Allowed` for `co.anysphere.cursor-computer-use` under the `Accessibility` service. On macOS 26.2 and later, plan for a user to approve it in System Settings. |
| Screen Recording | A profile can't allow it. Apple requires a person to approve it in System Settings. | Set `AllowStandardUserToSetSystemService` for `co.anysphere.cursor-computer-use` under the `ScreenCapture` service so a standard (non-admin) user can approve it without an administrator password. |

Each payload entry needs the bundle identifier, the Team ID (`DCNK4UB866`), and the code requirement. Read the code requirement from the app the CLI installed so it matches the build you ship:

```bash
codesign -d -r - ~/.cursor/cursor-computer-use/Cursor\ Computer\ Use.app
```

Because Screen Recording always needs a human approval, plan for one approval per image rather than one per machine. See the next section.

### Prepare a fleet: grant once, then image

Permissions persist on the machine, so grant them once on a template Mac, prove they work, and snapshot it. Every worker restored from that image comes up with computer use ready, as long as the app, its path, and the logged-in user stay the same. The pattern is grant, verify, snapshot.

1. **Prepare the template**

   Sign in as the worker's user. Install the CLI and sign in or set the pool API key. Enable automatic login for this user so the desktop session exists after a reboot.

2. **Install and grant**

   Run `cursor-agent worker --computer-use start` once so the CLI installs Cursor Computer Use. Grant Accessibility and Screen Recording to Cursor Computer Use, or push your PPPC profile and approve Screen Recording. Stop the worker.

3. **Verify**

   ```bash
   cursor-agent worker debug
   ```

   Confirm the report shows Cursor Computer Use installed. Then start the worker and run a task that takes a screenshot and clicks something in an app. Continue only when the screenshot comes back and the click lands; `cursor-agent worker debug` alone doesn't prove the permissions are granted.

4. **Snapshot**

   Take the VM snapshot or disk image from this state. Restore it for each worker and start the worker with `--computer-use` under `launchd` or your process manager.

Re-grant and re-snapshot when:

* A CLI update replaces Cursor Computer Use with a build whose signing identity changed. Screenshots and clicks fail until you grant again.
* The worker runs as a different macOS user than the one that granted the permissions.
* You upgrade the template to a new macOS major version. Run the screenshot test again and grant again if it fails.

## Linux

On Linux, computer use uses an X11 display. The worker reuses a display you already run, or creates its own.

### Install dependencies

On each Linux worker, install the desktop packages. Grok Build does not install system packages for you:

```bash
sudo apt-get install -y --no-install-recommends \
  dbus-x11 ffmpeg tigervnc-standalone-server \
  x11-utils x11-xserver-utils xdotool xfce4
```

`xdotool`, `ffmpeg`, and the X11 utilities are always required. `tigervnc-standalone-server` and `xfce4` are needed when the worker creates a desktop itself: the managed display for computer use on headless machines, and the isolated desktop for desktop sharing.

Install Chrome or Chromium (optional, recommended) for browser computer use.

For [pools](/build/agents-window/cloud-agent/self-hosted/pool), bake the packages into your worker image so every machine comes up ready.

### Choose the X11 display

The worker resolves the display for computer use in this order:

1. **`--display <display>`.** Require an existing X11 display, for example `:0`. If the display isn't reachable, worker start fails instead of falling back.
2. **Inherited `DISPLAY`.** Without `--display`, the worker reuses a reachable `DISPLAY` from its environment. If it isn't reachable, the worker falls back to a managed desktop.
3. **Managed desktop.** With no display configured, the worker starts its own TigerVNC desktop running an Xfce session. This is the default on headless machines and needs the `tigervnc-standalone-server` and `xfce4` packages.

```bash
# Reuse a desktop you already run
cursor-agent worker --computer-use --display :0 start

# Let the worker create a managed desktop (headless machines)
cursor-agent worker --computer-use start
```

A worker inside WSL is the exception: without `--display` it never uses a Linux desktop. In WSL 2 on an x64 machine it drives the Windows desktop; on arm64 or in WSL 1 it starts without computer use. See [Workers in WSL](#workers-in-wsl).

### Share the agent desktop

Desktop sharing is separate from computer use and works on Linux and macOS workers. To let authorized viewers watch or control the worker's desktop from Grok Build, add `--share-desktop`:

```bash
cursor-agent worker --computer-use --share-desktop start
```

`--share-desktop` takes an optional mode: `view` or `view_and_control`. In `view`, viewers watch the desktop live but can't send mouse or keyboard input, and Grok Build doesn't offer them **Take control**. In `view_and_control`, viewers can take control. Without a mode, the default depends on what the platform shares:

* **Linux** defaults to `view_and_control`. The worker shares an isolated agent desktop it creates, not the machine's own session, and needs `tigervnc-standalone-server`. A fail-closed input filter on the machine enforces control, and clipboard transfer stays blocked.
* **macOS** defaults to `view`, because the worker shares the machine's real desktop: the login session of the user running the worker, including every app and window on screen. Pass `--share-desktop view_and_control` to let viewers drive it. The worker installs **Cursor Agent Helper** for sharing from `downloads.cursor.com`. Grant it **Screen Recording**, and **Accessibility** too for `view_and_control`, in System Settings → Privacy & Security. Sharing also needs a signed-in desktop for that user and an unlocked screen. `--computer-use` isn't required.

Pixels leave the machine only through the worker's existing outbound connection. No inbound ports open.

\[Figure: A worker's desktop shared in Grok Build beside the agent's thread: the agent fills in a signup form in the worker's browser while you watch, with Take control to drive it yourself.]

## Windows

> [!NOTE]
>
> Computer use on Windows needs an x64 machine. Windows on arm64 isn't
> supported yet: a worker there starts without computer use.

On Windows, computer use runs through **Cursor Computer Use**, a helper app the CLI installs for you. The agent has no desktop of its own: it drives the session the worker runs in, as the Windows user that started it.

* It can click and type into anything that user can, on the primary monitor.
* Anything on that monitor can end up in a screenshot. Screenshots are sent to Grok Build and saved on the worker in `%TEMP%\computer-use`.
* The desktop isn't reset between agents: open windows, the clipboard, and browser sign-ins carry over.

Use a dedicated machine or VM and a dedicated Windows account.

### Windows requirements

* Windows 10 version 2004 or later, Windows 11, or Windows Server 2022 or later, on an x64 machine.
* `cursor-agent` version `2026.12.04` or later. Check with `cursor-agent.cmd --version`.
* A signed-in desktop session that stays unlocked and connected. SSH sessions, Windows services, and containers have no desktop. While the session is locked, or its Remote Desktop connection is disconnected, computer-use calls are refused.
* [Git for Windows](https://git-scm.com/download/win), including Git Bash.
* Outbound HTTPS to `downloads.cursor.com`. The first start installs the helper from there for the current user, with no administrator rights.

Locked-down machines can block the worker or the helper:

* **Antivirus, AppLocker, or WDAC.** Allow `cursor-cua-sidecar.exe`, signed by "Anysphere, Inc.". The CLI's other files are unsigned, except `node.exe`, so you may need to allow them too.
* **Smart App Control.** It blocks the CLI, so use a machine where it's already off. Don't turn it off to try computer use: Windows doesn't let you turn it back on.
* **Group Policy.** A policy that turns off PowerShell script execution, or allows only signed scripts, stops the worker.

### Start a Windows worker

1. **Open PowerShell on the signed-in desktop**

   Sign in as the Windows user that will run the worker and open PowerShell. Don't run it as administrator: an elevated worker lets agents drive administrator windows.

2. **Start the worker with computer use**

   ```powershell
   cursor-agent.cmd worker --computer-use --name "win-desktop-01" start --verbose
   ```

   Type `cursor-agent.cmd`, not `cursor-agent`: PowerShell can refuse the bare name with `running scripts is disabled on this system`. For a [pool worker](/build/agents-window/cloud-agent/self-hosted/pool#enable-computer-use), add `--pool`.

3. **Wait for computer use, then start an agent**

   Wait for the line `Computer use enabled (--computer-use)`, which `--verbose` prints. An agent started before that line has no computer-use tools, so start a new agent once it appears.

4. **Test with a real task**

   From [the web app](https://cursor.com/agents), ask the agent to open Notepad, type a line, and take a screenshot. If it doesn't work, see [Verify the setup](#verify-the-setup).

To turn computer use off, restart the worker without `--computer-use`.

### What the person at the machine sees

While an agent drives the desktop, a bar at the bottom of the screen reads "Cursor is using your computer" and has a square stop button. The bar stays up until the agent's desktop task finishes.

* To pause computer use, click the stop button, or press Ctrl+Alt+Esc while the agent isn't typing. The bar changes to "You stopped Cursor. Resume?", and the agent's computer-use calls are refused, screenshots included.
* Pausing doesn't end the agent: it can still run shell commands on the machine. To end it, stop the agent in Grok Build.
* Only the resume button lifts the pause. A new message, another agent, or a worker restart doesn't. Click the triangle resume button on the paused bar, and if the agent's turn has already ended, send it a message to continue.
* A task that only takes screenshots shows no bar, so it can't be paused this way. Stop the agent in Grok Build instead.
* The bar is hidden from screen capture. It doesn't appear in the agent's screenshots, and you won't see it through a remote view that captures the screen.

### Windows limits

* The agent can't drive the lock screen, a User Account Control prompt, or an administrator window.
* One desktop task runs at a time. A second agent's computer-use calls wait up to a minute, then are refused as busy.
* `--share-desktop`, `--display`, and screen recording aren't available.

### Workers in WSL

In a WSL 2 distribution on an x64 machine, a worker started with `--computer-use` drives the Windows desktop. Start it as `cursor-agent` from a WSL terminal on the signed-in desktop, and keep that terminal open.

* To drive a Linux desktop inside WSL instead, pass `--display <display>`, for example `--display :0`.
* On arm64 or in WSL 1, a worker without `--display` starts without computer use.

## Verify the setup

Run the preflight report:

```bash
cursor-agent worker debug
```

On macOS, the report shows whether Cursor Computer Use is installed. It doesn't check Accessibility or Screen Recording, so verify those with a real task: ask the agent to take a screenshot and click something. On Linux, the report checks each required binary, whether the configured display is reachable, and whether the worker can fall back to a managed desktop.

On Windows, run `cursor-agent.cmd worker --computer-use debug` from the signed-in desktop. `Ready` shows whether the worker would offer computer use, `Session` whether the desktop can be driven right now, and `Sidecar` which helper is installed. If `Ready` is `no`, the warning at the end of the report gives the reason.

**Why do screenshots or clicks fail on my Mac worker?**

Run `cursor-agent worker debug` to confirm **Cursor Computer Use** is installed.
If the install failed, check that the worker can reach
`downloads.cursor.com`. If it is installed, the permissions are missing:
grant Accessibility and Screen Recording to **Cursor Computer Use** in
System Settings → Privacy & Security, restart the worker, and run the
task again. The worker doesn't check these permissions for you.

**I granted the permissions to Terminal or Cursor Agent Helper. Why doesn't it work?**

macOS attaches Accessibility and Screen Recording to a specific app. The
worker drives the desktop through Cursor Computer Use
(`co.anysphere.cursor-computer-use`), so that app needs the permissions,
not the terminal that launched `cursor-agent`, the Grok Build app, or
Cursor Agent Helper (`co.anysphere.cursor.agent-helper`), which only handles
`--share-desktop`.

**Can I grant Screen Recording from my MDM without a user clicking anything?**

No. Apple doesn't let a profile allow Screen Recording. A profile can set
`AllowStandardUserToSetSystemService` so a standard user can approve it
without an administrator, and you can approve once on a template Mac and
[snapshot it](#prepare-a-fleet-grant-once-then-image).

**Does the worker need the Grok Build desktop app on macOS?**

No. The CLI installs Cursor Computer Use on its own. Workers commonly run
on Macs with no Grok Build app installed.

## Next steps

* [My Machines](/build/agents-window/cloud-agent/self-hosted/my-machines): connect a personal Mac, Linux, or Windows machine.
* [Pools](/build/agents-window/cloud-agent/self-hosted/pool): shared workers and the full `cursor-agent worker` flag reference.
* [API reference](/build/agents-window/cloud-agent/api/endpoints#workers-and-pools): endpoints for workers, pools, the pending-request queue, and worker tokens.
* [Cloud Agent capabilities](/build/agents-window/cloud-agent/capabilities): desktop and browser control on managed Cloud Agents.
