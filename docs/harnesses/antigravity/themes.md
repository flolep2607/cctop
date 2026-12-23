# Custom themes

Available on: Antigravity App, Antigravity CLI

Customize the colors, syntax highlighting, and visual style of Google Antigravity. Use theme plugins in Antigravity App to package color palettes and optional wallpapers, or import community terminal themes and author native JSON color schemes in Antigravity CLI.

## Antigravity App

Antigravity App (`v2.42.0+`) loads custom UI themes from enabled global [plugins](/docs/plugins) under `~/.gemini/config/plugins/`. A theme plugin can bundle light and dark color palettes, Prism syntax highlighting overrides, and optional wallpapers for the Home and Chat views.

Availability

Custom theme plugins require **Antigravity App** `v2.42.0+` (local desktop app; not yet supported in Antigravity Web).

![An active coding conversation in Antigravity App styled with the Kyoto Midnight Rain custom theme plugin, showing glowing amber lanterns and sakura blossoms framing the chat column, custom syntax highlighting in the TypeScript code block, warm amber accents, and Gemini 4 Neon in the composer](/assets/image/docs/themes/themes-app-active-chat.png)

### Create with `/theme`

Invoke `/theme` in chat to have the agent scaffold, preview, and package a custom theme plugin for you. Tell the agent the mood, palette, light or dark mode, and whether you want Home or Chat wallpapers.

After the agent writes or updates the plugin files, Antigravity refreshes the plugin automatically without switching your active theme:

1.  Click the plugin link the agent returns in chat (or open the plugin under **Plugins > Installed**) and click **Apply** on the theme card under **Themes**:
    
    ![The Ocean Dusk theme plugin detail page in Antigravity App showing the Themes section, Open Appearance button, color swatch preview, and Apply button](/assets/image/docs/themes/themes-app-plugin-card.png)
    
2.  Switch presets or revert to `Default` anytime under **Settings > Appearance > Preset**:
    
    ![Settings > Appearance in Antigravity App with the Dark Theme Preset menu open, showing built-in presets alongside the enabled Ocean Dusk plugin theme](/assets/image/docs/themes/themes-app-settings-preset.png)
    

### Example prompts

Try one of these starter prompts in Antigravity App chat to combine custom palettes, syntax highlighting, and CSS-animated SVG wallpapers in a single plugin:

#### Kyoto midnight rain

Moody rainy-night shrine palette with animated falling rain, flickering amber lanterns, and drifting sakura petals:

```prompt
/theme Create a cozy rainy-night dark theme inspired by midnight Kyoto shrines, with warm amber lantern accents, soft sakura highlights, and a CSS-animated SVG wallpaper of falling rain, puddle ripples, flickering lanterns, and drifting petals for Home and Chat while keeping the reading column clear.
```

Antigravity App Home view styled with the Kyoto Midnight Rain theme plugin, pairing a dark shrine palette and amber accents with a CSS-animated SVG wallpaper of midnight rain, glowing lanterns, and drifting sakura petals.

#### Abyssal biolume

Deep-sea dark palette with bioluminescent swimming jellyfish, caustic light rays, and marine snow:

```prompt
/theme Design a deep-sea bioluminescent dark theme with aqua, coral-pink, and violet accents and a CSS-animated SVG wallpaper of glowing swimming jellyfish, swaying caustic rays, and drifting marine snow for Home and Chat, keeping the reading column clear and legible.
```

Antigravity App Home view styled with the Abyssal Biolume theme plugin, featuring a deep-sea dark palette and a CSS-animated SVG wallpaper with bioluminescent swimming jellyfish and caustic light rays.

#### Sunken dragon

Dark Monokai-inspired palette with an animated fire-breathing dragon and sunken castle:

```prompt
/theme Create a dark Monokai-inspired theme with a CSS-animated fire-breathing dragon perched atop a sunken gothic castle for the Home and Chat backgrounds, keeping the center chat column legible while the flames and embers animate around the edges.
```

Antigravity App Home view styled with the Sunken Dragon theme plugin, combining a dark Monokai palette with a CSS-animated fire-breathing dragon and sunken castle SVG wallpaper.

#### Floating greenhouse

Paired light and dark theme with 16-bit animated SVG wallpapers:

```prompt
/theme Create a paired Light and Dark theme plugin inspired by a 16-bit floating greenhouse ("Daylight" and "Starlight") with CSS-animated SVG wallpapers for Home and Chat (drifting clouds by day, fireflies by night, honoring prefers-reduced-motion), crisp syntax highlighting, and WCAG AA contrast.
```

![Antigravity App Home view styled with the Floating Greenhouse Light theme generated from the example prompt, showing a 16-bit pixel-art greenhouse and drifting clouds fading into a soft sage background behind the frosted greeting pill](/assets/image/docs/themes/themes-app-greenhouse.png)

### Edit or share theme plugins

Themes created with `/theme` are saved as standard global plugins under `~/.gemini/config/plugins/<plugin-dir>/`, with JSONC theme definitions in `themes/<id>.json` and any bundled SVG, WebP, PNG, or JPEG wallpapers in `assets/`.

*   Ask `/theme` to adjust colors, syntax highlighting, contrast, or wallpapers at any time, or edit the generated files directly—Antigravity reloads plugin updates automatically.
*   To package and distribute a theme plugin to teammates, see [Build plugins](/docs/build-plugins).

## Antigravity CLI

Customize the colors in Antigravity CLI (`v1.6.1+`) with built-in schemes, adaptive light and dark mode, or your own theme files. You can import community themes directly from GitHub or a local file, or author a native JSON theme with fine-grained UI and syntax color overrides.

Availability

Custom color schemes and `/theme import`, `/theme new`, and `/theme delete` require **Antigravity CLI** `v1.6.1+`.

![An interactive Antigravity CLI session styled with the custom Catppuccin Mocha theme, showing the painted background, blue user prompt, peach tool call indicator, syntax-highlighted Go code block, and framed prompt box](/assets/image/docs/themes/themes-cli-active.png)

### Theme directory

Store one file per custom color scheme in:

```text
~/.gemini/antigravity-cli/themes/
```

Interactive CLI sessions scan this directory at startup and watch it automatically for additions, edits, renames, and removals, so dropping or editing a file in `~/.gemini/antigravity-cli/themes/` updates your session without restarting. Your active choice is saved by name in `~/.gemini/antigravity-cli/settings.json` (`colorScheme`, `lightColorScheme`, and `darkColorScheme`).

### Manage themes with `/theme`

Run `/theme` inside the CLI to open the interactive **Color Scheme** picker with a live preview of each scheme:

![The Antigravity CLI /theme Color Scheme picker showing built-in schemes, a custom Catppuccin Mocha theme highlighted, + New custom theme..., and the live syntax and diff color preview](/assets/image/docs/themes/themes-cli-picker.png)

From the picker, you can:

*   Switch between built-in schemes, `adaptive` mode, and your custom themes.
*   Select **\+ New custom theme…** to import a theme from a GitHub URL or local file, or create a starter theme file in your configured editor (`$EDITOR`).
*   Press d or Delete on a custom scheme to remove its file from `~/.gemini/antigravity-cli/themes/`.

You can also run `/theme` subcommands directly from the prompt box. Typing `/theme` shows an inline hint (`[scheme|import|new|delete]`) with Tab completion for subcommands and loaded scheme names:

| Command | Alias | Description |
| --- | --- | --- |
| `/theme` | — | Open the interactive **Color Scheme** picker with live preview. |
| `/theme <name>` | — | Switch directly to any built-in or custom color scheme by name. |
| `/theme import <path-or-github-url>` | `add` | Import a theme from a local file path or GitHub file URL into `~/.gemini/antigravity-cli/themes/` and activate it. |
| `/theme new <name>` | — | Scaffold a starter native JSON theme file in `~/.gemini/antigravity-cli/themes/` and open it in `$EDITOR`. |
| `/theme delete <name>` | `remove`, `rm` | Delete a custom color scheme file and fall back to defaults if it was active. |

### Import a theme

Antigravity CLI auto-detects standard terminal theme formats, so you can import upstream community themes without converting them by hand.

#### Supported formats

| Format | File extensions | Common GitHub sources |
| --- | --- | --- |
| **Base16 and Base24 YAML** | `.yaml`, `.yml` | `tinted-theming/schemes` (Solarized, Tokyo Night, Catppuccin, Gruvbox, Nord, Dracula, Rosé Pine) |
| **Ghostty** | Extensionless, `.ghostty`, `.conf` | `folke/tokyonight.nvim/extras/ghostty`, `mbadolato/iTerm2-Color-Schemes/ghostty` |
| **Windows Terminal JSON** | `.json` | `mbadolato/iTerm2-Color-Schemes/windowsterminal` |
| **iTerm2** | `.itermcolors` | `mbadolato/iTerm2-Color-Schemes/schemes` |
| **Native Antigravity JSON** | `.json` | Created with `/theme new` or `/theme import` |

#### Using `/theme import`

To import a theme interactively, run `/theme`, select **\+ New custom theme…**, choose **Import from local file or GitHub URL**, and paste a file path or GitHub link:

![The New custom theme submenu in Antigravity CLI /theme with options to import from a local file or GitHub URL or create a new theme in your editor](/assets/image/docs/themes/themes-cli-new-custom.png)

To import directly from the prompt box, run `/theme import` (or `/theme add`):

```text
/theme import https://github.com/tinted-theming/schemes/blob/spec-0.11/base16/catppuccin-mocha.yaml
/theme import ~/Downloads/tokyonight_night.ghostty
```

Remote imports follow these rules:

*   `github.com/.../blob/...` and `github.com/.../raw/...` links are rewritten automatically to `raw.githubusercontent.com`.
*   Direct `raw.githubusercontent.com/...` and `gist.githubusercontent.com/...` URLs are also accepted.
*   Only `https://` URLs on GitHub hosts are allowed, with a 256 KiB file size limit and a 10-second timeout.

`/theme import` converts the source into a self-contained native JSON file in `~/.gemini/antigravity-cli/themes/` and activates it immediately. If you want to keep a sparse `"base"` override file intact rather than expanding it, place the file directly in `~/.gemini/antigravity-cli/themes/` (or create it with `/theme new`)—interactive sessions watch the directory and reload changes automatically.

### Example themes

Import popular community schemes in one command and optionally set `"paintScreen": true` in the saved JSON file to paint your terminal background with the scheme’s `bg` color:

#### Rosé pine

Muted plum and rose dark palette with foam accents:

```text
/theme import https://github.com/tinted-theming/schemes/blob/spec-0.11/base16/rose-pine.yaml
```

![An interactive Antigravity CLI session styled with the Rosé Pine dark theme, showing the deep plum background, rose user prompt, gold tool indicator, foam file link, and syntax-highlighted Go code](/assets/image/docs/themes/themes-cli-rose-pine.png)

#### Gruvbox light

Warm retro light palette with teal and ochre accents:

```text
/theme import https://github.com/tinted-theming/schemes/blob/spec-0.11/base16/gruvbox-light-medium.yaml
```

![An interactive Antigravity CLI session styled with the Gruvbox Light theme, showing the warm cream background, teal user prompt, ochre tool indicator, and light-mode Go syntax highlighting](/assets/image/docs/themes/themes-cli-gruvbox-light.png)

### Generate a theme with the agent

You can also ask the agent directly in Antigravity CLI chat to design and write a custom native JSON theme file into `~/.gemini/antigravity-cli/themes/`. Because interactive sessions watch the themes directory, the new theme appears in `/theme` immediately:

```text
Create a custom dark CLI theme called "Amber Dusk" in ~/.gemini/antigravity-cli/themes/amber-dusk.json with a deep warm charcoal background, amber accents, teal links, and paintScreen enabled.
```

Generating the Amber Dusk custom color scheme in Antigravity CLI with Gemini 4 Neon and activating it live from the /theme Color Scheme picker.

### Create a theme file

To build a custom color scheme from scratch or tweak a built-in scheme, run:

```text
/theme new "My Tokyo Night"
```

This scaffolds a starter JSON file in `~/.gemini/antigravity-cli/themes/` and opens it in your configured editor (`editor` in `settings.json`, which defaults to `$EDITOR`). You can also create a `.json` file directly in `~/.gemini/antigravity-cli/themes/`.

#### Native JSON format

Native JSON gives you full control over individual UI color roles, syntax highlighting tokens, `base` inheritance, and terminal screen painting:

```json
{
  "name": "My Tokyo Night",
  "base": "tokyo night",
  "paintScreen": false,
  "colors": {
    "accent": "#ff79c6",
    "userFg": "#7aa2f7",
    "addBg": "#1c2d26"
  },
  "code": {
    "comment": "#6272a4"
  }
}
```

##### Top-level properties

| Key | Type | Description |
| --- | --- | --- |
| **`name`** | string | Display name shown in `/theme` and saved in `settings.json`. Defaults to the filename if omitted. |
| **`base`** | string | Optional built-in scheme to inherit from: `dark`, `light`, `solarized dark`, `solarized light`, `tokyo night`, `colorblind-friendly dark`, `colorblind-friendly light`, or `terminal`. |
| **`light`** | boolean | Optional light or dark polarity used by `adaptive` mode. When omitted, the CLI infers polarity from `base` or the relative luminance of `bg`. |
| **`paintScreen`** | boolean | Optional (default `false`). When `true`, sets your terminal’s default background, foreground, and cursor colors using OSC 10, 11, and 12 while the scheme is active. |
| **`cursor`** | string | Optional terminal cursor color used when `paintScreen` is `true` (defaults to `accent` when omitted). |
| **`chromaStyle`** | string | Optional built-in Chroma syntax theme name (for example, `"dracula"` or `"monokai"`) used for fenced Markdown code blocks and whole-file highlighting. Inline diff lines continue to use `code` tokens. |
| **`colors`** | object | Map of UI color role keys (alias: `overrides`). |
| **`code`** | object | Map of syntax highlighting token keys. |

##### `colors`

All 23 UI color keys supported under `colors` (or its alias `overrides`). Key matching is case-insensitive and ignores underscores, hyphens, and spaces; set a key to `"none"` or `""` to clear an inherited color.

| Key | Aliases | Controls |
| --- | --- | --- |
| **`bg`** | `background` | Primary surface background (also used for OSC 11 screen painting when `paintScreen` is `true`, and to infer light or dark polarity when `light` is omitted). |
| **`fg`** | `foreground`, `text` | Primary body text foreground (and OSC 10 fallback when `paintScreen` is `true`). |
| **`accent`** | `primary` | Highlights, active selections, prompt chevron, active tabs, and cursor fallback. |
| **`border`** | — | Panel borders and horizontal separators. |
| **`userFg`** | `user` | User prompt messages and inline artifact comments. |
| **`agentFg`** | `agent`, `success` | Agent and success indicators (completed tool or subagent status, approval buttons). |
| **`addFg`** | `diffAddFg` | Added lines foreground and `+` marker in diffs (also low effort indicator). |
| **`addBg`** | `diffAdded`, `diffAddBg` | Background tint for added lines in diffs. |
| **`addWordBg`** | `diffAddWordBg` | Stronger background highlight for intra-line added words in diffs. |
| **`removeFg`** | `diffRemoveFg` | Removed lines foreground and `-` marker in diffs. |
| **`removeBg`** | `diffRemoved`, `diffRemoveBg` | Background tint for removed lines in diffs. |
| **`removeWordBg`** | `diffRemoveWordBg` | Stronger background highlight for intra-line removed words in diffs. |
| **`lineNumFg`** | `lineNum` | Line numbers in diffs and file or artifact viewers. |
| **`toolFg`** | `tool` | Tool names and active working or running indicators. |
| **`taskFg`** | `task` | Task headers. |
| **`errorFg`** | `error` | Error messages, failed status, and reject buttons. |
| **`warningFg`** | `warning` | Warnings, medium effort, and auto-mode indicators. |
| **`linkFg`** | `link` | Hyperlinks and open-file buttons. |
| **`mutedFg`** | `muted` | Secondary text (tool arguments, picker descriptions, compaction markers). |
| **`dimFg`** | `dim` | Tertiary or subtle text (hints, paths, scroll thumbs, inactive labels). |
| **`hoverBg`** | `hover` | Background highlight for the row under the mouse cursor. |
| **`searchBg`** | `search` | Background highlight for search matches. |
| **`searchActiveBg`** | `searchActive` | Background highlight for the focused search match. |

When inheriting from a non-`terminal` scheme (or specifying `bg`), missing diff tints (`addBg`, `addWordBg`, `removeBg`, `removeWordBg`), `hoverBg`, and `searchBg` are derived automatically by blending foreground and accent colors onto `bg`.

##### `code`

All 13 syntax token keys supported under `code`:

| Key | Aliases | Controls |
| --- | --- | --- |
| **`keyword`** | — | Language keywords (`func`, `return`, `if`). |
| **`string`** | — | String literals. |
| **`comment`** | — | Code comments (rendered italic). |
| **`number`** | — | Numeric literals. |
| **`type`** | — | Built-in and declared types. |
| **`func`** | `function` | Function declarations and calls. |
| **`atom`** | `constant` | Language constants (`true`, `false`, `nil`). |
| **`variable`** | — | Plain identifiers and variables. |
| **`builtin`** | — | Built-in functions (`len`, `make`). |
| **`operator`** | — | Operators (`:=`, `+`, `<=`). |
| **`meta`** | `decorator` | Decorators and annotations. |
| **`property`** | `attribute` | Object properties and attributes. |
| **`tag`** | — | Markup tags (HTML and XML). |

Note

Newly imported, created, or edited `code.*` tokens apply immediately to whole-file highlighting and inline diffs. Fenced Markdown code blocks pick up updated `code.*` tokens after you restart the CLI (unless an explicit built-in `chromaStyle` is set).

##### Color values

Each color value accepts any of the following formats:

*   6-digit or 3-digit hex: `#rrggbb` or `#rgb`
*   RGB functional notation: `rgb(r,g,b)`
*   ANSI 256-color index: `"0"`–`"255"` or `ansi256(n)`
*   Named ANSI color: `ansi:red`

### Live auto-reload

Interactive CLI sessions watch `~/.gemini/antigravity-cli/themes/` (including symlinked theme directories, and the parent directory if `themes/` is created after startup) for file additions, edits, renames, and removals:

*   **Immediate UI color updates**: Edits to `colors` take effect right away in the active session and in the `/theme` picker. Editing an inactive theme refreshes open `/theme` and `/config` panels without clearing your terminal scrollback.
*   **Safe fallback while editing**: If an active or previewed theme file becomes invalid (for example, incomplete JSON while saving), the CLI falls back cleanly to `terminal` and logs a warning, then restores the custom theme automatically once the file is valid again.
*   **Syntax tokens (`code.*`)**: Live edits apply immediately to whole-file highlighting and inline diffs. Restart the CLI to apply updated `code.*` tokens to fenced Markdown code blocks.

### Adaptive mode

Custom themes work directly with `adaptive` light and dark mode. Each custom theme has a light or dark polarity (set with `"light": true` or `"light": false`, or inferred from `base` or `bg`), so it appears in the matching **Light** or **Dark** picker under `/config` > **Color Scheme** when `colorScheme` is set to `"adaptive"`.

You can also assign custom themes directly in `~/.gemini/antigravity-cli/settings.json`:

```json
{
  "colorScheme": "adaptive",
  "lightColorScheme": "Catppuccin Latte",
  "darkColorScheme": "My Tokyo Night"
}
```

## See also

*   **[Settings](/docs/settings)**: Configure appearance presets in Antigravity App and `colorScheme` options in Antigravity CLI.
*   **[Build plugins](/docs/build-plugins)**: Package theme definitions, skills, MCP servers, and hooks into distributable plugins.
*   **[CLI reference](/docs/cli/reference)**: Full reference for slash commands, keybindings, flags, and `settings.json` keys.
*   **[Status line customization](/docs/cli/statusline)**: Customize the CLI status bar.