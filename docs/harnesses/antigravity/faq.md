# FAQ

## Why can’t I sign in with my personal Google Account?

Personal Google Accounts (such as `@gmail.com` addresses) can use Google Antigravity on any individual plan, including the free tier _(business plans such as Gemini Team plans and Google Workspace pay-as-you-go require a work account)_. If sign-in fails, check the following:

*   **Location**: Your account must be associated with a country or territory where Antigravity is available. Refer to [What is Google Antigravity’s geographical availability?](#what-is-google-antigravitys-geographical-availability) to check your country.
*   **Age**: Antigravity is unavailable to users under 18. Refer to [Why is my age unverified?](#why-is-my-age-unverified) if you believe this to be in error.
*   **Account type**: Work or school accounts managed by an organization, such as Google Workspace accounts, aren’t personal Google Accounts. Refer to [Can I use Antigravity with my Google Workspace account?](#can-i-use-antigravity-with-my-google-workspace-account)

## Can I use Antigravity with my Google Workspace account?

Yes. Google Workspace subscriptions don’t include Antigravity usage, higher rate limits, or AI credits—even if your organization subscribes to a Workspace plan with Gemini features. Instead, Workspace organizations can get Antigravity in two ways without needing a Google Cloud project:

*   **[Gemini Team plans](/docs/teams)** _(up to 200 seats, available to any team or business with or without Google Workspace)_: **Team Standard** or **Team Premium** (5x more usage) with per-user usage shared with Gemini agent (see [Plans and pricing](/pricing?tab=business)). The [Antigravity Terms of Service](/terms) govern usage, and by default, your company data is not used to train AI models.
*   **[Pay-as-you-go](/docs/workspace#set-up-pay-as-you-go)** _(no seat license required, no seat caps; requires a Google Workspace account)_: A Workspace super administrator turns on **pay-as-you-go** and purchases shared **prepaid credits** in the [Gemini Admin Console](https://gemini.admin.google.com) so developers can sign in with their `@yourcompany.com` accounts under the [Antigravity Terms of Service](/terms).

Organizations that need more than 200 seats, regional data residency (`us` or `eu`), API keys, or pooled per-seat quotas can also connect a [Google Cloud project](/docs/gemini-api) or deploy [Gemini Enterprise](/docs/enterprise). For setup and sign-in steps, refer to [Google Workspace accounts](/docs/workspace).

## Where can I find additional information for Google Workspace users?

For Workspace-specific FAQs, including eligibility, administrator setup, and plan management, visit the [Google Workspace Help Center](https://knowledge.workspace.google.com/admin/generative-ai/gemini-for-business/set-up-antigravity).

## Why can’t I sign in with my enterprise account?

If you use Antigravity through a Gemini Enterprise subscription, your organization’s administrator must give your account access before you can sign in. If sign-in fails, check the following:

*   **Business or enterprise plan**: Sign in with **Continue with Google** using your work account (or **Use enterprise SSO (Workforce Identity Federation)**). Your administrator must assign you a **Gemini Enterprise** or **[Gemini Team plan](/docs/teams)** license (or enable [Google Workspace pay-as-you-go](/docs/workspace#set-up-pay-as-you-go) with prepaid credits). If **No plan found** appears on **Select plan**, select **Get access through my organization** or contact your administrator.
*   **AI developer tools**: AI developer tools may be turned off by default in Gemini Enterprise. Your administrator must turn them on for the region where your subscription is provisioned.
*   **Identity**: If your email address exists with more than one identity provider, sign in with the identity that matches your Gemini Enterprise license.
*   **Product**: Business and enterprise sign-in works in the Antigravity App, Antigravity CLI, and Antigravity IDE extensions. Eligible **[Gemini Team plans](/docs/teams)** and **[Google Workspace pay-as-you-go](/docs/workspace#pay-as-you-go-eligibility)** accounts also support **[Remote Control](/docs/remote-control)** and **[Remote Agents](/docs/remote-agents#availability)** (including on [Antigravity Mobile](/docs/mobile/overview) for Android, iOS, and iPadOS) when enabled by your administrator (off by default; see [remote feature requirements](/docs/business/gemini-admin-console#remote-features)). Antigravity Web and Antigravity Mobile aren’t supported for **Gemini Enterprise** accounts, and the standalone consumer Antigravity IDE is for personal Google Accounts only.

If your organization uses Google Workspace without Gemini Enterprise, refer to [Google Workspace accounts](/docs/workspace) instead. For Gemini Enterprise setup steps and more troubleshooting, refer to [Enterprise troubleshooting](/docs/business/troubleshooting#common-sign-in-and-license-issues).

## How do I access third-party models with a work account?

For **work and business accounts** (Google Workspace, Gemini Team plans, Gemini Enterprise, and Google Cloud), third-party partner models such as Claude aren’t included in the free tier or in **Gemini Team plan** base quotas. Your organization must be on a **plan with pay-as-you-go enabled**:

*   **Google Workspace (with or without a Gemini Team plan)**: Your administrator turns on **Pay-as-you-go** and adds prepaid credits in the [Gemini Admin Console](https://gemini.admin.google.com) (**Usage & spend**), then enables third-party models under **Developer tools > Antigravity** (see [Google Workspace accounts](/docs/workspace#set-up-pay-as-you-go)). Usage bills directly from your organization’s prepaid credit balance.
*   **Standalone Gemini Team plans (Team Standard or Team Premium)**: Base plan quota covers Google Gemini models only. To unlock third-party models, your administrator enables **Pay-as-you-go** with prepaid credits in the [Gemini Admin Console](https://gemini.admin.google.com) (see [Gemini Team plans](/docs/teams)). Pay-as-you-go and third-party models aren’t available during free trial periods.
*   **Google Cloud and Gemini Enterprise**: Connect Antigravity to an eligible Google Cloud billing project with pay-as-you-go enabled (see [Gemini Enterprise plans](/docs/enterprise) or [Gemini API](/docs/gemini-api)). For Gemini Enterprise managed in the Gemini Admin Console, administrators can enable third-party models and accept the Google Cloud third-party model terms once available.

Personal Google Accounts & eligibility

*   **Personal Google Accounts (Google One)**: **Google AI Pro** and **Google AI Ultra** subscriptions follow separate consumer model availability—see [Plans](/docs/plans) and [Models](/docs/models).
*   **Workspace eligibility**: Direct-online Google Workspace customers can enable pay-as-you-go self-serve. Invoiced, resold, Education, and Nonprofit organizations should contact their Google sales representative or reseller.

## Why is my age unverified?

Currently, Antigravity is unavailable to users under 18. If you meet the minimum age requirement, you can [verify your age](https://myaccount.google.com/age-verification) to continue using Antigravity.

## What is Google Antigravity’s geographical availability?

Google Antigravity is available in the following countries and territories. If you’re not in one of these countries or territories, you can’t use Google Antigravity at this time:

Note

**Important**: Check the country listed on the [Google Terms of Service](https://policies.google.com/terms) page. If this is the wrong country, you can [submit a request](https://policies.google.com/country-association-form) to change your associated region.

Gemini Team plans and Google Workspace pay-as-you-go availability

To maintain platform reliability, capacity, and security, **Gemini Team plans** (**Team Standard** and **Team Premium**) and **Pay-as-you-go** in the Gemini Admin Console are available to eligible organizations in select regions. Organizations in unsupported regions can deploy [Gemini Enterprise plans](/docs/enterprise) via the Google Cloud console or connect a [Google Cloud project via the Gemini API](/docs/gemini-api) instead.

Antigravity Mobile availability

**Antigravity Mobile** (Android, iOS, and iPadOS) is available in all supported countries and territories listed below, **except** the **European Economic Area (EEA)**—including all European Union (EU) member states, Iceland, Liechtenstein, and Norway—the **United Kingdom (UK)**, and **Switzerland** (including associated territories). In those regions, Google Antigravity remains supported on desktop (macOS, Windows, Linux, and Googlebook), the web, the IDE, and the CLI. See [Antigravity Mobile eligibility](/docs/mobile/overview/#eligibility) for full device and account details.

**Americas (51 countries and territories):**

*   American Samoa
*   Anguilla
*   Antigua and Barbuda
*   Argentina
*   Aruba
*   The Bahamas
*   Barbados
*   Belize
*   Bermuda
*   Bolivia
*   Brazil
*   British Virgin Islands
*   Canada
*   Caribbean Netherlands
*   Cayman Islands
*   Chile
*   Colombia
*   Costa Rica
*   Curaçao
*   Dominica
*   Dominican Republic
*   Ecuador
*   El Salvador
*   Falkland Islands
*   Greenland
*   Grenada
*   Guatemala
*   Guyana
*   Haiti
*   Honduras
*   Jamaica
*   Mexico
*   Montserrat
*   Nicaragua
*   Panama
*   Paraguay
*   Peru
*   Puerto Rico
*   Saint Barthélemy
*   Saint Kitts and Nevis
*   Saint Lucia
*   Saint Pierre and Miquelon
*   Saint Vincent and the Grenadines
*   South Georgia
*   Suriname
*   Trinidad and Tobago
*   Turks and Caicos Islands
*   United States
*   Uruguay
*   U.S. Virgin Islands
*   Venezuela

**Europe (47 countries and territories):**

Google Antigravity on desktop (macOS, Windows, Linux, and Googlebook), the web, the IDE, and the CLI is supported across all European countries and territories listed below. **[Antigravity Mobile](#mobile-regional-availability)** (Android, iOS, and iPadOS) is **not** available in the EEA (EU member states, Iceland, Liechtenstein, and Norway), the UK, Switzerland, or their associated territories.

*   Albania
*   Armenia
*   Austria
*   Azerbaijan
*   Belgium
*   Bosnia and Herzegovina
*   Bulgaria
*   Croatia
*   Cyprus
*   Czech Republic
*   Denmark
*   Estonia
*   Faroe Islands
*   Finland
*   France
*   Georgia
*   Germany
*   Gibraltar
*   Greece
*   Guernsey
*   Hungary
*   Iceland
*   Ireland
*   Isle of Man
*   Italy
*   Jersey
*   Kosovo
*   Latvia
*   Liechtenstein
*   Lithuania
*   Luxembourg
*   Malta
*   Montenegro
*   Netherlands
*   North Macedonia
*   Norway
*   Poland
*   Portugal
*   Romania
*   Serbia
*   Slovakia
*   Slovenia
*   Spain
*   Sweden
*   Switzerland
*   Ukraine (supported territories)
*   United Kingdom

**Africa (56 countries and territories):**

*   Algeria
*   Angola
*   Benin
*   Botswana
*   Burkina Faso
*   Burundi
*   Cabo Verde
*   Cameroon
*   Central African Republic
*   Chad
*   Comoros
*   Côte d’Ivoire
*   Democratic Republic of the Congo
*   Djibouti
*   Egypt
*   Equatorial Guinea
*   Eritrea
*   Eswatini
*   Ethiopia
*   Gabon
*   The Gambia
*   Ghana
*   Guinea
*   Guinea-Bissau
*   Kenya
*   Lesotho
*   Liberia
*   Libya
*   Madagascar
*   Malawi
*   Mali
*   Mauritania
*   Mauritius
*   Morocco
*   Mozambique
*   Namibia
*   Niger
*   Nigeria
*   Republic of the Congo
*   Rwanda
*   Saint Helena
*   São Tomé and Príncipe
*   Senegal
*   Seychelles
*   Sierra Leone
*   Somalia
*   South Africa
*   South Sudan
*   Sudan
*   Tanzania
*   Togo
*   Tunisia
*   Uganda
*   Western Sahara
*   Zambia
*   Zimbabwe

**Asia (44 countries and territories):**

*   Bahrain
*   Bangladesh
*   Bhutan
*   British Indian Ocean Territory
*   Brunei
*   Cambodia
*   Christmas Island
*   Cocos (Keeling) Islands
*   Hong Kong
*   India
*   Indonesia
*   Iraq
*   Israel
*   Japan
*   Jordan
*   Kazakhstan
*   Kuwait
*   Kyrgyzstan
*   Laos
*   Lebanon
*   Macau
*   Malaysia
*   Maldives
*   Mongolia
*   Nepal
*   Oman
*   Pakistan
*   Palestine
*   Philippines
*   Qatar
*   Saudi Arabia
*   Singapore
*   South Korea
*   Sri Lanka
*   Taiwan
*   Tajikistan
*   Thailand
*   Timor-Leste
*   Türkiye
*   Turkmenistan
*   United Arab Emirates
*   Uzbekistan
*   Vietnam
*   Yemen

**Oceania and Antarctica (27 countries and territories):**

*   Antarctica
*   Australia
*   Cook Islands
*   Fiji
*   Guam
*   Heard Island
*   Kiribati
*   Marshall Islands
*   Micronesia
*   Nauru
*   New Caledonia
*   New Zealand
*   Niue
*   Norfolk Island
*   Northern Mariana Islands
*   Palau
*   Papua New Guinea
*   Pitcairn Islands
*   Samoa
*   Solomon Islands
*   Tokelau
*   Tonga
*   Tuvalu
*   U.S. Outlying Islands
*   Vanuatu
*   Wallis and Futuna

## Why am I ineligible for a Google One AI plan?

The following regions do not currently have access to Google One AI plans:

*   Antarctica
*   Brunei
*   Caribbean Netherlands
*   Curaçao
*   Democratic Republic of the Congo
*   Eswatini
*   Falkland Islands (Islas Malvinas)
*   Faroe Islands
*   Greenland
*   Guernsey
*   Heard Island and McDonald Islands
*   Isle of Man
*   Jersey
*   Kosovo
*   Montenegro
*   New Caledonia
*   Pitcairn Islands
*   Republic of the Congo
*   Saint Barthélemy
*   Saint Helena, Ascension and Tristan da Cunha
*   Saint Kitts and Nevis
*   Saint Vincent and the Grenadines
*   São Tomé and Príncipe
*   South Georgia and the South Sandwich Islands
*   South Sudan
*   Sudan
*   The Gambia
*   Türkiye
*   United States Minor Outlying Islands
*   U.S. Virgin Islands
*   Wallis and Futuna

## What is Google Antigravity’s stance on data collection?

Refer to the [Terms of Service](/terms). You can opt out of data collection at any point from the **Settings** panel.

## How do I sign in with a Google Cloud project?

To pay per token with your own Google Cloud project, follow [Pay As You Go](/docs/gemini-api). To sign in with a Gemini Enterprise license, follow [Gemini Enterprise plans](/docs/enterprise).

## How do I get support?

Check out the communities on our [Support page](/support).

## How do I submit a legal notice or regulatory inquiry?

To submit a legal notice, regulatory inquiry, or report content under applicable local laws, use Google’s [Legal Troubleshooter](https://support.google.com/legal/troubleshooter/1114905?hl=en#ts=1115658).

## What are the model rate limits?

Refer to the [Plans](/docs/plans) documentation for more details.

## How do I upgrade to a paid Google AI plan?

Paid **Google AI Pro** and **Google AI Ultra** subscriptions are for personal `@gmail.com` consumer accounts only (not Google Workspace or enterprise accounts—for work accounts, see [Business plans and pricing](/pricing?tab=business)). They include higher quota entitlements and additional frontier models that may not be included in free trials (refer to [Plans](/docs/plans) for details). To upgrade:

*   **Free or Google AI Plus users**: Subscribe to a paid **Google AI Pro** or **Google AI Ultra** plan on [Google One](https://one.google.com/ai).
*   **Google AI Pro trial users**: [Submit a request to cancel your trial](https://one.google.com/support) and switch to a paid **Google AI Pro** plan, or upgrade directly to a paid **Google AI Ultra** plan on [Google One](https://one.google.com/ai). For memberships through third-party partners, Pixel Pass, or Google Fi, [learn how to manage third-party subscriptions](https://support.google.com/googleone/answer/15801606).

## Can I use third-party software (such as Hermes, OpenClaw, OpenCode, or Claude Code) with my Antigravity account?

A **Google AI Ultra** plan can be used independently of your Antigravity login for Gemini inference in participating third-party apps (such as Hermes, OpenClaw, OpenCode, and others) when signing in with Google. To learn how, refer to [using Google AI Ultra plans in participating apps](https://aistudio.google.com/docs/google-ai-plan-in-other-apps). If you don’t have a Google AI Ultra plan, you can subscribe on [Google One](https://one.google.com/ai), or connect directly to Gemini models using a [Gemini API key](https://aistudio.google.com/apikey) from Google AI Studio or the Gemini Platform API.

Under our [Terms of Service](/terms), you may not use Antigravity entitlements or credentials (such as OAuth tokens) directly inside third-party software, tools, or services outside the official Antigravity runtime. You also may not modify or bypass the Antigravity runtime, repurpose the Antigravity harness as a raw model proxy for an external agent loop or inference backend, or share, pool, or resell individual entitlements across multiple users.

Running the unmodified Antigravity harness through its supported interfaces is permitted—including wrapping it with a third-party UI (for example, via [Agent Client Protocol](/docs/cli/acp)), calling it as a tool or subagent from another harness, using the Antigravity CLI in [headless mode](/docs/cli/headless), or configuring it through supported customization and extension mechanisms (such as custom agents, [MCP servers](/docs/mcp), [skills](/docs/skills), [rules](/docs/rules), [hooks](/docs/hooks), [plugins](/docs/plugins), or supported prompt extensions).

Violations may result in suspension of your Antigravity access with an appeal path for re-enablement, and have no impact on your broader Google account.

## Can I use Antigravity CLI headless mode from another harness or share accounts?

Yes, running the unmodified Antigravity CLI in [headless mode](/docs/cli/headless) (`agy -p`)—including calling it as a tool or subagent from another harness—is permitted under our [Terms of Service](/terms). However, repurposing the Antigravity harness as a raw model proxy for an external agent loop or sharing, pooling, or reselling individual entitlements across multiple users is not permitted.

## What programming languages and frameworks does Google Antigravity support?

Google Antigravity supports any public text-based programming language or framework across the Antigravity App, Antigravity CLI, Antigravity IDE, and [Antigravity IDE extensions](/docs/ide/extensions). Supported languages and frameworks include:

*   Angular
*   C
*   C++
*   C#
*   COBOL
*   Dart
*   FORTRAN
*   Go
*   Java
*   JavaScript
*   Kotlin
*   Node
*   PHP
*   PL/I
*   Python
*   React
*   Ruby
*   Rust
*   Spring
*   SQL and database procedural languages, such as PL/SQL and T-SQL
*   Swift / Objective-C
*   TypeScript
*   Visual Basic / VB.NET

## Which devices and accounts work with Antigravity Mobile?

[Antigravity Mobile](/docs/mobile/overview/) runs on **Android 14+** (phones, foldables, and tablets via Google Play) and **iOS 26 / iPadOS 26+** (iPhone, iPhone Duo, and iPad via the Apple App Store), and supports **personal Google Accounts** on all plans as well as eligible admin-enabled **[Google Workspace](/docs/workspace)** accounts on Android, iOS, and iPadOS (**Gemini Enterprise** is not supported). It is available across [supported Antigravity countries and territories](#mobile-regional-availability) outside the EEA (including the EU), the UK, and Switzerland; in those regions, Google Antigravity remains supported on desktop (macOS, Windows, Linux, and Googlebook), the web, the IDE, and the CLI. For full device, plan, and host version details, see [Supported devices, OS versions, and plans](/docs/mobile/overview/#eligibility).

## Does Google Antigravity currently support worktrees?

Yes, you can use Git worktrees in the Antigravity App and create or pick worktrees on paired Remote Control hosts from Antigravity Mobile.

## What happens when my computer goes to sleep?

If an agent is running, Antigravity prevents your computer from sleeping.