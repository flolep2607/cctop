# Google Workspace accounts

Use Google Antigravity with your Google Workspace `@yourcompany.com` account—no Google Cloud project required. A Workspace administrator can enable Antigravity in the **[Gemini Admin Console](https://gemini.admin.google.com)** using **Gemini Team plans**, **Pay-as-you-go** prepaid credits, or both stacked together _(standard Google Workspace subscriptions don’t bundle Antigravity usage automatically)_:

*   **[Gemini Team plans](#gemini-team-plans)**: Predictable per-user quotas (**Team Standard** or **Team Premium**, up to 200 seats), with or without Google Workspace.
*   **[Pay-as-you-go (prepaid credits)](#onboarding-workflow)**: Shared prepaid credits with no seat fee or seat caps for eligible Google Workspace organizations.

## Gemini Team plans

Prefer predictable per-seat usage instead of (or stacked with) Workspace pay-as-you-go? Subscribe directly and manage seats in the Gemini Admin Console—no Google Cloud setup required:

*   **[Buy Team Standard](https://workspace.google.com/solutions/routing?uj=agy&uj=entrypoint-xpaxs-agymarketinggtstandard)** or **[Buy Team Premium](https://workspace.google.com/solutions/routing?uj=agy&uj=entrypoint-xpaxs-agymarketinggtpremium)** (5x more usage; see [Plans and pricing](/pricing?tab=business)).
*   **Shared per-user quota**: Each seat includes a per-user quota shared between Antigravity and Gemini agent.
*   **Terms and privacy**: Governed by the [Antigravity Terms of Service](/terms) and [Google Privacy Policy](/privacy); by default, data processed by Antigravity in Gemini Team plans is not used to train AI models.

See **[Gemini Team plans](/docs/teams)** for full setup steps, included models, and compliance scope.

## Pay-as-you-go eligibility

While **Gemini Team plans** are open to any business, Workspace pay-as-you-go with prepaid credits has specific subscription requirements:

| Status | Google Workspace subscriptions & capabilities |
| --- | --- |
| **Eligible** | Paid, card-paying Google Workspace **Business** (Starter, Standard, Plus) and **Enterprise** (Starter, Standard, Plus) subscriptions (or the **Google AI Expanded Access** add-on) purchased directly online in [supported regions](/docs/faq#business-and-workspace-regional-availability), with **no seat cap**. |
| **Not eligible** | Invoiced (offline terms), reseller-managed, non-card payment methods (such as PayPal or SEPA), free trials, and [Education](#google-workspace-for-education), Nonprofit, Frontline, or Essentials editions. |
| **Compliance boundary** | Doesn’t support BYOID / Workforce Identity Federation, regional data residency (DRZ), VPC Service Controls, self-serve Cloud Audit Logs (or CMEK on Cloud Logging buckets), or [Google Cloud compliance offerings](https://cloud.google.com/security/compliance) such as HIPAA. |

*   **Terms and privacy**: Governed by the [Antigravity Terms of Service](/terms) and [Google Privacy Policy](/privacy); by default, data processed by Antigravity using prepaid credits is not used to train AI models.

If your organization falls outside these requirements, deploy [Gemini Enterprise plans](/docs/enterprise) on Google Cloud or connect a [Google Cloud project via the Gemini API](/docs/gemini-api) instead.

## Accounts and supported clients

| Category | Details |
| --- | --- |
| **Verified work accounts** | Domain- or email-verified `@yourcompany.com` accounts. `@gmail.com` accounts (including personal and Google Workspace Individual) use [individual plans](/docs/plans). |
| **Supported clients** | **Antigravity App**, **Antigravity CLI (`agy`)**, and **[IDE extensions](/docs/ide/extensions)** (VS Code, Visual Studio, Eclipse, JetBrains IDEs, Android Studio, Zed, Xcode). |
| **Remote features** | **[Remote Control](/docs/remote-control)** and **[Remote Agents](/docs/remote-agents)** (`antigravity.google.com/remote` and [Antigravity Mobile](/docs/mobile/overview/#eligibility) on Android, iOS, iPadOS) are available on pay-as-you-go or eligible [Gemini Team plans](/docs/teams) once enabled by an admin (off by default; see [remote feature requirements](/docs/business/gemini-admin-console#remote-features)). |
| **Not supported** | Standalone **Antigravity IDE** is personal Google Accounts only; **Antigravity Web** and **Antigravity Mobile** aren’t supported for **Gemini Enterprise** accounts. |

How credits work alongside other plans

Workspace prepaid credits don’t cover **Google AI Studio** (which requires a Google Cloud Billing account). Existing [Gemini Enterprise licenses](/docs/enterprise) and [Google Cloud project billing](/docs/gemini-api) continue to work alongside Workspace plans.

## Onboarding workflow

Select your role to sign in or set up Antigravity for your organization:

### For developers

#### Sign in with a work account

1.  **Install a supported client**
    
    [Download the Antigravity App, install the Antigravity CLI, or add an IDE extension](/download).
    
2.  **Sign in with your `@yourcompany.com` account**
    
    *   **Antigravity App**: Click **Continue with Google** and sign in with your `@yourcompany.com` account.
    *   **Antigravity CLI (`agy`)**: Run `agy`, select **Continue with Google**, and sign in with your `@yourcompany.com` account. Run `/logout` first if you need to switch accounts.
    *   **IDE extensions**: Click **Sign In** and complete browser sign-in with your `@yourcompany.com` account.
    
    ![The Welcome to Antigravity screen in the Antigravity App, showing the Continue with Google button and the Use enterprise SSO (Workforce Identity Federation) option](/assets/image/docs/enterprise/business-account-sign-in.png)
    
3.  **Confirm or request your plan**
    
    | What you see | What to do |
    | --- | --- |
    | **Single plan** | Antigravity selects your Workspace plan automatically—no action needed. |
    | **Multiple plans** | On **Select plan**, pick **`<Tier name> for <Organization>`** under **Your plans** (for example, **Google Workspace Business Standard for acme.com** or **Google AI Expanded Access for acme.com**) and click **Next**. |
    | **No plan found** | Click **Get access through my organization** (or **Request access**) to email your Workspace super administrator, or click **Use a Google Cloud project ID** to connect a [Google Cloud project](/docs/gemini-api) or [Gemini Enterprise license](/docs/enterprise). Once pay-as-you-go and prepaid credits are enabled, reopen Antigravity or open **Settings > Account > Manage**. |
    
    ![The Select plan screen in the Antigravity App, showing Google Workspace Business Standard for acme.com (Managed by acme.com) selected under Your plans alongside Gemini Enterprise Plus - acme-cloud-prod (Location: Global) and Other plan options](/assets/image/docs/enterprise/select-billing-model-subscription.png)
    
    ![The Select plan screen in the Antigravity App when no plan is configured yet, showing No plan found for this account, the Get access through my organization button, and Use a Google Cloud project ID](/assets/image/docs/enterprise/workspace-no-plan-found.png)
    
4.  **Accept the data-use notice**
    
    On your first business sign-in, review **Terms of Service & Data Use** and click **Continue**. Prompts and responses aren’t used to train models.
    

#### Manage your plan later

*   **Switch plans or projects**: Open **Settings > Account** in the Antigravity App and click **Manage** next to **Your plan**.
*   **When credits run out**: Ask your Workspace administrator to add prepaid credits or turn on auto-reload.
*   **Available models**: See [Supported models](#supported-models) below for included Gemini 4 models and administrator-managed third-party models.

#### Start building

Once you’re signed in, explore core Antigravity workflows—or try a guided walkthrough in [Learn with Antigravity](/docs/learn):

[Start your first project](/docs/getting-started#start-a-project)Open a folder or isolated Git worktree in the App, run the CLI in your repository, or chat from your IDE.

[Add context with @ mentions](/docs/at-mentions)Attach files, directories, symbols, and connected tools directly to your prompt.

[Run slash commands](/docs/slash-commands)Draft a plan before editing with /plan, test web apps with /browser, or coordinate multi-agent /swarm runs.

[Explore features, skills, and MCP](/docs/features)Browse all App and CLI features, connect MCP servers, and customize agent behavior with skills and rules.

### For administrators

#### Set up pay-as-you-go

Pay-as-you-go is off by default. Before starting, confirm in the [Google Admin console](https://admin.google.com) that **Google Cloud Platform** (and Additional Google services, where applicable) is turned on for your users.

Complete these steps as a Workspace super administrator:

1.  **Open Usage & spend**
    
    Sign in to the **[Gemini Admin Console](https://gemini.admin.google.com)** and select **Usage & spend** in the left navigation (or click **Manage** next to **Manage pay-as-you-go usage** on **Home** or **Developer tools > Antigravity**, if shown).
    
    *   You can also start from **Get started** on [Plans and pricing](/pricing?tab=business) or the link in a user’s access-request email.
    *   Seeing an availability notice such as `"Antigravity is not currently available in your subscription."`? See [Pay-as-you-go isn’t available](/docs/business/troubleshooting#pay-as-you-go-isnt-available) for alternative paths.
2.  **Turn on pay-as-you-go**
    
    Toggle on **Pay-as-you-go usage** (or **Pay-as-you-go** on the onboarding page). Billing setup can take up to a minute.
    
3.  **Buy prepaid credits**
    
    Click **Buy credits** and complete your purchase using your Workspace payment profile.
    
    ![The Usage & spend page in the Gemini Admin Console for Acme Corp, showing Pay-as-you-go usage toggled on with a $100.00 prepaid credit balance, auto reload enabled, and a Buy credits action](/assets/image/docs/enterprise/workspace-gac-paygo.png)
    
    *   **Terms**: Usage is governed by the [Antigravity Terms of Service](/terms) (company data is not used to train AI models by default); prepaid credit purchases are governed by the [Supplemental Paid Credit Terms](https://cloud.google.com/terms/supplemental-paid-credit).
    *   **Billing entity**: Charges come from the [Google Cloud contracting entity](https://cloud.google.com/terms/google-entity) for your billing country, which in some countries differs from your Google Workspace billing entity.
    *   **Existing Cloud Billing accounts**: You can’t link an existing Cloud Billing account here—to bill a Google Cloud project instead, see [Gemini API](/docs/gemini-api).
4.  **Set up auto-reload (optional)**
    
    Turn on **auto reload** and set a **monthly maximum** so credits replenish automatically within your budget.
    
5.  **Review Antigravity policies (optional)**
    
    Open **Developer tools > Antigravity** ([`gemini.admin.google.com/antigravity`](https://gemini.admin.google.com/antigravity)) to configure permission presets, browser access, MCP servers, and model availability.
    
6.  **Notify your users**
    
    Allow up to **15 minutes** for initial access to activate (and up to **5 minutes** after credit top-ups). Notify any users who requested access so they can sign in with **Continue with Google**—access requests email super administrators directly without creating an approval queue.
    

Enabling or disabling Antigravity access

Turn Antigravity on or off in the [Google Admin console](https://admin.google.com) under **Apps > Additional Google services > Google Cloud Platform > AI developer tools settings** by allowing or blocking **AI developer tools** (enabled by default unless an administrator has already turned it off). Security, feature, and model policies remain in the Gemini Admin Console. Don’t disable the **Gemini Enterprise** service in the Google Admin console solely to turn off Antigravity.

#### Configure Antigravity settings and monitor spend

Workspace pay-as-you-go shares the **[Gemini Admin Console](/docs/business/gemini-admin-console)** (`gemini.admin.google.com/antigravity`) with **Gemini Team** plans and certain **Gemini Enterprise** plans not managed in the Google Cloud console. See the full guide for:

*   **Service access**: Turning **AI developer tools** access on or off in the [Google Admin console](https://admin.google.com).
*   **Security & local policies**: **Permission preset** (**Request Review**, **Auto**, or **Turbo**), **Browser** and **MCP servers** allowlists, and locked-off telemetry.
*   **Remote features**: **Remote Control** and **Hosted remote agents** (both off by default), plus **Remote agent permission preset**.
*   **Model availability**: **Allowed models** controls for first-party Gemini and third-party partner models.
*   **Usage & spend**: Prepaid credit balances, **Buy credits**, auto-reload monthly spend limits, and credit terms.

## Supported models

**Gemini Team plans** and **Google Workspace pay-as-you-go** include these models, subject to your administrator’s **Allowed models** setting in **Developer tools > Antigravity**:

*   **[Gemini Carbon](/blog/gemini-4-carbon-in-google-antigravity)**, **[Gemini Helium](/blog/gemini-helium-in-google-antigravity)**, **[Gemini Hydrogen](/blog/gemini-4-hydrogen-in-google-antigravity)**, and **[Gemini Neon](/blog/gemini-4-neon-in-google-antigravity)**
*   **[Orchestrator](/docs/models#orchestrator)**: Available automatically in the App and CLI under **All Gemini models** or **All models, including third-party models**, with custom planner and executor selection in local sessions on **Antigravity App `v2.40.0+`** and **CLI `v1.5.28+`**.
*   **Claude Sonnet 5.5 (thinking)** and **Claude Opus 5.5 (thinking)**: Billed from your organization’s prepaid credit balance.

**Gemini Argon** and **Gemini 3.8 Flash** are available on [Gemini Enterprise](/docs/business/models) only.

Third-party models on work and business accounts

On **Gemini Team plans**, base plan quota covers Google Gemini models—third-party models require **pay-as-you-go** with prepaid credits (pay-as-you-go and third-party models aren’t available during free trial periods). For full requirements across work and business accounts (as distinct from personal Google One plans), see [How do I access third-party models with a work account?](/docs/faq#how-can-i-access-third-party-models-with-a-work-account).

## Google Workspace for Education

Eligible **18+** Google Workspace for Education users can access Antigravity in three ways:

*   **Free tier**: Sign in with your Education account where allowed by your institution.
*   **Paid individual plans**: Sign in with a personal `@gmail.com` account to subscribe to **Google AI Pro** or **Google AI Ultra** (see [Plans](/docs/plans)).
*   **University labs and departments**: Connect a [Google Cloud project or API key](/docs/gemini-api) or deploy [Gemini Enterprise](/docs/enterprise) in the Google Cloud console.

Gemini Admin Console pay-as-you-go isn’t available for **Google Workspace for Education**, and K–12 or under-18 accounts aren’t eligible to use Antigravity.

## What’s next

[Networking and endpoints](/docs/business/networking)Review required domains and endpoint guidance for Antigravity.

[Troubleshoot sign-in and access](/docs/business/troubleshooting)Resolve missing plans, unsupported subscription notices, exhausted prepaid balances, and sign-in messages.

[Compare business and enterprise paths](/docs/business)Compare Workspace pay-as-you-go with Google Cloud projects (ADC, API keys, Python SDK, partner models) and Gemini Enterprise.

[Plans and pricing](/pricing?tab=business)Review business pricing for Google Workspace pay-as-you-go, Gemini Enterprise, and Google Cloud.