#### Origin

# Pull requests

> [!NOTE]
>
> Origin is currently released in early beta. You can create repos, push and pull with git, mirror from GitHub, browse and search code, open and merge pull requests, and share with your Grok Build team.

Open a repository in [Origin on the web](https://cursor.com/codebase) and select the **Pull Requests** tab to see open pull requests and open one to review it.

## Pull request list

The **Pull Requests** tab lists pull requests for the repository. Open a row to review activity, commits, checks, and changed files.

## Open a pull request

Push a branch to Origin, then open a pull request against the base branch:

```bash
git checkout -b my-change
git push -u origin my-change
```

From the repository **Code** tab, use the create-pull-request flow after your branch is on Origin. Grok Build cloud agents can also open pull requests as part of a task. On a [mirrored GitHub repository](/build/agents-window/origin/mirror-github), those agents open GitHub pull requests.

## Pull request page

Open a pull request from the list to review it. Each pull request has four tabs:

* **Activity**: opens, comments, reviews, status changes, and other activity in order
* **Commits**: commits in the pull request; open one to inspect its diff
* **Checks**: check runs and status for the branch; results appear as checks report for the head commit
* **Changes**: the file diff; comment on lines and leave reviews from the diff, or switch to **Tour** for a guided walkthrough with [Code Tours](/build/agents-window/origin/code-tours)

Along with the tabs, you can request reviewers, leave reviews, comment on the pull request or on individual lines, and merge once reviews and CI are satisfied. Origin surfaces merge conflicts so you can resolve them before merging.

When the repository's [rules](/build/agents-window/origin/settings#rules-and-protections) require reviews, a **Request Changes** review from someone with write access blocks merging. To unblock it, that reviewer approves, or someone with write access dismisses the review.

## Mirrored GitHub repositories

On a repository [mirrored from GitHub](/build/agents-window/origin/mirror-github), the **Pull Requests** tab shows GitHub pull requests. You can review them in the Agents Window. GitHub stays the source of truth.

Cloud agents attached to the mirrored repo open GitHub pull requests.

Branches named `origin/...` stay on Origin so you can keep working when GitHub is unavailable. They are not GitHub pull request heads. Push those with `origin push local`. See [forge-local branches](/build/agents-window/origin/git#forge-local-branches-on-mirrored-repos).

Pull requests opened on a repository created directly on Origin stay on Origin. They are not mirrored anywhere.
