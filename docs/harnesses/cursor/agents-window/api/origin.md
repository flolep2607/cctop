#### API

# Origin API

> [!WARNING]
>
> Origin is in Early Beta and subject to change. Review the OpenAPI specification when updating an integration.

Origin is Grok Build's code forge. Its public REST API lets apps and tools work with Origin repositories, commits, checks, pull requests, and app installations.

* Origin Apps authenticate with app JWTs and installation access tokens. See [Authentication](#authentication).
* View the full [OpenAPI specification](/build/agents-window/api/origin/openapi.yaml) for detailed schemas and examples.
* Agents can load the [llms.txt index](/build/agents-window/api/origin/llms.txt) or the complete reference as Markdown at [llms-full.txt](/build/agents-window/api/origin/llms-full.txt).

## Overview

Origin apps implement an OAuth-style installation consent and GitHub App–style authentication model:

1. The app signs a short-lived EdDSA JWT with its Ed25519 private key.
2. The app exchanges that JWT and an installation ID for a short-lived installation access token (`oit_…`).
3. The installation token calls repository APIs and authenticates Git over HTTPS within the installation's approved repositories and scopes.
4. Origin sends signed webhook deliveries to the app's registered webhook URL.

### Base URL

```text
https://api.cursor.com/v1/origin
```

Endpoint paths in the [reference](#endpoint-reference) include the full `/v1/origin` prefix.

### Protocol conventions

Requests and responses use `application/json`. JSON field names are **camelCase**. Timestamps are RFC 3339 strings. Protobuf 64-bit integers, including pull request numbers and version numbers, are encoded as JSON strings.

Responses carry fields that sit at their default value rather than dropping them, so a `false` boolean, a `0` number, an empty string, and an empty array are all present in the body. Read the value itself instead of treating a missing key as the default. Fields documented as absent or omitted are optional in the contract and stay out of the body when they are unset.

### Preview

Some surface is published in preview. It appears in this reference and the spec, but its shape can change before it's generally available. The [OpenAPI specification](/build/agents-window/api/origin/openapi.yaml) marks it `x-cursor-visibility: PREVIEW`. The marker can sit on an operation, a parameter, a schema, or a single field, so a stable operation can still return a preview field. Endpoints in preview carry a **Preview** badge in this reference. Treat preview fields as optional and don't build a hard dependency on their shape.

## Getting started

### Origin access

* Browse [Origin on the web](https://cursor.com/codebase).
* Manage apps in [Origin's app settings](https://cursor.com/codebase/settings/apps).
* [Generate an app signing key](#generate-an-app-signing-key) and register only the public key.

### Origin CLI

Install the Origin CLI and sign in:

```bash
curl -fsSL https://downloads.cursor.com/origin/install.sh | sh
origin auth login
```

Clone an existing repository:

```bash
origin repo clone '{ownerSlug}/{repoName}'
# or use git directly
git clone 'https://origin.cursor.com/{ownerSlug}/{repoName}.git'
```

Apps clone using [Git HTTPS authentication](#git-https-authentication) with an installation access token, not a user login.

## Installation

Send a customer workspace admin to:

```text
https://cursor.com/codebase/apps/install
  ?client_id=APP_ID
  &scope=SPACE_SEPARATED_SCOPES
  &redirect_uri=REGISTERED_CALLBACK
  &state=RANDOM_ANTI_FORGERY_VALUE
  &summary=SHORT_REASON_FOR_ACCESS
  &include_granted_scopes=true
```

| Parameter | Required | Description |
| --- | --- | --- |
| `client_id` | Yes | Origin App ID. |
| `scope` | Yes, unless `use_default_scopes` is `true` | Space-separated scopes. `repository:metadata:read` is added automatically, and so is `repository:members:read` when the app's `defaultScopes` include it. |
| `redirect_uri` | Yes for partner-initiated installs | Exact registered callback URI. |
| `state` | Strongly recommended | Random anti-forgery value echoed as the `state` claim of the [installation receipt](#installation-receipt). Generate it before redirecting and verify the claim on callback. |
| `summary` | No | Short explanation displayed during consent. |
| `include_granted_scopes` | No | When `true`, retain existing grants and request only additions. |
| `use_default_scopes` | No | When `true`, request the app's `defaultScopes` instead of a `scope` list. The consent page refuses a link that sends both. |

The workspace admin chooses the target owner, approved scopes, and either all repositories or selected repositories. The customer, not the app, controls repository access.

After approval, Origin redirects to the registered callback:

```text
https://ci.example.com/origin/callback?installation_id=i_01...&installation_receipt=RECEIPT_JWT&state=ORIGINAL_VALUE
```

The redirect carries `state` only when the install URL did. Verify the [installation receipt](#installation-receipt), then store the installation ID from its `sub` claim rather than trusting the `installation_id` query parameter. You need it whenever you mint an installation access token.

Installations use one of two repository-selection modes:

* `all`: the installation can access every repository owned by the selected target.
* `selected`: the installation can access only repositories selected by the workspace admin.

Both modes cover mirrored repositories as well as native Origin ones, so a mirror appears in `GET /installation/repos` and can be selected. A mirror is read-only for the installation: see [Mirrored repositories](#mirrored-repositories).

Use `GET /installation/repos` with an installation token to discover the repositories available to that installation. App JWT endpoints can list, inspect, and delete the app's installations. Deleting an installation prevents new tokens from being minted.

### Installation receipt

`installation_receipt` is a short-lived compact JWT signed by Origin. It proves the installation approval came from Origin rather than a forged redirect and carries everything the callback needs. Grok Build refuses to redirect without one, so external callbacks always carry it.

JOSE header:

```json
{
  "alg": "EdDSA",
  "kid": "origin-key-id",
  "typ": "origin-installation-receipt+jwt"
}
```

Claims:

```json
{
  "iss": "https://api.cursor.com/v1/origin",
  "aud": "app_01...",
  "sub": "i_01...",
  "namespace_id": "ns_01...",
  "iat": 1786465200,
  "exp": 1786465500,
  "jti": "RECEIPT_UUID",
  "installedBy": {
    "id": "user_01...",
    "email": "installer@example.com",
    "displayName": "Jane Doe"
  },
  "state": "ORIGINAL_VALUE"
}
```

* `aud` is your app ID and `sub` is the installation ID to use when minting installation access tokens.
* `namespace_id` is the stable ID of the namespace the app was installed into.
* `installedBy` identifies the user who performed this install or re-consent. It describes the current action, so on a re-consent it can differ from the durable `installedBy` on [Get App Installation](#get-app-installation). It carries `displayName` when the account has a name, and never carries `handle`; read the handle from a REST response or a webhook payload instead.
* Receipts expire five minutes after issuance. `jti` is unique per receipt.
* `state` is present only when the install URL carried a non-empty `state`, and echoes that value. Match it against the anti-forgery value you generated before redirecting.

Verify the receipt before trusting the callback: resolve the signing key from the [JWKS](#discovery-and-signing-keys) by the `kid` header, require `alg` `EdDSA` and `typ` `origin-installation-receipt+jwt`, and validate the signature, `iss`, `aud`, and `exp`. Reject the callback when verification fails.

The receipt is not an installation access token. Never send it as a Bearer credential; mint installation tokens through [Create Installation Access Token](#create-installation-access-token) instead.

## Authentication

Send REST credentials with the Bearer scheme. Each endpoint's **Auth** badges list the credential types it accepts:

```bash
curl --request GET \
  --url https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME \
  --header "Authorization: Bearer $ORIGIN_BEARER_TOKEN"
```

> [!NOTE]
>
> Grok Build API keys are not Origin Bearer tokens. For user-authenticated requests, use the [Origin CLI](#user-authenticated-cli-requests), which exchanges a personal user API key for the short-lived access token that Origin accepts. Do not put a Grok Build API key directly in the `Authorization` header.

Origin enforces your team's [IP allowlist](/build/agents-window/security/network-controls#ip-allowlist). See [IP allowlist on Origin](/build/agents-window/security/network-controls#origin) for which teams' lists a request must pass and how installed apps get through.

### Generate an app signing key

Origin Apps authenticate with an Ed25519 key pair. Generate the pair locally, then register only the public key in [Origin's app settings](https://cursor.com/codebase/settings/apps). An app can hold up to 10 active signing keys.

> [!WARNING]
>
> The private key must stay secret. Do not upload it, paste it into app settings, commit it to a repository, or share it. Store it in a secrets manager. Grok Build stores only the public key.

Create a PKCS#8 private key and a PEM SPKI public key with OpenSSL:

```bash
openssl genpkey -algorithm ED25519 -out origin-app-private.pem
openssl pkey -in origin-app-private.pem -pubout -out origin-app-public.pem
```

The public key file starts with `-----BEGIN PUBLIC KEY-----`. Paste that PEM when you add a signing key. Use the matching private key only to [sign app JWTs](#app-jwt).

### App JWT

Sign a short-lived JWT with the Ed25519 private key paired with one of the app's active signing keys. Generate that pair as described in [Generate an app signing key](#generate-an-app-signing-key).

JOSE header:

```json
{
  "alg": "EdDSA",
  "kid": "app_01...",
  "typ": "JWT"
}
```

Claims:

```json
{
  "iss": "app_01...",
  "aud": "origin-apps",
  "iat": 1782928800,
  "exp": 1782929100
}
```

Set `iss` and `kid` to the app ID. Use a lifetime of approximately five minutes.

```text
Authorization: Bearer APP_JWT
```

Use an app JWT for app-level operations such as reading app metadata, managing installations, minting installation tokens, and recovering webhook deliveries.

### Installation access token

Call [`POST /app/installations/{installationId}/access_tokens`](#create-installation-access-token) with an app JWT. Installation tokens begin with `oit_`.

```text
Authorization: Bearer oit_...
```

The response includes `expiresAt`. Mint tokens just in time, refresh them before expiration, treat them like passwords, and never log them.

A token expires at most 15 minutes after creation, and never later than the app JWT that requested it, so the five-minute JWT recommended above yields a token of at most five minutes. Read `expiresAt` and mint a new token when it passes rather than assuming a duration: Origin tokens are shorter-lived than GitHub App installation tokens, and an integration that reuses a token on GitHub's schedule fails once the token expires. Sign the JWT with a later `exp` when a job needs the full 15 minutes, as the [CloneKit CI recipe](/build/agents-window/origin/clonekit-ci#mint-a-token-in-the-job) does.

Removing the installation, or deleting the app, invalidates its installation tokens before `expiresAt`. The REST API and Git over HTTPS then reject the token with `401`. Do not retry with the same token; the app must be reinstalled before it can mint a working one.

An installation token cannot exceed the installation's approved scopes or repository access. You can attenuate a token to fewer `scopes` or `repositoryIds`. Empty or omitted arrays inherit the complete installation grant.

Use installation tokens for repository-scoped operations, including pull requests, check-run writes, and [Git over HTTPS](#git-https-authentication).

To act as a member of the installation's namespace instead of as the app, mint an installation user token. See [Acting on behalf of users](/build/agents-window/api/origin/acting-as-users).

### Git HTTPS authentication

Installation access tokens authenticate Git over HTTPS. The Git endpoint uses HTTP Basic authentication: the password is the installation token, and the username is `x-access-token`. Bearer credentials belong on the REST API; Git HTTPS rejects them.

Mint a token from [Create Installation Access Token](#create-installation-access-token) immediately before the Git operation. Tokens expire after at most 15 minutes.

Clone, fetch, and pull require [`repository:contents:read`](#scopes). Push requires [`repository:contents:write`](#scopes). The token must include the target repository in its grant.

Pushing also requires the repository's owner to be eligible to write to Origin, the same requirement [Create Repo](#create-repo) carries. A user owner must be on a Premium, Super, or Ultra plan, or on a legacy Start, Pro, Pro Student, Pro+, or Ultra plan. A team owner must have an active paid team plan, must not be on Privacy Mode (Legacy), and must not have Origin turned off by a team admin. A push to a repository whose owner is ineligible returns `403`. Clone, fetch, and pull do not carry this requirement.

Read `cloneUrl` from [Get Repo](#get-repo) or [List App Installation Repositories](#list-app-installation-repositories). Both the GitHub-shaped path (`https://origin.cursor.com/OWNER_SLUG/REPO_NAME.git`) and the legacy `/git/` path clone.

```bash
git clone "https://x-access-token:${INSTALLATION_TOKEN}@origin.cursor.com/OWNER_SLUG/REPO_NAME.git"
```

Embedding the token in the URL stores it in `.git/config`. After a successful clone, rewrite the remote so later commands do not reuse an expired secret:

```bash
git remote set-url origin "https://origin.cursor.com/OWNER_SLUG/REPO_NAME.git"
```

To keep the token out of the remote URL, supply it through Git's credential helper:

```bash
git -c credential.helper="!f() { echo username=x-access-token; echo password=${INSTALLATION_TOKEN}; }; f" \
  clone "https://origin.cursor.com/OWNER_SLUG/REPO_NAME.git"
```

The Origin CLI credential helper is for user logins. App integrations pass the installation token as shown here. Treat the token like a password, never log it, and mint a fresh one before `expiresAt` when a job still needs Git access.

Git over HTTPS meters its own budget, separate from the REST budget in [Rate limits](#rate-limits). A charged Git response carries the same `X-RateLimit-Limit`, `X-RateLimit-Remaining`, and `X-RateLimit-Used` headers, with `X-RateLimit-Resource` set to `git` rather than `core`. Over-budget Git requests return `429` with `Retry-After` and `X-RateLimit-Reset`. Read the headers to pace a job rather than assuming a number; unmetered requests carry no rate-limit headers.

On a mirrored repository, an installation token clones, fetches, and pulls, and Origin rejects `git push` with `403`. See [Mirrored repositories](#mirrored-repositories).

### User-authenticated CLI requests

Use `origin api` for user-authenticated requests. For an interactive session, sign in through your browser:

```bash
origin auth login
origin api /repos/OWNER_SLUG/REPO_NAME/pulls
```

For a non-interactive session, provide a personal user API key from [Grok Dashboard → API Keys](https://grok.com/dashboard/api-keys):

```bash
export CURSOR_API_KEY="YOUR_PERSONAL_USER_API_KEY"
origin api /repos/OWNER_SLUG/REPO_NAME/pulls
```

The CLI exchanges the personal API key for a short-lived access token, then sends that token in the `Authorization` header. Do not send the API key itself to an Origin endpoint. App integrations should use app JWTs and installation access tokens instead.

### Discovery and signing keys

Origin publishes unauthenticated discovery metadata and its active signing keys. The same keys sign webhook deliveries and [installation receipts](#installation-receipt).

Discovery metadata identifies the issuer and `jwks_uri`:

```bash
curl https://api.cursor.com/v1/origin/.well-known/openid-configuration
```

```json
{
  "issuer": "https://api.cursor.com/v1/origin",
  "jwks_uri": "https://api.cursor.com/v1/origin/keys",
  "response_types_supported": ["id_token"],
  "subject_types_supported": ["public"],
  "id_token_signing_alg_values_supported": ["EdDSA"]
}
```

`/keys` returns active Ed25519 JWKs:

```bash
curl https://api.cursor.com/v1/origin/keys
```

```json
{
  "keys": [
    {
      "kty": "OKP",
      "crv": "Ed25519",
      "use": "sig",
      "alg": "EdDSA",
      "kid": "origin-key-id",
      "x": "PUBLIC_KEY_MATERIAL"
    }
  ]
}
```

Cache the JWKS. `/keys` sends `Cache-Control: public, max-age=600, stale-if-error=600`, so reuse a cached response for 10 minutes, then refresh; if a refresh fails, keep the last good keys for at most another 10 minutes before failing verification. Also refresh on a signature that no key verifies, which drops a retired key ID. Keys rotate weekly.

Webhook signatures do not carry a key ID, so verification should try each active Ed25519 key. Installation receipts carry the signing key's `kid` in their JOSE header, so receipt verification can resolve the key directly.

## Scopes

Request only the minimum scopes your app needs. `repository:metadata:read` and app or installation metadata access are granted automatically and should not be added separately to installation URLs.

| Scope | Allows |
| --- | --- |
| `repository:metadata:read` | Read repository metadata. Added automatically. |
| `repository:members:read` | Read a collaborator's permission on a repository. See user email addresses in pull request, review, comment, check run, requested reviewer, and merge eligibility responses. Filter pull requests by author email. |
| `repository:contents:read` | Read commits, branches, contents, comparison files, and low-level Git objects. Search file text. Download a repository archive. Clone, fetch, and pull over Git HTTPS. |
| `repository:contents:write` | Push over Git HTTPS. Merge pull requests and turn on their auto-merge. Create branches and commit file changes through the Git data endpoints. Re-request a check run. Restore a merged or closed pull request's head branch. Dismiss another reviewer's `request_changes` review, together with `repository:pull_requests:reviews:write`. |
| `repository:pull_requests:read` | Read pull requests, changed files, pull request commits, assigned labels, and merge eligibility. Refresh a pull request's test merge against the current tip of its base branch. |
| `repository:pull_requests:write` | Create and update pull requests. Record a pull request's current head and base branch tips as a new version. Assign and remove pull request labels. Turn off a pull request's auto-merge. |
| `repository:pull_requests:reviews:read` | Read pull request comments, comment threads, submitted reviews, and requested reviewers. |
| `repository:pull_requests:reviews:write` | Create and update comments; add and remove comment reactions; resolve and reopen comment threads; create, update, and dismiss reviews; request and remove reviewers. |
| `repository:checks:read` | Read check suites, runs, and check run annotations. |
| `repository:checks:write` | Create and update check suites and runs. Append check run annotations. |
| `repository:labels:read` | Read the label definitions a repository owns. |
| `repository:labels:write` | Create, update, and delete repository label definitions. Together with `repository:pull_requests:write`, create the missing labels a pull request is assigned with `createMissing`. |
| `repository:rulesets:read` | Read repository rulesets. |
| `repository:rulesets:write` | Create, update, and delete repository rulesets. |
| `repository:settings:read` | Read the grants held directly on a repository. |
| `repository:settings:write` | Update repository settings: the default branch, visibility, merge methods, and automatic head-branch deletion. Upsert and delete grants on a repository. |
| `repository:mirror:read` | Read a repository's mirror source and direction from `mirror` on [Get Repo](#get-repo). |
| `repository:mirror:sync` | Sync a mirrored repository from its upstream source. |
| `namespace:settings:read` | Read the grants held directly on an owner. Read the SSH certificate authorities an owner trusts and whether it requires certificates. |
| `namespace:settings:write` | Upsert and delete grants on an owner. Add and remove SSH certificate authorities and set whether the owner requires certificates. The certificate authority writes are carried by a Grok Build user credential. |
| `namespace:user_tokens:write` | Mint installation user tokens that act as a member of the installation's namespace. A token can't carry this scope. See [Acting on behalf of users](/build/agents-window/api/origin/acting-as-users). |
| `namespace:repositories:create` | Create repositories in the installation's namespace with [Create Repo](#create-repo). Only an installation with the `all` repository-selection mode can use it. |

Requesting a `:write` scope also grants the matching `:read` scope, so `repository:labels:write` covers `repository:labels:read` and you do not have to list both. The reverse does not hold: a read scope never grants writes.

The installation token can only narrow these grants. It cannot add a scope or repository the workspace admin did not approve.

Mirror-state changes sit outside this table. [Transition Repo Mirror](/build/agents-window/api/origin/migrations#transition-repo-mirror) and [Detach Repo Mirror](/build/agents-window/api/origin/migrations#detach-repo-mirror) take `repository:mirror:write` or `repository:mirror:delete`, which an app cannot request at installation: they are carried by a Grok Build user credential, and the caller must also administer the repository on the mirror's upstream source. [Get Mirror Transition Job](/build/agents-window/api/origin/migrations#get-mirror-transition-job) and [Get Active Mirror Transition Job](/build/agents-window/api/origin/migrations#get-active-mirror-transition-job), which read those transitions, take `repository:mirror:read`, which an installation access token can also carry.

Installation management sits outside it too. [Add App Installation Repositories](#add-app-installation-repositories) takes `namespace:installations:write`, which an app cannot request at installation: a namespace admin holds it on a Grok Build user credential, and the same credential kind that consented to the installation is the one that can extend it. [Delete Installation](#delete-installation) takes the same scope.

App management sits outside it for the same reason. [Create App](#create-app) takes `namespace:apps:create`, [List Namespace Apps](#list-namespace-apps) and [Get App](#get-app) take `namespace:apps:read`, and [Update App](#update-app), [Add App Signing Key](#add-app-signing-key), and [Revoke App Signing Key](#revoke-app-signing-key) take `app:settings:write`. A publisher holds these on a Grok Build user credential; an app cannot request them for itself.

The table covers the scopes an app requests at installation. To look up the scope a single operation requires, read its `x-origin-scopes` extension in the [OpenAPI specification](/build/agents-window/api/origin/openapi.yaml). That extension covers every operation, including the `app`, `installation`, and `namespace` scopes that come with the credential itself rather than from an installation grant. An operation whose scopes all come with the credential marks its extension `ambient: true`: there is nothing to request for it, and presenting the right credential is enough.

### Mirrored repositories

An installation uses every scope it holds on a native Origin repository. On a mirrored repository, only five scopes apply:

* `repository:metadata:read`
* `repository:members:read`
* `repository:contents:read`
* `repository:mirror:read`
* `repository:mirror:sync`

Every other scope returns `403` on that repository, whatever the workspace admin approved. Over the REST API, repository and contents reads, commit comparison, and [Sync Mirror](#sync-mirror) keep working, and Origin rejects pull requests, reviews, comments, checks, rulesets, and every write. Over Git HTTPS, clone, fetch, pull, and LFS download keep working, and Origin rejects push and LFS upload.

Changing a repository's mirror state is a user-credential operation rather than something an installation can do: [Transition Repo Mirror](/build/agents-window/api/origin/migrations#transition-repo-mirror) retries a mirror whose initial sync failed, and [Detach Repo Mirror](/build/agents-window/api/origin/migrations#detach-repo-mirror) disconnects the mirror for good, leaving a native repository.

Treat the `403` as authoritative rather than deciding from `mirror.status` whether writes are allowed.

## Rate limits

The Origin API uses a shared per-principal point budget that resets on a fixed one-minute window. Each authenticated principal kind has its own budget:

| Principal | Default budget |
| --- | --- |
| Installation access token | 3,000 points/minute |
| App JWT | 6,000 points/minute |
| Grok Build user or service account | 600 points/minute |

Every endpoint charges a fixed cost against that budget before the handler runs. Authentication and authorization failures are not charged.

| Cost | Operations |
| --- | --- |
| 0 | [Get Rate Limit](#get-rate-limit). Status only; does not consume points. |
| 1 | Most read endpoints, plus [Create Installation Access Token](#create-installation-access-token) |
| 5 | Ordinary writes, plus these heavier reads: [Get Commit](#get-commit), [List Commit Files](#list-commit-files), [List Comparison Files](#list-comparison-files), [List Pull Request Files](#list-pull-request-files), [Batch Get Pull Requests](#batch-get-pull-requests), [Get Repo Tarball](#get-repo-tarball), [Grep Contents](#grep-contents), and [Search Pull Requests](#search-pull-requests) |
| 10 | [Create App](#create-app), [Create Repo](#create-repo), [Create Commit From Files](#create-commit-from-files), [Merge Pull Request](#merge-pull-request), [Prepare Pull Request Merge Ref](#prepare-pull-request-merge-ref), [Get Pull Request Mergeability](#get-pull-request-mergeability), and [Transition Repo Mirror](/build/agents-window/api/origin/migrations#transition-repo-mirror) |

[Add Pull Request Labels](#add-pull-request-labels) and [Set Pull Request Labels](#set-pull-request-labels) also charge 5 points for each label that `createMissing` creates.

Grok Build can raise per-app minute budgets for design partners. Contact Grok Build if your integration needs a higher limit.

### Response headers

Charged responses and [Get Rate Limit](#get-rate-limit) include:

| Header | Description |
| --- | --- |
| `X-RateLimit-Limit` | Points available in the current window for this principal |
| `X-RateLimit-Remaining` | Points left in the current window |
| `X-RateLimit-Used` | Points consumed in the current window |
| `X-RateLimit-Reset` | Unix timestamp (UTC seconds) when the window resets |
| `X-RateLimit-Resource` | Always `core` for the shared public API budget |

`X-RateLimit-Reset` advertises a full 60-second window from the response time. The counter's window starts at the first charged request in a burst, not on a calendar-minute boundary.

### Exceeding the limit

When a request would exceed the budget, the API returns HTTP `429` with:

* `Retry-After`: seconds to wait before retrying, which is the seconds left in the window plus one, from `2` to `60`. It's `60` when Origin can't read the window.
* The same `X-RateLimit-*` headers, with `X-RateLimit-Remaining` set to `0`

```json
{
  "code": 8,
  "message": "Rate limit exceeded: 3000 points per minute for this installation. Retry after 60s.",
  "details": []
}
```

Wait for `Retry-After` before retrying. It can be shorter than the full window that `X-RateLimit-Reset` advertises. Use backoff with jitter when concurrent callers share one installation token.

### Checking remaining quota

Call [Get Rate Limit](#get-rate-limit) to read the current budget without consuming points. The response body mirrors the `X-RateLimit-*` headers for the shared `core` resource.

## Common conventions

### Pagination

Paginated endpoints accept:

* `pageSize`: defaults to 30 and is capped at 100.
* `pageToken`: opaque token returned by the preceding page. Do not inspect or construct it.

Responses use a resource-specific collection field and `nextPageToken`. It is empty when no next page exists. Public list responses do not include total counts. Page tokens are bound to their originating resource and filters. Restart pagination when filters change. Invalid or mismatched non-empty tokens return `400`.

Send the same `pageSize` on every request in a sequence, continuations included. Most list endpoints apply a `pageSize` sent with a page token to that page and keep the previous page size when it is omitted; their `pageToken` entries say so. The rest differ in what a page token remembers, so a constant `pageSize` gets the same page size from every endpoint.

### Errors

Errors use a Google RPC-style body:

```json
{
  "code": 5,
  "message": "resource not found",
  "details": []
}
```

Common HTTP statuses are `400`, `401`, `403`, `404`, `429`, `500`, and `503`. Some Git-database operations also return `409` for repository-state conflicts. See [Rate limits](#rate-limits) for `429` headers and retry behavior.

Use the HTTP status and `code` to branch on errors. Treat `message` as developer-facing text.

A `404` never distinguishes a resource that does not exist from one your app cannot reach. Read it as "not available to this installation" rather than as proof the resource is absent.

A `403` can also mean a team's [IP allowlist](/build/agents-window/security/network-controls#origin) refused the request's address. The error's `message` says so.

`details` carries typed entries: `google.rpc.BadRequest` field violations on an invalid argument, and a `google.rpc.RequestInfo` entry on every error. Origin can add detail types at any time, so ignore entries your integration does not recognize.

Every error response carries the request ID twice: in an `X-Request-ID` response header, and as a `google.rpc.RequestInfo` entry in `details`. Origin echoes the `x-request-id` you sent, or generates one when you send none. The `RequestInfo` entry is present even when `message` is an opaque internal error, so quote the request ID when you contact Grok Build about a failed call.

Unmatched paths under `/v1/origin`, and requests that use the wrong method on a known path, return this same body rather than a generic router error. The message names the method and path and never echoes the query string.

### IDs

Resource IDs are opaque strings with a type prefix, such as `app_…` for an app and `i_…` for an installation. Store and compare them as whole strings. Don't parse them, derive meaning from their characters, or rely on their sort order.

An ID stays the same for the life of its resource, while names and slugs can change. A repository keeps its ID across a rename, so key cached data on the ID rather than on `{ownerSlug}/{repoName}`, and address the repository by ID as described in [Repository paths](#repository-paths).

### Repository paths

Repository-scoped paths take the owner slug and repository name as `{ownerSlug}/{repoName}`. Both segments resolve case-insensitively, so any casing addresses the repository. Responses return the stored name and slug rather than the casing you sent, and Git HTTPS URLs resolve the same way. Compare repository names case-insensitively, and read the canonical casing from [Get Repo](#get-repo).

Every repository-scoped path also accepts the repository's stable ID in place of the pair: send `_` as the owner slug and the ID as the repository name, as in `GET /v1/origin/repos/_/REPO_ID`. Read the ID from the `id` field on [Get Repo](#get-repo). The sentinel `_` cannot be claimed as an owner slug, so the two forms never collide. In a Connect or JSON request, set `ownerSlug` to `_` and `name` to the ID.

The ID form survives a rename, which makes it the stable way to address a repository. It grants nothing on its own: after Origin resolves the ID to a repository, your app still needs the same scope on that repository. An ID your app cannot reach returns the same `404` body as an ID that does not exist, so a response never confirms that a repository exists. A malformed ID returns `400`. [Create Repo](#create-repo) takes an owner slug alone and rejects `_`.

### Resource references

Resource snapshots contain the resource's current fields. Container context uses compact references instead of duplicating complete resources:

* `RepositoryReference` identifies a repository.
* `PullRequestReference` identifies a pull request and nests its repository reference.
* `ThreadReference` identifies the thread containing a pull request comment.
* `OriginActor` identifies a public actor as one of `user`, `app`, or `serviceAccount`. Exactly one variant is present; read the identity from that variant. A `user` can carry `performedVia`, naming the app (`performedVia.app`) or the service account (`performedVia.serviceAccount`), such as the user's personal Grok bot, that acted on the user's behalf; the user is still the actor. See [Acting on behalf of users](/build/agents-window/api/origin/acting-as-users). A `serviceAccount`, including one in `performedVia`, carries its `id` and, when Grok Build can describe the account, a `type` naming the product it acts for and a `displayName`.
* A requested reviewer in the [pull request reviewer events](#pull-request-reviewer-events), and in `reviewers` on [List Pull Request Requested Reviewers](#list-pull-request-requested-reviewers) and [Request Pull Request Reviewers](#request-pull-request-reviewers), is one of `user`, `group`, or `serviceAccount`. Origin might add reviewer kinds, so ignore unknown fields when you decode a reviewer, and treat a reviewer with no variant you recognize as unknown rather than as an error.

A `user` actor's `email` is member information. In pull request, review, comment, check run, requested reviewer, and merge eligibility responses, it's an empty string unless the caller holds `repository:members:read` on the repository. Every other response and webhook payload that carries a `user` includes it.

An actor field is absent when the user or service account it names has been deleted, and requested-reviewer lists leave out a deleted user or group. A deleted service account named in `performedVia` still appears with its `id` alone, and so do an app that no longer exists and, in `reviewers`, a requested service account whose details can no longer be read.

## Check runs

Apps report CI results as check suites and check runs against a commit through [Post Check Run](#post-check-run) and [Batch Upsert Check Runs](#batch-upsert-check-runs), and read them back through the [Checks](#checks) endpoints. This section defines the terms those endpoints share: which attempt is current, how Origin orders and reports writes, and how timestamps and deadlines behave.

### Attempts and the current attempt

Each `(actor, key, externalId, baseSha)` reported against a commit is one suite attempt, and each `(suite, key, externalId)` within it is one run attempt. A post without `baseSha` addresses the base-agnostic attempt, so the same `externalId` posted against a second base, or with and without a base, starts a separate attempt. Reusing an `externalId` with the same base updates that attempt in place; a new `externalId` starts a new attempt and keeps the earlier one as history. Superseded attempts stay readable by id through [Get Check Suite](#get-check-suite) and [Get Check Run](#get-check-run).

Where the API shows a commit's current checks, in [List Check Suites For Commit](#list-check-suites-for-commit), [List Check Runs For Commit](#list-check-runs-for-commit), and the pull request's CI state and required checks, Origin collapses attempts in two steps:

1. The current suite attempt per `(actor, key)` is the one whose current runs, as the second step picks them, carry the newest `externalUpdatedAt`; a suite with no runs ranks by its `createdAt`. Ties break by the suite's `createdAt`, then its `id`, newest first.
2. Within that suite attempt, the current run for a `key` is the one with the newest `externalUpdatedAt`. Ties break by `createdAt`, then `id`, newest first.

In the commit listings, attempts reported against different `baseSha` values compete in the same collapse for their `(actor, key)`.

[List Check Runs For Suite](#list-check-runs-for-suite) applies the second step to the suite you name. A run is current for its commit only when its suite is the commit's current suite attempt. Because the first step ranks whole suite attempts, a run posted under a superseded suite attempt stays out of the commit's checks while another attempt holds a newer `externalUpdatedAt`; once its timestamp is the newest, its suite attempt becomes current and the other attempt's runs are hidden instead.

A cancelled attempt does not displace a passing one. At either step, a cancelled attempt ranks below the other attempts of its `key` when the newest attempt of that `key` that was not cancelled passed. A run passed when it is `completed` with the conclusion `success`, `neutral`, or `skipped`. A suite attempt passed when all its current runs passed, and it counts as cancelled when its current runs are all `completed`, at least one with the conclusion `cancelled` and the rest passing. When a re-run of the passing attempt is requested, cancelled attempts whose `externalUpdatedAt` is at or after the request rank by their timestamps again. A newer cancelled suite attempt still displaces an older one that did not fully pass.

A run whose re-run was requested keeps its place as the current attempt for its `key` and reads as pending until the owning app answers: see [Rerequest Check Run](#rerequest-check-run).

### Ordering writes

Origin orders posts to one run, the same `externalId` and `key` in the suite, by `checkRun.externalUpdatedAt` at millisecond precision. A post applies only when its value is at or after the run's stored `externalUpdatedAt`, raised to `rerequestedAt` while a re-request is outstanding. Equal values apply, so the later post wins, with two exceptions that are also treated as stale: a `queued`, `in_progress`, or `failing` post cannot reopen a `completed` run at the same timestamp, and a post at exactly the stored timestamp is ignored while `rerequestedAt` is set. A newer value applies, including reopening a `completed` run, with one exception that is treated as stale whatever its timestamp: a `completed` post with the conclusion `cancelled` cannot replace a `completed` run whose conclusion is `success`, `neutral`, or `skipped`.

A stale post still succeeds. The response is HTTP `200` with the stored suite and run, not the posted values, and the run's `updatedAt` does not move. Each posted run comes back as a pair: `checkRun`, the stored run after the call, and `outcome`, what the write did to it. [Post Check Run](#post-check-run) returns the pair at the top level of its response, next to `checkSuite`. [Batch Upsert Check Runs](#batch-upsert-check-runs) returns one pair per posted run in `results[]`, in request order, so a batch element carries the same per-run result the single call inlines. Read `outcome`, or each `results[].outcome`, to learn what the write did:

| `outcome` | Meaning |
| --- | --- |
| `created` | No run existed for `(externalId, key)` in the suite; one was created. |
| `updated` | An existing run was replaced with the posted values. |
| `unchanged` | The posted values, `externalUpdatedAt` included, equal the stored run; nothing was written. |
| `ignored_stale` | The post was ignored as stale; `checkRun` carries the stored run, not the posted values. |

`updatedAt` does not advance on an `unchanged` or `ignored_stale` post, so it cannot tell the two apart; only `outcome` can. Treat an unrecognized value as "the stored run is in the response; whether it was written is unknown". In a batch, Origin applies the rule to each run separately: a stale run does not fail the batch, and `results[]` carries the stored run in that run's slot with `outcome` `ignored_stale`.

On Batch Upsert Check Runs, the top-level `checkRuns[]` is deprecated in favor of `results[]`. It is still populated with the same stored runs, in the same order, but it carries no outcomes; read `results[]` instead. This applies to the batch only: on Post Check Run, `checkRun` and `outcome` are the top-level fields to read.

### Timestamps and deadlines

A post whose `externalUpdatedAt`, `startedAt`, or `completedAt` is more than 60 seconds in the future returns `InvalidArgument` (HTTP 400). `completedAt` must not precede `startedAt` when both are in the same post. `deadlineAt` must not be more than 24 hours in the future.

Only a running run, `in_progress` or `failing`, expires. Once its `deadlineAt` has passed, a periodic sweep completes it with the conclusion `timed_out`, sets `completedAt` if the run had none, and delivers [`repository.check_run.completed`](#events). Like every completed run, a timed-out run reads with no `deadlineAt`. Expiry lands some minutes after the deadline rather than at it: the sweep runs about every 30 minutes by default, an operational setting that can change, so do not depend on the interval. A `queued` run never expires, and neither does a run with no `deadlineAt`. A `completed` post clears the deadline. Origin leaves `externalUpdatedAt` untouched when it times a run out, so a later post with a newer `externalUpdatedAt` still applies to a timed-out run. A timed-out run keeps its expired deadline until a re-request or a `completed` post clears it. A post that reopens it without its own `deadlineAt` before then gets the expired deadline back, so once the run is `in_progress` or `failing`, the next sweep times it out again. To keep the run open, send a new `deadlineAt` with that post.

## Current limitations

* Namespace-wide repository listing is not part of the partner API. Discover repositories through the installation.
* Commit comparison returns summary data rather than an embedded commit list. Changed files have their own paginated endpoint, [List Comparison Files](#list-comparison-files).
* Threads are addressable only for resolution. There is no endpoint that lists threads directly; read them from the comments they contain.
* Push webhooks do not include a complete commit list.
* Pull request merge supports native Origin repositories. Mirrored repositories are rejected.
* A mirrored repository is read-only for an installation. See [Mirrored repositories](#mirrored-repositories).

## Implementation checklist

* Store the Ed25519 private key in a secrets manager and rotate keys deliberately. See [Generate an app signing key](#generate-an-app-signing-key).
* Verify the [installation receipt](#installation-receipt) on install callbacks and read the installation ID and `state` from its claims.
* Use short-lived app JWTs and mint installation tokens just in time.
* Use installation tokens, not app JWTs, for repository-scoped APIs, check-run writes, and Git HTTPS.
* Request the minimum scopes and repository access.
* Treat page tokens as opaque and restart pagination when filters change.
* Keep check `key` values stable and readable. Use a new immutable `externalId` for each retry and increasing `externalUpdatedAt` values for updates.
* Read `outcome` on every Post Check Run response, and each `results[].outcome` on every Batch Upsert Check Runs response; a stale post returns `200` with the stored run. See [Check runs](#check-runs).
* Verify webhook signatures against the raw request body before parsing.
* Deduplicate deliveries with `webhook-id` and process asynchronously after returning `2xx`.
* Ignore unknown JSON fields for forward compatibility.
* Honor `Retry-After` and `X-RateLimit-*` headers. Use [Get Rate Limit](#get-rate-limit) to monitor remaining points without consuming them.

## Endpoint reference

Download the [OpenAPI specification](/build/agents-window/api/origin/openapi.yaml) for the complete component schemas. The document declares `https://api.cursor.com` as its server and a `bearerAuth` HTTP bearer security scheme, and each operation lists the response codes that operation can return, plus a request and response example. Every operation also carries an `x-origin-scopes` extension: `scopes` holds the scope the operation requires, and `tokenTypes` holds the credential kinds it accepts, the same ones its **Auth** badges show. The kinds are `app` for an app JWT, `installation` for an installation access token, `installation_as_user` for an installation user token, and `user` for a Grok Build user credential. Each webhook payload schema carries an `x-origin-webhook-events` extension listing the [events](#event-payloads) that deliver it, and [preview](#preview) surface carries `x-cursor-visibility: PREVIEW`. Path parameters carry the same names the URLs use, `ownerSlug` and `repoName`. Every operation carries a unique `operationId`; where one operation answers two URL shapes, the second shape's id takes a `_2` suffix, as in `OriginService_GetRepoTarball_2`.

The JSON snippets show schema-shaped placeholder values. Response field descriptions reflect the OpenAPI schema and current platform contract.

## Apps and installations

### Get rate limit

`/v1/origin/rate_limit`

**Auth:** App JWT, Installation token, Installation user token, Grok Build user credential

Returns the authenticated principal's current public API rate limit status.

Accessing this endpoint does not consume rate limit points. The response covers the shared per-minute point budget used by other public API endpoints for this principal. See [Rate limits](#rate-limits).

#### Response fields

`resources` object

Rate limit resources for the authenticated principal.

`resources.core` object

Shared per-minute point budget for public API endpoints.

`resources.core.limit` integer

Maximum points available in the current window.

`resources.core.remaining` integer

Points remaining in the current window.

`resources.core.reset` integer

Unix timestamp (UTC seconds) when the current window resets.

`resources.core.used` integer

Points consumed in the current window.

`rate` object

Alias of `resources.core`. Prefer `resources.core` in new clients.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/rate_limit' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "resources": {
    "core": {
      "limit": 6000,
      "remaining": 5994,
      "reset": 1785682800,
      "used": 6
    }
  },
  "rate": {
    "limit": 6000,
    "remaining": 5994,
    "reset": 1785682800,
    "used": 6
  }
}
```

### Get authenticated app

`/v1/origin/app`

**Auth:** App JWT

Returns metadata for the authenticated app.

#### Response fields

`id` string

Origin app identifier used as the JWT issuer and key ID.

`displayName` string

Human-readable app display name.

`webhookUrl` string

Registered HTTPS URL that receives the app's webhook deliveries.

`events` array

Webhook event subscriptions configured for the app. The `installation.*` events are always delivered and never appear here.

`createdAt` string

RFC 3339 timestamp for app creation.

`updatedAt` string

RFC 3339 timestamp for the latest app metadata update.

`installationRedirectUris` array

Registered installation callback URIs; non-local callbacks must match exactly and use HTTPS.

`namespaceSlug` string

Slug of the namespace that owns the app.

`description` string

Publisher-provided app description. Empty when unset.

`websiteUrl` string

Publisher website. Empty when unset.

`defaultScopes` array

Default scopes offered when the app is installed, as catalog scope strings.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/app' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "app_01k2ja2000e0080000000000a1",
  "displayName": "CI Status Bot",
  "webhookUrl": "https://ci.acme.dev/webhooks/origin",
  "events": [
    "pull_request.created",
    "pull_request.merged"
  ],
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "installationRedirectUris": [
    "https://ci.acme.dev/origin/setup"
  ],
  "namespaceSlug": "acme",
  "description": "Posts CI status on pull requests.",
  "websiteUrl": "https://ci.acme.dev",
  "defaultScopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}
```

### List app installations

`/v1/origin/app/installations`

**Auth:** App JWT

Lists installations for the authenticated app.

#### Query parameters

`pageSize` integer

Max installations to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page.

#### Response fields

`installations` array

Page of installations owned by the authenticated app.

`installations[].id` string

Installation identifier that the app stores and uses to mint installation access tokens.

`installations[].appId` string

Identifier of the installed app.

`installations[].target` object

Owner selected by the customer for this installation.

`installations[].target.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`installations[].target.id` string

Origin owner identifier.

`installations[].target.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`installations[].createdAt` string

RFC 3339 installation creation timestamp.

`installations[].updatedAt` string

RFC 3339 timestamp for the latest installation update.

`installations[].repoSelectionMode` string

Repository grant mode; exactly all or selected.

`installations[].scopes` array

Scopes approved for the installation.

`installations[].installedBy` object

The user who originally installed the app, not the most recent re-consent actor. Output-only. Absent when that user no longer exists.

`installations[].installedBy.id` string

Public identifier for the user, prefixed `user_`.

`installations[].installedBy.email` string

Email address of the user.

`installations[].installedBy.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`installations[].installedBy.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`installations[].suspendedAt` string

RFC 3339 timestamp set while the installation is suspended. Omitted while the installation is active.

`installations[].deletedAt` string

RFC 3339 timestamp for the installation's deletion. Carried only on the `installation.deleted` webhook snapshot; a deleted installation no longer resolves through the API, so this endpoint never returns it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/app/installations' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "installations": [
    {
      "id": "inst_01k2ja2000e0080000000000b2",
      "appId": "app_01k2ja2000e0080000000000a1",
      "target": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      },
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "repoSelectionMode": "selected",
      "scopes": [
        "repository:contents:read",
        "repository:pull_requests:read"
      ]
    }
  ]
}
```

### Get app installation

`/v1/origin/app/installations/`

**Auth:** App JWT

Returns a single installation for the authenticated app.

`repoSelectionMode` is `all` or `selected`.

#### Path parameters

`installationId` string Required

Installation identifier.

#### Response fields

`id` string

Installation identifier that the app stores and uses to mint installation access tokens.

`appId` string

Identifier of the installed app.

`target` object

Owner selected by the customer for this installation.

`target.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`target.id` string

Origin owner identifier.

`target.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`createdAt` string

RFC 3339 installation creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest installation update.

`repoSelectionMode` string

Repository grant mode; exactly all or selected.

`scopes` array

Scopes approved for the installation.

`installedBy` object

The user who originally installed the app, not the most recent re-consent actor. Output-only. Absent when that user no longer exists.

`installedBy.id` string

Public identifier for the user, prefixed `user_`.

`installedBy.email` string

Email address of the user.

`installedBy.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`installedBy.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`suspendedAt` string

RFC 3339 timestamp set while the installation is suspended. Omitted while the installation is active.

`deletedAt` string

RFC 3339 timestamp for the installation's deletion. Carried only on the `installation.deleted` webhook snapshot; a deleted installation no longer resolves through the API, so this endpoint never returns it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/app/installations/INSTALLATION_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "inst_01k2ja2000e0080000000000b2",
  "appId": "app_01k2ja2000e0080000000000a1",
  "target": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "repoSelectionMode": "selected",
  "scopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}
```

### Delete app installation

`/v1/origin/app/installations/`

**Auth:** App JWT

Deletes an installation that belongs to the authenticated app and prevents new installation tokens from being minted. Already-issued short-lived tokens may remain valid until they expire (at most 15 minutes). The response body is empty.

#### Path parameters

`installationId` string Required

The unique identifier of the installation to delete. Bound from the URL path; the installation must belong to the authenticated app.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/app/installations/INSTALLATION_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Create installation access token

`/v1/origin/app/installations//access_tokens`

**Auth:** App JWT

Creates an installation access token for the authenticated app.

Requires app signing-JWT authentication, like GetAuthenticatedApp. The token is scoped to the named installation, which must belong to the authenticated app. Callers may attenuate the token to a subset of the installation's accepted scopes and accessible repositories.

`repositoryIds` can name a mirrored repository. The resulting token carries the installation's scopes, and Origin still applies the mirror ceiling on each request: see [Mirrored repositories](#mirrored-repositories).

#### Path parameters

`installationId` string Required

The unique identifier of the installation to scope the token to. Bound from the URL path; the installation must belong to the authenticated app.

#### Request body

`scopes` array

Scope strings to grant the token. Values must be unique and included in the installation's accepted scopes. Empty or omitted inherits the full scope grant.

`repositoryIds` array

Repository IDs to grant the token. Values must be unique, accessible to the installation, and contain at most 50 entries. Empty or omitted inherits all accessible repositories.

#### Response fields

`token` string

Short-lived installation credential with the oit\_ prefix.

`expiresAt` string

RFC 3339 expiration time; the token expires after at most 15 minutes and never outlives the app JWT used to mint it.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/app/installations/INSTALLATION_ID/access_tokens' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "scopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ],
  "repositoryIds": [
    "repo_01k2ja2000e0080000000000q4"
  ]
}'
```

**Response shape:**

```json
{
  "token": "oit_2v8xkq4m1c7p9t3w5y0z6r4b",
  "expiresAt": "2026-08-01T10:30:00Z"
}
```

### Create installation user token

`/v1/origin/app/installations//user_access_tokens`

**Installation scope:** `namespace:user_tokens:write`. **Auth:** App JWT

Creates an installation user token that acts on behalf of one member of the installation's namespace.

The installation must belong to the authenticated app and have accepted `namespace:user_tokens:write`. Name the user with exactly one of `userId` or `userEmail`. An unknown, ambiguous, or ineligible user receives `PermissionDenied` (HTTP 403) without revealing which condition failed.

The token's access is limited to permissions held by both the installation and the user. When both `scopes` and `repositoryIds` are set, each scope must be allowed on every listed repository for both principals or the request receives `PermissionDenied` (HTTP 403). See [Acting on behalf of users](/build/agents-window/api/origin/acting-as-users) for the complete flow.

#### Path parameters

`installationId` string Required

The unique identifier of the installation to scope the token to. Bound from the URL path; the installation must belong to the authenticated app.

#### Request body

`userId` string

The user's `user_…` ID, as returned in actor payloads. Set exactly one of `userId` or `userEmail`.

`userEmail` string

The user's account email. It must match exactly one eligible namespace member.

`scopes` array

Scope strings that cap the token. Values must be unique and included in the installation's accepted scopes. Requesting `namespace:user_tokens:write` returns `InvalidArgument` (HTTP 400); it authorizes minting and cannot be delegated to the token. Empty or omitted adds no scope cap.

`repositoryIds` array

Repository IDs that cap the token. Values must be unique, accessible to the installation, and contain at most 50 entries. Empty or omitted adds no repository cap.

#### Response fields

`token` string

Short-lived installation user token. Treat it as a secret and do not log it.

`expiresAt` string

RFC 3339 expiration time; the token expires after at most 15 minutes and never outlives the app JWT used to mint it.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/app/installations/INSTALLATION_ID/user_access_tokens' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "userId": "user_01k2ja2000e0080000000000c3",
  "scopes": [
    "repository:pull_requests:reviews:write"
  ],
  "repositoryIds": [
    "repo_01k2ja2000e0080000000000q4"
  ]
}'
```

**Response shape:**

```json
{
  "token": "YOUR_INSTALLATION_USER_TOKEN",
  "expiresAt": "2026-08-01T10:30:00Z"
}
```

### List app installation repositories

`/v1/origin/installation/repos`

**Auth:** Installation token

Lists repositories accessible to the authenticated app installation.

Requires an installation access token (`oit_`) minted by CreateInstallationAccessToken.

Partners discover their repositories through this endpoint. List entries are sparse repository summaries; use [Get Repo](#get-repo) for full timestamps. [Get Repo](#get-repo) includes the output-only `cloneUrl`.

Results include mirrored repositories, which are read-only for an installation: see [Mirrored repositories](#mirrored-repositories).

#### Query parameters

`pageSize` integer

Max repositories to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. The same filter must be used when requesting subsequent pages. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`filter` string

Optional case-insensitive substring filter applied to repository names and owner namespaces. A single-slash `owner/repo` value matches each half against its corresponding field. Leading and trailing whitespace is ignored; an empty value applies no filter.

#### Response fields

`repositories` array

Sparse repository summaries; use get-repository for full timestamps.

`repositories[].id` string

Origin repository identifier.

`repositories[].name` string

Repository name within its owner.

`repositories[].fullName` string

Combined owner and repository name, such as acme/api.

`repositories[].owner` object

Owner reference for the repository.

`repositories[].owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repositories[].owner.id` string

Origin owner identifier.

`repositories[].owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`repositories[].defaultBranch` string

Repository default branch name.

`repositories[].mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`repositories[].mirror.source` string

Mirror source. Allowed value: `github`.

`repositories[].mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`repositories[].mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`repositories[].visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`repositories[].allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`repositories[].allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`repositories[].deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`repositories[].webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

`repoSelectionMode` string

Reports whether the installation grants all repositories or only selected repositories.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/installation/repos' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "repositories": [
    {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "fullName": "acme/rocket",
      "webUrl": "https://cursor.com/codebase/acme/rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      },
      "defaultBranch": "main",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "pushedAt": "2026-08-02T14:45:00Z",
      "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
    }
  ],
  "repoSelectionMode": "selected"
}
```

### List installation user repositories

`/v1/origin/user/installations//repos`

**Scope:** `repository:metadata:read`. **Auth:** Installation user token

Lists the repositories that an installation user token can read.

A repository is listed when the acting user can read it, the installation can read it, and the token's `repositoryIds`, when set, include it. The acting user needs no namespace-wide permission: a repository shared directly with the user is listed.

Requires an installation user token minted by [Create Installation User Token](#create-installation-user-token) for `installationId`. The token's `scopes`, when set, must include `repository:metadata:read`. Any other credential, and a token without that scope, returns `PermissionDenied` (HTTP 403). An `installationId` other than the token's own installation returns `404`.

The call returns `PermissionDenied` (HTTP 403) when the acting user, or the installation, can read no repository in the installation's namespace. Otherwise, when no repository meets all three conditions, the list is empty.

Repositories are ordered by `id`, so the order doesn't change when a repository is renamed. No total count is returned.

#### Path parameters

`installationId` string Required

The installation the token was minted for.

#### Query parameters

`pageSize` integer

Max repositories to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Empty for the first page. The same filter must be used when requesting subsequent pages. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`filter` string

Optional case-insensitive substring filter applied to repository names and owner namespaces. A single-slash `owner/repo` value matches each half against its corresponding field. Leading and trailing whitespace is ignored; an empty value applies no filter.

#### Response fields

`repositories` array

Repositories the token can read, as sparse summaries; use [Get Repo](#get-repo) for full timestamps.

`repositories[].id` string

Origin repository identifier.

`repositories[].name` string

Repository name within its owner.

`repositories[].fullName` string

Combined owner and repository name, such as acme/api.

`repositories[].owner` object

Owner reference for the repository.

`repositories[].owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repositories[].owner.id` string

Origin owner identifier.

`repositories[].owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`repositories[].defaultBranch` string

Repository default branch name.

`repositories[].pushedAt` string

RFC 3339 timestamp of the most recent push to any branch. Absent until the first push.

`repositories[].cloneUrl` string

Output-only HTTPS URL for cloning the repository.

`repositories[].mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`repositories[].mirror.source` string

Mirror source. Allowed value: `github`.

`repositories[].mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`repositories[].mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`repositories[].visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`repositories[].allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`repositories[].allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`repositories[].deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`repositories[].webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/user/installations/INSTALLATION_ID/repos' \
  --header 'Authorization: Bearer YOUR_INSTALLATION_USER_TOKEN'
```

**Response shape:**

```json
{
  "repositories": [
    {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "fullName": "acme/rocket",
      "webUrl": "https://cursor.com/codebase/acme/rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      },
      "defaultBranch": "main",
      "pushedAt": "2026-08-02T14:45:00Z",
      "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
    }
  ],
  "nextPageToken": ""
}
```

### List webhook deliveries

`/v1/origin/app/webhook/deliveries`

**Auth:** App JWT

Lists webhook deliveries for the authenticated app, newest first.

A delivery is one event owed to one app; its id is the `webhook-id` header value the receiver sees. `delivered=false` is the recovery predicate: it selects every delivery that has never received a `2xx`, including deliveries whose retry ladder ran out during an outage.

Deliveries are listable for seven days after they are created, and only while your app has an active installation in the delivery's namespace. App-targeted lifecycle events such as `installation.deleted` stay visible after the uninstall they describe.

#### Query parameters

`delivered` boolean

Compares against `delivered_at`. `delivered=false` is the recovery predicate: it is evaluated server-side, so it cannot miss a delivery whose retry ladder exhausted mid-outage the way a caller-supplied time window silently does.

`eventType` string

Exact event type, e.g. `pull_request.created`.

`installationId` string

Narrow to one installation (`WebhookDelivery.installation.id`).

`createdAfter` string

Bound the delivery's creation time. For browsing, not for recovery.

`createdBefore` string

`pageSize` integer

Max deliveries to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page.

#### Response fields

`deliveries` array

Webhook deliveries for the authenticated app, ordered newest first. Each delivery ID is the webhook-id seen by the receiver.

`deliveries[].id` string

Stable delivery identifier and the `webhook-id` value the receiver sees; use it as the idempotency key.

`deliveries[].event` object

The event this delivery carries.

`deliveries[].event.id` string

Underlying Origin event identifier. It may also be present alongside the stable delivery ID but is not the idempotency key.

`deliveries[].event.type` string

Event slug carried by the delivery for routing.

`deliveries[].installation` object

The installation this delivery belongs to. `id` is the current active installation for the target owner; unset when none exists (possible only for app-targeted lifecycle events after an uninstall).

`deliveries[].installation.id` string

Installation identifier associated with a webhook delivery list item.

`deliveries[].installation.target` object

Owner targeted by the installation.

`deliveries[].installation.target.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`deliveries[].installation.target.id` string

Origin owner identifier.

`deliveries[].installation.target.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`deliveries[].createdAt` string

Delivery creation timestamp used by createdAfter and createdBefore browsing filters.

`deliveries[].deliveredAt` string

Absence corresponds to delivered=false: the receiver has never acknowledged this delivery with a 2xx response.

`deliveries[].lastAttempt` object

The most recent attempt, when one exists: its response status code, latency, error, trigger, and time. An attempt Origin refused before sending has an error and no response status code.

`deliveries[].lastAttempt.id` string

Webhook delivery attempt identifier.

`deliveries[].lastAttempt.deliveryId` string

Stable delivery identifier associated with this attempt.

`deliveries[].lastAttempt.trigger` string

Reason this delivery attempt was sent. Allowed values: `automatic`, `manual`.

`deliveries[].lastAttempt.responseStatusCode` integer

Unset when the attempt produced no HTTP response (transport error, timeout, or a send Origin refused).

`deliveries[].lastAttempt.latencyMs` integer

Delivery attempt latency in milliseconds.

`deliveries[].lastAttempt.errorMessage` string

Error detail when there was no HTTP response, including why Origin refused to send; empty otherwise.

`deliveries[].lastAttempt.attemptedAt` string

RFC 3339 timestamp for this delivery attempt.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/app/webhook/deliveries' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "deliveries": [
    {
      "id": "whd_01k2ja2000e0080000000000j9",
      "event": {
        "id": "evt_01k2ja2000e0080000000000r5",
        "type": "pull_request.created"
      },
      "installation": {
        "id": "inst_01k2ja2000e0080000000000b2",
        "target": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      },
      "createdAt": "2026-08-01T09:30:00Z",
      "deliveredAt": "2026-08-02T14:45:05Z",
      "lastAttempt": {
        "id": "wha_01k2ja2000e0080000000000k0",
        "deliveryId": "whd_01k2ja2000e0080000000000j9",
        "trigger": "automatic",
        "responseStatusCode": 200,
        "latencyMs": 182,
        "attemptedAt": "2026-08-02T14:45:05Z"
      }
    }
  ]
}
```

### Batch redeliver webhook deliveries

`/v1/origin/app/webhook/deliveries:batchRedeliver`

**Auth:** App JWT

Asks Origin to send deliveries again.

The request means "ensure a send is in flight for each of these", not "add another send". It returns one result per unique input rather than failing the batch on a bad entry, so a single expired ID cannot block the rest of a recovery page. A `202` means the sends are queued; delivery itself is asynchronous, so poll [List Webhook Deliveries](#list-webhook-deliveries) for outcomes.

#### Request body

`deliveryIds` array Required

Deliveries to send again. At most 100 unique entries, matching the `pageSize` ceiling on [List Webhook Deliveries](#list-webhook-deliveries). Duplicates are removed, keeping first-seen order. An empty list, or more than 100 unique entries, returns `InvalidArgument` (HTTP 400).

#### Response fields

`results` array

Accepted asynchronous redelivery results, one per unique delivery ID, with queued, already\_in\_flight, or not\_found outcomes.

`results[].deliveryId` string

Requested stable delivery ID corresponding to this batch result.

`results[].outcome` string

Redelivery disposition: `queued` when a send was created, `already_in_flight` when a send was already running, and `not_found` otherwise. `already_in_flight` is a success, not an error. `not_found` covers unknown IDs, IDs older than the seven-day retention window, and namespaces where your app is no longer installed.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/app/webhook/deliveries:batchRedeliver' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "deliveryIds": [
    "whd_01k2ja2000e0080000000000j9"
  ]
}'
```

**Response shape:**

```json
{
  "results": [
    {
      "deliveryId": "whd_01k2ja2000e0080000000000j9",
      "outcome": "queued"
    }
  ]
}
```

### Ping webhook

`/v1/origin/app/webhook/pings`

**Auth:** App JWT

Sends a test delivery to the authenticated app's webhook URL and reports what the receiver answered.

Use it to verify a receiver while you set an app up, instead of waiting for a real event. Requires app signing-JWT authentication, like [Get Authenticated App](#get-authenticated-app).

The receiver sees the production shape: the same [headers](#headers) and `v1ed` signature, verifiable against the [signing keys](#discovery-and-signing-keys), with `webhook-event-type` set to `ping` and a payload naming the app. A ping belongs to no installation, so the `webhook-installation-id` header and the envelope's `installationId` are both absent.

Origin sends the ping once, synchronously, and reports the outcome in the response. There are no retries, and a ping is not a domain event: it never appears in [List Webhook Deliveries](#list-webhook-deliveries) and cannot be redelivered. A receiver that fails is reported in the response rather than as an error. An app with no webhook URL configured returns `FailedPrecondition` (HTTP 400).

#### Request body

The request takes no fields. Send an empty JSON object.

#### Response fields

`deliveryId` string

The test delivery's `webhook-id`, matching the header the receiver saw.

`eventId` string

Event ID inside the signed envelope, the same value as `event.id`.

`delivered` boolean

True when the receiver answered with a `2xx` status before the delivery timeout. Always present.

`responseStatusCode` integer

HTTP status the receiver answered with, or `0` when no response arrived because the connection failed or timed out. Always present.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/app/webhook/pings' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{}'
```

**Response shape:**

```json
{
  "deliveryId": "whd_01k2ja2000e0080000000000j9",
  "eventId": "evt_01k2ja2000e0080000000000r5",
  "delivered": true,
  "responseStatusCode": 200
}
```

### Get app

`/v1/origin/apps/`

**Scope:** `namespace:apps:read`. **Auth:** Grok Build user credential

Returns a single app by its identifier. This is the management read for app publishers; [Get Authenticated App](#get-authenticated-app) is the equivalent self-read for the app's own JWT credential.

#### Path parameters

`appId` string Required

App identifier, prefixed `app_`.

#### Response fields

`id` string

Globally unique app identifier, prefixed `app_`.

`displayName` string

Human-facing app name.

`webhookUrl` string

Registered HTTPS URL that receives the app's webhook deliveries. Empty when the app receives no deliveries.

`events` array

Webhook event subscriptions configured for the app. The `installation.*` events are always delivered and never appear here.

`createdAt` string

RFC 3339 timestamp for app creation.

`updatedAt` string

RFC 3339 timestamp for the latest app metadata update.

`installationRedirectUris` array

OAuth install callback allowlist: redirect URIs an app-initiated install can return to, matched exactly at authorize time.

`namespaceSlug` string

Slug of the namespace that owns the app.

`description` string

Publisher-provided app description. Empty when unset.

`websiteUrl` string

Publisher website. Empty when unset.

`defaultScopes` array

Default scopes offered when the app is installed, as catalog scope strings.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/apps/{appId}' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "app_01k2ja2000e0080000000000a1",
  "displayName": "CI Status Bot",
  "webhookUrl": "https://ci.acme.dev/webhooks/origin",
  "events": [
    "pull_request.created",
    "pull_request.merged"
  ],
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "installationRedirectUris": [
    "https://ci.acme.dev/origin/setup"
  ],
  "namespaceSlug": "acme",
  "description": "Posts CI status on pull requests.",
  "websiteUrl": "https://ci.acme.dev",
  "defaultScopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}
```

### Update app

`/v1/origin/apps/`

**Scope:** `app:settings:write`. **Auth:** Grok Build user credential

Updates an app's settings. Omitted fields are left unchanged, and at least one settable field must be provided. Clearing `webhookUrl` by sending an empty string disables outbound webhook delivery and cancels the app's pending deliveries; setting a URL again does not resurrect cancelled deliveries.

#### Path parameters

`appId` string Required

App identifier, prefixed `app_`.

#### Request body

`displayName` string

New human-facing app name. Must not be empty when provided.

`webhookUrl` string

New outbound webhook delivery URL, an absolute HTTPS URL. An empty string disables webhook delivery and cancels the app's pending deliveries.

`events` object

Clean replace of the webhook event subscriptions. Omit to leave them unchanged.

`events.events` array

The app's complete new set of webhook event subscriptions. An empty list clears repository subscriptions; `installation.*` events are always delivered and cannot be listed here.

`description` string

New app description. Omit to leave it unchanged; an empty string clears it.

`websiteUrl` string

New publisher website. Omit to leave it unchanged; an empty string clears it.

`installationRedirectUris` object

Clean replace of the OAuth install callback allowlist. Omit to leave it unchanged.

`installationRedirectUris.installationRedirectUris` array

The complete new allowlist. An empty list clears it.

`defaultScopes` object

Clean replace of the app's default install scopes. Omit to leave them unchanged.

`defaultScopes.scopes` array

The complete new set of default install scopes. An empty list clears them.

#### Response fields

`id` string

Globally unique app identifier, prefixed `app_`.

`displayName` string

Human-facing app name.

`webhookUrl` string

Registered HTTPS URL that receives the app's webhook deliveries. Empty when the app receives no deliveries.

`events` array

Webhook event subscriptions configured for the app. The `installation.*` events are always delivered and never appear here.

`createdAt` string

RFC 3339 timestamp for app creation.

`updatedAt` string

RFC 3339 timestamp for the latest app metadata update.

`installationRedirectUris` array

OAuth install callback allowlist: redirect URIs an app-initiated install can return to, matched exactly at authorize time.

`namespaceSlug` string

Slug of the namespace that owns the app.

`description` string

Publisher-provided app description. Empty when unset.

`websiteUrl` string

Publisher website. Empty when unset.

`defaultScopes` array

Default scopes offered when the app is installed, as catalog scope strings.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/apps/APP_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "webhookUrl": "https://ci.acme.dev/webhooks/origin-v2",
  "events": {
    "events": [
      "pull_request.created",
      "pull_request.merged",
      "repository.pushed"
    ]
  }
}'
```

**Response shape:**

```json
{
  "id": "app_01k2ja2000e0080000000000a1",
  "displayName": "CI Status Bot",
  "webhookUrl": "https://ci.acme.dev/webhooks/origin-v2",
  "events": [
    "pull_request.created",
    "pull_request.merged",
    "repository.pushed"
  ],
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "installationRedirectUris": [
    "https://ci.acme.dev/origin/setup"
  ],
  "namespaceSlug": "acme",
  "description": "Posts CI status on pull requests.",
  "websiteUrl": "https://ci.acme.dev",
  "defaultScopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}
```

### Add app signing key

`/v1/origin/apps//signing_keys`

**Scope:** `app:settings:write`. **Auth:** Grok Build user credential

Adds a signing key to an app. Apps hold a bounded set of active signing keys; adding a key beyond the limit returns `FailedPrecondition` (HTTP 400) until another key is revoked. A key that is already registered returns `AlreadyExists` (HTTP 409 Conflict).

#### Path parameters

`appId` string Required

App identifier, prefixed `app_`.

#### Request body

`publicKey` string Required

PEM SPKI Ed25519 public key to add to the app's signing key set.

#### Response fields

`kid` string

Key ID: the base64url-encoded SHA-256 digest of the key's SPKI DER encoding. Use it as the JWT `kid` header and to revoke the key.

`createdAt` string

RFC 3339 timestamp for when the key was registered.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/apps/APP_ID/signing_keys' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "publicKey": "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAq9zTf3hL6wXe1cVj0bYs5mKR8uDnG2oAaPp4NiEkKlM=\n-----END PUBLIC KEY-----"
}'
```

**Response shape:**

```json
{
  "kid": "3q2xW9dK5fJm8vB1nY6cT0aZrQpLh4eGkVsN7uMxOdI",
  "createdAt": "2026-08-02T14:45:00Z"
}
```

### Revoke app signing key

`/v1/origin/apps//signing_keys/`

**Scope:** `app:settings:write`. **Auth:** Grok Build user credential

Revokes an app signing key by its key ID. App JWTs signed with a revoked key stop authenticating. The last active signing key cannot be revoked; that request returns `FailedPrecondition` (HTTP 400). The response body is empty.

#### Path parameters

`appId` string Required

App identifier, prefixed `app_`.

`kid` string Required

Key ID of the signing key to revoke.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/apps/{appId}/signing_keys/{kid}' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### List namespace apps

`/v1/origin/namespaces//apps`

**Scope:** `namespace:apps:read`. **Auth:** Grok Build user credential

Lists the apps a namespace owns, newest first. Responses carry display metadata only; read one app's webhook configuration with [Get App](#get-app).

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace whose apps to list.

#### Query parameters

`pageSize` integer

Max apps to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page.

#### Response fields

`apps` array

Page of apps the namespace owns.

`apps[].id` string

Globally unique app identifier, prefixed `app_`.

`apps[].displayName` string

Human-facing app name.

`apps[].description` string

Publisher-provided description. Empty when unset.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/namespaces/{namespaceSlug}/apps' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "apps": [
    {
      "id": "app_01k2ja2000e0080000000000a1",
      "displayName": "CI Status Bot",
      "description": "Posts CI status on pull requests."
    },
    {
      "id": "app_01k2ja2000e0080000000000a2",
      "displayName": "Deploy Bot",
      "description": ""
    }
  ],
  "nextPageToken": ""
}
```

### Create app

`/v1/origin/namespaces//apps`

**Scope:** `namespace:apps:create`. **Auth:** Grok Build user credential

Creates an app owned by a namespace. Apps are created private. Generate the Ed25519 key pair locally and send only the public key; Origin stores it to verify the app's JWTs. Invalid webhook URLs, event types, redirect URIs, or scopes return `InvalidArgument` (HTTP 400).

The namespace owner must be eligible to write to Origin when the request is made, the same requirement [Create Repo](#create-repo) carries. A user owner must be on a Premium, Super, or Ultra plan, or on a legacy Start, Pro, Pro Student, Pro+, or Ultra plan. A team owner must have an active paid team plan, must not be on Privacy Mode (Legacy), and must not have Origin turned off by a team admin. An ineligible owner returns `FailedPrecondition` (HTTP 400). Origin reads the namespace owner's eligibility, not the calling user's.

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace that will own the app.

#### Request body

`displayName` string Required

Human-facing app name. Must not be empty.

`publicKey` string Required

PEM SPKI Ed25519 public key for the app's signing key pair. See [Generate an app signing key](#generate-an-app-signing-key).

`webhookUrl` string

Outbound webhook delivery URL, an absolute HTTPS URL. Empty means the app receives no webhook deliveries.

`events` array

Webhook event subscriptions, as event slugs from [Events](#events). Unknown event types are rejected. An empty list subscribes to no events, so the app receives only the `installation.*` events, which are always delivered and cannot be listed here.

`description` string

Short app description.

`websiteUrl` string

Publisher website, an absolute HTTPS URL.

`installationRedirectUris` array

OAuth install callback allowlist: absolute HTTPS URIs without a fragment, matched exactly at authorize time.

`defaultScopes` array

Default scopes offered when the app is installed, as catalog scope strings such as `repository:contents:read`. Installs still accept scopes explicitly.

#### Response fields

`id` string

Globally unique app identifier, prefixed `app_`.

`displayName` string

Human-facing app name.

`webhookUrl` string

Registered HTTPS URL that receives the app's webhook deliveries. Empty when the app receives no deliveries.

`events` array

Webhook event subscriptions configured for the app. The `installation.*` events are always delivered and never appear here.

`createdAt` string

RFC 3339 timestamp for app creation.

`updatedAt` string

RFC 3339 timestamp for the latest app metadata update.

`installationRedirectUris` array

OAuth install callback allowlist: redirect URIs an app-initiated install can return to, matched exactly at authorize time.

`namespaceSlug` string

Slug of the namespace that owns the app.

`description` string

Publisher-provided app description. Empty when unset.

`websiteUrl` string

Publisher website. Empty when unset.

`defaultScopes` array

Default scopes offered when the app is installed, as catalog scope strings.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/apps' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "displayName": "CI Status Bot",
  "publicKey": "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAv7wFoV1bC9yKq3nZ8dQmXh5uJb2tR4sEwG6aP0iN8kY=\n-----END PUBLIC KEY-----",
  "webhookUrl": "https://ci.acme.dev/webhooks/origin",
  "events": [
    "pull_request.created",
    "pull_request.merged"
  ],
  "description": "Posts CI status on pull requests.",
  "websiteUrl": "https://ci.acme.dev",
  "installationRedirectUris": [
    "https://ci.acme.dev/origin/setup"
  ],
  "defaultScopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}'
```

**Response shape:**

```json
{
  "id": "app_01k2ja2000e0080000000000a1",
  "displayName": "CI Status Bot",
  "webhookUrl": "https://ci.acme.dev/webhooks/origin",
  "events": [
    "pull_request.created",
    "pull_request.merged"
  ],
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-01T09:30:00Z",
  "installationRedirectUris": [
    "https://ci.acme.dev/origin/setup"
  ],
  "namespaceSlug": "acme",
  "description": "Posts CI status on pull requests.",
  "websiteUrl": "https://ci.acme.dev",
  "defaultScopes": [
    "repository:contents:read",
    "repository:pull_requests:read"
  ]
}
```

### Add app installation repositories

`/v1/origin/namespaces//installations//repos`

**Scope:** `namespace:installations:write`. **Auth:** Grok Build user credential

Adds repositories to an installation's repository selection and returns the updated installation. The write is additive: the listed repositories are unioned with the current selection, a request whose repositories are all already granted succeeds without changing anything, and the installation's scopes never change.

Every listed repository must belong to the target namespace, or the request returns `FailedPrecondition` (HTTP 400) and grants nothing. The same error covers an installation that already carries every repository in the namespace (`repoSelectionMode` is `all`), one that is suspended, and one that predates per-installation scopes. An installation that does not exist, or that belongs to another namespace, returns `404`; the message names the consent page to open when the app has never been installed in the namespace, because this endpoint cannot perform a first install.

The caller must be a Grok Build user credential with installation-management access to the namespace. App tokens, installation tokens, and service accounts cannot change an installation's repositories.

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace the installation belongs to.

`installationId` string Required

Installation identifier.

#### Request body

`repoIds` array Required

Repository IDs to add to the installation's selection. At least one is required; values are deduplicated, and repositories that are already part of the selection are accepted without change. Every listed repository must belong to the namespace, or the request fails and nothing is granted.

#### Response fields

`id` string

Installation identifier that the app stores and uses to mint installation access tokens.

`appId` string

Identifier of the installed app.

`target` object

Owner selected by the customer for this installation.

`target.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`target.id` string

Origin owner identifier.

`target.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`createdAt` string

RFC 3339 installation creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest installation update.

`repoSelectionMode` string

Repository grant mode; exactly all or selected.

`scopes` array

Scopes approved for the installation.

`installedBy` object

The user who originally installed the app, not the most recent re-consent actor. Output-only. Absent when that user no longer exists.

`installedBy.id` string

Public identifier for the user, prefixed `user_`.

`installedBy.email` string

Email address of the user.

`installedBy.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`installedBy.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`suspendedAt` string

RFC 3339 timestamp set while the installation is suspended. Omitted while the installation is active.

`deletedAt` string

RFC 3339 timestamp for the installation's deletion. Carried only on the `installation.deleted` webhook snapshot; a deleted installation no longer resolves through the API, so this endpoint never returns it.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/installations/INSTALLATION_ID/repos' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "repoIds": [
    "repo_01k2ja2000e0080000000000q4",
    "repo_01k2ja2000e0080000000000q5"
  ]
}'
```

**Response shape:**

```json
{
  "id": "inst_01k2ja2000e0080000000000b2",
  "appId": "app_01k2ja2000e0080000000000a1",
  "target": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "repoSelectionMode": "selected",
  "scopes": [
    "repository:contents:read",
    "repository:pull_requests:read",
    "repository:metadata:read"
  ]
}
```

### Delete installation

`/v1/origin/namespaces//installations/`

**Scope:** `namespace:installations:write`. **Auth:** Grok Build user credential

Uninstalls an app installation from its namespace and revokes its access. The response body is empty.

Requires a Grok Build user credential with installation-management access to the namespace. An installation that does not exist in the named namespace returns `404`; not-found and no-access are indistinguishable.

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace the installation belongs to.

`installationId` string Required

Installation identifier.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/installations/INSTALLATION_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

## Repositories

`cloneUrl` is an output-only HTTPS clone URL. [Get Repo](#get-repo) includes `cloneUrl`.

Partners discover their repositories through [List App Installation Repositories](#list-app-installation-repositories). Namespace-wide repository listing is not part of the partner API. An installation with the `all` repository-selection mode can create repositories with [Create Repo](#create-repo) once it holds `namespace:repositories:create`.

### List namespaces

`/v1/origin/namespaces`

**Auth:** Grok Build user credential

Lists the namespaces you can list repositories in, ordered by slug.

The candidates are the namespaces of your teams, your personal namespace, the namespaces holding repositories you were granted, and the namespaces where a [grant](#grants) on the namespace or one of its repositories names you or a group you belong to. Only those on which you hold `namespace:repositories:read` are returned, so every result is a valid `ownerSlug` for [List Repos](#list-repos).

The caller must be a Grok Build user credential; the call needs no scope of its own. App tokens, installation tokens, and service accounts receive `PermissionDenied` (HTTP 403).

#### Query parameters

`pageSize` integer

Max namespaces to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`namespaces` array

Namespaces you can list repositories in, ordered by slug.

`namespaces[].namespace` object

Owner reference for the namespace.

`namespaces[].namespace.slug` string

URL-facing owner slug. Use it as `ownerSlug` with [List Repos](#list-repos).

`namespaces[].namespace.id` string

Origin owner identifier.

`namespaces[].namespace.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`namespaces[].viewerCanCreateRepositories` boolean

Whether [Create Repo](#create-repo) in this namespace would pass authorization and the owner's plan and settings checks for you.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/namespaces' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "namespaces": [
    {
      "namespace": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      },
      "viewerCanCreateRepositories": true
    },
    {
      "namespace": {
        "slug": "jane",
        "id": "ns_01k2ja2000e0080000000000p4",
        "type": "user"
      },
      "viewerCanCreateRepositories": false
    }
  ]
}
```

### List repos

`/v1/origin/repos/`

**Scope:** `namespace:repositories:read`. **Auth:** Grok Build user credential

Lists repos belonging to an owner entity.

#### Path parameters

`ownerSlug` string Required

Parent owner entity slug.

#### Query parameters

`pageSize` integer

Max repos to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`filter` string

Optional case-insensitive substring filter.

#### Response fields

`repositories` array

Repositories belonging to the requested owner.

`repositories[].id` string

Origin repository identifier.

`repositories[].name` string

Repository name within its owner.

`repositories[].fullName` string

Combined owner and repository name, such as acme/api.

`repositories[].owner` object

Owner reference for the repository.

`repositories[].owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repositories[].owner.id` string

Origin owner identifier.

`repositories[].owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`repositories[].defaultBranch` string

Repository default branch name.

`repositories[].createdAt` string

RFC 3339 repository creation timestamp.

`repositories[].updatedAt` string

RFC 3339 repository update timestamp.

`repositories[].pushedAt` string

RFC 3339 timestamp of the most recent push shown by the full repository response.

`repositories[].cloneUrl` string

Output-only HTTPS clone URL; the get-repository response includes it.

`repositories[].mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`repositories[].mirror.source` string

Mirror source. Allowed value: `github`.

`repositories[].mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`repositories[].mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`repositories[].visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`repositories[].allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`repositories[].allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`repositories[].deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`repositories[].webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "repositories": [
    {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "fullName": "acme/rocket",
      "webUrl": "https://cursor.com/codebase/acme/rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      },
      "defaultBranch": "main",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "pushedAt": "2026-08-02T14:45:00Z",
      "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
    }
  ]
}
```

### Get repo

`/v1/origin/repos//`

**Scope:** `repository:metadata:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single repo by its `(owner_id, name)` identifier.

`cloneUrl` is an output-only HTTPS clone URL. Get repository includes `cloneUrl`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Response fields

`id` string

Origin repository identifier.

`name` string

Repository name within its owner.

`fullName` string

Combined owner and repository name, such as acme/api.

`owner` object

Owner reference for the repository.

`owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`owner.id` string

Origin owner identifier.

`owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`defaultBranch` string

Repository default branch name.

`createdAt` string

RFC 3339 repository creation timestamp.

`updatedAt` string

RFC 3339 repository update timestamp.

`pushedAt` string

RFC 3339 timestamp of the most recent push shown by the full repository response.

`cloneUrl` string

Output-only HTTPS clone URL; the get-repository response includes it.

`mirror` object

Mirror metadata. Absent for a native repository, before a mirror's initial sync is ready, and when the caller doesn't hold `repository:mirror:read` on the repository.

`mirror.source` string

Mirror source. Allowed value: `github`.

`mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "repo_01k2ja2000e0080000000000q4",
  "name": "rocket",
  "fullName": "acme/rocket",
  "webUrl": "https://cursor.com/codebase/acme/rocket",
  "owner": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "defaultBranch": "main",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "pushedAt": "2026-08-02T14:45:00Z",
  "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
}
```

### Update repo

`/v1/origin/repos//`

**Scope:** `repository:settings:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates repository settings. Omitted fields are left unchanged, and at least one settable field must be provided.

Settings apply as independent groups in a fixed order: default branch, automatic head-branch deletion, visibility, merge methods, then name. The update is not atomic across groups. When a group is rejected, the groups before it in that order are already applied and stay applied, so retry with the rejected group corrected to converge on the state you asked for. The response carries the repository as of the last group applied.

A request that sets no field returns `InvalidArgument` (HTTP 400). A concurrent change to the default branch returns `409 Conflict`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`defaultBranch` string

New default branch. Must name an existing branch. Supported only on repositories that neither pull from nor push to an upstream source; other repositories return `FailedPrecondition` (HTTP 400).

`allowMergeCommit` boolean

Whether pull requests can land as merge commits. Must be sent together with `allowSquashMerge`, and at least one of the two must be `true`. Sending one without the other returns `InvalidArgument` (HTTP 400).

`allowSquashMerge` boolean

Whether pull requests can land as squash merges. Must be sent together with `allowMergeCommit`, and at least one of the two must be `true`. Sending one without the other returns `InvalidArgument` (HTTP 400).

`deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge. Accepted in every mirror state. On a repository that pulls from an upstream source, the value is stored and takes effect once Origin becomes the repository's source of truth. A mirror transition doesn't change it.

`visibility` string

New repository visibility. Allowed values: `internal`, `private`. Omit it to leave the visibility unchanged.

`name` string

New repository name within the same owner, under the naming rules of [Create Repo](#create-repo). The previous name keeps resolving to this repository for Git and API requests, and web links to it redirect to the new name. No other repository can take the previous name, but this repository can rename back to it. A name another repository in the owner holds, live or as a previous name, returns `AlreadyExists` (HTTP 409 Conflict), and an empty name returns `InvalidArgument` (HTTP 400). Supported only on repositories whose source of truth is Origin; others, such as a repository mirrored from GitHub, return `FailedPrecondition` (HTTP 400). A rename delivers [`repository.renamed`](#events).

#### Response fields

`id` string

Origin repository identifier.

`name` string

Repository name within its owner.

`fullName` string

Combined owner and repository name, such as acme/api.

`owner` object

Owner reference for the repository.

`owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`owner.id` string

Origin owner identifier.

`owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`defaultBranch` string

Repository default branch name.

`createdAt` string

RFC 3339 repository creation timestamp.

`updatedAt` string

RFC 3339 repository update timestamp.

`pushedAt` string

RFC 3339 timestamp of the most recent push shown by the full repository response.

`cloneUrl` string

Output-only HTTPS clone URL; the get-repository response includes it.

`mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`mirror.source` string

Mirror source. Allowed value: `github`.

`mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "defaultBranch": "main",
  "allowMergeCommit": false,
  "allowSquashMerge": true,
  "deleteBranchOnMerge": true,
  "visibility": "private"
}'
```

**Response shape:**

```json
{
  "id": "repo_01k2ja2000e0080000000000q4",
  "name": "rocket",
  "fullName": "acme/rocket",
  "webUrl": "https://cursor.com/codebase/acme/rocket",
  "owner": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "defaultBranch": "main",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "pushedAt": "2026-08-02T14:45:00Z",
  "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git",
  "visibility": "private",
  "allowMergeCommit": false,
  "allowSquashMerge": true,
  "deleteBranchOnMerge": true
}
```

### Create repo

`/v1/origin/repos/`

**Scope:** `namespace:repositories:create`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a repo belonging to an owner.

When an app calls it, the installation must hold `namespace:repositories:create` and use the `all` repository-selection mode, which covers every repository in the namespace, including the new one. An installation on selected repositories can't create repositories even when a workspace admin approved the scope, and an existing installation holds the scope only after a workspace admin approves it through the [installation URL](#installation).

The owner must be eligible to write to Origin when the request is made. A user owner must be on a Premium, Super, or Ultra plan, or on a legacy Start, Pro, Pro Student, Pro+, or Ultra plan. A team owner must have an active paid team plan, must not be on Privacy Mode (Legacy), and must not have Origin turned off by a team admin. An ineligible owner returns `FailedPrecondition` (HTTP 400). Reading existing repositories does not carry this requirement.

Repository names are claimed case-insensitively. A name that differs only in case from a repository the owner already has is rejected, so `widgets` and `Widgets` cannot coexist in one namespace. The name you send is stored as you send it.

The first push to a new repo can retarget its default branch. When that push only creates branches and none of them is the repo's stored default branch, Origin sets the default branch to the created branch, or to `main` or `master` when the push creates several and one of those names is among them. The default branch is otherwise unchanged. Read the current value from [Get Repo](#get-repo).

#### Path parameters

`ownerSlug` string Required

Parent owner entity's slug.

#### Request body

`name` string Required

The repo name, unique to its owner. Required on create.

`defaultBranch` string

Default branch name. Always set on responses. On create, omitting this field or leaving it empty defaults to "main".

`visibility` string

Repository visibility. Allowed values: `internal`, `private`. On create, omitting this field defaults to `internal`.

#### Response fields

`id` string

Origin repository identifier.

`name` string

Repository name within its owner.

`fullName` string

Combined owner and repository name, such as acme/api.

`owner` object

Owner reference for the repository.

`owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`owner.id` string

Origin owner identifier.

`owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`defaultBranch` string

Repository default branch name.

`createdAt` string

RFC 3339 repository creation timestamp.

`updatedAt` string

RFC 3339 repository update timestamp.

`pushedAt` string

RFC 3339 timestamp of the most recent push shown by the full repository response.

`cloneUrl` string

Output-only HTTPS clone URL; the get-repository response includes it.

`mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`mirror.source` string

Mirror source. Allowed value: `github`.

`mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`mirror.status` string

Effective mirror direction during a transition, until cutover completes. Allowed values: `inbound`.

`visibility` string

Repository visibility. Allowed values: `internal`, `private`.

`allowMergeCommit` boolean

Whether pull requests can land as merge commits.

`allowSquashMerge` boolean

Whether pull requests can land as squash merges.

`deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`webUrl` string

Output-only web URL for this repository on Grok Build. Absent when Origin can't form a link for it.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "name": "rocket",
  "defaultBranch": "main"
}'
```

**Response shape:**

```json
{
  "id": "repo_01k2ja2000e0080000000000q4",
  "name": "rocket",
  "fullName": "acme/rocket",
  "webUrl": "https://cursor.com/codebase/acme/rocket",
  "owner": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "defaultBranch": "main",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "pushedAt": "2026-08-02T14:45:00Z",
  "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
}
```

### List branches

`/v1/origin/repos///branches`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the repo's branches and tip commits in ascending name order, paginated with `page_size` and `page_token`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`pageSize` integer

Max branches to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. Encodes the resume position. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`branches` array

Paginated branch records containing branch name and tip commit SHA.

`branches[].name` string

Branch name.

`branches[].commit` object

The commit at the tip of the branch.

`branches[].commit.sha` string

Full hex SHA of the commit at the tip of the branch.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/branches' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "branches": [
    {
      "name": "main",
      "commit": {
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
      }
    }
  ]
}
```

### Get repository collaborator permission

`/v1/origin/repos///collaborators//permission`

**Scope:** `repository:members:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a user's permission on a repository, combined from their direct and inherited grants. The result describes the user's grants and does not depend on the credential you call with. Only repositories whose source of truth is Origin are supported. A user whose grants give no access, an ID that names no active account, a mirrored repository, and a repository that does not exist or is not visible to you all return the same `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`userId` string Required

Public ID of the user (`user_…`). A malformed ID returns `InvalidArgument` (HTTP 400).

#### Response fields

`user` object

The collaborator. Always set.

`user.id` string

Public identifier for the user.

`user.email` string

Email address of the user. Always set.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`permission` string

The user's permission on the repository, combined from every grant that reaches it: grants on the repository and on its owner, whether held directly, through a group, or through the owning team's built-in groups. Owner-level `PERMISSION_READ`, `PERMISSION_CONTRIBUTOR`, and `PERMISSION_WRITE` grants count only on internal repositories, and `PERMISSION_CONTRIBUTOR` counts as `read`. The highest level wins, so the value can differ from the `permission` of any single grant that [List Repository Grants](#list-repository-grants) returns. It is `custom` when a custom policy gives repository access that none of the user's preset grants does. Allowed values: `read`, `write`, `admin`, `custom`.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/collaborators/USER_ID/permission' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "user": {
    "id": "user_01k2ja2000e0080000000000c3",
    "email": "jane@acme.dev",
    "displayName": "Jane Doe"
  },
  "permission": "write"
}
```

### List user repository invites

`/v1/origin/user/invites`

**Auth:** Grok Build user credential

Lists the repository collaboration invites awaiting the authenticated user: open invites addressed to the user's verified email that haven't expired or been accepted, declined, or revoked. Invites are accepted or declined on Grok Build, never through this API.

Requires a personal Grok Build user credential. A team-scoped session returns `FailedPrecondition` (HTTP 400), and an attenuated session returns `PermissionDenied` (HTTP 403).

Invites are ordered by expiry, soonest first. Invites whose repository is no longer available are dropped, so a page can hold fewer than `pageSize` invites while `nextPageToken` is non-empty.

#### Query parameters

`pageSize` integer

Max invites to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100. Negative values return `InvalidArgument` (HTTP 400).

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size. A token works only for the user it was issued to; a malformed token, or one from another caller, returns `InvalidArgument` (HTTP 400).

#### Response fields

`invites` array

Repository collaboration invites awaiting the authenticated user.

`invites[].id` string

Opaque invite id.

`invites[].repository` object

The repository the invite is for, located by `name` and `owner.slug`. `id` and `owner.id` are empty: repository and namespace ids are not disclosed before the invite is accepted.

`invites[].repository.name` string

Repository name within its owner.

`invites[].repository.owner.slug` string

Unique URL-friendly name of the owner.

`invites[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`invites[].inviter` object

The user who sent the invite. The inviter's account email is withheld. Absent when that account can no longer be resolved.

`invites[].inviter.id` string

The inviter's user identifier.

`invites[].inviter.displayName` string

Display name of the inviter: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`invites[].inviter.handle` string

The inviter's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`invites[].permission` string

Access granted on acceptance: `read` or `write`.

`invites[].createdAt` string

RFC 3339 timestamp of when the invite was sent.

`invites[].expiresAt` string

RFC 3339 timestamp of when the invite stops being acceptable.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/user/invites' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "invites": [
    {
      "id": "inv_01k2ja2000e0080000000000v1",
      "repository": {
        "name": "rocket",
        "owner": {
          "slug": "jane",
          "type": "user"
        }
      },
      "inviter": {
        "id": "user_01k2ja2000e0080000000000c3"
      },
      "permission": "write",
      "createdAt": "2026-08-01T09:30:00Z",
      "expiresAt": "2026-08-08T09:30:00Z"
    }
  ],
  "nextPageToken": ""
}
```

### List user external repositories

`/v1/origin/user/external-repos`

**Auth:** Grok Build user credential

Lists the repositories the authenticated user can access as an external collaborator, that is, access received through an accepted invite rather than namespace membership.

Requires a personal Grok Build user credential. A team-scoped session returns `FailedPrecondition` (HTTP 400), and an attenuated session returns `PermissionDenied` (HTTP 403).

Repositories are ordered by when access began, newest first. Memberships without a role, or whose repository is no longer available, are dropped, so a page can hold fewer than `pageSize` repositories while `nextPageToken` is non-empty.

#### Query parameters

`pageSize` integer

Max repositories to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100. Negative values return `InvalidArgument` (HTTP 400).

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size. A token works only for the user it was issued to; a malformed token, or one from another caller, returns `InvalidArgument` (HTTP 400).

#### Response fields

`repositories` array

Repositories the authenticated user can access as an external collaborator.

`repositories[].repository` object

The repository.

`repositories[].repository.id` string

Origin repository identifier.

`repositories[].repository.name` string

Repository name within its owner.

`repositories[].repository.owner.slug` string

Unique URL-friendly name of the owner.

`repositories[].repository.owner.id` string

Origin owner identifier.

`repositories[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`repositories[].permission` string

The user's access: `read` or `write`.

`repositories[].addedAt` string

RFC 3339 timestamp of when the user's access began.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/user/external-repos' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "repositories": [
    {
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "jane",
          "id": "ns_01k2ja2000e0080000000000p4",
          "type": "user"
        }
      },
      "permission": "write",
      "addedAt": "2026-08-01T09:30:00Z"
    }
  ],
  "nextPageToken": ""
}
```

### Get repo tarball

`/v1/origin/repos///tarball/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Downloads a gzip-compressed tar of the repository tree at `ref`.

Origin keys the archive on the repository and the commit `ref` resolves to. The first request for a given commit responds `200` with `Content-Type: application/gzip` and streams the archive as the response body. Later requests for the same commit respond `302` with an empty body and a signed download URL in `Location`, valid for 15 minutes; follow the redirect to fetch the bytes. The archive contains a single top-level directory named `{ownerSlug}-{repoName}-{shortSha}/`, where `shortSha` is the first 7 hex characters of the resolved commit, matching the layout of GitHub's tarball endpoint. An empty repository returns `ABORTED` (HTTP 409 Conflict), and a ref that does not resolve returns `404`.

With an installation access token, an installation user token, or a service account, Origin first checks the caller's address against a team's [IP allowlist](/build/agents-window/security/network-controls#origin): for an installation access token or an installation user token, the list of the team that owns the namespace the app is installed in; for a service account, the list of the team that owns the account. While that list is enforced, a request from an address it doesn't include returns `PermissionDenied` (HTTP 403). Every other request with those credentials responds `302`, including the first request for a commit: Origin builds the archive before it responds. The download URL it returns to those credentials accepts requests only from addresses on the IP allowlist of the team that owns the repository while that team enforces one. For a service account, the allowlist of the team that owns the account applies too.

Send the ref as a query parameter instead of a path segment to address a ref containing "/": `GET /v1/origin/repos/{ownerSlug}/{repoName}/tarball?ref=refs/heads/main`. Omit it to archive the repository's default branch.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`ref` string Required

Commit SHA (full or abbreviated hex), bare branch or tag name, fully qualified `refs/heads/...` or `refs/tags/...`, or symbolic `HEAD`. Not a glob or revspec, so `<rev>~3` is rejected. Empty uses the repository default branch.

#### Response fields

`sha` string

Resolved commit object ID: 40- or 64-character hex. Returned to Connect and JSON callers; over REST, read it from the archive filename or the signed URL.

`downloadUrl` string

Short-lived signed download URL, valid for 15 minutes. Empty when the response streams the archive inline, which is the first request for this repository and commit. Over REST the same URL is sent as the `Location` header on the `302`.

```bash
curl --request GET --location --output repo.tar.gz \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/tarball/HEAD' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "downloadUrl": "https://artifacts.origin.cursor.com/tarballs/0192f7a4-6c1e-7b3a-9f21-3d54c9a7e6b0/9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4.tar.gz?Expires=1767225600&Signature=EXAMPLE&Key-Pair-Id=KEXAMPLE123",
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}
```

### Sync mirror

`/v1/origin/repos//:syncMirror`

**Scope:** `repository:mirror:sync`. **Auth:** Installation token, Installation user token, Grok Build user credential

Synchronizes one ref of a mirrored repository from its upstream source. Returns HTTP `200` when the sync target is satisfied, or HTTP `202` when the sync is still pending. `wait=false` (the default) schedules the sync and usually returns `202`; it returns `200` immediately when `sha` is already reachable from `ref`. `wait=true` blocks until satisfied or the wait budget (~2 minutes) expires; expiry still returns `202` and the sync continues in the background. Repositories that do not pull from an upstream source are rejected.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`ref` string Required

Full git ref name to fetch. Must start with `refs/` and name a ref after that prefix, for example `refs/heads/main` or `refs/tags/v1`. Short names such as `main` are rejected with `INVALID_ARGUMENT`.

`wait` boolean

When true, block until synced or the wait budget expires. Defaults to false.

`sha` string

Optional full commit object ID: 40- or 64-character hex. Omit or leave empty to wait on the tip of `ref`. When set and reachable from `ref`, the call returns early without waiting for other mirror work to drain. Other values are rejected with `INVALID_ARGUMENT`.

#### Response fields

`synced` boolean

True when the sync target is known to be satisfied, false while the sync is still pending. Always present, mirroring the HTTP status: `200` when true, `202` when false.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME:syncMirror' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "ref": "refs/heads/main",
  "wait": true
}'
```

**Response shape:**

```json
{
  "synced": true
}
```

The mirror-transition endpoints are documented on the [Origin Migration API](/build/agents-window/api/origin/migrations). [Sync Mirror](#sync-mirror) stays on this page.

### Detach repo mirror

See [Detach repo mirror](/build/agents-window/api/origin/migrations#detach-repo-mirror).

### Get mirror transition job

See [Get mirror transition job](/build/agents-window/api/origin/migrations#get-mirror-transition-job).

### Get active mirror transition job

See [Get active mirror transition job](/build/agents-window/api/origin/migrations#get-active-mirror-transition-job).

### Transition repo mirror

See [Transition repo mirror](/build/agents-window/api/origin/migrations#transition-repo-mirror).

## Checks

* The first run upsert creates its suite automatically.
* Required checks match the installing app plus the suite `key`, and optionally a run `key`. `name` is display-only and is not used for matching.
* Keep `key` values stable across attempts and readable for users, since required-check configuration is keyed on them.
* Reuse `externalId` to update an attempt, which discards that attempt's previous result; use a new `externalId` for a retry so the earlier attempt stays as history.
* Use `checkRun.output` for human-readable results:
  * `title`: short result headline, up to 255 characters.
  * `summary`: primary Markdown summary, up to 65,535 UTF-8 bytes.
  * `text`: extended Markdown details, up to 65,535 UTF-8 bytes.
* Use `detailsUrl` for a link to the provider's external results page.

[Check runs](#check-runs) defines which attempt is current, how `externalUpdatedAt` orders writes and what `outcome` reports, and the timestamp and deadline rules these endpoints share.

### Post check run

`/v1/origin/repos///check-runs`

**Scope:** `repository:checks:write`. **Auth:** Installation token

Upserts a check suite + check run using an installation access token with `repository:checks:write`. The write is attributed to the app that owns the authenticated installation. A repeated call with the same `(repo, head_sha, suite.key, check.key)` updates the existing check run in place rather than creating a duplicate.

The endpoint atomically resolves or creates the suite attempt and upserts one run attempt. `externalUpdatedAt` orders updates to the same run identity; stale retries cannot overwrite newer state, and a `cancelled` completion cannot replace a stored passing result; see [Ordering writes](#ordering-writes). A post that is ignored as stale, and a post that repeats the stored values, both still return `200` with the stored suite and run, so read `outcome` to tell `ignored_stale` and `unchanged` apart from `created` and `updated`. `updatedAt` does not move for either, so it cannot distinguish them.

Within a suite, the current attempt for a run `key` is the run with the newest `externalUpdatedAt`, breaking ties by `createdAt` and then by `id`, newest first. Each `(actor, key, externalId)` reported against a commit is one suite attempt, and the current attempt per `(actor, key)` is the one whose runs carry the newest `externalUpdatedAt`, with a suite that has no runs ranking by its own `createdAt`. A run is current for its commit only while its suite is the commit's current attempt, so a run posted under an older suite `externalId` stays hidden from the commit-scoped listings while another attempt of that suite has newer activity. At both levels, a cancelled attempt does not displace a passing one; [Attempts and the current attempt](#attempts-and-the-current-attempt) has the rule. Superseded attempts stay readable by id.

`deadlineAt` records an optional deadline on the run. Origin stores it and returns it on reads until the run reaches `completed`. A deadline more than 24 hours in the future is rejected with `InvalidArgument` (HTTP 400) rather than clamped.

When the deadline passes on a run still `in_progress` or `failing`, Origin completes the run itself with a `timed_out` conclusion, setting `completedAt` if the run had none, and delivers `repository.check_run.completed`. Expiry runs as a periodic sweep rather than on a per-run timer, so expiry lands some minutes after the deadline rather than at it. The sweep runs about every 30 minutes by default, an operational setting that can change. A `queued` run never expires, and neither does a run that carries no `deadlineAt`. Completing the run yourself before the deadline clears it. Origin leaves the run's `externalUpdatedAt` untouched when it times a run out, so a later completion from your provider can still overwrite the `timed_out` conclusion. A timed-out run keeps its expired deadline until a re-request or a `completed` post clears it, and a later post that reopens it as `in_progress` or `failing` without a new `deadlineAt` before then gets the expired deadline back, so the next sweep times the run out again.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`headSha` string Required

Head commit SHA the check run is reported against (40- or 64-char hex).

`baseSha` string

Comparison base the check run was evaluated against (40- or 64-character hex): a pull request version's `baseSha`. It is part of the check suite and check run identity, so posting the same `externalId` and `key` against another base creates a separate attempt instead of overwriting the first. Omit it for a base-agnostic run; a later post must repeat the same value to address the same attempt. An empty string returns `InvalidArgument` (HTTP 400).

`checkSuite` object Required

The suite the check run belongs to; upserted alongside the check run.

`checkSuite.key` string Required

Stable, app-chosen key identifying the logical suite across attempts.

`checkSuite.name` string Required

Human-facing suite name. Maximum length: 255 characters.

`checkSuite.detailsUrl` string

Optional http(s) link to more detail about the suite as a whole. Maximum length: 8192 characters.

`checkSuite.externalId` string Required

Provider-assigned immutable identity for this suite attempt.

`checkRun` object Required

The check run to upsert.

`checkRun.key` string Required

Stable, app-chosen key identifying the logical check across attempts.

`checkRun.name` string Required

Human-facing check-run name. Maximum length: 255 characters.

`checkRun.status` string Required

Settable values: `CHECK_RUN_LIFECYCLE_STATUS_UNSPECIFIED`, `queued`, `in_progress`, `failing`, `completed`. `failing` marks a run that keeps going after a step failed: post it without a `conclusion`, then post `completed` with the verdict when the run ends. The schema also lists `rerequested`, which only Origin sets on re-request; a request carrying it returns `InvalidArgument` (HTTP 400).

`checkRun.conclusion` string

Required iff `status == completed`. Allowed values: `CHECK_RUN_CONCLUSION_UNSPECIFIED`, `success`, `failure`, `neutral`, `cancelled`, `skipped`, `timed_out`, `action_required`, `stale`.

`checkRun.externalUpdatedAt` string Required

The external system's last-update time. Used to order concurrent updates so a stale retry can't overwrite newer state.

`checkRun.startedAt` string

When the check run started. A value more than 60 seconds in the future returns `InvalidArgument` (HTTP 400).

`checkRun.completedAt` string

When the check run completed. A value more than 60 seconds in the future returns `InvalidArgument` (HTTP 400), as does a value that precedes `startedAt` when both are posted together.

`checkRun.detailsUrl` string

Optional http(s) link to more detail about this specific check run (e.g. the provider's job/build URL). Maximum length: 8192 characters.

`checkRun.externalId` string Required

Provider-assigned immutable identity for this check attempt.

`checkRun.output` object

Human-readable output for this check run.

`checkRun.output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRun.output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.deadlineAt` string

Deadline for the check run, as an RFC 3339 timestamp. Values more than 24 hours in the future are rejected with `InvalidArgument` (HTTP 400) rather than clamped. Omit it on a create to record no deadline; omit it on an update to leave the stored deadline unchanged.

`checkRun.isRerequestable` boolean

Declares that the run can be run again on request. Setting it to `true` commits your app to subscribing to [`repository.check_run.rerequested`](#events) and answering each delivery by posting a fresh run for the same head SHA and `key`: either a new run under a new `externalId`, which keeps the old attempt as history, or an update of the re-requested run under the same `externalId`, which refreshes it in place. Until that fresh post arrives the re-requested run reads as pending in the commit's latest check state, so a required check blocks merging and the pull request shows the run as awaiting its re-run; declaring re-requestability without answering strands the check. Origin does not verify the subscription when you post. Omit it to keep the stored value, which is `false` on a new run; send `false` to withdraw the declaration.

#### Response fields

`checkSuite` object

The upserted check suite.

`checkSuite.id` string

Server-assigned check suite identifier.

`checkSuite.repository` object

Repository reference for the suite.

`checkSuite.repository.id` string

Repository identifier in a container reference.

`checkSuite.repository.name` string

Repository name in a container reference.

`checkSuite.repository.owner` object

Owner reference for the repository.

`checkSuite.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkSuite.repository.owner.id` string

Origin owner identifier.

`checkSuite.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkSuite.sha` string

Commit SHA to which the suite is attached.

`checkSuite.baseSha` string

Comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `baseSha`. It is part of the attempt's identity, so an app can report one attempt per head and base pair. Absent for a base-agnostic attempt, which applies to every pull request at `sha`.

`checkSuite.key` string

Stable app-chosen required-check identity. Required checks match on app plus this key, not name.

`checkSuite.name` string

Display-only suite name; it is not used for required-check matching.

`checkSuite.detailsUrl` string

Optional link to the provider's suite-level results.

`checkSuite.createdAt` string

RFC 3339 suite creation timestamp.

`checkSuite.updatedAt` string

RFC 3339 timestamp for the latest suite update.

`checkSuite.externalId` string

Provider identity for this suite attempt.

`checkSuite.actor` object

Public actor that produced the suite.

`checkSuite.actor.user` object

User variant of the actor. Set when a user performed the action.

`checkSuite.actor.user.id` string

Public identifier for the user.

`checkSuite.actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkSuite.actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkSuite.actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkSuite.actor.app` object

App variant of the actor. Set when an app performed the action.

`checkSuite.actor.app.id` string

Public identifier for the app.

`checkSuite.actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkSuite.actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkSuite.actor.serviceAccount.id` string

Public identifier for the service account.

`checkSuite.actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkSuite.actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRun` object

The upserted check run.

`checkRun.id` string

Server-assigned check run identifier.

`checkRun.repository` object

Repository reference for the run.

`checkRun.repository.id` string

Repository identifier in a container reference.

`checkRun.repository.name` string

Repository name in a container reference.

`checkRun.repository.owner` object

Owner reference for the repository.

`checkRun.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkRun.repository.owner.id` string

Origin owner identifier.

`checkRun.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkRun.checkSuite` object

Reference to the containing check suite.

`checkRun.checkSuite.id` string

Server-assigned identifier of the containing check suite.

`checkRun.sha` string

Commit SHA to which the run is attached.

`checkRun.baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`checkRun.key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`checkRun.name` string

Display-only run name; it is not used for required-check matching.

`checkRun.status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`checkRun.conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`checkRun.detailsUrl` string

Separate link to the provider's full result page.

`checkRun.externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`checkRun.startedAt` string

Provider-reported RFC 3339 start time when supplied.

`checkRun.completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`checkRun.createdAt` string

RFC 3339 run creation timestamp.

`checkRun.updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`checkRun.externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`checkRun.actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`checkRun.actor.user` object

User variant of the actor. Set when a user performed the action.

`checkRun.actor.user.id` string

Public identifier for the user.

`checkRun.actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkRun.actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkRun.actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkRun.actor.app` object

App variant of the actor. Set when an app performed the action.

`checkRun.actor.app.id` string

Public identifier for the app.

`checkRun.actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkRun.actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkRun.actor.serviceAccount.id` string

Public identifier for the service account.

`checkRun.actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkRun.actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRun.output` object

Human-readable result object containing title, summary, and longer text when supplied.

`checkRun.output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRun.output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`checkRun.isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`checkRun.rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`checkRun.rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

`outcome` string

What this call did to `checkRun`. Allowed values: `created`, `updated`, `unchanged`, `ignored_stale`. A post that was ignored as stale and a post that repeated the stored values both return the stored run, so this field is the only way to tell them apart.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "checkSuite": {
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalId": "build-8842"
  },
  "checkRun": {
    "key": "ci-8842-unit-tests",
    "name": "unit-tests",
    "status": "completed",
    "conclusion": "success",
    "externalUpdatedAt": "2026-08-02T14:44:30Z",
    "startedAt": "2026-08-02T14:40:00Z",
    "completedAt": "2026-08-02T14:44:30Z",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalId": "run-8842",
    "output": {
      "title": "Unit tests",
      "summary": "128 tests passed.",
      "text": "All suites green."
    }
  }
}'
```

**Response shape:**

```json
{
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "externalId": "build-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    }
  },
  "checkRun": {
    "id": "cr_01k2ja2000e0080000000000g7",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "checkSuite": {
      "id": "crg_01k2ja2000e0080000000000h8"
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842-unit-tests",
    "name": "unit-tests",
    "status": "completed",
    "conclusion": "success",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalUpdatedAt": "2026-08-02T14:44:30Z",
    "startedAt": "2026-08-02T14:40:00Z",
    "completedAt": "2026-08-02T14:44:30Z",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "externalId": "run-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "output": {
      "title": "Unit tests",
      "summary": "128 tests passed.",
      "text": "All suites green."
    }
  },
  "outcome": "created"
}
```

### Batch upsert check runs

`/v1/origin/repos///check-runs:batchUpsert`

**Scope:** `repository:checks:write`. **Auth:** Installation token

Atomically upserts several check runs belonging to one suite. The request accepts at most 10 runs and rejects duplicate `(external_id, key)` identities. Every run is committed or the entire request is rolled back.

Each run accepts the same optional `deadlineAt` as [Post Check Run](#post-check-run).

Origin applies the `externalUpdatedAt` ordering rule to each run separately. A run ignored as stale does not fail the batch: the response carries the stored run in its place, and `results[].outcome` reports each run's verdict in request order.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`headSha` string Required

Head commit SHA the check runs are reported against (40- or 64-char hex).

`baseSha` string

Comparison base every check run in this request was evaluated against (40- or 64-character hex); see `baseSha` on [Post Check Run](#post-check-run). Omit it for base-agnostic runs. An empty string returns `InvalidArgument` (HTTP 400).

`checkSuite` object Required

The suite shared by every check run in this request.

`checkSuite.key` string Required

Stable, app-chosen key identifying the logical suite across attempts.

`checkSuite.name` string Required

Human-facing suite name. Maximum length: 255 characters.

`checkSuite.detailsUrl` string

Optional http(s) link to more detail about the suite as a whole. Maximum length: 8192 characters.

`checkSuite.externalId` string Required

Provider-assigned immutable identity for this suite attempt.

`checkRuns` array Required

Check runs to upsert, in response order. Must contain 1-10 entries with unique `(external_id, key)` identities.

`checkRuns[0].key` string Required

Stable, app-chosen key identifying the logical check across attempts.

`checkRuns[0].name` string Required

Human-facing check-run name. Maximum length: 255 characters.

`checkRuns[0].status` string Required

Settable values: `CHECK_RUN_LIFECYCLE_STATUS_UNSPECIFIED`, `queued`, `in_progress`, `failing`, `completed`. `failing` marks a run that keeps going after a step failed: post it without a `conclusion`, then post `completed` with the verdict when the run ends. The schema also lists `rerequested`, which only Origin sets on re-request; a request carrying it returns `InvalidArgument` (HTTP 400).

`checkRuns[0].conclusion` string

Required iff `status == completed`. Allowed values: `CHECK_RUN_CONCLUSION_UNSPECIFIED`, `success`, `failure`, `neutral`, `cancelled`, `skipped`, `timed_out`, `action_required`, `stale`.

`checkRuns[0].externalUpdatedAt` string Required

The external system's last-update time. Used to order concurrent updates so a stale retry can't overwrite newer state.

`checkRuns[0].startedAt` string

When the check run started. A value more than 60 seconds in the future returns `InvalidArgument` (HTTP 400).

`checkRuns[0].completedAt` string

When the check run completed. A value more than 60 seconds in the future returns `InvalidArgument` (HTTP 400), as does a value that precedes `startedAt` when both are posted together.

`checkRuns[0].detailsUrl` string

Optional http(s) link to more detail about this specific check run (e.g. the provider's job/build URL). Maximum length: 8192 characters.

`checkRuns[0].externalId` string Required

Provider-assigned immutable identity for this check attempt.

`checkRuns[0].output` object

Human-readable output for this check run.

`checkRuns[0].output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRuns[0].output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[0].output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[0].deadlineAt` string

Deadline for the check run, as an RFC 3339 timestamp. Values more than 24 hours in the future are rejected with `InvalidArgument` (HTTP 400) rather than clamped. Omit it on a create to record no deadline; omit it on an update to leave the stored deadline unchanged.

`checkRuns[0].isRerequestable` boolean

Declares that the run can be run again on request. Setting it to `true` commits your app to subscribing to [`repository.check_run.rerequested`](#events) and answering each delivery by posting a fresh run for the same head SHA and `key`: either a new run under a new `externalId`, which keeps the old attempt as history, or an update of the re-requested run under the same `externalId`, which refreshes it in place. Until that fresh post arrives the re-requested run reads as pending in the commit's latest check state, so a required check blocks merging and the pull request shows the run as awaiting its re-run; declaring re-requestability without answering strands the check. Origin does not verify the subscription when you post. Omit it to keep the stored value, which is `false` on a new run; send `false` to withdraw the declaration.

#### Response fields

`checkSuite` object

The persisted suite shared by all returned check runs.

`checkSuite.id` string

Server-assigned check suite identifier.

`checkSuite.repository` object

Repository reference for the suite.

`checkSuite.repository.id` string

Repository identifier in a container reference.

`checkSuite.repository.name` string

Repository name in a container reference.

`checkSuite.repository.owner` object

Owner reference for the repository.

`checkSuite.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkSuite.repository.owner.id` string

Origin owner identifier.

`checkSuite.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkSuite.sha` string

Commit SHA to which the suite is attached.

`checkSuite.baseSha` string

Comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `baseSha`. It is part of the attempt's identity, so an app can report one attempt per head and base pair. Absent for a base-agnostic attempt, which applies to every pull request at `sha`.

`checkSuite.key` string

Stable app-chosen required-check identity. Required checks match on app plus this key, not name.

`checkSuite.name` string

Display-only suite name; it is not used for required-check matching.

`checkSuite.detailsUrl` string

Optional link to the provider's suite-level results.

`checkSuite.createdAt` string

RFC 3339 suite creation timestamp.

`checkSuite.updatedAt` string

RFC 3339 timestamp for the latest suite update.

`checkSuite.externalId` string

Provider identity for this suite attempt.

`checkSuite.actor` object

Public actor that produced the suite.

`checkSuite.actor.user` object

User variant of the actor. Set when a user performed the action.

`checkSuite.actor.user.id` string

Public identifier for the user.

`checkSuite.actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkSuite.actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkSuite.actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkSuite.actor.app` object

App variant of the actor. Set when an app performed the action.

`checkSuite.actor.app.id` string

Public identifier for the app.

`checkSuite.actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkSuite.actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkSuite.actor.serviceAccount.id` string

Public identifier for the service account.

`checkSuite.actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkSuite.actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRuns` array

Deprecated: read `results[].checkRun` instead. Still populated, in request order.

`checkRuns[].id` string

Server-assigned check run identifier.

`checkRuns[].repository` object

Repository reference for the run.

`checkRuns[].repository.id` string

Repository identifier in a container reference.

`checkRuns[].repository.name` string

Repository name in a container reference.

`checkRuns[].repository.owner` object

Owner reference for the repository.

`checkRuns[].repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkRuns[].repository.owner.id` string

Origin owner identifier.

`checkRuns[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkRuns[].checkSuite` object

Reference to the containing check suite.

`checkRuns[].checkSuite.id` string

Server-assigned identifier of the containing check suite.

`checkRuns[].sha` string

Commit SHA to which the run is attached.

`checkRuns[].baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`checkRuns[].key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`checkRuns[].name` string

Display-only run name; it is not used for required-check matching.

`checkRuns[].status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`checkRuns[].conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`checkRuns[].detailsUrl` string

Separate link to the provider's full result page.

`checkRuns[].externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`checkRuns[].startedAt` string

Provider-reported RFC 3339 start time when supplied.

`checkRuns[].completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`checkRuns[].createdAt` string

RFC 3339 run creation timestamp.

`checkRuns[].updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`checkRuns[].externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`checkRuns[].actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`checkRuns[].actor.user` object

User variant of the actor. Set when a user performed the action.

`checkRuns[].actor.user.id` string

Public identifier for the user.

`checkRuns[].actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkRuns[].actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkRuns[].actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkRuns[].actor.app` object

App variant of the actor. Set when an app performed the action.

`checkRuns[].actor.app.id` string

Public identifier for the app.

`checkRuns[].actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkRuns[].actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkRuns[].actor.serviceAccount.id` string

Public identifier for the service account.

`checkRuns[].actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkRuns[].actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRuns[].output` object

Human-readable result object containing title, summary, and longer text when supplied.

`checkRuns[].output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRuns[].output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`checkRuns[].isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`checkRuns[].rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`checkRuns[].rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

`results` array

One result per posted run, in request order.

`results[].checkRun` object

The stored check run after this call: the posted values when `outcome` is `created` or `updated`, and the run as it already was otherwise. Carries the same fields as `checkRuns[]`.

`results[].outcome` string

What this call did to `results[].checkRun`. Allowed values: `created`, `updated`, `unchanged`, `ignored_stale`. A run ignored as stale and a run that repeated the stored values both return the stored run, so this field is the only way to tell them apart.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs:batchUpsert' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "checkSuite": {
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalId": "build-8842"
  },
  "checkRuns": [
    {
      "key": "ci-8842-unit-tests",
      "name": "unit-tests",
      "status": "completed",
      "conclusion": "success",
      "externalUpdatedAt": "2026-08-02T14:44:30Z",
      "startedAt": "2026-08-02T14:40:00Z",
      "completedAt": "2026-08-02T14:44:30Z",
      "detailsUrl": "https://ci.acme.dev/runs/8842",
      "externalId": "run-8842",
      "output": {
        "title": "Unit tests",
        "summary": "128 tests passed.",
        "text": "All suites green."
      }
    }
  ]
}'
```

**Response shape:**

```json
{
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "externalId": "build-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    }
  },
  "checkRuns": [
    {
      "id": "cr_01k2ja2000e0080000000000g7",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      },
      "checkSuite": {
        "id": "crg_01k2ja2000e0080000000000h8"
      },
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "key": "ci-8842-unit-tests",
      "name": "unit-tests",
      "status": "completed",
      "conclusion": "success",
      "detailsUrl": "https://ci.acme.dev/runs/8842",
      "externalUpdatedAt": "2026-08-02T14:44:30Z",
      "startedAt": "2026-08-02T14:40:00Z",
      "completedAt": "2026-08-02T14:44:30Z",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "externalId": "run-8842",
      "actor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "output": {
        "title": "Unit tests",
        "summary": "128 tests passed.",
        "text": "All suites green."
      }
    }
  ],
  "results": [
    {
      "checkRun": {
        "id": "cr_01k2ja2000e0080000000000g7",
        "repository": {
          "id": "repo_01k2ja2000e0080000000000q4",
          "name": "rocket",
          "owner": {
            "slug": "acme",
            "id": "ns_01k2ja2000e0080000000000p3",
            "type": "team"
          }
        },
        "checkSuite": {
          "id": "crg_01k2ja2000e0080000000000h8"
        },
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "key": "ci-8842-unit-tests",
        "name": "unit-tests",
        "status": "completed",
        "conclusion": "success",
        "detailsUrl": "https://ci.acme.dev/runs/8842",
        "externalUpdatedAt": "2026-08-02T14:44:30Z",
        "startedAt": "2026-08-02T14:40:00Z",
        "completedAt": "2026-08-02T14:44:30Z",
        "createdAt": "2026-08-01T09:30:00Z",
        "updatedAt": "2026-08-02T14:45:00Z",
        "externalId": "run-8842",
        "actor": {
          "user": {
            "id": "user_01k2ja2000e0080000000000c3",
            "email": "jane@acme.dev"
          }
        },
        "output": {
          "title": "Unit tests",
          "summary": "128 tests passed.",
          "text": "All suites green."
        }
      },
      "outcome": "created"
    }
  ]
}
```

### Get check run

`/v1/origin/repos///check-runs/`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single check run by server-assigned id (`cr_...`).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkRunId` string Required

Server-assigned check-run id (`cr_...`).

#### Response fields

`id` string

Server-assigned check run identifier.

`repository` object

Repository reference for the run.

`repository.id` string

Repository identifier in a container reference.

`repository.name` string

Repository name in a container reference.

`repository.owner` object

Owner reference for the repository.

`repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repository.owner.id` string

Origin owner identifier.

`repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkSuite` object

Reference to the containing check suite.

`checkSuite.id` string

Server-assigned identifier of the containing check suite.

`sha` string

Commit SHA to which the run is attached.

`baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`name` string

Display-only run name; it is not used for required-check matching.

`status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`detailsUrl` string

Separate link to the provider's full result page.

`externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`startedAt` string

Provider-reported RFC 3339 start time when supplied.

`completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`createdAt` string

RFC 3339 run creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`actor.user` object

User variant of the actor. Set when a user performed the action.

`actor.user.id` string

Public identifier for the user.

`actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`actor.app` object

App variant of the actor. Set when an app performed the action.

`actor.app.id` string

Public identifier for the app.

`actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`actor.serviceAccount.id` string

Public identifier for the service account.

`actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`output` object

Human-readable result object containing title, summary, and longer text when supplied.

`output.title` string

Short headline for the output. Maximum length: 255 characters.

`output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs/CHECK_RUN_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "cr_01k2ja2000e0080000000000g7",
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8"
  },
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "key": "ci-8842-unit-tests",
  "name": "unit-tests",
  "status": "completed",
  "conclusion": "success",
  "detailsUrl": "https://ci.acme.dev/runs/8842",
  "externalUpdatedAt": "2026-08-02T14:44:30Z",
  "startedAt": "2026-08-02T14:40:00Z",
  "completedAt": "2026-08-02T14:44:30Z",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "externalId": "run-8842",
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "output": {
    "title": "Unit tests",
    "summary": "128 tests passed.",
    "text": "All suites green."
  }
}
```

### List check run annotations

`/v1/origin/repos///check-runs//annotations`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists a check run's annotations in ascending ID order.

Annotation IDs are time-sortable, so ascending ID order is also creation order. A page token fixes the scope for the rest of the sequence.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkRunId` string Required

Server-assigned check run ID.

#### Query parameters

`pageSize` integer

Maximum annotations to return. Defaults to 30 when omitted or zero; values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`annotations` array

Page of annotations, in ascending ID order.

`annotations[].id` string

Stable Origin annotation ID. IDs are time-sortable.

`annotations[].checkRunId` string

ID of the check run the annotation belongs to.

`annotations[].annotationLevel` string

Severity of the annotation. Allowed values: `notice`, `warning`, `failure`.

`annotations[].message` string

Annotation message. May contain Markdown.

`annotations[].title` string

Annotation title. Absent when the annotation has none.

`annotations[].rawDetails` string

Raw detail text. Absent when the annotation has none.

`annotations[].createdAt` string

When the annotation was created (RFC 3339).

`annotations[].updatedAt` string

When the annotation was last updated (RFC 3339).

`annotations[].location` object

Source location. Absent for a run-level annotation.

`annotations[].location.path` string

Canonical repository-relative file path.

`annotations[].location.startLine` integer

First line of the range. 1-based and inclusive.

`annotations[].location.endLine` integer

Last line of the range. 1-based and inclusive.

`annotations[].location.columns` object

Column range. Absent unless the annotation covers a single line.

`annotations[].location.columns.startColumn` integer

First column of the range. 1-based and inclusive.

`annotations[].location.columns.endColumn` integer

Last column of the range. 1-based and inclusive.

`nextPageToken` string

Opaque cursor for the next page. Empty when there are no more results.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs/CHECK_RUN_ID/annotations' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "annotations": [
    {
      "id": "cra_01k2ja2000e0080000000000v1",
      "checkRunId": "cr_01k2ja2000e0080000000000g7",
      "annotationLevel": "warning",
      "message": "Deprecated API usage; migrate to the v2 client.",
      "title": "Deprecated API",
      "createdAt": "2026-08-02T14:45:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "location": {
        "path": "src/telemetry.ts",
        "startLine": 42,
        "endLine": 42
      }
    }
  ]
}
```

### Create check run annotations

`/v1/origin/repos///check-runs//annotations`

**Scope:** `repository:checks:write`. **Auth:** Installation token

Appends between 1 and 25 annotations to a check run in a single atomic batch.

A check run holds at most 100 annotations. A batch that would take it past that limit is rejected with `ResourceExhausted` (HTTP 429) and nothing is written; a batch outside the 1 to 25 range is rejected with `InvalidArgument` (HTTP 400). The operation is append-only and is not idempotent, so retrying after an ambiguous transport failure can append duplicates and consume capacity. Identical content is allowed.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkRunId` string Required

Server-assigned check run ID.

#### Request body

`annotations` array Required

The batch to append. Must contain between 1 and 25 entries.

`annotations[].annotationLevel` string Required

Severity of the annotation. Allowed values: `notice`, `warning`, `failure`.

`annotations[].message` string Required

Annotation message. May contain Markdown. Must be non-empty. Maximum 65,535 bytes of UTF-8.

`annotations[].title` string

Annotation title. Maximum length: 255 Unicode characters.

`annotations[].rawDetails` string

Raw detail text. Maximum 65,535 bytes of UTF-8.

`annotations[].location` object

Source location the annotation points at. Omit for a run-level annotation that is not tied to a line of code.

`annotations[].location.path` string Required

Canonical repository-relative file path. Maximum 4,096 bytes of UTF-8.

`annotations[].location.startLine` integer Required

First line of the range. 1-based and inclusive.

`annotations[].location.endLine` integer Required

Last line of the range. 1-based and inclusive, and at or after `startLine`.

`annotations[].location.columns` object

Column range within the line. Supported only when `startLine` and `endLine` are the same line, and both columns must be sent together.

`annotations[].location.columns.startColumn` integer

First column of the range. 1-based and inclusive.

`annotations[].location.columns.endColumn` integer

Last column of the range. 1-based and inclusive, and at or after `startColumn`.

#### Response fields

`annotations` array

The annotations created by this request.

`annotations[].id` string

Stable Origin annotation ID. IDs are time-sortable.

`annotations[].checkRunId` string

ID of the check run the annotation belongs to.

`annotations[].annotationLevel` string

Severity of the annotation. Allowed values: `notice`, `warning`, `failure`.

`annotations[].message` string

Annotation message. May contain Markdown.

`annotations[].title` string

Annotation title. Absent when the annotation has none.

`annotations[].rawDetails` string

Raw detail text. Absent when the annotation has none.

`annotations[].createdAt` string

When the annotation was created (RFC 3339).

`annotations[].updatedAt` string

When the annotation was last updated (RFC 3339).

`annotations[].location` object

Source location. Absent for a run-level annotation.

`annotations[].location.path` string

Canonical repository-relative file path.

`annotations[].location.startLine` integer

First line of the range. 1-based and inclusive.

`annotations[].location.endLine` integer

Last line of the range. 1-based and inclusive.

`annotations[].location.columns` object

Column range. Absent unless the annotation covers a single line.

`annotations[].location.columns.startColumn` integer

First column of the range. 1-based and inclusive.

`annotations[].location.columns.endColumn` integer

Last column of the range. 1-based and inclusive.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs/CHECK_RUN_ID/annotations' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "annotations": [
    {
      "annotationLevel": "warning",
      "message": "Deprecated API usage; migrate to the v2 client.",
      "title": "Deprecated API",
      "location": {
        "path": "src/telemetry.ts",
        "startLine": 42,
        "endLine": 42
      }
    }
  ]
}'
```

**Response shape:**

```json
{
  "annotations": [
    {
      "id": "cra_01k2ja2000e0080000000000v1",
      "checkRunId": "cr_01k2ja2000e0080000000000g7",
      "annotationLevel": "warning",
      "message": "Deprecated API usage; migrate to the v2 client.",
      "title": "Deprecated API",
      "createdAt": "2026-08-02T14:45:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "location": {
        "path": "src/telemetry.ts",
        "startLine": 42,
        "endLine": 42
      }
    }
  ]
}
```

### Rerequest check run

`/v1/origin/repos///check-runs//rerequest`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Asks the app that reported a check run to run it again. Origin records the request on the run as `rerequestedAt` and notifies the owning app with [`repository.check_run.rerequested`](#events). The app answers by posting a fresh run for the same head SHA and `key`, either a new run or an update of this one, which clears `rerequestedAt` and stores the posted status. While the request is outstanding the run's `status` is `rerequested`; its `conclusion` and timings keep describing the superseded attempt. The call returns the run with `rerequestedAt` set and `status` `rerequested`.

The run must be `completed`, must carry `isRerequestable`, must be the current attempt for its `key`, and must sit on the current head of an open pull request. Anything else returns `FailedPrecondition` (HTTP 400).

One re-request can be outstanding per run. A repeat request while `rerequestedAt` is set returns `AlreadyExists` (HTTP 409 Conflict), and the run becomes re-requestable again once the owning app has answered. Any principal holding [`repository:contents:write`](#scopes) can re-request any re-requestable run, whichever app reported it. A `checkRunId` that is unknown, or that belongs to another repository, returns `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkRunId` string Required

Server-assigned check-run id (`cr_...`).

#### Request body

The request takes no fields. Send an empty JSON object.

#### Response fields

`id` string

Server-assigned check run identifier.

`repository` object

Repository reference for the run.

`repository.id` string

Repository identifier in a container reference.

`repository.name` string

Repository name in a container reference.

`repository.owner` object

Owner reference for the repository.

`repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repository.owner.id` string

Origin owner identifier.

`repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkSuite` object

Reference to the containing check suite.

`checkSuite.id` string

Server-assigned identifier of the containing check suite.

`sha` string

Commit SHA to which the run is attached.

`baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`name` string

Display-only run name; it is not used for required-check matching.

`status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`detailsUrl` string

Separate link to the provider's full result page.

`externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`startedAt` string

Provider-reported RFC 3339 start time when supplied.

`completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`createdAt` string

RFC 3339 run creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`actor.user` object

User variant of the actor. Set when a user performed the action.

`actor.user.id` string

Public identifier for the user.

`actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`actor.app` object

App variant of the actor. Set when an app performed the action.

`actor.app.id` string

Public identifier for the app.

`actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`actor.serviceAccount.id` string

Public identifier for the service account.

`actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`output` object

Human-readable result object containing title, summary, and longer text when supplied.

`output.title` string

Short headline for the output. Maximum length: 255 characters.

`output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-runs/CHECK_RUN_ID/rerequest' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{}'
```

**Response shape:**

```json
{
  "id": "cr_01k2ja2000e0080000000000g7",
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8"
  },
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "key": "ci-8842-unit-tests",
  "name": "unit-tests",
  "status": "rerequested",
  "conclusion": "failure",
  "detailsUrl": "https://ci.acme.dev/runs/8842",
  "externalUpdatedAt": "2026-08-02T14:44:30Z",
  "startedAt": "2026-08-02T14:40:00Z",
  "completedAt": "2026-08-02T14:44:30Z",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T15:02:10Z",
  "externalId": "run-8842",
  "actor": {
    "app": {
      "id": "app_01k2ja2000e0080000000000a1",
      "displayName": "Acme CI"
    }
  },
  "output": {
    "title": "Unit tests",
    "summary": "3 of 128 tests failed."
  },
  "isRerequestable": true,
  "rerequestedAt": "2026-08-02T15:02:10Z",
  "rerequestedBy": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  }
}
```

### Get check suite

`/v1/origin/repos///check-suites/`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns check suite metadata by server-assigned id (`crg_...`). Does not embed check runs; use `ListCheckRunsForSuite` for the suite's runs.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkSuiteId` string Required

Server-assigned check suite id (`crg_...`).

#### Response fields

`id` string

Server-assigned check suite identifier.

`repository` object

Repository reference for the suite.

`repository.id` string

Repository identifier in a container reference.

`repository.name` string

Repository name in a container reference.

`repository.owner` object

Owner reference for the repository.

`repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repository.owner.id` string

Origin owner identifier.

`repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`sha` string

Commit SHA to which the suite is attached.

`baseSha` string

Comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `baseSha`. It is part of the attempt's identity, so an app can report one attempt per head and base pair. Absent for a base-agnostic attempt, which applies to every pull request at `sha`.

`key` string

Stable app-chosen required-check identity. Required checks match on app plus this key, not name.

`name` string

Display-only suite name; it is not used for required-check matching.

`detailsUrl` string

Optional link to the provider's suite-level results.

`createdAt` string

RFC 3339 suite creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest suite update.

`externalId` string

Provider identity for this suite attempt.

`actor` object

Public actor that produced the suite.

`actor.user` object

User variant of the actor. Set when a user performed the action.

`actor.user.id` string

Public identifier for the user.

`actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`actor.app` object

App variant of the actor. Set when an app performed the action.

`actor.app.id` string

Public identifier for the app.

`actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`actor.serviceAccount.id` string

Public identifier for the service account.

`actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-suites/CHECK_SUITE_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "crg_01k2ja2000e0080000000000h8",
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "key": "ci-8842",
  "name": "CI",
  "detailsUrl": "https://ci.acme.dev/runs/8842",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "externalId": "build-8842",
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  }
}
```

### List check runs for suite

`/v1/origin/repos///check-suites//check-runs`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists a suite's current check runs. When a run key was reported more than once in the suite, only the latest attempt for that key is returned; superseded attempts are omitted. [Post Check Run](#post-check-run) defines which attempt is the latest. A run that has been re-requested stays in the listing and reads as pending, with `status` `rerequested` and `rerequestedAt` set, and its superseded `conclusion` and timings unchanged, until the app that owns it answers. Read a superseded attempt by its own id with [Get Check Run](#get-check-run). Paginated.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`checkSuiteId` string Required

Server-assigned check suite id (`crg_...`).

#### Query parameters

`pageSize` integer

Max check runs to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. Encodes the last-seen check-run id scoped to this suite. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`checkRuns` array

Paginated check runs belonging to the named suite.

`checkRuns[].id` string

Server-assigned check run identifier.

`checkRuns[].repository` object

Repository reference for the run.

`checkRuns[].repository.id` string

Repository identifier in a container reference.

`checkRuns[].repository.name` string

Repository name in a container reference.

`checkRuns[].repository.owner` object

Owner reference for the repository.

`checkRuns[].repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkRuns[].repository.owner.id` string

Origin owner identifier.

`checkRuns[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkRuns[].checkSuite` object

Reference to the containing check suite.

`checkRuns[].checkSuite.id` string

Server-assigned identifier of the containing check suite.

`checkRuns[].sha` string

Commit SHA to which the run is attached.

`checkRuns[].baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`checkRuns[].key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`checkRuns[].name` string

Display-only run name; it is not used for required-check matching.

`checkRuns[].status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`checkRuns[].conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`checkRuns[].detailsUrl` string

Separate link to the provider's full result page.

`checkRuns[].externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`checkRuns[].startedAt` string

Provider-reported RFC 3339 start time when supplied.

`checkRuns[].completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`checkRuns[].createdAt` string

RFC 3339 run creation timestamp.

`checkRuns[].updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`checkRuns[].externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`checkRuns[].actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`checkRuns[].actor.user` object

User variant of the actor. Set when a user performed the action.

`checkRuns[].actor.user.id` string

Public identifier for the user.

`checkRuns[].actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkRuns[].actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkRuns[].actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkRuns[].actor.app` object

App variant of the actor. Set when an app performed the action.

`checkRuns[].actor.app.id` string

Public identifier for the app.

`checkRuns[].actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkRuns[].actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkRuns[].actor.serviceAccount.id` string

Public identifier for the service account.

`checkRuns[].actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkRuns[].actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRuns[].output` object

Human-readable result object containing title, summary, and longer text when supplied.

`checkRuns[].output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRuns[].output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`checkRuns[].isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`checkRuns[].rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`checkRuns[].rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/check-suites/CHECK_SUITE_ID/check-runs' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "checkRuns": [
    {
      "id": "cr_01k2ja2000e0080000000000g7",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      },
      "checkSuite": {
        "id": "crg_01k2ja2000e0080000000000h8"
      },
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "key": "ci-8842-unit-tests",
      "name": "unit-tests",
      "status": "completed",
      "conclusion": "success",
      "detailsUrl": "https://ci.acme.dev/runs/8842",
      "externalUpdatedAt": "2026-08-02T14:44:30Z",
      "startedAt": "2026-08-02T14:40:00Z",
      "completedAt": "2026-08-02T14:44:30Z",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "externalId": "run-8842",
      "actor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "output": {
        "title": "Unit tests",
        "summary": "128 tests passed.",
        "text": "All suites green."
      }
    }
  ]
}
```

### List check runs for commit

`/v1/origin/repos///commits//check-runs`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists a commit's current check runs across all suites: only runs belonging to each suite's latest attempt, and within each suite only the latest attempt per run key. Superseded attempts are omitted; [Post Check Run](#post-check-run) defines which attempt is the latest. A run that has been re-requested stays in the listing and reads as pending, with `status` `rerequested` and `rerequestedAt` set, and its superseded `conclusion` and timings unchanged, until the app that owns it answers. Read a superseded attempt by its own id with [Get Check Run](#get-check-run). Optionally filtered by check name and status. Paginated.

Filters apply to the collapsed set, so a run matches on its latest attempt's status and a filter never resurfaces a superseded attempt. Page tokens embed the filters they were minted under, so a token replayed under different filters is rejected; restart pagination when a filter changes.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Commit SHA (40- or 64-char hex) to list check runs for.

#### Query parameters

`pageSize` integer

Max check runs to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. Encodes the last-seen check-run id scoped to this commit and to the filters below; reusing a token under different filters returns `InvalidArgument` (HTTP 400). `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`checkName` string

Optional exact check-run name filter, matched against `checkRuns[].name`. Omit to list runs under any name.

`status` string

Optional status filter. Allowed values: `queued`, `in_progress`, `failing`, `completed`, `rerequested`. Any other value returns `InvalidArgument` (HTTP 400). Omit to list runs in any status.

#### Response fields

`checkRuns` array

Paginated check runs attached to the resolved commit SHA.

`checkRuns[].id` string

Server-assigned check run identifier.

`checkRuns[].repository` object

Repository reference for the run.

`checkRuns[].repository.id` string

Repository identifier in a container reference.

`checkRuns[].repository.name` string

Repository name in a container reference.

`checkRuns[].repository.owner` object

Owner reference for the repository.

`checkRuns[].repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkRuns[].repository.owner.id` string

Origin owner identifier.

`checkRuns[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkRuns[].checkSuite` object

Reference to the containing check suite.

`checkRuns[].checkSuite.id` string

Server-assigned identifier of the containing check suite.

`checkRuns[].sha` string

Commit SHA to which the run is attached.

`checkRuns[].baseSha` string

Comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `baseSha`. Absent for a base-agnostic run.

`checkRuns[].key` string

Stable app-chosen logical run identity; required checks may match on app, suite key, and this key.

`checkRuns[].name` string

Display-only run name; it is not used for required-check matching.

`checkRuns[].status` string

Lifecycle status; queued, in\_progress, failing, completed, or rerequested. A failing run is still going but its app already knows it will not pass: it has no conclusion yet and counts as pending for required checks. A rerequested run is a completed run whose re-run was asked for and the owning app has not answered yet: treat it as pending and render it like queued.

`checkRuns[].conclusion` string

Present for a completed or rerequested run; success, failure, neutral, cancelled, skipped, timed\_out, action\_required, or stale. On a rerequested run it is the superseded attempt's verdict, so read it only when `status` is `completed`.

`checkRuns[].detailsUrl` string

Separate link to the provider's full result page.

`checkRuns[].externalUpdatedAt` string

External update timestamp used to order updates so stale retries cannot replace newer state.

`checkRuns[].startedAt` string

Provider-reported RFC 3339 start time when supplied.

`checkRuns[].completedAt` string

Provider-reported RFC 3339 completion time when supplied.

`checkRuns[].createdAt` string

RFC 3339 run creation timestamp.

`checkRuns[].updatedAt` string

RFC 3339 timestamp for the latest persisted run update.

`checkRuns[].externalId` string

Provider identity for one attempt. Reuse it to update that attempt and use a new value for a retry.

`checkRuns[].actor` object

Public actor that produced the run. Always the owning check suite's `actor`.

`checkRuns[].actor.user` object

User variant of the actor. Set when a user performed the action.

`checkRuns[].actor.user.id` string

Public identifier for the user.

`checkRuns[].actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkRuns[].actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkRuns[].actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkRuns[].actor.app` object

App variant of the actor. Set when an app performed the action.

`checkRuns[].actor.app.id` string

Public identifier for the app.

`checkRuns[].actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkRuns[].actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkRuns[].actor.serviceAccount.id` string

Public identifier for the service account.

`checkRuns[].actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkRuns[].actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`checkRuns[].output` object

Human-readable result object containing title, summary, and longer text when supplied.

`checkRuns[].output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRuns[].output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRuns[].deadlineAt` string

Deadline recorded for the check run, as an RFC 3339 timestamp. Absent when the run has no deadline, including after the run completes.

`checkRuns[].isRerequestable` boolean

Whether the reporting app declared this run re-requestable.

`checkRuns[].rerequestedAt` string

RFC 3339 timestamp of the outstanding re-request. Absent when no re-request is pending, and cleared when the app that owns the run posts again. While it is set, `status` is `rerequested` and the run stays in the commit's latest check state and reads as pending, with `conclusion` and the timings still carrying the superseded result, so a required check blocks merging until the app answers.

`checkRuns[].rerequestedBy` object

Principal that asked for the re-run, carrying the same actor variants as `actor`. Set only while `rerequestedAt` is set, and cleared together with it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/commits/SHA/check-runs' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "checkRuns": [
    {
      "id": "cr_01k2ja2000e0080000000000g7",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      },
      "checkSuite": {
        "id": "crg_01k2ja2000e0080000000000h8"
      },
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "key": "ci-8842-unit-tests",
      "name": "unit-tests",
      "status": "completed",
      "conclusion": "success",
      "detailsUrl": "https://ci.acme.dev/runs/8842",
      "externalUpdatedAt": "2026-08-02T14:44:30Z",
      "startedAt": "2026-08-02T14:40:00Z",
      "completedAt": "2026-08-02T14:44:30Z",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "externalId": "run-8842",
      "actor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "output": {
        "title": "Unit tests",
        "summary": "128 tests passed.",
        "text": "All suites green."
      }
    }
  ]
}
```

### List check suites for commit

`/v1/origin/repos///commits//check-suites`

**Scope:** `repository:checks:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists check suites reported against a commit. Returns only the latest attempt of each suite, per reporting actor and suite key; superseded attempts are omitted, and [Post Check Run](#post-check-run) defines which attempt is the latest. Read a superseded attempt by its own id with [Get Check Suite](#get-check-suite). Returns suite metadata only (no embedded runs). Paginated.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Commit SHA (40- or 64-char hex) to list suites for.

#### Query parameters

`pageSize` integer

Max suites to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. Encodes the last-seen check-suite id scoped to this commit. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`checkSuites` array

Paginated check suites attached to the resolved commit SHA.

`checkSuites[].id` string

Server-assigned check suite identifier.

`checkSuites[].repository` object

Repository reference for the suite.

`checkSuites[].repository.id` string

Repository identifier in a container reference.

`checkSuites[].repository.name` string

Repository name in a container reference.

`checkSuites[].repository.owner` object

Owner reference for the repository.

`checkSuites[].repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`checkSuites[].repository.owner.id` string

Origin owner identifier.

`checkSuites[].repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`checkSuites[].sha` string

Commit SHA to which the suite is attached.

`checkSuites[].baseSha` string

Comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `baseSha`. It is part of the attempt's identity, so an app can report one attempt per head and base pair. Absent for a base-agnostic attempt, which applies to every pull request at `sha`.

`checkSuites[].key` string

Stable app-chosen required-check identity. Required checks match on app plus this key, not name.

`checkSuites[].name` string

Display-only suite name; it is not used for required-check matching.

`checkSuites[].detailsUrl` string

Optional link to the provider's suite-level results.

`checkSuites[].createdAt` string

RFC 3339 suite creation timestamp.

`checkSuites[].updatedAt` string

RFC 3339 timestamp for the latest suite update.

`checkSuites[].externalId` string

Provider identity for this suite attempt.

`checkSuites[].actor` object

Public actor that produced the suite.

`checkSuites[].actor.user` object

User variant of the actor. Set when a user performed the action.

`checkSuites[].actor.user.id` string

Public identifier for the user.

`checkSuites[].actor.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`checkSuites[].actor.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`checkSuites[].actor.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`checkSuites[].actor.app` object

App variant of the actor. Set when an app performed the action.

`checkSuites[].actor.app.id` string

Public identifier for the app.

`checkSuites[].actor.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`checkSuites[].actor.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`checkSuites[].actor.serviceAccount.id` string

Public identifier for the service account.

`checkSuites[].actor.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`checkSuites[].actor.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/commits/SHA/check-suites' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "checkSuites": [
    {
      "id": "crg_01k2ja2000e0080000000000h8",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      },
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "key": "ci-8842",
      "name": "CI",
      "detailsUrl": "https://ci.acme.dev/runs/8842",
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "externalId": "build-8842",
      "actor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      }
    }
  ]
}
```

## Commits and contents

A commit separates git-object metadata under `commit` from top-level repository relationships. List responses omit `stats`; [Get Commit](#get-commit) includes whole-commit aggregate `stats`. Changed files are returned only by the paginated [List Commit Files](#list-commit-files) collection. `author` and `committer` are git identities recorded in the commit, not Origin user objects.

A comparison is a summary only: it never embeds commit lists or file diffs. `status` is exactly `identical`, `ahead`, `behind`, or `diverged`; `aheadBy` and `behindBy` are commit counts. `baseCommit`, `headCommit`, and `mergeBaseCommit` use the sparse commit projection (no `stats` or files).

### List commits

`/v1/origin/repos///commits`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists commits on a branch or starting ref.

List results omit `stats`. Use [Get Commit](#get-commit) for aggregate stats and [List Commit Files](#list-commit-files) for the paginated file diff.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`sha` string

SHA, branch, tag, or symbolic ref (for example `HEAD`) to start listing from. Empty means the repo's default branch.

`pageSize` integer

Max commits to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Empty for the first page. Encodes the commit the listing started from, the walk position, and the email, time, and path filters; `sha`, `pageSize`, `authorEmails`, `committerEmails`, `since`, `until`, and `path` are ignored when a token is supplied. That commit is the full SHA `sha` resolved to on the first page, so later pages keep walking from it even if the branch or tag has moved since. A filtered page can contain fewer than `pageSize` commits while `nextPageToken` is set, and comes back empty with a token only after 100,000 scanned commits held no match. Keep paging until `nextPageToken` is empty.

`authorEmails` array

Optional Git author email filter. Matches any listed email, case-insensitively after trimming whitespace. Blank entries and duplicates are ignored. At most 100 distinct emails; empty means no filter. These are Git author emails, not Origin actor IDs.

`committerEmails` array

Optional Git committer email filter. Uses the same normalization and 100-email limit as `authorEmails`; empty means no filter. When both filters are set, a commit must match both lists.

`since` string

Optional inclusive lower bound on committer time, as an RFC 3339 timestamp (for example `2026-08-01T00:00:00Z`): only commits committed at or after it are listed. Git records committer time in whole seconds, so fractional seconds are ignored, and a rebase or cherry-pick rewrites committer time but not author time. The listing ends once it reads 100 consecutive commits older than `since`, as `git log --since` does. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`until` string

Optional inclusive upper bound on committer time, as an RFC 3339 timestamp: only commits committed at or before it are listed. A malformed timestamp, or a `since` later than `until`, returns `InvalidArgument` (HTTP 400).

`path` string

Optional repository path filter: only commits that change this path are listed, and renames aren't followed. A commit changes the path when the path's tree entry differs from at least one parent, so a merge is listed when the path differs from any of its parents, as `git log --full-history -- <path>` does. A directory path matches when any descendant changes. Surrounding whitespace and empty and `.` segments are ignored, so leading, trailing, and repeated slashes don't matter; a path with a `..` segment returns `InvalidArgument` (HTTP 400). Empty means no filter. Combined with the email and time filters, a commit must match every filter that is set.

#### Response fields

`commits` array

Sparse commits with no stats; changed files are not embedded.

`commits[].sha` string

Full commit SHA.

`commits[].commit` object

Git-object metadata nested separately from top-level repository relationships.

`commits[].commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`commits[].commit.author.name` string

Name recorded in the Git author identity.

`commits[].commit.author.email` string

Email recorded in the Git author identity.

`commits[].commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`commits[].commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`commits[].commit.committer.name` string

Name recorded in the Git identity.

`commits[].commit.committer.email` string

Email recorded in the Git identity.

`commits[].commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`commits[].commit.message` string

Commit message.

`commits[].commit.tree` object

Tree referenced by the commit.

`commits[].commit.tree.sha` string

SHA of the tree referenced by the commit.

`commits[].parents` array

Parent commit references, each containing a SHA.

`commits[].parents[].sha` string

Parent commit SHA.

`commits[].webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/commits' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "commits": [
    {
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "commit": {
        "author": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "committer": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "message": "Add launch telemetry",
        "tree": {
          "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
        }
      },
      "parents": [
        {
          "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
        }
      ],
      "stats": {
        "additions": 128,
        "deletions": 46,
        "total": 174
      },
      "webUrl": "https://cursor.com/codebase/acme/rocket/commit/9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    }
  ]
}
```

### Get commit

`/v1/origin/repos///commits/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single commit by SHA or ref with whole-commit aggregate `stats`. It does not include changed files; use [List Commit Files](#list-commit-files).

`author` and `committer` are git identities recorded in the commit, not Origin user objects.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

SHA, branch, tag, or symbolic ref (for example `HEAD`) of the commit to fetch. An abbreviated SHA resolves the same way as on [Get Git Commit](#get-git-commit).

#### Response fields

`sha` string

Full commit SHA.

`commit` object

Git-object metadata nested separately from top-level repository relationships.

`commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`commit.author.name` string

Name recorded in the Git author identity.

`commit.author.email` string

Email recorded in the Git author identity.

`commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`commit.committer.name` string

Name recorded in the Git identity.

`commit.committer.email` string

Email recorded in the Git identity.

`commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`commit.message` string

Commit message.

`commit.tree` object

Tree referenced by the commit.

`commit.tree.sha` string

SHA of the tree referenced by the commit.

`parents` array

Parent commit references, each containing a SHA.

`parents[].sha` string

Parent commit SHA.

`stats` object

Whole-commit aggregate additions, deletions, and total; included by get-commit and omitted by list projections.

`stats.additions` integer

Aggregate added lines for the commit.

`stats.deletions` integer

Aggregate deleted lines for the commit.

`stats.total` integer

Aggregate additions plus deletions for the commit.

`webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/commits/SHA' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "commit": {
    "author": {
      "name": "Jane Doe",
      "email": "jane@acme.dev",
      "date": "2026-08-01T09:30:00Z"
    },
    "committer": {
      "name": "Jane Doe",
      "email": "jane@acme.dev",
      "date": "2026-08-01T09:30:00Z"
    },
    "message": "Add launch telemetry",
    "tree": {
      "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
    }
  },
  "parents": [
    {
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    }
  ],
  "stats": {
    "additions": 128,
    "deletions": 46,
    "total": 174
  },
  "webUrl": "https://cursor.com/codebase/acme/rocket/commit/9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}
```

### List commit files

`/v1/origin/repos///commits//files`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the files changed by a commit. A file whose patch is larger than 1 MiB is listed with an empty `patch` and `patchTooLarge` set to `true`; `excludePatch` leaves every patch out.

`sha` may be a commit SHA, branch, tag, or symbolic ref such as `HEAD`. Results default to 30 files and are capped at 100. A page token fixes the resolved commit and file cursor; on later requests, `sha` must match the token. Each file includes `filename`, `status`, `additions`, `deletions`, `changes`, `patch`, `patchTooLarge`, and `previousFilename` when renamed or copied. `patch` is empty for binary files.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

SHA, branch, tag, or symbolic ref (for example `HEAD`) of the commit whose files should be listed. An abbreviated SHA resolves the same way as on [Get Git Commit](#get-git-commit).

#### Query parameters

`pageSize` integer

Max changed files to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. The token fixes the resolved commit and file cursor, so `sha` on a follow-up request must match the token. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`excludePatch` boolean

When `true`, every file's `patch` is left empty and no patch text is computed; `additions`, `deletions`, and `changes` are still set. Each page decides for itself, so send it again on a follow-up request.

#### Response fields

`files` array

Paginated changed files with filename, status, line counts, patch, and previousFilename for renamed or copied files. Binary patches are empty.

`files[].filename` string

Path of the changed file.

`files[].status` string

Change status; added, removed, modified, renamed, or copied.

`files[].additions` integer

Added line count for the file.

`files[].deletions` integer

Deleted line count for the file.

`files[].changes` integer

Total changed line count for the file.

`files[].patch` string

Unified patch; empty for binary files, when the request sets `excludePatch`, and when `patchTooLarge` is `true`.

`files[].patchTooLarge` boolean

`true` when the file's patch is larger than 1 MiB (1,048,576 bytes of UTF-8 text), so `patch` is left empty; `additions`, `deletions`, and `changes` are still set. Always `false` when the request sets `excludePatch`.

`files[].previousFilename` string

Previous path when the file was renamed or copied.

`nextPageToken` string

Token fixes the resolved commit and file cursor; subsequent sha values must match it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/commits/SHA/files' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "files": [
    {
      "filename": "src/telemetry.ts",
      "status": "modified",
      "additions": 6,
      "deletions": 3,
      "changes": 9,
      "patch": "@@ -12,6 +12,9 @@\n import { ignite } from \"./ignition\";\n+import { emitLaunchTelemetry } from \"./telemetry\";\n"
    }
  ]
}
```

### Compare commits

`/v1/origin/repos///compare/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Compares commits, refs, or tags relative to their merge base. `basehead` is `"{base}...{head}"`; refs containing "/" must use their SHA.

`base` and `head` may each be a SHA, branch, tag, or symbolic ref such as `HEAD`. The response is an unpaginated summary: `status` is `identical`, `ahead`, `behind`, or `diverged`; the three commit objects are sparse and omit `stats` and files. No `totalCommits`, embedded `commits`, or `files` fields are returned. Unrelated histories return `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`basehead` string Required

`"{base}...{head}"`, where either revision may be a SHA, branch, tag, or symbolic ref such as `HEAD`.

#### Response fields

`status` string

Comparison state; exactly identical, ahead, behind, or diverged.

`aheadBy` integer

Number of commits by which the head is ahead.

`behindBy` integer

Number of commits by which the head is behind.

`baseCommit` object

Sparse resolved base commit with no stats or files.

`baseCommit.sha` string

Full commit SHA.

`baseCommit.commit` object

Git-object metadata nested separately from top-level repository relationships.

`baseCommit.commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`baseCommit.commit.author.name` string

Name recorded in the Git author identity.

`baseCommit.commit.author.email` string

Email recorded in the Git author identity.

`baseCommit.commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`baseCommit.commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`baseCommit.commit.committer.name` string

Name recorded in the Git identity.

`baseCommit.commit.committer.email` string

Email recorded in the Git identity.

`baseCommit.commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`baseCommit.commit.message` string

Commit message.

`baseCommit.commit.tree` object

Tree referenced by the commit.

`baseCommit.commit.tree.sha` string

SHA of the tree referenced by the commit.

`baseCommit.parents` array

Parent commit references, each containing a SHA.

`baseCommit.parents[].sha` string

Parent commit SHA.

`baseCommit.webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

`headCommit` object

Sparse resolved head commit with no stats or files.

`headCommit.sha` string

Full commit SHA.

`headCommit.commit` object

Git-object metadata nested separately from top-level repository relationships.

`headCommit.commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`headCommit.commit.author.name` string

Name recorded in the Git author identity.

`headCommit.commit.author.email` string

Email recorded in the Git author identity.

`headCommit.commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`headCommit.commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`headCommit.commit.committer.name` string

Name recorded in the Git identity.

`headCommit.commit.committer.email` string

Email recorded in the Git identity.

`headCommit.commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`headCommit.commit.message` string

Commit message.

`headCommit.commit.tree` object

Tree referenced by the commit.

`headCommit.commit.tree.sha` string

SHA of the tree referenced by the commit.

`headCommit.parents` array

Parent commit references, each containing a SHA.

`headCommit.parents[].sha` string

Parent commit SHA.

`headCommit.webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

`mergeBaseCommit` object

Sparse merge-base commit with no stats or files.

`mergeBaseCommit.sha` string

Full commit SHA.

`mergeBaseCommit.commit` object

Git-object metadata nested separately from top-level repository relationships.

`mergeBaseCommit.commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`mergeBaseCommit.commit.author.name` string

Name recorded in the Git author identity.

`mergeBaseCommit.commit.author.email` string

Email recorded in the Git author identity.

`mergeBaseCommit.commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`mergeBaseCommit.commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`mergeBaseCommit.commit.committer.name` string

Name recorded in the Git identity.

`mergeBaseCommit.commit.committer.email` string

Email recorded in the Git identity.

`mergeBaseCommit.commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`mergeBaseCommit.commit.message` string

Commit message.

`mergeBaseCommit.commit.tree` object

Tree referenced by the commit.

`mergeBaseCommit.commit.tree.sha` string

SHA of the tree referenced by the commit.

`mergeBaseCommit.parents` array

Parent commit references, each containing a SHA.

`mergeBaseCommit.parents[].sha` string

Parent commit SHA.

`mergeBaseCommit.webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/compare/BASE...HEAD' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "status": "ahead",
  "aheadBy": 2,
  "behindBy": 0,
  "baseCommit": {
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "commit": {
      "author": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "committer": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "message": "Add launch telemetry",
      "tree": {
        "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
      }
    },
    "parents": [
      {
        "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      }
    ],
    "stats": {
      "additions": 128,
      "deletions": 46,
      "total": 174
    },
    "webUrl": "https://cursor.com/codebase/acme/rocket/commit/3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "headCommit": {
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "commit": {
      "author": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "committer": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "message": "Add launch telemetry",
      "tree": {
        "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
      }
    },
    "parents": [
      {
        "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      }
    ],
    "stats": {
      "additions": 128,
      "deletions": 46,
      "total": 174
    },
    "webUrl": "https://cursor.com/codebase/acme/rocket/commit/9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "mergeBaseCommit": {
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "commit": {
      "author": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "committer": {
        "name": "Jane Doe",
        "email": "jane@acme.dev",
        "date": "2026-08-01T09:30:00Z"
      },
      "message": "Add launch telemetry",
      "tree": {
        "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
      }
    },
    "parents": [
      {
        "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      }
    ],
    "stats": {
      "additions": 128,
      "deletions": 46,
      "total": 174
    },
    "webUrl": "https://cursor.com/codebase/acme/rocket/commit/3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  }
}
```

### List comparison files

`/v1/origin/repos///compare//files`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the files changed by a comparison: the diff of `head` against the merge base of `base` and `head`. A file whose patch is larger than 1 MiB is listed with an empty `patch` and `patchTooLarge` set to `true`; `excludePatch` leaves every patch out.

`basehead` is `"{base}...{head}"`; refs containing "/" must use their SHA. The file list always agrees with the summary from [Compare Commits](#compare-commits), so an `identical` or `behind` comparison returns an empty list, and unrelated histories return `404`. Results default to 30 files and are capped at 100. Each file carries the same fields as [List Commit Files](#list-commit-files).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`basehead` string Required

`"{base}...{head}"`, where either revision may be a SHA, branch, tag, or symbolic ref such as `HEAD`.

#### Query parameters

`pageSize` integer

Max changed files to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. The token is bound to the resolved comparison and file cursor, so `basehead` on a follow-up request must match the token. Origin re-resolves the comparison on every page; when its commits have moved since the token was issued, the request returns `InvalidArgument` (HTTP 400) and listing must restart from the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`excludePatch` boolean

When `true`, every file's `patch` is left empty and no patch text is computed; `additions`, `deletions`, and `changes` are still set. Each page decides for itself, so send it again on a follow-up request.

#### Response fields

`files` array

Paginated changed files with filename, status, line counts, patch, and previousFilename for renamed or copied files. Binary patches are empty.

`files[].filename` string

Path of the changed file.

`files[].status` string

Change status; added, removed, modified, renamed, or copied.

`files[].additions` integer

Added line count for the file.

`files[].deletions` integer

Deleted line count for the file.

`files[].changes` integer

Total changed line count for the file.

`files[].patch` string

Unified patch; empty for binary files, when the request sets `excludePatch`, and when `patchTooLarge` is `true`.

`files[].patchTooLarge` boolean

`true` when the file's patch is larger than 1 MiB (1,048,576 bytes of UTF-8 text), so `patch` is left empty; `additions`, `deletions`, and `changes` are still set. Always `false` when the request sets `excludePatch`.

`files[].previousFilename` string

Previous path when the file was renamed or copied.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more files.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/compare/BASE...HEAD/files' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "files": [
    {
      "filename": "src/telemetry.ts",
      "status": "modified",
      "additions": 6,
      "deletions": 3,
      "changes": 9,
      "patch": "@@ -12,6 +12,9 @@\n import { ignite } from \"./ignition\";\n+import { emitLaunchTelemetry } from \"./telemetry\";\n"
    }
  ]
}
```

### Get contents

`/v1/origin/repos///contents`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns file or directory contents at a ref. The file path is passed as the `path` query parameter (supports nested paths); omit or leave empty for the repository root directory. Files larger than 1 MiB (decoded) are rejected with `FailedPrecondition` (HTTP 400).

Files contain base64 content. Directories contain immediate children in `entries`. Directory entries are sparse children containing `type`, `name`, `path`, `sha`, and `size`; fetch a child path to read its content.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`path` string

Path to the file or directory relative to the repository root. Empty requests the root directory.

`ref` string

Commit, branch, tag, or symbolic ref (for example `HEAD`) to read from. Empty means the repository's default branch.

#### Response fields

`type` string

Content kind; file or dir.

`encoding` string

File encoding; file responses use base64.

`size` string

Decoded content size in bytes, encoded as a JSON string under the API's 64-bit integer convention. File payloads larger than 1 MiB are rejected.

`name` string

Base name of the file or directory.

`path` string

Path relative to the repository root.

`sha` string

Blob SHA for a file or tree SHA for a directory.

`content` string

Base64-encoded file body; present for a fetched file.

`entries` array

Immediate sparse children of a directory. Entries contain type, name, path, sha, and size; fetch a child path to read its content.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/contents' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "type": "file",
  "encoding": "base64",
  "size": "312",
  "name": "telemetry.ts",
  "path": "src/telemetry.ts",
  "sha": "c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0",
  "content": "Y29uc29sZS5sb2coImxhdW5jaCIpOwo="
}
```

### Batch get contents

`/v1/origin/repos///contents:batchGet`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns the contents of several explicit paths at a ref in one request. Each requested path yields a result marking whether it was found; a found path carries the same `Content` shape as `GetContents` (files as base64, directories as immediate `entries`, symlinks as files). Paths are matched exactly, with no globs or patterns, and at most 20 may be requested; duplicates are removed. Response results preserve first-seen request order. A single file larger than the [Get Contents](#get-contents) 1 MiB cap fails the whole batch with `FailedPrecondition` (HTTP 400). Uses POST because the path list travels in the request body.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`paths` array Required

Exact paths to fetch, relative to the repository root (no globs or patterns). At most 20 entries; duplicates are removed. An empty string requests the repository root directory.

`ref` string

Commit, branch, tag, or symbolic ref (for example `HEAD`) to read from. Empty means the repository's default branch.

#### Response fields

`results` array

One result per returned exact path, preserving first-seen request order.

`results[].path` string

Requested path corresponding to this result.

`results[].found` boolean

Whether the requested path exists at the resolved commit.

`results[].content` object

Content value when found is true; omitted when found is false.

`results[].content.type` string

Content kind; file or dir.

`results[].content.encoding` string

File encoding; file responses use base64.

`results[].content.size` string

Decoded content size in bytes, encoded as a JSON string under the API's 64-bit integer convention. File payloads larger than 1 MiB are rejected.

`results[].content.name` string

Base name of the file or directory.

`results[].content.path` string

Path relative to the repository root.

`results[].content.sha` string

Blob SHA for a file or tree SHA for a directory.

`results[].content.content` string

Base64-encoded file body; present for a fetched file.

`results[].content.entries` array

Immediate sparse children of a directory. Entries contain type, name, path, sha, and size; fetch a child path to read its content.

`resolvedCommitSha` string

Commit SHA to which the requested ref resolved.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/contents:batchGet' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "paths": [
    "src/telemetry.ts"
  ],
  "ref": "main"
}'
```

**Response shape:**

```json
{
  "results": [
    {
      "path": "src/telemetry.ts",
      "found": true,
      "content": {
        "type": "file",
        "encoding": "base64",
        "size": "312",
        "name": "telemetry.ts",
        "path": "src/telemetry.ts",
        "sha": "c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0",
        "content": "Y29uc29sZS5sb2coImxhdW5jaCIpOwo="
      }
    }
  ],
  "resolvedCommitSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}
```

### Grep contents

`/v1/origin/repos//:grep`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Searches the text of the files in the repository at a ref and returns the lines that match, plus any requested surrounding context lines. The search is line-oriented: a pattern never matches across a line break, and each returned entry is one line. The repository is scanned for every request, so there is no pagination and no cursor; the response is complete only when `limitHit` is false. An empty repository with no refs returns no matches and `limitHit` false. Uses POST because the search parameters travel in the request body.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`ref` string

Commit, branch, tag, or symbolic ref (for example `HEAD`) to search. Empty means the repository's default branch.

`query` string Required

The pattern to search for. By default it is a regular expression supporting character classes, quantifiers, alternation, groups, and anchors; set `literal` to search for the text exactly instead. Whitespace is significant and is searched for as given. When `literal` is false, case-insensitive matching is a leading `(?i)` in the pattern (for example `(?i)launch`) and whole-word matching is `\b` around it (for example `\blaunch\b`). An empty pattern returns `InvalidArgument` (HTTP 400). Maximum UTF-8 size: 4096 bytes.

`literal` boolean

Search for `query` as exact text rather than as a regular expression.

`caseInsensitive` boolean

Match upper and lower case as equivalent. Applied only when `literal` is true. Ignored for a regular-expression search; write a leading `(?i)` in `query` instead.

`wholeWord` boolean

Match only complete words. Applied only when `literal` is true. Ignored for a regular-expression search; write `\b` around the pattern instead.

`contextBefore` integer

How many lines immediately before each matching line to return as context. Values above 10 are reduced to 10.

`contextAfter` integer

How many lines immediately after each matching line to return as context. Values above 10 are reduced to 10.

`filterPath` string

Restrict the search to this file or directory, relative to the repository root. Empty searches the whole repository. Maximum UTF-8 size: 4096 bytes.

`includes` array

Glob patterns naming the paths to search. Matching is case-insensitive; a pattern containing no `/` matches at any depth, `*` matches within one path segment, and `**` matches across segments. When any include is present, a path matching none of them is not searched. At most 20 entries. Maximum UTF-8 size per pattern: 4096 bytes.

`excludes` array

Glob patterns naming paths to leave out, in the same syntax as `includes`. An exclude beats an include, and excluding a directory leaves out everything beneath it. At most 20 entries. Maximum UTF-8 size per pattern: 4096 bytes.

`maxResults` integer

The most matching occurrences to return. Zero requests the default of 1000, and values above 1000 are reduced to 1000. Context lines do not count toward the cap.

#### Response fields

`matches` array

The matching lines and their context lines. The order in which files and lines appear is unspecified and can differ between identical requests.

`matches[].path` string

Path to the file, relative to the repository root.

`matches[].lineNumber` integer

One-based line number of this line within the file.

`matches[].line` string

The line's text, without its trailing line terminator.

`matches[].kind` string

Whether this line carries matches or was returned as context. Allowed values: `match`, `context`.

`matches[].submatches` array

Where the matches sit inside `line`. Always empty on a context line. When `limitHit` is true, the last matching line can carry only some of its matches. Ranges that fall entirely past `line` are omitted, and ranges that would extend past `line` are reduced to the bytes that remain.

`matches[].submatches[].start` integer

Byte offset of the first byte of the match within the line.

`matches[].submatches[].end` integer

Byte offset one past the last byte of the match within the line.

`limitHit` boolean

Whether the search reached `maxResults`. Narrow `query`, `filterPath`, or the glob lists to search a smaller set of files.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME:grep' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "ref": "main",
  "query": "emitLaunchTelemetry\\(",
  "contextBefore": 1,
  "contextAfter": 1,
  "includes": [
    "*.ts"
  ],
  "excludes": [
    "**/node_modules/**"
  ],
  "maxResults": 50
}'
```

```json
{
  "matches": [
    {
      "path": "src/telemetry.ts",
      "lineNumber": 11,
      "line": "export function emitLaunchTelemetry(stage: string): void {",
      "kind": "match",
      "submatches": [
        {
          "start": 16,
          "end": 37
        }
      ]
    },
    {
      "path": "src/telemetry.ts",
      "lineNumber": 12,
      "line": "  console.log(\"launch\", stage);",
      "kind": "context",
      "submatches": []
    }
  ],
  "limitHit": false
}
```

## Git data

Low-level git objects. Reads need `repository:contents:read`, and an empty repository returns `409`. [Create Commit From Files](#create-commit-from-files) and [Create Git Ref](#create-git-ref) write git objects and need `repository:contents:write`.

Besides branches and tags, [Get Git Ref](#get-git-ref) reads a pull request's merge preview at `pull/{pullNumber}/merge` (normalized to `refs/pull/{pullNumber}/merge`): a commit that merges the pull request's current head into the tip of its base branch as of the last refresh. Origin refreshes it when the pull request is created, when its head is pushed, when it is retargeted, and when it is reopened, before the matching `pull_request.*` webhook events are published and within a bounded time budget; a refresh that does not finish in time leaves the previous ref in place, and the events still publish. Origin does not refresh it because the base branch advanced on its own, and it deletes the ref when the merge has conflicts and when the pull request closes or merges, so a `404` on an open pull request means conflicts or a preview not yet prepared. [Prepare Pull Request Merge Ref](#prepare-pull-request-merge-ref) brings it up to date with the base branch's current tip. Each pull request version also reports its own test merge in `version.potentialMergeCommit`, whose `state` tells those two cases apart; see [Pull requests](#pull-requests). The pull request's `mergeCommitSha` is a different commit, set only once it has merged.

### Get blob

`/v1/origin/repos///git/blobs/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a Git blob object by SHA. Default response is JSON with MIME-wrapped base64 `content`. Pass `Accept: application/vnd.origin.raw+json` (or `application/vnd.origin.raw`) on the REST surface to receive raw blob bytes instead. Blobs larger than 4 MiB (decoded) are rejected with `FailedPrecondition` (HTTP 400); fetch larger files by cloning the repository over [Git HTTPS](#git-https-authentication). Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Full or abbreviated hex SHA of the blob object.

#### Response fields

`sha` string

Git blob object SHA.

`size` integer

Decoded blob size as a JSON number; blobs larger than 4 MiB are rejected by the JSON endpoint.

`encoding` string

JSON blob responses use base64 encoding.

`content` string

Base64-encoded blob bytes; callers may request raw bytes with Accept: application/vnd.origin.raw.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/blobs/SHA' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "sha": "c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0",
  "size": 312,
  "encoding": "base64",
  "content": "Y29uc29sZS5sb2coImxhdW5jaCIpOwo="
}
```

### Get Git commit

`/v1/origin/repos///git/commits/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a Git commit object by SHA (or resolvable revision). This is the low-level Git Database commit shape (flat author/message/tree), not the higher-level `GetCommit` resource under `/commits/{sha}`. `sha` accepts a commit SHA, branch, tag, or symbolic ref such as `HEAD`. Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Full or abbreviated hex SHA of the commit object, or a branch, tag, or symbolic ref such as `HEAD`. An abbreviation needs at least 5 hex characters and is resolved among commit objects only; it fails when no commit or more than one commit carries it.

#### Response fields

`sha` string

Full hex commit SHA.

`author` object

Author signature from the git object.

`author.name` string

Name recorded in the Git identity.

`author.email` string

Email recorded in the Git identity.

`author.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`committer` object

Committer signature from the git object.

`committer.name` string

Name recorded in the Git identity.

`committer.email` string

Email recorded in the Git identity.

`committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`message` string

Full commit message.

`tree` object

Tree this commit points at.

`tree.sha` string

SHA of the tree referenced by the commit.

`parents` array

Parent commit SHAs (empty for a root commit).

`parents[].sha` string

Parent commit SHA.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/commits/SHA' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "author": {
    "name": "Jane Doe",
    "email": "jane@acme.dev",
    "date": "2026-08-01T09:30:00Z"
  },
  "committer": {
    "name": "Jane Doe",
    "email": "jane@acme.dev",
    "date": "2026-08-01T09:30:00Z"
  },
  "message": "Add launch telemetry",
  "tree": {
    "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
  },
  "parents": [
    {
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    }
  ]
}
```

### Create commit from files

`/v1/origin/repos///git/commits:createFromFiles`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a commit on a branch from inline file changes and advances the branch to it.

The changes apply to the tree at `expectedHeadSha`, which becomes the new commit's parent. A branch that has moved or does not exist, a set of changes that leaves the tree unchanged, a delete of a path the tree does not hold, a write a push ruleset blocks, and a repository whose contents are mirrored from another host each return `FailedPrecondition` (HTTP 400).

One request carries at most 1,000 file changes, 8 MiB per file, and 32 MiB of content in total. Exceeding a limit, repeating a path, or sending a malformed field returns `InvalidArgument` (HTTP 400), with `google.rpc.BadRequest` field violations naming the offending `files[i]` entry.

The branch must already exist. Create it with [Create Git Ref](#create-git-ref) first, then commit onto it.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`targetBranch` string Required

Branch that receives the commit, as `<branch>`, `heads/<branch>`, or `refs/heads/<branch>`. The branch must already exist. `HEAD` is rejected in every spelling.

`expectedHeadSha` string Required

Full hex SHA the target branch must currently point at. It becomes the new commit's parent. The all-zeros SHA is rejected.

`message` string Required

Commit message.

`author` object Required

Commit author. Timestamps are assigned by the server. Origin drops `<`, `>`, and newline characters from `name` and `email`, as `git commit` does, and a value with nothing left returns `InvalidArgument` (HTTP 400).

`author.name` string Required

Name recorded in the Git identity.

`author.email` string Required

Email recorded in the Git identity.

`committer` object

Commit committer. Defaults to `author` when omitted. Its `name` and `email` are cleaned the same way as `author`'s.

`committer.name` string

Name recorded in the Git identity. Required when `committer` is present.

`committer.email` string

Email recorded in the Git identity. Required when `committer` is present.

`files` array Required

File changes applied to the branch tip's tree. At least one change is required, and paths must be unique within a request.

`files[].path` string Required

Repository-relative path using `/` separators, for example `docs/changelog.md`.

`files[].content` string

New file contents, encoded per `files[].encoding`. Creates the file or replaces its contents. Set exactly one of `files[].content` and `files[].delete`.

`files[].delete` boolean

Removes the file. Must be `true` when set. Set exactly one of `files[].content` and `files[].delete`.

`files[].encoding` string

Encoding of `files[].content`. Allowed values: `utf-8` (default), `base64`. Ignored for a delete.

`files[].mode` string

File mode for `files[].content`. Allowed values: `file` (default), `executable`, `symlink`, where the contents are the link target. Ignored for a delete.

#### Response fields

`sha` string

SHA of the new commit, now the branch tip.

`treeSha` string

SHA of the new commit's root tree.

`previousHeadSha` string

Branch tip before the write; the new commit's parent.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/commits:createFromFiles' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "targetBranch": "feature/login",
  "expectedHeadSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "message": "Add login telemetry",
  "author": {
    "name": "Jane Doe",
    "email": "jane@acme.dev"
  },
  "files": [
    {
      "path": "src/login/telemetry.ts",
      "content": "export const LOGIN_EVENT = 1;"
    },
    {
      "path": "assets/login.png",
      "content": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
      "encoding": "base64"
    },
    {
      "path": "src/login/legacy.ts",
      "delete": true
    }
  ]
}'
```

**Response shape:**

```json
{
  "sha": "5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d",
  "treeSha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8",
  "previousHeadSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}
```

### Get Git ref

`/v1/origin/repos///git/ref/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single Git reference by name. `ref` is typically `heads/<branch>` or `tags/<tag>` (with or without a leading `refs/`), or the symbolic `HEAD`. Exact match only; use ListMatchingGitRefs for prefixes. Empty repositories return 409 Conflict.

`pull/<number>/merge` is a pull request's merge preview: a commit that merges its current head into the tip of its base branch as of the last refresh. It is a different commit from the pull request's `mergeCommitSha`, which is set only once the pull request has merged. The pull request's `version.potentialMergeCommit` reports the test merge per version: while a version is the latest and its `state` is `prepared`, its `sha` is the commit this ref points at.

Origin refreshes the preview when a pull request is created, when its head is pushed, when it is retargeted, and when it is reopened, before the matching `pull_request.*` webhook events publish and within a bounded time budget. A refresh that does not finish in time leaves the previous ref in place, and the events still publish. Origin does not refresh it because the base branch merely advanced, and it deletes the ref when the merge has conflicts and when the pull request closes or merges, so a `404` on an open pull request means the merge conflicts or the preview is not prepared yet. To bring it up to date with the base branch's current tip, call [Prepare Pull Request Merge Ref](#prepare-pull-request-merge-ref).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`ref` string Required

Git reference name. Typically `heads/<branch>` or `tags/<tag>`; a leading `refs/` is accepted and normalized. The symbolic `HEAD` is also accepted (returned as `ref: "HEAD"` with the tip commit), as is `pull/<number>/merge` for a pull request's merge preview. Exact match on the full ref name.

#### Response fields

`ref` string

Full ref name, e.g. "refs/heads/main".

`object` object

Object this ref points at directly (unpeeled). For annotated tags, `object.type` is "tag" and `object.sha` is the tag object SHA.

`object.sha` string

Hex SHA of the target object.

`object.type` string

One of "commit", "tree", "blob", or "tag".

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/ref/REF' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "ref": "refs/heads/main",
  "object": {
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "type": "commit"
  }
}
```

### Create Git ref

`/v1/origin/repos///git/refs`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a branch reference pointing at an existing commit.

Only branch references can be created. A tag or any other reference namespace, a branch name longer than 4,000 bytes in UTF-8, and a `sha` that is not the full hex SHA of a commit in the repository return `InvalidArgument` (HTTP 400). Creating a branch that already points at `sha` succeeds and returns the existing reference; a branch that exists at any other commit returns `AlreadyExists` (HTTP 409 Conflict). A create a push ruleset blocks, or one on a repository whose contents are mirrored from another host, returns `FailedPrecondition` (HTTP 400). A push ruleset doesn't block a caller who can bypass it on `git push`, such as one of its bypass actors whose `bypassMode` is `always`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`ref` string Required

Branch reference to create, as `refs/heads/<branch>` or `heads/<branch>`.

`sha` string Required

Full hex SHA of an existing commit that the new branch points at.

#### Response fields

`ref` string

Full ref name, e.g. "refs/heads/main".

`object` object

Object this ref points at directly (unpeeled). For a branch, `object.type` is "commit".

`object.sha` string

Hex SHA of the target object.

`object.type` string

One of "commit", "tree", "blob", or "tag".

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/refs' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "ref": "refs/heads/feature/login",
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}'
```

**Response shape:**

```json
{
  "ref": "refs/heads/feature/login",
  "object": {
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "type": "commit"
  }
}
```

### Delete Git ref

`/v1/origin/repos///git/refs/`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Deletes a branch reference. The response body is empty.

Only branch references can be deleted. A branch that does not exist returns `404`. The repository default branch, a branch a deletion rule protects, and a repository whose contents are mirrored from another host return `FailedPrecondition` (HTTP 400). Pull requests whose head is the deleted branch are closed, as after a pushed deletion. A branch whose tip moves while the delete is in flight fails with `FailedPrecondition` (HTTP 400) or `Aborted` (HTTP 409 Conflict); retry to delete the new tip.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`ref` string Required

Branch reference to delete, as `refs/heads/<branch>` or `heads/<branch>`.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/refs/REF' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### List matching Git refs

`/v1/origin/repos///git/matching-refs`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists Git references whose names start with the given prefix. REST responses unwrap to a JSON array (via `response_body`). A trailing slash on `ref` is preserved (`heads/` → `refs/heads/`). The symbolic `HEAD` is matched exactly (it is not under `refs/`). Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`ref` string

Prefix to match. Typically `heads/<prefix>` or `tags/<prefix>`; a leading `refs/` is accepted and normalized. Empty lists all refs (REST binding without a trailing path segment).

#### Response fields

The response is an array. Each item contains:

`ref` string

Full ref name, e.g. "refs/heads/main".

`object` object

Object this ref points at directly (unpeeled). For annotated tags, `object.type` is "tag" and `object.sha` is the tag object SHA.

`object.sha` string

Hex SHA of the target object.

`object.type` string

One of "commit", "tree", "blob", or "tag".

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/matching-refs' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "refs": [
    {
      "ref": "refs/heads/main",
      "object": {
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "type": "commit"
      }
    }
  ]
}
```

### List matching Git refs by path

`/v1/origin/repos///git/matching-refs/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists Git references whose names start with the given prefix. REST responses unwrap to a JSON array (via `response_body`). A trailing slash on `ref` is preserved (`heads/` → `refs/heads/`). The symbolic `HEAD` is matched exactly (it is not under `refs/`). Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`ref` string Required

Prefix to match. Typically `heads/<prefix>` or `tags/<prefix>`; a leading `refs/` is accepted and normalized. Empty lists all refs (REST binding without a trailing path segment).

#### Response fields

The response is an array. Each item contains:

`ref` string

Full ref name, e.g. "refs/heads/main".

`object` object

Object this ref points at directly (unpeeled). For annotated tags, `object.type` is "tag" and `object.sha` is the tag object SHA.

`object.sha` string

Hex SHA of the target object.

`object.type` string

One of "commit", "tree", "blob", or "tag".

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/matching-refs/REF' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "refs": [
    {
      "ref": "refs/heads/main",
      "object": {
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "type": "commit"
      }
    }
  ]
}
```

### Get tag

`/v1/origin/repos///git/tags/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns an annotated Git tag object by SHA. Lightweight tags are not tag objects and return NotFound. Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Full or abbreviated hex SHA of the annotated tag object.

#### Response fields

`sha` string

Tag object SHA (hex).

`tag` string

Tag name, e.g. "v1.0".

`message` string

Tag message.

`tagger` object

Tagger signature from the tag object.

`tagger.name` string

Name recorded in the Git identity.

`tagger.email` string

Email recorded in the Git identity.

`tagger.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`object` object

Object this tag points at.

`object.sha` string

Hex SHA of the target object.

`object.type` string

One of "commit", "tree", "blob", or "tag".

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/tags/SHA' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "sha": "e1f0a9b8c7d6e5f4a3b2c1d0e9f8a7b6c5d4e3f2",
  "tag": "v1.2.0",
  "message": "Release v1.2.0",
  "tagger": {
    "name": "Jane Doe",
    "email": "jane@acme.dev",
    "date": "2026-08-01T09:30:00Z"
  },
  "object": {
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "type": "commit"
  }
}
```

### Get tree

`/v1/origin/repos///git/trees/`

**Scope:** `repository:contents:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a Git tree object by SHA or resolvable revision. `sha` accepts a tree SHA, commit SHA, branch, tag, or symbolic ref such as `HEAD`. Set `recursive=true` (or `1`) to walk the whole tree; omitting the parameter or passing any other value lists immediate children only. Recursive listings truncate at 100,000 entries or 7 MiB and set `truncated=true`. Empty repositories return 409 Conflict.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`sha` string Required

Tree SHA, commit SHA, branch, tag, or symbolic ref such as `HEAD`.

#### Query parameters

`recursive` boolean

When true, returns the full recursive walk of the tree. Query values `true` and `1` enable recursion; omitting the parameter or passing any other value (including `false` and `0`) lists immediate children only.

#### Response fields

`sha` string

Tree object SHA (hex).

`tree` array

Entries under this tree (immediate children, or the full recursive walk).

`tree[].path` string

Path relative to the requested tree root.

`tree[].mode` string

Git mode as an octal string: "100644", "100755", "040000", "120000", "160000".

`tree[].type` string

One of "blob", "tree", or "commit" (gitlink/submodule).

`tree[].sha` string

Object SHA (hex).

`tree[].size` integer

Blob size in bytes. Unset for trees and gitlinks. `int32` ensures REST JSON emits a number; individual blobs over 2 GiB are not representable.

`truncated` boolean

May be true when a recursive tree listing is truncated.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/git/trees/SHA' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8",
  "tree": [
    {
      "path": "src/telemetry.ts",
      "mode": "100644",
      "type": "blob",
      "sha": "c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0",
      "size": 312
    }
  ],
  "truncated": false
}
```

## Grants

A grant binds one principal to one repository or one owner with one permission. These endpoints read, set, and remove the grants held directly on a resource, so access changes can be scripted and reviewed like code. Writes reuse the checks behind the Codebase permissions UI and record the same `repository.access_changed` and `namespace.access_changed` audit events. For the principal kinds, the two permission ladders, and how owner-level grants interact with repository-level ones, read [Origin Grants API](/build/agents-window/api/origin/grants-api).

### List repository grants

`/v1/origin/repos///grants`

**Scope:** `repository:settings:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the users, groups, and owning-team groups holding a permission granted directly on a repository. Permissions inherited from the repository's owner are not included.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`pageSize` integer

Max grants to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`grants` array

Grants held directly on the repository, ordered by principal kind (groups, owning-team admins, owning-team members, users) and then by id. A grant whose principal no longer exists is omitted, so a page can hold fewer than `pageSize` grants.

`grants[].user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`grants[].user.id` string

Public identifier for the user, prefixed `user_`.

`grants[].user.email` string

Email address of the user.

`grants[].user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`grants[].user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`grants[].group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`grants[].group.id` string

Public identifier for the group, prefixed `grp_`.

`grants[].teamGroup` object

One of the owning team's built-in groups, granted on the repository itself and distinct from the one inherited from the owner.

`grants[].teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`grants[].permission` string

Permission the principal holds on the repository. Allowed values: `read`, `write`, `admin`, `custom`. `custom` reports a custom policy, which [Upsert Repository Grant](#upsert-repository-grant) does not accept.

`repository` object

The repository every grant in this response belongs to. Carries the same fields as [Get Repo](#get-repo).

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/{ownerSlug}/{repoName}/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "grants": [
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      },
      "permission": "admin"
    },
    {
      "teamGroup": {
        "kind": "admins"
      },
      "permission": "admin"
    },
    {
      "teamGroup": {
        "kind": "members"
      },
      "permission": "write"
    },
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      },
      "permission": "read"
    }
  ],
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "nextPageToken": ""
}
```

### Upsert repository grant

`/v1/origin/repos///grants`

**Scope:** `repository:settings:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Sets the permission a user, group, or owning-team group holds directly on a repository, replacing any permission granted directly to that principal before. Repeating a grant the principal already holds succeeds without change. A user must be an active member of the repository owner's team or organization. A group must be one the owner's team owns, or an active group in that team's organization; otherwise the request returns `FailedPrecondition` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups, granted on the repository itself and distinct from the one inherited from the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`permission` string Required

Permission to grant. Allowed values: `read`, `write`, `admin`. `custom` returns `InvalidArgument` (HTTP 400); custom policies are outside this API.

#### Response fields

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups, granted on the repository itself and distinct from the one inherited from the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`permission` string

Permission the principal now holds on the repository.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "user": {
    "id": "user_01k2ja2000e0080000000000c3"
  },
  "permission": "write"
}'
```

**Response shape:**

```json
{
  "user": {
    "id": "user_01k2ja2000e0080000000000c3",
    "email": "jane@acme.dev"
  },
  "permission": "write"
}
```

### Delete repository grant

`/v1/origin/repos///grants`

**Scope:** `repository:settings:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes the permission a user, group, or owning-team group holds directly on a repository. Permissions inherited from the repository's owner are unaffected, so an owning-team group falls back to its owner-level default. Removing a permission the principal does not hold directly succeeds without change. The response body is empty.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups, granted on the repository itself and distinct from the one inherited from the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "group": {
    "id": "grp_01k2ja2000e0080000000000n2"
  }
}'
```

**Response:**

```text
204 No Content
```

### List namespace grants

`/v1/origin/namespaces//grants`

**Scope:** `namespace:settings:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists who has been granted access to an owner: users, groups, and the owning team's built-in admin and member groups. Each grant carries the permission it confers on every repository under the owner. Grants made on individual repositories are not included; read those with [List Repository Grants](#list-repository-grants).

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace whose grants to list.

#### Query parameters

`pageSize` integer

Max grants to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`grants` array

Grants on this page. Admin grants come first; within each run, grants are ordered by principal kind (groups, owning-team admins, owning-team members, users) and then by id. A grant whose user, group, or owning team no longer exists is omitted, so a page can hold fewer than `pageSize` grants.

`grants[].user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`grants[].user.id` string

Public identifier for the user, prefixed `user_`.

`grants[].user.email` string

Email address of the user.

`grants[].user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`grants[].user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`grants[].group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`grants[].group.id` string

Public identifier for the group, prefixed `grp_`.

`grants[].teamGroup` object

One of the owning team's built-in groups: the team's default access to the owner.

`grants[].teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`grants[].permission` string

Permission the principal holds on every repository under the owner. Allowed values: `PERMISSION_READ`, `PERMISSION_CONTRIBUTOR`, `PERMISSION_WRITE`, `PERMISSION_ADMIN`, `PERMISSION_CUSTOM`. `PERMISSION_CUSTOM` reports a custom policy, which [Upsert Namespace Grant](#upsert-namespace-grant) does not accept.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/namespaces/{namespaceSlug}/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "grants": [
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      },
      "permission": "PERMISSION_ADMIN"
    },
    {
      "teamGroup": {
        "kind": "admins"
      },
      "permission": "PERMISSION_ADMIN"
    },
    {
      "teamGroup": {
        "kind": "members"
      },
      "permission": "PERMISSION_CONTRIBUTOR"
    },
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      },
      "permission": "PERMISSION_WRITE"
    }
  ],
  "nextPageToken": ""
}
```

### Upsert namespace grant

`/v1/origin/namespaces//grants`

**Scope:** `namespace:settings:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Sets the permission a user, group, or owning-team group holds directly on an owner, replacing any permission granted directly to that principal before. Repeating a grant the principal already holds succeeds without change. The request returns `FailedPrecondition` (HTTP 400) when the user is not an active member of the owning team or its organization, when the group is neither owned by that team nor an active group in its organization, or when the write would leave the owner without an admin.

#### Path parameters

`namespaceSlug` string Required

Namespace slug.

#### Request body

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups: the team's default access to the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`permission` string Required

Permission to grant. Allowed values: `PERMISSION_READ`, `PERMISSION_CONTRIBUTOR`, `PERMISSION_WRITE`, `PERMISSION_ADMIN`. `PERMISSION_READ`, `PERMISSION_CONTRIBUTOR`, and `PERMISSION_WRITE` confer that level on the owner's internal repositories, and `PERMISSION_ADMIN` administers the owner itself. `PERMISSION_CUSTOM` returns `InvalidArgument` (HTTP 400).

#### Response fields

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups: the team's default access to the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

`permission` string

Permission the principal now holds on every repository under the owner.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "user": {
    "id": "user_01k2ja2000e0080000000000c3"
  },
  "permission": "PERMISSION_WRITE"
}'
```

**Response shape:**

```json
{
  "user": {
    "id": "user_01k2ja2000e0080000000000c3",
    "email": "jane@acme.dev"
  },
  "permission": "PERMISSION_WRITE"
}
```

### Delete namespace grant

`/v1/origin/namespaces//grants`

**Scope:** `namespace:settings:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes the permission a user, group, or owning-team group holds directly on an owner. Per-repository grants are unaffected. Removing a permission the principal does not hold directly succeeds without change, and a removal that would leave the owner without an admin returns `FailedPrecondition` (HTTP 400). The response body is empty.

#### Path parameters

`namespaceSlug` string Required

Namespace slug.

#### Request body

`user` object

A user principal. Exactly one of `user`, `group`, or `teamGroup` is present.

`user.id` string

Public identifier for the user, prefixed `user_`.

`user.email` string

Email address of the user.

`user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`group` object

A Grok Build group principal: a group the owner's team owns, or a group in that team's organization.

`group.id` string

Public identifier for the group, prefixed `grp_`.

`teamGroup` object

One of the owning team's built-in groups: the team's default access to the owner.

`teamGroup.kind` string

Which built-in group holds the grant. Allowed values: `members`, `admins`.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/grants' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "group": {
    "id": "grp_01k2ja2000e0080000000000n2"
  }
}'
```

**Response:**

```text
204 No Content
```

## Labels

A label definition belongs to one repository and is addressed by its name. Assigning labels to a pull request is a separate surface; see [Set Pull Request Labels](#set-pull-request-labels).

### List labels

`/v1/origin/repos///labels`

**Scope:** `repository:labels:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the labels defined on a repository, ordered by name.

Page tokens are bound to the repository they were minted for. A token replayed against a different repository, or any other malformed token, returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`pageSize` integer

Maximum labels to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`labels` array

Page of label definitions, ordered by name.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the read and write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`nextPageToken` string

Opaque cursor for the next page. Empty when there are no more results.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ]
}
```

### Create label

`/v1/origin/repos///labels`

**Scope:** `repository:labels:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a label on a repository.

A name already used by another label on the repository returns `AlreadyExists` (HTTP 409 Conflict). A `color` that is not six hexadecimal characters, a `name` longer than 50 characters, a `description` longer than 255 characters, or a `name` or `description` that contains a NUL character returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`name` string Required

Label name. Leading and trailing whitespace is trimmed. Maximum length: 50 characters.

`color` string Required

Six-character hex color without a leading `#`. Uppercase input is stored lowercase.

`description` string

Label description. Maximum length: 255 characters.

#### Response fields

`id` string

Public identifier for the label.

`name` string

Label name, unique within the repository. Names address the label in the read and write endpoints.

`color` string

Six-character hex color without a leading `#`.

`description` string

Label description. Absent when the label has none.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "name": "bug",
  "color": "d73a4a",
  "description": "Something isn'\''t working"
}'
```

**Response shape:**

```json
{
  "id": "lbl_01k2ja2000e0080000000000m1",
  "name": "bug",
  "color": "d73a4a",
  "description": "Something isn't working"
}
```

### Get label

`/v1/origin/repos///labels/`

**Scope:** `repository:labels:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single repository label by name.

An unknown name returns `404`. An empty `labelName` returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`labelName` string Required

Label name. Leading and trailing whitespace is trimmed before lookup.

#### Response fields

`id` string

Public identifier for the label.

`name` string

Label name, unique within the repository. Names address the label in the read and write endpoints.

`color` string

Six-character hex color without a leading `#`.

`description` string

Label description. Absent when the label has none.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/labels/LABEL_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "lbl_01k2ja2000e0080000000000m1",
  "name": "bug",
  "color": "d73a4a",
  "description": "Something isn't working"
}
```

### Delete label

`/v1/origin/repos///labels/`

**Scope:** `repository:labels:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Deletes a repository label by name. The response body is empty.

Deleting a label also removes it from every pull request it was assigned to. An unknown name returns `404`. An empty `labelName` returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`labelName` string Required

Label name. Leading and trailing whitespace is trimmed before lookup.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/labels/LABEL_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Update label

`/v1/origin/repos///labels/`

**Scope:** `repository:labels:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates a repository label identified by its current name.

Omitted fields are left unchanged, and a request that omits all three returns the label as it stands. Renaming to a name another label already uses returns `AlreadyExists` (HTTP 409 Conflict). A `color` that is not six hexadecimal characters, a `name` longer than 50 characters, a `description` longer than 255 characters, or a `name` or `description` that contains a NUL character returns `InvalidArgument` (HTTP 400). An unknown `labelName` returns `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`labelName` string Required

Current label name. Leading and trailing whitespace is trimmed before lookup.

#### Request body

`name` string

New label name. Leading and trailing whitespace is trimmed. Maximum length: 50 characters. Omit to leave unchanged.

`color` string

Six-character hex color without a leading `#`. Omit to leave unchanged.

`description` string

Label description. Maximum length: 255 characters. Omit to leave unchanged.

#### Response fields

`id` string

Public identifier for the label.

`name` string

Label name, unique within the repository. Names address the label in the read and write endpoints.

`color` string

Six-character hex color without a leading `#`.

`description` string

Label description. Absent when the label has none.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/labels/LABEL_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "color": "b60205"
}'
```

**Response shape:**

```json
{
  "id": "lbl_01k2ja2000e0080000000000m1",
  "name": "bug",
  "color": "b60205",
  "description": "Something isn't working"
}
```

## Pull requests

Closed or merged pull requests may also include `closedAt`, `mergedAt`, and `mergeCommitSha`. Treat `head.ref` and `base.ref` as opaque Origin ref strings; they may be short branch names or fully qualified `refs/heads/…` values.

`version` is the pull request's latest numbered revision. Origin records a new version when the head is pushed, when the pull request is retargeted to another base, when a pull request is reopened after its head moved while it was closed, and when [Refresh Pull Request](#refresh-pull-request) finds that the head or base branch tip moved, each with its own `headSha`, `baseSha`, and diff stats. A reopen that records a version sends [`pull_request.head_ref.pushed`](#events), the same event a push sends. The base branch advancing on its own records nothing, so `version.baseSha` (and `base.sha`, which mirrors it) is the base tip as resolved when the version was recorded and can lag the branch's current tip until the next version is recorded. Read the branch's current tip with [Get Git Ref](#get-git-ref), or record it as the pull request's newest version with [Refresh Pull Request](#refresh-pull-request).

`mergeCommitSha` is the commit the merge wrote to the base branch: set once merged, unset before. The pre-merge preview is the `pull/{pullNumber}/merge` ref, a different commit; see [Git data](#git-data).

`version.potentialMergeCommit` reports Origin's test merge of that version: whether it is `prepared`, hit a `merge_conflict`, or is still `unknown`; the base branch tip `baseSha` the merge was attempted on; and, once prepared, the merge commit's `sha`. It describes that version only, so a merged pull request keeps reporting it. `pull_request.*` webhook payloads carry it as of the event. An event waits for the preparation only within a time budget, so it can say `unknown` where a later [Get Pull Request](#get-pull-request) says `prepared` or `merge_conflict`, and no event follows when the state changes. Re-read the pull request, or call [Prepare Pull Request Merge Ref](#prepare-pull-request-merge-ref) to get a test merge on demand.

`autoMerge` is present while auto-merge is on, in [preview](#preview): Origin merges the pull request on the enabler's behalf once it's mergeable. [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) turns it on and [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge) turns it off. `pull_request.*` webhook payloads leave it out, as they leave out assigned labels; read it with [Get Pull Request](#get-pull-request).

Review `verdict` is `approve`, `request_changes`, or `comment`. `submittedAt` is absent for an unsubmitted draft review. `dismissal` is absent while the verdict remains active. Dismissed reviews remain visible in review listings. Reviews automatically superseded by a newer decision carry a server-generated message.

Comments expose a `thread` reference for grouping. Create-comment requests still accept the scalar `threadId` command parameter when replying. Resolve or reopen a thread with [Update Pull Request Thread](#update-pull-request-thread).

### List pull requests

`/v1/origin/repos///pulls`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists pull requests in a repo, optionally filtered by head branch, head commit, merge commit, base branch, author, the app or service account the author acted through, creation-time range, merge-time range, stack, labels, and state. Each pull request includes its assigned labels and, when it belongs to a stack, its `stack` membership.

Results are sorted by creation order or by last update, selected with `sortBy`, most recent first. Set `direction=asc` for the other order. Page tokens embed the sort and the filters they were minted under, so a token replayed under a different sort or filter set is rejected; restart pagination when either changes.

A pull request's `updatedAt` moves forward on pushes, visible comments and replies (inline and review comments included), submitted reviews, review requests added or removed, labels added or removed, and edits to its state, title, or description. Reactions and comments on a review that hasn't been submitted don't move it.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Query parameters

`head` string

Optional exact branch (head-ref) filter. Omit to list across every branch.

`state` string

Lifecycle filter. Allowed values: `open` (the default), `closed`, `merged`, `all`. `closed` covers every pull request that is no longer open, merged ones included; `merged` narrows to the merged subset. Any other value returns `InvalidArgument` (HTTP 400).

`pageSize` integer

Maximum results to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit it for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`author` string

Optional author filter. Pass a public actor ID exactly as this endpoint returns it in `pullRequests[].author.user.id`, `pullRequests[].author.app.id`, or `pullRequests[].author.serviceAccount.id` (`user_…`, `app_…`, or `sa_…`), or the exact email address of a user. Email matching is case-insensitive. Apps and service accounts have no email identity, so only user authors can be selected that way. An author with no pull requests returns an empty list, as does an email that resolves to no single user. Any other value returns `InvalidArgument` (HTTP 400). Filtering by email requires `repository:members:read` on the repository. Without it, an email returns `PermissionDenied` (HTTP 403), so filter by the author's ID instead.

`base` string

Optional exact base-branch filter. Accepts a short name (`main`) or a fully qualified ref (`refs/heads/main`). Omit to list across every base.

`direction` string

Sort direction along `sortBy`. `"desc"` is the default: with `sortBy=created` it returns the most recently created first, and with `sortBy=updated` the most recently updated first. `"asc"` reverses each. Any other value returns `InvalidArgument` (HTTP 400).

`since` string

Optional inclusive lower bound on creation time, as an RFC 3339 timestamp such as `2026-08-01T00:00:00Z`. Returns only pull requests created at or after that instant. To filter on merge time, use `mergedSince`. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`until` string

Optional inclusive upper bound on creation time, in the same RFC 3339 format as `since`. Returns only pull requests created at or before that instant. To filter on merge time, use `mergedUntil`. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`sortBy` string

Sort key. Allowed values: `created` (creation order, the default) or `updated` (time of last update). Any other value returns `InvalidArgument` (HTTP 400).

`headSha` string

Optional head commit filter: the full 40- or 64-character hex SHA of a pull request head, matched case-insensitively. Selects a pull request when any of its recorded versions has that head commit, current or superseded, so compare `head.sha` on each result to tell the two apart. The other filters still apply, and `state` defaults to `open`, so pass `state=all` to reach merged and closed pull requests. Malformed, abbreviated, and unknown SHAs match nothing.

`stackId` string

Optional stack filter: a stack id as returned in `pullRequests[].stack.id`. Returns only that stack's members, in the requested sort order rather than stack order, so rebuild the stack from each member's `stack.parentPullRequest`. `state` still defaults to `open`, which excludes merged members; pass `state=all` for the whole stack. A well-formed id that names no stack in this repository returns an empty list, and any other value returns `InvalidArgument` (HTTP 400).

`labels` array

Optional label filter, in [preview](#preview). Repeat the parameter once per label name, as in `labels=bug&labels=security`. A comma is part of the name, so `labels=bug,security` names a single label. Returns only pull requests that carry every named label. Origin trims whitespace around each name and counts a repeated name once. Omit the parameter, or pass only blank values, for no filter. More than 10 names, a name longer than 50 characters, or a name that isn't a label in this repository returns an empty list. The other filters still apply, and `state` still defaults to `open`.

`mergeCommitShas` array

Optional merge-commit filter. Repeat the parameter once per SHA, as in `mergeCommitShas=FIRST_SHA&mergeCommitShas=SECOND_SHA`. Each value is a full 40- or 64-character hex commit SHA, matched case-insensitively, as returned in `pullRequests[].mergeCommitSha`. Returns pull requests whose merge commit equals any listed SHA. Origin trims whitespace around each SHA and counts a repeated SHA once. Omit the parameter, or pass only blank values, for no filter. More than 100 distinct SHAs, or any value that isn't a full commit SHA, returns an empty list, and an unknown SHA matches nothing. The other filters still apply, and `state` defaults to `open`, so pass `state=merged` or `state=all`: a pull request records its merge commit only once it merges.

`mergedSince` string

Optional inclusive lower bound on merge time, as an RFC 3339 timestamp such as `2026-08-01T00:00:00Z`. Returns only pull requests whose `mergedAt` is at or after that instant. Unmerged pull requests have no `mergedAt` and never match, and `state` defaults to `open`, so pass `state=merged` or `state=all`. Combined with `since` and `until`, which bound creation time, a pull request must match every bound that is set. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`mergedUntil` string

Optional inclusive upper bound on merge time, in the same RFC 3339 format as `mergedSince`. Returns only pull requests whose `mergedAt` is at or before that instant. Unmerged pull requests never match. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`authorPerformedVia` string

Optional filter on the app or service account the author acted through. Pass the `app_…` or `sa_…` ID exactly as this endpoint returns it in `pullRequests[].author.user.performedVia.app.id` or `pullRequests[].author.user.performedVia.serviceAccount.id` (see `OriginActor` in [Resource references](#resource-references)). Returns only pull requests a user opened through that app or service account, such as their personal Grok bot. A pull request the app or service account authored itself has it as `author` and doesn't match, so filter those with `author`. Combined with `author`, a pull request must match both. An ID that no author has acted through returns an empty list. Any other value, a `user_…` ID included, returns `InvalidArgument` (HTTP 400).

#### Response fields

`pullRequests` array

Page of PullRequest snapshots; response numbers and version numbers are JSON strings.

`pullRequests[].id` string

Stable Origin pull request identifier.

`pullRequests[].number` string

Repository-local pull request number encoded as a JSON string.

`pullRequests[].state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`pullRequests[].draft` boolean

Whether the pull request is a draft.

`pullRequests[].merged` boolean

Whether the pull request has merged.

`pullRequests[].title` string

Pull request title.

`pullRequests[].body` string

Pull request description body.

`pullRequests[].head` object

The source side of the change - what is being merged in.

`pullRequests[].head.ref` string

The ref this side points at, as Origin records it.

`pullRequests[].head.sha` string

Tip commit SHA of this side at the change's latest version.

`pullRequests[].base` object

The target side of the change—what it merges into.

`pullRequests[].base.ref` string

The ref this side points at, as Origin records it.

`pullRequests[].base.sha` string

Tip commit SHA of this side at the change's latest version.

`pullRequests[].author` object

Public actor that opened the pull request.

`pullRequests[].author.user` object

User variant of the actor. Set when a user performed the action.

`pullRequests[].author.user.id` string

Public identifier for the user.

`pullRequests[].author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`pullRequests[].author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`pullRequests[].author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`pullRequests[].author.app` object

App variant of the actor. Set when an app performed the action.

`pullRequests[].author.app.id` string

Public identifier for the app.

`pullRequests[].author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`pullRequests[].author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`pullRequests[].author.serviceAccount.id` string

Public identifier for the service account.

`pullRequests[].author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`pullRequests[].author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`pullRequests[].createdAt` string

RFC 3339 pull request creation timestamp.

`pullRequests[].updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`pullRequests[].closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`pullRequests[].mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`pullRequests[].mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`pullRequests[].additions` integer

Added lines in the current pull request version.

`pullRequests[].deletions` integer

Deleted lines in the current pull request version.

`pullRequests[].changedFiles` integer

Changed file count in the current pull request version.

`pullRequests[].labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`pullRequests[].labels[].id` string

Public identifier for the label.

`pullRequests[].labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`pullRequests[].labels[].color` string

Six-character hex color without a leading `#`.

`pullRequests[].labels[].description` string

Label description. Absent when the label has none.

`pullRequests[].stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`pullRequests[].stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`pullRequests[].stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`pullRequests[].stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`pullRequests[].stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`pullRequests[].stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`pullRequests[].webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`pullRequests[].autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`pullRequests[].autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `pullRequests[].author`.

`pullRequests[].autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`pullRequests[].autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`pullRequests[].autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`pullRequests[].autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`pullRequests[].version` object

Current numbered pull request version and its head/base SHAs.

`pullRequests[].version.number` string

Monotonic pull request version number encoded as a JSON string.

`pullRequests[].version.headSha` string

Head SHA captured by this pull request version.

`pullRequests[].version.baseSha` string

Base SHA captured by this pull request version.

`pullRequests[].version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`pullRequests[].version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`pullRequests[].version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`pullRequests[].version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`pullRequests[].version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `pullRequests[].version.baseSha`, and Origin does not refresh it when the base branch merely advances.

`nextPageToken` string

Opaque continuation token returned by a list response; an empty string means there is no next page. Do not inspect or construct it, and restart pagination when repository or filters change.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "pullRequests": [
    {
      "id": "pr_01k2ja2000e0080000000000d4",
      "number": "17",
      "state": "open",
      "draft": false,
      "merged": false,
      "title": "Add launch telemetry",
      "body": "Adds structured launch telemetry to the ignition path.",
      "head": {
        "ref": "add-telemetry",
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
      },
      "base": {
        "ref": "add-telemetry-schema",
        "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      },
      "author": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "additions": 128,
      "deletions": 46,
      "changedFiles": 5,
      "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
      "labels": [
        {
          "id": "lbl_01k2ja2000e0080000000000m1",
          "name": "bug",
          "color": "d73a4a",
          "description": "Something isn't working"
        }
      ],
      "stack": {
        "id": "stk_01k2ja2000e0080000000000s1",
        "parentPullRequest": {
          "id": "pr_01k2ja2000e0080000000000d3",
          "number": "16",
          "repository": {
            "id": "repo_01k2ja2000e0080000000000q4",
            "name": "rocket",
            "owner": {
              "slug": "acme",
              "id": "ns_01k2ja2000e0080000000000p3",
              "type": "team"
            }
          }
        }
      },
      "version": {
        "number": "3",
        "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
        "createdAt": "2026-08-01T09:30:00Z"
      }
    }
  ]
}
```

### Get pull request

`/v1/origin/repos///pulls/`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single pull request, including its assigned labels.

Closed or merged pull requests may also include `closedAt`, `mergedAt`, and `mergeCommitSha`. Treat `head.ref` and `base.ref` as opaque Origin ref strings; they may be short branch names or fully qualified `refs/heads/…` values.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Response fields

`id` string

Stable Origin pull request identifier.

`number` string

Repository-local pull request number encoded as a JSON string.

`state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`draft` boolean

Whether the pull request is a draft.

`merged` boolean

Whether the pull request has merged.

`title` string

Pull request title.

`body` string

Pull request description body.

`head` object

The source side of the change - what is being merged in.

`head.ref` string

The ref this side points at, as Origin records it.

`head.sha` string

Tip commit SHA of this side at the change's latest version.

`base` object

The target side of the change—what it merges into.

`base.ref` string

The ref this side points at, as Origin records it.

`base.sha` string

Tip commit SHA of this side at the change's latest version.

`author` object

Public actor that opened the pull request.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 pull request creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`additions` integer

Added lines in the current pull request version.

`deletions` integer

Deleted lines in the current pull request version.

`changedFiles` integer

Changed file count in the current pull request version.

`labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `author`.

`autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`version` object

Current numbered pull request version and its head/base SHAs.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "pr_01k2ja2000e0080000000000d4",
  "number": "17",
  "state": "open",
  "draft": false,
  "merged": false,
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": {
    "ref": "add-telemetry",
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "base": {
    "ref": "add-telemetry-schema",
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "additions": 128,
  "deletions": 46,
  "changedFiles": 5,
  "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ],
  "stack": {
    "id": "stk_01k2ja2000e0080000000000s1",
    "parentPullRequest": {
      "id": "pr_01k2ja2000e0080000000000d3",
      "number": "16",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    }
  },
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "createdAt": "2026-08-01T09:30:00Z",
    "potentialMergeCommit": {
      "state": "prepared",
      "sha": "c7b6a5948372615049f8e7d6c5b4a3928170605f",
      "baseSha": "5e2d1c0b9a8f7e6d5c4b3a2918070605f4e3d2c1"
    }
  }
}
```

### Batch get pull requests

`/v1/origin/repos///pulls:batchGet`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns the pull requests for a batch of pull request numbers and head branches of one repository in one request. The endpoint uses `POST` because the lookup list travels in the request body.

At least one lookup is required, and a call can request at most 1,000 distinct pull numbers and head branches combined; duplicates collapse. A malformed value, such as a pull number of zero or beyond the server's range, or a string that isn't a Git ref, rejects the whole batch with `InvalidArgument` (HTTP 400) rather than counting as a miss.

When the matches exceed 1,000 pull requests in total, the batch is rejected with `FailedPrecondition` (HTTP 400) rather than truncated. A pull request that matches both a requested number and a requested head branch appears in both results. For a spelling-tolerant read of one branch, use the `head` filter of [List Pull Requests](#list-pull-requests).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`pullNumbers` array

Pull request numbers to fetch. A number that names no pull request in this repository gets a result with `found` set to `false`.

`headRefs` array

Head branches to fetch pull requests for, matched against the recorded head ref spelling (`head.ref`), whatever the pull request's state. A branch with no matching pull request gets a result with `found` set to `false`.

#### Response fields

`results` array

One result per distinct requested lookup, in request order: every `pullNumbers` entry first, then every `headRefs` entry, each list in the order the request first named its entries.

`results[].pullNumber` string

The requested pull number. Set for a `pullNumbers` lookup.

`results[].headRef` string

The requested head branch. Set for a `headRefs` lookup.

`results[].found` boolean

`true` when the lookup matched at least one pull request.

`results[].pullRequests` array

The matching pull requests, empty when `found` is `false`. A `pullNumbers` lookup matches at most one; a `headRefs` lookup matches every pull request recorded with that head branch, in ascending number order. Each entry carries the same fields as [Get Pull Request](#get-pull-request).

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls:batchGet' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "pullNumbers": [
    "17"
  ],
  "headRefs": [
    "add-telemetry"
  ]
}'
```

**Response shape:**

```json
{
  "results": [
    {
      "pullNumber": "17",
      "found": true,
      "pullRequests": [
        {
          "id": "pr_01k2ja2000e0080000000000d4",
          "number": "17",
          "state": "open",
          "draft": false,
          "merged": false,
          "title": "Add launch telemetry",
          "body": "Adds structured launch telemetry to the ignition path.",
          "head": {
            "ref": "add-telemetry",
            "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
          },
          "base": {
            "ref": "add-telemetry-schema",
            "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
          },
          "author": {
            "user": {
              "id": "user_01k2ja2000e0080000000000c3",
              "email": "jane@acme.dev"
            }
          },
          "createdAt": "2026-08-01T09:30:00Z",
          "updatedAt": "2026-08-02T14:45:00Z",
          "additions": 128,
          "deletions": 46,
          "changedFiles": 5,
          "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
          "labels": [
            {
              "id": "lbl_01k2ja2000e0080000000000m1",
              "name": "bug",
              "color": "d73a4a",
              "description": "Something isn't working"
            }
          ],
          "stack": {
            "id": "stk_01k2ja2000e0080000000000s1",
            "parentPullRequest": {
              "id": "pr_01k2ja2000e0080000000000d3",
              "number": "16",
              "repository": {
                "id": "repo_01k2ja2000e0080000000000q4",
                "name": "rocket",
                "owner": {
                  "slug": "acme",
                  "id": "ns_01k2ja2000e0080000000000p3",
                  "type": "team"
                }
              }
            }
          },
          "version": {
            "number": "3",
            "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
            "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
            "createdAt": "2026-08-01T09:30:00Z"
          }
        }
      ]
    },
    {
      "headRef": "add-telemetry",
      "found": true,
      "pullRequests": [
        {
          "id": "pr_01k2ja2000e0080000000000d4",
          "number": "17",
          "state": "open",
          "draft": false,
          "merged": false,
          "title": "Add launch telemetry",
          "body": "Adds structured launch telemetry to the ignition path.",
          "head": {
            "ref": "add-telemetry",
            "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
          },
          "base": {
            "ref": "add-telemetry-schema",
            "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
          },
          "author": {
            "user": {
              "id": "user_01k2ja2000e0080000000000c3",
              "email": "jane@acme.dev"
            }
          },
          "createdAt": "2026-08-01T09:30:00Z",
          "updatedAt": "2026-08-02T14:45:00Z",
          "additions": 128,
          "deletions": 46,
          "changedFiles": 5,
          "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
          "labels": [
            {
              "id": "lbl_01k2ja2000e0080000000000m1",
              "name": "bug",
              "color": "d73a4a",
              "description": "Something isn't working"
            }
          ],
          "stack": {
            "id": "stk_01k2ja2000e0080000000000s1",
            "parentPullRequest": {
              "id": "pr_01k2ja2000e0080000000000d3",
              "number": "16",
              "repository": {
                "id": "repo_01k2ja2000e0080000000000q4",
                "name": "rocket",
                "owner": {
                  "slug": "acme",
                  "id": "ns_01k2ja2000e0080000000000p3",
                  "type": "team"
                }
              }
            }
          },
          "version": {
            "number": "3",
            "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
            "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
            "createdAt": "2026-08-01T09:30:00Z"
          }
        }
      ]
    }
  ]
}
```

### Create pull request

`/v1/origin/repos///pulls`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a pull request from `head` into `base`.

Optional `parent_pull_number` stacks this change on another open or draft pull request in the same repository.

A `title` longer than 256 characters, or a `body` longer than 65,536 characters, returns `InvalidArgument` (HTTP 400). Both limits count Unicode code points.

A `head` with no history in common with `base` returns `InvalidArgument` (HTTP 400) and creates nothing. If a later push leaves an open pull request's head disjoint from its base, Origin closes the pull request and delivers [`pull_request.closed`](#events); a subsequent related push does not reopen it.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`title` string Required

Pull request title. Maximum length: 256 characters.

`body` string

Pull request body / description. Can be empty. Maximum length: 65,536 characters.

`head` string Required

Source branch name (the head of the change). Must resolve in the repo at call time.

`base` string Required

Target branch name (what the change merges into). Must name a branch that exists in the repo at call time. A commit SHA, a tag name, or a branch that does not exist returns `InvalidArgument` (HTTP 400).

`draft` boolean

When true, create as a draft. When false or omitted, create as open (ready for review).

`parentPullRequest` object

Optional stack parent: another open or draft pull request in the same repository. Set exactly one member. An empty selector, more than one member, or `clear` returns `InvalidArgument` (HTTP 400).

`parentPullRequest.number` string

Parent pull request number within the repository.

`parentPullRequest.id` string

Parent pull request id, as returned in `id`.

#### Response fields

`id` string

Stable Origin pull request identifier.

`number` string

Repository-local pull request number encoded as a JSON string.

`state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`draft` boolean

Whether the pull request is a draft.

`merged` boolean

Whether the pull request has merged.

`title` string

Pull request title.

`body` string

Pull request description body.

`head` object

The source side of the change - what is being merged in.

`head.ref` string

The ref this side points at, as Origin records it.

`head.sha` string

Tip commit SHA of this side at the change's latest version.

`base` object

The target side of the change—what it merges into.

`base.ref` string

The ref this side points at, as Origin records it.

`base.sha` string

Tip commit SHA of this side at the change's latest version.

`author` object

Public actor that opened the pull request.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 pull request creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`additions` integer

Added lines in the current pull request version.

`deletions` integer

Deleted lines in the current pull request version.

`changedFiles` integer

Changed file count in the current pull request version.

`labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `author`.

`autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`version` object

Current numbered pull request version and its head/base SHAs.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": "add-telemetry",
  "base": "main",
  "draft": false
}'
```

**Response shape:**

```json
{
  "id": "pr_01k2ja2000e0080000000000d4",
  "number": "17",
  "state": "open",
  "draft": false,
  "merged": false,
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": {
    "ref": "add-telemetry",
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "base": {
    "ref": "main",
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "additions": 128,
  "deletions": 46,
  "changedFiles": 5,
  "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ],
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "createdAt": "2026-08-01T09:30:00Z"
  }
}
```

### Update pull request

`/v1/origin/repos///pulls/`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates a pull request's title, body, base branch, stack parent, and/or lifecycle state.

Omitted fields are unchanged. Present fields are applied in order: metadata, then reopen/draft/ready-for-review, then base, then stack parent, then close. Close runs last so a same-request retarget can still see an open change; reopen runs before base so a closed pull can be retargeted; the stack parent runs after base so an explicit parent wins over the one a base change derives. If a later step fails, earlier steps may already have been committed.

A `title` longer than 256 characters, or a `body` longer than 65,536 characters, returns `InvalidArgument` (HTTP 400). Both limits count Unicode code points.

Reopening a closed pull request, with `state` set to `"open"` or `draft` set to `false`, requires its head branch and its base branch to exist. When either branch was deleted, the request returns `FailedPrecondition` (HTTP 400) and the pull request stays closed, even when the same request also sets `base`; push the branch again, then reopen the pull request. To merge it into another branch, send `base` once it's open.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Request body

`title` string

New title. Omitted fields are left unchanged. Maximum length: 256 characters.

`body` string

New body / description. An empty string clears the body. Maximum length: 65,536 characters.

`state` string

`"open"` or `"closed"`. `"closed"` closes the pull request. `"open"` without `draft: true` marks it ready for review, including publishing an existing draft. Reopening a pull request whose head moved while it was closed records a new `version` and sends [`pull_request.head_ref.pushed`](#events). Merged is not writable; use `MergePullRequest`.

`draft` boolean

`true` marks the pull request draft; `false` marks it ready for review (and reopens it if currently closed, which can record a new `version`). Ignored when `state` is `"closed"`.

`base` string

New base branch. Retargets the pull request and can update stack parentage when the new base is another change's head (or the default branch). Must name a branch that exists in the repo at call time; a commit SHA, a tag name, or a branch that does not exist returns `InvalidArgument` (HTTP 400).

`parentPullRequest` object

Stack parent edit. Set exactly one member: `number` or `id` stacks this pull request on that parent, replacing any current parent, and `clear` removes the parent. Omit the field to leave the stack unchanged. An empty selector, `clear: false`, or more than one member returns `InvalidArgument` (HTTP 400). This is an association only: no branch is rewritten, and `base` is retargeted only when you send it too. Origin applies it after `base`, so an explicit parent wins over the one a base change derives.

`parentPullRequest.number` string

Parent pull request number within the repository.

`parentPullRequest.id` string

Parent pull request id, as returned in `id`.

`parentPullRequest.clear` boolean

Removes the current stack parent. Only `true` is accepted.

#### Response fields

`id` string

Stable Origin pull request identifier.

`number` string

Repository-local pull request number encoded as a JSON string.

`state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`draft` boolean

Whether the pull request is a draft.

`merged` boolean

Whether the pull request has merged.

`title` string

Pull request title.

`body` string

Pull request description body.

`head` object

The source side of the change - what is being merged in.

`head.ref` string

The ref this side points at, as Origin records it.

`head.sha` string

Tip commit SHA of this side at the change's latest version.

`base` object

The target side of the change—what it merges into.

`base.ref` string

The ref this side points at, as Origin records it.

`base.sha` string

Tip commit SHA of this side at the change's latest version.

`author` object

Public actor that opened the pull request.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 pull request creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`additions` integer

Added lines in the current pull request version.

`deletions` integer

Deleted lines in the current pull request version.

`changedFiles` integer

Changed file count in the current pull request version.

`labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `author`.

`autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`version` object

Current numbered pull request version and its head/base SHAs.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "state": "open",
  "draft": false,
  "base": "main"
}'
```

**Response shape:**

```json
{
  "id": "pr_01k2ja2000e0080000000000d4",
  "number": "17",
  "state": "open",
  "draft": false,
  "merged": false,
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": {
    "ref": "add-telemetry",
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "base": {
    "ref": "main",
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "additions": 128,
  "deletions": 46,
  "changedFiles": 5,
  "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ],
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "createdAt": "2026-08-01T09:30:00Z"
  }
}
```

### Refresh pull request

`/v1/origin/repos///pulls//refresh`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Re-reads a pull request's head and base branch tips and records them as its newest version, so readers see a branch move that no push event reported. When the recorded version already matches both tips, the call writes nothing and returns `changed` set to `false`.

A merged or closed pull request returns `FailedPrecondition` (HTTP 400), and so does a pull request whose head and base share no history. A repository that mirrors from an upstream source has no Origin pull requests, so every pull number there returns `404`. An unknown pull request returns `404`; not-found and no-access are indistinguishable.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Number of the pull request to refresh.

#### Request body

The request takes no fields. Send an empty JSON object.

#### Response fields

`pullRequest` object

The pull request after the refresh; `head.sha` and `base.sha` carry the recorded tips. It carries the same fields as [Get Pull Request](#get-pull-request).

`changed` boolean

`true` when the call recorded a new version; `false` when the newest version already matched the branch tips.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/refresh' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{}'
```

**Response shape:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "state": "open",
    "draft": false,
    "merged": false,
    "title": "Add launch telemetry",
    "body": "Adds structured launch telemetry to the ignition path.",
    "head": {
      "ref": "add-telemetry",
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    },
    "base": {
      "ref": "add-telemetry-schema",
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "additions": 128,
    "deletions": 46,
    "changedFiles": 5,
    "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
    "labels": [
      {
        "id": "lbl_01k2ja2000e0080000000000m1",
        "name": "bug",
        "color": "d73a4a",
        "description": "Something isn't working"
      }
    ],
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
      "createdAt": "2026-08-01T09:30:00Z"
    }
  },
  "changed": true
}
```

### Enable pull request auto merge

`/v1/origin/repos///pulls//auto_merge`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Grok Build user credential

**Preview.** This endpoint is in preview and may change before it is generally available.

Enables auto-merge on a pull request: Origin merges it on your behalf once it's mergeable, and a stacked pull request only once it's also the lowest open pull request in its stack.

The body can choose the merge method and the merge commit's title and message. An empty body lands with the default merge method and a commit message Origin composes. The response is the pull request with `autoMerge` set. Calling it while auto-merge is already on re-arms it for the caller with this call's options.

A closed or merged pull request returns `FailedPrecondition` (HTTP 400). A draft pull request can be armed, and it merges only once it's ready for review. Retargeting the pull request with [Update Pull Request](#update-pull-request) keeps auto-merge on, and the merge lands on the base branch the pull request has then. Auto-merge never lands through a ruleset bypass: when the pull request can merge only because the principal that turned auto-merge on bypasses a rule, auto-merge waits until the rule passes. Installation user tokens and service accounts can't enable auto-merge: the request returns `PermissionDenied` (HTTP 403).

Turn auto-merge off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge). Turning it on and off sends the [`pull_request.merge_when_ready.enabled`](#events) and `pull_request.merge_when_ready.disabled` webhook events, and a merge it lands sends `pull_request.merged`.

This operation is in [preview](#preview), and its shape can change while the contract settles.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Request body

`mergeMethod` string

How the pull request lands. Allowed values: `merge`, which writes a merge commit, and `squash`, which writes a single squash commit. A method the repository doesn't allow, or that an `active` `pull_request` rule on the base branch leaves out of its `allowedMergeMethods`, is rejected with `FailedPrecondition` (HTTP 400), as [Merge Pull Request](#merge-pull-request) rejects it. `merge` is also rejected with `FailedPrecondition` (HTTP 400) when an `active` `required_linear_history` rule covers the base branch and squash merges are allowed there, because auto-merge lands without a ruleset bypass. Omit it to use the default among the methods both allow: a merge commit when allowed, otherwise a squash, and a squash when the base branch requires linear history.

`commitTitle` string

Title of the merge commit when the pull request lands: a single non-blank line of at most 288 characters. A blank, multi-line, or longer title returns `InvalidArgument` (HTTP 400). Omit it to let Origin compose the commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`commitMessage` string

Body of the merge commit, at most 65,536 characters; a longer body returns `InvalidArgument` (HTTP 400). Like `commitTitle`, it applies only when the pull request lands on its own.

#### Response fields

`id` string

Stable Origin pull request identifier.

`number` string

Repository-local pull request number encoded as a JSON string.

`state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`draft` boolean

Whether the pull request is a draft.

`merged` boolean

Whether the pull request has merged.

`title` string

Pull request title.

`body` string

Pull request description body.

`head` object

The source side of the change - what is being merged in.

`head.ref` string

The ref this side points at, as Origin records it.

`head.sha` string

Tip commit SHA of this side at the change's latest version.

`base` object

The target side of the change—what it merges into.

`base.ref` string

The ref this side points at, as Origin records it.

`base.sha` string

Tip commit SHA of this side at the change's latest version.

`author` object

Public actor that opened the pull request.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 pull request creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`additions` integer

Added lines in the current pull request version.

`deletions` integer

Deleted lines in the current pull request version.

`changedFiles` integer

Changed file count in the current pull request version.

`labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `author`.

`autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`version` object

Current numbered pull request version and its head/base SHAs.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request PUT \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/auto_merge' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "mergeMethod": "squash",
  "commitTitle": "Add launch telemetry",
  "commitMessage": "Adds structured launch telemetry to the ignition path."
}'
```

**Response shape:**

```json
{
  "id": "pr_01k2ja2000e0080000000000d4",
  "number": "17",
  "state": "open",
  "draft": false,
  "merged": false,
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": {
    "ref": "add-telemetry",
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "base": {
    "ref": "main",
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "additions": 128,
  "deletions": 46,
  "changedFiles": 5,
  "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ],
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "createdAt": "2026-08-01T09:30:00Z"
  },
  "autoMerge": {
    "enabledBy": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "enabledAt": "2026-08-02T14:45:00Z",
    "mergeMethod": "squash",
    "commitTitle": "Add launch telemetry",
    "commitMessage": "Adds structured launch telemetry to the ignition path."
  }
}
```

### Disable pull request auto merge

`/v1/origin/repos///pulls//auto_merge`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

**Preview.** This endpoint is in preview and may change before it is generally available.

Turns auto-merge off on a pull request and returns the pull request with `autoMerge` unset.

It succeeds without change when auto-merge isn't on. Turning auto-merge off sends the [`pull_request.merge_when_ready.disabled`](#events) webhook event.

This operation is in [preview](#preview), and its shape can change while the contract settles.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Response fields

`id` string

Stable Origin pull request identifier.

`number` string

Repository-local pull request number encoded as a JSON string.

`state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`draft` boolean

Whether the pull request is a draft.

`merged` boolean

Whether the pull request has merged.

`title` string

Pull request title.

`body` string

Pull request description body.

`head` object

The source side of the change - what is being merged in.

`head.ref` string

The ref this side points at, as Origin records it.

`head.sha` string

Tip commit SHA of this side at the change's latest version.

`base` object

The target side of the change—what it merges into.

`base.ref` string

The ref this side points at, as Origin records it.

`base.sha` string

Tip commit SHA of this side at the change's latest version.

`author` object

Public actor that opened the pull request.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 pull request creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`additions` integer

Added lines in the current pull request version.

`deletions` integer

Deleted lines in the current pull request version.

`changedFiles` integer

Changed file count in the current pull request version.

`labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

`stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `author`.

`autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`version` object

Current numbered pull request version and its head/base SHAs.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/auto_merge' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "pr_01k2ja2000e0080000000000d4",
  "number": "17",
  "state": "open",
  "draft": false,
  "merged": false,
  "title": "Add launch telemetry",
  "body": "Adds structured launch telemetry to the ignition path.",
  "head": {
    "ref": "add-telemetry",
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
  },
  "base": {
    "ref": "main",
    "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "additions": 128,
  "deletions": 46,
  "changedFiles": 5,
  "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ],
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
    "createdAt": "2026-08-01T09:30:00Z"
  }
}
```

### Restore pull request branch

`/v1/origin/repos///pulls//restore_branch`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Re-creates a merged or closed pull request's head branch at the last commit the pull request recorded.

An open or draft pull request returns `FailedPrecondition` (HTTP 400), and so does a re-create that a push ruleset blocks. The branch is created only when it is absent: a branch already back at that commit returns `changed` set to `false`, and a branch that exists at any other commit returns `FailedPrecondition` (HTTP 400), so unrelated work is never overwritten.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Number of the merged or closed pull request whose head branch to restore.

#### Request body

The request takes no fields. Send an empty JSON object.

#### Response fields

`changed` boolean

`true` when the call re-created the branch; `false` when the branch already pointed at the restored commit, so nothing was written.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/restore_branch' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{}'
```

**Response shape:**

```json
{
  "changed": true
}
```

### List pull request comments

`/v1/origin/repos///pulls//comments`

**Scope:** `repository:pull_requests:reviews:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists every comment on a pull request in chronological order, optionally bounded to a creation-time window. Each comment carries its full thread: id, diff anchor, and resolution state. Group the flat response by `thread.id` without a second request.

Page tokens embed the filters they were minted under, so a token replayed with different filters is rejected; restart pagination when a filter changes.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Query parameters

`pageSize` integer

Maximum comments to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit it for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`since` string

Optional inclusive lower bound on comment creation time, as an RFC 3339 timestamp such as `2026-08-01T00:00:00Z`. Returns only comments created at or after that instant. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`until` string

Optional inclusive upper bound on comment creation time, in the same RFC 3339 format as `since`. Returns only comments created at or before that instant. A malformed timestamp returns `InvalidArgument` (HTTP 400).

`threadIds` array

Optional thread IDs that restrict the listing to comments in those threads. Omit to return every comment on the pull request. Duplicates are ignored, so the limit of 20 applies to distinct IDs. A longer list, or an empty ID, returns `InvalidArgument` (HTTP 400).

#### Response fields

`comments` array

Visible general and inline comments as one flat chronological list; group them by thread.id.

`comments[].id` string

Stable pull request comment identifier.

`comments[].thread` object

The thread this comment belongs to, including its diff anchor and resolution state.

`comments[].thread.id` string

Stable identity of the thread. Group comments in one discussion by this value.

`comments[].thread.version` object

Pull request version the thread was filed against, including its head and base SHAs. The anchor is fixed to this version and does not move as the pull request gains versions.

`comments[].thread.version.number` string

Monotonic pull request version number encoded as a JSON string.

`comments[].thread.version.headSha` string

Head SHA captured by this pull request version.

`comments[].thread.version.baseSha` string

Base SHA captured by this pull request version.

`comments[].thread.path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`comments[].thread.side` string

Diff side of the anchor. Allowed values: `left`, `right`. Unset for general-discussion threads.

`comments[].thread.startLine` integer

First line of the anchored range in the `side` version of the file. `0` for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`comments[].thread.endLine` integer

Inclusive last line of the anchored range. `0` when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`comments[].thread.resolvedAt` string

RFC 3339 timestamp for when the thread was resolved. Unset while the thread is open.

`comments[].thread.createdAt` string

RFC 3339 thread creation timestamp.

`comments[].thread.updatedAt` string

RFC 3339 timestamp for the latest thread update.

`comments[].body` string

Comment text.

`comments[].author` object

Public actor that authored the comment.

`comments[].author.user` object

User variant of the actor. Set when a user performed the action.

`comments[].author.user.id` string

Public identifier for the user.

`comments[].author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`comments[].author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`comments[].author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`comments[].author.app` object

App variant of the actor. Set when an app performed the action.

`comments[].author.app.id` string

Public identifier for the app.

`comments[].author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`comments[].author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`comments[].author.serviceAccount.id` string

Public identifier for the service account.

`comments[].author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`comments[].author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`comments[].createdAt` string

RFC 3339 comment creation timestamp.

`comments[].updatedAt` string

RFC 3339 timestamp for the latest comment edit.

`comments[].reactions` array

Every reaction on the comment, oldest first. A newly created comment has none.

`comments[].reactions[].content` string

The reaction's name, for the eight emoji that have one: `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, or `eyes`. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction.

`comments[].reactions[].reactor` object

The principal that placed the reaction, with the same fields as `comments[].author`. Absent when the reactor's account was deleted.

`comments[].reactions[].emoji` string

The emoji, such as `✅`, exactly as it was placed.

`pullRequest` object

Container PullRequestReference included alongside the comments page.

`pullRequest.id` string

Stable pull request identifier.

`pullRequest.number` string

Repository-local pull request number encoded as a JSON string.

`pullRequest.repository` object

Repository container reference for the pull request.

`pullRequest.repository.id` string

Repository identifier in a container reference.

`pullRequest.repository.name` string

Repository name in a container reference.

`pullRequest.repository.owner` object

Owner reference for the repository.

`pullRequest.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`pullRequest.repository.owner.id` string

Origin owner identifier.

`pullRequest.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more comments.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/comments' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "comments": [
    {
      "id": "cmt_01k2ja2000e0080000000000e5",
      "thread": {
        "id": "cth_01k2ja2000e0080000000000s6",
        "version": {
          "number": "3",
          "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
          "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
        },
        "path": "src/telemetry/retry.ts",
        "side": "right",
        "startLine": 42,
        "endLine": 45,
        "createdAt": "2026-08-01T09:30:00Z",
        "updatedAt": "2026-08-02T14:45:00Z"
      },
      "body": "Should the retry budget be configurable?",
      "author": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "reactions": [
        {
          "content": "heart",
          "reactor": {
            "user": {
              "id": "user_01k2ja2000e0080000000000c3",
              "email": "jane@acme.dev"
            }
          },
          "emoji": "❤️"
        },
        {
          "content": "heart",
          "reactor": {
            "app": {
              "id": "app_01k2ja2000e0080000000000a1",
              "displayName": "Acme CI"
            }
          },
          "emoji": "❤️"
        }
      ]
    }
  ],
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  }
}
```

### Get pull request comment

`/v1/origin/repos///pulls/comments/`

**Scope:** `repository:pull_requests:reviews:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single pull request comment by its stable Origin id. A comment outside the authorized repository, or a pending-review comment not visible to the caller, returns `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`commentId` string Required

#### Response fields

`id` string

Stable pull request comment identifier.

`thread` object

The thread this comment belongs to, including its diff anchor and resolution state.

`thread.id` string

Stable identity of the thread. Group comments in one discussion by this value.

`thread.version` object

Pull request version the thread was filed against, including its head and base SHAs. The anchor is fixed to this version and does not move as the pull request gains versions.

`thread.version.number` string

Monotonic pull request version number encoded as a JSON string.

`thread.version.headSha` string

Head SHA captured by this pull request version.

`thread.version.baseSha` string

Base SHA captured by this pull request version.

`thread.path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`thread.side` string

Diff side of the anchor. Allowed values: `left`, `right`. Unset for general-discussion threads.

`thread.startLine` integer

First line of the anchored range in the `side` version of the file. `0` for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.endLine` integer

Inclusive last line of the anchored range. `0` when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.resolvedAt` string

RFC 3339 timestamp for when the thread was resolved. Unset while the thread is open.

`thread.createdAt` string

RFC 3339 thread creation timestamp.

`thread.updatedAt` string

RFC 3339 timestamp for the latest thread update.

`body` string

Comment text.

`author` object

Public actor that authored the comment.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 comment creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest comment edit.

`reactions` array

Every reaction on the comment, oldest first. A newly created comment has none.

`reactions[].content` string

The reaction's name, for the eight emoji that have one: `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, or `eyes`. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction.

`reactions[].reactor` object

The principal that placed the reaction, with the same fields as `author`. Absent when the reactor's account was deleted.

`reactions[].emoji` string

The emoji, such as `✅`, exactly as it was placed.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/comments/COMMENT_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "cmt_01k2ja2000e0080000000000e5",
  "thread": {
    "id": "cth_01k2ja2000e0080000000000s6",
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "path": "src/telemetry/retry.ts",
    "side": "right",
    "startLine": 42,
    "endLine": 45,
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z"
  },
  "body": "Should the retry budget be configurable?",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "reactions": [
    {
      "content": "heart",
      "reactor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "emoji": "❤️"
    },
    {
      "content": "heart",
      "reactor": {
        "app": {
          "id": "app_01k2ja2000e0080000000000a1",
          "displayName": "Acme CI"
        }
      },
      "emoji": "❤️"
    }
  ]
}
```

### Delete pull request comment

`/v1/origin/repos///pulls/comments/`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Deletes a pull request comment by its stable Origin id. The response body is empty.

The comment's author can always delete it. Any other caller must hold write access to the repository, which `repository:contents:write` grants, and otherwise receives `PermissionDenied` (HTTP 403). Deleting the last comment of a thread removes the thread; deleting any other comment, the thread opener included, leaves the thread and its remaining comments in place. Thread resolution is not a gate. Reactions to the comment and its edit history are removed with it.

An unknown id, an already-deleted comment, and a comment in another repository all return `404`. A malformed id returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`commentId` string Required

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/comments/COMMENT_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Create pull request comment

`/v1/origin/repos///pulls//comments`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a comment on an Origin pull request. The comment targets exactly one of four things: `threadId` replies to an existing thread, general-discussion and inline alike; `inline` opens a new thread anchored to a line range in the pull request version's diff; `file` opens a new thread on a whole file in that diff; supplying none of them opens a new general-discussion thread. Bodies longer than 65,536 characters are rejected with `InvalidArgument` (HTTP 400).

An `inline` anchor must reference the version's diff. The `path` must be part of that diff, and the `side` must have content there, so anchoring `left` on an added file or `right` on a deleted file is rejected with `InvalidArgument` (HTTP 400). Any line of a changed file anchors, and the range is not restricted to the diff's hunks. The range must fit the file on the anchored side, which `left` reads at the base commit and `right` at the head: a range running past the last line is rejected with `InvalidArgument` (HTTP 400). Origin never falls back to a general-discussion comment when an anchor is invalid.

A `file` anchor carries the path alone. Origin derives the side from the file's change kind, the base version for a deleted file and the head version otherwise, and returns it on `thread.side`. Send the deleted path for a deletion and the head path for every other change. A path outside the diff is rejected with `InvalidArgument` (HTTP 400), as is a renamed file's pre-rename source path.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Request body

`body` string Required

Comment text. Maximum length: 65,536 characters, counted as Unicode code points.

`threadId` string

Existing thread id to reply to. Omit to open a new thread. Cannot be combined with `versionNumber`.

`inline` object

Diff anchor for a new inline thread. Cannot be combined with `threadId`.

`inline.path` string Required

File path in the pull request version's diff.

`inline.side` string Required

Diff side of the anchor. Allowed values: `left` for the base version of the file, `right` for the head version.

`inline.startLine` integer Required

First 1-based line of the anchored range in the `side` version of the file. The range must not run past the end of that file.

`inline.endLine` integer

Inclusive last line of the anchored range. Must be greater than or equal to `startLine`. Omit for a single-line anchor.

`file` object

Anchor for a new file-level thread on a whole file in the pull request version's diff. Cannot be combined with `threadId` or `inline`.

`file.path` string Required

File path in the pull request version's diff: the deleted path for a deletion, the head path otherwise.

`versionNumber` string

Pull request version number to file a new thread against. `0` or unset means the latest version at call time. Only meaningful for new threads.

#### Response fields

`id` string

Stable pull request comment identifier.

`thread` object

The thread this comment belongs to. A reply carries the thread id only, and a new general-discussion thread carries the id and timestamps; a new inline thread carries the full anchor. Read [Get Pull Request Comment](#get-pull-request-comment) or [List Pull Request Comments](#list-pull-request-comments) for complete thread state.

`thread.id` string

Stable identity of the thread. Group comments in one discussion by this value.

`thread.version` object

Pull request version the thread was filed against, including its head and base SHAs. The anchor is fixed to this version and does not move as the pull request gains versions.

`thread.version.number` string

Monotonic pull request version number encoded as a JSON string.

`thread.version.headSha` string

Head SHA captured by this pull request version.

`thread.version.baseSha` string

Base SHA captured by this pull request version.

`thread.path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`thread.side` string

Diff side of the anchor. Allowed values: `left`, `right`. Unset for general-discussion threads.

`thread.startLine` integer

First line of the anchored range in the `side` version of the file. `0` for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.endLine` integer

Inclusive last line of the anchored range. `0` when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.resolvedAt` string

RFC 3339 timestamp for when the thread was resolved. Unset while the thread is open.

`thread.createdAt` string

RFC 3339 thread creation timestamp.

`thread.updatedAt` string

RFC 3339 timestamp for the latest thread update.

`body` string

Comment text.

`author` object

Public actor that authored the comment.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 comment creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest comment edit.

`reactions` array

Every reaction on the comment, oldest first. A newly created comment has none.

`reactions[].content` string

The reaction's name, for the eight emoji that have one: `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, or `eyes`. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction.

`reactions[].reactor` object

The principal that placed the reaction, with the same fields as `author`. Absent when the reactor's account was deleted.

`reactions[].emoji` string

The emoji, such as `✅`, exactly as it was placed.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/comments' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "body": "Should the retry budget be configurable?"
}'
```

**Response shape:**

```json
{
  "id": "cmt_01k2ja2000e0080000000000e5",
  "thread": {
    "id": "cth_01k2ja2000e0080000000000s6",
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "path": "src/telemetry/retry.ts",
    "side": "right",
    "startLine": 42,
    "endLine": 45,
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z"
  },
  "body": "Should the retry budget be configurable?",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "reactions": []
}
```

### Update pull request comment

`/v1/origin/repos///pulls/comments/`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates a pull request comment by its stable Origin id.

Replaces the comment body. The comment must belong to the repository in the path, be visible to the caller, and have been authored by that caller. Cross-repository and hidden pending-review comments return `404`; a visible comment owned by another actor returns `403`. Bodies longer than 65,536 characters are rejected with `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`commentId` string Required

#### Request body

`body` string Required

Replacement comment text. Maximum length: 65,536 characters, counted as Unicode code points.

#### Response fields

`id` string

Stable pull request comment identifier.

`thread` object

The thread this comment belongs to, including its diff anchor and resolution state.

`thread.id` string

Stable identity of the thread. Group comments in one discussion by this value.

`thread.version` object

Pull request version the thread was filed against, including its head and base SHAs. The anchor is fixed to this version and does not move as the pull request gains versions.

`thread.version.number` string

Monotonic pull request version number encoded as a JSON string.

`thread.version.headSha` string

Head SHA captured by this pull request version.

`thread.version.baseSha` string

Base SHA captured by this pull request version.

`thread.path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`thread.side` string

Diff side of the anchor. Allowed values: `left`, `right`. Unset for general-discussion threads.

`thread.startLine` integer

First line of the anchored range in the `side` version of the file. `0` for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.endLine` integer

Inclusive last line of the anchored range. `0` when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`thread.resolvedAt` string

RFC 3339 timestamp for when the thread was resolved. Unset while the thread is open.

`thread.createdAt` string

RFC 3339 thread creation timestamp.

`thread.updatedAt` string

RFC 3339 timestamp for the latest thread update.

`body` string

Comment text.

`author` object

Public actor that authored the comment.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`createdAt` string

RFC 3339 comment creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest comment edit.

`reactions` array

Every reaction on the comment, oldest first. A newly created comment has none.

`reactions[].content` string

The reaction's name, for the eight emoji that have one: `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, or `eyes`. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction.

`reactions[].reactor` object

The principal that placed the reaction, with the same fields as `author`. Absent when the reactor's account was deleted.

`reactions[].emoji` string

The emoji, such as `✅`, exactly as it was placed.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/comments/COMMENT_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "body": "Should the retry budget be configurable?"
}'
```

**Response shape:**

```json
{
  "id": "cmt_01k2ja2000e0080000000000e5",
  "thread": {
    "id": "cth_01k2ja2000e0080000000000s6",
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "path": "src/telemetry/retry.ts",
    "side": "right",
    "startLine": 42,
    "endLine": 45,
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z"
  },
  "body": "Should the retry budget be configurable?",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-02T14:45:00Z",
  "reactions": [
    {
      "content": "heart",
      "reactor": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "emoji": "❤️"
    },
    {
      "content": "heart",
      "reactor": {
        "app": {
          "id": "app_01k2ja2000e0080000000000a1",
          "displayName": "Acme CI"
        }
      },
      "emoji": "❤️"
    }
  ]
}
```

### Add pull request comment reaction

`/v1/origin/repos///pulls/comments//reactions`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Adds the caller's reaction to a pull request comment. The response body is empty.

A caller holds at most one reaction of each emoji on a comment, so adding one the caller already holds succeeds without change and delivers no [`pull_request.comment.reaction.added`](#events) event. With an installation access token, the caller is the installation's app.

A comment outside the repository in the path, or a pending-review comment not visible to the caller, returns `404`. A comment in the caller's own unsubmitted review returns `FailedPrecondition` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`commentId` string Required

#### Request body

`emoji` string Required

The emoji to place, such as `✅`, stored exactly as sent. At most 32 Unicode code points, with no control characters or unpaired surrogates; `.` and `..` are rejected, and so is any value containing `@`. A missing or invalid value returns `InvalidArgument` (HTTP 400).

#### Response fields

Successful requests return no response body.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/comments/COMMENT_ID/reactions' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "emoji": "✅"
}'
```

**Response:**

```text
204 No Content
```

### Remove pull request comment reaction

`/v1/origin/repos///pulls/comments//reactions/`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes the caller's reaction from a pull request comment. The response body is empty.

Removing a reaction the caller doesn't hold succeeds without change, and the same reaction placed by other principals is never affected. With an installation access token, the caller is the installation's app.

A comment outside the repository in the path, or a pending-review comment not visible to the caller, returns `404`. A comment in the caller's own unsubmitted review returns `FailedPrecondition` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`commentId` string Required

`emoji` string Required

The emoji to remove, exactly as it appears in the comment's `reactions`, percent-encoded in the path: `✅` is `%E2%9C%85`. A value containing `@` is rejected.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/comments/COMMENT_ID/reactions/%E2%9C%85' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Update pull request thread

`/v1/origin/repos///pulls/threads/`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Resolves or reopens a pull request comment thread and returns the thread's updated state. Resolving an already-resolved thread, or reopening an already-open one, is a no-op.

The thread must belong to the repository in the path; a thread stored on another repository returns `404`. Replying to a resolved thread with [Create Pull Request Comment](#create-pull-request-comment) is allowed and does not reopen it.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`threadId` string Required

Stable Origin thread ID.

#### Request body

`resolved` boolean Required

Target resolution state. `true` resolves the thread; `false` reopens it.

#### Response fields

`id` string

Stable identity of the thread. Group comments in one discussion by this value.

`version` object

Pull request version the thread was filed against, including its head and base SHAs. The anchor is fixed to this version and does not move as the pull request gains versions.

`version.number` string

Monotonic pull request version number encoded as a JSON string.

`version.headSha` string

Head SHA captured by this pull request version.

`version.baseSha` string

Base SHA captured by this pull request version.

`path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`side` string

Diff side of the anchor. Allowed values: `left`, `right`. Unset for general-discussion threads.

`startLine` integer

First line of the anchored range in the `side` version of the file. `0` for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`endLine` integer

Inclusive last line of the anchored range. `0` when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`resolvedAt` string

RFC 3339 timestamp for when the thread was resolved. Unset while the thread is open.

`createdAt` string

RFC 3339 thread creation timestamp.

`updatedAt` string

RFC 3339 timestamp for the latest thread update.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/threads/THREAD_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "resolved": true
}'
```

**Response shape:**

```json
{
  "id": "cth_01k2ja2000e0080000000000s6",
  "version": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "path": "src/telemetry/retry.ts",
  "side": "right",
  "startLine": 42,
  "endLine": 45,
  "resolvedAt": "2026-08-03T10:00:00Z",
  "createdAt": "2026-08-01T09:30:00Z",
  "updatedAt": "2026-08-03T10:00:00Z"
}
```

### List pull request commits

`/v1/origin/repos///pulls//commits`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the commits in a pull request.

Returns the pull request's commits as sparse `Commit` objects (no `stats`). Results default to 30 and are capped at 100, with at most 250 commits visible overall. A page token fixes the pull request version and commit cursor; a token that no longer matches the current head or base returns `400`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Query parameters

`pageSize` integer

Max commits to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. The token is bound to the repository, pull request version, and commit offset. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`commits` array

Sparse commits with no stats, with at most 250 commits visible overall.

`commits[].sha` string

Full commit SHA.

`commits[].commit` object

Git-object metadata nested separately from top-level repository relationships.

`commits[].commit.author` object

Git author identity recorded in the commit, not an Origin user object.

`commits[].commit.author.name` string

Name recorded in the Git author identity.

`commits[].commit.author.email` string

Email recorded in the Git author identity.

`commits[].commit.author.date` string

RFC 3339 date recorded in the Git author identity.

`commits[].commit.committer` object

Git committer identity recorded in the commit, not an Origin user object.

`commits[].commit.committer.name` string

Name recorded in the Git identity.

`commits[].commit.committer.email` string

Email recorded in the Git identity.

`commits[].commit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`commits[].commit.message` string

Commit message.

`commits[].commit.tree` object

Tree referenced by the commit.

`commits[].commit.tree.sha` string

SHA of the tree referenced by the commit.

`commits[].parents` array

Parent commit references, each containing a SHA.

`commits[].parents[].sha` string

Parent commit SHA.

`commits[].webUrl` string

Output-only web URL for this commit on Grok Build. Absent when Origin can't form a link for it.

`nextPageToken` string

Token fixes the pull request version and commit cursor; a token stale against the current head or base returns 400.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/commits' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "commits": [
    {
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "commit": {
        "author": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "committer": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "message": "Add launch telemetry",
        "tree": {
          "sha": "a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"
        }
      },
      "parents": [
        {
          "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
        }
      ],
      "stats": {
        "additions": 128,
        "deletions": 46,
        "total": 174
      },
      "webUrl": "https://cursor.com/codebase/acme/rocket/commit/9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    }
  ]
}
```

### List pull request files

`/v1/origin/repos///pulls//files`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the files changed in a pull request. A file whose patch is larger than 1 MiB is listed with an empty `patch` and `patchTooLarge` set to `true`; `excludePatch` leaves every patch out.

Returns filename, status, line counts, patch, `patchTooLarge`, and optional previous filename. Results default to 30 files and are capped at 100. A page token fixes the head and base of the diff it pages and the file cursor; a token that no longer matches the current head or base returns `400`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Query parameters

`pageSize` integer

Max changed files to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `next_page_token`. Empty for the first page. The token is bound to the repository, the pull request, the head and base of the diff it pages, and the changed-file cursor. A push to the pull request changes the head, and a move of its base branch changes the base of the latest version; a token from before either is refused with `INVALID_ARGUMENT`. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`excludePatch` boolean

When `true`, every file's `patch` is left empty and no patch text is computed; `additions`, `deletions`, and `changes` are still set. Each page decides for itself, so send it again on a follow-up request.

#### Response fields

`files` array

Changed-file records for the current pull request version.

`files[].filename` string

Path of the changed pull request file.

`files[].status` string

Change status; added, removed, modified, renamed, or copied.

`files[].additions` integer

Added line count for the file.

`files[].deletions` integer

Deleted line count for the file.

`files[].changes` integer

Total changed line count for the file.

`files[].patch` string

Unified patch; empty for binary files, when the request sets `excludePatch`, and when `patchTooLarge` is `true`.

`files[].patchTooLarge` boolean

`true` when the file's patch is larger than 1 MiB (1,048,576 bytes of UTF-8 text), so `patch` is left empty; `additions`, `deletions`, and `changes` are still set. Always `false` when the request sets `excludePatch`.

`files[].previousFilename` string

Previous path when the file was renamed or copied.

`nextPageToken` string

Token fixes pull request version and file cursor; a token stale against the current head or base returns 400.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/files' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "files": [
    {
      "filename": "src/telemetry.ts",
      "status": "modified",
      "additions": 6,
      "deletions": 3,
      "changes": 9,
      "patch": "@@ -12,6 +12,9 @@\n import { ignite } from \"./ignition\";\n+import { emitLaunchTelemetry } from \"./telemetry\";\n"
    }
  ]
}
```

### List pull request labels

`/v1/origin/repos///pulls//labels`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists every label assigned to a pull request, ordered by name.

The response carries the full assigned list rather than a page of it, so this endpoint takes no pagination parameters. A pull request can have at most 100 labels. An unknown pull request returns `404`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Response fields

`labels` array

Every label currently assigned to the pull request, sorted by name.

`labels[].id` string

Public identifier for the label.

`labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`labels[].color` string

Six-character hex color without a leading `#`.

`labels[].description` string

Label description. Absent when the label has none.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ]
}
```

### Set pull request labels

`/v1/origin/repos///pulls//labels`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Replaces every label assigned to a pull request with the labels you name.

An empty list removes every assigned label. Unless `createMissing` is `true`, each name must match a label in the repository exactly, including case. An unknown pull request returns `404`, and so do unknown names, with an error that lists every one of them; nothing changes. A pull request can have at most 100 labels, so naming more than 100 returns `FailedPrecondition` (HTTP 400). The response lists the labels assigned after the replacement, ordered by name.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Request body

`labels` array

Label names to assign. Maximum 100. An empty list removes every assigned label. Duplicate names are ignored.

`createMissing` boolean

When `true`, a name with no exactly matching label reuses the one label that matches it ignoring case, or else creates a label with color `ededed` and no description, in the same transaction as the assignment. Names that differ only in case share one new label, and each name must be a valid [Create Label](#create-label) name. Setting it requires `repository:labels:write` in addition to `repository:pull_requests:write`, even when every label exists, and each label it creates costs 5 more [rate limit](#rate-limits) points. A name that matches more than one label ignoring case, and none exactly, returns `InvalidArgument` (HTTP 400). Creating a label isn't available on a read-only mirrored repository, so a request there that would create one returns `FailedPrecondition` (HTTP 400). Defaults to `false`.

#### Response fields

`labels` array

Labels assigned after the replacement, ordered by name. Each entry carries `id`, `name`, `color`, and `description`.

`createdLabels` array

Labels this request created, each with `id`, `name`, `color`, and `description`. Empty unless `createMissing` was set.

```bash
curl --request PUT \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "labels": [
    "bug"
  ]
}'
```

**Response shape:**

```json
{
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ]
}
```

### Add pull request labels

`/v1/origin/repos///pulls//labels`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Adds labels to a pull request.

Labels already assigned to the pull request stay assigned. Unless `createMissing` is `true`, each name must match a label in the repository exactly, including case. An unknown pull request returns `404`, and so do unknown names, with an error that lists every one of them. The request is all or nothing: when it fails, no label is added. The request must name between 1 and 100 labels, and a pull request can have at most 100 labels in total, so a request that would take it past that limit returns `FailedPrecondition` (HTTP 400). The response lists the labels you named, not the pull request's full set; read the full set with [List Pull Request Labels](#list-pull-request-labels).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Request body

`labels` array Required

Label names to add. Maximum 100. Duplicate names are ignored.

`createMissing` boolean

When `true`, a name with no exactly matching label reuses the one label that matches it ignoring case, or else creates a label with color `ededed` and no description, in the same transaction as the assignment. Names that differ only in case share one new label, and each name must be a valid [Create Label](#create-label) name. Setting it requires `repository:labels:write` in addition to `repository:pull_requests:write`, even when every label exists, and each label it creates costs 5 more [rate limit](#rate-limits) points. A name that matches more than one label ignoring case, and none exactly, returns `InvalidArgument` (HTTP 400). Creating a label isn't available on a read-only mirrored repository, so a request there that would create one returns `FailedPrecondition` (HTTP 400). Defaults to `false`.

#### Response fields

`labels` array

Labels named in the request. Each entry carries `id`, `name`, `color`, and `description`.

`createdLabels` array

Labels this request created, each with `id`, `name`, `color`, and `description`. Empty unless `createMissing` was set.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "labels": [
    "bug"
  ]
}'
```

**Response shape:**

```json
{
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ]
}
```

### Remove all pull request labels

`/v1/origin/repos///pulls//labels`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes every label from a pull request.

The request succeeds when the pull request has no labels. An unknown pull request returns `404`. The response body is empty.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/labels' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Remove pull request label

`/v1/origin/repos///pulls//labels/`

**Scope:** `repository:pull_requests:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes one label from a pull request.

A label that is not assigned to the pull request returns `404`, as does an unknown pull request. The response lists the labels remaining on the pull request, ordered by name.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

`labelName` string Required

Name of the label to remove.

#### Response fields

`labels` array

Labels remaining on the pull request, ordered by name. Each entry carries `id`, `name`, `color`, and `description`.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/labels/LABEL_NAME' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "labels": [
    {
      "id": "lbl_01k2ja2000e0080000000000m1",
      "name": "bug",
      "color": "d73a4a",
      "description": "Something isn't working"
    }
  ]
}
```

### Merge pull request

`/v1/origin/repos///pulls//merge`

**Scope:** `repository:contents:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Merges a pull request into its base.

For a stacked pull request, merges the entire root-to-target prefix ending at this pull number, not only this pull. Supported only on native Origin repositories; mirrored repositories are rejected.

The merge lands the head commit of the pull request's latest `version`. If the head branch has moved past that commit, for example because a push landed that Origin has not recorded as a new version yet, the request returns `Aborted` (HTTP 409 Conflict), the same answer as a stale `expectedHeadSha`, and nothing merges. Retry after [Get Pull Request](#get-pull-request) reports the new head in `version.headSha`.

Merge Pull Request returns `FailedPrecondition` (HTTP 400), and nothing merges, when the pull request's base branch is the head branch of another open or draft pull request that it isn't stacked on, because the merge would land on that pull request's branch. For a stacked pull request, Origin checks the base of the stack's lowest unmerged pull request, where the merge lands. The repository's default branch never triggers this refusal, and neither does a base branch that an `active` `push_branch` ruleset with a `deletion` rule names in `includedRefNames`; a pattern that matches every branch, such as `~ALL`, doesn't count. Merge the other pull request first, or stack this one on it by setting `parentPullRequest` with [Update Pull Request](#update-pull-request). [Get Pull Request Mergeability](#get-pull-request-mergeability) reports the same condition as a `needs_restack` blocker.

In a repository whose `allowMergeCommit` is `true`, Merge Pull Request also returns `FailedPrecondition` (HTTP 400), and nothing merges, when the pull request's `version.baseSha` has diverged from its base branch. The refusal applies to every `mergeMethod`. A pull request is left in that state when its parent is squash-merged and it's retargeted onto the branch the parent landed on: it keeps the parent's head as its `version.baseSha`, which the squash commit doesn't bring into that branch's history, so a merge against Git's merge base might bring back changes the pull request removed. For a stacked pull request, Origin checks the stack's lowest unmerged pull request. Rebase the pull request's own commits onto its base branch and push them, then merge. [Get Pull Request Mergeability](#get-pull-request-mergeability) reports the same condition as a `needs_restack` blocker.

Merge Pull Request also returns `FailedPrecondition` (HTTP 400), and nothing merges, when the pull request's base branch is the head branch of a pull request that has already merged, because commits merged onto that branch wouldn't reach the branch the earlier pull request landed on. For a stacked pull request, Origin checks the base of the stack's lowest unmerged pull request, where the merge lands. The repository's default branch never triggers this refusal, and neither does a base branch that an `active` `push_branch` ruleset with a `deletion` rule names in `includedRefNames`; a pattern that matches every branch, such as `~ALL`, doesn't count. The error message names the branch the pull request should target instead. Set its `base` to that branch with [Update Pull Request](#update-pull-request), then merge. [Get Pull Request Mergeability](#get-pull-request-mergeability) reports the same condition as a `needs_restack` blocker.

Merge Pull Request also returns `FailedPrecondition` (HTTP 400), and nothing merges, when a merge commit is the only method that can land on the pull request's base branch and an `active` `required_linear_history` rule covers that branch, because the rule rejects merge commits. A squash can't land there when the repository's `allowSquashMerge` is `false` or an `active` `pull_request` rule on the branch leaves `squash` out of its `allowedMergeMethods`. For a stacked pull request, Origin checks the branch the stack lands on. The refusal doesn't apply when the caller can bypass every ruleset whose `required_linear_history` rule covers the branch. The error message names the branch and the rulesets responsible. Allow squash merges on the branch or remove the `required_linear_history` rule, then merge. [Get Pull Request Mergeability](#get-pull-request-mergeability) reports the same condition as a `ruleset_error` blocker.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Pull number to merge. When this pull is stacked, the merge lands every pull from the stack root through this number.

#### Request body

`expectedHeadSha` string

Guard against merging a head your app has not seen: the full commit SHA (40 or 64 hexadecimal characters) expected to be the pull request's current head. When the head has moved, the merge is rejected with `ABORTED` (HTTP 409 Conflict) and nothing merges. Values that are not a full commit SHA are rejected with `InvalidArgument` (HTTP 400). Omit to merge whatever the current head is. Not evaluated when the pull request is already merged, which returns idempotent success.

`mergeMethod` string

How the pull request lands. Allowed values: `merge`, which writes a merge commit, and `squash`, which writes a single squash commit. A method the repository does not allow, or that an `active` `pull_request` rule on the base branch leaves out of its `allowedMergeMethods`, is rejected with `FailedPrecondition` (HTTP 400), and any other value with `InvalidArgument` (HTTP 400). Omit it to use the default among the methods both the repository and those rules allow: a merge commit when allowed, otherwise a squash, and a squash when the base branch requires linear history.

#### Response fields

`mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`mergedPullNumbers` array

JSON-string pull request numbers merged from stack root through the target.

`pullRequest` object

Target PullRequest after merge; the declared response type is the full resource even though the example is abbreviated.

`pullRequest.id` string

Stable Origin pull request identifier.

`pullRequest.number` string

Repository-local pull request number encoded as a JSON string.

`pullRequest.state` string

Pull request state; open or closed. Merged pull requests are closed with merged set true.

`pullRequest.draft` boolean

Whether the pull request is a draft.

`pullRequest.merged` boolean

Whether the pull request has merged.

`pullRequest.title` string

Pull request title.

`pullRequest.body` string

Pull request description body.

`pullRequest.head` object

The source side of the change - what is being merged in.

`pullRequest.head.ref` string

The ref this side points at, as Origin records it.

`pullRequest.head.sha` string

Tip commit SHA of this side at the change's latest version.

`pullRequest.base` object

The target side of the change—what it merges into.

`pullRequest.base.ref` string

The ref this side points at, as Origin records it.

`pullRequest.base.sha` string

Tip commit SHA of this side at the change's latest version.

`pullRequest.author` object

Public actor that opened the pull request.

`pullRequest.author.user` object

User variant of the actor. Set when a user performed the action.

`pullRequest.author.user.id` string

Public identifier for the user.

`pullRequest.author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`pullRequest.author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`pullRequest.author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`pullRequest.author.app` object

App variant of the actor. Set when an app performed the action.

`pullRequest.author.app.id` string

Public identifier for the app.

`pullRequest.author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`pullRequest.author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`pullRequest.author.serviceAccount.id` string

Public identifier for the service account.

`pullRequest.author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`pullRequest.author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`pullRequest.createdAt` string

RFC 3339 pull request creation timestamp.

`pullRequest.updatedAt` string

RFC 3339 timestamp for the latest pull request update.

`pullRequest.closedAt` string

RFC 3339 close timestamp; may appear on closed or merged pull requests.

`pullRequest.mergedAt` string

RFC 3339 merge timestamp; may appear on merged pull requests.

`pullRequest.mergeCommitSha` string

SHA of the commit the merge wrote to the base branch. Set once the pull request merges and absent before. The pre-merge preview is a different commit, read through the `pull/<number>/merge` ref with [Get Git Ref](#get-git-ref).

`pullRequest.additions` integer

Added lines in the current pull request version.

`pullRequest.deletions` integer

Deleted lines in the current pull request version.

`pullRequest.changedFiles` integer

Changed file count in the current pull request version.

`pullRequest.labels` array

Labels currently assigned to the pull request, sorted by name. Empty when none are assigned.

`pullRequest.labels[].id` string

Public identifier for the label.

`pullRequest.labels[].name` string

Label name, unique within the repository. Names address the label in the write endpoints.

`pullRequest.labels[].color` string

Six-character hex color without a leading `#`.

`pullRequest.labels[].description` string

Label description. Absent when the label has none.

`pullRequest.stack` object

Stack membership: the chain of dependent pull requests this one belongs to, each stacked on the one it builds upon. Absent when the pull request is not part of a stack.

`pullRequest.stack.id` string

Stable stack identifier, shared by every member of the stack. Pass it as `stackId` to [List Pull Requests](#list-pull-requests) to read the other members.

`pullRequest.stack.parentPullRequest` object

The pull request this one is stacked on. Absent on the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`pullRequest.stack.parentPullRequest.id` string

Stable Origin identifier of the parent pull request.

`pullRequest.stack.parentPullRequest.number` string

Repository-local number of the parent pull request, encoded as a JSON string.

`pullRequest.stack.parentPullRequest.repository` object

Repository the parent belongs to, carrying the same `id`, `name`, and `owner` fields as a check run's `repository`. Stacks never cross repositories, so this is always the pull request's own repository.

`pullRequest.webUrl` string

Output-only web URL for this pull request on Grok Build. Absent when Origin can't form a link for it.

`pullRequest.autoMerge` object

Auto-merge state, in [preview](#preview). Set while auto-merge is on for the pull request, and absent once it's turned off or the pull request lands. Turn it on with [Enable Pull Request Auto Merge](#enable-pull-request-auto-merge) and off with [Disable Pull Request Auto Merge](#disable-pull-request-auto-merge).

`pullRequest.autoMerge.enabledBy` object

Principal that turned auto-merge on, with the same fields as `pullRequest.author`.

`pullRequest.autoMerge.enabledAt` string

RFC 3339 timestamp when auto-merge was turned on.

`pullRequest.autoMerge.mergeMethod` string

Merge method Origin lands the pull request with, as far as auto-merge decides it: `merge` or `squash`. It's the method chosen when auto-merge was turned on, otherwise the repository's default: a merge commit when the repository allows one, otherwise a squash. Branch rules still apply when the pull request lands; for example, a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method.

`pullRequest.autoMerge.commitTitle` string

Commit title chosen when auto-merge was turned on. Omitted when none was given, in which case Origin composes the merge commit message when the pull request lands. It applies only when the pull request lands on its own; a stack prefix that lands as one commit keeps the composed message.

`pullRequest.autoMerge.commitMessage` string

Commit message body chosen when auto-merge was turned on, under the same rules as `commitTitle`: omitted when none was given, and applied only when the pull request lands on its own.

`pullRequest.version` object

Current numbered pull request version and its head/base SHAs.

`pullRequest.version.number` string

Monotonic pull request version number encoded as a JSON string.

`pullRequest.version.headSha` string

Head SHA captured by this pull request version.

`pullRequest.version.baseSha` string

Base SHA captured by this pull request version.

`pullRequest.version.createdAt` string

RFC 3339 timestamp for creation of this pull request version.

`pullRequest.version.potentialMergeCommit` object

Origin's test merge of this version, a commit that merges its `headSha` onto the base branch tip, and how far its preparation got. Present on every version. It describes this version only and stays readable after the pull request merges; it is a different commit from `mergeCommitSha`. For a stacked pull request the base branch is the parent's branch, so the test merge covers only this pull request's changes on top of it.

`pullRequest.version.potentialMergeCommit.state` string

How far the test merge's preparation got. Allowed values: `unknown`, `prepared`, `merge_conflict`. `unknown` means the test merge is not prepared: the version is waiting for its preparation, or the preparation timed out or failed. Every new version starts as `unknown`, so it never carries another version's commit. `prepared` means the test merge exists and `sha` and `baseSha` describe it. `merge_conflict` means merging `headSha` onto the base branch tip in `baseSha` conflicted, so there is no test merge; it is the condition [Get Pull Request Mergeability](#get-pull-request-mergeability) reports as a `merge_conflict` blocker, and reopening the pull request prepares the version again. Treat an unrecognized value as `unknown`.

`pullRequest.version.potentialMergeCommit.sha` string

SHA of the two-parent test-merge commit: its first parent is this object's `baseSha` and its second parent is the version's `headSha`. Present only when `state` is `prepared`. The `pull/{pullNumber}/merge` ref points at it while this version is the latest. After that it stays readable by SHA through [Get Commit](#get-commit), but it cannot be fetched by SHA over Git.

`pullRequest.version.potentialMergeCommit.baseSha` string

Base branch tip Origin merged `headSha` onto when it prepared this version: the test merge's first parent when `state` is `prepared`, and the tip the merge conflicted with when `state` is `merge_conflict`. Absent when `state` is `unknown`, and on a `merge_conflict` recorded before Origin reported this field for conflicts. It can be newer than `pullRequest.version.baseSha`, and Origin does not refresh it when the base branch merely advances.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/merge' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "expectedHeadSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "mergeMethod": "squash"
}'
```

**Response shape:**

```json
{
  "mergeCommitSha": "5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d",
  "mergedPullNumbers": [
    "17"
  ],
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "state": "closed",
    "draft": false,
    "merged": true,
    "title": "Add launch telemetry",
    "body": "Adds structured launch telemetry to the ignition path.",
    "head": {
      "ref": "add-telemetry",
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    },
    "base": {
      "ref": "main",
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "closedAt": "2026-08-03T10:15:00Z",
    "mergedAt": "2026-08-03T10:15:00Z",
    "mergeCommitSha": "5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d",
    "additions": 128,
    "deletions": 46,
    "changedFiles": 5,
    "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
    "labels": [
      {
        "id": "lbl_01k2ja2000e0080000000000m1",
        "name": "bug",
        "color": "d73a4a",
        "description": "Something isn't working"
      }
    ],
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
      "createdAt": "2026-08-01T09:30:00Z"
    }
  }
}
```

### Prepare pull request merge ref

`/v1/origin/repos///pulls//merge_ref`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

**Preview.** This endpoint is in preview and may change before it is generally available.

Brings a pull request's test merge up to date with the current tip of its base branch.

The test merge is the merge commit at `refs/pull/{pullNumber}/merge`, which [Get Git Ref](#get-git-ref) reads: its first parent is the base tip and its second parent is the head. Origin updates that ref when the pull request's head changes, but not when only the base branch moves, so a CI run that checks it out later can test an old base. Call this endpoint when the ref's first parent is behind the base tip.

When the recorded test merge already uses the current base tip, Origin returns it without recomputing. Otherwise it computes one merge against the current tip and returns the result, or `pending` when that merge can't finish within the request. Call again after `pending`: each call computes at most one merge, and concurrent calls for the same pull request share it.

Supported only on native Origin repositories. A mirrored repository, a closed or merged pull request, and a request made while Origin has the refresh turned off return `FailedPrecondition` (HTTP 400).

This operation is in preview and its shape can change while the contract settles. Decode responses with unknown fields and unknown enum values tolerated, and treat an unrecognized `state` as `pending`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Number of the pull request whose test merge to refresh.

#### Request body

`expectedHeadSha` string

Guard against refreshing a head your app has not seen: the full commit SHA (40 or 64 hexadecimal characters) expected to be the pull request's current head. When the head differs, the request is rejected with `Aborted` (HTTP 409 Conflict) and nothing is computed. Values that are not a full commit SHA are rejected with `InvalidArgument` (HTTP 400). Omit it to refresh whatever the current head is.

#### Response fields

`state` string

Result of the refresh. Allowed values: `mergeable`, meaning the test merge uses the current base tip and `mergeCommitSha` names it; `conflicted`, meaning the head doesn't merge cleanly into the current base tip; and `pending`, meaning the merge didn't finish within the request, so call again. Treat an unrecognized value as `pending`.

`mergeCommitSha` string

The test merge commit, whose first parent is `baseSha` and whose second parent is `headSha`. Set only when `state` is `mergeable`.

`baseSha` string

Tip of the base branch the merge was computed, or is being computed, against. Empty when `state` is `pending` and the base tip couldn't be read.

`headSha` string

Head commit of the pull request the merge is for.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/merge_ref' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "expectedHeadSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}'
```

**Response shape:**

```json
{
  "state": "mergeable",
  "mergeCommitSha": "5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d",
  "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
  "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
}
```

### Get pull request mergeability

`/v1/origin/repos///pulls//mergeability`

**Scope:** `repository:pull_requests:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

**Preview.** This endpoint is in preview and may change before it is generally available.

Returns whether the pull request can be merged and, when it cannot, the conditions that block it. The verdict is evaluated against the same conditions [Merge Pull Request](#merge-pull-request) enforces, so a `mergeable` verdict means a merge of the same head is expected to succeed. For a stacked pull request the verdict covers every pull request from the stack root through this one, and each blocker names the pull request it belongs to.

A pull request that is more than 200 pull requests deep in its stack, counting only the pull requests below it that have not landed, returns `FailedPrecondition` (HTTP 400). So does a pull request that is more than 10,000 deep counting all of them. The width of a stack does not count toward either limit.

This operation is in preview and its shape can change while the contract settles. Decode responses with unknown fields and unknown enum values tolerated, treat an unrecognized `verdict` as `blocked`, and render `blockers[].message` when you do not recognize `blockers[].kind`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Query parameters

`expectedHeadSha` string

Optional guard: the full commit SHA, 40 or 64 hexadecimal characters, expected to be the pull request's current head. When it is set and the evaluated head differs, the request returns `Aborted` (HTTP 409 Conflict) instead of a result. A value that is not a full commit SHA returns `InvalidArgument` (HTTP 400).

#### Response fields

`pullRequest` object

The pull request the verdict is about.

`pullRequest.id` string

Stable pull request identifier.

`pullRequest.number` string

Repository-local pull request number encoded as a JSON string.

`pullRequest.repository` object

Repository container reference for the pull request.

`pullRequest.repository.id` string

Repository identifier in a container reference.

`pullRequest.repository.name` string

Repository name in a container reference.

`pullRequest.repository.owner` object

Owner reference for the repository.

`pullRequest.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`pullRequest.repository.owner.id` string

Origin owner identifier.

`pullRequest.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`verdict` string

Overall answer for every pull request in `evaluatedPullRequests`. Allowed values: `mergeable`, meaning merging `pullRequest` lands all of them, and `blocked`. Treat an unrecognized value as `blocked`.

`blockers` array

Everything preventing the merge, ordered by the pull request they belong to, stack root first, and then by kind. Empty when `verdict` is `mergeable`. At most one blocker per pull request per kind, except `required_checks`, which carries one per state, and `rule_failure` and `ruleset_error`, which carry one per distinct message.

`blockers[].pullRequest` object

Pull request in `evaluatedPullRequests` this blocker belongs to. Carries the same fields as `pullRequest`.

`blockers[].kind` string

Category of the blocker. Allowed values: `draft`, `closed`, `merged`, `merge_conflict`, `required_checks`, `required_approvals`, `codeowner_approval`, `behind_base`, `needs_restack`, `restack_pending`, `conflict_check_pending`, `invalid_stack`, `ruleset_error`, `rule_failure`. Kinds are added over time; a blocker whose kind postdates your client decodes with `kind` unset and is still blocking.

`blockers[].message` string

Human-readable statement of the blocker and how to clear it. Never empty, so it is what to render when `kind` is unrecognized.

`blockers[].requiredChecks` object

Set on a `required_checks` blocker.

`blockers[].requiredChecks.state` string

State shared by every check in this blocker. Allowed values: `missing`, `pending`, `failing`, `action_required`.

`blockers[].requiredChecks.checks` array

Required checks in that state.

`blockers[].requiredChecks.checks[].name` string

Name the repository rule requires.

`blockers[].requiredChecks.checks[].owner` object

Principal expected to report the check, carrying the same actor variants as a check run's `actor`.

`blockers[].requiredChecks.checks[].checkRun` object

The check run on `headSha` matching this requirement, by reference. Omitted when none has been reported, which is state `missing`. It carries only `id`, `name`, and `checkSuite.id`, because this operation is readable with [`repository:pull_requests:read`](#scopes) alone while a run's status, conclusion, output, and details URL need [`repository:checks:read`](#scopes); read those with [Get Check Run](#get-check-run).

`blockers[].requiredApprovals` object

Set on a `required_approvals` blocker.

`blockers[].requiredApprovals.requiredCount` integer

Approving reviews the repository rules require.

`blockers[].requiredApprovals.approvedCount` integer

Approving reviews currently counted toward the requirement.

`blockers[].codeownerApproval` object

Set on a `codeowner_approval` blocker.

`blockers[].codeownerApproval.requirements` array

Owner sets that still need an approval.

`blockers[].codeownerApproval.requirements[].owners` array

Code owners, any one of whom can satisfy the requirement, as CODEOWNERS names them. When `anyHuman` is set, they resolve only to the author and the author's own bots, and none of their approvals count.

`blockers[].codeownerApproval.requirements[].paths` array

Changed paths this owner set covers.

`blockers[].codeownerApproval.requirements[].anyHuman` boolean

Whether any reviewer other than the author can approve. Present only when `true`.

`blockers[].mergeConflict` object

Set on a `merge_conflict` blocker.

`blockers[].mergeConflict.conflictedPaths` array

Paths that conflict with the base branch. At most 100 are listed.

`blockers[].mergeConflict.truncated` boolean

Whether more paths conflict than are listed.

`blockers[].mergeConflict.inheritedFromDownstack` boolean

Whether the conflict comes from a pull request below this one in the stack. This pull request might also conflict on its own paths; `conflictsBeyondDownstack` says whether it does.

`blockers[].mergeConflict.conflictsBeyondDownstack` boolean

Whether this pull request conflicts on a path the pull request below it doesn't. `false` when every conflict is inherited from below, and `true` when this pull request isn't in a stack.

`blockers[].stackShape` object

Set on an `invalid_stack` blocker.

`blockers[].stackShape.reason` string

Why the stack cannot be evaluated. Allowed values: `partially_merged`, `cycle`, `missing_parent`, `cross_repository_parent`, `base_branch_missing`.

`blockers[].stackShape.relatedPullRequests` array

Other pull requests involved, when the reason names any. Each carries the same fields as `pullRequest`.

`evaluatedPullRequests` array

Pull requests a merge of `pullRequest` would land, stack root first and ending with `pullRequest`. Ancestors that already merged are history and are not listed. Exactly one element for an unstacked pull request. Each carries the same fields as `pullRequest`.

`headSha` string

Head commit of `pullRequest` that was evaluated.

`baseRef` string

Branch the evaluated pull requests merge into: the stack root's base, not this pull request's own base when it is stacked.

`baseSha` string

Tip commit of `baseRef` at `evaluatedAt`. A later push to `baseRef` can change the verdict. Empty when the base branch could not be determined, for example on an invalid stack.

`evaluatedAt` string

RFC 3339 timestamp for when this result was evaluated. Changes after this time are not reflected; re-query to pick them up.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/mergeability' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000a1",
      "name": "launch-control",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000b2"
      }
    }
  },
  "verdict": "blocked",
  "blockers": [
    {
      "pullRequest": {
        "id": "pr_01k2ja2000e0080000000000d4",
        "number": "17",
        "repository": {
          "id": "repo_01k2ja2000e0080000000000a1",
          "name": "launch-control",
          "owner": {
            "slug": "acme",
            "id": "ns_01k2ja2000e0080000000000b2"
          }
        }
      },
      "kind": "required_approvals",
      "message": "0 of 1 required approvals. Request reviews and wait for the required approvals.",
      "requiredApprovals": {
        "requiredCount": 1,
        "approvedCount": 0
      }
    },
    {
      "pullRequest": {
        "id": "pr_01k2ja2000e0080000000000d4",
        "number": "17",
        "repository": {
          "id": "repo_01k2ja2000e0080000000000a1",
          "name": "launch-control",
          "owner": {
            "slug": "acme",
            "id": "ns_01k2ja2000e0080000000000b2"
          }
        }
      },
      "kind": "required_checks",
      "message": "Required status checks are pending. Wait for checks to finish or fix the failing checks.",
      "requiredChecks": {
        "state": "pending",
        "checks": [
          {
            "name": "ci / build",
            "owner": {
              "app": {
                "id": "app_01k2ja2000e0080000000000e5",
                "displayName": "Launch CI"
              }
            },
            "checkRun": {
              "id": "cr_01k2ja2000e0080000000000f6",
              "name": "ci / build",
              "checkSuite": {
                "id": "crg_01k2ja2000e0080000000000f7"
              }
            }
          }
        ]
      }
    }
  ],
  "evaluatedPullRequests": [
    {
      "id": "pr_01k2ja2000e0080000000000d4",
      "number": "17",
      "repository": {
        "id": "repo_01k2ja2000e0080000000000a1",
        "name": "launch-control",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000b2"
        }
      }
    }
  ],
  "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "baseRef": "main",
  "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
  "evaluatedAt": "2026-08-02T14:45:00Z"
}
```

### List pull request requested reviewers

`/v1/origin/repos///pulls//requested_reviewers`

**Scope:** `repository:pull_requests:reviews:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the users, groups, and service accounts whose review is currently requested on a pull request.

A direct request clears when that user or service account submits a review with any verdict. A group request clears only when a current member of the group who isn't the pull request's author submits an `approve` or `request_changes` review; a `comment` review, or any review by the author, doesn't clear it. Unsubmitted draft reviews leave the request pending, and requesting review again after a submission returns the reviewer to this list. Groups without a readable public identifier are omitted. Service accounts appear only in `reviewers`; the deprecated `users` and `groups` lists carry the same users and groups as before.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Response fields

`users` array

Deprecated: read `reviewers` instead. Still populated with the users whose review is requested; empty when none are pending, and deleted accounts are left out.

`users[].id` string

Encoded user identifier (`user_…`), the same format the organization API uses.

`users[].email` string

Email address of the user. It's an empty string when the account has none or the caller doesn't hold `repository:members:read` on the repository.

`users[].displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`users[].handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`groups` array

Deprecated: read `reviewers` instead. Still populated with the groups whose review is requested; empty when none are pending.

`groups[].id` string

Group public identifier (`grp_…`).

`reviewers` array

Every reviewer whose review is currently requested, in the shape `reviewer` has in the [Pull Request Reviewer Events](#pull-request-reviewer-events) payload. Each entry sets exactly one of `user`, `group`, or `serviceAccount`; Origin might add reviewer kinds, so treat an entry with no field you recognize as an unknown reviewer. Empty when none are pending. Deleted user accounts are left out, and a service account whose details can no longer be read is listed by `id` alone.

`reviewers[].user` object

A requested user, with the same `id`, `email`, `displayName`, and `handle` fields as `users[]`.

`reviewers[].group` object

A requested group, named by its public identifier in `id` (`grp_…`).

`reviewers[].serviceAccount` object

A requested service account, such as a Grok bot: its `id` (`sa_…`) and, when Grok Build can describe the account, a `type` naming the product it acts for and a `displayName`.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/requested_reviewers' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "users": [
    {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  ],
  "groups": [
    {
      "id": "grp_01k2ja2000e0080000000000n2"
    }
  ],
  "reviewers": [
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      }
    }
  ]
}
```

### Request pull request reviewers

`/v1/origin/repos///pulls//requested_reviewers`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Requests reviews from the given users, groups, and service accounts on a pull request, and returns the reviewers this call requested.

Name each reviewer in `reviewers` by public id: a `user` (`user_…`), a `group` (`grp_…`), or a `serviceAccount` (`sa_…`). The deprecated `users` and `groups` lists still work and are the only way to name a user by email or a group by slug; Origin combines entries from all three lists. Users and groups resolve against the repository's reviewer candidates. With an [installation access token](#installation-access-token), the candidates on a repository whose namespace a team owns are that team's members and the members and groups of the organizations linked to it. Display names do not resolve. An unknown or ambiguous user or group returns `InvalidArgument` (HTTP 400) naming the identifier. An entry with no reviewer kind set or an id with the wrong prefix for its kind also returns `InvalidArgument`, and at least one reviewer is required across the three lists.

A service account must be a bot whose owner belongs to the team that owns the repository, under the same rules as every other way of requesting a review. A service account the repository can't request returns `PermissionDenied` (HTTP 403), and one that can't review this pull request, such as a personal bot on a pull request its owner authored, returns `FailedPrecondition` (HTTP 400).

Requesting an already-requested reviewer bumps the request timestamp, so a reviewer who had submitted a review reappears as pending. A reviewer who is not a candidate for the repository returns `PermissionDenied` (HTTP 403).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Request body

`users` array

Deprecated: use `reviewers` instead. Still accepted, and the only way to request a user by email. User identifiers to request; each entry must uniquely match a user candidate for the repository by public `user_…` id or email.

`groups` array

Deprecated: use `reviewers` instead. Still accepted, and the only way to request a group by slug. Group identifiers to request; each entry must uniquely match a group candidate for the repository by public `grp_…` id, qualified group slug, or group slug.

`reviewers` array

Reviewers to request, each naming one user, group, or service account by public id. Set exactly one of `user`, `group`, or `serviceAccount` on each entry. Combined with `users` and `groups`.

`reviewers[].user.id` string

Public user id (`user_…`).

`reviewers[].group.id` string

Public group id (`grp_…`).

`reviewers[].serviceAccount.id` string

Service account id (`sa_…`).

#### Response fields

`users` array

Deprecated: read `reviewers` instead. Still populated with the users this call requested.

`users[].id` string

Encoded user identifier (`user_…`), the same format the organization API uses.

`users[].email` string

Email address of the user. It's an empty string when the account has none or the caller doesn't hold `repository:members:read` on the repository.

`users[].displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`users[].handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`groups` array

Deprecated: read `reviewers` instead. Still populated with the groups this call requested.

`groups[].id` string

Group public identifier (`grp_…`).

`reviewers` array

Every reviewer this call requested, service accounts included. Each entry has the same fields as `reviewers[]` on [List Pull Request Requested Reviewers](#list-pull-request-requested-reviewers).

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/requested_reviewers' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "reviewers": [
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    },
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      }
    },
    {
      "serviceAccount": {
        "id": "sa_1613fd6d-daa9-481c-9b22-5a231d4f231e"
      }
    }
  ]
}'
```

**Response shape:**

```json
{
  "users": [
    {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  ],
  "groups": [
    {
      "id": "grp_01k2ja2000e0080000000000n2"
    }
  ],
  "reviewers": [
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      }
    }
  ]
}
```

### Remove pull request requested reviewers

`/v1/origin/repos///pulls//requested_reviewers`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Removes requested reviews from the given users, groups, and service accounts on a pull request. The response body is empty.

Name each reviewer in `reviewers` by public id: a `user` (`user_…`), a `group` (`grp_…`), or a `serviceAccount` (`sa_…`). The deprecated `users` and `groups` lists still work and are the only way to name a user by email or a group by slug; Origin combines entries from all three lists. Users and groups resolve against the repository's reviewer candidates. With an [installation access token](#installation-access-token), the candidates on a repository whose namespace a team owns are that team's members and the members and groups of the organizations linked to it. Display names do not resolve. An unknown or ambiguous user or group returns `InvalidArgument` (HTTP 400) naming the identifier. An entry with no reviewer kind set, an id with the wrong prefix for its kind, or a malformed service account id also returns `InvalidArgument`, and at least one reviewer is required across the three lists.

Removing a reviewer that is not currently requested, including a service account that doesn't exist, is a no-op. An identifier that is no longer a reviewer candidate is still accepted when it is a stable public id (`user_…` or `grp_…`), so a reviewer who left the repository can be cleared.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

Repository-local pull request number.

#### Request body

`users` array

Deprecated: use `reviewers` instead. Still accepted, and the only way to remove a user by email. User identifiers to remove; each entry must uniquely match a user candidate for the repository by public `user_…` id or email.

`groups` array

Deprecated: use `reviewers` instead. Still accepted, and the only way to remove a group by slug. Group identifiers to remove; each entry must uniquely match a group candidate for the repository by public `grp_…` id, qualified group slug, or group slug.

`reviewers` array

Reviewers to remove, each naming one user, group, or service account by public id. Set exactly one of `user`, `group`, or `serviceAccount` on each entry. Combined with `users` and `groups`.

`reviewers[].user.id` string

Public user id (`user_…`).

`reviewers[].group.id` string

Public group id (`grp_…`).

`reviewers[].serviceAccount.id` string

Service account id (`sa_…`).

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/requested_reviewers' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "reviewers": [
    {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    },
    {
      "group": {
        "id": "grp_01k2ja2000e0080000000000n2"
      }
    },
    {
      "serviceAccount": {
        "id": "sa_1613fd6d-daa9-481c-9b22-5a231d4f231e"
      }
    }
  ]
}'
```

**Response:**

```text
204 No Content
```

### List pull request reviews

`/v1/origin/repos///pulls//reviews`

**Scope:** `repository:pull_requests:reviews:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists submitted reviews on a pull request, ordered by `submitted_at` ascending. Pending reviews are omitted.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Query parameters

`pageSize` integer

Maximum reviews to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit it for the first page. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

#### Response fields

`reviews` array

Submitted reviews ordered by submittedAt ascending; unsubmitted draft reviews are omitted.

`reviews[].id` string

Stable review identifier.

`reviews[].author` object

Public actor that authored the review.

`reviews[].author.user` object

User variant of the actor. Set when a user performed the action.

`reviews[].author.user.id` string

Public identifier for the user.

`reviews[].author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`reviews[].author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`reviews[].author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`reviews[].author.app` object

App variant of the actor. Set when an app performed the action.

`reviews[].author.app.id` string

Public identifier for the app.

`reviews[].author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`reviews[].author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`reviews[].author.serviceAccount.id` string

Public identifier for the service account.

`reviews[].author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`reviews[].author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`reviews[].verdict` string

Review verdict; approve, request\_changes, or comment.

`reviews[].body` string

Review summary text.

`reviews[].submittedAt` string

RFC 3339 submission timestamp; absent for an unsubmitted draft review.

`reviews[].pullRequestVersion` object

Pull request version to which the review applies.

`reviews[].pullRequestVersion.number` string

Monotonic pull request version number encoded as a JSON string.

`reviews[].pullRequestVersion.headSha` string

Head SHA captured by this pull request version.

`reviews[].pullRequestVersion.baseSha` string

Base SHA captured by this pull request version.

`reviews[].dismissal` object

Present after a review is dismissed; dismissed reviews remain visible in listings.

`reviews[].dismissal.dismissedBy` object

Public actor that dismissed the review.

`reviews[].dismissal.dismissedBy.user` object

User variant of the actor. Set when a user performed the action.

`reviews[].dismissal.dismissedBy.user.id` string

Public identifier for the user.

`reviews[].dismissal.dismissedBy.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`reviews[].dismissal.dismissedBy.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`reviews[].dismissal.dismissedBy.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`reviews[].dismissal.dismissedBy.app` object

App variant of the actor. Set when an app performed the action.

`reviews[].dismissal.dismissedBy.app.id` string

Public identifier for the app.

`reviews[].dismissal.dismissedBy.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`reviews[].dismissal.dismissedBy.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`reviews[].dismissal.dismissedBy.serviceAccount.id` string

Public identifier for the service account.

`reviews[].dismissal.dismissedBy.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`reviews[].dismissal.dismissedBy.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`reviews[].dismissal.dismissedAt` string

RFC 3339 dismissal timestamp.

`reviews[].dismissal.message` string

Dismissal reason; automatic supersession uses a server-generated message.

`pullRequest` object

Container PullRequestReference included alongside the reviews page.

`pullRequest.id` string

Stable pull request identifier.

`pullRequest.number` string

Repository-local pull request number encoded as a JSON string.

`pullRequest.repository` object

Repository container reference for the pull request.

`pullRequest.repository.id` string

Repository identifier in a container reference.

`pullRequest.repository.name` string

Repository name in a container reference.

`pullRequest.repository.owner` object

Owner reference for the repository.

`pullRequest.repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`pullRequest.repository.owner.id` string

Origin owner identifier.

`pullRequest.repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more reviews.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/reviews' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "reviews": [
    {
      "id": "rev_01k2ja2000e0080000000000f6",
      "author": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "verdict": "approve",
      "body": "Approving. The telemetry schema matches the spec.",
      "submittedAt": "2026-08-02T15:00:00Z",
      "pullRequestVersion": {
        "number": "3",
        "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      }
    }
  ],
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  }
}
```

### Create pull request review

`/v1/origin/repos///pulls//reviews`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates and submits a review on a pull request, optionally together with its comments in one atomic request. Each comment takes the same targets [Create Pull Request Comment](#create-pull-request-comment) takes: `comments[].inline` for a line range, `comments[].file` for a whole file, `comments[].threadId` for a reply, and none of them for general discussion.

The review is submitted immediately. A new `approve` or `request_changes` review supersedes the caller's prior live decision review on the same pull request, which is dismissed. Pull request authors cannot `approve` their own pull request. Fails with FAILED\_PRECONDITION while the caller has an unsubmitted draft review on the pull request.

A bot service account's `approve` of a version that is no longer the pull request's latest fails with `FailedPrecondition` (HTTP 400) and writes nothing, so the bot reviews the latest version before it approves. Its `comment` and `request_changes` reviews are accepted on any version.

When a service account sends `approve` for a version it already approved, and `body` is empty or matches that approval's `body`, Origin returns the live approval instead of creating a review. Origin dismisses nothing and sends no event for the request. It still records the new approval when the request carries `comments`, or when someone requested the account's review after the live approval.

When `comments` is set, every anchor is validated against the reviewed version's diff before anything is written, using the same in-diff check as [Create Pull Request Comment](#create-pull-request-comment). If one comment fails, the whole request fails with `InvalidArgument` (HTTP 400) and nothing is published. Comments become visible atomically with the review: no comment or event is observable until the review submits, and then each comment emits its own [pull\_request.comment.created](#events) webhook alongside the review's event.

The operation carries no idempotency key, so a retry after an ambiguous transport failure can create a second review. Call [List Pull Request Reviews](#list-pull-request-reviews) before retrying.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

#### Request body

`verdict` string Required

The review decision. Allowed values: `PULL_REQUEST_REVIEW_VERDICT_UNSPECIFIED`, `approve`, `request_changes`, `comment`.

`body` string

Free-text review summary. May be empty.

`versionNumber` string

Pull request version number the review applies to (see `PullRequestVersion.number`). Omit to review the latest version at call time. Comments anchor against this same version. A bot service account's `approve` of a version that is not the latest fails with `FailedPrecondition` (HTTP 400).

`comments` array

Comments published atomically with the review. Maximum 50 per request.

`comments[].body` string Required

Comment text. Must contain a non-whitespace character.

`comments[].inline` object

Diff anchor for a new inline thread on the reviewed version's diff. Same shape and validation as `inline` on [Create Pull Request Comment](#create-pull-request-comment). Cannot be combined with `comments[].threadId`.

`comments[].inline.path` string Required

File path in the reviewed version's diff.

`comments[].inline.side` string Required

Diff side of the anchor. Allowed values: `left` for the base version of the file, `right` for the head version.

`comments[].inline.startLine` integer Required

First 1-based line of the anchored range in the `side` version of the file. The range must not run past the end of that file.

`comments[].inline.endLine` integer

Inclusive last line of the anchored range. Must be greater than or equal to `startLine`. Omit for a single-line anchor.

`comments[].threadId` string

Existing thread id on this pull request to reply to. The reply stays hidden until the review publishes. Omit `comments[].inline`, `comments[].file`, and this field to open a new general-discussion thread.

`comments[].file` object

Anchor for a new file-level thread on a whole file in the reviewed version's diff. Same shape, side derivation, and validation as `file` on [Create Pull Request Comment](#create-pull-request-comment). Cannot be combined with `comments[].inline` or `comments[].threadId`.

`comments[].file.path` string Required

File path in the reviewed version's diff: the deleted path for a deletion, the head path otherwise.

#### Response fields

`id` string

Stable review identifier.

`author` object

Public actor that authored the review.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`verdict` string

Review verdict; approve, request\_changes, or comment.

`body` string

Review summary text.

`submittedAt` string

RFC 3339 submission timestamp; absent for an unsubmitted draft review.

`pullRequestVersion` object

Pull request version to which the review applies.

`pullRequestVersion.number` string

Monotonic pull request version number encoded as a JSON string.

`pullRequestVersion.headSha` string

Head SHA captured by this pull request version.

`pullRequestVersion.baseSha` string

Base SHA captured by this pull request version.

`dismissal` object

Present after a review is dismissed; dismissed reviews remain visible in listings.

`dismissal.dismissedBy` object

Public actor that dismissed the review.

`dismissal.dismissedBy.user` object

User variant of the actor. Set when a user performed the action.

`dismissal.dismissedBy.user.id` string

Public identifier for the user.

`dismissal.dismissedBy.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`dismissal.dismissedBy.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`dismissal.dismissedBy.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`dismissal.dismissedBy.app` object

App variant of the actor. Set when an app performed the action.

`dismissal.dismissedBy.app.id` string

Public identifier for the app.

`dismissal.dismissedBy.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`dismissal.dismissedBy.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`dismissal.dismissedBy.serviceAccount.id` string

Public identifier for the service account.

`dismissal.dismissedBy.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`dismissal.dismissedBy.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`dismissal.dismissedAt` string

RFC 3339 dismissal timestamp.

`dismissal.message` string

Dismissal reason; automatic supersession uses a server-generated message.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/reviews' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "verdict": "approve",
  "body": "Approving. The telemetry schema matches the spec.",
  "versionNumber": "3"
}'
```

**Response shape:**

```json
{
  "id": "rev_01k2ja2000e0080000000000f6",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "verdict": "approve",
  "body": "Approving. The telemetry schema matches the spec.",
  "submittedAt": "2026-08-02T15:00:00Z",
  "pullRequestVersion": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  }
}
```

### Update pull request review

`/v1/origin/repos///pulls//reviews/`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates the body of a review. Only the review author can update it; other callers receive PERMISSION\_DENIED. A review that does not belong to the named pull request returns NOT\_FOUND.

Unsubmitted draft reviews can be updated too; a draft's response has no `submitted_at`.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

`reviewId` string Required

#### Request body

`body` string Required

Replacement review summary text; replaces the prior body in full. Must contain a non-whitespace character; INVALID\_ARGUMENT otherwise.

#### Response fields

`id` string

Stable review identifier.

`author` object

Public actor that authored the review.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`verdict` string

Review verdict; approve, request\_changes, or comment.

`body` string

Review summary text.

`submittedAt` string

RFC 3339 submission timestamp; absent for an unsubmitted draft review.

`pullRequestVersion` object

Pull request version to which the review applies.

`pullRequestVersion.number` string

Monotonic pull request version number encoded as a JSON string.

`pullRequestVersion.headSha` string

Head SHA captured by this pull request version.

`pullRequestVersion.baseSha` string

Base SHA captured by this pull request version.

`dismissal` object

Present after a review is dismissed; dismissed reviews remain visible in listings.

`dismissal.dismissedBy` object

Public actor that dismissed the review.

`dismissal.dismissedBy.user` object

User variant of the actor. Set when a user performed the action.

`dismissal.dismissedBy.user.id` string

Public identifier for the user.

`dismissal.dismissedBy.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`dismissal.dismissedBy.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`dismissal.dismissedBy.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`dismissal.dismissedBy.app` object

App variant of the actor. Set when an app performed the action.

`dismissal.dismissedBy.app.id` string

Public identifier for the app.

`dismissal.dismissedBy.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`dismissal.dismissedBy.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`dismissal.dismissedBy.serviceAccount.id` string

Public identifier for the service account.

`dismissal.dismissedBy.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`dismissal.dismissedBy.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`dismissal.dismissedAt` string

RFC 3339 dismissal timestamp.

`dismissal.message` string

Dismissal reason; automatic supersession uses a server-generated message.

```bash
curl --request PATCH \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/reviews/REVIEW_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "body": "Approving. The telemetry schema matches the spec."
}'
```

**Response shape:**

```json
{
  "id": "rev_01k2ja2000e0080000000000f6",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "verdict": "approve",
  "body": "Approving. The telemetry schema matches the spec.",
  "submittedAt": "2026-08-02T15:00:00Z",
  "pullRequestVersion": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  }
}
```

### Dismiss pull request review

`/v1/origin/repos///pulls//reviews//dismissals`

**Scope:** `repository:pull_requests:reviews:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Dismisses a submitted review so its verdict no longer counts toward the pull request's review state. The review itself is retained and keeps appearing in ListPullRequestReviews, with `dismissal` set.

Dismissing does not require having authored the review; write permission on the repository's pull request reviews is sufficient, with two exceptions: a service account can dismiss only its own reviews, and dismissing another reviewer's `request_changes` review also requires write permission on the repository's contents, because a change request can block merge. Either exception returns `PermissionDenied` (HTTP 403).

Only `approve` and `request_changes` reviews can be dismissed, and only once: a `comment` review, an unsubmitted draft review, or an already-dismissed review returns FAILED\_PRECONDITION, and repeating the call leaves the first dismissal in place. A review that does not belong to the named pull request returns NOT\_FOUND.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`pullNumber` string Required

`reviewId` string Required

Stable Origin review identifier, as returned by ListPullRequestReviews.

#### Request body

`message` string Required

Reason recorded with the dismissal. Must contain a non-whitespace character; INVALID\_ARGUMENT otherwise.

#### Response fields

`id` string

Stable review identifier.

`author` object

Public actor that authored the review.

`author.user` object

User variant of the actor. Set when a user performed the action.

`author.user.id` string

Public identifier for the user.

`author.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`author.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`author.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`author.app` object

App variant of the actor. Set when an app performed the action.

`author.app.id` string

Public identifier for the app.

`author.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`author.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`author.serviceAccount.id` string

Public identifier for the service account.

`author.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`author.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`verdict` string

Review verdict; approve, request\_changes, or comment.

`body` string

Review summary text.

`submittedAt` string

RFC 3339 submission timestamp; absent for an unsubmitted draft review.

`pullRequestVersion` object

Pull request version to which the review applies.

`pullRequestVersion.number` string

Monotonic pull request version number encoded as a JSON string.

`pullRequestVersion.headSha` string

Head SHA captured by this pull request version.

`pullRequestVersion.baseSha` string

Base SHA captured by this pull request version.

`dismissal` object

Present after a review is dismissed; dismissed reviews remain visible in listings.

`dismissal.dismissedBy` object

Public actor that dismissed the review.

`dismissal.dismissedBy.user` object

User variant of the actor. Set when a user performed the action.

`dismissal.dismissedBy.user.id` string

Public identifier for the user.

`dismissal.dismissedBy.user.email` string

Email address of the user. It's an empty string unless the caller holds `repository:members:read` on the repository.

`dismissal.dismissedBy.user.displayName` string

Display name of the user: the account's first and last name joined with a space, the same name the product renders. Omitted when the account has no name.

`dismissal.dismissedBy.user.handle` string

The user's claimed profile handle, without the `@` prefix. Present only while that profile is publicly visible; omitted otherwise.

`dismissal.dismissedBy.app` object

App variant of the actor. Set when an app performed the action.

`dismissal.dismissedBy.app.id` string

Public identifier for the app.

`dismissal.dismissedBy.app.displayName` string

The app's registered display name. Omitted when the app cannot be resolved.

`dismissal.dismissedBy.serviceAccount` object

Service account variant of the actor. Set when a service account performed the action.

`dismissal.dismissedBy.serviceAccount.id` string

Public identifier for the service account.

`dismissal.dismissedBy.serviceAccount.type` string

Product or feature the service account acts for. Allowed values: `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`. Absent when the account no longer exists or Grok Build doesn't describe it. New values can be added; treat an absent or unrecognized value as an account of a product you don't recognize, never as an error.

`dismissal.dismissedBy.serviceAccount.displayName` string

Product name Grok Build shows for the service account, such as `Bugbot` or a Grok bot's name. Never empty when present; a Grok bot whose name can't be read is named `Grok Bot`. Omitted when the account has no product name.

`dismissal.dismissedAt` string

RFC 3339 dismissal timestamp.

`dismissal.message` string

Dismissal reason; automatic supersession uses a server-generated message.

```bash
curl --request PUT \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/pulls/PULL_NUMBER/reviews/REVIEW_ID/dismissals' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "message": "Superseded by a newer review."
}'
```

**Response shape:**

```json
{
  "id": "rev_01k2ja2000e0080000000000f6",
  "author": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "verdict": "approve",
  "body": "Approving. The telemetry schema matches the spec.",
  "submittedAt": "2026-08-02T15:00:00Z",
  "pullRequestVersion": {
    "number": "3",
    "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
  },
  "dismissal": {
    "dismissedBy": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "dismissedAt": "2026-08-02T15:00:00Z",
    "message": "Superseded by a newer review."
  }
}
```

### Search pull requests

`/v1/origin/search/pulls`

**Scope:** `repository:pull_requests:read`, `repository:pull_requests:reviews:read`. **Auth:** Grok Build user credential

**Preview.** This endpoint is in preview and may change before it is generally available.

Searches pull requests in one namespace, an org or a user, with a pull request search query. It searches the repositories the query names with `repo:`, `org:`, or `user:`, or the `repo` repository when the query names none, and returns the same pull request items as [List Pull Requests](#list-pull-requests). Results come most relevant first unless `sort`, or a `sort:` in the query, orders them.

A query whose `repo:`, `org:`, and `user:` qualifiers name more than one namespace, or one that names none when `repo` isn't set, returns `InvalidArgument` (HTTP 400) with a field violation on `q`. Add `org:NAME` to search one namespace.

Search matches review state as well as pull request fields, so the caller needs both `repository:pull_requests:read` and `repository:pull_requests:reviews:read`, and search covers only repositories that grant both. Origin checks that before it searches, so neither the results nor `totalCount` reflect any other repository. A repository named with `repo:` that doesn't grant both is skipped. Installation access tokens return `PermissionDenied` (HTTP 403).

Searching with `org:` or `user:` needs a user credential that isn't limited to specific repositories, or a service account. A managed service account searches its owner's namespace, and a custom service account searches the repositories in its owner's namespace that its API key is scoped to. A session token limited to specific repositories, and a custom service account whose key has no repository scope, return `PermissionDenied` (HTTP 403).

A page holds at most `pageSize` results and can hold fewer while `nextPageToken` is set. Each request also counts against the caller's pull request search rate limit, which is separate from the [rate limit](#rate-limits) point budget: a user's searches share one budget across every credential, and each service account has its own.

A query that doesn't parse, or that asks for something search can't answer, returns `InvalidArgument` (HTTP 400) naming its problems; see `q`. `FailedPrecondition` (HTTP 400) means one of three things, each named in the error message: search isn't enabled for the caller; the caller can read too many repositories in the named org or user to search at once, so the query needs `repo:` in place of `org:` and `user:` (`repo:` alone for a service account whose API key names too many repositories); or the caller belongs to too many teams to search `review-requested:@me`, `team-review-requested-user:@me`, or `review-involves:@me`.

This operation is in [preview](#preview), and its shape can change while the contract settles.

#### Query parameters

`q` string

The search query: words to match plus qualifiers such as `is:open`, `author:@me`, `label:bug`, and `repo:owner/name`, combined with `AND`, `OR`, `NOT`, and parentheses. At most 1,024 UTF-16 code units. An empty query matches every pull request in the searched repositories. A rejected query returns `InvalidArgument` (HTTP 400) with one `google.rpc.BadRequest` field violation on `q` per problem. Every bad qualifier the parser rejects is named unless the query is too long or malformed: an over-long query is refused for its length alone, and a problem in how the query is written, such as an unclosed quote, a standalone `""`, a doubled `-`, or a parenthesis touching a word, is named without the qualifier problems. A misplaced operator or parenthesis, or the word or nesting limit, ends the check, and of the conflicts across the whole search, such as a second `sort:`, at most the first is named. A query that parses is then checked in stages, and only the first stage that finds a problem is named: a second namespace, then a person Origin doesn't know, then a qualifier search can't answer, such as `is:queued` or `team:`. When a problem has a location, its description ends with `(at <start>-<end>)`: zero-based, end-exclusive UTF-16 code unit offsets into `q`.

`repo` string

Optional repository, as `ownerSlug/repoName`, searched when `q` names no `repo:`, `org:`, or `user:`. Ignored when `q` names one, and required when it names none: without it the request returns `InvalidArgument` (HTTP 400). A repository that doesn't exist returns `NotFound` (HTTP 404), and one where the caller can't read pull requests or their reviews returns `PermissionDenied` (HTTP 403).

`pageSize` integer

Maximum results to return. Defaults to 30 when unset or 0. Values above 100 are clamped to 100.

`pageToken` string

Opaque cursor from a previous response's `nextPageToken`. Omit it for the first page. A token is valid only with the `q`, `repo`, `sort`, and `order` that produced it. `pageSize` on a follow-up request applies to that page; omit it to keep the previous page size.

`sort` string

Optional sort: `created`, `updated`, `comments`, `reactions`, `reactions-<reaction>`, `interactions`, or `relevance`. When set, it replaces any `sort:` in `q`. When empty, the `sort:` in `q` applies; without either, a query with words returns the most relevant first and one without words returns the newest first. A value that isn't a sort returns `InvalidArgument` (HTTP 400) naming `sort`, and so does a sort search can't answer.

`order` string

Direction of `sort`: `asc` or `desc`, defaulting to `desc`. Ignored unless `sort` is set, so it never changes the direction of a `sort:` in `q`. Any other value returns `InvalidArgument` (HTTP 400) naming `order`.

#### Response fields

`pullRequests` array

Matching pull requests. Each carries the same fields as `pullRequests[]` on [List Pull Requests](#list-pull-requests).

`totalCount` integer

Number of pull requests matching the query in the searched repositories, exact up to 10,000. Only repositories where the caller can read both pull requests and their reviews are searched, so it counts nothing the caller can't read.

`totalCountIsLowerBound` boolean

`true` when more than `totalCount` pull requests match.

`nextPageToken` string

Opaque cursor for the next page; empty when there are no more pages.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/search/pulls?q=org%3Aacme%20is%3Aopen%20review-requested%3A%40me' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "pullRequests": [
    {
      "id": "pr_01k2ja2000e0080000000000d4",
      "number": "17",
      "state": "open",
      "draft": false,
      "merged": false,
      "title": "Add launch telemetry",
      "body": "Adds structured launch telemetry to the ignition path.",
      "head": {
        "ref": "add-telemetry",
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
      },
      "base": {
        "ref": "main",
        "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      },
      "author": {
        "user": {
          "id": "user_01k2ja2000e0080000000000c3",
          "email": "jane@acme.dev"
        }
      },
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "additions": 128,
      "deletions": 46,
      "changedFiles": 5,
      "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
      "labels": [
        {
          "id": "lbl_01k2ja2000e0080000000000m1",
          "name": "bug",
          "color": "d73a4a",
          "description": "Something isn't working"
        }
      ],
      "version": {
        "number": "3",
        "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
        "createdAt": "2026-08-01T09:30:00Z"
      }
    }
  ],
  "totalCount": 1,
  "totalCountIsLowerBound": false
}
```

## Rulesets

### List rulesets

`/v1/origin/repos///rulesets`

**Scope:** `repository:rulesets:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists every ruleset configured on a repository.

Rulesets per repository are bounded configuration, so the full set comes back in one response and this endpoint does not paginate. `repository` is hoisted once and describes the repository shared by every ruleset in the response.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Response fields

`rulesets` array

Rulesets configured on the repository.

`rulesets[].id` string

Stable Origin ruleset ID.

`rulesets[].name` string

Ruleset name.

`rulesets[].description` string

Ruleset description.

`rulesets[].enforcement` string

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`rulesets[].kind` string

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`rulesets[].includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`.

`rulesets[].excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language as `rulesets[].includedRefNames`.

`rulesets[].rules` array

Protection rules in this ruleset.

`rulesets[].rules[].id` string

Stable Origin ID for this rule.

`rulesets[].rules[].ruleType` string

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`.

`rulesets[].rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rulesets[].rules[].ruleType`; [Create Ruleset](#create-ruleset) lists the parameters of each rule type.

`rulesets[].bypassActors` array

Principals that can bypass this ruleset. A bypass actor whose stored identity cannot be read is omitted from the response.

`rulesets[].bypassActors[].id` string

Stable Origin ID for this bypass actor.

`rulesets[].bypassActors[].bypassMode` string

When the bypass applies. Allowed values: `always`, `pull_request_only`.

`rulesets[].bypassActors[].user` object

A user principal. Exactly one of `user`, `group`, or `app` is present.

`rulesets[].bypassActors[].user.id` string

The user's public ID (`user_…`).

`rulesets[].bypassActors[].group` object

A group principal: a Grok Build organization group whose members can bypass the ruleset.

`rulesets[].bypassActors[].group.id` string

The group's immutable public ID (`grp_…`), not its slug.

`rulesets[].bypassActors[].app` object

An app principal.

`rulesets[].bypassActors[].app.id` string

App ID, prefixed `app_`.

`repository` object

Repository shared by every ruleset in this response.

`repository.id` string

Repository identifier in a container reference.

`repository.name` string

Repository name in a container reference.

`repository.owner` object

Owner reference for the repository.

`repository.owner.slug` string

URL-facing owner slug used with the owner ID to identify the repository owner.

`repository.owner.id` string

Origin owner identifier.

`repository.owner.type` string

Owner namespace type. Output-only. Allowed values: `team`, `user`. Omitted when unknown.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/rulesets' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "rulesets": [
    {
      "id": "rs_01k2ja2000e0080000000000t7",
      "name": "require-review",
      "description": "Require an approving review before merging to main.",
      "enforcement": "active",
      "kind": "merge_branch",
      "includedRefNames": [
        "refs/heads/main"
      ],
      "rules": [
        {
          "id": "rsr_01k2ja2000e0080000000000v8",
          "ruleType": "pull_request",
          "parameters": {
            "requiredApprovingReviewCount": 1
          }
        }
      ],
      "bypassActors": [
        {
          "id": "rsba_01k2ja2000e0080000000000w9",
          "bypassMode": "always",
          "user": {
            "id": "user_01k2ja2000e0080000000000c3"
          }
        }
      ]
    }
  ],
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  }
}
```

### Create ruleset

`/v1/origin/repos///rulesets`

**Scope:** `repository:rulesets:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Creates a repository ruleset.

The response carries the stored ruleset, including the IDs Origin assigns to each rule and bypass actor. An empty `name` is rejected with `InvalidArgument` (HTTP 400).

An `includedRefNames` or `excludedRefNames` list is rejected with `InvalidArgument` (HTTP 400) when its brace groups and ranges, such as `{main,dev}` and `{1..9}`, expand it to more than 1,024 patterns. The error message names the pattern that takes the list past that limit.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

#### Request body

`name` string Required

Ruleset name. Leading and trailing whitespace is trimmed. Maximum length: 120 characters, counted in UTF-16 code units, so an astral character such as an emoji counts twice. A longer name returns `InvalidArgument` (HTTP 400).

`description` string

Ruleset description.

`enforcement` string Required

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`kind` string Required

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`. Values above 64 entries are rejected with `InvalidArgument` (HTTP 400). A `push_repository` ruleset applies to every push and takes no patterns, so any pattern on one, `~ALL` included, is rejected the same way.

`excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language, 64-entry cap, and `push_repository` rule as `includedRefNames`.

`rules` array

Protection rules to store. Each entry carries `ruleType` and optional `parameters`; Origin assigns each rule's `id`. Values above 50 entries are rejected with `InvalidArgument` (HTTP 400). Each rule type runs in one kind of ruleset: a `merge_branch` ruleset accepts only the merge rule types `pull_request`, `require_status_checks`, and `require_branch_up_to_date`, and a `push_branch`, `push_tag`, or `push_repository` ruleset accepts only the push rule types `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`. A rule whose type never runs in the ruleset's `kind` returns `InvalidArgument` (HTTP 400).

`rules[].ruleType` string Required

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`. Any other value, or a type the ruleset's `kind` doesn't accept, is rejected with `InvalidArgument` (HTTP 400).

`rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rules[].ruleType`, and unknown keys are rejected. `require_branch_up_to_date`, `deletion`, `non_fast_forward`, `block_merges`, and `required_linear_history` take no parameters: send `{}` or omit `parameters`. `pull_request` parameters are also accepted in snake\_case, such as `required_approving_review_count`; the camelCase key wins when both are sent.

`rules[].parameters.requiredApprovingReviewCount` integer

For `pull_request` rules: how many approving reviews the pull request needs, from 0 to 50. Defaults to 1. A user's approval counts only while the user has permission to [submit reviews](#create-pull-request-review) on the repository.

`rules[].parameters.requireCodeOwnerReview` boolean

For `pull_request` rules: when `true`, every changed path that has code owners must also be approved by one of its owners. An owner's approval counts only while the owner has permission to submit reviews on the repository. When a path's owners resolve only to the pull request's author, who can't approve their own pull request, any approval that counts toward `requiredApprovingReviewCount` satisfies that path. Defaults to `false`.

`rules[].parameters.dismissStaleReviewsOnPush` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.requireLastPushApproval` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.requiredReviewThreadResolution` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.allowedMergeMethods` array

For `pull_request` rules: the merge methods a pull request can land with on a targeted branch, `merge`, `squash`, or both. Any other value, or an empty list, is rejected with `InvalidArgument` (HTTP 400). Omit it to leave every method the repository allows. A method the repository's merge settings disable stays disabled, and when several `active` rulesets apply to the branch, only a method every one of them lists is allowed. [Merge Pull Request](#merge-pull-request) without a `mergeMethod` lands with an allowed method, and with any other method it returns `FailedPrecondition` (HTTP 400). When the repository allows none of the listed methods, every merge into the branch returns `FailedPrecondition` (HTTP 400). The ruleset's `bypassActors` are held to it too. Every merge is also refused when `merge` is the only method left and an `active` `required_linear_history` rule covers the branch, because that rule rejects merge commits. See [Merge Pull Request](#merge-pull-request).

`rules[].parameters.requiredReviewers` array

For `pull_request` rules: Grok Build organization groups whose members must approve, in addition to `requiredApprovingReviewCount`. Each entry names a group of an organization linked to the team that owns the repository's namespace, whether the organization or one of its teams owns the group, and how many of its members must approve; an approval from anyone else, or from a member without permission to submit reviews on the repository, doesn't count toward it. A group can be listed once, and at most 20 groups per rule. When a save adds a group the repository can't require, because the group doesn't exist, belongs to an organization that isn't linked to that team, has no members, or has fewer members than `minimumApprovals`, it's rejected with `InvalidArgument` (HTTP 400). A listed group that stops resolving later blocks every merge the rule covers until the rule is fixed.

`rules[].parameters.requiredReviewers[].group` object

The group, named by its immutable public ID rather than by slug: the identity a `group` bypass actor carries. Required in each entry.

`rules[].parameters.requiredReviewers[].group.id` string

The group's immutable public ID (`grp_…`). Origin derives the group's organization from it. Required in each entry.

`rules[].parameters.requiredReviewers[].minimumApprovals` integer

Approvals needed from distinct members of the group, from 1 to 50. Defaults to 1.

`rules[].parameters.requiredChecks` array

For `require_status_checks` rules, where it's required: checks that must all pass on the pull request's head commit before it can merge. An empty list requires nothing. Entries that repeat the same `actorKind`, `actorId`, `groupKey`, and `runKey` are rejected. A check is named by the actor that reports it and the keys it reports under, never by a display name or context string, and every value must be a non-empty string.

`rules[].parameters.requiredChecks[].actorKind` string

Kind of the check suite's `actor`: `app`, `service_account`, or `user`. Required in each entry.

`rules[].parameters.requiredChecks[].actorId` string

The actor's ID exactly as the check suite's `actor` reports it, such as `app_…`, `sa_…`, or `user_…`. A bare UUID or an ID containing `|` is rejected. An ID that names no actor is accepted but never matches, so the check reads as missing. Required in each entry.

`rules[].parameters.requiredChecks[].groupKey` string

The check suite `key` the actor reports. Required in each entry.

`rules[].parameters.requiredChecks[].runKey` string

A check run `key` in that suite. When set, only the newest run with this key must pass; when omitted, every run in the suite must pass. A run passes when it completes as `success`, `neutral`, or `skipped`.

`rules[].parameters.requiredChecks[].name` string

Label merge blockers show for this check in place of `actorKind/actorId/groupKey[/runKey]`. Matching ignores it.

`rules[].parameters.blockDirectUpdates` boolean

For `block_direct_updates` rules: when `true`, a targeted ref can be created or updated only by merging a pull request. When `false`, the rule has no effect. Defaults to `true`.

`rules[].parameters.pattern` string

For `ref_name_pattern` rules, where it's required: an RE2 regular expression. A created or updated branch or tag name, without `refs/heads/` or `refs/tags/`, must match it. A match anywhere in the name counts; anchor the pattern with `^` and `$` to match the whole name. A new or changed pattern must have a shape Origin can evaluate in bounded work, or the request returns `InvalidArgument` (HTTP 400) naming the construct and its position: at most 256 characters; groups opened only with `(`, `(?:`, `(?P<name>`, or `(?<name>`, with no flags such as `(?i)` and no look-arounds; after a backslash, only one of `. \ / - ^ $ * + ? ( ) [ ] { } |`, `\d`, `\w`, `\s` and their negations, or `\b`, `\B`, `\A`, `\z` outside a class; no `[:name:]` classes; braces only as counts `{n}`, `{n,}`, or `{n,m}` with `n` at most `m`, no leading zero, and `m` at most 255, directly after a single character, class, or escape, and at most four counts in a pattern; any other `{` or `}` escaped. A repository's rulesets can hold at most 32 `ref_name_pattern` rules together. A pattern the ruleset already stores is accepted unchanged when you send it back, whatever its shape, so the field still accepts up to 1024 characters.

`rules[].parameters.negate` boolean

For `ref_name_pattern` rules: when `true`, the name must not match `pattern`. Defaults to `false`.

`rules[].parameters.maxFileSizeBytes` integer

For `max_file_size` rules, where it's required: the largest file a push can introduce, in bytes, from 1 to 104857600 (100 MiB, the limit every push is subject to regardless of rulesets). A push that introduces a larger file is rejected in full, including the other refs it changes, and files the repository already stores aren't judged again. The rule covers the whole push rather than one ref, so only a `push_repository` ruleset accepts it.

`bypassActors` array

Bypass principals to store. Each entry carries `bypassMode` and exactly one of `user`, `group`, or `app`; Origin assigns each actor's `id`. Identify a `user` by its public ID (`user_…`) in `user.id` and a `group` by its public ID (`grp_…`) in `group.id`. Values above 100 entries are rejected with `InvalidArgument` (HTTP 400). A `group` entry is rejected the same way unless the group exists and belongs to an organization linked to the team that owns the repository's namespace; a repository whose namespace no team owns accepts no `group` entry.

#### Response fields

`id` string

Stable Origin ruleset ID.

`name` string

Ruleset name.

`description` string

Ruleset description.

`enforcement` string

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`kind` string

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`.

`excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language as `includedRefNames`.

`rules` array

Protection rules in this ruleset.

`rules[].id` string

Stable Origin ID for this rule.

`rules[].ruleType` string

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`.

`rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rules[].ruleType`; [Create Ruleset](#create-ruleset) lists the parameters of each rule type.

`bypassActors` array

Principals that can bypass this ruleset. A bypass actor whose stored identity cannot be read is omitted from the response.

`bypassActors[].id` string

Stable Origin ID for this bypass actor.

`bypassActors[].bypassMode` string

When the bypass applies. Allowed values: `always`, `pull_request_only`.

`bypassActors[].user` object

A user principal. Exactly one of `user`, `group`, or `app` is present.

`bypassActors[].user.id` string

The user's public ID (`user_…`).

`bypassActors[].group` object

A group principal: a Grok Build organization group whose members can bypass the ruleset.

`bypassActors[].group.id` string

The group's immutable public ID (`grp_…`), not its slug.

`bypassActors[].app` object

An app principal.

`bypassActors[].app.id` string

App ID, prefixed `app_`.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/rulesets' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "name": "require-review",
  "description": "Require an approving review before merging to main.",
  "enforcement": "active",
  "kind": "merge_branch",
  "includedRefNames": [
    "refs/heads/main"
  ],
  "rules": [
    {
      "ruleType": "pull_request",
      "parameters": {
        "requiredApprovingReviewCount": 1
      }
    }
  ],
  "bypassActors": [
    {
      "bypassMode": "always",
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    }
  ]
}'
```

**Response shape:**

```json
{
  "id": "rs_01k2ja2000e0080000000000t7",
  "name": "require-review",
  "description": "Require an approving review before merging to main.",
  "enforcement": "active",
  "kind": "merge_branch",
  "includedRefNames": [
    "refs/heads/main"
  ],
  "rules": [
    {
      "id": "rsr_01k2ja2000e0080000000000v8",
      "ruleType": "pull_request",
      "parameters": {
        "requiredApprovingReviewCount": 1
      }
    }
  ],
  "bypassActors": [
    {
      "id": "rsba_01k2ja2000e0080000000000w9",
      "bypassMode": "always",
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    }
  ]
}
```

### Get ruleset

`/v1/origin/repos///rulesets/`

**Scope:** `repository:rulesets:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Returns a single repository ruleset by its stable Origin ID.

An unknown repository and an unknown ruleset both return `404`; the message distinguishes them.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`rulesetId` string Required

Stable Origin ruleset ID.

#### Response fields

`id` string

Stable Origin ruleset ID.

`name` string

Ruleset name.

`description` string

Ruleset description.

`enforcement` string

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`kind` string

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`.

`excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language as `includedRefNames`.

`rules` array

Protection rules in this ruleset.

`rules[].id` string

Stable Origin ID for this rule.

`rules[].ruleType` string

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`.

`rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rules[].ruleType`; [Create Ruleset](#create-ruleset) lists the parameters of each rule type.

`bypassActors` array

Principals that can bypass this ruleset. A bypass actor whose stored identity cannot be read is omitted from the response.

`bypassActors[].id` string

Stable Origin ID for this bypass actor.

`bypassActors[].bypassMode` string

When the bypass applies. Allowed values: `always`, `pull_request_only`.

`bypassActors[].user` object

A user principal. Exactly one of `user`, `group`, or `app` is present.

`bypassActors[].user.id` string

The user's public ID (`user_…`).

`bypassActors[].group` object

A group principal: a Grok Build organization group whose members can bypass the ruleset.

`bypassActors[].group.id` string

The group's immutable public ID (`grp_…`), not its slug.

`bypassActors[].app` object

An app principal.

`bypassActors[].app.id` string

App ID, prefixed `app_`.

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/rulesets/RULESET_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "id": "rs_01k2ja2000e0080000000000t7",
  "name": "require-review",
  "description": "Require an approving review before merging to main.",
  "enforcement": "active",
  "kind": "merge_branch",
  "includedRefNames": [
    "refs/heads/main"
  ],
  "rules": [
    {
      "id": "rsr_01k2ja2000e0080000000000v8",
      "ruleType": "pull_request",
      "parameters": {
        "requiredApprovingReviewCount": 1
      }
    }
  ],
  "bypassActors": [
    {
      "id": "rsba_01k2ja2000e0080000000000w9",
      "bypassMode": "always",
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    }
  ]
}
```

### Update ruleset

`/v1/origin/repos///rulesets/`

**Scope:** `repository:rulesets:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Updates an existing repository ruleset.

The request replaces the whole ruleset configuration. `rules` and `bypassActors` are replaced in full rather than merged, and Origin assigns new IDs to the stored entries, so send every rule and bypass actor you want to keep. A request that matches what the ruleset already stores changes nothing: the response returns the stored ruleset, and its rules and bypass actors keep their IDs.

An `includedRefNames` or `excludedRefNames` list is rejected with `InvalidArgument` (HTTP 400) when its brace groups and ranges, such as `{main,dev}` and `{1..9}`, expand it to more than 1,024 patterns. The error message names the pattern that takes the list past that limit. A list sent exactly as the ruleset already stores it is accepted.

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`rulesetId` string Required

Stable Origin ruleset ID.

#### Request body

`name` string Required

Ruleset name. Leading and trailing whitespace is trimmed. Maximum length: 120 characters, counted in UTF-16 code units, so an astral character such as an emoji counts twice. A longer name returns `InvalidArgument` (HTTP 400).

`description` string

Ruleset description.

`enforcement` string Required

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`kind` string Required

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`. Values above 64 entries are rejected with `InvalidArgument` (HTTP 400). A `push_repository` ruleset applies to every push and takes no patterns: a pattern, `~ALL` included, is rejected the same way unless the ruleset already is a `push_repository` ruleset that stores it in this list, so you can send its stored patterns back or remove them.

`excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language, 64-entry cap, and `push_repository` rule as `includedRefNames`.

`rules` array

Protection rules to store. Each entry carries `ruleType` and optional `parameters`; Origin assigns each rule's `id`. Values above 50 entries are rejected with `InvalidArgument` (HTTP 400). Each rule type runs in one kind of ruleset: a `merge_branch` ruleset accepts only the merge rule types `pull_request`, `require_status_checks`, and `require_branch_up_to_date`, and a `push_branch`, `push_tag`, or `push_repository` ruleset accepts only the push rule types `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`. A rule whose type never runs in the ruleset's `kind` returns `InvalidArgument` (HTTP 400).

`rules[].ruleType` string Required

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`. Any other value, or a type the ruleset's `kind` doesn't accept, is rejected with `InvalidArgument` (HTTP 400).

`rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rules[].ruleType`, and unknown keys are rejected. `require_branch_up_to_date`, `deletion`, `non_fast_forward`, `block_merges`, and `required_linear_history` take no parameters: send `{}` or omit `parameters`. `pull_request` parameters are also accepted in snake\_case, such as `required_approving_review_count`; the camelCase key wins when both are sent.

`rules[].parameters.requiredApprovingReviewCount` integer

For `pull_request` rules: how many approving reviews the pull request needs, from 0 to 50. Defaults to 1. A user's approval counts only while the user has permission to [submit reviews](#create-pull-request-review) on the repository.

`rules[].parameters.requireCodeOwnerReview` boolean

For `pull_request` rules: when `true`, every changed path that has code owners must also be approved by one of its owners. An owner's approval counts only while the owner has permission to submit reviews on the repository. When a path's owners resolve only to the pull request's author, who can't approve their own pull request, any approval that counts toward `requiredApprovingReviewCount` satisfies that path. Defaults to `false`.

`rules[].parameters.dismissStaleReviewsOnPush` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.requireLastPushApproval` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.requiredReviewThreadResolution` boolean

For `pull_request` rules: not supported yet. `true` makes the rule fail for every pull request it applies to. Defaults to `false`.

`rules[].parameters.allowedMergeMethods` array

For `pull_request` rules: the merge methods a pull request can land with on a targeted branch, `merge`, `squash`, or both. Any other value, or an empty list, is rejected with `InvalidArgument` (HTTP 400). Omit it to leave every method the repository allows. A method the repository's merge settings disable stays disabled, and when several `active` rulesets apply to the branch, only a method every one of them lists is allowed. [Merge Pull Request](#merge-pull-request) without a `mergeMethod` lands with an allowed method, and with any other method it returns `FailedPrecondition` (HTTP 400). When the repository allows none of the listed methods, every merge into the branch returns `FailedPrecondition` (HTTP 400). The ruleset's `bypassActors` are held to it too. Every merge is also refused when `merge` is the only method left and an `active` `required_linear_history` rule covers the branch, because that rule rejects merge commits. See [Merge Pull Request](#merge-pull-request).

`rules[].parameters.requiredReviewers` array

For `pull_request` rules: Grok Build organization groups whose members must approve, in addition to `requiredApprovingReviewCount`. Each entry names a group of an organization linked to the team that owns the repository's namespace, whether the organization or one of its teams owns the group, and how many of its members must approve; an approval from anyone else, or from a member without permission to submit reviews on the repository, doesn't count toward it. A group can be listed once, and at most 20 groups per rule. When a save adds a group the repository can't require, because the group doesn't exist, belongs to an organization that isn't linked to that team, has no members, or has fewer members than `minimumApprovals`, it's rejected with `InvalidArgument` (HTTP 400). A listed group that stops resolving later blocks every merge the rule covers until the rule is fixed.

`rules[].parameters.requiredReviewers[].group` object

The group, named by its immutable public ID rather than by slug: the identity a `group` bypass actor carries. Required in each entry.

`rules[].parameters.requiredReviewers[].group.id` string

The group's immutable public ID (`grp_…`). Origin derives the group's organization from it. Required in each entry.

`rules[].parameters.requiredReviewers[].minimumApprovals` integer

Approvals needed from distinct members of the group, from 1 to 50. Defaults to 1.

`rules[].parameters.requiredChecks` array

For `require_status_checks` rules, where it's required: checks that must all pass on the pull request's head commit before it can merge. An empty list requires nothing. Entries that repeat the same `actorKind`, `actorId`, `groupKey`, and `runKey` are rejected. A check is named by the actor that reports it and the keys it reports under, never by a display name or context string, and every value must be a non-empty string.

`rules[].parameters.requiredChecks[].actorKind` string

Kind of the check suite's `actor`: `app`, `service_account`, or `user`. Required in each entry.

`rules[].parameters.requiredChecks[].actorId` string

The actor's ID exactly as the check suite's `actor` reports it, such as `app_…`, `sa_…`, or `user_…`. A bare UUID or an ID containing `|` is rejected. An ID that names no actor is accepted but never matches, so the check reads as missing. Required in each entry.

`rules[].parameters.requiredChecks[].groupKey` string

The check suite `key` the actor reports. Required in each entry.

`rules[].parameters.requiredChecks[].runKey` string

A check run `key` in that suite. When set, only the newest run with this key must pass; when omitted, every run in the suite must pass. A run passes when it completes as `success`, `neutral`, or `skipped`.

`rules[].parameters.requiredChecks[].name` string

Label merge blockers show for this check in place of `actorKind/actorId/groupKey[/runKey]`. Matching ignores it.

`rules[].parameters.blockDirectUpdates` boolean

For `block_direct_updates` rules: when `true`, a targeted ref can be created or updated only by merging a pull request. When `false`, the rule has no effect. Defaults to `true`.

`rules[].parameters.pattern` string

For `ref_name_pattern` rules, where it's required: an RE2 regular expression. A created or updated branch or tag name, without `refs/heads/` or `refs/tags/`, must match it. A match anywhere in the name counts; anchor the pattern with `^` and `$` to match the whole name. A new or changed pattern must have a shape Origin can evaluate in bounded work, or the request returns `InvalidArgument` (HTTP 400) naming the construct and its position: at most 256 characters; groups opened only with `(`, `(?:`, `(?P<name>`, or `(?<name>`, with no flags such as `(?i)` and no look-arounds; after a backslash, only one of `. \ / - ^ $ * + ? ( ) [ ] { } |`, `\d`, `\w`, `\s` and their negations, or `\b`, `\B`, `\A`, `\z` outside a class; no `[:name:]` classes; braces only as counts `{n}`, `{n,}`, or `{n,m}` with `n` at most `m`, no leading zero, and `m` at most 255, directly after a single character, class, or escape, and at most four counts in a pattern; any other `{` or `}` escaped. A repository's rulesets can hold at most 32 `ref_name_pattern` rules together. A pattern the ruleset already stores is accepted unchanged when you send it back, whatever its shape, so the field still accepts up to 1024 characters.

`rules[].parameters.negate` boolean

For `ref_name_pattern` rules: when `true`, the name must not match `pattern`. Defaults to `false`.

`rules[].parameters.maxFileSizeBytes` integer

For `max_file_size` rules, where it's required: the largest file a push can introduce, in bytes, from 1 to 104857600 (100 MiB, the limit every push is subject to regardless of rulesets). A push that introduces a larger file is rejected in full, including the other refs it changes, and files the repository already stores aren't judged again. The rule covers the whole push rather than one ref, so only a `push_repository` ruleset accepts it.

`bypassActors` array

Bypass principals to store. Each entry carries `bypassMode` and exactly one of `user`, `group`, or `app`; Origin assigns each actor's `id`. Identify a `user` by its public ID (`user_…`) in `user.id` and a `group` by its public ID (`grp_…`) in `group.id`. Values above 100 entries are rejected with `InvalidArgument` (HTTP 400). A `group` entry is rejected the same way unless the group exists and belongs to an organization linked to the team that owns the repository's namespace; a repository whose namespace no team owns accepts no `group` entry.

#### Response fields

`id` string

Stable Origin ruleset ID.

`name` string

Ruleset name.

`description` string

Ruleset description.

`enforcement` string

How Origin enforces the ruleset. Allowed values: `active`, `evaluate`, `disabled`.

`kind` string

The operation the ruleset protects. Allowed values: `merge_branch`, `push_branch`, `push_tag`, `push_repository`.

`includedRefNames` array

Ref name patterns this ruleset includes. Supports globs and the tokens `~ALL` and `~DEFAULT_BRANCH`.

`excludedRefNames` array

Ref name patterns this ruleset excludes. Same pattern language as `includedRefNames`.

`rules` array

Protection rules in this ruleset.

`rules[].id` string

Stable Origin ID for this rule.

`rules[].ruleType` string

Rule type. A `merge_branch` ruleset accepts `pull_request`, `require_status_checks`, and `require_branch_up_to_date`. A `push_branch`, `push_tag`, or `push_repository` ruleset accepts `deletion`, `non_fast_forward`, `block_direct_updates`, `block_merges`, `ref_name_pattern`, and `required_linear_history`. A `push_repository` ruleset also accepts `max_file_size`.

`rules[].parameters` object

Type-specific parameters as a JSON object. The shape depends on `rules[].ruleType`; [Create Ruleset](#create-ruleset) lists the parameters of each rule type.

`bypassActors` array

Principals that can bypass this ruleset. A bypass actor whose stored identity cannot be read is omitted from the response.

`bypassActors[].id` string

Stable Origin ID for this bypass actor.

`bypassActors[].bypassMode` string

When the bypass applies. Allowed values: `always`, `pull_request_only`.

`bypassActors[].user` object

A user principal. Exactly one of `user`, `group`, or `app` is present.

`bypassActors[].user.id` string

The user's public ID (`user_…`).

`bypassActors[].group` object

A group principal: a Grok Build organization group whose members can bypass the ruleset.

`bypassActors[].group.id` string

The group's immutable public ID (`grp_…`), not its slug.

`bypassActors[].app` object

An app principal.

`bypassActors[].app.id` string

App ID, prefixed `app_`.

```bash
curl --request PUT \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/rulesets/RULESET_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "name": "require-review",
  "description": "Require an approving review before merging to main.",
  "enforcement": "active",
  "kind": "merge_branch",
  "includedRefNames": [
    "refs/heads/main"
  ],
  "rules": [
    {
      "ruleType": "pull_request",
      "parameters": {
        "requiredApprovingReviewCount": 1
      }
    }
  ],
  "bypassActors": [
    {
      "bypassMode": "always",
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    }
  ]
}'
```

**Response shape:**

```json
{
  "id": "rs_01k2ja2000e0080000000000t7",
  "name": "require-review",
  "description": "Require an approving review before merging to main.",
  "enforcement": "active",
  "kind": "merge_branch",
  "includedRefNames": [
    "refs/heads/main"
  ],
  "rules": [
    {
      "id": "rsr_01k2ja2000e0080000000000v8",
      "ruleType": "pull_request",
      "parameters": {
        "requiredApprovingReviewCount": 1
      }
    }
  ],
  "bypassActors": [
    {
      "id": "rsba_01k2ja2000e0080000000000w9",
      "bypassMode": "always",
      "user": {
        "id": "user_01k2ja2000e0080000000000c3"
      }
    }
  ]
}
```

### Delete ruleset

`/v1/origin/repos///rulesets/`

**Scope:** `repository:rulesets:write`. **Auth:** Installation token, Installation user token, Grok Build user credential

Deletes a repository ruleset by its stable Origin ID. The response body is empty.

An unknown repository and an unknown ruleset both return `404`; the message distinguishes them. A ruleset stored on a different repository reads as an unknown ruleset. An empty `rulesetId` returns `InvalidArgument` (HTTP 400).

#### Path parameters

`ownerSlug` string Required

Owning entity's unique slug.

`repoName` string Required

Repo name, unique to the owner entity.

`rulesetId` string Required

Stable Origin ruleset ID.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/repos/OWNER_SLUG/REPO_NAME/rulesets/RULESET_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

## SSH certificate authorities

An SSH certificate authority is a public key an owner trusts: user certificates it signs authenticate git over SSH on the owner's repositories, so members of the owning team can use git over SSH without registering an SSH key. These endpoints list the authorities an owner trusts, add and remove them, and set whether the owner requires certificates. Authorities belong to team-owned owners, and the duplicate check on add is scoped to the owner rather than to Origin as a whole, so more than one owner can trust the same authority.

Listing accepts installation and user tokens. Adding and removing authorities and setting the requirement take a Grok Build user credential holding `namespace:settings:write`; app and installation tokens are not accepted.

### List SSH certificate authorities

`/v1/origin/namespaces//ssh-certificate-authorities`

**Scope:** `namespace:settings:read`. **Auth:** Installation token, Installation user token, Grok Build user credential

Lists the SSH certificate authorities an owner trusts for git over SSH, newest first, together with whether the owner requires certificates. The response is not paginated: every authority is returned.

#### Path parameters

`namespaceSlug` string Required

Slug of the namespace whose authorities to list.

#### Response fields

`certificateAuthorities` array

Every authority the owner trusts, newest first.

`certificateAuthorities[].id` string

Identifier of the authority; [Delete SSH Certificate Authority](#delete-ssh-certificate-authority) takes it as `certificateAuthorityId`.

`certificateAuthorities[].name` string

Label given when the authority was added.

`certificateAuthorities[].keyType` string

OpenSSH key type of the authority's public key, for example `ssh-ed25519`.

`certificateAuthorities[].fingerprint` string

SHA-256 fingerprint of the public key as `SHA256:<base64>`, the form `ssh-keygen -l` prints.

`certificateAuthorities[].publicKey` string

The authority's public key as `<key_type> <base64>`, without a comment.

`certificateAuthorities[].createdAt` string

RFC 3339 timestamp for when the authority was added.

`requireCertificates` boolean

Whether the owner requires SSH certificates; see [Set SSH Certificate Requirement](#set-ssh-certificate-requirement).

```bash
curl --request GET \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/ssh-certificate-authorities' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response shape:**

```json
{
  "certificateAuthorities": [
    {
      "id": "nsca_01k2ja2000e0080000000000s5",
      "name": "Acme production CA",
      "keyType": "ssh-ed25519",
      "fingerprint": "SHA256:D5vlIclvaSZlwq4gmckavfLE7n7F542Eyhk/PvXkRq0",
      "publicKey": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPwoQNzBuiWhDF4EKwRyt8h48XRY7Bc4yWbQ9s3Tnj7Q",
      "createdAt": "2026-08-02T14:45:00Z"
    }
  ],
  "requireCertificates": true
}
```

### Add SSH certificate authority

`/v1/origin/namespaces//ssh-certificate-authorities`

**Scope:** `namespace:settings:write`. **Auth:** Grok Build user credential

Adds an SSH certificate authority the owner trusts and returns it. Members of the owning team can then use git over SSH on the owner's repositories with user certificates the authority signed, without registering an SSH key.

`publicKey` is the authority's own public key as one OpenSSH `authorized_keys` line. A certificate, an unsupported key type, or an RSA key under 2048 bits returns `InvalidArgument` (HTTP 400). A key the owner already lists returns `AlreadyExists` (HTTP 409 Conflict); the check is scoped to the owner, so more than one owner can trust the same authority. Authorities can be added to team-owned owners only; any other owner returns `FailedPrecondition` (HTTP 400).

The caller must be a Grok Build user credential holding `namespace:settings:write`. App and installation tokens are not accepted.

#### Path parameters

`namespaceSlug` string Required

Namespace slug.

#### Request body

`publicKey` string Required

The authority's public key as one OpenSSH `authorized_keys` line (`<key_type> <base64> [comment]`). Accepted key types are `ssh-ed25519`, `ecdsa-sha2-nistp256`, `ecdsa-sha2-nistp384`, `ecdsa-sha2-nistp521`, and `ssh-rsa` with a modulus of at least 2048 bits. Certificates are not accepted.

`name` string Required

Label for the authority, at most 255 characters.

#### Response fields

`id` string

Identifier of the authority; [Delete SSH Certificate Authority](#delete-ssh-certificate-authority) takes it as `certificateAuthorityId`.

`name` string

Label given when the authority was added.

`keyType` string

OpenSSH key type of the authority's public key, for example `ssh-ed25519`.

`fingerprint` string

SHA-256 fingerprint of the public key as `SHA256:<base64>`, the form `ssh-keygen -l` prints.

`publicKey` string

The authority's public key as `<key_type> <base64>`, without a comment.

`createdAt` string

RFC 3339 timestamp for when the authority was added.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/ssh-certificate-authorities' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "publicKey": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPwoQNzBuiWhDF4EKwRyt8h48XRY7Bc4yWbQ9s3Tnj7Q acme-ssh-ca",
  "name": "Acme production CA"
}'
```

**Response shape:**

```json
{
  "id": "nsca_01k2ja2000e0080000000000s5",
  "name": "Acme production CA",
  "keyType": "ssh-ed25519",
  "fingerprint": "SHA256:D5vlIclvaSZlwq4gmckavfLE7n7F542Eyhk/PvXkRq0",
  "publicKey": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPwoQNzBuiWhDF4EKwRyt8h48XRY7Bc4yWbQ9s3Tnj7Q",
  "createdAt": "2026-08-02T14:45:00Z"
}
```

### Delete SSH certificate authority

`/v1/origin/namespaces//ssh-certificate-authorities/`

**Scope:** `namespace:settings:write`. **Auth:** Grok Build user credential

Removes an SSH certificate authority from the owner. Every certificate the authority signed stops working. While the owner requires certificates, its last authority cannot be removed; the request returns `FailedPrecondition` (HTTP 400). The response body is empty.

The caller must be a Grok Build user credential holding `namespace:settings:write`. App and installation tokens are not accepted.

#### Path parameters

`namespaceSlug` string Required

Namespace slug.

`certificateAuthorityId` string Required

`id` of the authority to remove.

#### Response fields

Successful requests return no response body.

```bash
curl --request DELETE \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/ssh-certificate-authorities/CERTIFICATE_AUTHORITY_ID' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN'
```

**Response:**

```text
204 No Content
```

### Set SSH certificate requirement

`/v1/origin/namespaces//ssh-certificate-authorities:setRequirement`

**Scope:** `namespace:settings:write`. **Auth:** Grok Build user credential

Sets whether the owner requires SSH certificates and returns the owner's setting. While required, git over SSH on the owner's repositories accepts only certificates from the owner's authorities: SSH keys registered by users are refused, and so are user API keys over HTTPS. Requiring certificates needs at least one listed authority; otherwise the request returns `FailedPrecondition` (HTTP 400). Setting the current value succeeds without change.

The caller must be a Grok Build user credential holding `namespace:settings:write`. App and installation tokens are not accepted.

#### Path parameters

`namespaceSlug` string Required

Namespace slug.

#### Request body

`requireCertificates` boolean Required

True to require SSH certificates on the owner's repositories, false to stop requiring them.

#### Response fields

`requireCertificates` boolean

Whether the owner requires SSH certificates for git over SSH.

```bash
curl --request POST \
  --url 'https://api.cursor.com/v1/origin/namespaces/NAMESPACE_SLUG/ssh-certificate-authorities:setRequirement' \
  --header 'Authorization: Bearer YOUR_ORIGIN_TOKEN' \
  --header 'Content-Type: application/json' \
  --data '{
  "requireCertificates": true
}'
```

**Response shape:**

```json
{
  "requireCertificates": true
}
```

## Webhooks

Origin sends signed HTTP `POST` requests to the app's registered HTTPS webhook URL with `content-type: application/json`.

Delivery is at least once. Deduplicate retries with `webhook-id`, durably accept the request, return `2xx` quickly, and process the event asynchronously.

Origin waits 10 seconds for the receiver's response headers. That deadline covers DNS resolution, the connection, the TLS handshake, and the time to the response, and it applies to every attempt. An attempt that passes it is recorded as a transport error and retried on the [Retries](#retries) schedule. Repeated failures can [disable delivery automatically](#automatic-disable).

To confirm a receiver works before any real event reaches it, call [Ping Webhook](#ping-webhook).

Origin delivers events for mirrored repositories, and installation event payloads list them in the selected repository arrays. Delivery does not widen what the installation can call: see [Mirrored repositories](#mirrored-repositories).

### Headers

| Header | Description |
| --- | --- |
| `content-type` | `application/json` |
| `user-agent` | `Cursor-Origin-Webhook/1.0` |
| `webhook-id` | Stable delivery ID and idempotency key. |
| `webhook-timestamp` | Unix timestamp included in the signature. |
| `webhook-signature` | `v1ed,BASE64_SIGNATURE` |
| `webhook-event-type` | Event slug for routing. |
| `webhook-event-id` | Underlying Origin event ID mirrored from the signed body. |
| `webhook-app-id` | Target app ID. |
| `webhook-installation-id` | Target installation ID. |

Routing headers are conveniences. After signature verification, the body is authoritative.

### Signature verification

Use the raw request body before parsing it. Construct:

```text
lowercaseHex(SHA-256("<webhook-id>.<webhook-timestamp>.<raw-request-body>"))
```

Verify the Ed25519 signature over the UTF-8 bytes of that hexadecimal digest against an active Origin JWKS key. Reject timestamps more than five minutes from the current time.

Standard Webhooks libraries do not verify Origin deliveries. The headers use Standard Webhooks names, but Origin signs the SHA-256 digest instead of the signed content itself, under a `v1ed` version tag the Standard Webhooks spec doesn't define. Verify with the construction above, as the following example does.

```typescript
import {
  createHash,
  createPublicKey,
  verify,
  type JsonWebKeyInput,
} from "node:crypto";

export async function verifyOriginWebhook(
  body: Buffer,
  headers: Record<string, string | undefined>
): Promise<boolean> {
  const id = headers["webhook-id"];
  const timestamp = Number(headers["webhook-timestamp"]);
  const signature = headers["webhook-signature"]
    ?.split(/\s+/)
    .find((value) => value.startsWith("v1ed,"));

  const now = Math.floor(Date.now() / 1000);
  if (
    !id ||
    !signature ||
    !Number.isInteger(timestamp) ||
    Math.abs(now - timestamp) > 300
  ) {
    return false;
  }

  const digest = createHash("sha256")
    .update(`${id}.${timestamp}.`)
    .update(body)
    .digest("hex");

  // Cache this response in production.
  const { keys } = await fetch(
    "https://api.cursor.com/v1/origin/keys"
  ).then((response) => response.json()) as {
    keys: JsonWebKeyInput[];
  };

  return keys.some((jwk) => {
    try {
      return verify(
        null,
        Buffer.from(digest),
        createPublicKey({ key: jwk, format: "jwk" }),
        Buffer.from(signature.slice(5), "base64")
      );
    } catch {
      return false;
    }
  });
}
```

### Delivery envelope

Each request wraps the event payload with delivery, app, and installation identity:

```json
{
  "deliveryId": "whd_01...",
  "appId": "app_01...",
  "installationId": "i_01...",
  "event": {
    "id": "evt_01...",
    "type": "pull_request.comment.created",
    "eventTime": "2026-07-01T10:03:00Z",
    "payload": {}
  }
}
```

`deliveryId` is stable across retries. `event.id` identifies the underlying domain event.

### Retries

Origin retries transport errors, `429`, and `5xx` responses up to seven total attempts. Other `4xx` responses are terminal.

The first attempt is the original send. The six retries wait 5 seconds, 30 seconds, 1 minute, 2 minutes, 4 minutes, and 8 minutes, in that order.

A receiver that fails every attempt sees seven `POST`s over about 16 minutes. `webhook-id` stays the same on every attempt. Deduplicate on it.

Origin doesn't send to a webhook URL whose host is a loopback address, such as `localhost`, `127.0.0.1`, or `::1`. Each delivery to it fails on the first attempt with no request and no retries. That attempt has an error message, no response status code, and a latency of 0, and the failed round counts toward [automatic disable](#automatic-disable).

### Automatic disable

An owner can pause an app's webhook delivery from the app's settings. Origin also disables it on its own when the receiver fails at least 20 delivery rounds across a 72-hour window, with no successful delivery and no change to the app in that window, and the failures span at least two installer namespaces or include the app's own namespace.

Delivery stops until an owner resumes it. [Batch Redeliver Webhook Deliveries](#batch-redeliver-webhook-deliveries) returns `FailedPrecondition` (HTTP 400) and queues nothing. The API exposes no field for the paused state, so treat that `FailedPrecondition` as the signal.

Clearing the app's `webhookUrl` through [Update App](#update-app) is a separate action. It cancels the pending deliveries, and setting a URL again does not bring them back.

### Recovery

Use an app JWT to query [`GET /app/webhook/deliveries`](#list-webhook-deliveries). Filter by delivery status, event type, installation, time range, or page token. `delivered=false` returns every delivery the receiver has never acknowledged with `2xx`. Deliveries stay listable for seven days, so recover within that window.

Use [`POST /app/webhook/deliveries:batchRedeliver`](#batch-redeliver-webhook-deliveries) to queue redelivery for up to 100 delivery IDs. The operation deduplicates IDs and reports the result for each delivery. A paused or [automatically disabled](#automatic-disable) app rejects the call with `FailedPrecondition` (HTTP 400) and queues nothing.

## Webhooks reference

Every event Origin delivers, and each event's payload documented field by field. For subscription mechanics, headers, signature verification, the delivery envelope, the [retry schedule](#retries), and [automatic disable](#automatic-disable), see [Webhooks](#webhooks).

### Events

| Event | Delivered when |
| --- | --- |
| `repository.created` | A repository is created. |
| `repository.deleted` | A repository is deleted. |
| `repository.pushed` | One or more refs change in a push. |
| `repository.metadata.updated` | A repository's default branch changes. |
| `repository.renamed` | A repository's name changes within its owner namespace, including a change of case only. A rename that leaves the name as it was delivers nothing, and a rename never delivers `repository.metadata.updated`. |
| `repository.transferred` | A repository moves to another owner namespace. A move of several repositories delivers one event per repository. Only installations on the destination namespace that cover the repository receive it, and a move that also renames the repository delivers no `repository.renamed`. |
| `repository.label.created` | A label definition is created, including one that `createMissing` creates on [Set Pull Request Labels](#set-pull-request-labels) or [Add Pull Request Labels](#add-pull-request-labels). |
| `repository.label.updated` | A label definition's name, color, or description changes. An update that changes none of them delivers nothing. |
| `repository.label.deleted` | A label definition is deleted. |
| `pull_request.created` | A pull request opens. |
| `pull_request.head_ref.pushed` | The pull request head advances. |
| `pull_request.base_ref.updated` | The pull request is retargeted onto a different base branch. Its base branch advancing doesn't deliver this event. |
| `pull_request.metadata.updated` | The title or description changes. |
| `pull_request.stack_parent.updated` | A pull request's stack parent is set, changed, or cleared. |
| `pull_request.closed` | A pull request closes without merging, including when Origin closes it because a push left its head with no history in common with its base. |
| `pull_request.merged` | A pull request merges. |
| `pull_request.commandeered` | Authorship of a pull request transfers to a new author. |
| `pull_request.reopened` | A closed pull request reopens. |
| `pull_request.published` | A draft becomes open. |
| `pull_request.unpublished` | An open pull request becomes a draft. |
| `pull_request.merge_when_ready.enabled` | Auto-merge is turned on for a pull request. In [preview](#preview). |
| `pull_request.merge_when_ready.disabled` | Auto-merge is turned off on a pull request without merging it, by a principal or by Origin. A pull request that auto-merge merges delivers `pull_request.merged` instead. In [preview](#preview). |
| `pull_request.label.added` | A label is assigned to a pull request. |
| `pull_request.label.removed` | A label is unassigned from a pull request, including when the label definition is deleted. |
| `pull_request.comment.created` | A visible pull request comment is created. |
| `pull_request.comment.reaction.added` | A reaction is placed on a pull request comment. Delivery is at least once, so re-placing a reaction the reactor already holds can deliver the event again. |
| `pull_request.comment.reaction.removed` | A reaction is removed from a pull request comment. Removing a reaction the reactor does not hold delivers nothing. |
| `pull_request.review.submitted` | A review is submitted with any verdict. |
| `pull_request.review.dismissed` | A submitted review is dismissed, explicitly or by being superseded. |
| `pull_request.reviewer.added` | A reviewer is requested. |
| `pull_request.reviewer.removed` | A reviewer is removed. |
| `pull_request.reviewer.rerequested` | A reviewer is requested again. |
| `repository.check_run.created` | A check run is created. |
| `repository.check_run.updated` | A check run is updated without completing: a post that Origin applies leaves it `queued`, `in_progress`, or `failing`, including one that reopens a completed run. |
| `repository.check_run.completed` | A check run completes. |
| `repository.check_run.rerequested` | A completed check run is re-requested. Delivered only to the app that owns the run. |
| `repository.check_run.annotations.created` | Annotations are added to a check run with [Create Check Run Annotations](#create-check-run-annotations). Each request delivers one event. |
| `installation.created` | The app is installed. |
| `installation.updated` | Scopes, repository selection, or the owner namespace slug change. |
| `installation.suspended` | The installation is suspended. |
| `installation.unsuspended` | A suspended installation is restored. |
| `installation.deleted` | The app is uninstalled. |

Every event's payload shape is documented field by field in [Event payloads](#event-payloads).

The five `installation.*` events go to the app itself rather than to a repository subscription. Origin always sends them, so they do not appear in the app's selectable event list. Every other event in this table is a repository-scoped subscription.

A new app subscribes to none of the repository-scoped events. Select the ones you need in the app's settings, or set them with the `events` field of [Create App](#create-app) or [Update App](#update-app). Origin delivers an event only to apps subscribed to it, with a webhook URL set, whose installation covers the repository and holds the scope the event requires. Otherwise there's no delivery and no error: nothing is sent, and nothing appears in [List Webhook Deliveries](#list-webhook-deliveries).

Origin does not deliver `repository.pushed` for a repository it mirrors from GitHub. GitHub owns those pushes and sends its own push webhooks, so an Origin delivery would duplicate them. GitHub also owns such a repository's labels, so Origin doesn't deliver `repository.label.created`, `repository.label.updated`, or `repository.label.deleted` for it either. Pushes and label changes in native Origin repositories are delivered as usual, and the mirror state does not affect any other event. `repository.deleted` is delivered for a repository mirrored from GitHub: stopping the sync deletes the Grok Build-side repository only, and GitHub sends nothing for it. A repository mirrored from GitHub can't be renamed on Origin, so it never delivers `repository.renamed`.

### Event payloads

Each event's [envelope](#delivery-envelope) carries the event's payload object in `payload`. Events that share a shape share a payload family; each family below documents the events that deliver it, its fields, and a sample payload, generated from the [OpenAPI specification](/build/agents-window/api/origin/openapi.yaml). In the spec, each payload schema's `x-origin-webhook-events` extension lists the events that deliver it.

### Repository created

`repository.created`

#### Payload fields

`repository` object

The created repository.

`repository.id` string

`repository.name` string Required

The repo name, unique to its owner. Required on create.

`repository.fullName` string

"\{owner.login}/\{name}". Derived.

`repository.owner` object

The owning entity. Determined by the parent on create; not settable directly.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`repository.defaultBranch` string

Default branch name. Always set on responses. On create, omitting this field or leaving it empty defaults to "main".

`repository.createdAt` string

RFC 3339 timestamp.

`repository.updatedAt` string

RFC 3339 timestamp.

`repository.pushedAt` string

Most-recent-push timestamp on any branch; absent until the first push. RFC 3339 timestamp.

`repository.cloneUrl` string

HTTPS URL for cloning the repository.

`repository.mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`repository.mirror.source` string

One of `github`.

`repository.mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`repository.mirror.status` string

Effective direction during a transition, until cutover completes. One of `inbound`.

`repository.visibility` string

Repository visibility, `internal` or `private`. One of `internal`, `private`.

`repository.allowMergeCommit` boolean

Whether pull requests may land as merge commits.

`repository.allowSquashMerge` boolean

Whether pull requests may land as squash merges.

`repository.deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`repository.webUrl` string

Web URL for this repository on Grok Build.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "fullName": "acme/rocket",
    "webUrl": "https://cursor.com/codebase/acme/rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "defaultBranch": "main",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-01T09:30:00Z",
    "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git"
  }
}
```

### Repository deleted

`repository.deleted`

#### Payload fields

`repository` object

The repository that was deleted. A reference only: the repository no longer resolves through the API once deleted.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`deletedAt` string

When the repository was deleted. RFC 3339 timestamp.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "deletedAt": "2026-08-03T08:15:00Z"
}
```

### Repository push

`repository.pushed`

One atomic push, which may update several refs. There is no commits array; each ref update carries best-effort tip metadata only.

#### Payload fields

`repository` object

The repository the push targeted.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`refUpdates` array

Refs included from this push, capped at 100.

`refUpdates[].ref` string

The full git ref that was pushed. Example: `refs/heads/main` or `refs/tags/v3.14.1`.

`refUpdates[].before` string

The SHA of the most recent commit on `ref` before the push. All-zero (`0000000000000000000000000000000000000000`) when the ref was newly created.

`refUpdates[].after` string

The SHA of the most recent commit on `ref` after the push. All-zero (`0000000000000000000000000000000000000000`) when the ref was deleted.

`refUpdates[].created` boolean

Whether this push created the ref.

`refUpdates[].deleted` boolean

Whether this push deleted the ref.

`refUpdates[].forced` boolean

Whether this push rewrote history: a non-fast-forward update of an existing ref (the new tip is not a descendant of the old tip). False for ref creates, deletes, fast-forward updates, and pushes observed before Origin tracked force-push status.

`refUpdates[].headCommit` object

Best-effort metadata for the commit at the peeled new tip. Unset for deletions, non-commit refs, historical pushes, and extraction failures.

`refUpdates[].headCommit.sha` string

`refUpdates[].headCommit.author` object

Git identity and timestamp for a commit's author or committer. This is the identity recorded in the commit object, not a linked user account.

`refUpdates[].headCommit.author.name` string

`refUpdates[].headCommit.author.email` string

`refUpdates[].headCommit.author.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`refUpdates[].headCommit.committer` object

Git identity and timestamp for a commit's author or committer. This is the identity recorded in the commit object, not a linked user account.

`refUpdates[].headCommit.committer.name` string

`refUpdates[].headCommit.committer.email` string

`refUpdates[].headCommit.committer.date` string

ISO-8601 timestamp preserving the git signature's original timezone offset (e.g. "2014-11-07T22:01:45+01:00").

`refUpdates[].headCommit.message` string

`pushedAt` string

When Origin observed the push. RFC 3339 timestamp.

`pusher` object

The principal that performed the push, as verified by Origin. Absent when Origin itself performed the push, such as the merge push that advances the base ref when a pull request merges, and when Origin could not resolve the pusher when the event was recorded, such as a user whose account no longer exists. An app that has since been deleted is sent with its `id` only.

`pusher.user` object

`pusher.user.id` string

`pusher.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`pusher.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`pusher.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`pusher.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`pusher.user.performedVia.app` object

The app that acted on the user's behalf.

`pusher.user.performedVia.app.id` string

`pusher.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pusher.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`pusher.user.performedVia.serviceAccount.id` string

`pusher.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pusher.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`pusher.app` object

`pusher.app.id` string

`pusher.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pusher.serviceAccount` object

`pusher.serviceAccount.id` string

`pusher.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pusher.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`refUpdatesCount` integer

Number of ref updates in the atomic push. ref\_updates may be shorter when the producer capped the list.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "refUpdates": [
    {
      "ref": "refs/heads/add-telemetry",
      "before": "5c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a2b1c0d",
      "after": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "created": false,
      "deleted": false,
      "forced": false,
      "headCommit": {
        "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "author": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "committer": {
          "name": "Jane Doe",
          "email": "jane@acme.dev",
          "date": "2026-08-01T09:30:00Z"
        },
        "message": "Add launch telemetry"
      }
    }
  ],
  "pushedAt": "2026-08-02T14:45:00Z",
  "pusher": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "refUpdatesCount": 1
}
```

### Repository metadata updated

`repository.metadata.updated`

Carries the full repository snapshot with no delta and no updating actor. Compare successive snapshots or refetch the repository to see what changed.

#### Payload fields

`repository` object

The full repository snapshot after the update.

`repository.id` string

`repository.name` string Required

The repo name, unique to its owner. Required on create.

`repository.fullName` string

"\{owner.login}/\{name}". Derived.

`repository.owner` object

The owning entity. Determined by the parent on create; not settable directly.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`repository.defaultBranch` string

Default branch name. Always set on responses. On create, omitting this field or leaving it empty defaults to "main".

`repository.createdAt` string

RFC 3339 timestamp.

`repository.updatedAt` string

RFC 3339 timestamp.

`repository.pushedAt` string

Most-recent-push timestamp on any branch; absent until the first push. RFC 3339 timestamp.

`repository.cloneUrl` string

HTTPS URL for cloning the repository.

`repository.mirror` object

Mirror metadata. Absent for a native repository and before a mirror's initial sync is ready.

`repository.mirror.source` string

One of `github`.

`repository.mirror.sourceId` string

Opaque repository identifier assigned by the source: the repository's global node ID. For a repository on the source's public cloud it uses the next ID format, which starts with `R_`, although a mirror not yet converted can still carry the legacy format, which starts with `MDEw`. Both formats encode the same numeric repository ID, so compare that number rather than the strings.

`repository.mirror.status` string

Effective direction during a transition, until cutover completes. One of `inbound`.

`repository.visibility` string

Repository visibility, `internal` or `private`. One of `internal`, `private`.

`repository.allowMergeCommit` boolean

Whether pull requests may land as merge commits.

`repository.allowSquashMerge` boolean

Whether pull requests may land as squash merges.

`repository.deleteBranchOnMerge` boolean

Whether the head branch is deleted automatically on merge.

`repository.webUrl` string

Web URL for this repository on Grok Build.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "fullName": "acme/rocket",
    "webUrl": "https://cursor.com/codebase/acme/rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "defaultBranch": "release",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-03T08:15:00Z",
    "cloneUrl": "https://origin.cursor.com/git/acme/rocket.git",
    "pushedAt": "2026-08-02T14:45:00Z"
  }
}
```

### Repository renamed

`repository.renamed`

A repository's name changed within its owner namespace. The previous name keeps resolving to this repository for git and API requests, and web links to it redirect to the new name. No other repository can take the previous name; this repository can rename back to it.

#### Payload fields

`repository` object

The repository after the rename. Key stored state on `id`: it is the only identifier a rename does not change.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`previousName` string

The name the repository had before the rename. The owner is unchanged.

`actor` object

The principal that renamed the repository, when known.

`actor.user` object

`actor.user.id` string

`actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`actor.user.performedVia.app` object

The app that acted on the user's behalf.

`actor.user.performedVia.app.id` string

`actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`actor.user.performedVia.serviceAccount.id` string

`actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`actor.app` object

`actor.app.id` string

`actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

`actor.serviceAccount.id` string

`actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`renamedAt` string

When the rename committed. RFC 3339 timestamp.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "launchpad",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "previousName": "rocket",
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "renamedAt": "2026-08-02T14:05:00Z"
}
```

### Repository transferred

`repository.transferred`

A repository moved to another owner namespace. Requests that name the previous owner and name keep reaching this repository for as long as the previous name stays reserved for it.

#### Payload fields

`repository` object

The repository after the move. Key stored state on `id`: it is the only identifier a move does not change.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`previousOwner` object

The namespace the repository left.

`previousOwner.slug` string

Unique URL-friendly name of the owner.

`previousOwner.id` string

Unique ID of the owner namespace.

`previousOwner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`previousName` string

The repository's name under `previous_owner`. Differs from `repository.name` when the move also renamed the repository.

`actor` object

The principal that moved the repository, when known.

`actor.user` object

`actor.user.id` string

`actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`actor.user.performedVia.app` object

The app that acted on the user's behalf.

`actor.user.performedVia.app.id` string

`actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`actor.user.performedVia.serviceAccount.id` string

`actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`actor.app` object

`actor.app.id` string

`actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

`actor.serviceAccount.id` string

`actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`transferredAt` string

When the move committed. RFC 3339 timestamp.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "launchpad",
    "owner": {
      "slug": "orbit",
      "id": "ns_01k2ja2000e0080000000000p5",
      "type": "team"
    }
  },
  "previousOwner": {
    "slug": "acme",
    "id": "ns_01k2ja2000e0080000000000p3",
    "type": "team"
  },
  "previousName": "launchpad",
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "transferredAt": "2026-08-02T14:05:00Z"
}
```

### Repository label events

`repository.label.created`
`repository.label.deleted`

A repository label definition was created or deleted. Assignments to pull requests arrive as `pull_request.label.added` and `.removed`.

#### Payload fields

`label` object

The label as created, or as it was when deleted.

`label.id` string

`label.name` string

`label.color` string

Six-character hex color without a leading `#`.

`label.description` string

`repository` object

The repository the label belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`actor` object

The principal that created or deleted the label, when known.

`actor.user` object

`actor.user.id` string

`actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`actor.user.performedVia.app` object

The app that acted on the user's behalf.

`actor.user.performedVia.app.id` string

`actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`actor.user.performedVia.serviceAccount.id` string

`actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`actor.app` object

`actor.app.id` string

`actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

`actor.serviceAccount.id` string

`actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "label": {
    "id": "lbl_01k2ja2000e0080000000000m1",
    "name": "bug",
    "color": "d73a4a",
    "description": "Something isn't working"
  },
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  }
}
```

### Repository label updated

`repository.label.updated`

A repository label definition was updated.

#### Payload fields

`label` object

The label after the update.

`label.id` string

`label.name` string

`label.color` string

Six-character hex color without a leading `#`.

`label.description` string

`repository` object

The repository the label belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`actor` object

The principal that updated the label, when known.

`actor.user` object

`actor.user.id` string

`actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`actor.user.performedVia.app` object

The app that acted on the user's behalf.

`actor.user.performedVia.app.id` string

`actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`actor.user.performedVia.serviceAccount.id` string

`actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`actor.app` object

`actor.app.id` string

`actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

`actor.serviceAccount.id` string

`actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`previousLabel` object

The label as it was before the update, when known. Compare it with `label` to see which fields changed, such as the previous name after a rename.

`previousLabel.id` string

`previousLabel.name` string

`previousLabel.color` string

Six-character hex color without a leading `#`.

`previousLabel.description` string

**Sample `event.payload`:**

```json
{
  "label": {
    "id": "lbl_01k2ja2000e0080000000000m1",
    "name": "bug",
    "color": "d73a4a",
    "description": "Something isn't working"
  },
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "previousLabel": {
    "id": "lbl_01k2ja2000e0080000000000m1",
    "name": "defect",
    "color": "ee0701",
    "description": "Something isn't working"
  }
}
```

### Pull request events

`pull_request.created`
`pull_request.published`
`pull_request.unpublished`
`pull_request.reopened`
`pull_request.closed`
`pull_request.merged`
`pull_request.metadata.updated`
`pull_request.head_ref.pushed`
`pull_request.base_ref.updated`
`pull_request.stack_parent.updated`

A pull request lifecycle change. The lifecycle action is the envelope's `event.type`; there is no separate action field. `pull_request.base_ref.updated` is delivered when the pull request is retargeted onto a different base branch, not when its base branch advances.

#### Payload fields

`pullRequest` object

The pull request snapshot. Assigned labels are omitted; read them with `GetPullRequest`.

`pullRequest.id` string

Stable Origin pull request identifier.

`pullRequest.number` string

Pull request number within its repository.

`pullRequest.state` string

"open" or "closed". A draft is "open"; merged and closed pull requests are both "closed".

`pullRequest.draft` boolean

Whether the pull request is still a draft.

`pullRequest.merged` boolean

Whether the pull request has been merged.

`pullRequest.title` string

Pull request title.

`pullRequest.body` string

Pull request description.

`pullRequest.head` object

The source side of the pull request - what is being merged in.

`pullRequest.head.ref` string

The ref this side points at, as Origin records it.

`pullRequest.head.sha` string

Tip commit SHA of this side at the change's latest version. For `base` this is the version's `base_sha`, which can lag the branch's current tip (see `PullRequestVersion`).

`pullRequest.base` object

The target side of the pull request—what it merges into.

`pullRequest.base.ref` string

The ref this side points at, as Origin records it.

`pullRequest.base.sha` string

Tip commit SHA of this side at the change's latest version. For `base` this is the version's `base_sha`, which can lag the branch's current tip (see `PullRequestVersion`).

`pullRequest.author` object

The principal that opened the pull request.

`pullRequest.author.user` object

`pullRequest.author.user.id` string

`pullRequest.author.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`pullRequest.author.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`pullRequest.author.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`pullRequest.author.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`pullRequest.author.user.performedVia.app` object

The app that acted on the user's behalf.

`pullRequest.author.user.performedVia.app.id` string

`pullRequest.author.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pullRequest.author.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`pullRequest.author.user.performedVia.serviceAccount.id` string

`pullRequest.author.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pullRequest.author.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`pullRequest.author.app` object

`pullRequest.author.app.id` string

`pullRequest.author.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pullRequest.author.serviceAccount` object

`pullRequest.author.serviceAccount.id` string

`pullRequest.author.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pullRequest.author.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`pullRequest.createdAt` string

When the pull request was opened. RFC 3339 timestamp.

`pullRequest.updatedAt` string

When the pull request was last updated. RFC 3339 timestamp.

`pullRequest.closedAt` string

When the pull request was closed or merged; unset while open. RFC 3339 timestamp.

`pullRequest.mergedAt` string

When the pull request was merged; unset unless merged. RFC 3339 timestamp.

`pullRequest.mergeCommitSha` string

SHA of the commit the merge wrote to the base branch; set once merged, unset before. The pre-merge preview is the `pull/\<number>/merge` ref (see GetGitRef), a different commit.

`pullRequest.additions` integer

Lines added by the pull request's latest version.

`pullRequest.deletions` integer

Lines deleted by the pull request's latest version.

`pullRequest.changedFiles` integer

Files changed by the pull request's latest version.

`pullRequest.stack` object

Stack membership. Unset when the pull request is not part of a stack.

`pullRequest.stack.id` string

Stable stack identifier. Pass it as `stack_id` to `ListPullRequests` to list the stack's members.

`pullRequest.stack.parentPullRequest` object

The pull request this one is stacked on. Unset for the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`pullRequest.stack.parentPullRequest.id` string

Immutable Origin change id.

`pullRequest.stack.parentPullRequest.number` string

`pullRequest.stack.parentPullRequest.repository` object

Repository reference for this pull request.

`pullRequest.stack.parentPullRequest.repository.id` string

`pullRequest.stack.parentPullRequest.repository.name` string

`pullRequest.stack.parentPullRequest.repository.owner` object

The owner of a repo.

`pullRequest.stack.parentPullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.stack.parentPullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.stack.parentPullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`pullRequest.webUrl` string

Web URL for this pull request on Grok Build.

`pullRequest.version` object

The pull request's latest version.

`pullRequest.version.number` string

Monotonic version number within the change (1-based).

`pullRequest.version.headSha` string

Head commit SHA for this version.

`pullRequest.version.baseSha` string

Base commit SHA this version is diffed against: the base branch tip as resolved when the version was recorded. It can lag the branch's current tip until the next head push or retarget.

`pullRequest.version.createdAt` string

When this version was created. RFC 3339 timestamp.

`pullRequest.version.potentialMergeCommit` object

Origin's test merge of this version and how far its preparation got (`state`). Computed for this version: the commit's second parent is `head_sha`; its first parent is the test merge's `base_sha`, the base branch tip at preparation, which can be newer than this version's `base_sha`. The `pull/\<number>/merge` ref points only at the latest version's commit; older commits stay readable by SHA through the API (`GetCommit`), though not fetchable by SHA over git. Distinct from `PullRequest.merge_commit_sha`, which is set only once merged. Always present on `PullRequest.version` and `PullRequestWebhook.version`; read `state` rather than testing for `sha`.

`pullRequest.version.potentialMergeCommit.state` string

How far the preparation of this version got; a new version starts as `unknown` until its own preparation lands. Unrecognized values must be treated as `unknown`. One of `unknown`, `prepared`, `merge_conflict`.

`pullRequest.version.potentialMergeCommit.sha` string

Set only when `state` is `prepared`: the two-parent test-merge commit, second parent the version's `head_sha`, first parent `base_sha`; the tip of `pull/\<number>/merge` while this version is the latest; readable by SHA afterwards.

`pullRequest.version.potentialMergeCommit.baseSha` string

Set whenever the state was computed (`prepared` or `merge_conflict`): the base branch tip the merge was attempted against at preparation time; can be newer than the version's `base_sha`, not refreshed when the base merely advances; re-prepared on reopen. May be absent on a `merge_conflict` recorded before this field carried it.

`repository` object

The repository the pull request belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`previousBase` object

Set on `pull_request.base_ref.updated`: the base ref and base `sha` the pull request had before it was retargeted.

`previousBase.ref` string

The ref this side points at, as Origin records it.

`previousBase.sha` string

Tip commit SHA of this side at the change's latest version. For `base` this is the version's `base_sha`, which can lag the branch's current tip (see `PullRequestVersion`).

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "state": "open",
    "draft": false,
    "merged": false,
    "title": "Add launch telemetry",
    "body": "Adds structured launch telemetry to the ignition path.",
    "head": {
      "ref": "add-telemetry",
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    },
    "base": {
      "ref": "add-telemetry-schema",
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "additions": 128,
    "deletions": 46,
    "changedFiles": 5,
    "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
    "stack": {
      "id": "stk_01k2ja2000e0080000000000s1",
      "parentPullRequest": {
        "id": "pr_01k2ja2000e0080000000000d3",
        "number": "16",
        "repository": {
          "id": "repo_01k2ja2000e0080000000000q4",
          "name": "rocket",
          "owner": {
            "slug": "acme",
            "id": "ns_01k2ja2000e0080000000000p3",
            "type": "team"
          }
        }
      }
    },
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
      "createdAt": "2026-08-01T09:30:00Z"
    }
  },
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  }
}
```

### Pull request commandeered

`pull_request.commandeered`

Authorship transfer. The snapshot author is the new author.

#### Payload fields

`pullRequest` object

Post-swap pull request. Assigned labels are omitted.

`pullRequest.id` string

Stable Origin pull request identifier.

`pullRequest.number` string

Pull request number within its repository.

`pullRequest.state` string

"open" or "closed". A draft is "open"; merged and closed pull requests are both "closed".

`pullRequest.draft` boolean

Whether the pull request is still a draft.

`pullRequest.merged` boolean

Whether the pull request has been merged.

`pullRequest.title` string

Pull request title.

`pullRequest.body` string

Pull request description.

`pullRequest.head` object

The source side of the pull request - what is being merged in.

`pullRequest.head.ref` string

The ref this side points at, as Origin records it.

`pullRequest.head.sha` string

Tip commit SHA of this side at the change's latest version. For `base` this is the version's `base_sha`, which can lag the branch's current tip (see `PullRequestVersion`).

`pullRequest.base` object

The target side of the pull request—what it merges into.

`pullRequest.base.ref` string

The ref this side points at, as Origin records it.

`pullRequest.base.sha` string

Tip commit SHA of this side at the change's latest version. For `base` this is the version's `base_sha`, which can lag the branch's current tip (see `PullRequestVersion`).

`pullRequest.author` object

The principal that opened the pull request.

`pullRequest.author.user` object

`pullRequest.author.user.id` string

`pullRequest.author.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`pullRequest.author.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`pullRequest.author.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`pullRequest.author.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`pullRequest.author.user.performedVia.app` object

The app that acted on the user's behalf.

`pullRequest.author.user.performedVia.app.id` string

`pullRequest.author.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pullRequest.author.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`pullRequest.author.user.performedVia.serviceAccount.id` string

`pullRequest.author.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pullRequest.author.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`pullRequest.author.app` object

`pullRequest.author.app.id` string

`pullRequest.author.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`pullRequest.author.serviceAccount` object

`pullRequest.author.serviceAccount.id` string

`pullRequest.author.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`pullRequest.author.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`pullRequest.createdAt` string

When the pull request was opened. RFC 3339 timestamp.

`pullRequest.updatedAt` string

When the pull request was last updated. RFC 3339 timestamp.

`pullRequest.closedAt` string

When the pull request was closed or merged; unset while open. RFC 3339 timestamp.

`pullRequest.mergedAt` string

When the pull request was merged; unset unless merged. RFC 3339 timestamp.

`pullRequest.mergeCommitSha` string

SHA of the commit the merge wrote to the base branch; set once merged, unset before. The pre-merge preview is the `pull/\<number>/merge` ref (see GetGitRef), a different commit.

`pullRequest.additions` integer

Lines added by the pull request's latest version.

`pullRequest.deletions` integer

Lines deleted by the pull request's latest version.

`pullRequest.changedFiles` integer

Files changed by the pull request's latest version.

`pullRequest.stack` object

Stack membership. Unset when the pull request is not part of a stack.

`pullRequest.stack.id` string

Stable stack identifier. Pass it as `stack_id` to `ListPullRequests` to list the stack's members.

`pullRequest.stack.parentPullRequest` object

The pull request this one is stacked on. Unset for the root of the stack. A merged parent stays referenced until the child is retargeted or re-parented.

`pullRequest.stack.parentPullRequest.id` string

Immutable Origin change id.

`pullRequest.stack.parentPullRequest.number` string

`pullRequest.stack.parentPullRequest.repository` object

Repository reference for this pull request.

`pullRequest.stack.parentPullRequest.repository.id` string

`pullRequest.stack.parentPullRequest.repository.name` string

`pullRequest.stack.parentPullRequest.repository.owner` object

The owner of a repo.

`pullRequest.stack.parentPullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.stack.parentPullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.stack.parentPullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`pullRequest.webUrl` string

Web URL for this pull request on Grok Build.

`pullRequest.version` object

The pull request's latest version.

`pullRequest.version.number` string

Monotonic version number within the change (1-based).

`pullRequest.version.headSha` string

Head commit SHA for this version.

`pullRequest.version.baseSha` string

Base commit SHA this version is diffed against: the base branch tip as resolved when the version was recorded. It can lag the branch's current tip until the next head push or retarget.

`pullRequest.version.createdAt` string

When this version was created. RFC 3339 timestamp.

`pullRequest.version.potentialMergeCommit` object

Origin's test merge of this version and how far its preparation got (`state`). Computed for this version: the commit's second parent is `head_sha`; its first parent is the test merge's `base_sha`, the base branch tip at preparation, which can be newer than this version's `base_sha`. The `pull/\<number>/merge` ref points only at the latest version's commit; older commits stay readable by SHA through the API (`GetCommit`), though not fetchable by SHA over git. Distinct from `PullRequest.merge_commit_sha`, which is set only once merged. Always present on `PullRequest.version` and `PullRequestWebhook.version`; read `state` rather than testing for `sha`.

`pullRequest.version.potentialMergeCommit.state` string

How far the preparation of this version got; a new version starts as `unknown` until its own preparation lands. Unrecognized values must be treated as `unknown`. One of `unknown`, `prepared`, `merge_conflict`.

`pullRequest.version.potentialMergeCommit.sha` string

Set only when `state` is `prepared`: the two-parent test-merge commit, second parent the version's `head_sha`, first parent `base_sha`; the tip of `pull/\<number>/merge` while this version is the latest; readable by SHA afterwards.

`pullRequest.version.potentialMergeCommit.baseSha` string

Set whenever the state was computed (`prepared` or `merge_conflict`): the base branch tip the merge was attempted against at preparation time; can be newer than the version's `base_sha`, not refreshed when the base merely advances; re-prepared on reopen. May be absent on a `merge_conflict` recorded before this field carried it.

`repository` object

The repository the pull request belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`previousAuthor` object

The author the pull request was taken from.

`previousAuthor.user` object

`previousAuthor.user.id` string

`previousAuthor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`previousAuthor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`previousAuthor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`previousAuthor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`previousAuthor.user.performedVia.app` object

The app that acted on the user's behalf.

`previousAuthor.user.performedVia.app.id` string

`previousAuthor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`previousAuthor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`previousAuthor.user.performedVia.serviceAccount.id` string

`previousAuthor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`previousAuthor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`previousAuthor.app` object

`previousAuthor.app.id` string

`previousAuthor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`previousAuthor.serviceAccount` object

`previousAuthor.serviceAccount.id` string

`previousAuthor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`previousAuthor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "state": "open",
    "draft": false,
    "merged": false,
    "title": "Add launch telemetry",
    "body": "Adds structured launch telemetry to the ignition path.",
    "head": {
      "ref": "add-telemetry",
      "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4"
    },
    "base": {
      "ref": "add-telemetry-schema",
      "sha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    },
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "additions": 128,
    "deletions": 46,
    "changedFiles": 5,
    "webUrl": "https://cursor.com/codebase/acme/rocket/pull/17",
    "stack": {
      "id": "stk_01k2ja2000e0080000000000s1",
      "parentPullRequest": {
        "id": "pr_01k2ja2000e0080000000000d3",
        "number": "16",
        "repository": {
          "id": "repo_01k2ja2000e0080000000000q4",
          "name": "rocket",
          "owner": {
            "slug": "acme",
            "id": "ns_01k2ja2000e0080000000000p3",
            "type": "team"
          }
        }
      }
    },
    "version": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8",
      "createdAt": "2026-08-01T09:30:00Z"
    }
  },
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "previousAuthor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c2",
      "email": "alex@acme.dev"
    }
  }
}
```

### Pull request auto merge enabled

`pull_request.merge_when_ready.enabled`

Auto-merge ("merge when ready") armed on a pull request. The merge itself is `pull_request.merged`, and processing retries never emit; turning it off is `pull_request.merge_when_ready.disabled`.

#### Payload fields

`pullRequest` object

The pull request auto-merge was armed on.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`autoMerge` object

The auto-merge that was armed: who enabled it, when, and with which merge method and commit text.

`autoMerge.enabledBy` object

The principal that enabled auto-merge.

`autoMerge.enabledBy.user` object

`autoMerge.enabledBy.user.id` string

`autoMerge.enabledBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`autoMerge.enabledBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`autoMerge.enabledBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`autoMerge.enabledBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`autoMerge.enabledBy.user.performedVia.app` object

The app that acted on the user's behalf.

`autoMerge.enabledBy.user.performedVia.app.id` string

`autoMerge.enabledBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`autoMerge.enabledBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`autoMerge.enabledBy.user.performedVia.serviceAccount.id` string

`autoMerge.enabledBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`autoMerge.enabledBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`autoMerge.enabledBy.app` object

`autoMerge.enabledBy.app.id` string

`autoMerge.enabledBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`autoMerge.enabledBy.serviceAccount` object

`autoMerge.enabledBy.serviceAccount.id` string

`autoMerge.enabledBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`autoMerge.enabledBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`autoMerge.enabledAt` string

When auto-merge was enabled. RFC 3339 timestamp.

`autoMerge.mergeMethod` string

The merge method Origin lands with, as far as auto-merge decides it: the one chosen when auto-merge was enabled, otherwise the repository's default method (a merge commit when allowed, otherwise squash). Branch rules still apply when it lands: a base branch that requires linear history lands the repository default as a squash instead. Omitted only when the repository allows no merge method. One of `merge`, `squash`.

`autoMerge.commitTitle` string

Commit title chosen when auto-merge was enabled. Omitted when none was given: Origin then composes the merge commit message when it lands. It applies only when the pull request lands on its own; a stack prefix landing as one commit keeps the composed message.

`autoMerge.commitMessage` string

Commit message body chosen when auto-merge was enabled, under the same rules as the commit title.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "autoMerge": {
    "enabledBy": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "enabledAt": "2026-08-02T14:45:00Z",
    "mergeMethod": "squash"
  }
}
```

### Pull request auto merge disabled

`pull_request.merge_when_ready.disabled`

Auto-merge ("merge when ready") cleared from a pull request without landing it. A pull request that auto-merge landed emits `pull_request.merged` instead.

#### Payload fields

`pullRequest` object

The pull request auto-merge was cleared from.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`disabledReason` string

Why auto-merge was turned off, as recorded on the pull request. Unset only for a disable recorded before the reason was. New reasons are added over time; decode with unknown values tolerated. One of `manual`, `merge_failed`, `pull_request_closed`, `expired`, `repository_deleted`, `enabler_lost_access`, `head_moved`.

`disabledBy` object

The principal that turned auto-merge off, as recorded on the pull request. Set only when a principal did it (reason `manual`); automatic disables carry none.

`disabledBy.user` object

`disabledBy.user.id` string

`disabledBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`disabledBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`disabledBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`disabledBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`disabledBy.user.performedVia.app` object

The app that acted on the user's behalf.

`disabledBy.user.performedVia.app.id` string

`disabledBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`disabledBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`disabledBy.user.performedVia.serviceAccount.id` string

`disabledBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`disabledBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`disabledBy.app` object

`disabledBy.app.id` string

`disabledBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`disabledBy.serviceAccount` object

`disabledBy.serviceAccount.id` string

`disabledBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`disabledBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "disabledReason": "manual",
  "disabledBy": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  }
}
```

### Pull request label events

`pull_request.label.added`
`pull_request.label.removed`

A change to the pull request's assigned labels. Read the current set with `ListPullRequestLabels`.

#### Payload fields

`pullRequest` object

The pull request whose assigned labels changed.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`label` object

The label the event is about.

`label.id` string

`label.name` string

`label.color` string

Six-character hex color without a leading `#`.

`label.description` string

`actor` object

The principal that assigned or removed the label, when known.

`actor.user` object

`actor.user.id` string

`actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`actor.user.performedVia.app` object

The app that acted on the user's behalf.

`actor.user.performedVia.app.id` string

`actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`actor.user.performedVia.serviceAccount.id` string

`actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`actor.app` object

`actor.app.id` string

`actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`actor.serviceAccount` object

`actor.serviceAccount.id` string

`actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "label": {
    "id": "lbl_01k2ja2000e0080000000000m1",
    "name": "bug",
    "color": "d73a4a",
    "description": "Something isn't working"
  },
  "actor": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  }
}
```

### Pull request comment

`pull_request.comment.created`

A comment created on a pull request. Comments filed with a review are delivered when the review submits, one event per comment.

#### Payload fields

`pullRequest` object

The pull request the comment was filed on.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`comment` object

The created comment. A comment that opened its thread carries the thread's diff anchor inline; a reply carries only `comment.thread.id`. Thread resolution state is not part of the event; read it with `GetPullRequestComment`.

`comment.id` string

`comment.thread` object

The thread this comment belongs to, including its diff anchor and resolution state.

`comment.thread.id` string

`comment.thread.version` object

The pull request version the thread was filed against, including its head and base SHAs (see `PullRequestReview.pull_request_version`).

`comment.thread.version.number` string

Monotonic version number within the pull request (1-based).

`comment.thread.version.headSha` string

Head commit SHA of this version.

`comment.thread.version.baseSha` string

Base commit SHA this version is diffed against.

`comment.thread.path` string

File path of the thread's diff anchor. Empty for general-discussion threads.

`comment.thread.side` string

Diff side of the anchor. Unset for general-discussion threads. One of `left`, `right`.

`comment.thread.startLine` integer

First line of the anchored range in the `side` version of the file. 0 for file-level and general-discussion threads, and for a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`comment.thread.endLine` integer

Inclusive last line of the anchored range. 0 when the anchor is a single line or has no line range, including a line-anchored thread whose lines Origin has recorded as belonging to a commit outside `version`'s diff.

`comment.thread.resolvedAt` string

When the thread was resolved. Unset while the thread is open. RFC 3339 timestamp.

`comment.thread.createdAt` string

RFC 3339 timestamp.

`comment.thread.updatedAt` string

RFC 3339 timestamp.

`comment.body` string

`comment.author` object

A user, app, or service account that performed an externally visible action. Absent when the user or service account no longer exists. May carry only `id`, as for an app that no longer exists.

`comment.author.user` object

`comment.author.user.id` string

`comment.author.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`comment.author.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`comment.author.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`comment.author.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`comment.author.user.performedVia.app` object

The app that acted on the user's behalf.

`comment.author.user.performedVia.app.id` string

`comment.author.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`comment.author.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`comment.author.user.performedVia.serviceAccount.id` string

`comment.author.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`comment.author.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`comment.author.app` object

`comment.author.app.id` string

`comment.author.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`comment.author.serviceAccount` object

`comment.author.serviceAccount.id` string

`comment.author.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`comment.author.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`comment.createdAt` string

RFC 3339 timestamp.

`comment.updatedAt` string

RFC 3339 timestamp.

`comment.reactions` array

Every reaction on the comment, oldest first. A newly created comment has none. A reaction whose reactor's account was deleted has no `reactor`.

`comment.reactions[].content` string

The reaction's name, for the eight emoji that have one. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction. One of `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, `eyes`.

`comment.reactions[].reactor` object

The principal that placed the reaction. Only the reactor can remove it, so this is the acting principal on both the added and removed events.

`comment.reactions[].reactor.user` object

`comment.reactions[].reactor.user.id` string

`comment.reactions[].reactor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`comment.reactions[].reactor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`comment.reactions[].reactor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`comment.reactions[].reactor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`comment.reactions[].reactor.user.performedVia.app` object

The app that acted on the user's behalf.

`comment.reactions[].reactor.user.performedVia.app.id` string

`comment.reactions[].reactor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`comment.reactions[].reactor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`comment.reactions[].reactor.user.performedVia.serviceAccount.id` string

`comment.reactions[].reactor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`comment.reactions[].reactor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`comment.reactions[].reactor.app` object

`comment.reactions[].reactor.app.id` string

`comment.reactions[].reactor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`comment.reactions[].reactor.serviceAccount` object

`comment.reactions[].reactor.serviceAccount.id` string

`comment.reactions[].reactor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`comment.reactions[].reactor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`comment.reactions[].emoji` string

The emoji, such as `✅`, exactly as it was placed.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "comment": {
    "id": "cmt_01k2ja2000e0080000000000e5",
    "thread": {
      "id": "cth_01k2ja2000e0080000000000s6",
      "version": {
        "number": "3",
        "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
        "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
      },
      "path": "src/telemetry/retry.ts",
      "side": "right",
      "startLine": 42,
      "endLine": 45,
      "createdAt": "2026-08-01T09:30:00Z",
      "updatedAt": "2026-08-02T14:45:00Z"
    },
    "body": "Should the retry budget be configurable?",
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "reactions": []
  }
}
```

### Pull request comment reaction events

`pull_request.comment.reaction.added`
`pull_request.comment.reaction.removed`

A reaction added to or removed from a pull request comment. The envelope's `event.type` carries the action. Only a change is delivered: placing a reaction the reactor already holds on the comment, or removing one the reactor does not hold, delivers nothing.

#### Payload fields

`pullRequest` object

The pull request the comment was filed on.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`comment` object

The comment the reaction is on.

`comment.id` string

`comment.thread` object

The thread the comment belongs to.

`comment.thread.id` string

`reaction` object

The reaction that was added or removed.

`reaction.content` string

The reaction's name, for the eight emoji that have one. Any other emoji carries `CONTENT_UNSPECIFIED`; read `emoji` for every reaction. One of `thumbs_up`, `thumbs_down`, `laugh`, `hooray`, `confused`, `heart`, `rocket`, `eyes`.

`reaction.reactor` object

The principal that placed the reaction. Only the reactor can remove it, so this is the acting principal on both the added and removed events.

`reaction.reactor.user` object

`reaction.reactor.user.id` string

`reaction.reactor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`reaction.reactor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`reaction.reactor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`reaction.reactor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`reaction.reactor.user.performedVia.app` object

The app that acted on the user's behalf.

`reaction.reactor.user.performedVia.app.id` string

`reaction.reactor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`reaction.reactor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`reaction.reactor.user.performedVia.serviceAccount.id` string

`reaction.reactor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`reaction.reactor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`reaction.reactor.app` object

`reaction.reactor.app.id` string

`reaction.reactor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`reaction.reactor.serviceAccount` object

`reaction.reactor.serviceAccount.id` string

`reaction.reactor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`reaction.reactor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`reaction.emoji` string

The emoji, such as `✅`, exactly as it was placed.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "comment": {
    "id": "cmt_01k2ja2000e0080000000000e5",
    "thread": {
      "id": "cth_01k2ja2000e0080000000000s6"
    }
  },
  "reaction": {
    "content": "heart",
    "reactor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "emoji": "❤️"
  }
}
```

### Pull request review events

`pull_request.review.submitted`
`pull_request.review.dismissed`

#### Payload fields

`pullRequest` object

The pull request the review was filed on.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`review` object

The review that was submitted or dismissed. On a dismissal, `review.dismissal` is set.

`review.id` string

Stable Origin review identifier.

`review.author` object

The principal that authored the review.

`review.author.user` object

`review.author.user.id` string

`review.author.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`review.author.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`review.author.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`review.author.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`review.author.user.performedVia.app` object

The app that acted on the user's behalf.

`review.author.user.performedVia.app.id` string

`review.author.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`review.author.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`review.author.user.performedVia.serviceAccount.id` string

`review.author.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`review.author.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`review.author.app` object

`review.author.app.id` string

`review.author.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`review.author.serviceAccount` object

`review.author.serviceAccount.id` string

`review.author.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`review.author.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`review.verdict` string

One of `approve`, `request_changes`, `comment`.

`review.body` string

Free-text review summary. Empty when the reviewer left no summary.

`review.submittedAt` string

When the review was submitted. Unset for an unsubmitted draft review. RFC 3339 timestamp.

`review.pullRequestVersion` object

The pull request version and head SHA the verdict applies to.

`review.pullRequestVersion.number` string

Monotonic version number within the pull request (1-based).

`review.pullRequestVersion.headSha` string

Head commit SHA of this version.

`review.pullRequestVersion.baseSha` string

Base commit SHA this version is diffed against.

`review.dismissal` object

Set once the review has been dismissed; absent while the verdict still counts toward the pull request's review state.

`review.dismissal.dismissedBy` object

The principal that dismissed the review.

`review.dismissal.dismissedBy.user` object

`review.dismissal.dismissedBy.user.id` string

`review.dismissal.dismissedBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`review.dismissal.dismissedBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`review.dismissal.dismissedBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`review.dismissal.dismissedBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`review.dismissal.dismissedBy.user.performedVia.app` object

The app that acted on the user's behalf.

`review.dismissal.dismissedBy.user.performedVia.app.id` string

`review.dismissal.dismissedBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`review.dismissal.dismissedBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`review.dismissal.dismissedBy.user.performedVia.serviceAccount.id` string

`review.dismissal.dismissedBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`review.dismissal.dismissedBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`review.dismissal.dismissedBy.app` object

`review.dismissal.dismissedBy.app.id` string

`review.dismissal.dismissedBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`review.dismissal.dismissedBy.serviceAccount` object

`review.dismissal.dismissedBy.serviceAccount.id` string

`review.dismissal.dismissedBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`review.dismissal.dismissedBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`review.dismissal.dismissedAt` string

When the review was dismissed. RFC 3339 timestamp.

`review.dismissal.message` string

Reason recorded with the dismissal. Reviews retired automatically because their author submitted a newer verdict carry a server-generated reason.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "review": {
    "id": "rev_01k2ja2000e0080000000000f6",
    "author": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "verdict": "approve",
    "body": "Approving. The telemetry schema matches the spec.",
    "submittedAt": "2026-08-02T15:00:00Z",
    "pullRequestVersion": {
      "number": "3",
      "headSha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
      "baseSha": "3b1f9c2d8a7e6f5049c8b7a6d5e4f3a2b1c0d9e8"
    }
  }
}
```

### Pull request reviewer events

`pull_request.reviewer.added`
`pull_request.reviewer.removed`
`pull_request.reviewer.rerequested`

A change to the pull request's requested reviewers. Read the current pending set with `ListPullRequestRequestedReviewers`.

#### Payload fields

`pullRequest` object

The pull request whose requested reviewers changed.

`pullRequest.id` string

Immutable Origin change id.

`pullRequest.number` string

`pullRequest.repository` object

Repository reference for this pull request.

`pullRequest.repository.id` string

`pullRequest.repository.name` string

`pullRequest.repository.owner` object

The owner of a repo.

`pullRequest.repository.owner.slug` string

Unique URL-friendly name of the owner.

`pullRequest.repository.owner.id` string

Unique ID of the owner namespace.

`pullRequest.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`reviewer` object

The requested reviewer the event is about.

`reviewer.user` object

`reviewer.user.id` string

`reviewer.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`reviewer.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`reviewer.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`reviewer.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`reviewer.user.performedVia.app` object

The app that acted on the user's behalf.

`reviewer.user.performedVia.app.id` string

`reviewer.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`reviewer.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`reviewer.user.performedVia.serviceAccount.id` string

`reviewer.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`reviewer.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`reviewer.group` object

Public Origin group identity (`grp_…`). Currently id-only.

`reviewer.group.id` string

`reviewer.serviceAccount` object

`reviewer.serviceAccount.id` string

`reviewer.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`reviewer.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`createdVia` string

How the review request was created. One of `manual`, `codeowners`.

`createdBy` object

The principal that created the review request, when known.

`createdBy.user` object

`createdBy.user.id` string

`createdBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`createdBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`createdBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`createdBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`createdBy.user.performedVia.app` object

The app that acted on the user's behalf.

`createdBy.user.performedVia.app.id` string

`createdBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`createdBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`createdBy.user.performedVia.serviceAccount.id` string

`createdBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`createdBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`createdBy.app` object

`createdBy.app.id` string

`createdBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`createdBy.serviceAccount` object

`createdBy.serviceAccount.id` string

`createdBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`createdBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`createdAt` string

When the review request was created. RFC 3339 timestamp.

**Sample `event.payload`:**

```json
{
  "pullRequest": {
    "id": "pr_01k2ja2000e0080000000000d4",
    "number": "17",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    }
  },
  "reviewer": {
    "user": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "createdVia": "codeowners",
  "createdAt": "2026-08-02T14:45:00Z"
}
```

### Check run events

`repository.check_run.created`
`repository.check_run.updated`
`repository.check_run.completed`

Committed snapshot for an Origin check-run lifecycle event.

#### Payload fields

`repository` object

The repository the check run belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkSuite` object

The suite the check run belongs to.

`checkSuite.id` string

Server-assigned unique ID of the suite.

`checkSuite.repository` object

Repository the suite belongs to.

`checkSuite.repository.id` string

`checkSuite.repository.name` string

`checkSuite.repository.owner` object

The owner of a repo.

`checkSuite.repository.owner.slug` string

Unique URL-friendly name of the owner.

`checkSuite.repository.owner.id` string

Unique ID of the owner namespace.

`checkSuite.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkSuite.sha` string

Resolved head commit SHA the suite is attached to (lowercase hex).

`checkSuite.baseSha` string

The comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `base_sha`. Part of the attempt's identity, so one app can report one attempt per (head, base) pair. Absent means the attempt is base-agnostic and applies to every pull request at `sha`. A pull request's CI state and required checks consider only base-agnostic attempts and the ones reported against that pull request's latest version `base_sha`; commit-scoped listings (`ListCheckSuitesForCommit`, `ListCheckRunsForCommit`) return every base.

`checkSuite.key` string

App-chosen idempotency key for the suite.

`checkSuite.name` string

Human-facing suite name.

`checkSuite.detailsUrl` string

Link to more detail about the suite as a whole, if set.

`checkSuite.createdAt` string

RFC 3339 timestamp.

`checkSuite.updatedAt` string

RFC 3339 timestamp.

`checkSuite.externalId` string

Provider-assigned immutable identity for this suite attempt.

`checkSuite.actor` object

Principal that produced the suite.

`checkSuite.actor.user` object

`checkSuite.actor.user.id` string

`checkSuite.actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkSuite.actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkSuite.actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkSuite.actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkSuite.actor.user.performedVia.app` object

The app that acted on the user's behalf.

`checkSuite.actor.user.performedVia.app.id` string

`checkSuite.actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkSuite.actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkSuite.actor.user.performedVia.serviceAccount.id` string

`checkSuite.actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkSuite.actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkSuite.actor.app` object

`checkSuite.actor.app.id` string

`checkSuite.actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkSuite.actor.serviceAccount` object

`checkSuite.actor.serviceAccount.id` string

`checkSuite.actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkSuite.actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun` object

The check run snapshot at this lifecycle point.

`checkRun.id` string

Server-assigned unique ID of the check run.

`checkRun.repository` object

Repository the check run belongs to.

`checkRun.repository.id` string

`checkRun.repository.name` string

`checkRun.repository.owner` object

The owner of a repo.

`checkRun.repository.owner.slug` string

Unique URL-friendly name of the owner.

`checkRun.repository.owner.id` string

Unique ID of the owner namespace.

`checkRun.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkRun.checkSuite` object

Suite this check run belongs to.

`checkRun.checkSuite.id` string

`checkRun.sha` string

Resolved head commit SHA the check run is attached to (lowercase hex).

`checkRun.baseSha` string

The comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `base_sha`. Absent means base-agnostic (see `CheckSuite.base_sha`).

`checkRun.key` string

App-chosen idempotency key for the check run.

`checkRun.name` string

Human-facing check-run name.

`checkRun.status` string

Lifecycle state. `failing` is a run still going whose app already knows it will not pass: pending for gates and required checks, no `conclusion` yet, an early warning for readers. `rerequested` is a completed run whose re-run was requested and not yet answered by the owning app: pending for readers (render like `queued`), with `conclusion` and the timings still describing the superseded attempt. Set only by Origin on re-request (RerequestCheckRun); apps cannot post it. One of `queued`, `in_progress`, `completed`, `rerequested`, `failing`.

`checkRun.conclusion` string

Present iff `status` is `completed` or `rerequested`. For a `rerequested` run it is the superseded attempt's verdict: treat the run as pending and read `conclusion` only when `status == completed`. One of `success`, `failure`, `neutral`, `cancelled`, `skipped`, `timed_out`, `action_required`, `stale`.

`checkRun.detailsUrl` string

Link to more detail about this specific check run, if set.

`checkRun.externalUpdatedAt` string

The external system's last-update time used for ordering. RFC 3339 timestamp.

`checkRun.startedAt` string

When the check run started, if reported. RFC 3339 timestamp.

`checkRun.completedAt` string

When the check run completed, if reported. RFC 3339 timestamp.

`checkRun.createdAt` string

RFC 3339 timestamp.

`checkRun.updatedAt` string

When Origin last wrote the run. Not advanced by a post that was ignored as stale or that repeated the stored values (see `PostCheckRunResponse.outcome`), so it cannot tell those two apart. RFC 3339 timestamp.

`checkRun.externalId` string

Provider-assigned immutable identity for this check attempt (see `CheckRunInput.external_id`: one per execution is the recommended style).

`checkRun.actor` object

Principal that produced the check run; always the owning suite's `actor`.

`checkRun.actor.user` object

`checkRun.actor.user.id` string

`checkRun.actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkRun.actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkRun.actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkRun.actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkRun.actor.user.performedVia.app` object

The app that acted on the user's behalf.

`checkRun.actor.user.performedVia.app.id` string

`checkRun.actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkRun.actor.user.performedVia.serviceAccount.id` string

`checkRun.actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.actor.app` object

`checkRun.actor.app.id` string

`checkRun.actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.actor.serviceAccount` object

`checkRun.actor.serviceAccount.id` string

`checkRun.actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.output` object

Human-readable output for this check run, if set.

`checkRun.output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRun.output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.deadlineAt` string

Optional deadline. Omitted or unset means no expiration. Cleared when the run completes, including when it expires as `timed_out` (see `CheckRunInput.deadline_at`). RFC 3339 timestamp.

`checkRun.isRerequestable` boolean

Whether the reporting app declared this run re-requestable (`CheckRunInput.is_rerequestable`).

`checkRun.rerequestedAt` string

Set while a re-request is outstanding; cleared when the provider posts again. Unset means no re-request is pending. While set, `status` is `rerequested` and the run stays in the commit's CI state as pending (`conclusion` and the timings are the superseded result); the owning app answers by posting the run it committed to by declaring `is_rerequestable`—a new run for the same `key`, or an update of this run (which clears this field)—after which the run may be re-requested again. RFC 3339 timestamp.

`checkRun.rerequestedBy` object

Principal that re-requested the run. Set only while `rerequested_at` is set.

`checkRun.rerequestedBy.user` object

`checkRun.rerequestedBy.user.id` string

`checkRun.rerequestedBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkRun.rerequestedBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkRun.rerequestedBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkRun.rerequestedBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkRun.rerequestedBy.user.performedVia.app` object

The app that acted on the user's behalf.

`checkRun.rerequestedBy.user.performedVia.app.id` string

`checkRun.rerequestedBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.rerequestedBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkRun.rerequestedBy.user.performedVia.serviceAccount.id` string

`checkRun.rerequestedBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.rerequestedBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.rerequestedBy.app` object

`checkRun.rerequestedBy.app.id` string

`checkRun.rerequestedBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.rerequestedBy.serviceAccount` object

`checkRun.rerequestedBy.serviceAccount.id` string

`checkRun.rerequestedBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.rerequestedBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "externalId": "build-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    }
  },
  "checkRun": {
    "id": "cr_01k2ja2000e0080000000000g7",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "checkSuite": {
      "id": "crg_01k2ja2000e0080000000000h8"
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842-unit-tests",
    "name": "unit-tests",
    "status": "completed",
    "conclusion": "success",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalUpdatedAt": "2026-08-02T14:44:30Z",
    "startedAt": "2026-08-02T14:40:00Z",
    "completedAt": "2026-08-02T14:44:30Z",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "externalId": "run-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "output": {
      "title": "Unit tests",
      "summary": "128 tests passed.",
      "text": "All suites green."
    }
  }
}
```

### Check run rerequested

`repository.check_run.rerequested`

repository.check\_run.rerequested webhook payload, delivered only to the app that owns the check run. Answer by posting a fresh run for the same head SHA and key—a new run (new external\_id) or an update of the re-requested run. The stamped run reads `status: rerequested` (its conclusion and timings are the superseded result) until the answering post clears `rerequested_at`. Each accepted re-request emits one event, and a run may be re-requested again once answered, so dedupe redeliveries on the event id alone; `check_run.rerequested_at` carries the outstanding stamp. The payload carries no pull request context (check runs attach to `(repository, sha)`): a consumer that needs the pull request resolves it from `check_run.sha` via its own head mapping, or `ListPullRequests` filtered to the head branch it built.

#### Payload fields

`repository` object

The repository the check run belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkSuite` object

The suite the check run belongs to.

`checkSuite.id` string

Server-assigned unique ID of the suite.

`checkSuite.repository` object

Repository the suite belongs to.

`checkSuite.repository.id` string

`checkSuite.repository.name` string

`checkSuite.repository.owner` object

The owner of a repo.

`checkSuite.repository.owner.slug` string

Unique URL-friendly name of the owner.

`checkSuite.repository.owner.id` string

Unique ID of the owner namespace.

`checkSuite.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkSuite.sha` string

Resolved head commit SHA the suite is attached to (lowercase hex).

`checkSuite.baseSha` string

The comparison base this attempt was reported against (lowercase hex), when the reporting app supplied one: a pull request version's `base_sha`. Part of the attempt's identity, so one app can report one attempt per (head, base) pair. Absent means the attempt is base-agnostic and applies to every pull request at `sha`. A pull request's CI state and required checks consider only base-agnostic attempts and the ones reported against that pull request's latest version `base_sha`; commit-scoped listings (`ListCheckSuitesForCommit`, `ListCheckRunsForCommit`) return every base.

`checkSuite.key` string

App-chosen idempotency key for the suite.

`checkSuite.name` string

Human-facing suite name.

`checkSuite.detailsUrl` string

Link to more detail about the suite as a whole, if set.

`checkSuite.createdAt` string

RFC 3339 timestamp.

`checkSuite.updatedAt` string

RFC 3339 timestamp.

`checkSuite.externalId` string

Provider-assigned immutable identity for this suite attempt.

`checkSuite.actor` object

Principal that produced the suite.

`checkSuite.actor.user` object

`checkSuite.actor.user.id` string

`checkSuite.actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkSuite.actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkSuite.actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkSuite.actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkSuite.actor.user.performedVia.app` object

The app that acted on the user's behalf.

`checkSuite.actor.user.performedVia.app.id` string

`checkSuite.actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkSuite.actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkSuite.actor.user.performedVia.serviceAccount.id` string

`checkSuite.actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkSuite.actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkSuite.actor.app` object

`checkSuite.actor.app.id` string

`checkSuite.actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkSuite.actor.serviceAccount` object

`checkSuite.actor.serviceAccount.id` string

`checkSuite.actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkSuite.actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun` object

The re-requested check run (`status: rerequested`); `check_run.rerequested_at` records the stamp and `check_run.rerequested_by` the principal that asked.

`checkRun.id` string

Server-assigned unique ID of the check run.

`checkRun.repository` object

Repository the check run belongs to.

`checkRun.repository.id` string

`checkRun.repository.name` string

`checkRun.repository.owner` object

The owner of a repo.

`checkRun.repository.owner.slug` string

Unique URL-friendly name of the owner.

`checkRun.repository.owner.id` string

Unique ID of the owner namespace.

`checkRun.repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkRun.checkSuite` object

Suite this check run belongs to.

`checkRun.checkSuite.id` string

`checkRun.sha` string

Resolved head commit SHA the check run is attached to (lowercase hex).

`checkRun.baseSha` string

The comparison base this run was reported against (lowercase hex), when the reporting app supplied one; always the owning suite's `base_sha`. Absent means base-agnostic (see `CheckSuite.base_sha`).

`checkRun.key` string

App-chosen idempotency key for the check run.

`checkRun.name` string

Human-facing check-run name.

`checkRun.status` string

Lifecycle state. `failing` is a run still going whose app already knows it will not pass: pending for gates and required checks, no `conclusion` yet, an early warning for readers. `rerequested` is a completed run whose re-run was requested and not yet answered by the owning app: pending for readers (render like `queued`), with `conclusion` and the timings still describing the superseded attempt. Set only by Origin on re-request (RerequestCheckRun); apps cannot post it. One of `queued`, `in_progress`, `completed`, `rerequested`, `failing`.

`checkRun.conclusion` string

Present iff `status` is `completed` or `rerequested`. For a `rerequested` run it is the superseded attempt's verdict: treat the run as pending and read `conclusion` only when `status == completed`. One of `success`, `failure`, `neutral`, `cancelled`, `skipped`, `timed_out`, `action_required`, `stale`.

`checkRun.detailsUrl` string

Link to more detail about this specific check run, if set.

`checkRun.externalUpdatedAt` string

The external system's last-update time used for ordering. RFC 3339 timestamp.

`checkRun.startedAt` string

When the check run started, if reported. RFC 3339 timestamp.

`checkRun.completedAt` string

When the check run completed, if reported. RFC 3339 timestamp.

`checkRun.createdAt` string

RFC 3339 timestamp.

`checkRun.updatedAt` string

When Origin last wrote the run. Not advanced by a post that was ignored as stale or that repeated the stored values (see `PostCheckRunResponse.outcome`), so it cannot tell those two apart. RFC 3339 timestamp.

`checkRun.externalId` string

Provider-assigned immutable identity for this check attempt (see `CheckRunInput.external_id`: one per execution is the recommended style).

`checkRun.actor` object

Principal that produced the check run; always the owning suite's `actor`.

`checkRun.actor.user` object

`checkRun.actor.user.id` string

`checkRun.actor.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkRun.actor.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkRun.actor.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkRun.actor.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkRun.actor.user.performedVia.app` object

The app that acted on the user's behalf.

`checkRun.actor.user.performedVia.app.id` string

`checkRun.actor.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.actor.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkRun.actor.user.performedVia.serviceAccount.id` string

`checkRun.actor.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.actor.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.actor.app` object

`checkRun.actor.app.id` string

`checkRun.actor.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.actor.serviceAccount` object

`checkRun.actor.serviceAccount.id` string

`checkRun.actor.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.actor.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.output` object

Human-readable output for this check run, if set.

`checkRun.output.title` string

Short headline for the output. Maximum length: 255 characters.

`checkRun.output.summary` string

Summary of the output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.output.text` string

Detailed output. May contain Markdown. Maximum UTF-8 size: 65535 bytes.

`checkRun.deadlineAt` string

Optional deadline. Omitted or unset means no expiration. Cleared when the run completes, including when it expires as `timed_out` (see `CheckRunInput.deadline_at`). RFC 3339 timestamp.

`checkRun.isRerequestable` boolean

Whether the reporting app declared this run re-requestable (`CheckRunInput.is_rerequestable`).

`checkRun.rerequestedAt` string

Set while a re-request is outstanding; cleared when the provider posts again. Unset means no re-request is pending. While set, `status` is `rerequested` and the run stays in the commit's CI state as pending (`conclusion` and the timings are the superseded result); the owning app answers by posting the run it committed to by declaring `is_rerequestable`—a new run for the same `key`, or an update of this run (which clears this field)—after which the run may be re-requested again. RFC 3339 timestamp.

`checkRun.rerequestedBy` object

Principal that re-requested the run. Set only while `rerequested_at` is set.

`checkRun.rerequestedBy.user` object

`checkRun.rerequestedBy.user.id` string

`checkRun.rerequestedBy.user.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`checkRun.rerequestedBy.user.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`checkRun.rerequestedBy.user.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`checkRun.rerequestedBy.user.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`checkRun.rerequestedBy.user.performedVia.app` object

The app that acted on the user's behalf.

`checkRun.rerequestedBy.user.performedVia.app.id` string

`checkRun.rerequestedBy.user.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.rerequestedBy.user.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`checkRun.rerequestedBy.user.performedVia.serviceAccount.id` string

`checkRun.rerequestedBy.user.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.rerequestedBy.user.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`checkRun.rerequestedBy.app` object

`checkRun.rerequestedBy.app.id` string

`checkRun.rerequestedBy.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`checkRun.rerequestedBy.serviceAccount` object

`checkRun.rerequestedBy.serviceAccount.id` string

`checkRun.rerequestedBy.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`checkRun.rerequestedBy.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "checkSuite": {
    "id": "crg_01k2ja2000e0080000000000h8",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842",
    "name": "CI",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T15:10:00Z",
    "externalId": "build-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    }
  },
  "checkRun": {
    "id": "cr_01k2ja2000e0080000000000g7",
    "repository": {
      "id": "repo_01k2ja2000e0080000000000q4",
      "name": "rocket",
      "owner": {
        "slug": "acme",
        "id": "ns_01k2ja2000e0080000000000p3",
        "type": "team"
      }
    },
    "checkSuite": {
      "id": "crg_01k2ja2000e0080000000000h8"
    },
    "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
    "key": "ci-8842-unit-tests",
    "name": "unit-tests",
    "status": "rerequested",
    "conclusion": "failure",
    "detailsUrl": "https://ci.acme.dev/runs/8842",
    "externalUpdatedAt": "2026-08-02T14:44:30Z",
    "startedAt": "2026-08-02T14:40:00Z",
    "completedAt": "2026-08-02T14:44:30Z",
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T15:10:00Z",
    "externalId": "run-8842",
    "actor": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    },
    "output": {
      "title": "Unit tests",
      "summary": "1 of 129 tests failed.",
      "text": "FAIL telemetry.spec.ts > flushes queued events on shutdown"
    },
    "isRerequestable": true,
    "rerequestedAt": "2026-08-02T15:10:00Z",
    "rerequestedBy": {
      "user": {
        "id": "user_01k2ja2000e0080000000000c3",
        "email": "jane@acme.dev"
      }
    }
  }
}
```

### Check run annotations

`repository.check_run.annotations.created`

One `CreateCheckRunAnnotations` request appended annotations to a check run (`repository.check_run.annotations.created`). Annotations are append-only (never edited or removed individually), so `.created` is their whole lifecycle, and one request is one event. `check_run` is a reference, not a snapshot: read `GetCheckRun` for the run's status, conclusion, and output. `annotations` is in request order and may be shorter than `annotations_count` when Origin capped the list to keep the body deliverable; page the rest with `ListCheckRunAnnotations`. Like the other check-run webhooks the payload carries no pull request context: resolve the pull request from `sha`.

#### Payload fields

`repository` object

The repository the check run belongs to.

`repository.id` string

`repository.name` string

`repository.owner` object

The owner of a repo.

`repository.owner.slug` string

Unique URL-friendly name of the owner.

`repository.owner.id` string

Unique ID of the owner namespace.

`repository.owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`checkRun` object

The check run the annotations were appended to, with its suite.

`checkRun.id` string

`checkRun.name` string

`checkRun.checkSuite` object

Suite the check run belongs to.

`checkRun.checkSuite.id` string

`sha` string

Resolved head commit SHA the check run is attached to (lowercase hex).

`baseSha` string

The comparison base the check run was reported against (lowercase hex), when its app supplied one; absent means base-agnostic (see `CheckRun.base_sha`).

`annotations` array

The appended annotations, in request order. May be shorter than annotations\_count when Origin capped the list.

`annotations[].id` string

`annotations[].checkRunId` string

`annotations[].annotationLevel` string

One of `notice`, `warning`, `failure`.

`annotations[].message` string

`annotations[].title` string

`annotations[].rawDetails` string

`annotations[].createdAt` string

RFC 3339 timestamp.

`annotations[].updatedAt` string

RFC 3339 timestamp.

`annotations[].location` object

Optional source location for a check-run annotation. `path`, `start_line`, and `end_line` are required whenever the enclosing annotation supplies this message. `path` is canonical and repository-relative, lines and columns are positive 1-based inclusive coordinates, and `columns` is supported only for a single-line range.

`annotations[].location.path` string Required

Maximum UTF-8 size: 4096 bytes.

`annotations[].location.startLine` integer Required

`annotations[].location.endLine` integer Required

`annotations[].location.columns` object

Optional paired columns for a single-line annotation range.

`annotations[].location.columns.startColumn` integer

`annotations[].location.columns.endColumn` integer

`annotationsCount` integer

Number of annotations the request appended.

`createdAt` string

When the batch was appended. RFC 3339 timestamp.

**Sample `event.payload`:**

```json
{
  "repository": {
    "id": "repo_01k2ja2000e0080000000000q4",
    "name": "rocket",
    "owner": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    }
  },
  "checkRun": {
    "id": "cr_01k2ja2000e0080000000000g7",
    "name": "unit-tests",
    "checkSuite": {
      "id": "crg_01k2ja2000e0080000000000h8"
    }
  },
  "sha": "9a41f0c3d2b8e7f6a5c4d3e2f1b0a9c8d7e6f5a4",
  "annotations": [
    {
      "id": "cra_01k2ja2000e0080000000000v1",
      "checkRunId": "cr_01k2ja2000e0080000000000g7",
      "annotationLevel": "warning",
      "message": "Deprecated API usage; migrate to the v2 client.",
      "title": "Deprecated API",
      "createdAt": "2026-08-02T14:45:00Z",
      "updatedAt": "2026-08-02T14:45:00Z",
      "location": {
        "path": "src/telemetry.ts",
        "startLine": 42,
        "endLine": 42,
        "columns": {
          "startColumn": 5,
          "endColumn": 31
        }
      }
    },
    {
      "id": "cra_01k2ja2000e0080000000000v2",
      "checkRunId": "cr_01k2ja2000e0080000000000g7",
      "annotationLevel": "failure",
      "message": "Three tests failed in telemetry.test.ts.",
      "title": "Test failures",
      "rawDetails": "FAIL telemetry.test.ts flushes on shutdown (expected 1 call, received 0)",
      "createdAt": "2026-08-02T14:45:00Z",
      "updatedAt": "2026-08-02T14:45:00Z"
    }
  ],
  "annotationsCount": 2,
  "createdAt": "2026-08-02T14:45:00Z"
}
```

### Installation created

`installation.created`

#### Payload fields

`installation` object

The installation snapshot at the time of the event.

`installation.id` string

`installation.appId` string

The installed app's identifier; the same value as `app.id` on the payload.

`installation.target` object

The owner of a repo.

`installation.target.slug` string

Unique URL-friendly name of the owner.

`installation.target.id` string

Unique ID of the owner namespace.

`installation.target.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.repoSelectionMode` string

One of `all`, `selected`.

`installation.repositories` array

Empty when repository\_selection is "all". Capped at 5,000; see repositories\_count for the true total.

`installation.repositories[].id` string

`installation.repositories[].name` string

`installation.repositories[].owner` object

The owner of a repo.

`installation.repositories[].owner.slug` string

Unique URL-friendly name of the owner.

`installation.repositories[].owner.id` string

Unique ID of the owner namespace.

`installation.repositories[].owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.scopes` array

`installation.repositoriesCount` integer

True total; 0 when repository\_selection is "all".

`installation.createdAt` string

RFC 3339 timestamp.

`installation.updatedAt` string

RFC 3339 timestamp.

`installation.deletedAt` string

RFC 3339 timestamp.

`installation.suspendedAt` string

Set while the installation is suspended; unset when it is active. RFC 3339 timestamp.

`installation.installedBy` object

User who originally installed the app.

`installation.installedBy.id` string

`installation.installedBy.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`installation.installedBy.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`installation.installedBy.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`installation.installedBy.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`installation.installedBy.performedVia.app` object

The app that acted on the user's behalf.

`installation.installedBy.performedVia.app.id` string

`installation.installedBy.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`installation.installedBy.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`installation.installedBy.performedVia.serviceAccount.id` string

`installation.installedBy.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`installation.installedBy.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`app` object

The app the installation belongs to.

`app.id` string

`app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

**Sample `event.payload`:**

```json
{
  "installation": {
    "id": "inst_01k2ja2000e0080000000000b2",
    "appId": "app_01k2ja2000e0080000000000a1",
    "target": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "repoSelectionMode": "selected",
    "repositories": [
      {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    ],
    "scopes": [
      "repository:contents:read",
      "repository:pull_requests:read"
    ],
    "repositoriesCount": 1,
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-01T09:30:00Z",
    "installedBy": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "app": {
    "id": "app_01k2ja2000e0080000000000a1",
    "displayName": "CI Status Bot"
  }
}
```

### Installation updated

`installation.updated`

#### Payload fields

`installation` object

The installation snapshot at the time of the event.

`installation.id` string

`installation.appId` string

The installed app's identifier; the same value as `app.id` on the payload.

`installation.target` object

The owner of a repo.

`installation.target.slug` string

Unique URL-friendly name of the owner.

`installation.target.id` string

Unique ID of the owner namespace.

`installation.target.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.repoSelectionMode` string

One of `all`, `selected`.

`installation.repositories` array

Empty when repository\_selection is "all". Capped at 5,000; see repositories\_count for the true total.

`installation.repositories[].id` string

`installation.repositories[].name` string

`installation.repositories[].owner` object

The owner of a repo.

`installation.repositories[].owner.slug` string

Unique URL-friendly name of the owner.

`installation.repositories[].owner.id` string

Unique ID of the owner namespace.

`installation.repositories[].owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.scopes` array

`installation.repositoriesCount` integer

True total; 0 when repository\_selection is "all".

`installation.createdAt` string

RFC 3339 timestamp.

`installation.updatedAt` string

RFC 3339 timestamp.

`installation.deletedAt` string

RFC 3339 timestamp.

`installation.suspendedAt` string

Set while the installation is suspended; unset when it is active. RFC 3339 timestamp.

`installation.installedBy` object

User who originally installed the app.

`installation.installedBy.id` string

`installation.installedBy.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`installation.installedBy.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`installation.installedBy.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`installation.installedBy.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`installation.installedBy.performedVia.app` object

The app that acted on the user's behalf.

`installation.installedBy.performedVia.app.id` string

`installation.installedBy.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`installation.installedBy.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`installation.installedBy.performedVia.serviceAccount.id` string

`installation.installedBy.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`installation.installedBy.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`app` object

The app the installation belongs to.

`app.id` string

`app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

**Sample `event.payload`:**

```json
{
  "installation": {
    "id": "inst_01k2ja2000e0080000000000b2",
    "appId": "app_01k2ja2000e0080000000000a1",
    "target": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "repoSelectionMode": "selected",
    "repositories": [
      {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    ],
    "scopes": [
      "repository:contents:read",
      "repository:pull_requests:read"
    ],
    "repositoriesCount": 1,
    "createdAt": "2026-08-01T09:30:00Z",
    "updatedAt": "2026-08-02T14:45:00Z",
    "installedBy": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "app": {
    "id": "app_01k2ja2000e0080000000000a1",
    "displayName": "CI Status Bot"
  }
}
```

### Installation suspended

`installation.suspended`

#### Payload fields

`installation` object

The installation snapshot at the time of the event.

`installation.id` string

`installation.appId` string

The installed app's identifier; the same value as `app.id` on the payload.

`installation.target` object

The owner of a repo.

`installation.target.slug` string

Unique URL-friendly name of the owner.

`installation.target.id` string

Unique ID of the owner namespace.

`installation.target.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.repoSelectionMode` string

One of `all`, `selected`.

`installation.repositories` array

Empty when repository\_selection is "all". Capped at 5,000; see repositories\_count for the true total.

`installation.repositories[].id` string

`installation.repositories[].name` string

`installation.repositories[].owner` object

The owner of a repo.

`installation.repositories[].owner.slug` string

Unique URL-friendly name of the owner.

`installation.repositories[].owner.id` string

Unique ID of the owner namespace.

`installation.repositories[].owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.scopes` array

`installation.repositoriesCount` integer

True total; 0 when repository\_selection is "all".

`installation.createdAt` string

RFC 3339 timestamp.

`installation.updatedAt` string

RFC 3339 timestamp.

`installation.deletedAt` string

RFC 3339 timestamp.

`installation.suspendedAt` string

Set while the installation is suspended; unset when it is active. RFC 3339 timestamp.

`installation.installedBy` object

User who originally installed the app.

`installation.installedBy.id` string

`installation.installedBy.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`installation.installedBy.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`installation.installedBy.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`installation.installedBy.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`installation.installedBy.performedVia.app` object

The app that acted on the user's behalf.

`installation.installedBy.performedVia.app.id` string

`installation.installedBy.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`installation.installedBy.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`installation.installedBy.performedVia.serviceAccount.id` string

`installation.installedBy.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`installation.installedBy.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`app` object

The app the installation belongs to.

`app.id` string

`app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

**Sample `event.payload`:**

```json
{
  "installation": {
    "id": "inst_01k2ja2000e0080000000000b2",
    "appId": "app_01k2ja2000e0080000000000a1",
    "target": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "repoSelectionMode": "selected",
    "repositories": [
      {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    ],
    "scopes": [
      "repository:contents:read",
      "repository:pull_requests:read"
    ],
    "repositoriesCount": 1,
    "createdAt": "2026-08-01T09:30:00Z",
    "installedBy": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    },
    "suspendedAt": "2026-08-03T08:15:00Z"
  },
  "app": {
    "id": "app_01k2ja2000e0080000000000a1",
    "displayName": "CI Status Bot"
  }
}
```

### Installation unsuspended

`installation.unsuspended`

#### Payload fields

`installation` object

The installation snapshot at the time of the event.

`installation.id` string

`installation.appId` string

The installed app's identifier; the same value as `app.id` on the payload.

`installation.target` object

The owner of a repo.

`installation.target.slug` string

Unique URL-friendly name of the owner.

`installation.target.id` string

Unique ID of the owner namespace.

`installation.target.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.repoSelectionMode` string

One of `all`, `selected`.

`installation.repositories` array

Empty when repository\_selection is "all". Capped at 5,000; see repositories\_count for the true total.

`installation.repositories[].id` string

`installation.repositories[].name` string

`installation.repositories[].owner` object

The owner of a repo.

`installation.repositories[].owner.slug` string

Unique URL-friendly name of the owner.

`installation.repositories[].owner.id` string

Unique ID of the owner namespace.

`installation.repositories[].owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.scopes` array

`installation.repositoriesCount` integer

True total; 0 when repository\_selection is "all".

`installation.createdAt` string

RFC 3339 timestamp.

`installation.updatedAt` string

RFC 3339 timestamp.

`installation.deletedAt` string

RFC 3339 timestamp.

`installation.suspendedAt` string

Set while the installation is suspended; unset when it is active. RFC 3339 timestamp.

`installation.installedBy` object

User who originally installed the app.

`installation.installedBy.id` string

`installation.installedBy.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`installation.installedBy.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`installation.installedBy.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`installation.installedBy.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`installation.installedBy.performedVia.app` object

The app that acted on the user's behalf.

`installation.installedBy.performedVia.app.id` string

`installation.installedBy.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`installation.installedBy.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`installation.installedBy.performedVia.serviceAccount.id` string

`installation.installedBy.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`installation.installedBy.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`app` object

The app the installation belongs to.

`app.id` string

`app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

**Sample `event.payload`:**

```json
{
  "installation": {
    "id": "inst_01k2ja2000e0080000000000b2",
    "appId": "app_01k2ja2000e0080000000000a1",
    "target": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "repoSelectionMode": "selected",
    "repositories": [
      {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    ],
    "scopes": [
      "repository:contents:read",
      "repository:pull_requests:read"
    ],
    "repositoriesCount": 1,
    "createdAt": "2026-08-01T09:30:00Z",
    "installedBy": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    }
  },
  "app": {
    "id": "app_01k2ja2000e0080000000000a1",
    "displayName": "CI Status Bot"
  }
}
```

### Installation deleted

`installation.deleted`

#### Payload fields

`installation` object

The installation snapshot at the time of the event.

`installation.id` string

`installation.appId` string

The installed app's identifier; the same value as `app.id` on the payload.

`installation.target` object

The owner of a repo.

`installation.target.slug` string

Unique URL-friendly name of the owner.

`installation.target.id` string

Unique ID of the owner namespace.

`installation.target.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.repoSelectionMode` string

One of `all`, `selected`.

`installation.repositories` array

Empty when repository\_selection is "all". Capped at 5,000; see repositories\_count for the true total.

`installation.repositories[].id` string

`installation.repositories[].name` string

`installation.repositories[].owner` object

The owner of a repo.

`installation.repositories[].owner.slug` string

Unique URL-friendly name of the owner.

`installation.repositories[].owner.id` string

Unique ID of the owner namespace.

`installation.repositories[].owner.type` string

`team` or `user`. Output-only; unset when unknown. One of `team`, `user`.

`installation.scopes` array

`installation.repositoriesCount` integer

True total; 0 when repository\_selection is "all".

`installation.createdAt` string

RFC 3339 timestamp.

`installation.updatedAt` string

RFC 3339 timestamp.

`installation.deletedAt` string

RFC 3339 timestamp.

`installation.suspendedAt` string

Set while the installation is suspended; unset when it is active. RFC 3339 timestamp.

`installation.installedBy` object

User who originally installed the app.

`installation.installedBy.id` string

`installation.installedBy.email` string Required

The account's email. On pull request, review, comment, check, requested reviewer, and mergeability responses it is empty unless the caller holds `repository:members:read` on the repository.

`installation.installedBy.displayName` string

Human-readable display name: the account's first and last name, each trimmed, joined with a space—exactly the name the product UI renders. Omitted when the account has no name; never synthesized from the email, the id, or any other field.

`installation.installedBy.handle` string

The user's claimed profile handle (the identity behind cursor.com /@handle), without the @ prefix. Present only while the user's profile is publicly visible; omitted for users without a claimed handle and for non-public profiles.

`installation.installedBy.performedVia` object

Set when an app (with an installation user token) or a service account, such as the user's personal Grok bot, acted on this user's behalf, for the action this field describes: on a comment's author it names what created the comment, not an actor that later edited or deleted it. Absent when the user acted directly; may be absent when delegation data is unavailable.

`installation.installedBy.performedVia.app` object

The app that acted on the user's behalf.

`installation.installedBy.performedVia.app.id` string

`installation.installedBy.performedVia.app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

`installation.installedBy.performedVia.serviceAccount` object

The service account the user acted through, such as their personal Grok bot. As with `app`, the user is still the actor.

`installation.installedBy.performedVia.serviceAccount.id` string

`installation.installedBy.performedVia.serviceAccount.type` string

Which product or feature the account acts for. Unset when this API does not categorize the account or it no longer exists. New values may be added: decode with unknown enum values ignored, and treat an unset or unrecognized type as an unknown product, never as an error. One of `bugbot`, `automations`, `agent_serve`, `agent`, `grok_bot`, `env_builds`.

`installation.installedBy.performedVia.serviceAccount.displayName` string

The product name Grok Build shows for the account, such as a Grok bot's name; never empty when present. A Grok bot whose name cannot be read is named "Grok Bot". Omitted when the account has no product name.

`app` object

The app the installation belongs to.

`app.id` string

`app.displayName` string

The app's registered display name, never empty when present. Omitted when the app cannot be resolved.

**Sample `event.payload`:**

```json
{
  "installation": {
    "id": "inst_01k2ja2000e0080000000000b2",
    "appId": "app_01k2ja2000e0080000000000a1",
    "target": {
      "slug": "acme",
      "id": "ns_01k2ja2000e0080000000000p3",
      "type": "team"
    },
    "repoSelectionMode": "selected",
    "repositories": [
      {
        "id": "repo_01k2ja2000e0080000000000q4",
        "name": "rocket",
        "owner": {
          "slug": "acme",
          "id": "ns_01k2ja2000e0080000000000p3",
          "type": "team"
        }
      }
    ],
    "scopes": [
      "repository:contents:read",
      "repository:pull_requests:read"
    ],
    "repositoriesCount": 1,
    "createdAt": "2026-08-01T09:30:00Z",
    "installedBy": {
      "id": "user_01k2ja2000e0080000000000c3",
      "email": "jane@acme.dev"
    },
    "deletedAt": "2026-08-03T08:15:00Z"
  },
  "app": {
    "id": "app_01k2ja2000e0080000000000a1",
    "displayName": "CI Status Bot"
  }
}
```
