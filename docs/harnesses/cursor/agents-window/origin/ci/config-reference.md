#### Origin

# Config reference

Every key an `origin.ci.ts` can set, in one place. Each key links to the page
that explains it, and [Limits](/build/agents-window/origin/ci/limits) lists the jobs Origin CI refuses.

## Unknown keys

Origin CI ignores a key it does not read, so a misspelled key has no effect and
the run shows no warning. Check key names against the tables below.

## `origin({ ... })`

| Key                | What it does                                                                                             |
| ------------------ | -------------------------------------------------------------------------------------------------------- |
| `jobs`             | The jobs, as a record keyed by job id or an array of jobs with `id`.                                     |
| `on`               | Which events start a run. [Triggers](/build/agents-window/origin/ci/getting-started#triggers-on).                                    |
| `packages`         | Globs of child `origin.ci.ts` files this file owns, or `{ glob, isolate }` entries. [Monorepos](/build/agents-window/origin/ci/choosing-jobs#monorepos-and-packages). |
| `concurrency`      | `{ group, cancelInProgress }` for runs. Root file only. [Run concurrency](/build/agents-window/origin/ci/choosing-jobs#run-concurrency). |
| `image`            | Default image for jobs in this file that set none. Package files only.                                   |
| `agentEnvironment` | Default Cloud Agent environment. [Cloud Agent environments](/build/agents-window/origin/ci/caching-and-outputs#cloud-agent-environments). |
| `version`          | Language version, `YYYYMMDD`. [Language version](/build/agents-window/origin/ci/caching-and-outputs#language-version).                |

## Job keys

| Key                | What it does                                                                                             |
| ------------------ | -------------------------------------------------------------------------------------------------------- |
| `steps`            | Commands, one shell each. [Steps and the shell](/build/agents-window/origin/ci/job-environment#steps-and-the-shell).                 |
| `image`            | The job's image. [Images and pinning](/build/agents-window/origin/ci/job-environment#images-and-pinning).                            |
| `agentEnvironment` | Boot from a Cloud Agent environment instead of `image`.                                                  |
| `inputs`           | Files the job reads; makes it cacheable and path-scoped. [Inputs](/build/agents-window/origin/ci/choosing-jobs#inputs-are-the-path-filter). |
| `selectOn`         | Globs that select the job in place of `inputs`; `inputs` stay the checkout. [selectOn](/build/agents-window/origin/ci/choosing-jobs#selecting-on-other-files-with-selecton). |
| `outputs`          | Files the job writes for later jobs. [Outputs](/build/agents-window/origin/ci/caching-and-outputs#outputs-between-jobs).             |
| `needs`            | Jobs or groups to wait for. [Dependencies](/build/agents-window/origin/ci/choosing-jobs#dependencies-with-needs).                    |
| `afterNeeds`       | `"finished"` runs the job whatever its needs ended as. [Running after a job fails](/build/agents-window/origin/ci/choosing-jobs#running-after-a-job-fails). |
| `group`            | Fan-out name that `needs` can wait on.                                                                   |
| `platform`         | `{ cpu, memory, disk, capabilities }`. [Resources](/build/agents-window/origin/ci/job-environment#resources-and-timeouts). |
| `timeout`          | Seconds or `"30s"`, `"5m"`, `"1h"`.                                                                      |
| `env`              | Literal environment for every step; part of the cache key.                                               |
| `egress`           | `{ allow, mode, reproducible, tcp }`. [Egress](/build/agents-window/origin/ci/network-access).                               |
| `checkout`         | `{ git: false }` leaves `.git` out of the checkout. [The checkout](/build/agents-window/origin/ci/job-environment#the-checkout).      |
| `workingDirectory` | Directory, from the checkout root, for steps that set none.                                              |
| `allowFailure`     | A failure does not fail the run. [Results](/build/agents-window/origin/ci/results-and-reruns#jobs-that-dont-fail-the-run).            |
| `alwaysRun`        | Never cached.                                                                                            |
| `runOnEmptyPush`   | Runs on a push that changed no files. [Empty pushes](/build/agents-window/origin/ci/choosing-jobs#pushes-that-change-no-files).      |
| `reportWhenUnselected` | `"skipped"` posts a skipped check when a run doesn't select the job. [Required checks](/build/agents-window/origin/ci/choosing-jobs#required-checks-on-every-pull-request). |
| `optional`         | With `alwaysRun: false`, the job exists but is not scheduled.                                            |
| `name`             | Display label. Not used for `needs` or caching.                                                          |
| `kind`             | `action` (default) or `deploy`. A `deploy` job is never cached.                                         |
| `id`               | Job id in the array form of `jobs`.                                                                      |
| `secrets`          | Secret names.                                                |
| `oidc`             | `{ audience, aws: { roleArn, sessionTags }, tokens }`. [OIDC](/build/agents-window/origin/ci/oidc). |
| `capabilities`     | `["docker"]` starts a Docker daemon for the job. [Docker](/build/agents-window/origin/ci/limits#docker). |

## Step keys

A string step is a shell command. An object step is one of:

* `{ run, shell, env, workingDirectory, timeout, continueOnError }`, a shell
  step. [Steps and the shell](/build/agents-window/origin/ci/job-environment#steps-and-the-shell).
* A builtin step from `@origin/ci`, such as `pnpmInstall()`.
  [Builtin steps](/build/agents-window/origin/ci/caching-and-outputs#builtin-steps).
