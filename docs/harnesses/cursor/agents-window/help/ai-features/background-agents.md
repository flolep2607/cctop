#### AI features

# What are background agents?

Background agents are coding agents that typically run for a long time. In practice, that means moving a task from your local device to the cloud, where the agent takes it from start to finish without interruption and reports back with proof that the work is done. In Grok Build, these are [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents).

These agents can build features, fix bugs, write tests, and automatically open pull requests when they finish.

## How do background agents work?

Each Cloud Agent runs on its own dedicated virtual machine with a full [development environment](/build/agents-window/cloud-agent/setup): your repository, dependencies, secrets, and network access. It plans the task, edits code, runs commands, and [tests its work](/build/agents-window/cloud-agent/capabilities) over minutes or hours. Because it runs remotely, you can close your laptop and check the result later.

The VM is sandboxed and isolated from your local machine, so the agent's commands never touch your environment. Grok Build wraps each run in [secret redaction, network policies, and credential management](/build/agents-window/cloud-agent/security-network), and you control which repositories, secrets, and network access an environment gets. For more, read [lessons from building cloud agents](https://cursor.com/blog/cloud-agent-lessons).

## How do background agents show their work?

Background agents produce artifacts to demo their changes. As an agent works, it tests its changes and attaches videos, screenshots, and logs to the pull request, so you can validate the work without checking out the branch. You can also take control of the agent's remote desktop to use the software it built and make edits yourself.

\[Figure: A Cloud Agent showing its work: it edits the dashboard, runs the tests, deploys to staging and records a walkthrough, then hands back the recording and a screenshot and opens the pull request, while other Cloud Agents keep working down the sidebar.]

See the [announcement blog post](https://cursor.com/blog/agent-computer-use) for real examples of agents demoing their work.

## How do I start a background agent?

* In Grok Build, select **Cloud** by the agent input
* On the web or mobile, open [the Grok Build web app](https://cursor.com/agents)
* In Slack or Linear, mention `@Build`. In GitHub, mention `@cursor`

You can also run them on a schedule or from events with [Automations](/build/agents-window/help/ai-features/automations).

## Related

* [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents)
* [What is multi-agent coding?](/build/agents-window/help/ai-features/multi-agent)
* [Cloud Agent reference](/build/agents-window/cloud-agent)
* [Cloud Agent capabilities](/build/agents-window/cloud-agent/capabilities)
