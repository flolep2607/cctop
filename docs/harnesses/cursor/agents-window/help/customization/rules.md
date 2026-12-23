#### Customization

# How do I write rules for agent?

Rules give Agent persistent instructions for your project. They help Agent follow your coding style, patterns, and workflows every time, without you repeating yourself in chat.

## What is a rule?

A rule is a persistent set of instructions Agent follows while working in your project. You can scope rules globally, per project, or to specific files.

## How do I create a project rule?

Project rules live in your codebase and are version-controlled. Your whole team benefits when you check them into git.

1. Open the command palette with `Cmd+Shift+P` / `Ctrl+Shift+P`, then type "Open Rules" and select it. Customize opens on Rules.
2. Click **New** next to your project
3. Give your rule a name in lowercase letters, numbers, and hyphens (e.g., `react-patterns`). Grok Build creates `.cursor/rules/react-patterns.mdc` and opens it.
4. Write your instructions in markdown. For example:
   ```text
   - Use TypeScript for all new files
   - Prefer functional components in React
   - Use snake_case for database columns
   ```
5. Choose when the rule applies from the type dropdown:
   * **Always Apply**: included in every conversation
   * **Apply Intelligently**: Agent decides when it's relevant
   * **Apply to Specific Files**: only applies for files matching a pattern (e.g., `*.tsx`)
   * **Apply Manually**: only used when you @mention it in chat
6. Save the file. It's stored in `.cursor/rules/` in your project.

## How do I set up user rules?

User rules are global preferences that apply across all your projects. They sync with your Grok Build account across devices.

1. Open **Customize** in the sidebar
2. Click **Rules**
3. Add your preferences. For example: "Reply in a concise style. Avoid unnecessary repetition."

## How do I use AGENTS.md?

Create an `AGENTS.md` file in your project root. Write instructions in plain markdown. Grok Build picks it up automatically.

```text
# Project instructions

- Use TypeScript for all new files
- Follow the repository pattern for data access
- Keep components under 200 lines
```

For more control over when rules apply, use project rules in `.cursor/rules/` instead.

## What are good practices for writing rules?

* Keep rules under 500 lines. Split large rules into smaller, focused files.
* Include concrete examples, or point Agent at reference files by path (for example `@service-template.ts`). Agent reads the file when it needs it; the contents aren't inlined, so put anything that must always be in context in the rule body.
* Start small. Add rules when you notice Agent making the same mistake more than once.
* Check rules into git so your teammates benefit too.

## How do I organize rule files?

Keep all rules in a flat `.cursor/rules/` directory. Grok Build discovers rules by scanning this folder, so nested subfolders work but a flat structure is simpler and easier to manage. Name files descriptively (e.g., `react-patterns.mdc`, `api-validation.mdc`).

For large projects, split rules into focused files instead of one long rule. Each file should cover a single concern, such as styling conventions, testing patterns, or API guidelines.

## Where are rules stored?

* **Project rules** are stored in `.cursor/rules/` inside your project folder. They're version-controlled with git.
* **User rules** in Grok Build Settings are stored on your Grok Build account. They apply across all your projects and sync when you sign in on another machine.
* **User rule files** in `~/.cursor/rules` (Windows: `%USERPROFILE%\.cursor\rules`) stay on the machine and do not sync.
* **Team rules** are stored on Grok Build's servers and managed from the team dashboard. They sync automatically to all team members. Team rules support glob patterns, so you can scope a rule to specific file types (e.g., `**/*.py`).

User rules and team rules are not included in profile exports. Signing in on a new machine syncs your account user rules.

## How do team rules work?

Team and [Enterprise](/build/agents-window/enterprise) plans can create and enforce rules across the entire organization from the [Grok Dashboard](https://grok.com/dashboard/rules).

* **Enforced rules** are required for all members and can't be turned off in their settings.
* **Optional rules** are enabled by default but members can disable them in **Customize** > **Rules**.
* Team rules support glob patterns (e.g., `**/*.py`) to scope a rule to specific file types.
* When rules conflict, precedence is: Team Rules > Project Rules > User Rules.

Team rules are free-form text. They don't use the folder structure of project rules, and they sync automatically to all members.

## How do I migrate from .cursorrules?

The `.cursorrules` file in your project root is legacy and will be deprecated. To migrate:

1. Create a new rule: run "Open Rules" from the command palette, then click **New** next to your project
2. Copy your `.cursorrules` content into the new rule file
3. Set the rule type to **Always Apply** (this matches the old behavior)
4. Delete the `.cursorrules` file from your project root

## How does CLAUDE.md work in Grok Build?

Grok Build reads `CLAUDE.md` files the same way it reads `AGENTS.md`. Place a `CLAUDE.md` file in your project root and Grok Build picks it up automatically.

`CLAUDE.md` files are always applied to every conversation, regardless of any `alwaysApply` frontmatter setting. This ensures compatibility with projects that also use Claude Code. If you need conditional rules, use project rules in `.cursor/rules/` instead.

## How do rules with the same name in different folders work?

Grok Build identifies rules by their full file path, not their name alone. Two rules with the same filename in different folders both apply if their conditions match. There are no conflicts or overrides based on filename.

## What if a rule doesn't seem to apply?

Check the rule type. For `Apply Intelligently`, make sure you've added a description so Agent knows when it's relevant. For `Apply to Specific Files`, verify the file pattern matches the files you're working with.

Rules only apply to Agent (Chat). They do not apply to Tab completion or [Bugbot](/build/agents-window/bugbot#rules) PR reviews.

## Related

* [Rules reference](/build/agents-window/rules)
* [Skills](/build/agents-window/help/customization/skills)
* [Ignore files](/build/agents-window/help/customization/ignore-files)
