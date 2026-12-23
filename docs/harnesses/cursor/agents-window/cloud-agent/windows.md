#### Cloud Agents

# Windows Cloud Agents

Cloud Agents can also run on Windows, each on its own isolated Windows virtual machine. Use them to build and test Windows apps, reproduce Windows-only bugs, and drive Windows desktop software with [computer use](/build/agents-window/cloud-agent/capabilities#computer-use).

They use the same [environments](/build/agents-window/cloud-agent/setup), [Builds](/build/agents-window/cloud-agent/builds), and secrets as Linux Cloud Agents; the environment's platform decides which one an agent runs.

> [!NOTE]
> Beta
>
> Windows Cloud Agents are in beta. Behavior, [pricing, and limits](#pricing-and-limits) may change.

## Getting started

[]()

Start a Windows agent from the [Agents Window](/build/agents-window/agent/agents-window).

1. **Pick a project**

   In a new agent, choose **Start from scratch**, a repository, or a cloud environment.

2. **Run in the cloud**

   In the menu next to the branch, select **Cloud** under **Run on**.

3. **Choose Windows**

   Select the OS button next to **Cloud** (it shows **Ubuntu** by default), then select **Windows**.

4. **Send your task**

   Type your task and send it.

With **Start from scratch**, the agent's machine has no repository, because Grok Build doesn't create a draft repository on Windows. If you pick a repository that has no environment, Grok Build creates a Windows environment for it with no setup scripts, and agents started for that repository from Slack, GitHub, Linear, or automations can then run on Windows too.

If the repository already has an environment, the OS selector shows that environment's OS. Switch it to **Windows** to reuse or create a Windows environment for the repository. If you pick a saved cloud environment instead of a repository, the OS selector is locked to that environment's OS; to change it, see [Create a Windows environment](#create-a-windows-environment).

## Create a Windows environment

Set the platform in the dashboard or in a committed `.cursor/environment.json`. Either way, the environment needs a successful Build before agents get your setup.

### In the Cloud Agents dashboard

1. **Create the environment**

   In the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents), select **New environment**, pick your repositories, and name it.

2. **Set the platform**

   Set **Platform** to **Windows**. If you don't see **Platform**, set **environment.json location** to **None**.

3. **Choose who sets it up**

   Select **Start agent** to let an agent set it up, or **Skip & save** to set it up yourself. If **Start agent** isn't shown, select **Save**.

4. **Add scripts and secrets**

   If you set it up yourself, add your scripts and secrets; see [Scripts on Windows](#scripts-on-windows).

5. **Run a Build**

   Save your changes to start a Build, and follow it under **Builds**.

To switch an existing environment, open it and set **Platform** to **Windows**. This removes any Dockerfile, image, or snapshot.

### In code with environment.json

Commit a `.cursor/environment.json` that sets `"platform": "windows"`, then create an environment from that repository and set its **environment.json location** to the file:

```json
{
  "platform": "windows",
  "install": "pnpm install --frozen-lockfile",
  "terminals": [{ "name": "Web app", "command": "pnpm dev" }]
}
```

How `platform` works:

* **Values**: `"ubuntu"`, `"windows"`, or `"macos"`. Without `platform`, the environment runs Ubuntu.
* **Not allowed on Windows**: `build`, `image`, and `snapshot`. Put your setup in `baseInstall` and `install` instead; see [How Windows builds work](#how-windows-builds-work).
* **`shell`** (Windows only): `"powershell"`, the default, or `"bash"` to run your commands in Git Bash.
* **`baseInstall`**: the base layer of a Windows environment, in place of a Dockerfile, image, or snapshot.
* **Which setting wins**: when an environment reads a committed file, the file decides the platform, not the dashboard.

## The Windows machine

Every Windows agent runs on its own virtual machine. The table shows what's installed on it and which shell runs your environment's commands. To adapt Linux scripts, see [Scripts on Windows](#scripts-on-windows).

| Area | Windows Cloud Agents |
| :-- | :-- |
| Operating system | Windows Server 2022 Datacenter |
| Installed tools | Git for Windows, winget, 7-Zip, Node.js (with pnpm and Yarn), Python 3, GNU make, FFmpeg, GitHub CLI (`gh`), jq, ripgrep, CMake, Go, and Java 21 |
| `baseInstall`, `install`, `start`, and `terminals` | Windows PowerShell 5.1 by default; Git Bash with `"shell": "bash"` |
| Agent's shell | Windows PowerShell 5.1 |
| Repositories | `C:\agent\repos\<repo>` |

## Scripts on Windows

Your `baseInstall`, `install`, `start`, and `terminals` commands run in Windows PowerShell 5.1 by default. Set `"shell": "bash"` to run them in Git Bash instead.

### Choose a shell

Cross-platform tools such as `npm`, `pnpm`, `pip`, and `go` work in either shell. Linux-only commands such as `apt-get` don't; install Windows tools with winget or the vendor's installer instead.

### Catch failed steps

PowerShell keeps going after a program fails, and only the last program's exit code reaches the Build, so a failed step can look like a successful Build. Check the exit code after each program:

```powershell
pnpm install --frozen-lockfile
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
pnpm build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

### Run installers as administrator

Installers that ask for administrator rights elevate without a prompt. Windows Server 2022 has no `sudo`; to elevate your own step, start it with `Start-Process -Verb RunAs -Wait -PassThru` and check the exit code. For MSI installers, `3010` also means success:

```powershell
$p = Start-Process msiexec.exe -ArgumentList '/i', 'build-tools.msi', '/qn' -Verb RunAs -Wait -PassThru
if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) { exit $p.ExitCode }
```

### Allow download hosts

If the environment uses a network allowlist, add your installers' download hosts to it. winget downloads from `cdn.winget.microsoft.com`. See [Secrets and network](#secrets-and-network).

## How Windows builds work

Windows Builds work as they do on Linux; see [Cloud Agent builds](/build/agents-window/cloud-agent/builds). Each Windows Build:

1. Starts from Grok Build's Windows image.
2. Clones your repositories.
3. Runs `baseInstall`.
4. Runs `install`.
5. Saves the disk.

Considerations:

* **Before the first successful Build:** Windows agents start from the plain image. They skip your `install` command until a Build succeeds, but the preinstalled tools and computer use still work.
* **Incremental builds:** [incremental builds](/build/agents-window/cloud-agent/builds/incremental) work on Windows too, with one difference; see [Windows environments](/build/agents-window/cloud-agent/builds/incremental#windows-environments).
* **Secrets:** `install` gets the same secrets as on Linux; see [Secrets and network](#secrets-and-network).

## Secrets and network

Secrets reach your scripts and the agent as environment variables, and `install` gets the same secrets as on Linux; see [How secrets work with builds](/build/agents-window/cloud-agent/builds#how-secrets-work-with-builds). [Network access](/build/agents-window/cloud-agent/security-network#network-access) modes and allowlists apply as they do on Linux. On Windows, the agent's git token is stored inside the VM. HTTP secrets don't apply; see [Feature support](#feature-support).

## Feature support

The table shows which Cloud Agent features work on Windows. For shells, scripts, Builds, and secrets, see the sections above.

| Feature | Windows | Notes |
| :-- | :-- | :-- |
| [Computer use](/build/agents-window/cloud-agent/capabilities#computer-use) and screen recording | Supported | |
| [Remote desktop control](/build/agents-window/cloud-agent/capabilities#remote-desktop-control) | Supported | |
| Shared terminal sessions | Supported | PowerShell and Git Bash |
| Forks | Supported | Processes your `start` command started keep running |
| Hooks in `.cursor/hooks.json` | Supported | Run in PowerShell; team hooks marked only for Linux are skipped |
| Rules and skills | Supported | |
| Snapshots, Dockerfiles, and custom images | Not yet | Use `baseInstall` and `install` |
| Docker | Not yet | Run Docker inside a WSL 2 distribution with [nested virtualization](/build/agents-window/cloud-agent/nested-virtualization), or use a Linux environment |
| WSL 2 | Supported | Turn on [nested virtualization](/build/agents-window/cloud-agent/nested-virtualization) |
| Hyper-V VMs and the Android emulator | Not yet | Use a Linux environment with [nested virtualization](/build/agents-window/cloud-agent/nested-virtualization) |
| HTTP secrets, team header rules, and extra trusted CA certificates | Not yet | Use ordinary secrets |
| AWS IAM roles | Not yet | The agent doesn't start when a role applies |
| Signed commits | Not yet | Pushes to a repository that requires signed commits fail |

## Pricing and limits

Windows Cloud Agents are available on every [plan that includes Cloud Agents](/build/agents-window/models-and-pricing#plans), at no extra cost during beta. Fair use and capacity limits apply, and Grok Build may throttle or restrict abusive usage.

## Troubleshooting

**Why do I see "Windows environments boot a golden disk or a saved snapshot and cannot set build or image"?**

Windows agents boot a prebuilt image, not a Dockerfile or a custom image. Remove `build`, `image`, and `snapshot` from the environment's configuration or from `.cursor/environment.json`, and put your setup commands in `baseInstall` and `install`.

**Why do I see "Windows environments cannot be set up by an agent yet"?**

The setup agent can't set up this environment yet. Configure the environment yourself; see [Create a Windows environment](#create-a-windows-environment).

**Why is the agent running Linux?**

Check that the environment's **Platform** is **Windows**, or that `.cursor/environment.json` on the branch the agent used sets `"platform": "windows"`. Agents started without a chosen environment use the [environment resolution order](/build/agents-window/cloud-agent/configuration-in-code#environment-resolution-order).

**Why is an agent running on Windows?**

Agents started from Slack, GitHub, Linear, or automations use the [environment resolution order](/build/agents-window/cloud-agent/configuration-in-code#environment-resolution-order). A personal or team Windows environment for a repository can make those agents run on Windows. To stop this, open that environment and set **Platform** to **Ubuntu**.

## Related

* [macOS Cloud Agents](/build/agents-window/cloud-agent/macos)
* [Cloud environment setup](/build/agents-window/cloud-agent/setup)
* [Cloud Agent builds](/build/agents-window/cloud-agent/builds)
* [Incremental builds](/build/agents-window/cloud-agent/builds/incremental)
* [Secrets & network](/build/agents-window/cloud-agent/security-network)
* [Nested virtualization](/build/agents-window/cloud-agent/nested-virtualization)
