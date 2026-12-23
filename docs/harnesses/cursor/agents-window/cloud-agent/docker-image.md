#### Cloud Agents

# Docker image

Build a Cloud Agent environment's [base image](/build/agents-window/cloud-agent/setup#set-up-your-base-image) from a Dockerfile when the default image doesn't fit. For most setups, the recommended base is still the default image with a `baseInstall` script.

To run Docker inside the environment for services such as databases, see [Running Docker](/build/agents-window/cloud-agent/setup#running-docker).

## Set up with a Dockerfile

Configure the environment with a Dockerfile instead of `baseInstall` when you need a custom OS or pinned toolchain versions:

* Create a Dockerfile to install system-level dependencies, use specific compiler versions, install debuggers, or switch the base OS image
* Do not `COPY` the full project; Grok Build manages the workspace and checks out the correct commit
* Edit `.cursor/environment.json` directly to configure runtime settings
* Use [build secrets](/build/agents-window/cloud-agent/security-network#build-secrets) for private package registries or build-time credentials

Add `build` to [`.cursor/environment.json`](/build/agents-window/cloud-agent/configuration-in-code). This example uses a Dockerfile at `.cursor/Dockerfile`:

```json
{
  "build": {
    "dockerfile": "Dockerfile",
    "context": ".."
  },
  "install": "npm ci",
  "start": "sudo service docker start"
}
```

> [!WARNING]
> Important path behavior
>
> The `dockerfile` and `context` paths in `build` are relative to the repository's
> `.cursor` folder, wherever the environment file lives. A path that already
> starts with `.cursor`, such as `.cursor/Dockerfile`, is used as written. When
> you omit `context`, it defaults to `.cursor`. The values `.`, `./`, and `..` are
> special-cased to mean the repository root rather than `.cursor`, so to `COPY`
> files that live in `.cursor` with bare filenames, omit `context`. The `install`
> command runs from your project root.

A Dockerfile replaces the default image, so [team or organization base configuration](/build/agents-window/cloud-agent/base-configuration) that adds a `baseInstall` drops it. See [Base configuration replaces a custom base](/build/agents-window/cloud-agent/setup#set-up-your-base-image) before you switch.

You configure the environment with a Dockerfile; you do not get direct access to the running environment.

Dockerfile builds use layer caching. When you change a Dockerfile, Grok Build rebuilds the changed layers instead of rebuilding every layer from scratch.

## Dockerfiles that Grok Build configures (private beta)

For teams that do not want to write a Dockerfile from scratch, Grok Build can configure one for you. During setup, Grok Build inspects your repos, identifies tools and dependencies, and produces a Dockerfile-based environment configuration you can edit and version.

This flow is in private beta for Enterprise teams. To request access, contact your Grok Build account representative or email [support@x.ai](mailto:support@x.ai) from your team admin's email address.

> [!WARNING]
> Computer Use Support for Dockerfile Repos
>
> Computer use is supported for repos with Dockerfiles based on Debian/Ubuntu-based Linux distributions. If you require support for a different Linux distribution, please contact support.

## Related

* [Set up your environment scripts](/build/agents-window/cloud-agent/setup#set-up-your-environment-scripts): `install` and `start` run on top of the Dockerfile image.
* [Builds](/build/agents-window/cloud-agent/builds): how a Dockerfile change starts a new Build.
* [Running Docker](/build/agents-window/cloud-agent/setup#running-docker): run Docker and Docker Compose inside the environment.
* [VPN configuration](/build/agents-window/cloud-agent/vpn): reach private services from the environment.
