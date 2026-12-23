#!/usr/bin/env bash
# Mirror each tracked harness's own documentation into docs/harnesses/<name>/.
#
# cctop reads what ten different agents leave on disk, and every one of them
# changes its transcript format, its config keys and its session layout without
# telling us. This pulls their published docs down so a change can be read
# against a fixed copy instead of a live website.
#
# It is a mirror, not a fork: everything under a harness directory is upstream's
# and is overwritten wholesale on the next run. Nothing here is edited by hand.
#
#   ./docs/harnesses/pull.sh            # all of them
#   ./docs/harnesses/pull.sh claude pi  # just these
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

have() { command -v "$1" >/dev/null || { echo "missing: $1" >&2; exit 1; }; }
have curl; have git

# Written into every harness directory so a stale mirror is obvious.
stamp() { # <dir> <source> <note>
  cat > "$1/SOURCE.md" <<EOF
# Source

Mirrored from $2
on $(date -u +%Y-%m-%d) by \`docs/harnesses/pull.sh\`.

$3

Upstream's own licence applies to everything in this directory.
EOF
}

# Fetch a list of .md URLs in parallel, mirroring their path under <dir>.
# Reads "url<TAB>relative/path" on stdin.
fetch_list() { # <dir>
  local dir="$1"
  # A line without its path would pair the next URL with this one's; keep
  # only well-formed lines so one odd entry cannot shift all the rest.
  grep -P '^\S+\t\S+$' | xargs -r -P 8 -n 2 bash -c '
    out="'"$dir"'/$1"
    mkdir -p "$(dirname "$out")"
    curl -sSLf --retry 2 -o "$out" "$0" || echo "  ! $0" >&2
  '
}

# Sparse-checkout a few paths out of a repo and copy them in.
from_repo() { # <dir> <repo-url> <ref> <path>...
  local dir="$1" url="$2" ref="$3"; shift 3
  local work="$tmp/$(basename "$dir")"
  git clone --quiet --depth 1 --filter=blob:none --sparse --branch "$ref" "$url" "$work"
  git -C "$work" sparse-checkout set --no-cone "$@" >/dev/null
  local p
  for p in "$@"; do
    [ -e "$work/$p" ] || continue
    if [ -d "$work/$p" ]; then
      mkdir -p "$dir/$(basename "$p")"
      cp -R "$work/$p/." "$dir/$(basename "$p")/"
    else
      cp "$work/$p" "$dir/"
    fi
  done
  prune_binaries "$dir"
}

# Keep the mirror to prose. Upstream repos carry screenshots and theme
# galleries that would outweigh every word of text in this directory, and none
# of them say anything about a transcript format.
prune_binaries() { # <dir>
  find "$1" -type f ! -name '*.md' ! -name '*.mdx' ! -name '*.txt' \
    ! -name '*.json' ! -name '*.toml' ! -name '*.yaml' ! -name '*.yml' -delete
  find "$1" -mindepth 1 -type d -empty -delete
}

reset_dir() { rm -rf "$root/$1"; mkdir -p "$root/$1"; echo "$root/$1"; }

pull_claude() {
  local dir; dir="$(reset_dir claude)"
  # English pages only. Since 2026-10 the index also links translated indexes
  # (`/docs/_llms/es.md`, ...), which have no `en/` path to mirror under; one
  # such line without its tab knocked every following url/path pair in
  # `fetch_list` out of step, so most pages were written under their own URL.
  curl -sSLf https://code.claude.com/docs/llms.txt \
    | grep -oE 'https://code\.claude\.com/docs/en/[^)]+\.md' | sort -u \
    | sed -E 's|(https://code\.claude\.com/docs/en/(.*))|\1\t\2|' \
    | fetch_list "$dir"
  stamp "$dir" "<https://code.claude.com/docs> (the \`.md\` twin of each page listed in its \`llms.txt\`)" \
    "Claude Code. cctop reads its JSONL transcripts under \`~/.claude/projects\` and installs itself into its hook settings."
}

pull_cursor() {
  local dir; dir="$(reset_dir cursor)"
  # cursor.com/docs redirects to docs.grok.com since late 2026, where Cursor's
  # editor is the "Agents Window" of Grok Build and its CLI the terminal UI.
  curl -sSLf https://docs.grok.com/llms.txt \
    | grep -oE 'https://docs\.grok\.com/build/[^) ]+\.md' | sort -u \
    | sed -E 's|(https://docs\.grok\.com/build/(.*))|\1\t\2|' \
    | fetch_list "$dir"
  stamp "$dir" "<https://docs.grok.com/build>, where <https://cursor.com/docs> now redirects (the \`.md\` twin of each \`build/\` page in its \`llms.txt\`)" \
    "Cursor. cctop reads its agent sessions, and its bundled Codex server counts as a Codex install."
}

pull_windsurf() {
  local dir; dir="$(reset_dir windsurf)"
  # Unlike the others, docs.windsurf.com answers a `.md` URL with its
  # single-page app rather than the markdown. Its llms-full.txt is the whole
  # site in one file, so split that back into a page per `Source:` header.
  curl -sSLf https://docs.windsurf.com/llms-full.txt -o "$tmp/windsurf.txt"
  python3 "$root/windsurf-split.py" "$tmp/windsurf.txt" "$dir"
  stamp "$dir" "<https://docs.windsurf.com/llms-full.txt>, split back into a file per page" \
    "Windsurf. It records no tool outcomes, which is why its success column reads a dash."
}

pull_codex() {
  local dir; dir="$(reset_dir codex)"
  from_repo "$dir" https://github.com/openai/codex.git main docs README.md
  # The repository's docs/ is mostly pointers to the site; the hooks, config and
  # app-server references are only there.
  curl -sSLf https://developers.openai.com/codex/llms.txt \
    | grep -oE 'https://learn\.chatgpt\.com/docs/[^) ]+\.md' | sort -u \
    | grep -vE '/docs/(enterprise|security|whats-new|sites|dots|space)/' \
    | sed -E 's|(https://learn\.chatgpt\.com/docs/(.*))|\1\tsite/\2|' \
    | fetch_list "$dir"
  stamp "$dir" "<https://github.com/openai/codex> (\`docs/\` and \`README.md\`) and <https://learn.chatgpt.com/docs> (\`site/\`: the pages in <https://developers.openai.com/codex/llms.txt>, less the enterprise, security and hosted-product ones)" \
    "Codex. cctop reads its rollout files under \`\$CODEX_HOME/sessions\` and its \`auth.json\` accounts."
}

pull_gemini() {
  local dir; dir="$(reset_dir gemini-cli)"
  from_repo "$dir" https://github.com/google-gemini/gemini-cli.git main docs README.md
  stamp "$dir" "<https://github.com/google-gemini/gemini-cli> (\`docs/\` and \`README.md\`)" \
    "Gemini CLI."
}

pull_opencode() {
  local dir; dir="$(reset_dir opencode)"
  # Two generations: v2's pages at the root, v1's under v1/.
  from_repo "$dir" https://github.com/anomalyco/opencode.git dev \
    services/site/src/docs/content services/site/src/docs/v1 README.md
  mv "$dir/content" "$dir/docs"
  mv "$dir/v1/content" "$dir/docs/v1"
  rm -rf "$dir/v1"
  # Upstream ships the same pages in twenty languages; keep the English ones.
  find "$dir/docs" "$dir/docs/v1" -mindepth 1 -maxdepth 1 -type d \
    -regextype posix-extended -regex '.*/([a-z]{2}|zht|[a-z]{2}-[a-z]{2,4})' ! -name v1 -exec rm -rf {} +
  stamp "$dir" "<https://github.com/anomalyco/opencode> (\`services/site/src/docs\`, English only, v1's pages under \`docs/v1\`, and \`README.md\`)" \
    "OpenCode. The translated copies of each page are dropped on the way in."
}

pull_pi() {
  local dir; dir="$(reset_dir pi)"
  from_repo "$dir" https://github.com/earendil-works/pi.git main packages/coding-agent/docs README.md
  stamp "$dir" "<https://github.com/earendil-works/pi> (\`packages/coding-agent/docs\` and \`README.md\`)" \
    "Pi. cctop reads its sessions under \`\$PI_CODING_AGENT_DIR\`, default \`~/.pi/agent\`."
}

pull_antigravity() {
  local dir; dir="$(reset_dir antigravity)"
  # The index links pages by their HTML address; the markdown twin is the same
  # path with `.md` for the trailing slash. The SDK and tutorials are left out:
  # neither says anything about the CLI cctop reads.
  curl -sSLf https://antigravity.google/llms.txt \
    | grep -oE 'https://antigravity\.google/docs/[^)" ]+/' | sort -u \
    | grep -vE '/docs/(sdk|learn)/' \
    | sed -E 's|(https://antigravity\.google/docs/(.*))/$|\1.md\t\2.md|' \
    | fetch_list "$dir"
  curl -sSLf -o "$dir/CHANGELOG.md" \
    https://raw.githubusercontent.com/google-antigravity/antigravity-cli/main/CHANGELOG.md
  stamp "$dir" "<https://antigravity.google/docs> (the \`.md\` twin of each page in its \`llms.txt\`, less the SDK and tutorials) and the changelog in <https://github.com/google-antigravity/antigravity-cli>" \
    "Antigravity CLI (\`agy\`). cctop reads its conversations under \`~/.gemini/antigravity-cli\`."
}

pull_devin() {
  local dir; dir="$(reset_dir devin)"
  # The CLI's pages only: cctop does not meet the hosted product.
  curl -sSLf https://docs.devin.ai/llms.txt \
    | grep -oE 'https://docs\.devin\.ai/cli/[^) ]+\.md' | sort -u \
    | sed -E 's|(https://docs\.devin\.ai/(.*))|\1\t\2|' \
    | fetch_list "$dir"
  stamp "$dir" "<https://docs.devin.ai> (the \`.md\` twin of each \`cli/\` page in its \`llms.txt\`)" \
    "Devin CLI. cctop reads its \`sessions.db\` and the transcripts beside it."
}

pull_vibe() {
  local dir; dir="$(reset_dir vibe)"
  from_repo "$dir" https://github.com/mistralai/mistral-vibe.git main docs README.md CHANGELOG.md
  stamp "$dir" "<https://github.com/mistralai/mistral-vibe> (\`docs/\`, \`README.md\` and \`CHANGELOG.md\`)" \
    "Mistral Vibe."
}

all=(antigravity claude codex cursor devin gemini-cli opencode pi vibe windsurf)
for name in "${@:-${all[@]}}"; do
  case "$name" in
    antigravity|agy) f=pull_antigravity; name=antigravity ;;
    claude) f=pull_claude ;;
    codex) f=pull_codex ;;
    cursor) f=pull_cursor ;;
    devin) f=pull_devin ;;
    gemini-cli|gemini) f=pull_gemini; name=gemini-cli ;;
    opencode) f=pull_opencode ;;
    pi) f=pull_pi ;;
    vibe) f=pull_vibe ;;
    windsurf) f=pull_windsurf ;;
    *) echo "unknown harness: $name" >&2; exit 2 ;;
  esac
  echo "==> $name"
  "$f"
  echo "    $(find "$root/$name" -type f | wc -l) files"
done
