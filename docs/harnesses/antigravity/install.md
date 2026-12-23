# Authenticate

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, IDE extensions (VS Code, Visual Studio, Eclipse, JetBrains, Android Studio, Zed, Xcode)

Antigravity uses a unified authentication layer across **Antigravity App**, **Antigravity Mobile**, **Antigravity CLI**, and **Antigravity for IDEs**, so signing in on one local surface shares your credentials across your local environment, and signing in with the same Google Account on mobile links your remote sessions and paired Remote Control hosts. The **Antigravity SDK** authenticates per application using API keys, Google Cloud Application Default Credentials (ADC), or local models.

Need to install Antigravity first?

Follow the [Quickstart](/docs/getting-started) to download and install **Antigravity App**, **Antigravity Mobile**, **Antigravity CLI**, an **IDE Extension**, or the **Antigravity SDK**.

* * *

## Sign in by surface

Select your surface below to authenticate your account, switch credentials, or configure headless and enterprise environments.

### Antigravity App

#### Personal Google Account

1.  Launch **Antigravity App**.
2.  Click **Sign in** to open the browser authentication flow.
3.  Complete the browser-based OAuth flow using your personal Google Account (Free, Pro, or Ultra plan).
4.  Complete the redirect back to Antigravity App. On first launch (`v2.30.0+`), pick your work role (or click **Skip** for **Software Engineering**) and confirm **Terms & Data Use** to set your initial [interface layout](/docs/settings#interface-layout) and starter prompts ([Get started](/docs/getting-started)).

Work accounts and personal API keys

*   **Google Workspace account**: Follow [user onboarding](/docs/workspace#sign-in-with-a-workspace-account) to sign in or request access, or [administrator setup](/docs/workspace#set-up-pay-as-you-go) to enable pay-as-you-go prepaid credits.
*   **Bring your own Gemini API key** (`v2.38.0+`, personal accounts only): Add a personal key in **Settings** > **Models** > **API Keys** to bill local conversations to your Gemini Developer API account ([setup and limitations](/docs/models#bring-your-own-gemini-api-key)).

#### Business, Google Workspace, and Gemini Enterprise account

Google Antigravity uses a single sign-on (SSO) flow for business accounts across Google Workspace pay-as-you-go, Gemini Enterprise, and Google Cloud projects:

1.  Start **Antigravity App** and select your sign-in method:
    *   **Google Workspace, Google Cloud, or Cloud Identity**: Click **Continue with Google**.
    *   **BYOID / Workforce Identity Federation (WIF)**: Skip **Continue with Google** (it can route to the wrong tenant). Click **Use enterprise SSO (Workforce Identity Federation)**, paste your organization’s **Workforce Identity Federation URL**, and click **Sign in with SSO**.
2.  Complete authentication in your browser.
3.  If your account has multiple business plans, choose how your session is billed on **Select plan** and click **Next** (single-plan accounts are selected automatically):
    *   **Your plans**: Select your Google Workspace pay-as-you-go, Gemini Admin Console, or Google Cloud console Gemini Enterprise license.
    *   **Use a Google Cloud project ID**: Select **Gemini Enterprise** (enter a Project ID and `Global`, `United States`, or `Europe` location) or **Gemini platform API** ([Pay As You Go](/docs/gemini-api)).

Switching plans or projects

Open **Settings > Account** and click **Manage** next to **Your plan** (or run `/logout` in the CLI). Direct Google Cloud project connections require the **Gemini Platform API** (`aiplatform.googleapis.com`). See the [Enterprise guide](/docs/business) for admin setup, BYOID/WIF, and VPC Service Controls.

#### Application Default Credentials (ADC)

For automated or headless workflows, authenticate Antigravity App using Google Cloud [Application Default Credentials](/docs/business/authentication#application-default-credentials-adc):

1.  Generate local Application Default Credentials for your project:
    
    ```bash
    gcloud auth application-default login --project {GCP_PROJECT}
    ```
    
2.  Enable ADC using an environment variable or your config file:
    
    macOS / Linux:
    
    ```bash
    export AGY_ADC_AUTH=true
    ```
    
    Windows PowerShell:
    
    ```powershell
    $env:AGY_ADC_AUTH = "true"
    ```
    
    Or set `enableAdc` in `~/.gemini/config/config.json`:
    
    ```json
    {
      "userSettings": {
        "enableAdc": true
      }
    }
    ```

### Antigravity Mobile

#### Google Account sign-in (Android and iOS)

1.  Install **Antigravity Mobile** from Google Play (**Android 14+ / API 34+** phones, foldables, and tablets) or the Apple App Store (**iOS 26+ / iPadOS 26+**). See [Get started with Antigravity Mobile](/docs/mobile/getting-started/).
2.  Tap **Continue with Google** (iOS and iPadOS) or choose your account (Android; for example, **Continue as <name>**) to sign in with your personal Google Account or eligible [Google Workspace](/docs/workspace) account.
3.  Tap **Turn on notifications** during onboarding (or enable notifications later in **Settings**) so **Needs you** and **Finished runs** alerts reach your device right away.

Account, plan, and regional eligibility

Personal Google Accounts and eligible admin-enabled Google Workspace accounts work on Android, iOS, and iPadOS (Gemini Enterprise is not supported on mobile). See [Antigravity Mobile eligibility](/docs/mobile/overview/#eligibility) for full account, plan, and regional availability details.

### Antigravity CLI

Antigravity CLI (`agy`) uses secure credentials and token profiles to communicate with the shared agent harness.

#### Local silent keyring sign-in

When launching `agy` on your local machine, the CLI attempts to access your operating system’s native secure keyring (such as Apple Keychain, Linux Secret Service/dbus, or Windows Credential Manager). If a valid token profile is found, the CLI authenticates your session silently without opening a browser.

If no saved session is found:

1.  Run `agy` (or run `/logout` first if you need to switch accounts).
2.  Choose your sign-in method:
    *   **Personal, Google Workspace, Google Cloud, or Cloud Identity accounts**: Select **Continue with Google** and pick your personal plan, [Google Workspace pay-as-you-go plan](/docs/workspace), [Gemini Enterprise license](/docs/business), or **Other billing options** to connect a Google Cloud project _(on earlier CLI versions, select **Google OAuth** for a personal account or **Use a Google Cloud project** → **Continue with Google Cloud** for business accounts)_.
    *   **BYOID / Workforce Identity Federation (WIF)**: Skip **Continue with Google** (selecting it can route you to the wrong tenant). Select **Use Advanced SSO** (**Use advanced SSO config** on earlier CLI versions), enter your administrator’s provider path or URL at the **SSO Endpoint:** prompt, and press Enter.
3.  Complete authentication in the web browser window that opens automatically.

#### Signing in and checking status from the shell

You can sign in or verify your authentication status directly from your shell without starting the interactive TUI:

```bash
# Open a browser to sign in
agy login

# Print the sign-in URL and paste the authorization code (for headless or SSH environments)
agy login --no-browser

# Check whether you are signed in (exits 0 if signed in, 1 otherwise)
agy login --status
```

`--no-browser` and `--status` cannot be combined.

#### Remote SSH OAuth flow

When running over SSH, the CLI detects the remote connection environment. Because it cannot launch a local web browser, the CLI initiates a manual URL loop:

1.  Launch `agy` in your remote terminal session.
2.  The CLI detects the SSH environment and prints a unique, secure authorization URL.
3.  Copy this URL and paste it into a web browser on your local machine.
4.  Sign in with your approved credentials and complete the authentication.
5.  The browser displays a unique alphanumeric authorization code.
6.  Copy this code, return to your remote SSH terminal, and paste it into the prompt.

#### Using a Gemini API key

Run Antigravity CLI with your own Gemini API key instead of a signed-in Google account. Model requests go directly to the Gemini API, and the CLI never establishes an account session. This suits headless and CI runs, where no browser is available to complete a sign-in. Create a key in [Google AI Studio](https://aistudio.google.com/app/api-keys).

To use a Gemini API key, you have to set a provider and an environment variable with the API key. Only setting a `GEMINI_API_KEY` environment variable on its own has no effect.

##### Enable the Gemini API key

1.  Set `modelProvider` to `gemini` in `~/.gemini/antigravity-cli/settings.json`:
    
    ```json
    {
      "modelProvider": "gemini"
    }
    ```
    
2.  Export your key as `GEMINI_API_KEY` (add the command to `~/.zshrc` or `~/.bashrc` to persist across sessions):
    
    macOS / Linux:
    
    ```bash
    export GEMINI_API_KEY="your-api-key"
    ```
    
    Windows PowerShell (current session):
    
    ```powershell
    $env:GEMINI_API_KEY = "your-api-key"
    ```
    
    Windows PowerShell (persistent):
    
    ```powershell
    setx GEMINI_API_KEY "your-api-key"
    ```
    
3.  Start the CLI:
    
    ```bash
    agy
    ```
    

The CLI skips the sign-in screen and opens the main interface directly. The header shows **Gemini API key** instead of your account email:

![Antigravity CLI authenticated with a Gemini API key, with "Gemini API key" shown in the header in place of an account email](/assets/image/docs/cli/install-gemini-api-key.png)

Note

When authenticating with `GEMINI_API_KEY`, `/logout` has no effect because no account session is stored.

##### Point the CLI to a custom endpoint

To send model requests to a different Gemini-compatible endpoint, set `GOOGLE_GEMINI_BASE_URL`:

macOS / Linux:

```bash
export GOOGLE_GEMINI_BASE_URL="https://your-endpoint.example.com"
```

Windows PowerShell:

```powershell
$env:GOOGLE_GEMINI_BASE_URL = "https://your-endpoint.example.com"
```

##### Revert to default authentication

To switch back to default account-based authentication:

1.  Remove `modelProvider` from `~/.gemini/antigravity-cli/settings.json`.
2.  Restart the CLI to sign in to your account.

Note

The CLI cannot start if `GEMINI_API_KEY` is unset while `modelProvider` is still set to `gemini`.

##### Troubleshooting API key authentication

| Symptom | Cause | Resolution |
| --- | --- | --- |
| The CLI exits at startup reporting that `GEMINI_API_KEY` is not set | `modelProvider` is `gemini` but the key is missing from the environment | Export `GEMINI_API_KEY`, or remove `modelProvider` to use the default authentication |
| The CLI signs in normally and ignores the setting | `modelProvider` holds an unrecognized value | `gemini` is the only accepted value. Check the spelling and restart the CLI |
| A key set through `GOOGLE_API_KEY` or a `.env` file has no effect | The CLI reads the credential only from `GEMINI_API_KEY` in the environment, and does not load `.env` files | Export `GEMINI_API_KEY` in your shell or shell profile |
| Requests fail mid-session with a generic model error | The key is invalid, revoked, or lacks access to the requested model | Verify the key in Google AI Studio. The CLI checks only that the key is non-empty at startup, so an unusable key only surfaces on the first conversation |

#### Application Default Credentials (ADC)

For headless enterprise environments and automated terminal workflows, Antigravity CLI supports Google Cloud [Application Default Credentials](/docs/business/authentication#application-default-credentials-adc) (ADC):

1.  Generate local ADC credentials for your project:
    
    ```bash
    gcloud auth application-default login --project {GCP_PROJECT}
    ```
    
2.  Enable ADC by setting `AGY_ADC_AUTH=true` (and optionally `GOOGLE_CLOUD_QUOTA_PROJECT` and `GOOGLE_CLOUD_LOCATION`):
    
    macOS / Linux:
    
    ```bash
    export AGY_ADC_AUTH=true
    ```
    
    Windows PowerShell:
    
    ```powershell
    $env:AGY_ADC_AUTH = "true"
    ```
    
3.  To sign out of ADC, unset the variable and restart your terminal:
    
    macOS / Linux:
    
    ```bash
    unset AGY_ADC_AUTH
    ```
    
    Windows PowerShell:
    
    ```powershell
    Remove-Item Env:AGY_ADC_AUTH
    ```
    

#### Managing your session (logging out)

Terminating your session clears active credentials and local cache directories. To disconnect your account and purge saved authentication profiles from your operating system’s keyring, run `/logout` in the CLI prompt box or `agy logout` from your shell:

```bash
agy logout
```

#### Installation flags

When executing the CLI installation scripts (see [Quickstart](/docs/getting-started?tab=cli#setup)), you can append the following customization flags:

*   `--skip-aliases`: Bypasses shell profile alias purging (prevents the script from purging or updating legacy `agy` or `antigravity` shell aliases).
*   `--skip-path`: Bypasses shell profile `PATH` appending (prevents the script from modifying your shell profile’s dynamic environment variables).

On Windows, download the script first so that you can pass a flag to it. In PowerShell:

```powershell
irm https://antigravity.google/cli/install.ps1 -OutFile install.ps1; powershell -ExecutionPolicy Bypass -File .\install.ps1 --skip-path; del install.ps1
```

In Command Prompt:

```cmd
curl -fsSL https://antigravity.google/cli/install.cmd -o install.cmd && install.cmd --skip-path && del install.cmd
```

### For IDEs

#### Unified sign-in across IDE extensions

Antigravity uses a unified authentication system across all [IDE extensions](/docs/ide/extensions) ([Visual Studio Code](/docs/ide/extensions/vscode), [IntelliJ-based IDEs](/docs/ide/extensions/jetbrains), [Android Studio](/docs/ide/extensions/android-studio), [Visual Studio](/docs/ide/extensions/visual-studio), [Zed](/docs/ide/extensions/zed), [Xcode](/docs/ide/extensions/xcode), and [Eclipse](/docs/ide/extensions/eclipse)), the Antigravity CLI, and Antigravity App.

*   **Individual developers**: Sign in with your personal Google Account from your editor’s Antigravity panel or AI agent settings to complete authentication in your default web browser.
*   **Business and enterprise teams**: Sign in with **Continue with Google** using your [Google Workspace or Gemini Team plan](/docs/workspace#sign-in-with-a-workspace-account) or **Gemini Enterprise** account (including BYOID / Workforce Identity Federation).

For step-by-step sign-in instructions for your editor, see [Authentication and licensing on IDE extensions](/docs/ide/extensions#authentication-and-licensing) and [Enterprise authentication](/docs/business/authentication).

### Antigravity SDK

#### Programmatic authentication

The **Google Antigravity SDK** (`google-antigravity`) supports four authentication methods for Python 3.10+ applications (see [SDK authentication](/docs/sdk/authentication) and [SDK overview](/docs/sdk/overview) for endpoint precedence, `GeminiAPIEndpoint`, and `VertexEndpoint`):

| Method | Configuration | Guide |
| --- | --- | --- |
| **Gemini Developer API key** | Export `GEMINI_API_KEY` or pass `LocalAgentConfig(api_key="...")` | [SDK authentication](/docs/sdk/authentication) |
| **Gemini Platform API (Express Mode)** | Pass `LocalAgentConfig(vertex=True, api_key="...")` or `VertexEndpoint(api_key="...")` (no GCP project or ADC needed) | [SDK authentication](/docs/sdk/authentication) |
| **Gemini Platform API (Standard Mode with ADC)** | Pass `LocalAgentConfig(vertex=True, project="...", location="us-central1")` or set `GOOGLE_GENAI_USE_VERTEXAI=True` (or `GOOGLE_GENAI_USE_ENTERPRISE=True`), `GOOGLE_CLOUD_PROJECT`, and `GOOGLE_CLOUD_LOCATION` with `gcloud auth application-default login` | [SDK authentication](/docs/sdk/authentication) |
| **Local models (offline, no key)** | Use `LiteRTAgentConfig` (on-device) or `LocalOpenAIAgentConfig` (Ollama, LM Studio, or vLLM) | [Local models](/docs/sdk/local-models) |

Quickest setup using the Gemini Developer API:

macOS / Linux:

```bash
export GEMINI_API_KEY="your_api_key_here"
```

Windows PowerShell:

```powershell
$env:GEMINI_API_KEY = "your_api_key_here"
```

* * *

## Next steps

[

Get started

Quickstart

Install Antigravity and complete your first end-to-end agent workflow.

](/docs/getting-started)[

Models

Choose a model

Configure Gemini Neon, Gemini Carbon, Gemini Helium, Gemini Hydrogen, Claude, and reasoning effort.

](/docs/models)[

Cloud & APIs

Build with Google

Connect Vertex AI, Cloud Run, Firebase, and Google Cloud MCP tools.

](/docs/build-with-google)