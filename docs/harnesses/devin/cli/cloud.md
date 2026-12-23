---
agent:
  instructions: Use this search API to find relevant content across this site with keywords or natural-language queries, instead of crawling individual pages. Results are returned in Markdown.
  endpoint: https://docs.devin.ai/.well-known/search?q={query}
  method: GET
  documentation: https://developers.cloudflare.com/ai-search/how-to/search-for-agents/
---

> ## Documentation Index
> Fetch the complete documentation index at: https://docs.devin.ai/llms.txt
> Use this file to discover all available pages before exploring further.

# Devin Cloud in the Devin CLI

> Create, steer, resume, and watch Devin Cloud sessions from your terminal with devin --cloud, /cloud, /open, /model, and /rename.

`devin --cloud` runs a Devin Cloud session instead of a local agent. Devin works on its own VM with a shell, browser, and repository clones; the CLI streams the session into your terminal.

## Start a cloud session

```bash theme={null}
devin --cloud                          # interactive
devin --cloud -p "fix flaky CI tests"  # one prompt, print the response, exit
```

Or run `/cloud` in a fresh local session (before the first message; run `/clear` first otherwise).

> [!NOTE]
>
> Requires a Devin account. Run `devin auth login` (or `/login`) if you are not signed in.

Before the first message, `/repo`, `/platform`, and `/model` choose the repositories, OS, and model. Then type a task as usual. The session runs on the VM, so closing the terminal does not stop it.

To move an in-progress local session to the cloud, use [`/handoff`](https://docs.devin.ai/cli/handoff).

## Resume a cloud session

`--resume` (`-r`) reopens any cloud session, whether it was started from the CLI, the web app, or Desktop:

```bash theme={null}
devin --cloud -r https://app.devin.ai/sessions/…          # by URL
devin --cloud -r devin-0123456789abcdef0123456789abcdef   # by ID
devin --cloud -r                                          # pick from recent sessions
```

## Run non-interactively

`--cloud -p` starts a session, sends one prompt, prints Devin's response to stdout, and exits. The session persists; resume it with `devin --cloud -r`.

```bash theme={null}
devin --cloud -p "fix the failing test in auth.rs"    # inline prompt
devin --cloud -p -- fix the failing test in auth.rs   # trailing arguments
devin --cloud -p --prompt-file prompt.txt             # from a file
```

## Continue the work locally

`/pickup` (or `/handoff`) checks out the session's pull request branch and starts a local session on it. See [Hand off back to local](https://docs.devin.ai/cli/handoff.md#hand-off-back-to-local).

`/ssh` opens a shell on the session's VM. See [SSH](https://docs.devin.ai/cli/ssh.md).

## Use your local machine

A cloud session works on its own VM, but it can ask to run commands and edit files on your computer. In a session you opened with `devin --cloud`, the CLI connects your machine automatically when Devin requests access. For a session open in the web app, run the `devin connect <CODE>` command from the request card, or open the session in [Devin Desktop](https://docs.devin.ai/desktop/introducing-devin-desktop.md) and click **Approve**. In every case, you approve each tool call. See the [Local Hands quick start](https://docs.devin.ai/work-with-devin/local-hands.md#quick-start).

## Cloud slash commands

Available in cloud sessions alongside the usual [slash commands](https://docs.devin.ai/cli/essential-commands.md#slash-commands):

| Command | Description |
| - | - |
| `/cloud` | Switch a fresh local session to Devin Cloud |
| `/repo` | Choose the repositories to clone |
| `/platform` | Choose the OS, when your organization offers more than one |
| `/model` | Choose the model. [SWE-2](https://cognition.com/blog/swe-2) is recommended. |
| `/open [web\|desktop]` | Open the session in the web app (default) or [Devin Desktop](https://devin.ai/desktop) |
| `/ssh` | SSH into the session's VM |
| `/pickup`, `/handoff` | Check out the pull request branch and continue locally |
| `/rename <new title>` | Rename the session |

## Related resources

> [card] [SSH](https://docs.devin.ai/cli/ssh.md)
>
> Connect to a cloud session's VM and forward ports

> [card] [Hand off to cloud Devins](https://docs.devin.ai/cli/handoff.md)
>
> Move a task between local and cloud with /handoff

> [card] [Commands & Flags](https://docs.devin.ai/cli/reference/commands.md)
>
> Full reference for `--cloud` and the cloud slash commands


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.