# Business troubleshooting

Use this guide to resolve common sign-in, plan selection, billing, IAM, policy, and regional networking issues across **Gemini Team plans**, **Google Workspace**, **Gemini Enterprise**, and **Google Cloud** deployments.

## Common sign-in and license issues

### Sign-in and plan selection

****No plan found** (or _No plan found for this account_):**

*   **Cause**: Workspace pay-as-you-go isn’t set up yet, prepaid credits are at `$0`, **Google Cloud Platform** is turned off in the Google Admin console, or your Workspace subscription isn’t eligible.
*   **Resolution**: Click **Get access through my organization** (or **Request access**), or ask a Workspace super administrator to turn on **Pay-as-you-go usage** and add prepaid credits in the [Gemini Admin Console](/docs/business/gemini-admin-console) (see [Set up pay-as-you-go](/docs/workspace#set-up-pay-as-you-go)). To connect a Google Cloud project instead, click **Use a Google Cloud project ID** (see [Gemini API](/docs/gemini-api)).

****Multiple plans or licenses appear during sign-in**:**

*   **Cause**: Your account has access through more than one path (for example, Workspace pay-as-you-go and a Google Cloud project license).
*   **Resolution**: On **Select plan**, choose the plan your team uses under **Your plans**. Google Workspace and Gemini Admin Console plans appear as **`<Tier name> for <Organization>`** (such as **Google Workspace Business Standard for acme.com** or **Google AI Expanded Access for acme.com**), while Google Cloud console licenses appear as **Gemini Enterprise <Edition> - <project-id>**.

****Signed in with a personal account or personal plan instead of a business plan**:**

*   **Cause**: Signed in with a `@gmail.com` account, or selected a personal plan on **Select plan**.
*   **Resolution**: If you’re signed in with your work account, open **Settings > Account** and click **Manage** next to **Your plan**. If you signed in with `@gmail.com`, sign out (run `/logout` in the CLI) and click **Continue with Google** with your work account.

****BYOID sign-in fails in Android Studio**:**

*   **Cause**: Android Studio doesn’t support third-party Workforce Identity Federation providers.
*   **Resolution**: Use VS Code, JetBrains IDEs, the Antigravity App, or the Antigravity CLI (`agy`).

### Billing, quotas, and prepaid credits

****Antigravity shows “Starter Quota” on a Team Standard free trial**:**

*   **Symptom**: Users on a **Team Standard** free trial can sign in to Antigravity, but the app displays **Starter Quota** instead of full Team Standard quota, and [Remote Agents](/docs/remote-agents) and [Remote Control](/docs/remote-control) aren’t available.
*   **Cause**: This is expected for standalone **Team Standard** free trials (organizations without another active paid Google Workspace subscription); Starter Quota access is also subject to account eligibility. Organizations with an existing active paid Google Workspace subscription receive full quota and remain eligible for remote features during a Team Standard trial. Verifying your domain doesn’t change trial quota.
*   **Resolution**: Full quota and remote-feature eligibility unlock automatically when your trial converts to a paid subscription (remote features are off by default; see [Remote features](/docs/business/gemini-admin-console#remote-features)). To unlock full quota right away, ask your administrator to end the free trial early and start paid service in the [Google Admin console](https://admin.google.com) under **Billing > Subscriptions** (click **Start paid service**, then **Start paid service now**). Ending a free trial early prorates charges for the current month and can’t be undone. Quota typically updates within **15 minutes**. See [Gemini Team plans](/docs/teams) for details.

****Pay-as-you-go isn’t available** (subscription, free trial, or region error):**

*   **Error messages**: `"Antigravity is not currently available in your subscription."`, `"Pay-as-you-go isn't available for this account yet"`, `"Pay-as-you-go usage isn't available during your free trial."`, or `"Pay-as-you-go isn't available in your region"`.
*   **Cause**: Your Google Workspace subscription is billed by **invoice (offline terms)**, managed through a **reseller (resold)**, uses a **non-card payment method** (such as PayPal or SEPA), is in a **free trial**, is in an **unsupported country/region**, or is on an ineligible edition ([Education](/docs/workspace#google-workspace-for-education), Nonprofit, Frontline, or Essentials).
*   **Resolution**: Gemini Admin Console pay-as-you-go requires a paid, direct online, card-paying Business or Enterprise subscription (or the **Google AI Expanded Access** add-on) in a [supported region](/docs/faq#business-and-workspace-regional-availability). End your free trial in [admin.google.com](https://admin.google.com) to switch to a paid subscription, or deploy [Gemini Enterprise plans](/docs/enterprise) (via the Google Cloud console, Google Cloud Sales, or an authorized reseller) or connect a [Google Cloud project or API key](/docs/gemini-api).

****Payment information or payment method needs updating**:**

*   **Error messages**: `Your payment information needs to be updated.` (**Fix now**) or `Your payment method needs updating` (**Update payment method**).
*   **Cause**: Your Workspace payment method requires verification or mandate approval before pay-as-you-go billing can activate.
*   **Resolution**: Click **Fix now** (or **Update payment method**) in the [Gemini Admin Console](https://gemini.admin.google.com) to update your card or approve the payment mandate. Pay-as-you-go stays off until the payment alert is resolved.

****Organization’s prepaid credit balance is exhausted**:**

*   **Error message**: `"Your organization's prepaid balance is insufficient. Contact your administrator to add prepaid credits."`
*   **Cause**: Shared prepaid credits are `$0` or slightly negative (from asynchronous usage deduction), auto-reload is off or reached its monthly cap, or the billing account is on hold/closed.
*   **Resolution**: Ask your Workspace super administrator to click **Buy credits** (clearing any negative balance) or raise the auto-reload limit under **Usage & spend** in the [Gemini Admin Console](https://gemini.admin.google.com), and allow up to **5 minutes** for access to resume (or ask your Cloud Billing administrator for self-serve Gemini Enterprise credits). If the switch is disabled with `...Please make sure your payments info is updated in admin console.` or `...Please contact support.`, update payment details in [admin.google.com](https://admin.google.com) or contact **Google Workspace Support**.

****5-hour or weekly per-user quota is exhausted** (Gemini Team plans):**

*   **Cause**: You reached your individual 5-hour or weekly Gemini quota limit on a **Gemini Team Standard** or **Team Premium** plan and pay-as-you-go overages are off.
*   **Resolution**: Check your remaining quota and local reset time in **Settings** > **Models** (or **View Usage** in the model selector) in the Antigravity App, or by running [`/usage`](/docs/cli/commands/usage) in the Antigravity CLI, and wait for the window to reset—or ask your administrator to enable pay-as-you-go prepaid credits under **Usage & spend** in the [Gemini Admin Console](https://gemini.admin.google.com).

****Weekly pooled quota is exhausted** (with a reset time shown):**

*   **Cause**: Your Gemini Enterprise edition’s 7-day shared quota pool (or single-user weekly limit) is used up and pay-as-you-go overages are off.
*   **Resolution**: Wait until the displayed quota reset time, or ask your administrator to enable pay-as-you-go usage above quota.

### Gemini Enterprise and Google Cloud IAM

****No Gemini Enterprise license was found for this project and location**:**

*   **Error messages**: `No Gemini Enterprise license was found for this project and location` or `No license available for this project and location`.
*   **Cause**: Missing seat, disabled regional toggle, or ineligible billing account.
*   **Resolution**: Verify in the Google Cloud console that (1) your project links to an invoiced or upgraded self-serve Cloud Billing account _(upgrade out of Google Cloud Free Trial)_, (2) **AI developer tools** is toggled **On** for your location (`global`, `us`, or `eu`), and (3) your user has both an assigned seat (Standard/Plus) and `roles/discoveryengine.agentspaceUser`.

****Administrator can configure settings in the Google Cloud console, but can’t sign in**:**

*   **Cause**: Missing end-user IAM role.
*   **Resolution**: `roles/discoveryengine.agentspaceAdmin` does not grant end-user access. Grant the administrator `roles/discoveryengine.agentspaceUser` as well.

****Service agent `SERVICE_AGENT_EMAIL` not found**:**

*   **Cause**: Missing Business AI Code service identity on the project.
*   **Resolution**: In **Gemini Enterprise > Settings > AI developer tools**, turn the **AI developer tools** toggle **Off** and back **On** _(your settings are preserved)_, or provision the identity via `gcloud beta services identity create --service=businessaicode.googleapis.com --project=PROJECT_ID` and bind `roles/businessaicode.serviceAgent` ([Service agent troubleshooting](https://docs.cloud.google.com/gemini/enterprise/docs/ai-developer-tools-settings#service-agent-not-found)).

### Policies, tools, and networking

****Agent can’t read files outside the workspace folder**:**

*   **Cause**: Initial security policy default.
*   **Resolution**:
    *   **Google Cloud console (Gemini Enterprise)**: Under **Gemini Enterprise > Settings > AI developer tools**, **Outside of file access policy** defaults to `Deny` on first setup—switch it to `Always ask` to let developers approve external file access.
    *   **Gemini Admin Console (Gemini Team plans and Workspace)**: Under **Developer tools > Antigravity > Security**, **Permission preset** defaults to **Auto** (outside-workspace file access requires approval); developers can approve prompts or admins can adjust the preset (see [Gemini admin console](/docs/business/gemini-admin-console)).

****MCP tools or `/browser` aren’t available**:**

*   **Cause**: Disabled by default in the Google Cloud console, or turned off by an administrator.
*   **Resolution**:
    *   **Google Cloud console (Gemini Enterprise)**: Enable **MCP servers** or **Browser access** under **Gemini Enterprise > Settings > AI developer tools** (disabled by default; see [Admin controls and security](/docs/business/security)).
    *   **Gemini Admin Console (Gemini Team plans and Workspace)**: Check **Developer tools > Antigravity > Security** to confirm **MCP servers** and **Browser** are turned on (enabled by default).

****`x509` TLS certificate mismatch in `us` or `eu` regions**:**

*   **Cause**: Global Private Google Access / PSC wildcard certificate (`*.googleapis.com`) doesn’t match multi-level `*.<location>.rep.googleapis.com` hostnames.
*   **Resolution**: Route `businessaicode.<location>.rep.googleapis.com` and `aiplatform.<location>.rep.googleapis.com` through a **regional** Private Service Connect endpoint while keeping `businessaicode.googleapis.com` and `cloudcode-pa.googleapis.com` on your global endpoint. See [Networking and endpoints](/docs/business/networking#private-service-connect-psc-for-regional-endpoints).

## API provisioning order before purchasing licenses

Caution

**Enable `discoveryengine.googleapis.com` and `businessaicode.googleapis.com` before purchasing new subscriptions**: New Gemini Enterprise subscription purchases in the Google Cloud console can fail to provision if the **Discovery Engine API** (`discoveryengine.googleapis.com`) and **Business AI Code API** (`businessaicode.googleapis.com`) aren’t enabled first _(also enable the **Gemini Platform API**, `aiplatform.googleapis.com`, if using pay-as-you-go overages or third-party models)_. Enable the APIs in the Google Cloud console and wait about 5 minutes for propagation before completing your purchase.

## Collect diagnostic logs for support

*   **Google Workspace administrators**: Open a Tech or Billing case with Google Workspace Support from the [Gemini Admin Console](https://gemini.admin.google.com) or [Google Admin console](https://admin.google.com) _(you don’t need a Google Cloud Support account)_.
*   **Gemini Enterprise and Google Cloud administrators**: Open a case with Google Cloud Support.
*   **Developers and end users**: Contact your organization’s IT administrator with the diagnostics below (or submit in-app feedback via **Settings > Give Feedback** with **Attach Antigravity server logs** selected).

Include any error message (and trace ID, if shown) along with the log file from your most recent session:

*   **Antigravity CLI**:
    *   **Linux and macOS**: `~/.gemini/antigravity-cli/cli.log` _(earlier session logs are in `~/.gemini/antigravity-cli/log/`)_
    *   **Windows**: `%USERPROFILE%\.gemini\antigravity-cli\cli.log` _(earlier session logs are in `%USERPROFILE%\.gemini\antigravity-cli\log\`)_
*   **Antigravity App**:
    *   **macOS**: `~/Library/Logs/Antigravity/language_server.log` _(and `main.log`)_
    *   **Linux**: `~/.config/Antigravity/logs/language_server.log` _(and `main.log`)_
    *   **Windows**: `%APPDATA%\Antigravity\logs\language_server.log` _(and `main.log`)_

## Related pages

[Gemini admin console](/docs/business/gemini-admin-console)Configure permission presets, browser and MCP controls, and prepaid credits.

[Gemini Enterprise plans](/docs/enterprise)Review billing prerequisites, IAM roles, and AI developer tools setup.

[Gemini API troubleshooting](/docs/gemini-api#troubleshooting)Resolve aiplatform.endpoints.predict IAM errors and Model Garden availability.