# Browser use

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web, IDE extensions, Antigravity IDE

In Google Antigravity, the agent can open web pages, interact with your running application, inspect console errors and failed network requests, take screenshots, and verify visual fixes before finishing a task.

| Surface or mode | Availability |
| --- | --- |
| **Built-in browser agent** _(App `v2.30.0+`)_ | Rolling out on macOS, Windows, and Linux for **personal Google Accounts** (Free, Plus, Google AI Pro, Google AI Ultra) with zero browser setup. Not yet available on business/enterprise accounts or SSH windows. For cloud runs, see [Remote Agents](/docs/remote-agents#browser-use). |
| **Chrome DevTools subagent** ([`/browser`](/docs/commands/browser)) | Available in **Antigravity CLI**, business/enterprise **Antigravity App** (unless disabled by admin), and local workspaces in [Antigravity IDE](/docs/ide/browser) (`v2.6.0+`) and VS Code (`v1.9.0+`). The manual **built-in browser** side panel is available on all desktop App accounts (`v2.26.0+`). |
| **[Antigravity Mobile](/docs/mobile/workflows/)** _(Android, iOS, iPadOS)_ | Tap **Watch live** on running `browser` cards (Cloud and Remote Control); tap **Take control** / **Hand back** (Android) or **Take Control** / **Hand Back** (iOS/iPadOS) on paired [Remote Control](/docs/remote-control/?tab=mobile) hosts to interact or sign in. |

Browser use in the Antigravity App: ask the agent to playtest a local checkout page, watch the browser subagent open localhost:5174/checkout in the built-in browser and reproduce a calculation error, inspect the Review diff after the code fix, and verify the updated total with zero console errors.

* * *

## Start a browser task

### Antigravity App

#### Ask in plain language or run `/browser`

When signed in with a personal Google Account (`v2.30.0+`), you don’t need to set up Chrome or type a slash command first. Describe what you want verified, tested, or researched in the message box, and the main agent starts a `browser` subagent automatically in the built-in browser:

```prompt
Playtest Annual billing with promo code LAUNCH15 on http://localhost:5174/checkout, fix any bug you hit, and verify the updated total in the browser.
```

You can also invoke [`/browser`](/docs/commands/browser) explicitly whenever you want to direct a request straight to the browser subagent:

```prompt
/browser Open http://localhost:3000, switch to a 390px mobile viewport, verify that the navigation drawer opens and closes cleanly, and report any console errors.
```

As the task runs, the built-in browser stays open in the side panel beside your conversation—for example, opening `https://antigravity.google` live to verify the hero layout, primary buttons, and navigation links while reporting console and network checks inline:

![Antigravity App verifying antigravity.google live in the built-in browser side panel alongside the agent conversation and Gemini 4 Neon Medium message box](/assets/image/docs/browser/browser-use-antigravity-site.webp)

For quick questions answered by static documentation text, the agent reads pages directly without opening a browser tab. It delegates to the `browser` subagent when a task needs live rendering, clicks or form input, responsive layout checks, visual screenshots, console or network inspection, or pages where you’re signed in.

Check your active browser backend

Open **Settings** > **Browser** > **Browser Actuation Rules**. Active built-in browser accounts show _“It runs in the built-in browser, so no separate browser install is needed.”_ Business/enterprise accounts, accounts not yet rolled out, or builds before `v2.30.0` show _“Requires Google Chrome”_, and [`/browser`](/docs/commands/browser) connects to local Chrome ([Set up Chrome](/docs/commands/browser#set-up-chrome)).

#### Model usage

Each `browser` subagent runs in its own isolated context window so page snapshots and screenshots don’t crowd your main conversation:

*   **Default model**: Browser subagents run on a Gemini Flash model by default to keep UI interactions fast and conserve higher-tier quota. To run the browser subagent on a specific model from your model picker, ask for it in your prompt.
*   **Quota fallback**: If Gemini Flash quota runs out or isn’t available, the agent stops and asks how you want to proceed instead of switching to another model automatically.

### Antigravity CLI

#### Connect Chrome and run `/browser`

In the Antigravity CLI, the `browser` subagent drives your local Google Chrome (version 144 or later) on the same machine through the Chrome DevTools MCP server (launched with `npx`):

1.  Make sure [Node.js](https://nodejs.org/) (`npx` on your `PATH`) and Google Chrome (`v144+`) are installed on the machine where `agy` is running.
    
2.  Open Google Chrome and go to `chrome://inspect/#remote-debugging`.
    
3.  Turn on **Allow remote debugging for this browser instance**.
    
4.  In your `agy` session, run `/browser` followed by the task and a clear completion check:
    
    ```prompt
    /browser Open http://localhost:3000/dashboard, verify that the analytics charts render, and report any console or failed network requests.
    ```
    
5.  When Chrome prompts you to allow remote debugging, click **Allow** within 60 seconds.
    
6.  Run [`/agents`](/docs/cli/commands/agents) or press Alt + J to monitor the browser subagent or respond to site permission prompts, or press Ctrl + K to approve a pending request from your main conversation.
    

For the full list of DevTools profiling, Lighthouse, and emulation capabilities in Chrome, refer to the [Browser command (`/browser`)](/docs/commands/browser) guide.

* * *

## Watch, browse alongside, and take over

In the Antigravity App, the built-in browser lives in the [side panel](/docs/side-panel) right next to your conversation so you can see every click, scroll, and input as it happens:

*   **Tab and cursor indicators**: While an agent controls a tab, the tab’s icon changes to an agent cursor arrow (with a spinning ring while a page loads). On the page, an animated cursor moves between targets, adapts for scrolling and typing, and displays a status pill describing the current step (or **Thinking…** while the subagent plans its next move).
*   **No focus theft**: Browser subagents run without taking keyboard focus away from your conversation box or other tabs. Scrolling or clicking inside an agent-controlled tab doesn’t abort the run, and opening a manual tab of your own keeps working normally.
*   **Foreground tab protection**: If you’re actively reading a tab in the side panel when the agent starts browsing, new browser subagents open their own tabs in the background instead of navigating away from the page you’re viewing.

### Run parallel browser tabs

For multi-page audits, environment comparisons, or broad documentation sweeps, the agent can launch multiple `browser` subagents concurrently. Each subagent owns its own dedicated tab in the side panel and cannot navigate, inspect, or close another subagent’s tab or tabs that you opened yourself.

Parallel browser subagents in the Antigravity App: three browser subagents open Pricing, Docs, and Changelog tabs simultaneously to spot a quota mismatch while you type a follow-up prompt in the conversation without losing focus.

### Pause, take over, and sign in

**Stop and take over:** Click the red **Stop** button at the bottom of any agent-controlled tab to halt that browser subagent and take manual control (**Browser: you took over**). Stopping the main conversation also stops its active browser subagents.

**Sign in and resume:** The built-in browser keeps an isolated, persistent cookie profile per Antigravity account (separate from Chrome) so site sessions stay signed in across restarts. When a task hits Google Sign-In, third-party OAuth/SSO (Microsoft, Apple, Okta, Auth0), MFA, passkeys, or a CAPTCHA:

1.  Let the agent pause with the login page open in the built-in browser tab.
2.  Sign in directly in that tab (or sign in ahead of time in any built-in browser tab).
3.  Reply in chat (for example, `Signed in, continue`) so the browser subagent resumes from the authenticated tab.

* * *

## Use the built-in browser manually

You can use the Antigravity App’s built-in browser on any desktop account to preview local servers, read docs next to your code, and send page context back to the agent:

*   **Open a page or tab**:
    *   Click a link in an agent response or artifact to open it in the built-in browser.
    *   Hold Cmd (macOS) or Ctrl (Windows and Linux) while clicking a link—or middle-click it—to open it in a **background** built-in browser tab (`v2.30.0+`). Hold Cmd + Shift (macOS) or Ctrl + Shift (Windows and Linux) to open it in a new **foreground** tab.
    *   Hold Shift (or Option on macOS / Alt on Windows and Linux) while clicking a link to open it in your system’s **default external browser** (`v2.30.0+`).
    *   Press Cmd + T (macOS) or Ctrl + T (Windows and Linux), or click **New Tab** (**+**) in the side panel, and choose **Browser** (or type a URL or search query directly into **Search or enter a URL**). For local HTTP servers, include `http://`, such as `http://localhost:3000`.
*   **Toolbar controls**: Use **Back**, **Forward**, and **Reload** to navigate; click the connection security icon in the address bar to check TLS certificate details or choose **Cookies and site data** > **Clear cookies and site data** for that site (`v2.30.0+`); open **Downloads** to view downloaded files; click **Add screenshot to conversation** (the camera icon) to attach a snapshot of the visible viewport to your prompt; or click **Open in external browser**.
*   **Comment or quote selected text**: Select text on a page and right-click to choose **Comment** or **Quote** (`v2.30.0+`):
    *   **Comment** (or press C): Attaches feedback anchored to the passage and sends it with your next message.
    *   **Quote** (or press Cmd + L on macOS / Ctrl + L on Windows and Linux): Inserts the selected passage and page URL into your message box.
*   **Connect hardware devices** (`v2.30.0+`): During manual browsing, sites that use WebUSB, WebHID, or Web Serial display a device picker below the address bar so you can choose a device and click **Connect**.

* * *

## Permissions and safety guardrails

Browser subagents combine your [permission preset](/docs/permissions) with dedicated site, upload, download, and page-isolation protections:

| Guardrail | Behavior and rules |
| --- | --- |
| **Site navigation (`execute_url`)** | Under **Request Review** and **Auto**, unapproved sites pause on **Allow executing actions on this URL?** (**Yes, allow this time**, **Yes, allow** _domain_ **in this conversation**, or **Yes, always allow** _domain_, with editable targets). Every cross-origin redirect hop is checked. Loopback (`localhost`, `127.0.0.1`, `[::1]`) is isolated per port (enter bare `localhost` in **Browser Actuation Rules** for all ports), and sensitive Google subdomains (`mail.google.com`, `docs.google.com`, `drive.google.com`, `calendar.google.com`, `chat.google.com`, `console.cloud.google.com`) always require explicit rules. |
| **File uploads** | Agents can select only task-staged files (up to 20 files, 50 MiB each, 100 MiB total), never arbitrary disk files. Every upload pauses on **Allow uploading** _files_ **to** _origin_**?** (**Yes, allow this time**)—even in **Turbo**. |
| **File downloads (`download_url`)** | Pre-configure **Download files** in **Browser Actuation Rules** (`v2.30.0+`). Built-in agent downloads (`v2.31.0+`) pause on **Allow the browser agent to download a file?** (showing filename, origin, redirect source, MIME type, and folder; `data:` and `blob:` always ask once, even in **Turbo**). Approved files save to **Download Location** with an **Agent** badge (**Show in folder** only). Executables, scripts, and active markup (`.exe`, `.dmg`, `.pkg`, `.msi`, `.bat`, `.cmd`, `.ps1`, `.sh`, `.dll`, `.so`, `.dylib`, `.html`, `.svg`, `.xml`, `.wasm`) are blocked. |
| **Turbo preset** | Auto-approves general `execute_url` navigation and standard HTTP(S) `download_url` downloads outside your Deny list or admin domain restrictions. Uploads, `data:`/`blob:` downloads, sign-in pages, payment surfaces, and blocked file types stay gated or blocked. |
| **Always-on protections** | **Blocked & masked surfaces**: Identity providers (`accounts.google.com`, `myaccount.google.com`, Microsoft, Apple, Okta, Auth0) and payment processors (Stripe, PayPal, Adyen, Braintree, Google Pay) are blocked from actuation; sign-in, payment, and unapproved cross-origin iframes are masked in screenshots/snapshots. **Isolated worker**: Uses structured actions with no workspace/shell tools or arbitrary in-page JS, and scrubs cookies, `Authorization` headers, and OAuth/JWT tokens from logs. **Hijack blocks**: No fullscreen, pointer/keyboard lock (`v2.31.0+`), external-to-`localhost`/LAN redirects, or cloud metadata/link-local access. |

* * *

## Configure browser settings

In the Antigravity App (`v2.30.0+`), open **Settings** > **Browser** to manage both the built-in browser and the browser subagent:

![The Browser page in Antigravity App Settings showing Built-in Browser preferences for Open Links In, Download Location, and Browsing History above Browser Subagent with Browser Actuation Rules](/assets/image/docs/browser/browser-settings.png)

### Built-in browser

*   **Open Links In**: Choose whether clicking web links in chat opens them in the **Built-in Browser** (default) or your **External Browser**.
*   **Download Location**: View, **Change…**, or **Reset** the folder where built-in browser downloads are saved (`~/Downloads` by default).
*   **Browsing data**: Manage cookies and clear built-in browser data for your signed-in account:
    *   Click **Manage** to open **Cookies by Site**, search by domain, and delete cookies for individual sites. Deleting a site’s cookies usually signs you out of that site. (Other site data such as local storage, IndexedDB, and cache is cleared through **Clear**.)
    *   Click **Clear** to open the **Clear Browsing Data?** dialog, select **Browsing history** (visited URLs and address-bar autocomplete suggestions), **Cookies and other site data** (cookies, site storage, and cache—this signs you out of all sites in the built-in browser and reloads open tabs), or both, and click **Clear**.
    *   To clear cookies and storage for a single open page directly, click the security icon in that site’s address bar and select **Cookies and site data** > **Clear cookies and site data**.

### Browser subagent

*   **Browser Actuation Rules**: Click **Edit** to open **Browser Actuation Permissions**, where you can add **Allow**, **Ask**, or **Deny** rules under **Execute URLs** (sites the subagent may open) and **Download files** (sites the subagent may download from). For matching rules and enterprise domain restrictions, refer to [Allowlist and denylist](/docs/ide/allowlist-denylist).
*   **Browser Javascript Execution Policy** _(shown when using Chrome DevTools MCP)_: Controls whether the Chrome-based `/browser` subagent asks before running `evaluate_script` (**Request Review**, default), runs without asking (**Always Proceed**), or blocks custom in-page scripts (**Disabled**). When the built-in browser agent is active, arbitrary in-page JavaScript execution isn’t used, so this setting is hidden.
*   **Organization controls**: If your organization’s administrator disables the browser subagent, the **Browser Subagent** section shows a notice instead of these controls. For IDE browser settings (**Antigravity** > **Open Settings** > **Browser**), refer to the [IDE browser overview](/docs/ide/browser).

* * *

## Compare browser modes across surfaces

| Capability | Antigravity App (built-in browser, personal accounts `v2.30.0+`) | Antigravity CLI & App business/enterprise ([`/browser`](/docs/commands/browser)) | Antigravity IDE `v2.6.0+` & VS Code `v1.9.0+` ([IDE browser](/docs/ide/browser)) |
| --- | --- | --- | --- |
| **Browser engine & setup** | Built-in side-panel browser (zero external browser or Node.js setup) | Local Google Chrome (`v144+`) via Chrome DevTools MCP (`npx` / Node.js in CLI; bundled runtime in App) | Local Google Chrome (`v144+`) via Chrome DevTools MCP (`npx` / Node.js; local workspaces) |
| **How to start** | Plain-language prompts (auto-invoked) or `/browser <task>` | `/browser <task>` | `/browser <task>` |
| **Parallel browser subagents** | Yes, each in its own isolated built-in browser tab | Single active Chrome debugging connection per instance | Single active Chrome debugging connection per instance |
| **Cookie and sign-in profile** | Isolated persistent profile per Antigravity account, with pause-and-resume login handoff | Your running Google Chrome profile | Your running Google Chrome profile |
| **Visual playback and artifacts** | Watch live in the side panel with animated cursor and **Stop** button; ask the agent to save screenshots as artifacts | Screenshots in subagent steps and optional session recordings (MP4 in Antigravity CLI `v1.5.9+`) | Screenshots and optional [WebM browser recordings](/docs/ide/browser-recordings) |
| **DevTools profiling & Lighthouse** | Console errors and sanitized failed/recent network requests | Full DevTools performance traces, Lighthouse audits, heap snapshots, network/CPU throttling, and `evaluate_script` | Full DevTools performance traces, Lighthouse audits, console/network logs, throttling, and `evaluate_script` (per JS policy) |

## Next steps

*   [Verification and guardrails](/docs/learn/verification-and-guardrails): Learn how live browser checks fit into a layered agent verification loop.
*   [Build a playable 3D browser world](/docs/learn/build-3d-browser-world): See `/browser` inspect lighting presets, console logs, and camera framing on a live Three.js app.
*   [Browser command (`/browser`)](/docs/commands/browser): Set up Chrome remote debugging and explore Chrome DevTools MCP capabilities and example prompts.
*   [Allowlist and denylist](/docs/ide/allowlist-denylist): Pre-configure site and file-download rules in **Browser Actuation Rules**.
*   [Agent permissions](/docs/permissions): Learn how permission presets, `read_url`, `execute_url`, and `download_url` work together.
*   [Side panel and Overview panel](/docs/side-panel): Manage browser, file, artifact, and review tabs side by side with your conversation.
*   [Screenshots](/docs/screenshots): Save browser screenshots as artifacts and leave region comments for the agent.