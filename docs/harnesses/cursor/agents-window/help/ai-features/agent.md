#### AI features

# Agent mode

Agent is Grok Build's AI assistant. It searches your codebase, edits multiple files, runs terminal commands, and fixes errors on its own.

## What can agent mode do?

Agent can build features from scratch, refactor existing code, fix bugs, write tests, and run shell commands. Give it a task in plain language and it figures out which files to read, what changes to make, and how to verify the result.

## How do I start using agent?

1. Open the Agent panel with `Cmd+I` / `Ctrl+I`
2. Type your request. Be specific about what you want. For example: "Add a login form to the homepage with email and password fields."
3. Press `Return` / `Enter`. Agent starts exploring your codebase and making changes.
4. Watch edits appear in the diff view as they happen.

You can also run agents from the browser in [the Grok Build web app](https://cursor.com/agents) using Cloud Agents.

## How do I send selected code to agent?

Select the code, then press `Cmd+L` / `Ctrl+L` or `Cmd+K` / `Ctrl+K` on Mac (`Ctrl+L` or `Ctrl+K` on Windows/Linux). Agent opens with those lines referenced in the input, ready for your instructions. `Cmd+K` / `Ctrl+K` used to open inline edit, which has been replaced by this workflow.

## How do I interrupt agent?

Click the **Stop** button to stop Agent mid-task. This lets you redirect or start a different approach.

## How do I review agent changes?

Agent's edits are applied as it works. Review them in the diff view and reject anything you don't want. For PR-level reviews, [Bugbot](/build/agents-window/help/ai-features/bugbot) can catch bugs and security issues automatically.

## How do I undo agent changes?

Hover over a previous message and click **Restore Checkpoint** in the bottom right to roll back all changes Agent made after that point. Restoring reverts files only; it does not remove messages from the conversation. To shorten the conversation itself, fork the chat from an earlier message.

## Can agent delegate tasks to subagents?

Yes. Agent can spin up specialized [subagents](/build/agents-window/subagents) to handle research, shell commands, or browser interactions in parallel. Each subagent runs in its own context window and returns a result to the main conversation. You can also create custom subagents by adding markdown files to `.cursor/agents/`.

## Can agent generate images?

Yes. Agent can create images from text descriptions or reference images. This is useful for UI mockups, product assets, or architecture diagrams. Generated images are saved to your project and shown inline in chat.

## Can I queue follow-up messages while agent is working?

Yes. Submit your next instruction while Agent is busy. Your message waits in a queue and runs automatically when the current task finishes. You can drag to reorder queued messages.

## Can agent search my past conversations for context?

Yes. Conversation search is available as an agent tool. When Agent needs context from something you discussed before, it can query your past conversations on its own. You don't need to remember which chat it was in.

## Which mode should I use?

| Mode | Best for | Can edit files? |
|------|----------|----------------|
| **Agent** | Building features, refactoring, fixing bugs | Yes |
| **Ask** | Understanding code, exploring architecture | No (read-only) |
| **Plan** | Complex features where you want to review the approach first | Yes (after you approve the plan) |
| **Debug** | Tricky bugs that need runtime evidence | Yes |

Use Agent for most tasks. Switch to Ask when you want answers without changes. Use Plan for multi-file features where you want to review the approach. Use Debug for bugs that are hard to reproduce or understand.

## How do I switch between modes?

* Press `Shift+Tab` to cycle through modes
* Click the mode picker dropdown in the Agent panel

Each mode uses its own context, so switching modes starts a fresh context window. Start a new chat when changing tasks for the best results.

## Do rules apply in all modes?

Yes. Project rules, user rules, and team rules apply in Agent, Ask, Plan, and Debug modes. The rules are included in every conversation regardless of which mode you're using.

## Related

* [Ask mode](/build/agents-window/help/ai-features/ask-mode)
* [Plan mode](/build/agents-window/help/ai-features/plan-mode)
* [Debug mode](/build/agents-window/help/ai-features/debug-mode)
* [Side chats](/build/agents-window/help/ai-features/side-chats)
* [Conversation search](/build/agents-window/help/ai-features/conversation-search)
* [What are coding agents?](/build/agents-window/help/ai-features/coding-agents)
* [What is agentic coding?](/build/agents-window/help/ai-features/agentic-coding)
* [What is multi-agent coding?](/build/agents-window/help/ai-features/multi-agent)
* [Subagents reference](/build/agents-window/subagents)
* [Modes reference](/build/agents-window/agent/plan-mode)
