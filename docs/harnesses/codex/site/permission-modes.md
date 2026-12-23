# Permissions

> For the complete documentation index, see [llms.txt](https://learn.chatgpt.com/llms.txt). Markdown versions of documentation pages are available by appending `.md` to the page URL.

## Permission modes

Permissions control how ChatGPT (in the desktop app) and Codex (in the CLI or IDE) handle local actions, such as editing files, running commands, and using the internet. The mode you choose sets the boundary
for what ChatGPT can do on its own and what needs review.

In the ChatGPT desktop app, Codex defaults to **Approve for me** if you haven't
chosen an approval setting and no workspace approval policy applies to you.

## Choose a mode

Open the permissions control below the composer to check or change the mode
for the current chat.

- Choose **Approve for me** to send eligible requests to
  [Auto-review](https://learn.chatgpt.com/docs/sandboxing/auto-review). For each request, a separate
  AI reviewer checks the action against your instructions and workspace policies.
- Choose **Ask for approval** to review requests yourself.



> Illustration: Interactive permission mode example, initially showing Approve for me selected and Full access enabled.



Available modes depend on your app version, execution environment, local
  configuration, and your organization's requirements. A mode can be disabled or
  omitted when it isn't available. Managed requirements can also restrict **Ask
  for approval**.

If **Approve for me** is missing or disabled, see
[permission troubleshooting](https://learn.chatgpt.com/docs/reference/troubleshooting#approve-for-me-is-missing-or-disabled).

## How permissions work

Two controls work together:

- The **sandbox** defines which files and network resources ChatGPT can access.
- **Approvals** determine when ChatGPT pauses before an action or sends the
  request to automatic review.

With the standard workspace settings, **Approve for me** and **Ask for
approval** use the same sandbox. If you use a custom permission profile,
check its file and network rules to see what the agent can access.

Use the permissions control below the composer in the ChatGPT desktop app or
IDE extension.

In the CLI, enter `/permissions`. For technical details, see
[Sandbox](https://learn.chatgpt.com/docs/sandboxing), [automatic review](https://learn.chatgpt.com/docs/sandboxing/auto-review), or
[permission profiles](https://learn.chatgpt.com/docs/permissions).