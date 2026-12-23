#### Getting started

# The new Grok Build CLI

The new Grok Build CLI combines the best of the two CLIs, the Grok CLI and the `agent` CLI. It keeps the Grok terminal interface and runs a new, improved version of Grok Build's agent harness underneath, with features like third-party models, agent messaging, dynamic workflows, Remote Control, and cloud send.

## How to update

Install the new CLI on macOS or Linux:

```bash customLanguage="bash"
curl -fsSL https://x.ai/cli/unified/install.sh | bash
```

If you already use one of the two CLIs, update it instead:

| You use | Run |
| --- | --- |
| The legacy Grok CLI | `grok update --channel unified` |
| The legacy `agent` CLI | `cursor-agent update --channel grok` |

Note: for organization-managed teams, an admin has to [unify your plans](/x-subscription/unify-accounts#team-plans) first.

## Agent messaging

Agents in one session can now [message each other](/build/features/agent-messaging) while they work. The main agent can correct a subagent without stopping it, and subagents can pass each other what they found. Each message shows as a row in the transcript, and you can open a running subagent and send it a message yourself. To turn it off, see [Turn off agent messaging](/build/features/agent-messaging#turn-off-agent-messaging).

\[Figure: A Grok Build transcript where the main agent sends a subagent a message, the subagent replies, and three more messages are folded into one row]

## Dynamic workflows

A [workflow](/build/features/workflows) is a JavaScript module that runs many [subagents](/build/features/subagents) in the background and returns one result. Save it as `.grok/workflows/<name>.js`, or in `~/.grok/workflows/` for every project, and start it with `/<name>`. `/workflow runs` shows each phase and its agents.

When you start a Rhai workflow by name, Grok converts it to a `.js` file beside it and starts the new one.

\[Figure: The Workflow Runs view for a survey workflow: in the Explore phase one agent has finished and one is running, and the Report phase is waiting]

## Remote control

[Remote Control](/build/features/remote-control) lets you follow and steer a session on this computer from another device, such as Grok Build for iOS. Commands, file edits, and tests still run on this computer. Run `/remote`, press `Enter` on the **Remote Control** row to turn it on, then approve each device you pair.

\[Figure: The Remote Control panel: Remote Control is Connected on the computer studio-mac, a tablet is asking to pair with a code, and a phone is paired]

## Cloud send

[Cloud send](/build/features/cloud-send) hands the session you're in to a cloud agent, so the work carries on after you close the terminal. Type `&` on an empty prompt, add a message if you want one, and press `Enter`. From a shell, `grok cloud send -m "<task>"` starts a cloud agent with a new prompt. Both need a git repository with an `origin` remote. Grok pushes your local changes there on a new branch, including unpushed commits and uncommitted files, so check that none of them hold secrets.

\[Figure: The Grok Build prompt in cloud mode, with a message typed and the label Send to cloud agent on its border]

## Third-party models

`/model` now lists third-party and open models next to Grok, depending on your plan. Pick one from the list, or name it: `/model example-large` moves the current session to Example Large, and the conversation carries over. Example Large is a placeholder name.

\[Figure: A Grok Build session after /model example-large, with the earlier answer kept and the prompt now on Example Large]

## FAQ

### How do I know if I'm on the unified CLI?

```bash customLanguage="bash"
grok --version
```

If the version starts with `2.`, you're on the new CLI.

### How do I go back to an earlier version?

For organization-managed teams, ask your admin instead.

| You got the new CLI by | Run |
| --- | --- |
| Updating the legacy Grok CLI | `grok update --legacy-stable` |
| Installing with the install script on macOS or Linux | `curl -fsSL https://x.ai/cli/install.sh \| bash && grok update --legacy-stable` |
| Updating the legacy `agent` CLI | `cursor-agent update --channel cursor` |

If `grok update --legacy-stable` fails with `unexpected argument`, run `grok update --stable`.

In each case, your settings, sessions, and sign-ins stay on disk.
