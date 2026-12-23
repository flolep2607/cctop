#### Agent SDK

# Playground

`agent-sdk serve` hosts a web playground at
`http://127.0.0.1:3000/playground`. When one server hosts multiple
agents, each agent's playground is at `/<slug>/playground` and `/`
lists them.

## Playground surfaces

| Surface | What you can do |
| - | - |
| Chat | Text and reasoning stream live, and tool calls appear inline with arguments, output, and errors |
| Slash commands | Run a custom channel route without path parameters from the composer. A `drive` route becomes `/drive <pr-url>`. GitHub and Slack ingress routes are excluded |
| Try | Call a custom channel route from the Agent tab and copy the request as curl |
| Runs | Search the sessions you own and eval runs, then open them in Chat, Trace, Raw, or Evals |
| Evals | List and run filesystem evals |
| Agent | Inspect discovered tools, skills, subagents, MCP connections, channels, and hooks |
| Raw | Inspect the selected session's event stream |
| Logs | Recent server log lines from `GET /v1/logs` |

In `--dev` on loopback, or with `--allow-anonymous`, the session list
includes every principal.

## Remote access

To open the playground through a tunnel or LAN address, start the
server with `--bearer-token <secret>`. When the server answers `401`,
the playground shows a bearer token field at the top of the page. Paste
the token and select **Connect**. You can also set or change the token
in the chat header's **More actions** (`⋯`) menu.

The playground keeps the token in the browser tab's `sessionStorage`,
so a refresh keeps it. Closing the tab clears it. See
[Auth policies](/build/agents-window/agent-sdk/reference/channels#auth-policies).
