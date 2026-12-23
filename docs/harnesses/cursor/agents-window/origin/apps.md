#### Origin

# Origin apps

> [!NOTE]
>
> Origin is currently released in early beta. You can create repos, push and pull with git, mirror from GitHub, browse and search code, open and merge pull requests, and share with your Grok Build team.

Add third-party apps to your codebase from the [Origin App Marketplace](https://cursor.com/codebase/apps), or build a private app that calls the [Origin API](/build/agents-window/api/origin).

You install and manage apps in [Origin's app settings](https://cursor.com/codebase/settings/apps), the **Apps** page in [codebase settings](/build/agents-window/origin/settings#codebase-settings). To see which apps are installed on a repository, open the **Apps** tab in its [repository settings](/build/agents-window/origin/settings#apps).

## Third-party apps

The [Origin App Marketplace](https://cursor.com/codebase/apps) includes these apps. To install one on your codebase, sign in to Grok Build and open the app's listing page.

| Category | Apps |
| --- | --- |
| Deployments | [Cloudflare](https://cursor.com/codebase/apps/public/cloudflare), [Netlify](https://cursor.com/codebase/apps/public/netlify), [Render](https://cursor.com/codebase/apps/public/render), [Spacelift](https://cursor.com/codebase/apps/public/spacelift-deploy-us), [Vercel](https://cursor.com/codebase/apps/public/vercel) |
| CI | [Buildkite](https://cursor.com/codebase/apps/public/buildkite), [CircleCI](https://cursor.com/codebase/apps/public/circleci), [CloudBees](https://www.cloudbees.com/blog/enterprise-jenkins-now-builds-from-cursor-origin), [Depot](https://cursor.com/codebase/apps/public/depot), [EngFlow](https://cursor.com/codebase/apps/public/engflow), [Namespace](https://cursor.com/codebase/apps/public/namespacelabs), [RWX](https://cursor.com/codebase/apps/public/rwx), [Tuist](https://cursor.com/codebase/apps/public/tuist) |
| Code review | [CodeRabbit](https://cursor.com/codebase/apps/public/coderabbitai), [Greptile](https://cursor.com/codebase/apps/public/greptile), [Tenki](https://cursor.com/codebase/apps/public/tenki) |
| Security | [Artemis Security](https://cursor.com/codebase/apps/public/artemis-security), [Semgrep](https://cursor.com/codebase/apps/public/semgrep), [Socket Security](https://cursor.com/codebase/apps/public/socket-security), [Upwind](https://cursor.com/codebase/apps/public/upwind-security) |
| Monitoring | [Sentry](https://cursor.com/codebase/apps/public/sentry) |
| Project management | [Linear](https://cursor.com/codebase/apps/public/linear) |

> [!NOTE]
>
> On repositories [mirrored from GitHub](/build/agents-window/origin/mirror-github), Origin apps are read-only: they can read and clone the repository and sync the mirror, but Origin rejects pull requests, checks, pushes, and other writes. See [Mirrored repositories](/build/agents-window/api/origin#mirrored-repositories). Mirrored repositories keep their CI and integrations on GitHub.

## Build your own app

To call the Origin API, [build a private app](/build/agents-window/origin/apps/build-app) for your team. Apps authenticate with app JWTs and installation access tokens. The [Origin API reference](/build/agents-window/api/origin) covers the base URL, authentication, scopes, webhooks, and endpoints.

The marketplace is open to submissions. To list your app for every Origin team, make it public and [submit it for review](/build/agents-window/origin/apps/publish).
