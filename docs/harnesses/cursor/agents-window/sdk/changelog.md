#### SDK

# Grok Build SDK changelog

The latest features, improvements, and fixes shipping to the Grok Build SDK, covering `@cursor/sdk` on npm and `cursor-sdk` on PyPI.

## 1.5.4

Released Dec 3, 2026

### Breaking changes

* Local agents run a tool that has side effects only after its step's checkpoint is saved, so a resume or a retry never runs it twice. Such a tool now starts when the model finishes streaming its step, not while the model is still streaming, so tools no longer overlap the rest of the step. Nothing changes on your side; the first such tool in a step starts a little later.
* A local agent with extra workspace `dirs` and `"project"` also loads, best effort, the `AGENTS.md` above each workspace root inside its git repository. A single-root agent is unchanged: it already gets these as in-root rules. Set the new `local.loadParentRules` (Python `load_parent_rules`) to `false` to opt out.
* A stdio MCP server that runs inside the sandbox no longer inherits `CURSOR_API_KEY`, `CURSOR_AUTH_TOKEN`, `CURSOR_AUTH_TOKEN_FILE` or `CURSOR_SERVICE_ACCOUNT_KEY` from your process's environment. If a server needs one of them, set it in that server's `env`.
* On Linux, a sandboxed command with network access off can connect only to Unix sockets that its own processes listen on. It can no longer reach other programs through their socket files, such as an SSH agent, a Docker daemon or a tmux server. If an agent's commands need one of those, turn the sandbox off for that agent with `sandboxOptions: { enabled: false }`.

### Added

* `send(message, { limits: { maxSteps, maxOutputTokens } })` caps one local run. `maxSteps` counts the main agent's model calls, and `maxOutputTokens` counts their output tokens; `Task` subagents are not counted. Once a cap is reached, no further model call starts, and the run ends with `status: "error"`, `error.code: "run_limit_reached"`, and the text and `usage` it already has. Run limits must be turned on for your account: until then, a run that sets them fails before its first model call and asks you to contact Grok Build support. It never runs without the cap. Empty, zero or fractional limits throw a `ConfigurationError`, and so does `limits` on a cloud agent. The `RunLimits` type is exported. TypeScript only for now.
* Cloud runs can hand a `model-call-completed` update to `onDelta` after each model call, as local runs already do, once Grok Build turns this on for cloud agents. Older SDK versions never receive these updates. On cloud runs, `run.usage`, the `usage` stream event and `onStep` still update when the turn ends.
* An `mcpServers` entry takes `skills: "auto" | "approve" | "disabled"`. With `"auto"`, a local agent tells that MCP server it supports MCP skills. Local SDK agents leave skills off for any other value, which is the default. Cloud agents ignore the field. The `McpSkillsMode` type is exported.
* `agent.resumeTurn(options?)` continues a local agent's cancelled, failed or crashed turn from the last step its run saved, and returns a `Run` like `send()`. It never sends a prompt again, keeps the turn's mode (its options take no `mode`), takes `options.model` like `send()`, and ignores `local.force`, so a resume never expires another run. Each run records on its run row what it was started to do, and resume reads that record. Every refusal writes nothing. It throws `ConfigurationError` on cloud agents; a `ConfigurationError` with code `resume_not_interrupted` when the last run finished or its turn already ended in a final answer; and a `ConfigurationError`, not retryable, with code `resume_options_missing` when the send had `local.customTools`, `local.fs`, `local.reportedWorkspacePath` or `mcpServers` and the resume does not, so pass them again.
* `resumeTurn()` throws a retryable `AgentBusyError` (`agent_busy`), unlike `send()`'s, which is not retryable, while another run may still be running the turn: when another run started first, or while the process that ran the turn is alive and this process did not see the turn stop. After `Agent.cancelRun()` from another process, `send()` succeeds and starts a new run, but `resumeTurn()` keeps refusing until the process that ran the turn exits. Right after a cancel, `resumeTurn()` can wait up to 5 s for the stopped run's checkpoint writes, and throws `agent_busy` if they haven't settled.
* `resumeTurn()` throws a `ConfigurationError`, not retryable, with code `resume_nothing_saved` when the run saved nothing of its turn. The SDK does not store prompts, so send yours again yourself when that is safe. It uses code `resume_missing_last_run` when the SDK can't tell how the last turn ended, for example when an older SDK version wrote the run or the last run was a `summarize()`.
* `resumeTurn` is optional on the `SDKAgent` type, so your own `SDKAgent` implementations, mocks and wrappers keep compiling. Every agent the SDK returns has it; call it as `agent.resumeTurn?.()`.

### Changed

* When a local agent connects to an MCP server, it no longer claims to support form prompts or embedded app views, which the SDK cannot show. Servers that ask for them now take their fallback path instead of getting an error. A tool that requires MCP tasks fails with a message that names the server and the tool.
* Run streams, in TypeScript and Python and for local and cloud agents, no longer send the same `running` tool-call event twice in a row for one call. A call whose arguments change still sends each change, and completed and error events always arrive. `onDelta` still receives every raw update.
* A shell command line that starts with a backslash right after a line break can no longer hide a command from the command checks. Such a command is no longer approved by an allowlist entry for the command before it, and a team denylist refuses it.
* A remote MCP server can no longer redirect its requests to a URL your team's MCP policy blocks.
* Sandboxed commands on Linux can no longer rename a protected `.git` folder aside to get around the sandbox's read-only git config and hooks.
* When GitHub rate-limits a plugin download, local runs pause fetches from that repository for at least a minute instead of asking again for every plugin, and keep loading the plugin versions already installed.

### Fixed

* When a local run's connection stalls during a built-in tool call and the run resumes on its own, the tool's first result is reused instead of the tool running again. This covers shell commands, file writes, edits and deletes, and subagent tasks.
* A local run whose stdio MCP server must run in the sandbox under your team's MCP policy now starts that server even when the shell sandbox is off or unset. If the machine cannot run the sandbox, an MCP server passed in `mcpServers` fails at once with that reason, instead of being dropped without a message.
* A local turn whose server keeps failing without completing a step ends after three failures with the server's error, instead of retrying for as long as it runs.
* Grep on one binary file, searched by its path, reports the match instead of "No matches found".
* Reading an MCP resource that has several text parts returns all of them, joined with a blank line, instead of only the first.
* On Windows, a PowerShell profile that calls `Set-StrictMode` no longer adds an `InvalidOperation` error to the output of every command.
* Installing a plugin on a machine without git now fails with a message that says how to install git, instead of opening the macOS developer tools prompt or failing with `spawn git ENOENT`.
* With Git older than 2.31, plugins from a team marketplace served by Origin install, and the SDK's git safety settings apply. Before, Git ignored them.
* On the default SQLite store, when several processes call `resumeTurn()` on the same agent at once, only one resumes the turn and the others get `agent_busy`; concurrent `send()` calls there that lose now also get `agent_busy` instead of a raw `UNIQUE constraint failed` error.
* When the shared clone of a plugin repository fails or takes over 30 seconds, local runs fetch only each plugin's own folder instead of the whole repository, and fall back to a full clone of the repository when that fails.

## 1.5.3

Released Nov 30, 2026

### Changed

* When an MCP tool returns audio, or any other non-text block that carries base64 `data`, the model and the tool result see one short line naming its type, mime type and size, such as `[audio content (audio/wav, 2008 bytes). It is not text, so its contents are not included.]`, instead of the base64 data. Text, images and resources read as before.
* A turn the server refuses with an HTTP/2 `ENHANCE_YOUR_CALM` stream reset (for example, a request that has grown too large for the server's front end) fails on the first attempt with a "Request rejected" error that carries the reset text. Before, the SDK resent the same request up to ten more times over several minutes and then reported "Connection failed repeatedly". If the failed attempt already delivered a checkpoint, the run still resumes from it. Other HTTP/2 resets, and errors the server marks as retryable, retry as before.
* Local runs with subagents rewrite a subagent's transcript only when its state changed, instead of rewriting every subagent's transcript at each checkpoint.

### Fixed

* A local run's in-process custom tool `execute` runs once per `toolCallId`. When the backend connection dropped mid-call, the run resumed and delivered the same call again, so `execute` ran a second time with the same arguments and only the second result was kept. A repeated delivery now waits for, or returns, the first call's result, including an error. Distinct calls, calls with an empty `toolCallId`, and cloud runs behave as before. A crashed process still runs the tool again on a later resume.
* Python: when `Client.launch_bridge` or `AsyncClient.launch_bridge` fails after the bridge has started, the SDK now stops the bridge's whole process tree before raising. Before, only the launcher shell stopped, and the bridge's `node` process kept listening on a local port with its callback token on its command line. The async client also no longer prints an `Event loop is closed` or `I/O operation on closed pipe` traceback at shutdown.
* A long local run whose connection drops now and then no longer stops with "Connection failed" after ten drops in one turn. The ten-retry limit now counts only drops since the run last completed a step, so a turn that waits on hour-long background shells keeps resuming as long as it moves on. Ten drops in a row without a completed step still end the run, and `maxRetries` still counts the whole turn.
* An MCP tool image whose header declares more pixels than the decoder allows is replaced with an `[Image omitted: …]` note instead of being passed to the model. This covers a PNG with a second IHDR header that declares a larger size, and a WebP the runtime has no codec for.
* Local runs write each managed skill's `SKILL.md` to a temporary file and rename it into place, so a process that exits mid-sync leaves the previous file instead of a truncated one.

## 1.5.2

Released Nov 25, 2026

### Added

* `RateLimitError` carries `rateLimit`, `{ limit, remaining, reset }`, read from the `X-RateLimit-Limit`, `X-RateLimit-Remaining` and `X-RateLimit-Reset` headers of a Cloud Agents API 429, next to `retryAfterMs`. A field is set only when the server sent a whole number, and `rateLimit` is absent when none could be read. `toJSON()` includes it. The `SdkRateLimit` and `RateLimitErrorOptions` types are exported. The SDK still retries nothing on its own.
* A run store's `createFollowUpRun` returns a `FollowUpRunRecord`, a `RunRecord` that may carry `closedOrphanRunId`, the run it cancelled because that run's host process had exited. A store that returns a plain `RunRecord` still type-checks.

### Changed

* `@cursor/sdk` bundles `@bufbuild/protobuf`, `@connectrpc/connect` and `@connectrpc/connect-web` instead of listing them in `dependencies`. An install now resolves only an analytics client and the `zod` peer, so dependency scanners no longer flag protobuf-es 1.x in it.
* When a local agent's run is still active and its host process is alive, `send()` throws `AgentBusyError` with code `agent_busy`, instead of `UnknownAgentError`. The message now names the run and how to free it: `Agent <id> already has active run <runId>. Cancel it with Agent.cancelRun("<runId>") or preempt it with send(message, { local: { force: true } }).` Code that matched the old message exactly should check the error class or code, or match the start of the message. The Python SDK raises `AgentBusyError` for it.

### Fixed

* A local agent whose host process exited mid-run is no longer stuck busy. `Agent.resume` and the next `send()` cancel that run, record one cancelled status on it, and run the new message, without `force`. A run whose host process is still alive is never cancelled. On Linux a reused process id doesn't count as alive; on macOS and Windows it keeps the run busy. A run that crashed before it started still needs `force`, and a custom run store gets this recovery on `resume` only.
* When a run's stream closes while a tool call is still running and the tool then fails, the host process no longer gets an unhandled `WriteIterableClosedError` rejection.
* When the agent edits a file read as Windows-1252 (`latin1`), characters such as curly quotes, dashes and `€` are written back instead of `?`.
* An edit to a CRLF file whose first line is longer than 8 KB keeps CRLF line endings.
* Local runs no longer delete a skill folder in `~/.cursor/skills-cursor` that they didn't write when the server disables that skill or marks it as not for local agents. A self-hosted worker on the same machine writes its cloud agents' skills there.
* A marketplace plugin whose marketplace entry names its own repo as the source now installs in local runs.

## 1.5.1

Released Nov 25, 2026

### Added

* `configureCursorSdk({ local: { diagnosticLogs: true } })` writes a local run's internal warnings and errors to stderr, one line each, prefixed `cursor-sdk`. They include the `[AGENT_ERROR_DIAGNOSTICS]` line, which names each failed attempt's request id and why it was retried or given up. It is off by default, so stderr doesn't change unless you turn it on.
* The bridge's `--verbose` flag and `CURSOR_SDK_BRIDGE_LOG=1` also turn on those diagnostic logs.
* The bridge's `RunResult` and `RunSnapshot` carry `request_id`, the request id of the run's first attempt, which Grok Build support uses to find the run. The Python SDK reads it as `RunResult.request_id`. It is absent on older bridges.
* A cloud agent's `env` takes `id` with `type: "cloud"`, to select a saved cloud environment by the id the environments API returns, including one with no saved name. `Agent.get` and `Agent.list` return that id. The Python SDK's `CloudEnvironment` takes `id` too. Neither `id` nor `name` can be combined with `repos`.

### Changed

* A `preToolUse` hook reply with a top-level `decision` of `block` or `deny` denies the tool call. A top-level `approve` doesn't allow anything.
* A `preToolUse` hook reply with `continue: false` denies the tool call, with the hook's `stopReason` as the message. The turn goes on.
* When a hook denies a tool call, the message is the deny's own reason, even when the reply also holds an allow with its own message. Hook messages and reasons are trimmed, and a blank one counts as none.
* When two `postToolUse` hooks replace an MCP tool's output, the replacement from the higher tier wins, enterprise first. Within a tier, the hook that comes first in the config wins. Before, the last replacement won.
* A shell command that hides another command inside a parameter expansion, such as ``echo ${V:-`touch marker`}``, asks for approval instead of running as the allowlisted outer command. The same goes for backquoted text with a backslash, a substitution in the pattern after `=~`, and similar shapes the parser can't read for certain. A command that a deny entry names is refused even when its parse fails, and a command after the first 32 KB of a long command is checked.
* On macOS, sandboxed commands can't connect to the sockets of Grok Build's agent host daemons (under `~/.cursor-agents`, `~/.grok/agent-host-daemon`, and the agent host's other folders in your home directory) or write in those folders, in every network mode. On Linux, sandboxed commands can't see the agent host's runtime folder under `/tmp`.

### Fixed

* When Slack's MCP server answers a tool call with a Slack Web API error, the tool result names Slack's error code (`slack_error:<code>`) instead of a parse error.
* A git command that exits before reading its input no longer raises an uncaught `EPIPE` error in the host process. Git runs with `LANGUAGE=en`, so a `LANGUAGE` set to another language no longer breaks the SDK's reading of git's messages.

## 1.5.0

Released Nov 24, 2026

### Added

* `local.sandboxOptions.binaryPath` takes an absolute path to the `cursorsandbox` helper, for hosts such as Electron where the SDK can't find it. `CURSOR_SDK_SANDBOX_BINARY` is used when the option is blank. When no helper is found, the error says to pass `binaryPath`. A later local agent that names a different helper in the same process fails.
* A `LocalAgentStore` can set `persistRunEvents: false` to skip writing run events. Live runs still stream, and a run started with it off replays no events.
* `Agent.disposeLocalStores()` closes the local stores the process opened. The next local call reopens them.
* Runs stream a shell command's output as `shell-tool-call-delta` updates (`ShellToolCallDeltaUpdate`) with `callId`, `modelCallId`, `stream` (`stdout` or `stderr`) and `content`.

### Changed

* Local runs emit one `step-started` and `step-completed` pair per model step. Before, a local run emitted no `step-started` and one `step-completed` for the whole turn.
* When team MCP policy blocks a server passed in `mcpServers`, a local agent fails with `InlineMcpServersBlockedError`, which names each blocked server and the policy's reason. Before, the agent ran without that server. Project and user MCP servers that policy blocks are still skipped.
* An OAuth sign-in for a server passed in `mcpServers` is bound to that server's URL. A project or user MCP server with the same name doesn't use it.
* An MCP server whose OAuth refresh fails with a 4xx "Invalid refresh token" asks for a new sign-in instead of reporting the server as unavailable.
* Local runs continue an active `/goal` after the turn ends instead of waiting for the next message.
* Local shells start in the agent's `cwd`, not the Node process directory.
* The agent's Read, Grep, Write and Delete tools refuse files that hold a Grok Build sign-in or other credentials as plain text, in every approval mode.
* A rule, skill, slash command or `.cursor/CLOUD.md` that is a symbolic link loads only when its target is named `.md`, `.mdc`, `.markdown` or `.cursorrules`.
* In Claude-format hooks, a `beforeSubmitPrompt` decision of `block` stops the prompt, and a nested `preToolUse` deny always denies the tool call. A blocked prompt shows the hook's reason before its stop reason.
* A generated image whose file name is taken is saved beside the existing file, as `logo-2.jpg` and so on, instead of replacing it. The tool result names the file written.
* On Linux, sandboxed commands can't call `ptrace`, `process_vm_readv` or `process_vm_writev`, so `strace` and `gdb` fail inside the sandbox. They also can't create a repository's missing git hooks folder or `config.worktree`.
* Plugin versions that Grok Build blocks by version range don't load.
* On a local store scoped to a workspace, `getBlobStore` rejects with `Agent <id> not found` for an agent outside that workspace, and `send()` throws `UnknownAgentError` for it.
* `send()` on a local run reads checkpoint blobs from the store as the turn needs them instead of reading every blob first.

### Fixed

* When an idle HTTP/2 connection to Grok Build closes while a request waits on it, for example after the machine sleeps or the network drops, the SDK reconnects instead of hanging at 100% CPU.
* On a local run, `Agent.create` returns within about 10 seconds when the model list is slow, and a `429` from the model list doesn't fail it.
* A long-running process can use newly launched models without a restart. The local model list expires after 5 minutes and is fetched again when a requested model isn't in it.
* Grep tool results include each match's line, line number and context lines, with correct file and match totals. Before, a match had only its file, and the totals were `0`.
* Local runs honor the attribution settings in `cli-config.json`.
* `additional_context` from a `sessionStart` hook reaches the first turn.
* A checkpoint write in flight when a local store is disposed is saved instead of dropped.
* When an empty local agent store closes, the SDK deletes only its database files and keeps other files in the agent's folder.
* On macOS, shell commands start without an occasional hang.
* In a multi-root workspace whose folders have different parents, relative paths in file tools resolve in the first folder, and each project hook gets its own folder as `CURSOR_PROJECT_DIR`.
* The worktree guard recognizes another worktree written in another casing, as a `file://` URL or with `~`.
* Repository block rules match whole path segments only.
* Protected file names also match their Windows aliases. Windows paths that contain a space, `#`, `?` or `%` work in file tools.
* On macOS, rules, skills, `.cursorignore` and the sandbox handle folder and file names with non-ASCII characters in either Unicode form.
* `.cursorignore` rules still apply after the file is renamed to another casing.
* An approved delete removes nothing once the path no longer names the approved file.
* MCP allowlist URL rules match a server address that differs only by a trailing slash.
* Plugins load on Windows when git is not on the process's `PATH`.
* `SKILL.md` front matter reads `user-invocable` and `argument-hint`.

## 1.4.2

Released Nov 18, 2026

### Changed

* MCP OAuth tokens and client credential files, including the SDK's own credential store, are now written owner-only (mode 0600 in a 0700 directory) and atomically. Files that earlier versions wrote are narrowed to owner-only the next time they are read.
* A team MCP rule set to Off now turns its server off under any query string. Before, a rule saved with a query stopped matching when the server's query changed, for example with a new plugin version.

### Fixed

* In a local run, Grok Build-hosted plugin servers such as Google Drive now list their tools. Before, they answered `401 Missing Cursor credential` and asked you to sign in again.
* When the user and project `mcp.json` both define a server with the same name, a local workspace no longer leaves the unused stdio server running after `release()`.
* When a run is cancelled or fails before its turn ends, `run.usage` and `RunResult.usage` now count the model calls that finished. Before, they stayed empty.
* A rule whose front matter has a YAML comment, such as `alwaysApply: false  # ...`, now applies as written. As in YAML, a `#` after a space starts a comment, so an unquoted value other than `description` ends there.

## 1.4.1

Released Nov 17, 2026

* **Admins: Local runs say which team MCP allowlist applies to Grok Build-hosted MCP servers.** When a local agent connects to a Grok Build-hosted MCP server, the run prints a `[cursor-sdk]` line to stderr naming the [MCP allowlist](/build/agents-window/mcp#mcp-allowlist) in effect, why it applies, and which servers it allows. Each server's line prints once per process, and MCP servers you host yourself never trigger it. Works in TypeScript and Python.
* **Python SDK callers now see SDK notices.** The Python SDK prints the SDK's `[cursor-sdk]` notices, such as which MCP allowlist applies, to your process's stderr, each distinct message once, as the TypeScript SDK does. Other diagnostic output goes to the `cursor_sdk.bridge` logger at debug level, which you can see with `CURSOR_SDK_LOG=debug` (see [troubleshooting](/build/agents-window/sdk/python#troubleshooting)). Python agents also no longer stall when the SDK's background process writes a lot of diagnostic output.
* **Fixes to nested subagents with inherited tools.** TypeScript local agents that set `local.subagentInherit` no longer launch subagents endlessly when no inherited tool can finish the task. A subagent can still start one more of its own, but that child has to answer with the tools it has instead of delegating again.

## 1.4.0

Released Nov 14, 2026

* **Steer cloud runs from TypeScript and Python.** [`run.steer(text)`](/build/agents-window/sdk/typescript#steering-a-run-in-flight) now delivers text into a running cloud run instead of always resolving `revert_to_followup`, and Python adds `Run.steer` and `AsyncRun.steer`. If the cloud run has already ended, the text is queued as a follow-up and the outcome may include the run it starts, so don't send it again. Accounts without steering access get a `FeatureUnavailableError`.
* **Token usage for each model call in local runs.** In TypeScript, a local run's `onDelta` callback now receives a `model-call-completed` [interaction update](/build/agents-window/sdk/typescript#interaction-updates) as each model call finishes, with that call's input, output, cache read, cache write, and reasoning tokens. Track cost as it grows during a turn, while `turn-ended` still carries the turn's total. The `ModelCallCompletedUpdate` type and `ModelCallCompletedUpdateSchema` are exported.

## 1.3.2

Released Nov 10, 2026

* **Compact a local agent's conversation from Python with `agent.summarize()`.** `Agent.summarize()` and `AsyncAgent.summarize()` free up context on demand, like `/summarize` in the CLI and `agent.summarize()` in TypeScript. The returned run streams [`SDKSummaryMessage`](/build/agents-window/sdk/python#stream-events) events, and `wait()` returns the summary text. Calling it on a cloud agent raises `ConfigurationError`.
* **Fixes to installs and local runs.** The SDK now finds its platform-specific package when installed with pnpm or other layouts that place it next to the SDK. Local runs keep their max mode setting and their full result text, even when it contains NUL characters, and pick up checkpoints that another process writes to the same local store.

## 1.2.0

Released Oct 27, 2026

* **Run local agents on a file system you provide.** Pass `local.fs` to a local agent, either a `FileSystem` or a factory called once per run, and its file tools (Read, Write, StrReplace, LS, Grep, Glob, Delete) and `Task` subagents work on that tree instead of your disk. Shell, hooks, and other tools that touch the host are turned off, and each run gets its own in-memory `/tmp`. Build trees with helpers like `tempFs`, `unionFs`, `overlayFs`, `readOnlyFs`, and `childOverlayFs`. TypeScript only.
* **Run the built-in file tools on your own file system.** The new `createFileSystemTools(fs, { workspace })` export gives you the native Read, Write, StrReplace, LS, Grep, Glob, and Delete tools on any `FileSystem`, so you can call them outside an agent run, for example from a direct tool-call endpoint, a test, or a CLI. Each `execute` call returns the same tool-call shape a run's `tool_call` event carries, and each tool comes with MCP-style annotations such as `readOnlyHint` and `destructiveHint`.
* **Compact a local agent's conversation with `agent.summarize()`.** Local agents can now summarize their conversation on demand to free up context, like `/summarize` in the CLI. TypeScript only. The run streams `summary` messages as compaction progresses, and `wait()` returns the summary text. Calling it on a cloud agent throws `ConfigurationError`.
* **Give a local agent's own session custom executors and a workspace path.** Set `local.resourceProviderOptions` and `local.reportedWorkspacePath` on `Agent.create()` to give a local agent's own session custom read, write, and shell executors and the workspace path its model is told to use, not only its subagents. Override either for a single `send`. TypeScript local agents only; setting them on a cloud agent throws a `ConfigurationError`.
* **Custom executors can now handle the Delete tool.** Set `overrideDeleteExecutor` in `local.resourceProviderOptions` to run the agent's Delete tool through your own executor in place of the built-in delete. Your executor replaces the host's permission check and delete approval, so it decides what can be deleted. TypeScript local agents only.
* **Fixes to run streaming, error reporting, packaging, and Windows paths.** Streaming a cloud agent run now reconnects and replays events when the stream is briefly unavailable, and results keep their duration and git info. Failed local runs report `RunResult.error.code` again, and the published package's `./agent`, `./sqlite`, and `./bundled` entry points resolve to built files. On Windows, local runs no longer fail to start when the project sits at a long path.

## 1.0.40

Released Oct 20, 2026

* **Admins: Choose which team an SDK agent runs under.** If your login belongs to more than one team, pass `teamId` in `Agent.create(...)` options to run the agent under that team. The same option works on `Agent.list`, `Agent.get`, archive and delete calls, and on `Cursor.me`, `Cursor.models.list`, and `Cursor.repositories.list`. It isn't saved, so pass it again on `Agent.resume` and later calls. TypeScript only.
* **Claude Code hooks that deny a tool call now block it in local agents.** Fixed a bug where a `PreToolUse` hook from a Claude Code `settings.json` returned `permissionDecision: "deny"` under `hookSpecificOutput`, but the local SDK agent still ran the tool call. Local agents now treat that [nested response](/build/agents-window/reference/third-party-hooks#response-format-compatibility) as a deny.
* **Local runs keep their output when the local agent store can't be opened.** If the local database can't be opened partway through a run, a turn that already streamed text now finishes with that text as its result instead of ending as an error. The run keeps going in memory, and the stream emits a `status` message warning that the run's checkpoint may not be available after the process exits.

## 1.0.39

Released Oct 20, 2026

* **Python runs report why they failed.** When a run fails after it starts, `run.wait()` in the Python SDK now returns `error_code` and `error_message` on the `RunResult`, and stream result events carry the same fields. Before, Python only saw an error status.
* **Fixes to local MCP servers and transcripts.** Passing `mcpServers` on an individual send in a local run no longer drops MCP servers loaded from `settingSources`. Local agents also keep writing transcripts when the home directory is missing or read-only, using `CURSOR_DATA_DIR` when set or a private temporary directory otherwise.

## 1.0.38

Released Oct 16, 2026

* **Fixed local agents failing on models that only run in max mode.** Local agents created with a model variant that requires max mode, such as a 500k-context selection, now send max mode automatically instead of failing with invalid parameters, and keep it across later sends and resumes. `Cursor.models.list()` marks those variants with `isMaxMode`, and `ModelSelection` accepts an optional `maxMode`.
* **Computer use tool calls show up in run events.** When an agent uses computer use, tool call events now carry a typed `computerUse` call instead of dropping it. `args.actions` lists each action (`click`, `type`, `scroll`, `key`, `drag`, `screenshot`, and more), and `result` reports the action count, duration, screen settle time, and an optional screenshot path or error message.
* **`zod` is now a peer dependency.** `@cursor/sdk` now uses the `zod` you install yourself (3.25 or later in the 3.x line, or 4.x), so your schemas and the SDK's share one copy. The exported schemas are built with the `zod/v3` API, which both supported versions include. Add `zod` to your dependencies if your project doesn't already have it.
* **Slow-starting stdio MCP servers can take longer to connect.** Local agents now honor `startupTimeoutSec` on a stdio server in your MCP config, so a server that is slow to start no longer fails at the fixed 60-second connect limit. You can set up to 5 minutes; servers without the setting still default to 60 seconds.
* **Brief server outages no longer fail one-off SDK requests.** When the server reports a temporary outage that is safe to retry, the SDK resends a one-off request once, after a short random delay of up to 1 second, instead of failing right away. Streaming calls such as agent runs are never replayed.
* **Background subagents keep running after the tool call that started them.** When a local agent starts a subagent in the background, the subagent no longer gets cancelled as soon as the launching tool call returns.
* **Fixed sandboxed runs failing on a non-executable sandbox helper.** The SDK's platform packages now install the sandbox helper with execute permission.
* **Fixed Python cloud launches with a named cloud environment.** Launching a cloud agent from the Python SDK with a named cloud environment and no repos no longer fails validation.

## 1.0.35

Released Sep 30, 2026

* **Custom tools know which session called them.** The `execute` callback of a `local.customTools` entry now receives `context.sessionId`, the local session that invoked the tool. Subagents started with `Task` pass their own id, so a host can keep separate state for each child agent. TypeScript only; unset when the runtime has no session id.
* **Fixes to local agents and TypeScript types.** Local agents now work on FIPS-enabled hosts, and existing local agent stores move to the new location automatically. Agents restored from the same process or VM snapshot no longer reuse request and session IDs, so concurrent runs don't collide or get stuck. The `LocalSubagentInherit` type declarations now resolve without an unpublished internal package, using the newly exported `LocalSubagentResourceProviderFields` and `LocalToolExecutor` types.

## 1.0.34

Released Sep 29, 2026

* **Subagents can inherit the parent's executors and tool limits.** Set `local.subagentInherit` so that agents started by the `Task` tool, including nested ones, use the same custom read, write, and shell executors and reported workspace path as the parent, and the same allowed and excluded tools. Pass it on `Agent.create()` or override it for one `send`. TypeScript local agents only. If you leave it unset, subagents behave as they did before.
* **Fixed requests stalling on dropped connections in long-running agents.** When an agent sits idle between runs, the SDK now closes unused HTTP/2 connections after 29 seconds. It also checks a connection that has been quiet for about a minute before reusing it. Requests no longer get written into a connection the server has already closed, where they used to hang until the stall timeout aborted them.
* **Stalled connections are retryable and bounded.** When a connection stalls, the run fails with a retryable `NetworkError` carrying the code `connection_stalled`, and a streak of stall retries stops after 3 minutes instead of retrying indefinitely.
* **Fewer dependencies installed with the SDK.** Installing `@cursor/sdk` no longer adds `@connectrpc/connect-node` or `undici` 5.x to your project's dependency tree, so installs are smaller and you no longer get version conflicts or audit warnings from those packages.

## 1.0.32

Released Sep 22, 2026

* **Steer an agent while it waits on background subagents.** `run.steer(text)` used to resolve `revert_to_followup` when the agent had ended its turn to wait on background subagents, so your message waited until that work finished. Now the steer runs right away as the next turn, and background results still arrive afterward. TypeScript local runs only.
* **Know when a step has finished requesting tools.** `onDelta` now receives a `tool-requests-listed` update with a `callCount` once the model finishes listing its tool calls for a step, while those tools may still be running. Use it to tell when every tool call in a step has started, for example to group or batch a step's tool calls in your UI.
* **Fixes to cloud agent creation.** For cloud agents, the first `send()`, which creates the agent on the server, no longer fails with an id conflict when the SDK generated the agent id: it retries with a fresh id, or continues with the agent if its own earlier create already succeeded. SDK-generated agent and run ids also no longer repeat when a process is restored from the same snapshot more than once. Ids you pin yourself still report the conflict.
* **The bridge ignores your project's `.env` and `bunfig.toml`.** The standalone `cursor-sdk-bridge` executables no longer load `.env` or `bunfig.toml` from the working directory, which is usually your project when the SDK starts the bridge. Files in a checkout can no longer change the bridge's endpoints, tokens, or preloaded code.

## 1.0.31

Released Sep 3, 2026

* **Background subagents report back.** When the agent runs a subagent in the background, its result now returns to the parent as a follow-up turn on the same run instead of being dropped when the parent turn ends. `run.stream()` keeps yielding through those turns and `run.wait()` resolves after them. Local agents, in TypeScript and Python.
* **Annotate custom tools.** `annotations` on a `local.customTools` entry passes MCP tool annotations (`title`, `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`) through to the model. They are descriptive hints only; the SDK does not enforce them. TypeScript only.

## 1.0.30

Released Aug 26, 2026

* **Long-running local agents keep their credentials fresh.** Local runs in TypeScript and Python refresh the short-lived access token before it expires, so agents that run for more than an hour no longer fail with authentication errors. Cloud runs are unaffected.

## 1.0.29

Released Aug 26, 2026

* **Output schemas on custom tools.** `outputSchema` in TypeScript and `output_schema` in Python declare a JSON Schema for a custom tool's structured result, advertised to the model as the tool's MCP output schema. Results are not validated against it. Local agents only.

## 1.0.28

Released Aug 13, 2026

* **Ship the SDK as a single file.** Under Bun, `@cursor/sdk` now resolves to a flat single-file bundle, so `bun build --compile` works with no import change and no more `Cannot find module './986.js'`. `@cursor/sdk/bundled` and `@cursor/sdk/bundled/sqlite` expose the same build as explicit entries for other single-file bundlers such as esbuild. TypeScript only.

## 1.0.27

Released Aug 6, 2026

* **Restrict the agent's toolset.** `tools` allowlists the built-in tools offered to the model (`[]` means text-only), and `disallowedTools` removes tools while keeping the rest. Both take public names like `"read"` or capability groups like `"shell"` and `"mcp"`, in TypeScript and Python (`tools`, `disallowed_tools`). Local agents only for now, and not persisted across `resume`.
* **Log in from the browser in TypeScript.** `Cursor.auth.login()` opens a browser login, mints an API key, and stores it in `~/.cursor/sdk/auth.json`; `Cursor.auth.status()` and `Cursor.auth.logout()` round it out. After login, `Agent.create()` and the `Cursor.*` reads work without `apiKey` or `CURSOR_API_KEY`.
* **Usage and cost for local agents.** `agent.getUsage()` in TypeScript and `agent.get_usage()` in Python now work for local agents too, returning a per-turn breakdown. Pass a `runId` from a previous result to narrow to one turn.
* **Open PRs as the Cursor GitHub App.** `cloud.openAsCursorGithubApp` in TypeScript and `open_as_cursor_github_app` in Python control PR authorship. Service-account keys default to the app; user keys default to the key's owner.
* **Multi-root local workspaces.** Pass `local.dirs` to load rules, skills, and project context from several folders; `cwd` stays the single primary working directory. Replaces the `cwd` array form, which only ever used the first entry.
* **Clearer Python errors.** Failures that previously surfaced as a bare "internal error" now carry the underlying message and code.
* **Admins: Admin command denylists apply to local runs.** Shell commands matching your team's admin denylist are rejected with a policy message before they execute, including on paths that skip approval prompts.

## 1.0.26

Released Jul 28, 2026

* **Warm up a local workspace before the first send.** `platform.prewarmLocalWorkspace(options)` resolves rules, skills, MCP servers, and ignore files ahead of time, so the first `send()` against that workspace starts immediately. It returns a release function to call on shutdown.
* **Control how long workspace scans stay cached.** `configureCursorSdk({ local: { workspaceScanCacheTtlMs } })` sets the cache lifetime for workspace scans, and the `CURSOR_RIPWALK_CACHE_TTL_MS` environment variable sets the same value for hosted deployments. Long-lived servers on stable checkouts can now skip repeated re-scans.
* **Custom tools run without approval prompts.** Host-defined tools passed via `customTools` no longer fail with an interactive-approval error on sandboxed or auto-review local runs. Deny rules and sandbox limits still apply.
* **Signed macOS binaries.** The `@cursor/sdk` macOS platform packages now ship code-signed binaries, so Gatekeeper and endpoint security tools no longer block them.
* **Cleaner Python exception hierarchy.** `PermissionDeniedError`, `BadRequestError`, and `InternalServerError` now inherit directly from `CursorSDKError` instead of `AuthenticationError`, `ConfigurationError`, and `NetworkError`, so `except` blocks catch what their names say.
* **Fixed intermittent startup failures in Python.** Roughly 1 in 64 agent launches failed before reaching the first send. Launches are now reliable.

## 1.0.25

Released Jul 23, 2026

* **Billed usage and cost on demand.** `agent.getUsage()` in TypeScript and `agent.get_usage()` in Python return token usage, billed cost, and a per-run breakdown for cloud agents, and `Agent.getUsage(agentId)` works without a handle. Cost is server-derived, includes discounts, and settles shortly after a run ends. Cloud-only for now; local runs throw a typed configuration error.

## 1.0.24

Released Jul 14, 2026

* **TypeScript and Python now release together.** Starting with 1.0.24, `@cursor/sdk` on npm and `cursor-sdk` on PyPI ship from the same release and share a version number. Python releases no longer trail TypeScript.
* **More reliable long-running streams.** Streaming responses on heavy runs no longer drop mid-stream, which previously surfaced as network errors in Python clients on long turns.

## 1.0.23

Released Jul 3, 2026

* **Per-send environment variables for cloud runs.** Pass `send(prompt, { cloud: { envVars } })` to scope env vars to a single run, including the first send that creates the agent. `Agent.create({ cloud: { envVars } })` still sets agent-scoped defaults.
* **Error details on failed runs.** Local and cloud runs that fail now expose a structured error with `message` and `code` fields, so you can tell what went wrong without parsing logs. `run.wait()` behaves the same as before.
* **Token usage in Python.** Run streams emit typed `usage` messages with per-turn token counts, and cumulative totals are available on `run.usage` and `RunResult.usage`, matching TypeScript from 1.0.22.
* **Sturdier local run history.** Run history on disk now survives interrupted writes, fixing a class of failures where a crashed process left runs that could not be resumed.
* **Fixed streaming stalls on Bun.** Run streams under Bun no longer stall on long responses.

## 1.0.22

Released Jun 25, 2026

* **Token usage on every run.** Local runs emit per-turn `usage` events on `run.stream()` and cumulative totals on `run.wait()`. Cloud runs surface the same usage on their stream and `wait()` results, and totals persist for detached local handles so a process that reattaches still gets them.

## 1.0.21

Released Jun 24, 2026

* **Run agents under Bun.** `agent.send()` now works under Bun with the same behavior as Node. This also fixes fresh Node installs that could miss a required dependency.
* **Friendlier runtime names in Python.** List APIs and `get_run` accept `runtime="cloud"`, `"local"`, and `"auto"`, matching the documented values.

## 1.0.20

Released Jun 23, 2026

* **The SDK imports cleanly under Bun.** Importing `@cursor/sdk` no longer crashes under Bun. Running agents under Bun follows in 1.0.21.
