#### Origin

# Settings

> [!NOTE]
>
> Origin is currently released in early beta. You can create repos, push and pull with git, mirror from GitHub, browse and search code, open and merge pull requests, and share with your Grok Build team.

## Repository settings

Open a repository in [Origin on the web](https://cursor.com/codebase) and select the **Settings** tab. These settings apply to one repository. For team-wide Origin settings, see [Codebase settings](#codebase-settings).

The tabs under **Settings** depend on who owns the repository. Repo visibility and the **Access** tab only appear on team-owned repos; personal repos manage sharing under **Collaborators** instead.

* Team-owned repos: **General**, **Access**, **Apps**, **Rules and Protections**, and **Advanced**
* Personal repos: **General**, **Collaborators**, **Apps**, **Rules and Protections**, and **Advanced**

The Access, Collaborators, and Rules and Protections UIs are being redesigned; labels and layout may change during early beta.

### General

#### Sync status

For a repository [mirrored from GitHub](/build/agents-window/origin/mirror-github), **Sync Status** shows Origin as the mirror and GitHub as the source, with a link to the source repo. Repositories created on Origin do not show sync status.

### Access

> [!NOTE]
>
> **Access** is only available on team-owned repositories. For repos owned by a personal account, see [Collaborators](#collaborators).

Use **Access** to review who can access this repository.

Visibility is chosen when you [create the repository](/build/agents-window/origin/create-repository). An **Internal** repo is visible to anyone on your Grok Build team with access to the codebase. A **Private** repo is visible only to members granted access directly or through codebase permissions; when a repo is switched to Private, the person making the change automatically keeps admin access.

Team-wide Origin access (who can enable Origin, create repositories, or disable the feature) is managed in [Codebase settings](#permissions).

To grant a set of permissions the built-in policies don't cover, see [Custom access policies](/build/agents-window/origin/access-policies).

\[Figure: An Origin repository's Settings Access tab: the repository is Internal, and teams and the codebase are listed with their roles, from Admin to Read.]

### Collaborators

> [!NOTE]
>
> **Collaborators** is only available on repos owned by a personal account. Team-owned repos manage access under [Access](#access).

Repos created under a personal account are always **Private** and visible only to you by default. Use **Collaborators** to invite specific users and give them access to this repository.

Personal repos do not have a per-repo visibility control; if you need Internal-style team-wide access, create the repo under a team codebase instead.

### Rules and protections

**Rules and Protections** is where you configure branch rules and merge protections for the repository. Available controls may expand during early beta.

### Apps

The repository **Apps** tab shows apps installed for this repository. To install or manage apps, select **Manage Apps**, which opens the codebase-level [Apps settings](/build/agents-window/origin/apps).

### Advanced

#### Transfer to another team

Under **Danger Zone**, **Transfer** moves the repository, with its git history and pull requests, to another team's codebase. Its visibility stays the same. A repository in a team codebase can move to another team in the same [organization](/build/agents-window/enterprise/organizations), and a repository owned by a personal account can move into one of the owner's teams; a repository can't move into a personal account. You need admin access in the current codebase and permission to create repositories in the destination. A repository linked to GitHub can't be transferred until it's detached from GitHub. Transferring a detached repository removes the GitHub link for good, so it can't be re-attached.

Select **Transfer**, choose a **Destination**, fill in **New name (optional)** if you want to rename the repository, and select **Preview**. The preview lists the access the move removes; select both confirmation checkboxes, then select **Transfer**.

Anyone with access to the destination through its own settings gets that access to the repository once it moves, and whoever transfers it is an admin of it afterwards. People the repository was shared with directly keep access only if they're on the destination team or another team in its organization; team groups, the source team's default permissions, apps, service accounts, grants on custom roles, and pending invites are not transferred. Access the move removes isn't restored if the repository moves back.

The old name keeps redirecting to the repository and stays reserved for it, on the web, in the API, and for git, and git prints the new location so you can run `git remote set-url origin <new-repository-url>`. Automations that use the old codebase name or repository name don't move with it.

#### Detach from GitHub

Under **Danger Zone**, **Detach from GitHub** stops syncing with GitHub and makes the Origin copy a standalone Origin-hosted repository: Origin becomes the source of truth, and pushes to the Origin remote no longer flow to GitHub. Your GitHub repository is not affected.

## Codebase settings

Codebase settings apply across your team's Origin repos, not to a single repository. Open codebase settings from the codebase home in [Origin on the web](https://cursor.com/codebase), separate from a repo's **Settings** tab.

### Permissions

Team-level permissions control who can use Origin for your codebase: who can access repos under your claimed codebase name, and how Origin relates to your Grok Build team membership.

* Any team member can [claim the codebase name](/build/agents-window/origin#enable-origin) and enable Origin; members who can't create repositories can select **Ask Admin for Access** to email the team admins
* Once Origin is enabled, admins can create repositories and use Permissions to grant access, including repository creation, to other members
* Admins can disable Origin for the team at any time from the dashboard; teams on legacy privacy mode cannot enable Origin, so switch to [Privacy Mode](/build/agents-window/help/security-and-privacy/privacy#how-do-i-enable-privacy-mode) first if you want access

Exact controls in the Permissions UI may change during early beta.

To define your own sets of permissions for the codebase, see [Custom access policies](/build/agents-window/origin/access-policies).

### Notifications

Use **Notifications** in codebase settings to choose which pull request events in the codebase's repos send you a Slack DM from `@Build`. If your [Slack](/build/agents-window/integrations/slack) account isn't linked yet, connect it on the **Slack** row. Then turn on the events you want: **Review requested**, **Pull request merged**, **Review submitted**, **Comment**, and **Mention**. **Apps and bots** includes activity from apps and bots, and **Ignore drafts** skips draft pull requests. Each switch saves as soon as you change it.

To open these settings from Slack, select **Manage notifications** in a DM's menu.

**Scheduled personal reminders** send you a Slack DM digest of open review requests on a recurring schedule. Select **Add reminder**, then choose the **Days** (**Weekdays**, **Every day**, or **Custom**), **Times**, **Time zone**, and **Repositories**. Turn on **All open pull requests** to list every open pull request in those repos instead of only your review requests. **Ignore drafts**, **Ignore approved pull requests**, and **Labels** narrow the digest. To stop a reminder, select **Remove** on its row, then confirm with **Remove reminder**. You can add it again later.

**Channel subscriptions** post pull request activity from the codebase's repos in a Slack channel. Invite `@Build` to the channel first. Only members of a channel can manage its subscriptions. Select **Add subscription**, choose the channel and a repository, then pick the events to post: **Pull requests**, **Reviews**, or **Comments**. Add **Labels** to post only when a pull request has every label. For a private or internal repo, anyone in the channel, including people added later, sees its activity.

Grok Build doesn't post a private or internal repo's activity to a channel shared with another organization through Slack Connect, including a channel with a pending invite. Saving a subscription for such a repo in a shared channel fails with "This channel is shared with another organization, so it can't get updates from a private repository." (or "an internal repository"). An existing subscription stays saved and starts posting again once the channel is no longer shared.

### Rename the codebase

To rename a codebase, you need to be a [codebase admin](/build/agents-window/origin/access-policies#who-can-use-custom-policies).

On your codebase's page, go to **Advanced** and select **Rename**. Enter the new name, then select **Rename**.

After a rename:

* Every repository moves to the new path.
* Old repository links and clones keep redirecting to the new name. Nobody else can claim the old name.
* You can rename back to the old name.
* SSH certificates keep working with the old path.
* Automations that use the old name need updating by hand.
