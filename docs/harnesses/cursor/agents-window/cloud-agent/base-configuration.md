#### Cloud Agents

# Team and organization base configuration

Base configuration is a shared **Base install script** that a team or organization sets once for all its [environments](/build/agents-window/cloud-agent/setup).

> [!NOTE]
>
> Base configuration is rolling out. If you don't see **Environment defaults** under **Cloud Agents**, your team doesn't have it yet. To request access, contact your Grok Build account representative or email [support@x.ai](mailto:support@x.ai).

[]()

## Why use base configuration

Base configuration saves you from repeating the same setup in every environment:

* Set up shared tools once for a whole team or organization.
* Keep environments consistent, because each one runs the same shared scripts before its own.
* New environments get the shared tools on their first Build, with no extra setup.

![A stack of three layers. The organization base configuration spans the top. Below it, the Team A and Team B base configurations each span half. At the bottom, four environment configurations sit two under each team.](https://docs.grok.com/assets/docs/build/agents-window/cloud-agent/base-configuration/base-configuration-inheritance-light.webp)

How it applies to an environment:

* The organization's `baseInstall` runs first, then the team's, before your repositories are cloned. Then the environment's own scripts run.
* It applies only to environments on the same platform as the base configuration (Ubuntu by default).
* It runs on the default image. See [An environment switched to the default image](#an-environment-switched-to-the-default-image).

For who sets each layer and what it covers, see [Team vs organization base configuration](#team-vs-organization-base-configuration).

## Set team or organization base configuration

[]()

Before you start, make sure:

* You're an [admin](/build/agents-window/enterprise/organizations#roles): a team admin for team base configuration, or an organization admin for organization base configuration. Organization base configuration can only be changed from a signed-in browser session, so agents can't change it.
* Your team uses a [Privacy Mode](/build/agents-window/enterprise/privacy-and-data-governance) setting that allows storage. Base configuration isn't available with [Privacy Mode (Legacy)](/build/agents-window/cloud-agent/security-network).

To change the shared **Base install script**:

1. Open the [Grok Dashboard](https://grok.com/dashboard) and go to **Cloud Agents**.
2. Open [**Environment defaults**](https://grok.com/dashboard/cloud-agents/environments/defaults) (team) or [**Organization environment defaults**](https://grok.com/dashboard/cloud-agents/environments/organization-defaults) (organization).
3. Set **Platform** if the base configuration should apply to a platform other than Ubuntu.
4. Edit **Base install script**, then save. It runs before your repositories are cloned, so it can't rely on repository files.

[]()

After you save, the change reaches environments at different times:

* **Team base configuration:** the team's most-used environments rebuild right away. Its other environments pick up the change on their next Build.
* **Organization base configuration:** every environment picks up the change on its next Build.

## Team vs organization base configuration

Team and organization base configuration differ in who can change them, where you set them, and what they cover:

| | Team base configuration | Organization base configuration |
| :-- | :-- | :-- |
| Who can change them | Team admins only | Organization admins only, from a signed-in browser session (agents can't) |
| Where you set them | [**Environment defaults**](https://grok.com/dashboard/cloud-agents/environments/defaults) | [**Organization environment defaults**](https://grok.com/dashboard/cloud-agents/environments/organization-defaults) |
| What they apply to | The team's environments and its members' personal environments, on the platform the base configuration is set for (Ubuntu unless you choose otherwise) | Every team in the organization, except a team linked to more than one organization |
| When they run | After organization base configuration, before the clone | Before team base configuration, before the clone |

Teams and organizations each have one base configuration, which applies to all their environments on the platform it's set for (Ubuntu by default).

> [!TIP]
>
> Use base configuration only for tools every environment needs. Install anything specific to one repository or environment in that environment's own **Base install script** or **Install script**, which run after the shared layers.

## Troubleshooting

Base configuration can cause two problems in an environment's Build.

[]()

[]()

### A shared script fails

A shared **Base install script** that fails stops the next Build of every environment that inherits it. It runs before your repositories are cloned, so the environment's own scripts don't run in that Build. Those environments keep starting from their last successful Build until a new Build succeeds.

Ask your team admin (for team base configuration) or organization admin (for organization base configuration) to fix the shared script in [**Environment defaults**](https://grok.com/dashboard/cloud-agents/environments/defaults) or [**Organization environment defaults**](https://grok.com/dashboard/cloud-agents/environments/organization-defaults).

### An environment switched to the default image

Base configuration runs on the default image. When a shared `baseInstall` applies to an environment that uses a snapshot, Dockerfile, or custom image, the environment drops that base, builds on the default image instead, and shows a warning. See [Base configuration replaces a custom base](/build/agents-window/cloud-agent/setup#set-up-your-base-image).

If the environment needs tools its old base provided, install them in its own **Base install script**, which runs after the shared layers. If it can't work without its custom base, ask a team or organization admin to change the shared base configuration.

## Related

* [What runs during a build and an agent start](/build/agents-window/cloud-agent/builds#what-runs-during-a-build-and-an-agent-start): where shared layers sit in the Build order.
* [Set up your environment scripts](/build/agents-window/cloud-agent/setup#set-up-your-environment-scripts): the environment's own `baseInstall` and `install`.
