#### Agent

# Run modes

> [!NOTE]
> On the other surface
>
> This page covers the Agents Window. For the Terminal UI, see [Permissions in the Terminal UI](/build/features/permissions).

Run Modes control how the Grok Build agent runs tool calls, and when Grok Build interrupts you for approval.

Use them to decide how much autonomy the agent gets for shell commands, MCP tools, and Fetch calls. The safest useful setup for most people is **Auto-review**. It runs known-safe calls, sandboxes shell commands when it can, and asks a classifier to review anything else.

## Pick a mode

In the desktop application, go to **Settings > Agents > Approvals & Execution**.

| Mode | What runs without asking | Sandbox | Classifier | Use it when |
| :--- | :--- | :--- | :--- | :--- |
| **Auto-review** | Allowlisted calls run immediately. Other shell commands run in the sandbox when possible. Calls that do not use the sandbox go to the Auto-review classifier. | Yes, for shell commands | Yes | You want fewer prompts with a safety review before higher-risk calls run. |
| **Allowlist** | Actions in your allowlist run without approval. With sandboxing enabled, supported shell commands can run in the sandbox. | Optional, for shell commands | No | You want deterministic behavior with a small set of trusted repeat actions. |
| **Run Everything** | Every tool call runs automatically. | No | No | You accept the risk and want zero prompts. |

## How auto-review works

Auto-review applies to shell, MCP, and Fetch tool calls. Grok Build checks each call in this order:

\[Figure: The execution lifecycle of agent actions on Auto-review mode. On your local machine, allowlisted shell, Fetch, and MCP calls run outside the sandbox. Other shell commands run in the sandbox when they can. Shell commands that can't use the sandbox, sandboxed commands that fail, and other calls go to an LLM classifier on the Grok Build backend. The classifier can run read-only ReadFile, Grep, Glob, and ListDir calls on your machine. Allowed calls run outside the sandbox. For blocked calls, the agent chooses a different approach or asks you to approve the action.]

A shell command "can run in the sandbox" when it works under the sandbox's file and network limits. Commands that need more access, like full network access, writes outside the workspace, or privileged operations, can't use the sandbox, so they go to the classifier instead.

If a sandboxed command fails on a sandbox restriction, such as a permission error, the agent can rerun it outside the sandbox. The classifier reviews that rerun.

Sandboxing is a layer on top of Run Modes for shell commands. It controls where a supported terminal command runs, not whether the mode uses the Auto-review classifier.

The classifier runs on the Grok Build backend. To judge a call, it can make read-only `ReadFile`, `Grep`, `Glob`, and `ListDir` calls on your machine, for example to read a script the command runs.

When the classifier blocks a call, Grok Build can try another approach. If the agent decides that the action makes sense despite what the classifier said, Grok Build will show you an approval prompt.

> [!WARNING]
> Auto-review is not a security boundary
>
> The classifier can make mistakes. It can allow a call you would have blocked, or block a call you would have allowed.

### Auto-review classifier requirements

Auto-review's classifier runs on small Grok Build-managed models. Today it uses [Gemini 3.5 Flash Lite](/build/agents-window/models/gemini-3-5-flash-lite), with Haiku as the fallback.

Enterprise [model access controls](/build/agents-window/enterprise/model-and-integration-management#model-access-control) apply to both. Keep Claude 4.5 Haiku allowed for the team. Allowing it keeps Auto-review available in **Settings > Agents > Approvals & Execution**, and Auto-review uses it for every review when Gemini 3.5 Flash Lite is blocked. Blocking Claude 4.5 Haiku can disable Auto-review there, even when team Run Modes includes it. Members then use Allowlist instead.

If Auto-review is grayed out, enable Claude 4.5 Haiku in [Team Settings → Models](https://grok.com/dashboard/workspace-settings?section=models), fully quit and reopen Grok Build, then check Approvals & Execution again.

> [!NOTE]
>
> Gemini 3.5 Flash Lite is only available in Grok Build as a model for Auto-review. For that reason, enabling it for an organization will not make it available for coding agents.

### Configuring auto-review

Configuration is not required for Auto-review to work well. If there are specific actions you always want to review manually, describe them in plain English.

The easiest way to set this up is to ask the Grok Build agent to do it. Tell it something like "I want every AWS CLI command to go through approval first," and it edits your `permissions.json` for you.

You can also edit the file yourself. Auto-review reads `permissions.json` from two locations:

| Location | Scope |
| :--- | :--- |
| `~/.cursor/permissions.json` | Applies to all project directories on your machine. |
| `<project-dir>/.cursor/permissions.json` | Applies to one project directory. Commit it when the project should share the same guidance. |

If both files exist, Grok Build merges them. Your personal instructions and the project instructions both apply.

Teams can also define a global Auto-review configuration in the dashboard. When a team configuration is defined, it takes priority and Grok Build ignores the user-level and project-level files.

Both local files use the same schema. Each instruction is a plain-English sentence, so a request like "I want every AWS CLI command to go through approval first" maps straight onto `block_instructions`:

```json
{
  "autoRun": {
    "allow_instructions": [],
    "block_instructions": [
      "Every AWS CLI command should go through approval first.",
      "Every command that modifies Kubernetes resources should go through approval first."
    ]
  }
}
```

* `allow_instructions` describe actions Auto-review should lean toward allowing.
* `block_instructions` describe actions Auto-review should lean toward blocking so the agent can choose another path or ask you to approve.

For more on policy design, read [Governing agent autonomy with Auto-review](https://cursor.com/blog/agent-autonomy-auto-review).

## Sandboxing

Sandboxing lets Grok Build run terminal commands without giving them full machine access. A sandboxed command can work in your project, but it cannot freely read protected files, write outside approved paths, or contact arbitrary network destinations.

For the engineering deep dive, read [Implementing a secure sandbox for local agents](https://cursor.com/blog/agent-sandboxing).

> [!NOTE]
> permissions.json and sandbox.json do different jobs
>
> `permissions.json` steers which calls Auto-review runs automatically and which it reviews. `sandbox.json` controls what a sandboxed command can reach, like network domains and extra readable or writable paths. You don't need either file to get started.

| Access | Default sandbox behavior for terminal commands |
| :--- | :--- |
| **Workspace files** | Read and write access inside the workspace. `.cursorignore` can hide files from the agent. |
| **Protected paths** | Grok Build protects paths like `.git/config`, `.git/hooks`, `.vscode`, `.cursorignore`, and sensitive Grok Build config files. |
| **Network** | Blocked by default, then opened by your network mode and [`sandbox.json`](/build/agents-window/reference/sandbox). |
| **Temporary files** | With [Read access](#read-access) set to **System**, sandboxed commands can write to the host's `/tmp` and platform temp directories. With Read access set to **Workspace**, they get a private temp folder for the project in `$TMPDIR` instead, and that folder keeps its files between commands. Set `disableTmpWrite` to `true` in `sandbox.json` to turn off temp writes in both modes. With Workspace on Linux, set [`privateTmp`](/build/agents-window/reference/sandbox#temporary-files) to `true` in `sandbox.json` to make `/tmp` inside sandboxed commands that same private folder. |

Some commands need full system access and bypass the sandbox. Grok Build will indicate when a command runs outside the sandbox and ask for your approval.

### Sandbox configuration

Customize sandbox behavior with a `sandbox.json` file:

| Location | Scope |
| :--- | :--- |
| `~/.cursor/sandbox.json` | Applies to all project directories on your machine. |
| `<project-dir>/.cursor/sandbox.json` | Applies to one project directory. Commit it when the project should share the same sandbox rules. |

Grok Build Nightly reads the per-user file from `~/.cursor-nightly/sandbox.json` instead. The legacy CLI (`cursor-agent`) always reads `~/.cursor/sandbox.json`. The project-level file works in every build. For the Grok Build Terminal UI (`grok`), configure sandboxing under `[sandbox]` in [`config.toml`](/build/settings/reference#sandbox-configtoml).

If both files exist, Grok Build merges them with the project-level file taking priority. Team-admin policies and Grok Build's hardcoded security rules layer on top, so local files cannot weaken those protections.

Use `sandbox.json` to control network policy, extra readable or writable paths, temporary directory writes, and shared build caches. See the [`sandbox.json` reference](/build/agents-window/reference/sandbox) for the full schema.

### Read access

Read access controls whether the agent can read files outside your workspace without asking you first. It covers the agent's file reads and searches, plus terminal commands that run in the sandbox.

> [!NOTE]
>
> Read access requires Grok Build 3.23 or later.

Set it in **Settings > Agents > Approvals & Execution > Read Access**:

| Mode | Behavior |
| :--- | :--- |
| **System** | The agent can read files outside the workspace without approval. This is the default. |
| **Workspace** | The agent reads freely inside the workspace. Anything outside needs your approval unless it's on your Read Allowlist. |

With **Workspace** selected:

* **File reads outside the workspace ask first.** The approval card shows the full path and why Grok Build is asking. Click **Allow** to let the read through.
* **Searches stay inside the boundary.** Grep results skip files outside the workspace and your Read Allowlist.
* **Sandboxed commands see less of your machine.** On macOS and Linux, a sandboxed command can read the workspace, your Read Allowlist, and the system paths common tools need to run, like system libraries, toolchains, and certificate stores. Commands get a private temp directory for the project, with `$TMPDIR` pointing to it, instead of the host temp directory. On Linux, set [`privateTmp`](/build/agents-window/reference/sandbox#temporary-files) to `true` in `sandbox.json` to make `/tmp` inside sandboxed commands that same directory, for tools that write to `/tmp` directly. While `privateTmp` is on, Read Allowlist paths inside the host's `/tmp` are hidden from sandboxed commands.

The workspace boundary also includes this project's folder under `~/.cursor/projects`, plus the skills, rules, and plugins folders in `~/.cursor`.

Read access doesn't apply in **Run Everything** mode, which runs every call without checks, so the setting is hidden there.

#### Read allowlist

Add paths the agent can read outside the workspace to the **Read Allowlist** in the same settings section. In Auto-review, expand **Allowlist Options** to find it. The list only applies when Read Access is **Workspace**.

* **Folders.** An absolute folder path like `/opt/shared/design-tokens` allows everything under it.
* **Globs.** A pattern with `*`, like `~/notes/*.md`, allows the files it matches. Sandboxed commands can't match globs, so they get read access to the pattern's parent folder.
* **Home directory.** `~` expands to your home directory.

#### Configure read access in `sandbox.json`

Set `readBoundary` and `additionalReadPaths` in `sandbox.json` to configure read access per machine or per project:

```json
{
  "readBoundary": "workspace",
  "additionalReadPaths": ["/opt/shared/design-tokens", "~/notes/*.md"]
}
```

A value in `sandbox.json` replaces the one in Grok Build settings, and the project file wins over the per-user file. Settings show which file controls the value.

In the legacy CLI (`cursor-agent`), set `sandbox.readBoundary` in `cli-config.json` and add `Read(...)` entries to `permissions.allow` for the allowlist; `sandbox.json` overrides both. For the Grok Build Terminal UI (`grok`), configure sandboxing under `[sandbox]` in [`config.toml`](/build/settings/reference#sandbox-configtoml) and see [Permissions in the Terminal UI](/build/features/permissions).

#### Team read policy

Admins on Enterprise plans can set a read policy for the team in [Team Settings > Security & automation](https://grok.com/dashboard/workspace-settings?section=security-and-automation), or for an [organization group](/build/agents-window/enterprise/organization-groups#auto-run-and-smart-auto). Turn on **Read Controls**, then pick a mode:

* **System** leaves the choice to each member.
* **Workspace** turns on Workspace for every member. Their setting shows as controlled by the admin, and approval cards explain that the read needs approval under the team's read policy.

With **Workspace**, the team's **Read Allowlist** adds to each member's own list. Turn off **Read Control User Extensions** to apply only the team list and ignore paths from member settings and `sandbox.json`.

### How sandboxing works on your platform

**macOS**

Grok Build uses Seatbelt through `sandbox-exec`. A generated sandbox profile limits file access, network access, and other process behavior for the full subprocess tree.

**Requirements**

* Grok Build v2.0 or later
* No extra setup needed

**Linux**

Grok Build uses Landlock and seccomp. Landlock applies filesystem restrictions. Seccomp blocks unsafe syscalls.

**Requirements**

* **Kernel 6.2 or later** with Landlock v3 support (`CONFIG_SECURITY_LANDLOCK=y`)
* **Unprivileged user namespaces** enabled

If your kernel does not meet these requirements, Grok Build falls back to asking for approval before running commands.

**AppArmor setup (remote environments and legacy CLI only)**

Local desktop installations need no setup. The Grok Build desktop package ships with the required AppArmor profile.

Some distributions restrict user namespaces through AppArmor, and remote environments and the standalone legacy CLI (`cursor-agent`) do not ship the profile. If sandbox creation fails there with a user-namespace permissions error, install the AppArmor package for your distribution.

Debian / Ubuntu:

```bash
curl -fsSL https://downloads.cursor.com/lab/enterprise/cursor-sandbox-apparmor_0.6.0_all.deb -o cursor-sandbox-apparmor.deb
sudo dpkg -i cursor-sandbox-apparmor.deb
```

RHEL / Fedora:

```bash
curl -fsSL https://downloads.cursor.com/lab/enterprise/cursor-sandbox-apparmor-0.6.0-1.noarch.rpm -o cursor-sandbox-apparmor.rpm
sudo rpm -i cursor-sandbox-apparmor.rpm
```

After installing, restart Grok Build or your CLI session for the sandbox to work.

### Environment variables

Grok Build injects environment variables into every sandboxed child process. These are available to your scripts, build tools, and automation running inside the sandbox.

| Variable | Platforms | Description |
| :--- | :--- | :--- |
| `CURSOR_SANDBOX` | macOS, Linux | Set to `"seatbelt"` (macOS) or `"native"` (Linux) when the process is running inside the sandbox. |
| `CURSOR_ORIG_UID` | macOS, Linux | The UID of the user who launched Grok Build, captured before the sandbox applies any namespace or identity changes. |
| `CURSOR_ORIG_GID` | macOS, Linux | The GID of the user who launched Grok Build, captured before sandbox identity changes. |
| `CURSOR_SANDBOX_LANDLOCK_STATUS` | Linux | Reports the active sandbox backend: `fully_enforced` (Landlock), `bubblewrap` (Bubblewrap fallback). Useful for diagnostics. |

> [!WARNING]
> Linux: UID inside the sandbox may not match your real user
>
> On Linux, the sandbox creates a user namespace and remaps the process to UID 0
> (root) inside that namespace. This means `id -u` and `$UID` inside a sandboxed
> command return 0, not your host user ID. If your scripts or automation need
> the host user ID, for example, to set file ownership or pass `--user` to
> Docker, read `CURSOR_ORIG_UID` and `CURSOR_ORIG_GID` instead.

#### Docker and container automation

A common pattern in automation rules and scripts is running Docker containers that need to match the host user's identity. Because the sandbox remaps the UID on Linux, relying on `$(id -u)` produces the wrong value. Use the `CURSOR_ORIG_*` variables instead:

```bash
docker run --rm \
  --user "${CURSOR_ORIG_UID:-$(id -u)}:${CURSOR_ORIG_GID:-$(id -g)}" \
  -v "$PWD:/work" -w /work \
  my-image build
```

The `${CURSOR_ORIG_UID:-$(id -u)}` fallback ensures the command also works outside the sandbox, where the variables are not set.

### Network access

Choose how sandboxed terminal commands access the network:

| Mode | Behavior |
| :--- | :--- |
| **sandbox.json Only** | Network is limited to domains in your `sandbox.json` allowlist. Grok Build defaults are not added. |
| **sandbox.json + Defaults** | Your allowlist plus Grok Build's built-in defaults for common package managers and language tools. This is the default. |
| **Allow All** | All network access is allowed in the sandbox, regardless of `sandbox.json`. |

**View default allowed domains**

```text
*.cloudflarestorage.com
*.docker.com
*.docker.io
*.googleapis.com
*.githubusercontent.com
*.gvt1.com
*.public.blob.vercel-storage.com
*.yarnpkg.com
alpinelinux.org
anaconda.com
apache.org
apt.llvm.org
archive.ubuntu.com
archlinux.org
awscli.amazonaws.com
azure.com
binaries.prisma.sh
bitbucket.org
centos.org
cloudflarestorage.com
cocoapods.org
codeload.github.com
cpan.org
crates.io
debian.org
dl.google.com
docker.com
docker.io
dot.net
dotnet.microsoft.com
eclipse.org
fedoraproject.org
files.pythonhosted.org
fonts.gstatic.com
gcr.io
ghcr.io
github.com
gitlab.com
golang.org
google.com
goproxy.io
gradle.org
haskell.org
hashicorp.com
hex.pm
index.crates.io
java.com
java.net
json-schema.org
json.schemastore.org
k8s.io
launchpad.net
maven.org
mcr.microsoft.com
metacpan.org
microsoft.com
mise.run
nodejs.org
npm.duckdb.org
npmjs.com
npmjs.org
nuget.org
oracle.com
packagecloud.io
packages.microsoft.com
packagist.org
pkg.go.dev
playwright.azureedge.net
ppa.launchpad.net
proxy.golang.org
pub.dev
public.blob.vercel-storage.com
public.ecr.aws
pypa.io
pypi.org
pypi.python.org
pythonhosted.org
quay.io
registry.npmjs.org
registry.yarnpkg.com
repo.maven.apache.org
ruby-lang.org
rubygems.org
rubyonrails.org
rustup.rs
rvm.io
security.ubuntu.com
sh.rustup.rs
sourceforge.net
spring.io
static.crates.io
static.rust-lang.org
sum.golang.org
swift.org
ubuntu.com
visualstudio.com
yarnpkg.com
ziglang.org
```

## Other protections

Run Modes and sandboxing are not the only safety controls. These protections can require approval even when a mode would otherwise run automatically:

| Protection | What it does |
| :--- | :--- |
| **Browser Protection** | Prevents the agent from automatically running Browser tools. |
| **File-Deletion Protection** | Prevents the agent from automatically deleting files, including `rm` commands. |
| **External-File Protection** | Prevents the agent from automatically creating, modifying or deleting files outside the workspace. |

## Team controls

Admins can override which modes are available for their users, configure the sandbox networking rules for terminal commands, set a [team read policy](#team-read-policy), and more. All of these settings are available in the web dashboard.

Team settings take precedence over individual and project configuration. Use them when you want a consistent baseline for everyone. If you enable Auto-review for the team, keep one of the [models the classifier needs](#auto-review-model-requirements) allowed under [model access control](/build/agents-window/enterprise/model-and-integration-management#model-access-control).

## Changelog

| Grok Build version | Date | Change |
| :--- | :--- | :--- |
| **3.23** | Oct 1, 2026 | [Read access](#read-access) added a Workspace mode that asks before the agent reads files outside the workspace, with a Read Allowlist and a team read policy. |
| **3.6** | May 29, 2026 | [Auto-review](https://cursor.com/changelog/auto-review) shipped as the recommended default. |
| **3.5** | May 22, 2026 | **Ask Every Time** was deprecated. New users cannot choose it. Use **Allowlist** with an empty allowlist for the same behavior. **Run in Sandbox** was folded into **Allowlist** with sandboxing enabled. |

> [!NOTE]
> Cloud Agents do not use Run Modes
>
> Run Modes apply to local agents. Cloud Agents run inside their own dedicated machine, so the agent never asks you to approve an action.
