#### Features

# Remote control

Remote Control lets you start, follow, and answer sessions on your computer from the Grok Build app on iOS or Android. The session stays on the computer, so commands, file edits, and tests still run there. Grok Build on one computer can't control another computer.

Remote Control requires [Grok Build 2.0](/build/whats-new) or later, and the device signs in to the same account. The computer stays reachable while Grok is running on it: in the TUI, or in an editor or app that runs [`grok agent stdio`](/build/cli/headless-scripting#acp). A `grok -p` run doesn't count. Closing Grok doesn't turn Remote Control off: devices can't reach the computer while no Grok runs there, and it reconnects the next time Grok starts. To stop access, [pause or remove the computer](#pausing-and-removing).

## Turning it on

Open a session and run `/remote`. Press `Enter` on the **Remote Control** row and wait for it to read `Connected`. Remote Control stays on after you close the panel.

The **Computer name** row holds the name your devices see; press `Enter` on it to change it. The **Target** row shows the computer's id, and there's nothing to do on it.

`/remote` needs an open session in the full-screen view, so it doesn't open from the [dashboard](/build/features/dashboard) or the welcome screen. In minimal mode, run `/fullscreen` first.

## Pairing a device

A device can control the computer only after you approve it there once: both screens show a short code, and you approve when the codes match. Approve only a request you started yourself.

\[Figure: The Remote Control panel: Remote Control is Connected on the computer studio-mac, a tablet is asking to pair with a code, and a phone is paired]

Pairing starts in the app, not in `/remote`: while Remote Control is on and no device is paired, the panel reads `No device is paired or asking to pair` and `Pair from Grok Build on your phone`. When the Grok Build app on your phone asks to pair, the TUI tells you. Run `/remote`, select the device tagged `asking` under **Controlling this computer**, compare its code with the one in the app, and press `Enter` to approve or `x` to reject.

## Checking the connection

Nothing outside the panel shows whether Remote Control is on, so run `/remote` to check. The **Remote Control** row reads `Connected` when devices can reach this computer. Once it's on, its other states are:

| State | What it means | What to press |
| ----- | ------------- | ------------- |
| `Connecting…` | Grok is connecting, or trying again after a failure | Wait. If it stays, read **Last failure** |
| `Offline` | The connection stopped. A **Last failure** row says why | `Enter` when the bottom bar shows `Enter reconnect` |
| `Paused` | Turned on, but not accepting devices | `Enter` to resume |
| `Pausing…` | You paused, and another Grok window is still letting go of the connection | Wait |
| `On in another Grok window` | Another Grok window or editor on this computer holds the connection | `t` to move it here |
| `Taking over from another Grok window…` | You pressed `t`, and the other window hasn't let go yet | Wait |
| `Another Grok window took over` | This window held the connection until another one took it | `t` to take it back |

## What a device can do

A paired device can:

* Read the sessions in folders the computer has already opened, and start new ones there.
* Send a message with up to 8 images, with text and images together under 1 MiB, and choose its model from the ones the computer allows.
* Add a message to a running turn, stop a turn, or cancel a queued message.
* Answer or skip a question, and allow a tool call once or reject it.

A paired device can't open a folder the computer has never opened or add an always-allow rule. It can decline an MCP form, a plan, or a sign-in prompt, but it can't accept one.

A device's turn runs in the mode the TUI shows for that session, and tool calls still go through the computer's [permissions](/build/features/permissions) and [sandbox](/build/features/sandbox).

## Pausing and removing

| To | In `/remote`, press | Effect |
| -- | ------------------- | ------ |
| Pause | `Enter` on **Remote Control**, or `p` when the bottom bar shows `Enter reconnect` | Paired devices stay paired. Only the account that turned Remote Control on can resume |
| Remove one device | `x` on the device | Removed at once. It must pair again |
| Remove this computer | `x`, then `Enter`, on **Remote Control** | Every device must pair again |

To cut access right away, pause or remove the computer. To turn Remote Control off, set `remote_control = false` under `[features]` in `~/.grok/config.toml` and restart every Grok on this computer, including an editor that uses Grok. `GROK_REMOTE_CONTROL=0` turns it off only for the Grok you start with it.

## Troubleshooting

`/remote` lists the devices that control this computer and no other computer. Earlier builds also listed **Computers you control**, with keys to request access to another computer and connect to it. That list is gone, because Grok Build on a computer can't control another computer. To work on another computer, pair the Grok Build app on your phone with it, or run Grok on that computer.

If `/remote` isn't in the slash menu, run `grok --version`. Before 2.0 the command doesn't exist. On 2.0 or later, type `/remote` and press `Enter`; the reply says why it's off.

For `the relay needs a signed-in login, not an API key`, sign in with `/login`. **Can't resume** or **Can't take over** means another account turned Remote Control on; sign in as that account. A **Last failure** that reads `<organization> forbids Remote Control`, or a **Failed** row that reads `remote control is denied by policy`, means that organization doesn't allow it. Trying again fails the same way, so ask one of its administrators to allow Remote Control.
