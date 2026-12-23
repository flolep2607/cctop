# Deploy and host apps

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web

**Antigravity Apps** lets you build, deploy, and host live full-stack web apps, sites, and APIs on **Google Cloud Run** directly from [Remote Agents](/docs/remote-agents)—without configuring local cloud tooling. Describe what you want to build, and Antigravity prompts you to connect Google Cloud and handles project setup, deployment, **`.cloud.run`** domains, **Cloud Firestore**, and **Firebase Auth (Google Sign-In)**.

Availability

*   **Where it works**: Available in [Remote Agents](/docs/remote-agents) across the **Antigravity App** (`2.28.3+`, switch the runtime selector from **This Computer** to **Remote**), the **web** ([antigravity.google.com](https://antigravity.google.com)), **[Antigravity Mobile](/docs/mobile/overview)** (Android, iOS, and iPadOS), and **Antigravity CLI** (`--remote-agent`). Not yet available for local (**This Computer**) desktop sessions.
*   **Eligible accounts**: Requires a personal Google Account on **Google AI Pro** or **Google AI Ultra** (not available on Free plans, Google AI Plus, or work accounts).
*   **Starter Tier fallback**: No-cost **Google Cloud Starter Tier** availability depends on account and regional eligibility (see [Google Cloud Starter Tier eligibility](https://docs.cloud.google.com/docs/starter-tier#eligibility)). If your account isn’t eligible for Starter Tier, you can still deploy using a standard user-managed Google Cloud project with billing linked.

* * *

## Getting started

You don’t need to install the Google Cloud plugin manually—when you ask Antigravity to build or publish a web app in a Remote Agents conversation, the agent prompts you to connect Google Cloud automatically.

1.  Start a [Remote Agents](/docs/remote-agents) conversation in the **Antigravity App** (switch the runtime selector from **This Computer** to **Remote**), on [antigravity.google.com](https://antigravity.google.com), in **[Antigravity Mobile](/docs/mobile/overview)**, or with `agy --remote-agent`.
2.  Ask Antigravity to build and deploy your app to Google Cloud.
3.  Click **Connect** when the agent prompts you to connect **Google Cloud: Antigravity Apps** (you can also connect ahead of time from the **Apps** sidecar in the **Antigravity App** or on [antigravity.google.com](https://antigravity.google.com)).
4.  Confirm project selection and accept the Terms of Service in chat if prompted, then open the returned HTTPS URL.

![The Apps sidecar onboarding card prompting you to connect Google Cloud for instant HTTPS URLs, Cloud Run hosting, database, Sign-In, and up to 10 no-cost apps with no card required](/assets/image/docs/apps/apps-connect-google-cloud.png)

Deploying an app you built locally?

Push your local app to a GitHub repository (or upload the files as a **Resource** in a Remote Agents project) before deploying from Remote Agents.

* * *

## Example prompts

Open any prompt directly on the web or in the **Antigravity App** (select **Remote** in the runtime selector before sending), or copy it into a [Remote Agents](/docs/remote-agents) conversation. Each prompt works standalone in a new conversation—on your first deploy, Antigravity prompts you to connect Google Cloud in chat:

### Build and host a simple web app

```prompt
Build a clean Pomodoro timer web app with customizable focus and break intervals, deploy it live to Google Cloud Run, and share the HTTPS URL.
```

### Build a web app with a custom `.cloud.run` domain

```prompt
Build a Markdown-to-slides presentation builder web app, deploy it live to Google Cloud Run, and map a custom .cloud.run domain.
```

### Build a full-stack app with sign-in and a database

```prompt
Build a team lunch poll web app with Google Sign-In and Cloud Firestore storage, deploy it live to Google Cloud Run, and map a .cloud.run domain.
```

* * *

## What’s included

Antigravity Apps provisions and manages your Google Cloud Run deployments end to end—covering no-cost Starter Tier hosting, custom `.cloud.run` domains, full-stack backends, and live management from the **Apps** sidecar.

### Tier limits

Eligible personal accounts get one Google-managed **No-cost** Starter Tier project (shared across supported Google tools, with no fixed expiration and no credit card required), or you can deploy to any existing billed Google Cloud project:

| Capability | No-cost Starter Tier | Standard Google Cloud billing |
| --- | --- | --- |
| **Live apps (Cloud Run services)** | Up to **10 no-cost apps** per user | Standard Google Cloud project quotas |
| **Credit card required** | No (no-cost Starter Tier, no billing account needed) | Yes (linked Cloud Billing account) |
| **HTTPS URLs and `.cloud.run` domains** | Included | Included (plus third-party custom domains) |
| **Scaling and deployment** | Single supported region, 1 max instance, no CPU boost, direct source upload (`--no-build`) | Multi-region, full autoscaling, custom CPU/memory, and server-side container builds |
| **Services and APIs** | Cloud Firestore, Firebase Auth (Google Sign-In), Cloud SQL, Maps APIs, and Workspace APIs | Full Firestore, Firebase Auth, and all Google Cloud APIs |

If your account isn’t eligible for Starter Tier—or when you need more than 10 apps, autoscaling, third-party domains, or additional Google Cloud APIs—use a standard Google Cloud project or click **Upgrade** in the **Apps** sidecar to link billing **in place** with zero redeployment. For full Starter Tier quotas, eligibility rules, and upgrade details, see the [Google Cloud Starter Tier overview](https://docs.cloud.google.com/docs/starter-tier).

### Custom `.cloud.run` domains

Every app gets an instant HTTPS Cloud Run URL. To map a custom `<subdomain>.cloud.run` domain at no additional cost, ask Antigravity in chat—or click the edit (pencil) icon on a service in the **Apps** sidecar (in the **Antigravity App** or on [antigravity.google.com](https://antigravity.google.com)), enter your subdomain, and click **Save**. You can also rename the app’s display **Name** in the same editor without changing its Cloud Run service ID; URL updates take `~8–10s`.

![The Apps sidecar inline editor for renaming an app display name and mapping a custom .cloud.run subdomain](/assets/image/docs/apps/apps-domain-editor.png)

*   **Length and characters**: 6–63 lowercase letters (`a`–`z`), numbers (`0`–`9`), or hyphens (`-`); must start and end with a letter or number (no dots, paths, or `xn--`).
*   **Disallowed segments**: Google Cloud region names (for example, `us-central1`) and `admin`, `api`, `auth`, `cloud`, `gcp`, `google`, `www`.
*   **Disallowed full subdomains**: `canary`, `development`, `preview`, `production`, `sandbox`, `staging`, `testing` (compound names such as `my-sandbox.cloud.run` are allowed).

### Backends and Google Cloud APIs

*   **Firebase Auth (Google Sign-In)**: Antigravity creates or reuses a Firebase Web App, enables Google Sign-In, and authorizes your Cloud Run and `.cloud.run` redirect URIs automatically.
*   **Cloud Firestore**: Antigravity provisions a Firestore database and deploys scoped `firestore.rules` (authenticated, user-scoped access).
*   **Other bundled APIs**: Starter Tier projects also include **Cloud SQL**, **Google Maps APIs**, and **Google Workspace APIs** (see the [Google Cloud Starter Tier overview](https://docs.cloud.google.com/docs/starter-tier) for quotas).

Antigravity automatically configures apps it builds to listen on `0.0.0.0:${PORT:-8080}`. Starter Tier direct uploads support Node.js (`nodejs24` / `nodejs22`), Python (`python314` / `python313`), and Go (`go126`, or `osonly24` for precompiled binaries).

### Managing live apps in the sidecar

In the **Antigravity App** (in a **Remote** conversation) and on [antigravity.google.com](https://antigravity.google.com), open **Apps** in the right-hand side panel to manage deployments without running commands (on **Antigravity Mobile** and **Antigravity CLI**, manage deployments through chat):

![The Apps sidecar showing a No-cost Starter Tier project with three deployed Cloud Run apps, Cloud Run and mapped .cloud.run URLs, a 3 of 10 no-cost apps quota bar, and an Upgrade button](/assets/image/docs/apps/apps-sidecar-live.png)

*   **Project switcher**: Switch between active Google Cloud projects (Starter Tier projects show a **No-cost** label).
*   **Service list**: Check live status, edit the display **Name** or `.cloud.run` **URL**, copy or open the HTTPS URL, and click the gear icon for Cloud Run details and metrics.
*   **Quota and Console**: Track your **10 no-cost apps** quota, click **Upgrade** (or **Link Billing**) in place, or click **Console** in the footer to open Google Cloud Console.

* * *

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| **Can’t connect Google Cloud** | Confirm you’re signed in with a personal **Google AI Pro** or **Google AI Ultra** account in a [Remote Agents](/docs/remote-agents) conversation (**Antigravity App** with **Remote** selected, [antigravity.google.com](https://antigravity.google.com), Antigravity Mobile, or `agy --remote-agent`). Connect from the agent’s prompt or the **Apps** sidecar rather than running `gcloud auth login`. |
| **Account not eligible for Starter Tier** | Starter Tier eligibility depends on account history and supported territories (see [Google Cloud Starter Tier eligibility](https://docs.cloud.google.com/docs/starter-tier#eligibility)). Select or create a standard Google Cloud project with billing linked instead. |
| **Terms of Service prompt during first deploy** | Review and confirm acceptance in chat so Antigravity can finish provisioning your no-cost Starter Tier project. |
| **Reached the 10-app Starter Tier limit** | Delete an unused Cloud Run service in Google Cloud Console, switch to an existing billed project in the **Apps** sidecar, or click **Upgrade** to link billing in place with zero redeployment. |
| **Existing repo fails to start on Starter Tier** | Starter Tier uploads your prebuilt workspace directly (`--no-build`). Make sure `.gcloudignore` does not exclude runtime dependencies such as `node_modules/` or built output folders. |
| **`.cloud.run` domain rejected** | Verify the subdomain is 6–63 lowercase letters, numbers, or hyphens, doesn’t start or end with `-`, and follows the reserved-name rules in [Custom `.cloud.run` domains](#custom-cloudrun-domains). |

* * *

## Next steps

*   [Google Cloud Starter Tier overview](https://docs.cloud.google.com/docs/starter-tier): Full Starter Tier quotas, eligibility criteria, supported services, and upgrade details.
*   [Remote Agents](/docs/remote-agents): Learn how cloud environments, GitHub resources, environment variables, and network secrets work.
*   [Antigravity Mobile](/docs/mobile/overview): Build, monitor, and deploy remote apps from Android, iOS, and iPadOS.