# Artifacts

Available on: Antigravity App, Antigravity Mobile, Antigravity CLI, Web, IDE extensions (VS Code, Visual Studio, Eclipse), Antigravity IDE

An **artifact** is a structured deliverable created by the agent to accomplish its task and communicate its progress and thinking to you. Artifacts include rich Markdown plans (implementation plans), code diffs, architecture diagrams, images, and browser recordings.

As agents become more autonomous and execute complex tasks over longer periods, artifacts enable asynchronous collaboration. You don’t need to carefully monitor every individual tool call or step synchronously; instead, you review high-level deliverables at key milestones.

## Reviewing artifacts across surfaces

Artifacts are primarily generated during the agent’s **Planning mode** and are accessible across the Antigravity App, Antigravity Mobile, and Antigravity CLI.

### Antigravity App

The desktop app features a visual sidebar and review pane specifically optimized for displaying, organizing, and managing rich artifacts:

*   **Plans, diffs, and media**: Inspect interactive plans, review visual code diffs, read PDFs in the built-in viewer, and play back audio, video, and browser recordings (up to 200 MB per streamed file) directly in the side panel.
*   **Export as PDF**: On rendered Markdown artifacts, open the overflow menu in the artifact header and choose **Export as PDF** to save or print a formatted copy.
*   **Interactive HTML**: Open interactive widgets that the agent builds, for example with [`/generative_ui`](/docs/commands/generative-ui), and use them in the side panel. Press Cmd + F (macOS) or Ctrl + F (Windows and Linux) to search inside the view, or select text to choose **Comment** or **Add to Chat**.
*   **Refresh from disk**: Click **Refresh** in the artifact header to reload the latest contents after external edits.

### Antigravity Mobile

Antigravity Mobile renders deliverables natively on Android, iOS, and iPadOS so you can verify progress on the go:

*   **Rich viewers**: Inspect Markdown plans, syntax-highlighted code blocks, LaTeX math, carousels, interactive HTML embeds, inline PDFs (Jetpack PDF on Android; PDFKit on iOS), inline video playback, zoomable images, and **Review Changes** unified diffs—then export via native **Save** or **Share**.
*   **Foldable, tablet, iPhone Duo, and iPad split view**: Open artifacts and code diffs in a persistent right-hand inspector alongside your conversation on unfolded Android foldables, Android tablets, unfolded iPhone Duo, and iPad.
*   **Inline artifact comments and Quote**: Select passages in Markdown artifacts to add inline **Comments** (queued into a review or sent immediately), or select text in an agent response and tap **Quote** to stage the passage above the composer. (For inline diff line comments, open the synced conversation in the desktop Antigravity App.)

### Antigravity CLI

In the terminal interface, run `/artifacts` to browse and review artifacts in a keyboard-driven panel:

*   **Workflow**: When the agent generates or modifies files that require your approval, a notification appears in your terminal status bar.
*   **Heading outline**: While viewing a Markdown artifact, press t to open the heading outline overlay and jump directly to a section.
*   **Rich Markdown and diagrams**: The viewer renders Markdown alert callouts, flattens carousel blocks into labeled slides, and displays inline Mermaid diagrams as images in terminals that support the Kitty graphics protocol (such as Kitty and Ghostty).

## Interactive steering and feedback

Feedback is a core mechanism of the artifact workflow. Depending on your configuration, the agent pauses at intermediate milestones and requests review on its plans or code edits before executing them:

*   **Steering the agent**: If an artifact (such as an implementation plan) doesn’t align with your goal, you can provide inline text feedback to steer the agent’s thinking in the proper direction before it modifies any local files.
*   **Granular control**: This approval loop ensures that you remain in the driver’s seat, allowing the agent to operate with high autonomy while maintaining strict human-in-the-loop validation.