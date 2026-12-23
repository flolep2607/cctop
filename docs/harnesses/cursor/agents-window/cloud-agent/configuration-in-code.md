#### Cloud Agents

# Configuration in code

Commit a `.cursor/environment.json` to your repository to keep a Cloud Agent environment's [base image and scripts](/build/agents-window/cloud-agent/setup) in code, where your team can review changes to it. The file holds the same settings as the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents).

## How environments read environment.json

A saved environment uses the configuration saved in it, and reads the file only when its **environment.json location** points at it. New environments start with this set to **None (skip environment.json)**, so pick the repository's file when you create the environment. See [Environment resolution order](#environment-resolution-order).

When an agent start creates the first saved environment for a single repository that has a valid committed `.cursor/environment.json`, the new environment points at that file, and later agents and Builds use it.

When a single-repository environment's **environment.json location** points at that file, its dashboard settings are read-only, so you change the configuration by committing the file. You can put `baseInstall`, `install`, and `start` in the file; [team and organization base configuration](/build/agents-window/cloud-agent/base-configuration) still runs first. See the API's [`repoFile`](/build/agents-window/cloud-agent/api/endpoints#configuration-files).

Builds use the configuration from the environment's default branch. For feature branch changes, commit and push the configuration, then start an agent on the branch. Grok Build checks out the requested branch on top of the active Build, and the agent can rerun the install command when the branch changes dependencies.

## Example configurations

Recommended for most Node repos on the default Ubuntu image (`baseInstall` for system tools, `install` for repo dependencies).

```json
{
  "baseInstall": "sudo apt-get update && sudo apt-get install -y build-essential",
  "install": "npm ci",
  "start": "sudo service docker start"
}
```

Same setup, plus a terminal that keeps the app's dev server running for you and the agent:

```json
{
  "baseInstall": "sudo apt-get update && sudo apt-get install -y build-essential",
  "install": "npm ci",
  "start": "sudo service docker start",
  "terminals": [{ "name": "Web app", "command": "npm run dev" }]
}
```

Point at a prebuilt registry image when the base OS and toolchains are already baked in:

```json
{
  "image": "public.ecr.aws/docker/library/node:22-bookworm",
  "install": "npm ci",
  "start": "sudo service docker start"
}
```

To build the base image from a Dockerfile with `build`, see the example and path rules on [Docker image](/build/agents-window/cloud-agent/docker-image#set-up-with-a-dockerfile).

See the published [environment.json schema](https://www.cursor.com/schemas/environment.schema.json) for the full field list. Grok Build accepts `baseInstall`, though the schema may not list it yet.

## Environment resolution order

Grok Build uses the first match in this list, so a team environment gives everyone the same setup and a personal one lets you override or test a change first:

1. A personal saved environment
2. A team saved environment
3. `.cursor/environment.json` in the repository (single-repo runs only)

Runs on [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines) use only the environment's repositories and never read `.cursor/environment.json`.

## Related

* [Cloud environment setup](/build/agents-window/cloud-agent/setup): base images and the script fields the file sets.
* [Repository dependencies](/build/agents-window/cloud-agent/setup#repository-dependencies): give agents git access to more repositories from the file.
* [Builds](/build/agents-window/cloud-agent/builds): what runs when a configuration change starts a Build.
