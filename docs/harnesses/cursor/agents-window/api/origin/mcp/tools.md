#### API

# Origin MCP tool reference

Every tool the Origin MCP server at `https://api.origin.cursor.com/mcp` lists, in listing order. Parameters are the JSON Schema clients receive from `tools/list`.

| Tool | Access | Summary |
| --- | --- | --- |
| [`get_repository`](#get_repository) | Read-only | Get one Origin repository by owner and name, including default branch, mirror state, visibility, and merge settings. |
| [`list_repositories`](#list_repositories) | Read-only | List Origin repositories belonging to an owner slug. |
| [`list_namespaces`](#list_namespaces) | Read-only | List the Origin namespaces (owner slugs) the caller can list repositories in, ordered by slug. |
| [`list_group_members`](#list_group_members) | Read-only | List the direct user members of one Origin review or ownership group visible to the caller for a repository. |
| [`create_repository`](#create_repository) | Writes | Create an empty Origin-hosted repository. |
| [`get_file_contents`](#get_file_contents) | Read-only | Read one path at a ref in an Origin-hosted repository. |
| [`get_git_tree`](#get_git_tree) | Read-only | List a git tree in an Origin-hosted repository at a tree SHA, commit SHA, branch, tag, or HEAD. |
| [`get_blame`](#get_blame) | Read-only | Read git blame for one file at a ref (commit SHA, branch, or tag) in an Origin-hosted repository. |
| [`get_tree_blame`](#get_tree_blame) | Read-only | Read the last-touching commit for each immediate child of a directory at a ref (commit SHA, branch, or tag) in an Origin-hosted repository. |
| [`get_codeowners`](#get_codeowners) | Read-only | Resolve CODEOWNERS owners for 1 to 100 repository paths at a ref in an Origin-hosted repository. |
| [`grep_contents`](#grep_contents) | Read-only | Search file contents across one Origin-hosted repository at a ref, which defaults to the default branch. |
| [`list_branches`](#list_branches) | Read-only | List branch names and tip commit SHAs for an Origin-hosted repository. |
| [`list_commits`](#list_commits) | Read-only | List commits from a branch or starting ref in an Origin-hosted repository, optionally filtered by lists of exact git author or committer emails, by inclusive since and until bounds on committer time, and by a repository path as `git log --full-history -- <path>` does, without following renames, so a merge is listed when the path differs from any of its parents. |
| [`commit_read`](#commit_read) | Read-only | Read one commit in an Origin-hosted repository. |
| [`list_commit_pull_requests`](#list_commit_pull_requests) | Read-only | List pull requests associated with a commit SHA in an Origin-hosted repository, returning only the first non-empty tier: open or draft pull requests with a head at the commit, then any pull request (including merged or closed) with a head at the commit, then pull requests whose merge commit is the commit. |
| [`compare_commits`](#compare_commits) | Read-only | Compare two refs of an Origin-hosted repository relative to their merge base. |
| [`sync_mirror`](#sync_mirror) | Destructive, reaches outside Origin | Sync a mirrored repository from upstream, waiting for a ref or optional SHA. |
| [`list_pull_requests`](#list_pull_requests) | Read-only | List pull requests in an Origin-hosted repository, filtered by state, head, author, authorPerformedVia, base, stackId, mergeCommitShas, or inclusive mergedSince/mergedUntil bounds on mergedAt, and sorted by creation or update time in either direction. |
| [`search_pull_requests`](#search_pull_requests) | Read-only | Search pull requests across the Origin-hosted repositories the caller can read, written in GitHub's pull request search syntax. |
| [`pull_request_read`](#pull_request_read) | Read-only | Read one Origin-hosted pull request through a single view: summary, files, commits, reviews, comments, threads, or timeline. |
| [`get_pull_request_requirements`](#get_pull_request_requirements) | Read-only | Read what an open Origin-hosted pull request needs before it can merge, as Origin evaluates it at headSha. |
| [`get_pull_request_attachment`](#get_pull_request_attachment) | Read-only | Fetch one image, recording, or file attached to an Origin-hosted pull request. |
| [`upload_pull_request_attachment`](#upload_pull_request_attachment) | Writes | Upload one image or video for an Origin-hosted repository's pull requests and return url, a cursor.com user-attachments URL that only readers of the repository can open. |
| [`create_pull_request`](#create_pull_request) | Writes | Create a pull request from an already-pushed branch. |
| [`update_pull_request`](#update_pull_request) | Writes | Update a pull request's title, description, and lifecycle through the public fields. |
| [`update_pull_request_base`](#update_pull_request_base) | Writes | Retarget a pull request's base branch, stack it on another pull request, or move it off its stack. |
| [`merge_pull_request`](#merge_pull_request) | Destructive | Merge a pull request, or a stack up to and including it. |
| [`create_pull_request_review`](#create_pull_request_review) | Writes content other people see | Submit a comment, approval, or request-changes review on a pull request. |
| [`update_pull_request_review`](#update_pull_request_review) | Writes content other people see | Correct the body of an existing pull request review. |
| [`dismiss_pull_request_review`](#dismiss_pull_request_review) | Destructive | Dismiss a submitted approve or request-changes review. |
| [`create_pull_request_comment`](#create_pull_request_comment) | Writes content other people see | Create a general discussion comment on a pull request. |
| [`create_pull_request_inline_comment`](#create_pull_request_inline_comment) | Writes content other people see | Create a file-level, single-line, or line-range inline comment, optionally against a specific pull request version. |
| [`reply_pull_request_review_thread`](#reply_pull_request_review_thread) | Writes content other people see | Reply to an existing review thread by pull request number and thread ID. |
| [`update_pull_request_review_thread`](#update_pull_request_review_thread) | Writes content other people see | Resolve or reopen a review thread by thread ID. |
| [`update_pull_request_comment`](#update_pull_request_comment) | Writes content other people see | Correct an existing pull request comment body. |
| [`update_pull_request_labels`](#update_pull_request_labels) | Writes | Replace every label on a pull request with the provided names. |
| [`create_label`](#create_label) | Writes | Create a repository label so update\_pull\_request\_labels can apply it. |
| [`request_pull_request_reviewers`](#request_pull_request_reviewers) | Writes content other people see | Request reviewers on a pull request. |
| [`remove_pull_request_reviewers`](#remove_pull_request_reviewers) | Writes content other people see | Remove requested reviewers from a pull request. |
| [`checks_read`](#checks_read) | Read-only | Read checks for one target in an Origin-hosted repository: a pull request, commit, suite, or run. |
| [`rerun_checks`](#rerun_checks) | Writes content other people see | Ask the CI app that reported a check run to run it again. |
| [`list_rulesets`](#list_rulesets) | Read-only | List the rulesets on an Origin-hosted repository as summaries: id, name, kind, enforcement, included and excluded ref name patterns, the rule types present, and the bypass actor count. |
| [`get_ruleset`](#get_ruleset) | Read-only | Read one ruleset on an Origin-hosted repository by its id from list\_rulesets: name, description, kind, enforcement, included and excluded ref name patterns, each rule as its ruleType and JSON parameters, and each bypass actor as its kind (user, group, or app), id, and bypassMode. |
| [`get_repository_access`](#get_repository_access) | Read-only | Read who can access an Origin-hosted repository. |

## get\_repository

Get one Origin repository by owner and name, including default branch, mirror state, visibility, and merge settings.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:metadata:read` |

### get\_repository parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |

### get\_repository returns

`id`, `owner`, `name`, `fullName`, `defaultBranch`, `cloneUrl`, `mirror`, `visibility`, `allowMergeCommit`, `allowSquashMerge`, `deleteBranchOnMerge`

## list\_repositories

List Origin repositories belonging to an owner slug.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `namespace:repositories:read` |

### list\_repositories parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |
| `filter` | string | No | Case-insensitive repository name substring |

### list\_repositories limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.

### list\_repositories returns

`repositories` (paged), `nextPageToken`

## list\_namespaces

List the Origin namespaces (owner slugs) the caller can list repositories in, ordered by slug. Each slug is a valid owner for list\_repositories; viewerCanCreateRepositories reports whether creating a repository there would be allowed. An empty list means the caller has no Origin repositories to read; repositories on GitHub or other hosts are not reachable through these tools.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `namespace:repositories:read` |

### list\_namespaces parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### list\_namespaces limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.

### list\_namespaces returns

`namespaces` (paged), `nextPageToken`

## list\_group\_members

List the direct user members of one Origin review or ownership group visible to the caller for a repository. Pass the group's grp\_… id or qualified @organization/group login. Members page by stable public user\_… login, with the display name the portal can show or the login as fallback.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:reviewers:read` |

### list\_group\_members parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `group` | string | Yes | Visible review group as a grp\_… id or qualified @organization/group login |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### list\_group\_members limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.

### list\_group\_members returns

`members` (paged), `login`, `displayName`, `nextPageToken`

## create\_repository

Create an empty Origin-hosted repository. Pick an owner from list\_namespaces where viewerCanCreateRepositories is true; omit owner to use the caller's personal namespace, which Origin claims on first use (needs an eligible plan, a Privacy Mode that allows code storage, and no team membership; team members pass their team slug), or, for a team bot's own account, its team's namespace. Both steps are one approval: confirm with the user before calling. defaultBranch defaults to main, and visibility defaults to internal; pass private when the user asks to limit the repository to explicitly granted people and groups; a team bot's own account can create only internal repositories. Repository names are unique per owner, so retrying after a success fails with a conflict; read the repository with get\_repository instead. Returns the created repository, including cloneUrl.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | Yes | No | `namespace:repositories:create` |

### create\_repository parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | No | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `defaultBranch` | string | No | Default branch name. Omit for main. |
| `visibility` | "internal" | "private" | No | internal (visible to members of the owner) or private (only explicitly granted people and groups). Omit for internal. |

### create\_repository limits

* `visibility` is one of `internal`, `private`.

### create\_repository returns

`id`, `owner`, `name`, `fullName`, `defaultBranch`, `cloneUrl`, `visibility`, `allowMergeCommit`, `allowSquashMerge`, `deleteBranchOnMerge`

## get\_file\_contents

Read one path at a ref in an Origin-hosted repository. Files larger than the byte cap are truncated. A file too large to return whole is refused unless startLine and endLine select a line range. Files past the streamed-read limit are refused even with a line range. A directory returns type dir and its immediate children as entries (name, path, type, sha, and size for files) instead of content; entries past the cap are dropped and truncated is set.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### get\_file\_contents parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `path` | string | Yes |  |
| `ref` | string | No |  |
| `startLine` | number | No | 1-based inclusive first line to read. Requires endLine. |
| `endLine` | number | No | 1-based inclusive last line to read. Requires startLine. |

### get\_file\_contents limits

* `content` is truncated after 256 KiB.
* A line range covers at most 500 lines.

### get\_file\_contents returns

`files` (at most 1), `path`, `content`, `encoding`, `sha`, `truncated`, `type`, `entries` (at most 1000), `name`, `size`

## get\_git\_tree

List a git tree in an Origin-hosted repository at a tree SHA, commit SHA, branch, tag, or HEAD. sha defaults to HEAD. Immediate children by default, or the full walk with recursive true. Each entry is path, mode, type (blob, tree, or commit), sha, and size for blobs. Entries past the cap are dropped and truncated is set; list subtrees non-recursively to see more. get\_file\_contents reads one blob.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### get\_git\_tree parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `sha` | string | No | Tree SHA, commit SHA, branch, tag, or HEAD. Omit for HEAD. |
| `recursive` | boolean | No | True walks the whole tree; omit for immediate children only |

### get\_git\_tree returns

`sha`, `entries` (at most 1000), `path`, `mode`, `type`, `size`, `truncated`

## get\_blame

Read git blame for one file at a ref (commit SHA, branch, or tag) in an Origin-hosted repository. Returns resolvedSha, commits (sha, summary, and author), and ranges (commitSha, 1-based startingLine, and lineCount). Optional startLine and endLine narrow the result to an inclusive line window of at most 500 lines; ranges are clipped to that window and commits include only commits referenced by the returned ranges. Without a line range, at most 1000 ranges are returned. When a line window exceeds 500 lines with more lines remaining or the range cap is reached, truncated is set.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### get\_blame parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `ref` | string | Yes | Commit SHA, branch, or tag whose tree is blamed |
| `path` | string | Yes | Repository path of the file to blame |
| `startLine` | number | No | 1-based inclusive start line; pass together with endLine |
| `endLine` | number | No | 1-based inclusive end line; pass together with startLine |

### get\_blame limits

* `ref` must be set.
* `path` must be set.
* A line range covers at most 500 lines.

### get\_blame returns

`resolvedSha`, `commits` (at most 1000), `sha`, `summary`, `author`, `ranges` (at most 1000), `commitSha`, `startingLine`, `lineCount`, `truncated`

## get\_tree\_blame

Read the last-touching commit for each immediate child of a directory at a ref (commit SHA, branch, or tag) in an Origin-hosted repository. Omit path to blame the repository root. Returns resolvedSha and entries (name and lastCommit with sha, summary, and author). At most 1000 entries are returned; entries past the cap are dropped and truncated is set.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### get\_tree\_blame parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `ref` | string | Yes | Commit SHA, branch, or tag whose tree is blamed |
| `path` | string | No | Directory path whose direct children are blamed; omit for the repository root |

### get\_tree\_blame limits

* `ref` must be set.

### get\_tree\_blame returns

`resolvedSha`, `entries` (at most 1000), `name`, `lastCommit`, `truncated`

## get\_codeowners

Resolve CODEOWNERS owners for 1 to 100 repository paths at a ref in an Origin-hosted repository. Omit ref for the default branch. Each path must be non-blank and at most 4096 UTF-8 bytes. Returns results in request order, each with path and owners (empty when no CODEOWNERS file or rule matches). At most 100 owners are returned per path; owners past the cap are dropped and truncated is set.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### get\_codeowners parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `paths` | string\[] | Yes | Repository paths to resolve owners for (1 to 100 non-blank paths, each at most 4096 UTF-8 bytes) |
| `ref` | string | No | Commit SHA, branch, or tag whose CODEOWNERS file is used; omit for the default branch |

### get\_codeowners limits

* `paths` must be set.
* `paths` takes at most 100 items.
* `paths` is at most 4 KiB of UTF-8.

### get\_codeowners returns

`results` (at most 100), `path`, `owners` (at most 100), `truncated`

## grep\_contents

Search file contents across one Origin-hosted repository at a ref, which defaults to the default branch. The query is a regular expression matched case-sensitively; set literal for exact text, or caseInsensitive to ignore case (regex mode prefixes (?i) for GrepContents). wholeWord applies only with literal; for regex use \b. Returns matching lines plus any requested context lines, capped at 1000 matching occurrences, and sets limitHit when that cap is reached. Each returned line contains its full text, so the occurrence cap does not bound response bytes. There is no pagination. Narrow query, filterPath, includes, or excludes to reach other matches.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### grep\_contents parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `query` | string | Yes | Regular expression matched case-sensitively by default. Set literal for exact text, or caseInsensitive to ignore case (regex mode prefixes (?i)). wholeWord applies only with literal; for regex use \b. |
| `ref` | string | No | Branch, tag, or commit to search |
| `literal` | boolean | No | Match query as exact text |
| `caseInsensitive` | boolean | No | Ignore case when matching; regex mode prefixes the query with (?i) for GrepContents, and that prefix counts toward the query UTF-8 cap |
| `wholeWord` | boolean | No | Match whole words only; only applied when literal is true. For regex, use \b instead. |
| `contextBefore` | number | No | Context lines before each match, at most 10 |
| `contextAfter` | number | No | Context lines after each match, at most 10 |
| `filterPath` | string | No | File or directory to search, relative to the repo root |
| `includes` | string\[] | No | Globs naming the only paths to search |
| `excludes` | string\[] | No | Globs naming paths to leave out; an exclude beats an include |
| `maxResults` | number | No | Matching occurrences to return, at most 1000. Zero uses the default of 1000 |

### grep\_contents limits

* `query` must be set.
* `query` is at most 4 KiB of UTF-8.
* `filterPath` is at most 4 KiB of UTF-8.
* `includes` takes at most 20 items.
* `excludes` takes at most 20 items.
* `includes` is at most 4 KiB of UTF-8.
* `excludes` is at most 4 KiB of UTF-8.
* `maxResults` is clamped to at most 1000.
* `contextBefore` is clamped to at most 10.
* `contextAfter` is clamped to at most 10.

### grep\_contents returns

`matches` (at most 21000), `path`, `lineNumber`, `line`, `kind`, `submatches` (at most 1000), `limitHit`

## list\_branches

List branch names and tip commit SHAs for an Origin-hosted repository. Optional prefix filters each page after pagination.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### list\_branches parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |
| `prefix` | string | No | Case-sensitive branch name prefix. Applied per page after pagination; keep following nextPageToken even when a page has no matches. |

### list\_branches limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.

### list\_branches returns

`branches` (paged), `nextPageToken`

## list\_commits

List commits from a branch or starting ref in an Origin-hosted repository, optionally filtered by lists of exact git author or committer emails, by inclusive since and until bounds on committer time, and by a repository path as `git log --full-history -- <path>` does, without following renames, so a merge is listed when the path differs from any of its parents. A commit matches a list when its email equals any listed email, and must match every list, bound, and path that is given. A directory path matches when any descendant changes. A filtered page can be short while nextPageToken is present, and is empty with nextPageToken only after 100,000 commits were searched without a match. Keep paging to reach older matches. Each item is sha, full message, author, committer, parents, and tree. Omits patches. Continuation calls reuse the filters stored in pageToken.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### list\_commits parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `ref` | string | No | Branch or starting commit |
| `authorEmails` | string\[] | No | Only commits whose git author email equals any listed email, case-insensitive. Not names or partial matches. At most 100 distinct emails. |
| `committerEmails` | string\[] | No | Only commits whose git committer email equals any listed email, case-insensitive. At most 100 distinct emails. Combined with authorEmails, a commit must match both lists. |
| `since` | string | No | Only commits whose git committer time is at or after this RFC 3339 timestamp, such as 2026-08-01T00:00:00Z. The bound is inclusive and uses committer time, which a rebase or cherry-pick rewrites, not author time. |
| `until` | string | No | Only commits whose git committer time is at or before this RFC 3339 timestamp, such as 2026-08-31T23:59:59Z. The bound is inclusive. Combined with since and the email filters, a commit must match every filter that is set. |
| `path` | string | No | Only commits that change this repository path, without following renames. A merge is listed when the path differs from any of its parents, as `git log --full-history -- <path>` does. A directory matches when any descendant changes. Surrounding whitespace and empty and . segments are ignored, so leading, trailing, and repeated slashes do not matter; a .. segment is rejected. Combined with email and time filters, a commit must match every filter that is set. |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### list\_commits limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `authorEmails` takes at most 100 items.
* `committerEmails` takes at most 100 items.

### list\_commits returns

`commits` (paged), `nextPageToken`

## commit\_read

Read one commit in an Origin-hosted repository. Choose a single view: metadata, files, or a bounded patch. view defaults to metadata. A patch with no line range stops at 256 KiB and sets truncated. A line range returns at most 500 lines and also stops at 256 KiB. A line the cap cuts ends with …, and truncated is set. Lines before startLine are counted and dropped, so the result stays within that window. The scan takes longer when startLine is further into the patch.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### commit\_read parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `sha` | string | Yes |  |
| `view` | string | No | metadata (default), files, or a bounded patch |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |
| `startLine` | number | No |  |
| `endLine` | number | No |  |

### commit\_read limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `view` is one of `metadata`, `files`, `patch`.
* Long `patch` output is returned in chunks.
* A line range covers at most 500 lines.

### commit\_read returns

Set `view` to choose what comes back:

| View | Fields |
| --- | --- |
| `metadata` | `sha`, `message`, `author`, `committer`, `stats`, `parents` |
| `files` | `files` (paged), `path`, `status`, `additions`, `deletions`, `changes`, `previousFilename` |
| `patch` | `patch` (chunked), `truncated` |

## list\_commit\_pull\_requests

List pull requests associated with a commit SHA in an Origin-hosted repository, returning only the first non-empty tier: open or draft pull requests with a head at the commit, then any pull request (including merged or closed) with a head at the commit, then pull requests whose merge commit is the commit. Matches in an earlier tier omit matches in later tiers. Keeps at most one pull request per head branch (the lowest-numbered match when a branch is reused), ordered by pull request number. Fails with FailedPrecondition, returned as conflict, if the commit matches more pull requests than the lookup limit allows. Each item is number, state, draft, merged, and branchName when recorded. Continuation calls must resend sha with pageToken.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read` |

### list\_commit\_pull\_requests parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `sha` | string | Yes | Full commit SHA to find pull requests for |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### list\_commit\_pull\_requests limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `sha` must be set.

### list\_commit\_pull\_requests returns

`pullRequests` (paged), `number`, `state`, `draft`, `merged`, `branchName`, `nextPageToken`

## compare\_commits

Compare two refs of an Origin-hosted repository relative to their merge base. Choose a single view: summary or files. view defaults to summary. Files pages the paths that differ between head and the merge base, including per-file patches. Continuation calls must resend base and head with pageToken; an omitted view still pages files.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:contents:read` |

### compare\_commits parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `base` | string | Yes | Ref the comparison starts from |
| `head` | string | Yes | Ref compared against the base |
| `view` | string | No | summary (default) or files |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### compare\_commits limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `view` is one of `summary`, `files`.

### compare\_commits returns

Set `view` to choose what comes back:

| View | Fields |
| --- | --- |
| `summary` | `mergeBase`, `aheadBy`, `behindBy`, `status` |
| `files` | `files` (paged), `path`, `status`, `additions`, `deletions`, `changes`, `previousFilename`, `patch` |

## sync\_mirror

Sync a mirrored repository from upstream, waiting for a ref or optional SHA. Returns completed or pending.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Destructive, reaches outside Origin | Yes | No | `repository:mirror:sync` |

### sync\_mirror parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `ref` | string | Yes | Full ref to fetch, such as refs/heads/main |
| `sha` | string | No | Full commit id to wait for; omit to wait on the ref tip |

### sync\_mirror returns

`status`: one of `completed`, `pending`.

## list\_pull\_requests

List pull requests in an Origin-hosted repository, filtered by state, head, author, authorPerformedVia, base, stackId, mergeCommitShas, or inclusive mergedSince/mergedUntil bounds on mergedAt, and sorted by creation or update time in either direction. Items are compact summaries (author, timestamps, merged/closedAt/mergedAt, stack membership when the pull request is stacked, and webUrl, a cursor.com link to the pull request page); they omit body and diff stats—use pull\_request\_read for those. author is an opaque user\_…, app\_…, or sa\_… id; authorDisplayName and authorHandle name that actor when Origin resolves them, so say the name rather than the id. With stackId, the items are that stack's members in the requested sort order, not stack order; rebuild the tree from each member's stack.parent, and pass state all because the default open state leaves merged members out. mergeCommitShas matches pull requests whose merge commit equals any listed SHA; pass state merged or all because a merge commit is recorded only after landing. mergedSince and mergedUntil filter on mergedAt; unmerged pull requests never match, so pass state merged or all. Continuation calls must resend those filters with pageToken.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read` |

### list\_pull\_requests parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `state` | string | No | open (default), closed, merged, or all |
| `head` | string | No | Head branch |
| `author` | string | No | Actor id (user\_…, app\_…, or sa\_…) |
| `authorPerformedVia` | string | No | App or service account id (app\_… or sa\_…) the author acted through, as returned in a pull request's authorPerformedVia |
| `base` | string | No | Base branch, short name or refs/heads/… |
| `stackId` | string | No | Stack id (stk\_…) from stack.id on a pull request. Lists only that stack's members, in the requested sort order rather than stack order; rebuild the tree from each member's stack.parent. Pass state all to include merged members. |
| `mergeCommitShas` | string\[] | No | Full merge-commit SHAs as returned in mergeCommitSha. A pull request matches when its merge commit equals any listed SHA. At most 100 distinct SHAs. Pass state merged or all; the default open state has no merge commit. |
| `mergedSince` | string | No | Only pull requests whose mergedAt is at or after this RFC 3339 timestamp, such as 2026-08-01T00:00:00Z. The bound is inclusive. Unmerged pull requests never match. Pass state merged or all; the default open state has no mergedAt. Combined with mergedUntil, a pull request must match every bound that is set. |
| `mergedUntil` | string | No | Only pull requests whose mergedAt is at or before this RFC 3339 timestamp, such as 2026-08-31T23:59:59Z. The bound is inclusive. Unmerged pull requests never match. |
| `direction` | string | No | desc (default) or asc |
| `sortBy` | string | No | created (default) or updated |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### list\_pull\_requests limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `state` is one of `open`, `closed`, `merged`, `all`.
* `direction` is one of `desc`, `asc`.
* `sortBy` is one of `created`, `updated`.
* `mergeCommitShas` takes at most 100 items.

### list\_pull\_requests returns

`pullRequests` (paged), `nextPageToken`

## search\_pull\_requests

Search pull requests across the Origin-hosted repositories the caller can read, written in GitHub's pull request search syntax. A query combines qualifiers (is:open, is:merged, is:draft, author:, review-requested:, reviewed-by:, label:, base:, head:, and created:, updated:, merged: or closed: with a date or range), bare words and quoted phrases matched against text, the operators AND, OR and NOT (or a leading -), parentheses, and one sort: such as sort:updated-desc. repo:owner/name, org: or user: choose the repositories searched; otherwise owner and name choose one. A search reads one namespace (one org or user) at a time: a query whose repo:, org: and user: name more than one is refused, and so is one that names none without owner and name, so add org:NAME. A session limited to specific repositories, such as a cloud agent's, searches only those repositories; if a search is refused for not naming them, name them with repo:owner/name or with owner and name. Results come from a search index and are eventually consistent: a pull request created or changed moments ago can be missing or stale, so read your own writes with list\_pull\_requests or pull\_request\_read. Items are the compact list\_pull\_requests summaries plus each pull request's repository, without stack.parent, so each carries authorDisplayName and authorHandle beside the opaque author id when Origin resolves them. author: matches that author and never the app or service account in authorPerformedVia; to find what was opened through one, call list\_pull\_requests with authorPerformedVia. totalCount is exact unless totalCountIsLowerBound is set. A query Origin cannot answer fails with its problems, each with its query\[start:end] span when it has one: every qualifier the parser rejects before it stops is named, along with at most one conflict across the whole search such as a second sort:, and a malformed query (such as one with an unclosed quote) names only how it is written. A query that parses is then checked in stages, and only the first stage that finds a problem is named: a second namespace, then a person Origin does not know, then a qualifier that search cannot answer, such as is:queued. Continuation calls must resend the same query, owner and name with pageToken. Examples: org:acme is:open review-requested:@me, or repo:acme/web is:merged merged:>=2026-09-01.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read`, `repository:pull_requests:reviews:read` |

### search\_pull\_requests parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `query` | string | Yes | GitHub pull request search query, at most 1024 characters, such as org:acme is:open review-requested:@me |
| `owner` | string | No | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | No | Origin repository name within that namespace |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### search\_pull\_requests limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `query` must be set.
* `query` is at most 1024 characters.

### search\_pull\_requests returns

`pullRequests` (paged), `totalCount`, `totalCountIsLowerBound`, `nextPageToken`

## pull\_request\_read

Read one Origin-hosted pull request through a single view: summary, files, commits, reviews, comments, threads, or timeline. view defaults to summary. Summary includes labels, requested reviewers, webUrl, a cursor.com link to the pull request page, and stack membership (stack id and parent pull request) when the pull request is stacked. The summary, reviews, and comments views carry authorDisplayName and authorHandle beside the opaque author id when Origin resolves them, so say the name rather than the id; a requested reviewer carries displayName and handle when Origin resolves them, and a group's are its name and organization/slug from the repository's reviewer roster, so a group missing from the roster is a bare grp\_… id. A pull request, review, or comment a user authored through an app or service account keeps the user as author and adds that app\_… or sa\_… id and name as authorPerformedVia and authorPerformedViaDisplayName when Origin has them. The files view shows the latest version, or the one versionNumber names; an earlier version is shown as it was recorded, against the base it had then. It carries versionNumber and headSha, the version its files and patch are the diff of. Continuation calls must resend versionNumber with pageToken. The threads view pages comments grouped by thread: every thread on the pull request, or only those in threadIds. pageSize counts comments, so a thread can continue on the next page; join its parts by id. Comments and threads carry url, a cursor.com link to that thread or comment on the pull request page, and reactions (at most 100 per comment, omitted when empty) with each reaction's emoji, standard content name when it has one, and reactor identity when Origin resolves it. Images and recordings pasted into the description, a review, or a comment appear as cursor.com user-attachments URLs, and a cloud agent's screenshots and recordings as cursor.com artifact links; fetch one with get\_pull\_request\_attachment. Summary also includes assignees (at most 100), with group assignees named from the repository's reviewer roster the same way as requested reviewers. The timeline view pages the pull request's activity events in ascending createdAt order, with each event's eventType, actor, subject or subjectGroup, and event-specific fields.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read`, `repository:pull_requests:reviews:read` |

### pull\_request\_read parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `view` | string | No | summary (default), files, commits, reviews, comments, threads, or timeline |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |
| `startLine` | number | No |  |
| `endLine` | number | No |  |
| `threadIds` | string\[] | No | Thread ids to limit the threads view to; omit for every thread |
| `versionNumber` | number | No | Pull request version for the files view. Omit or 0 for latest |

### pull\_request\_read limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `view` is one of `summary`, `files`, `commits`, `reviews`, `comments`, `stack`, `threads`, `timeline`.
* `threadIds` takes at most 20 items.
* Long `patch` output is returned in chunks.
* A line range covers at most 500 lines.

### pull\_request\_read returns

Set `view` to choose what comes back:

| View | Fields |
| --- | --- |
| `summary` | `number`, `title`, `state`, `draft`, `merged`, `author`, `authorDisplayName`, `authorHandle`, `authorPerformedVia`, `authorPerformedViaDisplayName`, `base`, `head`, `createdAt`, `updatedAt`, `closedAt`, `mergedAt`, `body`, `additions`, `deletions`, `changedFiles`, `stack`, `webUrl`, `labels` (at most 100), `requestedReviewers` (at most 100), `assignees` (at most 100) |
| `files` | `files` (paged), `path`, `status`, `additions`, `deletions`, `changes`, `patch` (chunked), `truncated`, `versionNumber`, `headSha` |
| `commits` | `commits` (paged) |
| `reviews` | `reviews` (paged), `id`, `body`, `verdict`, `author`, `authorDisplayName`, `authorHandle`, `authorPerformedVia`, `authorPerformedViaDisplayName`, `submittedAt` |
| `comments` | `comments` (paged), `id`, `body`, `threadId`, `author`, `authorDisplayName`, `authorHandle`, `authorPerformedVia`, `authorPerformedViaDisplayName`, `createdAt`, `updatedAt`, `url`, `reactions` (at most 100) |
| `stack` (not yet public) | `parent`, `children` (paged), `mergePrefix`, `convergence` |
| `threads` | `threads` (paged) |
| `timeline` | `events` (paged), `id`, `eventType`, `createdAt`, `actor`, `actorDisplayName`, `actorHandle`, `actorPerformedVia`, `actorPerformedViaDisplayName`, `subject`, `subjectDisplayName`, `subjectHandle`, `subjectPerformedVia`, `subjectPerformedViaDisplayName`, `subjectGroup`, `labelName`, `labelColor`, `previousTitle`, `newTitle`, `previousBaseRef`, `newBaseRef`, `baseRefName`, `previousBaseSha`, `newBaseSha`, `previousHeadSha`, `newHeadSha`, `headRefName`, `reviewId`, `dismissalMessage`, `relatedPullRequest`, `satisfierGates`, `rulesetBypasses`, `autoMergeDisabledReason` |

## get\_pull\_request\_requirements

Read what an open Origin-hosted pull request needs before it can merge, as Origin evaluates it at headSha. Each requirement has a stable id, a status (satisfied, unsatisfied, pending or unknown) and a reason; owner rules also say, in humanReviewRequired, when a risk rating cannot pass them. Only an owner's approval clears such a rule, from a human owner or from a bot the policy lists as an owner. When anyHuman is set, any person but the author may approve the rule. An Agentic Owners policy's owner rule takes its id from its policy file, scope and the owners it lists, not from the files it covers, so the id changes when the owners it lists change, for example when the rule starts waiting on anyone but the author. Rules that share all three are told apart by a #n suffix, which happens only when this pull request's rules are joined with those of an open pull request below it in its stack, so the suffix can appear, go or move when either pull request changes. A satisfied requirement says what satisfied it in satisfiedBy.kind: person\_approval (a person approved with their own credentials), bot\_approval (a bot or an app did), delegated\_approval (a user approved through an app's or a bot's credentials), automation\_approval (an automation the policy delegates its review to), approval (approved, and the evaluation does not say by which kind of approver), risk\_rating (its risk rating passed it without a review), author\_owned, nothing\_required, exemption, checks, gate\_report, and, on agentic\_owners and code\_review\_gate, owner\_rules (requirementIds names the owner rules that decided it and kinds lists what satisfied them) or not\_itemized (Origin lists no owner rules that say how). satisfiedBy.approvals names each approval the rule credits by actor (user, bot or app, with its user\_, sa\_ or app\_ id), with performedVia for a user who approved through an app or a bot, and the version it was given on: versionNumber, versionHeadSha, and atHead, which is whether that version's head is headSha. It is absent when a person other than an owner or a delegated automation cleared the rule, since the evaluation does not name them. A bot's approval can satisfy an Agentic Owners policy: one the policy lists as a bot owner satisfies it even when it requires human review, and a delegated automation only when it does not. approvalSummary reads this pull request's own review records, not those of pull requests below it, so it holds whether or not any owner rule is listed: personApprovalCounted is whether Origin counts an approval a person gave with their own credentials, personApprovalAtHead is whether one was given on headSha, and approvals lists every counted approval with the requirements that credit it. An approval stays counted across pushes until it is dismissed or replaced, so one given on an earlier version is counted and reads atHead false. A caller that cannot read the pull request's reviews still gets every satisfiedBy.kind, personApprovalCounted and personApprovalAtHead, and no approver: approvalSummary.identitiesWithheld is then reviews\_read\_required, and approvals is left out there and on every satisfiedBy, which says nothing about whether an approval counts. requirements covers everything a merge enforces, read from the evaluation merge\_pull\_request runs: when every requirement is satisfied, a merge of this head is not refused for a rule, a blocker or a bypass it would have to ask for; the merge queue's own state is not part of it. A status\_checks requirement is one required status checks rule, with every check it requires in checks: its name, its status at headSha (passing, pending, failing, action\_required, missing when no run reported at this head, or never\_passes for the Code Review Gate, which is not a status check) and the run's detailsUrl when it has one and you can read the repository's checks. When a check reads never\_passes, do not rerun it or try to fix it: tell the person that the rule has to stop requiring that check. A blocker requirement is any other mergeability blocker, such as a draft, a merge conflict, a requested change, an unresolved review thread, a branch behind its base, a stack that needs a restack or a merge freeze, with its kind in blockerKind. A ruleset\_bypass requirement is a rule that fails and that only your ruleset bypass lifts; it stays unsatisfied, since a merge has to ask for the bypass. Requirements of open pull requests below this one carry their own pullNumber. actors pages the users and bots who can clear each open requirement, and excludedFrom says why someone cannot, such as being the author. Policies name users by @handle and group rosters by user\_ id, so one person can appear once each way. completeness is complete, partial or pending, and incomplete says what is missing. Owners named by email are withheld. Pass expectedHeadSha to be refused if the head has moved. Call it once per pull request in a stack.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read` |

### get\_pull\_request\_requirements parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes | Pull request number |
| `expectedHeadSha` | string | No | Refuse with a conflict unless Origin evaluated this head commit |
| `pageSize` | number | No | Actors per page |
| `pageToken` | string | No |  |

### get\_pull\_request\_requirements limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.

### get\_pull\_request\_requirements returns

`pullRequest`, `headSha`, `evaluatedAt`, `completeness`, `incomplete` (at most 50), `mergeability`, `humanReviewRequired`, `approvalSummary`, `requirements` (at most 200), `groups` (at most 100), `actors` (paged), `nextPageToken`

## get\_pull\_request\_attachment

Fetch one image, recording, or file attached to an Origin-hosted pull request. url is a media URL exactly as pull\_request\_read returns it in the description, a review, or a comment: a cursor.com user-attachments URL, a legacy upload-bucket URL, a cloud agent artifact share link (cursor.com/artifacts/c/art-…), a cloud agent's artifact page (cursor.com/agents/\<agent id>/artifacts?path=…, the way an agent links its screen recordings), or a cloud agent's media URL (cursor.com/api/origin-cereal/graphite/background-agents/\<owner>/\<repo>/cursor/\<agent id>/artifact-content?absolutePath=…, the way an agent embeds its screenshots, naming a file under its artifacts directory or in an agent store it mounts), which must name this pull request's repository. Only those shapes are accepted, and the URL must appear in that pull request's text; no other URL is ever fetched. A share link is served while its share stands; an agent's artifact page or media URL is served only to a user who may view that agent, for an agent that worked in this repository. An image of at most 3 MiB is returned as an image content block beside the JSON summary (delivery inline, with contentType and byteLength). A larger image, a recording, or another file is answered with delivery url: fetchUrl serves the bytes without further credentials, until expiresAt when the URL is signed, and reason says why (video, too\_large, or not\_an\_image); hand a recording's fetchUrl to whatever watches video for you. kind is image, video, or file.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:pull_requests:read`, `repository:pull_requests:reviews:read` |

### get\_pull\_request\_attachment parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `url` | string | Yes | Attachment URL exactly as pull\_request\_read returns it in the description, a review, or a comment of this pull request |

### get\_pull\_request\_attachment limits

* `url` must be set.
* `url` is at most 2048 characters.

### get\_pull\_request\_attachment returns

`url`, `kind`, `delivery`, `contentType`, `byteLength`, `fetchUrl`, `expiresAt`, `reason`

## upload\_pull\_request\_attachment

Upload one image or video for an Origin-hosted repository's pull requests and return url, a cursor.com user-attachments URL that only readers of the repository can open. Write it into a description, review, or comment: an image as `![alt](url)`, a video as the bare url on its own line. content is the file's bytes in standard base64. fileName's extension sets the kind, an image (.gif, .jpeg, .jpg, .png, .webp) up to 10 MB or a video (.mov, .mp4, .webm) up to 100 MB, and Origin checks the file's bytes against that kind. The whole MCP request is limited to 1 MiB, so a file sent through this tool can be at most about 750 KiB before encoding. Needs write access to the repository's pull requests.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | No | No | `repository:pull_requests:write` |

### upload\_pull\_request\_attachment parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `fileName` | string | Yes | File name with its extension, such as screenshot.png |
| `content` | string | Yes | The file's bytes in standard base64 |

### upload\_pull\_request\_attachment returns

`url`

## create\_pull\_request

Create a pull request from an already-pushed branch. To stack it, pass parentPullNumber: the base becomes that pull request's head branch (any other base is rejected), and head must have been built on that branch, meaning the two share a commit beyond the parent's own base. A head built off trunk or from unrelated history is rejected with the rebase to run. A head that has since fallen behind the parent is accepted and the response carries needsRestack, because the pull request cannot land until it is restacked; this tool never restacks. stackParent is the stored parent's number, read back after the create.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | No | No | `repository:pull_requests:write` |

### create\_pull\_request parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `title` | string | Yes |  |
| `head` | string | Yes | Already-pushed source branch |
| `base` | string | No | Target branch the pull request merges into. Required without parentPullNumber; with it, omit this or name the parent's head branch. |
| `body` | string | No |  |
| `draft` | boolean | No |  |
| `parentPullNumber` | number | No | Pull request to stack on, by number. Its head branch becomes the base, and head must have been built on that branch. |

### create\_pull\_request returns

`number`, `title`, `state`, `draft`, `head`, `base`, `stackParent`, `needsRestack`, `webUrl`

## update\_pull\_request

Update a pull request's title, description, and lifecycle through the public fields. Omit title or body to leave that field unchanged; pass an empty body to clear the description. Lifecycle is state (open or closed) plus draft, sent independently: state closed closes and ignores draft; state open reopens, and without draft true marks ready and publishes an existing draft; draft true reopens as a draft, alone or together with state open; draft false marks ready and reopens a closed pull request. Send one lifecycle field, both, or neither, so a metadata-only update is valid. Metadata and lifecycle together send one public UpdatePullRequest. Origin applies present fields in its documented order; a failure can leave some fields applied, so re-read after an error. merged is not writable, and ready is draft false or state open rather than a state value.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | No | No | `repository:pull_requests:write` |

### update\_pull\_request parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `title` | string | No | New title. Omit to leave unchanged. |
| `body` | string | No | New description. Omit to leave unchanged. Pass "" to clear. |
| `state` | "open" | "closed" | No | open or closed. Omit to leave unchanged. |
| `draft` | boolean | No | Draft flag. Omit to leave unchanged. |

### update\_pull\_request limits

* `state` is one of `open`, `closed`.

### update\_pull\_request returns

`number`, `title`, `body`, `state`, `draft`, `webUrl`

## update\_pull\_request\_base

Retarget a pull request's base branch, stack it on another pull request, or move it off its stack. With parentPullNumber, the base becomes that pull request's head branch and the stack parent is set in the same update. With base, the pull request is retargeted to that branch: the head branch of an open pull request makes that pull request the parent, and the default branch or a branch with no open pull request moves it off its stack. Stacking is allowed only when this pull request's branch was built on the parent, meaning the two share a commit beyond the parent's own base; a branch built off trunk or from unrelated history is rejected with the rebase to run. A branch that has fallen behind the parent is accepted and the response carries needsRestack, because the pull request cannot land until it is restacked. This tool stacks and unstacks but never restacks: no commit is rebased or replayed. Returns the stored base and head refs, plus stackParent when stacked.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | Yes | No | `repository:pull_requests:write` |

### update\_pull\_request\_base parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `base` | string | No | Branch to retarget onto. The default branch or a branch with no open pull request unstacks; the head branch of an open pull request stacks on it. Send this or parentPullNumber. |
| `parentPullNumber` | number | No | Pull request to stack on, by number. Its head branch becomes the base. Send this or base. |

### update\_pull\_request\_base returns

`number`, `base`, `head`, `stackParent`, `needsRestack`

## merge\_pull\_request

Merge a pull request, or a stack up to and including it. On a stacked pull request this lands every open pull request from the stack root through this one in one commit (one squash commit with squash, one merge commit otherwise); Origin checks every member first and lands nothing if one is blocked. Where a merge queue owns the branch, a single pull request is queued instead, and nothing lands yet. If Origin queues a stack as one merge queue entry instead, its members land in one commit or none do. When the call queues, mergeCommitSha and mergedPrefix are empty, because nothing has landed yet. To land a stack one pull request at a time, merge the lowest open one each time; each becomes its own commit, and the ones above usually need a restack after each landing. Requires the expected head SHA of this pull request. Optional mergeMethod (merge or squash); omit it and Origin picks a method the repository accepts. mergedPrefix lists every pull request that landed. Pull requests above the target stay open; skippedDescendants is currently always empty.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Destructive | Yes | No | `repository:contents:write` |

### merge\_pull\_request parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `expectedHeadSha` | string | Yes |  |
| `mergeMethod` | "merge" | "squash" | No | merge or squash. Omit for the repository default. |

### merge\_pull\_request limits

* `expectedHeadSha` must be set.
* `mergeMethod` is one of `merge`, `squash`.

### merge\_pull\_request returns

`mergeCommitSha`, `mergedPrefix` (at most 200), `skippedDescendants` (at most 100)

## create\_pull\_request\_review

Submit a comment, approval, or request-changes review on a pull request. Inline review comments are unsupported.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### create\_pull\_request\_review parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `event` | string | Yes | COMMENT, APPROVE, or REQUEST\_CHANGES |
| `body` | string | No |  |
| `versionNumber` | number | No | Pull request version. Omit or 0 for latest |

### create\_pull\_request\_review limits

* `event` is one of `COMMENT`, `APPROVE`, `REQUEST_CHANGES`.

### create\_pull\_request\_review returns

`id`, `state`, `body`

## update\_pull\_request\_review

Correct the body of an existing pull request review.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### update\_pull\_request\_review parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `reviewId` | string | Yes |  |
| `body` | string | Yes |  |

### update\_pull\_request\_review returns

`id`, `state`, `body`

## dismiss\_pull\_request\_review

Dismiss a submitted approve or request-changes review. Use it to clear your own request for changes once it no longer applies; a bot can dismiss only its own reviews, and cannot clear its request for changes on a pull request written by the person it acts for.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Destructive | Yes | No | `repository:pull_requests:reviews:write` |

### dismiss\_pull\_request\_review parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `reviewId` | string | Yes |  |
| `message` | string | Yes | Reason recorded with the dismissal |

### dismiss\_pull\_request\_review returns

`id`, `state`, `dismissal`

## create\_pull\_request\_comment

Create a general discussion comment on a pull request.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### create\_pull\_request\_comment parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `body` | string | Yes |  |

### create\_pull\_request\_comment returns

`id`, `body`

## create\_pull\_request\_inline\_comment

Create a file-level, single-line, or line-range inline comment, optionally against a specific pull request version.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### create\_pull\_request\_inline\_comment parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `body` | string | Yes |  |
| `anchor` | object | Yes |  |
| `anchor.kind` | string | Yes | file, line, or range |
| `anchor.path` | string | Yes | Diff path. Deleted path for deletions; head path otherwise |
| `anchor.side` | string | No | left or right. Required for line and range; omit for file |
| `anchor.startLine` | number | No | 1-based first line. Required for line and range |
| `anchor.endLine` | number | No | Inclusive last line. Required for range; omit otherwise |
| `versionNumber` | number | No | Pull request version. Omit or 0 for latest |

### create\_pull\_request\_inline\_comment limits

* A line range covers at most 500 lines.

### create\_pull\_request\_inline\_comment returns

`threadId`, `id`, `path`, `line`, `body`

## reply\_pull\_request\_review\_thread

Reply to an existing review thread by pull request number and thread ID.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### reply\_pull\_request\_review\_thread parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes | Number of the pull request the thread is on |
| `threadId` | string | Yes | Thread to reply to, from threadId on pull\_request\_read comments |
| `body` | string | Yes |  |

### reply\_pull\_request\_review\_thread limits

* `threadId` must be set.

### reply\_pull\_request\_review\_thread returns

`id`, `threadId`, `body`, `createdAt`, `updatedAt`

## update\_pull\_request\_review\_thread

Resolve or reopen a review thread by thread ID.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | Yes | No | `repository:pull_requests:reviews:write` |

### update\_pull\_request\_review\_thread parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `threadId` | string | Yes | Thread to resolve or reopen, from threadId on pull\_request\_read comments |
| `resolved` | boolean | Yes | True resolves the thread; false reopens it |

### update\_pull\_request\_review\_thread limits

* `threadId` must be set.

### update\_pull\_request\_review\_thread returns

`threadId`, `resolved`

## update\_pull\_request\_comment

Correct an existing pull request comment body.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### update\_pull\_request\_comment parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `commentId` | string | Yes | Stable comment id from pull\_request\_read with view comments |
| `body` | string | Yes |  |

### update\_pull\_request\_comment returns

`id`, `body`, `threadId`, `createdAt`, `updatedAt`

## update\_pull\_request\_labels

Replace every label on a pull request with the provided names. Each name must be an existing repository label, spelled exactly, including case; this tool never creates labels. For a label that does not exist yet, call create\_label first, then call this tool. Omitted labels are removed. An empty list removes all labels.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | No | No | `repository:pull_requests:write` |

### update\_pull\_request\_labels parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `labels` | string\[] | Yes | Complete replacement label names. Omitted names are removed. An empty list removes all labels. |

### update\_pull\_request\_labels limits

* `labels` takes at most 100 items.

### update\_pull\_request\_labels returns

`labels` (at most 100)

## create\_label

Create a repository label so update\_pull\_request\_labels can apply it. label is the name: 1-50 characters, trimmed, and unique in the repository by exact, case-sensitive spelling, so Bug and bug are different labels; reuse an existing label that differs only in case instead of creating another. color is six hex digits with an optional leading #, such as d73a4a; it defaults to ededed. description is optional, at most 255 characters. A name that already exists returns a conflict; apply that label instead.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes | No | No | `repository:labels:write` |

### create\_label parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `label` | string | Yes | Label name to create, 1-50 characters |
| `color` | string | No | Six hex digits, optional leading #; defaults to ededed |
| `description` | string | No | Label description, at most 255 characters |

### create\_label limits

* `label` must be set.

### create\_label returns

`name`, `color`, `description`

## request\_pull\_request\_reviewers

Request reviewers on a pull request. users take a public user\_… id or email and groups a grp\_… id, qualified slug, or slug. reviewers take \{ kind, id } entries, the shape this tool returns: kind user, group, or service\_account, with a user\_…, grp\_…, or sa\_… id; a service\_account must be a bot whose owner is on the repository's team, and a personal bot may not review a pull request its owner authored. Returns the reviewers this call requested, each with displayName and handle when Origin resolves them; a group's are its name and organization/slug from the repository's reviewer roster.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### request\_pull\_request\_reviewers parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `users` | string\[] | No | User identifiers: public user\_… id or email |
| `groups` | string\[] | No | Group identifiers: public grp\_… id, qualified slug, or slug |
| `reviewers` | object\[] | No | Reviewers by kind and public id, the shape this tool and pull\_request\_read return; a service\_account is the sa\_… id of a bot whose owner is on the repository's team |

### request\_pull\_request\_reviewers limits

* `users` takes at most 100 items.
* `groups` takes at most 100 items.
* `reviewers` takes at most 100 items.

### request\_pull\_request\_reviewers returns

`reviewers` (at most 100)

## remove\_pull\_request\_reviewers

Remove requested reviewers from a pull request. users take a public user\_… id or email and groups a grp\_… id, qualified slug, or slug. reviewers take \{ kind, id } entries, the shape request\_pull\_request\_reviewers returns: kind user, group, or service\_account, with a user\_…, grp\_…, or sa\_… id. Removing a reviewer that is not requested, including a bot that does not exist, does nothing.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:pull_requests:reviews:write` |

### remove\_pull\_request\_reviewers parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `number` | number | Yes |  |
| `users` | string\[] | No | User identifiers: public user\_… id or email |
| `groups` | string\[] | No | Group identifiers: public grp\_… id, qualified slug, or slug |
| `reviewers` | object\[] | No | Reviewers by kind and public id, the shape request\_pull\_request\_reviewers and pull\_request\_read return |

### remove\_pull\_request\_reviewers limits

* `users` takes at most 100 items.
* `groups` takes at most 100 items.
* `reviewers` takes at most 100 items.

### remove\_pull\_request\_reviewers returns

`status`: one of `completed`.

## checks\_read

Read checks for one target in an Origin-hosted repository: a pull request, commit, suite, or run. A top-level ref, sha, or pull number is accepted in place of target. Rollup covers materialized check runs on the current page only and is omitted when nextPageToken is present. A run with isRerequestable can be run again with rerun\_checks. Does not fetch external provider logs.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:checks:read`, `repository:pull_requests:read` |

### checks\_read parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `target` | object | Yes |  |
| `target.type` | string | Yes | pull\_request, commit, suite, or run |
| `target.number` | number | No | Pull request number, for a pull\_request target |
| `target.sha` | string | No | Commit SHA, for a commit target |
| `target.checkSuiteId` | string | No | Check suite id, for a suite target |
| `target.checkRunId` | string | No | Check run id, for a run target |
| `pageSize` | number | No |  |
| `pageToken` | string | No |  |

### checks\_read limits

* `pageSize` defaults to 30 and is at most 100.
* Pass the previous response's `nextPageToken` as `pageToken` to read the next page.
* `target.type` is one of `pull_request`, `commit`, `suite`, `run`.

### checks\_read returns

`rollupStatus`, `failing` (paged), `suites` (paged), `runs` (paged), `nextPageToken`

## rerun\_checks

Ask the CI app that reported a check run to run it again. Use it after checks\_read shows a failure that looks like infrastructure trouble or a flaky test, not a problem in the change; investigate instead of re-running a check the change breaks or one whose re-run failed too. target takes the same shapes as checks\_read. A run target re-requests that one run. A pull\_request, commit, or suite target re-requests every run there that checks\_read lists in failing and whose app declared it re-requestable (isRerequestable), at most 20 per call. Origin re-requests a run only when it is completed, is the latest run of its check, and is on the current head of an open pull request, with one re-request outstanding per run at a time. rerequested lists the runs this call re-requested: each reads status rerequested, which is pending and blocks a merge that requires it, until its app posts a new run, so follow it with checks\_read. skipped lists the failing runs this call did not re-request, each with a message and a reason: not\_rerequestable when its app does not accept re-runs, otherwise the error category Origin refused it with. truncated means the lists leave failing runs out; call again while calls keep re-requesting runs. For a run target, a refusal is the tool's error: not\_found, or conflict when the run is still running, its app does not accept re-runs, it already has a re-request outstanding, or it is not on the current head of an open pull request. Other targets stop at a refusal that would repeat for every run, such as a permission or quota error or a commit that is not the current head of an open pull request; it is the tool's error when nothing was re-requested. Needs repository contents write, the same access as pushing.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Writes content other people see | No | No | `repository:contents:write`, `repository:checks:read`, `repository:pull_requests:read` |

### rerun\_checks parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `target` | object | Yes |  |
| `target.type` | string | Yes | pull\_request, commit, suite, or run |
| `target.number` | number | No | Pull request number, for a pull\_request target |
| `target.sha` | string | No | Commit SHA, for a commit target |
| `target.checkSuiteId` | string | No | Check suite id, for a suite target |
| `target.checkRunId` | string | No | Check run id, for a run target |

### rerun\_checks limits

* `target.type` is one of `pull_request`, `commit`, `suite`, `run`.

### rerun\_checks returns

`rerequested` (at most 20), `skipped` (at most 100), `reason`, `message`, `truncated`

## list\_rulesets

List the rulesets on an Origin-hosted repository as summaries: id, name, kind, enforcement, included and excluded ref name patterns, the rule types present, and the bypass actor count. Rulesets past the cap are dropped and truncated is set. get\_ruleset reads one ruleset in full.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:rulesets:read` |

### list\_rulesets parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |

### list\_rulesets returns

`rulesets` (at most 100), `id`, `name`, `kind`, `enforcement`, `includedRefNames` (at most 64), `excludedRefNames` (at most 64), `ruleTypes` (at most 50), `bypassActorCount`, `truncated`

## get\_ruleset

Read one ruleset on an Origin-hosted repository by its id from list\_rulesets: name, description, kind, enforcement, included and excluded ref name patterns, each rule as its ruleType and JSON parameters, and each bypass actor as its kind (user, group, or app), id, and bypassMode. A group is a Grok Build organization group, named by its grp\_… id; a pull\_request rule's requiredReviewers name their groups the same way.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:rulesets:read` |

### get\_ruleset parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |
| `rulesetId` | string | Yes | Ruleset id from list\_rulesets |

### get\_ruleset returns

`id`, `name`, `description`, `kind`, `enforcement`, `includedRefNames` (at most 64), `excludedRefNames` (at most 64), `rules` (at most 50), `ruleType`, `parameters`, `bypassActors` (at most 100), `bypassMode`

## get\_repository\_access

Read who can access an Origin-hosted repository. teamAdmins and teamMembers are the team floor. grants has one row per user or group principal with its kind, id, display name (omitted for a user with no name), and policy names: namespacePolicy is the inherited floor, repoPolicy the repository override, and effectivePolicy the broader of the two. A layer with no grant is omitted. Grants past the cap are dropped and truncated is set.

| Access | Asks for confirmation | On the read-only endpoint | Required scopes |
| --- | --- | --- | --- |
| Read-only | No | Yes | `repository:settings:read` |

### get\_repository\_access parameters

| Name | Type | Required | Description |
| --- | --- | --- | --- |
| `owner` | string | Yes | Origin namespace (owner) slug, taken from list\_namespaces or an earlier Origin result. A GitHub owner or org name is not an Origin namespace unless list\_namespaces returns it. |
| `name` | string | Yes | Origin repository name within that namespace |

### get\_repository\_access returns

`teamAdmins`, `teamMembers`, `grants` (at most 100), `kind`, `id`, `display`, `namespacePolicy`, `repoPolicy`, `effectivePolicy`, `truncated`
