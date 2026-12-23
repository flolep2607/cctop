#### Cloud Agents

# Cloud environment setup

Cloud agents run in isolated Ubuntu, [Windows (beta)](/build/agents-window/cloud-agent/windows), or [macOS (beta)](/build/agents-window/cloud-agent/macos) environments. Configure the environment so the agent has the same repos, tools, dependencies, secrets, and network access a developer would use.

Create a new environment in your [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents).

## What is a cloud agent environment?

The development environment for a cloud agent is similar to the setup on your laptop: cloned repos, installed dependencies, secrets, startup commands, and network access.

Effective development environments give agents full context on your codebase and organization, so they can test and verify their work.

\[Figure: A cloud agent's development environment: an isolated VM with repos, a browser, a terminal, secrets, and dependencies, under admin controls for networking, versioning, and audit logs. It lets agents run tests, verify their work, produce demos, and access services.]

## Why does environment configuration matter?

Agents are only as capable as the environments they run in. An agent that can write code but can't run tests, query services, or reach APIs cannot close the loop on its work.

To take engineering tasks from start to finish, cloud agents need a configured development environment with all the repositories, tools, dependencies, and context to stay autonomous and productive.

Development environments also make agent sessions faster. [Builds](/build/agents-window/cloud-agent/builds) prepare repositories, tools, and dependencies in the background so agents start from a ready environment.

Environment setup is the most important step to improve the effectiveness of your cloud agents.

## Environment setup options

[]()

[]()

You can set up an environment in two ways:

1. **[Agent-driven setup](#agent-driven-setup-recommended)** (recommended): the setup agent proposes a base image and scripts and checks that they work. You add any secrets the install needs, then review and save.
2. **Set it up yourself**: choose a [base image](#set-up-your-base-image) or your own [Dockerfile](/build/agents-window/cloud-agent/docker-image), add [environment scripts](#set-up-your-environment-scripts), and add [environment variables and secrets](/build/agents-window/cloud-agent/security-network#environment-variables-and-secrets).

[]()

[]()

[]()

[]()

[]()

[]()

[]()

To keep the environment's configuration in your repository, see [Configuration in code](/build/agents-window/cloud-agent/configuration-in-code). To share setup across a team or organization, see [Base configuration](/build/agents-window/cloud-agent/base-configuration).

For multi-repo environments, repository dependencies, clone settings, resource limits, Docker inside the environment, VMs such as the Android emulator, private networks, and Cloud-only `AGENTS.md` instructions, see [More setup options](#more-setup-options).

## Agent-driven setup (recommended)

Grok Build can set up your dev environment in the cloud in less than 10 minutes. The agent proposes the base image and scripts described in the sections below, plus a [`.cursor/environment.json`](/build/agents-window/cloud-agent/configuration-in-code) that holds them, and you review and save them.

1. Start agent-driven setup from the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents) (**New environment**, then **Start agent**) or from the [Agents Window](/build/agents-window/agent/agents-window) (**Set up Environment** on the New Agent page).
2. Connect your repositories and add any secrets the install needs.
3. Review the `baseInstall` and `install` scripts the setup agent proposes (see [Set up your environment scripts](#set-up-your-environment-scripts)), then save.
4. Open **Builds** and confirm the [Build](/build/agents-window/cloud-agent/builds) succeeded. New agents start from the active Build.

> [!NOTE]
>
> Saving starts a Build; setup is incomplete until you save. When **Base install script** is available for your team, the setup agent prefers `baseInstall` and uses a snapshot only if you ask for one. Without it, saving may set a snapshot. For an existing environment, it keeps the snapshot, Dockerfile, or image already in use.

As the agent works, you can watch its progress in a shared terminal session while it handles setup tasks like installing dependencies. Grok Build saves the environment after it verifies the code and completes a successful Build.

\[Figure: An agent setting up a cloud environment: it reads package.json, installs and runs the tests in a shared terminal, then saves the environment so future Cloud Agents start from it.]

Future Cloud Agents start from the active Build and can test changes by running your software. Commit the configuration to `.cursor/environment.json` so your whole team benefits. See [Example configurations](/build/agents-window/cloud-agent/configuration-in-code#example-configurations) for the shape of the file the agent proposes.

## Set up your base image

This is how declarative environments work: you choose a base image, then scripts prepare tools and dependencies on top of it. On Ubuntu, set the base image one of these ways:

| Base image | Where you set it | Use it when |
| :-- | :-- | :-- |
| Default image + `baseInstall` | Set **Base install script** in the [Cloud Agents dashboard](#edit-scripts-in-the-dashboard), or add `baseInstall` to [`.cursor/environment.json`](/build/agents-window/cloud-agent/configuration-in-code) | Recommended for most setups. Your setup stays in scripts you can read and review, and it works with [team and organization base configuration](/build/agents-window/cloud-agent/base-configuration). |
| Dockerfile (`build`) | Add `build` to `.cursor/environment.json` ([Docker image](/build/agents-window/cloud-agent/docker-image#set-up-with-a-dockerfile)) | You need a custom OS or pinned toolchain versions. |
| Custom image (`image`) | Add `image` to [`.cursor/environment.json`](/build/agents-window/cloud-agent/configuration-in-code#example-configurations) | You already maintain a prebuilt image. |
| Snapshot (`snapshot`) | Set a snapshot in the environment settings or `.cursor/environment.json`, or ask the setup agent for one | You want a saved disk image as the base, including on a new environment |

To build on the default image with `baseInstall`, don't set `snapshot`, `build`, or `image`. Each of those replaces the default image with your own base.

Whichever base image you choose, Builds follow the same [lifecycle](/build/agents-window/cloud-agent/builds#how-builds-work).

> [!WARNING]
> Base configuration replaces a custom base
>
> If the environment uses a snapshot, Dockerfile, or custom image, [team or organization base configuration](/build/agents-window/cloud-agent/base-configuration) that adds a `baseInstall` drops that base and warns that the environment uses the default image instead.

[]()

[]()

[]()

To build the environment from a Dockerfile, or have Grok Build configure one, see [Docker image](/build/agents-window/cloud-agent/docker-image).

## Set up your environment scripts

These scripts install tools and prepare your repository for every Build. They apply whether the setup agent proposes them or you edit them yourself. You can set them in the [Cloud Agents dashboard](#script-editing) or in [`.cursor/environment.json`](/build/agents-window/cloud-agent/configuration-in-code); both hold the same settings.

### Script fields

[]()

Each environment can set these scripts, listed in the order they run:

| Dashboard field | `environment.json` key | What it does | When it runs | Required |
| :-- | :-- | :-- | :-- | :-- |
| **Base install script** (beta) | `baseInstall` | Long-lived system packages and toolchains | During each full Build, before `install` | No |
| **Install script** | `install` | Idempotent repository bootstrap: dependency installs, codegen, artifact builds | During each Build, after the clone | No |
| **Start script** | `start` | Services that should be up when the agent starts (for example Docker) | Each time an agent starts | No |
| — | `terminals` | App processes the agent should share with you | After `start`, when an agent starts | No |

For the full order, including team and organization base configuration and the clone, see [What runs during a build and an agent start](/build/agents-window/cloud-agent/builds#what-runs-during-a-build-and-an-agent-start).

### Base install script

Use the **Base install script** (`baseInstall`) for long-lived system packages and toolchains that change rarely, such as compilers, language runtimes, and system libraries. It runs from the workspace root during each full Build, after any [team and organization base configuration](/build/agents-window/cloud-agent/base-configuration) and the clone, and before `install`. With [Incremental Builds](/build/agents-window/cloud-agent/builds/incremental), it runs only when a full Build runs; see [When a full build runs](/build/agents-window/cloud-agent/builds/incremental#when-a-full-build-runs).

> [!NOTE]
>
> **Base install script** is rolling out. If you don't see **Base install script** in an environment's settings, your team doesn't have it yet. To request access, contact your Grok Build account representative or email [support@x.ai](mailto:support@x.ai).

[]()

[]()

### Install script

Use the **Install script** (`install`) for every repeatable step that prepares your repository, such as installing dependencies, generating code, compiling artifacts, and warming disk caches. It was previously called the update script.

Grok Build runs it during each Build, after the clone, so the work finishes in the background instead of delaying each agent start. Make it complete: expensive setup belongs here rather than in startup. Commands such as `pnpm install` reuse prepared state and only update changed dependencies.

Install scripts can read [agent metadata](/build/agents-window/cloud-agent/metadata) and mint [OIDC tokens](/build/agents-window/cloud-agent/identity) from the same local socket the agent uses.

> [!WARNING]
> Install script idempotency
>
> Both `baseInstall` and `install` must be idempotent. They may run on previously prepared disk state.

[]()

### Start script and terminals

Use the **Start script** (`start`) and `terminals` for processes that should stay alive while the agent runs, such as Docker, databases, tunnels, and dev servers. Keep them out of `install`: Builds keep disk state only, so running processes, exported shell variables, and in-memory caches don't carry over into an agent run.

Each time an agent starts from a Build, Grok Build runs `start` and then any configured `terminals`. You can skip `start` in many repos. If your environment depends on Docker, add `sudo service docker start` to it. `terminals` are for app code processes, and they run in a `tmux` session shared by you and the agent.

For services an agent only needs for specific tasks, you can [add Cloud-only instructions in `AGENTS.md`](#add-cloud-specific-instructions-to-agentsmd) instead.

[]()

### Script editing

[]()

[]()

Team admins and any member with Cloud Agents access can edit an environment's scripts. If an admin turns on [**Restrict team environment editing to admins**](https://grok.com/dashboard/cloud-agents/security), only admins can edit team environments, and members can still edit their personal environments. Edit the **Base install script**, **Install script**, and **Start script** in the Cloud Agents dashboard. Saving starts a new Build with your changes.

1. Open the environment in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents).
2. Find **Base install script**, **Install script**, or **Start script**.
3. Edit the script, then save.

If a single-repository environment reads its configuration from `.cursor/environment.json`, its dashboard settings are read-only, so you change the scripts by committing the file. See [Configuration in code](/build/agents-window/cloud-agent/configuration-in-code).

[]()

### Build failures

If a Build fails or an agent can't start cleanly, agents keep starting from the last successful Build until a new one succeeds. Open the environment's **Builds** tab to inspect logs, start an agent from the failed Build, or select another successful Build. See [Debug a build](/build/agents-window/cloud-agent/builds#debug-a-build).

## Environment variables and secrets

[]()

[]()

[]()

[]()

[]()

Add API keys, database credentials, and other values the install and agent need in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/secrets). See [Environment variables and secrets](/build/agents-window/cloud-agent/security-network#environment-variables-and-secrets) for secret types, environment-scoped secrets, sign-in credentials, and AWS IAM roles.

## More setup options

These options apply whichever way you set up the environment.

### Multi-repo environments

Use a multi-repo environment when an agent needs to work across more than one repository. Select multiple repositories when you create the environment. Grok Build clones each selected repo into the environment and reuses it for future agent runs and automations that use the same repo group.

Multi-repo environments are useful when your frontend, backend, infrastructure, or shared libraries live in separate repos. The agent can inspect the full workspace, make coordinated changes, run tests across repos, and open pull requests in the repos it changes.

To see how agents get access to other repos and environments as they work, see [Access Other Repositories](/build/agents-window/cloud-agent/repo-access).

### Repository dependencies

To give agents git access to extra repos without cloning them, list them in `repositoryDependencies` in `.cursor/environment.json`. Grok Build adds them to the agent's git credentials. Your install script or the agent clones the ones it needs.

```json
{
  "repositoryDependencies": ["github.com/acme/design-tokens"],
  "install": "[ -d ../design-tokens ] || git clone https://github.com/acme/design-tokens.git ../design-tokens; pnpm install"
}
```

Grok Build adds an entry only when:

* It's on the same host as the environment's main repo, such as `github.com`.
* On GitHub, it has the same owner as that repo, and you can push to it.

Other entries are skipped without an error, so cloning them later fails. Anyone who can edit the file can add repos to every agent's git credentials, so review changes to it like CI configuration.

### Clone settings

Grok Build clones each repository with its default clone, which picks its own options for each Git host. Add `clone` to the environment's configuration only when that clone fails or times out, such as for a large repository or a Git host that rate-limits or refuses full clones.

```json
{
  "install": "pnpm install",
  "clone": { "depth": 50, "tags": false }
}
```

This clones each repository like `git clone --depth=50 --no-tags <repo>`. Any `clone` block replaces the default clone with a plain `git clone` and your options, so `"clone": {}` is a plain full clone. Remove `clone` to go back to the default clone. The options apply to every repository in the environment, in a [Build](/build/agents-window/cloud-agent/builds) and when an agent starts without one. Runs on [self-hosted machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines) ignore them.

#### Clone options

| Option | Value | `git clone` flag | Dashboard field |
| :-- | :-- | :-- | :-- |
| `depth` | A number of commits | `--depth=<n>` | **Shallow clone** |
| `shallowSince` | `<n>.days.ago`, `<n>.weeks.ago`, or `YYYY-MM-DD` | `--shallow-since=<date>` | None |
| `singleBranch` | `true` or `false` | `--single-branch`, `--no-single-branch` | **Branches** |
| `tags` | `false` | `--no-tags` | **Fetch tags** |
| `filter` | `blob:none`, or `blob:limit=<size>` such as `blob:limit=1m` | `--filter=<filter>` | **Partial clone filter** |
| `bundleUri` | `true`, or an `https://` URL with no username or password | `--config=transfer.bundleURI=true`, `--bundle-uri=<url>` | **Bundle URI** |
| `extraArgs` | Flags from this table, one per item, such as `["--depth=50", "--no-tags"]` | Its items | None |

Grok Build refuses an unknown option, an option set twice, and any other flag in `extraArgs`, such as `--branch` or `--recurse-submodules`. A flag in `extraArgs` counts as its option, so `"depth": 50` with `"--depth=100"` sets `depth` twice. It also refuses `depth` with `shallowSince` or `bundleUri`, and `shallowSince` with `bundleUri` or `"singleBranch": false`.

* A shallow clone, with `depth` or `shallowSince`, takes only the default branch unless a `depth` clone sets `"singleBranch": false`. In a repository with many branches, keep it that way: fetching every branch's tip can download more and take longer than a full clone.
* If the default branch has no commits after the `shallowSince` date, Grok Build clones its latest commit instead.
* `"bundleUri": true` uses the bundles your Git server advertises. Use it when Bitbucket says "full clone blocked, clone using bundle instead", and pair it with `"singleBranch": true`. Otherwise Git asks for every branch and tag the server listed when the clone started, and one deleted or force-pushed during the download can fail the clone with `not our ref`.
* A bundle URL applies only to an environment with one repository. With several, Grok Build drops it and keeps your other options, or uses its default clone when none are left.

#### Where to set clone settings

When the environment reads its configuration from a file in one of its repositories (see [How environments read environment.json](/build/agents-window/cloud-agent/configuration-in-code#how-environments-read-environmentjson)), Grok Build takes `clone` from that file. Commit `clone` at the file's top level on the default branch, and the next Build clones with it. With one repository, the dashboard and API can't change the configuration. With several, they can save a `clone`, but Builds and agent starts still use the file's.

For any other environment, set `clone` in the dashboard or with the API. Saving starts a new [Build](/build/agents-window/cloud-agent/builds#when-builds-occur).

* In the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents), use the environment's **Clone** section, which has the fields in the table. Choosing a bundle under **Bundle URI** also sets `"singleBranch": true`, and clearing every field removes `clone`. The section can't edit a `clone` that sets `shallowSince` or `extraArgs`, sets nothing such as `{}`, sets `"singleBranch": false`, or has a bundle without `"singleBranch": true`.
* With the API, add `clone` to the `environmentJson` from [Get an environment](/build/agents-window/cloud-agent/api/endpoints#get-an-environment), and send the whole document to [Update an environment](/build/agents-window/cloud-agent/api/endpoints#update-an-environment).

Saving in the dashboard or with the API fails on an invalid `clone`, with an error that names the field, such as `clone.filter: filter must be blob:none or blob:limit=<size>`. Nothing checks a committed file when you push it. An invalid `clone` there fails each Build with a "Failed to parse environment.json" error that gives the same reason, and so does an agent start that reads the file instead of a Build's copy, such as the setup agent's or one before the environment's first successful Build.

#### Shallow and single-branch clone trade-offs

* When Grok Build later fetches a branch or commit the clone doesn't have, it downloads only `depth` commits, or one commit with `shallowSince`.
* To find where the agent's branch forked for its diff, Grok Build deepens a shallow clone by up to five rounds of 100 commits. A branch that forked further back can show extra commits from its base branch. Raise `depth`, or move `shallowSince` earlier, to avoid it.
* In a shallow clone, the agent's `git merge` or `git pull` can report unrelated histories, and ahead and behind counts can be wrong.
* A single-branch clone has only the default branch and the agent's starting branch under `origin/`, so `git checkout <branch>` fails for any other branch. The agent can add one with `git remote set-branches --add origin <branch>` and `git fetch origin <branch>`, then check it out. In a shallow clone, pass that fetch the clone's `--depth`, or `--depth=1` after a `shallowSince` clone, or it can download the branch's whole history.

### Resource limits

Each cloud agent runs on a default VM profile with limited memory and CPU. If you are on an Enterprise plan and your repo needs more resources, contact support to increase limits for your workspace.

Self-serve custom resource configuration is coming soon.

### Running Docker

Cloud agents support Docker workflows, which suit full-stack repos that run many services. To build the environment itself from a Dockerfile, see [Docker image](/build/agents-window/cloud-agent/docker-image).

For simple setups, installing Docker is often enough. Commands like `docker run hello-world` usually work once Docker is installed and the daemon is running. Start the daemon in the environment's `start` script, for example `sudo service docker start`, so it's up each time an agent starts.

Docker has edge cases in Cloud Agents because it runs inside another container layer. For more complex setups, use `fuse-overlayfs`, `iptables-legacy`, and make sure your cloud agent user can run Docker.

**Recommended Dockerfile for complex Docker setups**

```text
########################################################
# DOCKER INSTALLATION
########################################################

# Install Docker
RUN install -m 0755 -d /etc/apt/keyrings && \
    curl --retry 3 --retry-delay 5 -fsSL https://download.docker.com/linux/ubuntu/gpg | gpg --dearmor -o /etc/apt/keyrings/docker.gpg && \
    chmod a+r /etc/apt/keyrings/docker.gpg && \
    echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/ubuntu \
    $(. /etc/os-release && echo "$VERSION_CODENAME") stable" | tee /etc/apt/sources.list.d/docker.list > /dev/null && \
    apt-get update && \
    apt-get install -y \
    docker-ce=5:28.5.2-1~ubuntu.24.04~noble \
    docker-ce-cli=5:28.5.2-1~ubuntu.24.04~noble \
    containerd.io \
    docker-buildx-plugin \
    docker-compose-plugin \
    && rm -rf /var/lib/apt/lists/*

RUN apt-get update && apt-get install -y fuse-overlayfs && rm -rf /var/lib/apt/lists/*
RUN mkdir -p /etc/docker && \
    printf '%s\n' '{' \
    '  "storage-driver": "fuse-overlayfs"' \
    '}' > /etc/docker/daemon.json
RUN apt-get update && apt-get install -y iptables && rm -rf /var/lib/apt/lists/*
RUN update-alternatives --set iptables /usr/sbin/iptables-legacy && \
    update-alternatives --set ip6tables /usr/sbin/ip6tables-legacy

########################################################
# CONFIG UBUNTU USER
########################################################

# ensure no password authentication
RUN echo 'PasswordAuthentication no\nChallengeResponseAuthentication no\nUsePAM no' > /etc/ssh/sshd_config.d/disable_password_auth.conf

# Create non-root user (only if it doesn't exist)
RUN id -u ubuntu &>/dev/null || useradd -m -s /bin/bash ubuntu
# Create docker group if it doesn't exist and add ubuntu user to it
RUN groupadd -f docker && usermod -aG docker ubuntu
RUN usermod -aG sudo ubuntu
# Configure passwordless sudo for ubuntu user
RUN echo "ubuntu ALL=(ALL) NOPASSWD:ALL" > /etc/sudoers.d/ubuntu
# Set a password for ubuntu user
RUN echo "ubuntu:ubuntu" | chpasswd
```

### Running VMs and the Android emulator

To run the Android emulator, QEMU, Firecracker, or WSL 2 inside a Cloud Agent, turn on [nested virtualization](/build/agents-window/cloud-agent/nested-virtualization) for the environment. It gives the agent's VM hardware virtualization, such as `/dev/kvm` on Linux.

### Private networks

[]()

[]()

To reach services in a VPC or intranet through Tailscale or Cloudflare Tunnel, see [VPN configuration](/build/agents-window/cloud-agent/vpn).

### Add cloud-specific instructions to `AGENTS.md`

Cloud agents read `AGENTS.md` files. Add a dedicated section for Cloud-only setup and testing instructions, with a title such as `Cursor Cloud specific instructions`.

If this section gets large, reference other files that can contain detailed instructions for specific tasks.

See the [AGENTS.md docs](/build/agents-window/rules#agentsmd) for more information.

## Start from scratch

You can start a cloud agent without a repository or a connected source control provider. Select **Start from scratch** in the repository picker in [the Grok Build web app](https://cursor.com/agents) or in the [Agents Window](/build/agents-window/agent/agents-window), then send your prompt. Grok Build creates a draft [Origin](/build/agents-window/origin) repository for the agent in the background, and the agent works in it from the first turn.

> [!NOTE]
>
> Start from scratch needs a plan that includes Cloud Agents and Origin (not Free or Plus). If your team hasn't set up Origin yet, Grok Build points you to [Origin setup](/build/agents-window/origin#enable-origin) first. If an admin has turned Origin off for your team, the agent starts without a repository.

### Save the work to a repository

When the agent's work is where you want it, select **Create repo** above the agent input. Pick one of the suggested names, or choose **Other** and type your own. Names can use letters, digits, hyphens, and underscores, up to 100 characters. On a team, choose who can see the code: **Private** (only you) or **Internal** (anyone on your team can view and edit). Then select **Create Origin repo**.

Grok Build publishes the draft repository under that name, so the agent's work comes with it. The repository appears in [Origin on the web](https://cursor.com/codebase), where you can [browse it](/build/agents-window/origin/browse), [clone it](/build/agents-window/origin/git), and change its [visibility](/build/agents-window/origin/settings#access).

### Preview the running app

Grok Build forwards ports from the agent's environment to your machine, so you can open the app the agent is building while it runs. In the [Agents Window](/build/agents-window/agent/agents-window), open the **Forwarded Ports** menu in the editor panel. Ports that processes in the agent's environment listen on appear under **Detected**. Turn on **Auto-Forward Ports** to forward them automatically, or enter a port number to forward one yourself. Select **Open in internal browser** on a forwarded port to preview the app, and use [Design Mode](/build/agents-window/agent/design-mode) to point at elements and direct the agent from the page.

### Publish to a live URL

Once the repository exists, connect a Vercel account and, in the [Agents Window](/build/agents-window/agent/agents-window), select **Publish** above the agent input. If you haven't added the Vercel plugin yet, Grok Build offers **Add Vercel** first. The agent links the repository to a Vercel project, deploys the default branch, and replies with the deployment URL. Later commits to the default branch deploy on their own.

> [!NOTE]
>
> Publishing requires a Vercel account. If you're on a Grok Build team, deploy to a Vercel team on a plan above Hobby.
