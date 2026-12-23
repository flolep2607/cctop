#### Agent

# Canvases

Canvases let Grok Build create interactive artifacts that render next to the chat. Instead of scrolling through a long markdown table or code block, you get a standalone view, laid out with sections, stats, and tables, that you can reopen, edit, and iterate on.

Ask agents for a dashboard, analysis, audit, or report, and Grok Build opens the result in a canvas when that is a better fit. [Cloud agents](/build/agents-window/cloud-agent) can also build canvases as part of their work.

## How it works

1. Grok Build decides that your task benefits from a visual or interactive view, or you ask for one directly.
2. Grok Build builds the canvas and inserts a reference to it in your chat.
3. You review the rendered view, switch to the source to tweak it, or ask Grok Build to change it.
4. Grok Build saves the canvas so you can reopen and rerun it later with fresh data.

Each canvas appears in your workspace's canvas list, so you can jump back to past ones without rerunning them.

## Opening a canvas

* **From Grok Build**: when Grok Build creates a canvas, a card appears at the end of the response. Click it to open.
* **Command Palette**: run **Open Canvas** from the palette, listed under View.
* **Agents Window**: open a canvas tab directly from the new tab menu in the [Agents Window](/build/agents-window/agent/agents-window).

## Sharing canvases

Sharing a canvas gives teammates a link to a live snapshot of the view: same layout, charts, and tables, without rerunning the agent or digging through chat history. Use **Publish** from the canvas toolbar to publish or refresh a share, then copy the link from the toolbar and send it to the teammates who need it. Anyone on your team can open the link in the browser with read-only access.

The **Shared Canvases** page on the [dashboard](https://grok.com/dashboard/shared-resources) lists the canvases you published yourself, so you can reopen, copy, or delete your own shares. It does not list canvases published by teammates. To open a teammate's canvas, ask them for its share link.

Shared canvases are available on paid plans (Premium and higher, Teams, Enterprise, and legacy Pro, Pro+, and Ultra). Free accounts cannot create shares. Because only members of your team can open a share, you need to be on a team; members on an individual paid plan who also belong to a team can share too. Sharing also requires a privacy mode that allows data storage (Legacy Privacy Mode blocks it).

Team admins can turn shared canvases off for the organization from [team settings](https://grok.com/dashboard/workspace-settings?section=sharing) under **Shared Canvases**.

## Iterating on a canvas

Canvases are designed to be easy to refine.

* If the layout isn't right, tell Grok Build what to change instead of editing by hand.
* If the numbers look stale or off, ask Grok Build to rerun the underlying query or show its work.
* For larger reworks, revert and prompt Grok Build again with more details. This is usually faster than nudging through small follow-ups.
* For small tweaks, you can also manually edit the source code.

## Packaging in skills

Common canvas workflows can be packaged as [skills](/build/agents-window/skills) so Grok Build produces a consistent layout every time you ask.

A canvas skill typically includes:

* **A trigger description** so Grok Build knows when to reach for it, like "quarterly revenue report" or "dependency audit".
* **Layout instructions** that define the sections, stats, and tables the canvas should contain.
* **Data sources and queries** Grok Build should run to populate the view, such as a SQL query, API call, or shell command.
* **Formatting rules** like units, date ranges, or sort order.

Once the skill is in place, a short prompt is enough to regenerate the canvas with fresh data, and every teammate using the skill gets the same output shape.

## Related

* [Agents Window](/build/agents-window/agent/agents-window)
* [Skills](/build/agents-window/skills)
* [Prompting](/build/agents-window/agent/prompting)
