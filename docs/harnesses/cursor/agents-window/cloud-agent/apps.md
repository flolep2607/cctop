#### Cloud Agents

# Apps

[Cloud Agents](/build/agents-window/cloud-agent) can build a working web app, like a dashboard, portal, or microsite. You describe what you want to build, and Grok Build handles the hosting, database, auth, and secrets.

## Getting started

Be explicit that you want Grok Build to build an app. You can start from scratch, which creates a new repository on [Grok Build Origin](/build/agents-window/origin), or ask Grok Build to deploy an app from an existing GitHub repository. Remember to use a cloud agent; this feature is not supported locally.

Sample prompts:

* "Build an app that shows our weekly signups as a dashboard, with a chart and a table I can filter by plan."
* "Build an internal app where my team can submit bug reports and track their status."
* "Build a microsite for our product launch with a sign-up form that collects emails."
* "Deploy this repo as an app."

When Grok Build has prepared the app, it shows you a tray where you can preview the app and publish it. When you publish, you pick the app's URL (which you can change later) and Grok Build runs a series of deterministic and agentic security checks. If all checks pass, Grok Build returns a live link. If not, it lists what it needs to fix before the app can deploy. Tell the agent to fix the issues, then publish again. Nothing goes live before you choose to publish.

## How it works

* **Hosting.** Grok Build deploys each app in a dedicated account it creates for your team, or for you on an individual plan. Each hosting account is isolated from every other team's and user's.
* **Database.** If the app needs a database, Grok Build provisions a Postgres database for it automatically.
* **Auth.** Private and team apps sit behind Grok Build sign-in, so only the people you share with can open them. Users on individual plans can share apps publicly, which does not require Grok Build auth.
* **Secrets.** When you want the app to use your own resources or connect to other systems, like a data warehouse, Grok Build prompts you for the secrets it needs. The agent never sees the values. In most cases a team admin creates team secrets in the [Apps dashboard](https://grok.com/dashboard/shared-resources/apps/security/secrets). If you have access to create personal secrets, you can add your own.

You can bring your own resources and integrations. Configure secrets and keys for them while building your app or in the [Apps dashboard](https://grok.com/dashboard/shared-resources/apps/security/secrets).

To give a published app one of your saved secrets, open the app's **Secrets** section in the Apps dashboard and click **Add secret**. A new deployment with the secret starts right away. If the secret is limited to other apps, **Widen and add** also gives this app access to it.

## Sharing

| Visibility | Who can open it |
| :--------- | :-------------- |
| People you invite | Only you or specific team members and groups that are signed into Grok Build |
| Team | You and your entire Grok Build team, signed in to Grok Build |
| Public | Anyone with the link |

Public sharing is disabled by default for Teams and Enterprise. A team admin can turn it on in the [Apps dashboard](https://grok.com/dashboard/shared-resources/apps).

To change who can open an app, use the **Access** section on the app's page in the Apps dashboard. Pick a visibility under **Who can access**, then click **Add people or groups** and give each person or group a role:

| Role | What they can do |
| :--- | :--------------- |
| Viewer | Open the app while it's private |
| Editor | Open the app and republish it from their agents |

Editors can change the app's code, including code that uses your secrets and API keys, and publish it to the app's address. Only add people you trust with those keys. Only the owner can change the app's settings. An Editor sees the app's dashboard page read-only, with a "Shared with you" banner and without the app's actions, secrets, or access settings.

## API keys for Grok Bot and scripts

Private and team apps sit behind Grok Build sign-in, which automated tools can't get through. A Grok Build API key lets Grok Bot, scripts, CI jobs, and more use an app the way another signed-in user would.

### How it works

* **Personal API keys** open the apps their owner can open.
* **Team API keys** open only the team apps they've been given access to.
* **Public apps** open for either key, as they would for a normal visitor.

A key that isn't allowed in is treated like a user with no access, so the caller gets the sign-in redirect.

### Using it with an HTTP header

Send the key in the `x-cursor-app-token` header on every request:

```bash
curl -H "x-cursor-app-token: $CURSOR_API_KEY" https://<your-app-url>
```

The key only works as a header. There's no query parameter and no cookie, so your tool has to set the header on each request.

Requests made with a key are marked as automated and identify the key, never a person. See all the API keys tied to apps in the [Apps dashboard](https://grok.com/dashboard/shared-resources/apps/security/api-keys).

## Security and controls

The [Apps dashboard](https://grok.com/dashboard/shared-resources/apps) lists the apps you created and the apps shared with you. Team admins can see every app and secret on the team, and can unpublish any app.

Four checks run before every publish. They're always on, even when the security review is off:

* **Block secrets written in app files.** Stops the publish if a file contains an API key or access token.
* **Block credential files.** Stops the publish if it includes private keys, service-account keys, or files with auth tokens.
* **Never publish .env files.** Leaves `.env` files out of what ships.
* **Never publish source maps.** Removes source maps so visitors can't read the original source code.

On top of these, an AI security review reads the app's files and blocks serious issues before the app goes live. Team admins can add their own instructions to the review prompt in the [Apps dashboard](https://grok.com/dashboard/shared-resources/apps). Custom instructions can add rules, but they can't remove Grok Build's built-in checks.

Team admins can also:

* Turn Apps on or off for the team.
* Allow or disallow public apps. Disallowing them moves existing public apps back to team visibility.
* Allow or disallow API keys opening apps.
* Approve publishes the review blocked, except for malicious code, hardcoded secrets, or exposed credentials.
* On Enterprise plans, set an app retention period of 60 to 365 days under **Data retention**. Apps with no activity for that long are unpublished, and the owner is emailed 30 days before. An unpublished app's secrets and database can't be recovered.

Changes to these settings are recorded in the team's audit log.

## Availability

> [!NOTE]
>
> Apps is available on all paid plans with access to cloud agents.

SpaceXSI only provides technology and tools for you to use, does not provide any reps or warranties, and is not responsible for your apps, including your prompts and any outputs. Publication of an app does not constitute endorsement by SpaceXSI. A subdomain, associated account, published app(s) may be revoked, terminated, removed, or suspended if they violate these terms, the terms that govern your account, or the [Acceptable Use Policy](https://cursor.com/acceptable-use-policy), or for business, financial, or legal reasons. You also agree that hosting is separate from, and is not part of, SpaceXSI's services, and is provided "as is" and "as available."

## Related pages

* Learn more about [Cloud agent setup](/build/agents-window/cloud-agent/setup).
* Learn more about [Cloud agent security](/build/agents-window/cloud-agent/security).
