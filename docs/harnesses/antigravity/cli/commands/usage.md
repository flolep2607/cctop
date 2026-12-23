# Model quotas (/usage)

Available on: Antigravity CLI

View your active model quota usage and refresh your configuration.

## Overview

Antigravity CLI provides the `/usage` command (alias `/quota`) to help you monitor your resource consumption. When run, the command refreshes your model configuration and quota status from the backend and opens an interactive TUI panel.

## Viewing your usage

To open the **Models & Quota** panel, follow these steps:

1.  Type `/usage` (or `/quota`) in the prompt box.
2.  Press Enter.

```text
/usage
```

![Models & Quota panel](/assets/image/docs/cli/usage-tui.png)

### Interactive panel features

The panel displays the following details:

*   **Model quotas**: Your remaining quota for each model group, such as Gemini models (Gemini Flash and Gemini Pro) and Claude and GPT models. The models in a group share a weekly limit and a five-hour limit. On **Gemini Team** plans, the panel displays your per-user 5-hour and weekly Gemini quota alongside a pay-as-you-go card for third-party models. For Google Cloud and Gemini Enterprise accounts without per-model quota bars, the panel links to enterprise documentation instead.
*   **Plan and AI credits**: For eligible personal Google Accounts, the panel also summarizes your active plan and (when you have available credits) your **Model Credits** balance and overage status (use [`/credits`](/docs/cli/commands/credits) to check zero balances or purchase credits).
*   **Active refresh**: The CLI automatically triggers a fresh check of your quotas on disk and from the backend service when you open this panel.

### Navigation controls

Use the following keyboard shortcuts to navigate the panel:

| Key | Action |
| --- | --- |
| ↑ / ↓ (or J / K) | Scroll up or down by one line. |
| PgUp / PgDn | Scroll up or down by one page. |
| G / Shift + G | Jump to the top or bottom of the list. |
| Esc (or Q) | Close the panel and return to the prompt. |

## Checking usage from your shell

In Antigravity CLI `v1.5.22` and later, run `agy usage` to check your quota without starting an interactive session. It prints one row per quota limit, showing the model group, the limit, how much is left (a percentage or a count), and when it resets:

```bash
agy usage
```

For scripts, add `--json` or `--output-format` (`text`, `json`, or `stream-json`):

```bash
agy usage --json
```

This produces the same output as `agy -p "/usage"`. The `agy usage` command isn’t available when you sign in with a Gemini API key. Check your key’s usage in [Google AI Studio](https://aistudio.google.com/usage) instead.

Tip

To keep your active model’s remaining quota and reset countdown visible in the built-in status line while you work, turn on **Model quota** and **Quota reset time** under **Usage Indicators** in `/config`. Refer to [Built-in usage indicators](/docs/cli/statusline#built-in-usage-indicators).

## Using `/usage` in ACP editors

In editors connected via the [Agent Client Protocol (ACP)](/docs/ide/extensions/acp) (**JetBrains IDEs**, **Android Studio**, **Zed**, and **Xcode**), type bare `/usage` in the chat panel to inspect session token usage and remaining account quota without running a model turn. Note that `/quota` and `/credits` aren’t supported in ACP editors.

For Google Cloud and Gemini Enterprise accounts without per-model quota visibility, ACP `/usage` still reports session context and token usage and notes that no account quota summary is available. Account quota isn’t available when signing in with a Gemini API key (check [Google AI Studio](https://aistudio.google.com/usage)) or Agent Platform authentication.

Looking for how to check quota in the **Antigravity App**, **VS Code**, **Visual Studio**, **Eclipse**, or **Antigravity Mobile**? Refer to [Check your usage and quota](/docs/plans#check-your-usage-and-quota).

## Next steps

Explore the following guides to learn more about quota, commands, and settings:

*   **[Plans and quota usage across surfaces](/docs/plans#check-your-usage-and-quota)**: Check remaining quota in Antigravity App, IDE extensions, Mobile, and CLI.
*   **[AI credits command (`/credits`)](/docs/cli/commands/credits)**: View and manage purchased AI credits in the CLI.
*   **[CLI reference](/docs/cli/reference)**: View all available slash commands and keybindings.
*   **[Settings, rendering, and keybindings](/docs/settings?tab=cli)**: Configure your default models and credit usage preferences.