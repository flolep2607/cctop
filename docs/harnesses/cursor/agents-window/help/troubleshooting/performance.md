#### Troubleshooting

# Performance

If Grok Build is running slowly or using too many resources, try these fixes.

## How do I reduce high CPU or memory usage?

High usage typically stems from extensions or settings issues.

* Disable extensions you don't need. Run `cursor --disable-extensions` to test, then re-enable one at a time to find the cause.
* Add large generated folders to `.cursorignore` (e.g., `dist/`, `build/`, `.next/`)

## How do I reduce editor input delay?

Disable extensions one at a time to identify the cause. You can also run `cursor --disable-extensions` from the command line to test without any extensions.

## Related

* [Ignore files](/build/agents-window/help/customization/ignore-files)
* [Installation and startup](/build/agents-window/help/troubleshooting/install-issues)
