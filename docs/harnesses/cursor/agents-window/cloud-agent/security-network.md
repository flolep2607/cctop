#### Cloud Agents

# Secrets & network

Cloud Agents are available in Privacy Mode. Grok Build never trains on your code and retains code only to run the agent. [Learn more about Privacy mode](https://www.cursor.com/privacy-overview).

To learn how Cloud Agents are architected and secured, including the run lifecycle, access model, isolation, encryption, and data handling, see the [Security overview](/build/agents-window/cloud-agent/security).

> [!TIP]
>
> **Privacy Mode (Legacy)** is not supported. Legacy privacy mode blocks cloud
> data storage, and Cloud Agents need to store code and environment data in the
> cloud while they run. Switch to Privacy Mode from [Dashboard → Cloud
> Agents](https://grok.com/dashboard/cloud-agents) before using Cloud Agents.

## Environment variables and secrets

To run and test code like a developer, Cloud Agents often need environment variables and secrets such as API keys and database credentials. Add them in the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents/secrets), which exposes them to the agent as environment variables. Choose a type for each one, as described in [Secret protection](#secret-protection). To grant cloud-role access without long-lived keys, see [OIDC tokens](/build/agents-window/cloud-agent/identity).

### Environment-scoped secrets

Use environment-scoped secrets when a credential should only be available to agents that use one environment. This is useful for multi-repo environments, staging credentials, or repository groups with different access needs.

Environment-scoped secrets apply to every repo in that environment. They are not available to other environments, and they never reach [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines).

### Sign-in credentials and 2FA

If your app requires login, add the same credentials you use locally as secrets, such as a username, email, and password.

If your login flow uses TOTP-based 2FA, add the TOTP secret, sometimes called the shared or root secret, as a secret too. The agent can generate the current 6-digit code with `oathtool --totp -b "$TOTP_SECRET"`.

### Monorepos with multiple `.env` files

If your monorepo has multiple `.env.local` files:

* Add values from all `.env.local` files to the same Secrets tab
* Use unique variable names when keys overlap, such as `NEXTJS_*` and `CONVEX_*`
* Reference those variables from each app as needed

If you include `.env.local` files while taking a snapshot, they can be saved and available to cloud agents. The Secrets tab remains the recommended approach for security and management.

### Using AWS IAM roles

Advanced: Assume a customer-provided IAM role so cloud agents get AWS permissions without long-lived credentials.

Grok Build supports assuming customer-provided IAM roles for deeper integration with AWS. This allows you to grant specific AWS permissions to cloud agents without sharing long-lived credentials.

1. **Create the IAM role**: In your AWS account, create the IAM role that you'd like the cloud agent to assume, and note its ARN (e.g. `arn:aws:iam::123456789012:role/acmeRole`).

2. **Configure the IAM role secret**: Navigate to [Grok Dashboard → Cloud Agents](https://grok.com/dashboard/cloud-agents/secrets), and add a user or team secret named `CURSOR_AWS_ASSUME_IAM_ROLE_ARN` set to the ARN of the IAM role you created.

3. **Generate an external ID**: A team admin must do this from the **Advanced** section of team settings. Navigate to [Grok Dashboard → Settings → Advanced](https://grok.com/dashboard/workspace-settings?section=external-id) and find the External ID settings. If you don't see an external ID displayed, enter a placeholder value in the "AWS IAM Role ARN" field, click "Validate & Save", and reload the page. This will generate an external ID for your team (e.g. `cursor-xxx-yyy-zzz`).

4. **Configure IAM role trust policy**: In your AWS account, update the IAM role's trust policy to trust Grok Build's role assumer. The trust policy should look like this:

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Sid": "AllowCursorAssume",
      "Effect": "Allow",
      "Principal": {
        "AWS": "arn:aws:iam::289469326074:role/roleAssumer"
      },
      "Action": "sts:AssumeRole",
      "Condition": {
        "StringEquals": {
          "sts:ExternalId": "cursor-xxx-yyy-zzz"
        }
      }
    }
  ]
}
```

Replace `cursor-xxx-yyy-zzz` with the external ID generated for your team.

**Environment variables:**

When configured, Grok Build sets these environment variables so AWS tooling uses the `cursor-cloud-agent` profile:

* `AWS_CONFIG_FILE` points to a managed AWS config file
* `AWS_PROFILE` is set to `cursor-cloud-agent`
* `AWS_SDK_LOAD_CONFIG` is set to `1`

The AWS CLI and AWS SDKs that use the default credential chain pick up this profile automatically during setup commands and while the agent is running. You don't need to export `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, or `AWS_SESSION_TOKEN` yourself.

> [!NOTE]
>
> Grok Build assumes the role with STS credentials that expire after 1 hour.
> When the agent wakes, Grok Build refreshes credentials that are missing, invalid, or within 15 minutes of expiration.

To federate with AWS STS `AssumeRoleWithWebIdentity`, or with GCP, Azure, or another OIDC verifier, mint [OIDC tokens](/build/agents-window/cloud-agent/identity) from the agent VM instead of storing long-lived cloud keys.

## Secret protection

Secrets provided to Cloud Agents are encrypted at rest and in transit. They are not visible to anyone other than the Cloud Agent user.

Secrets can be set as Environment Variables, Runtime Secrets, Build Secrets, or [HTTP secrets](/build/agents-window/cloud-agent/http-secrets).

### Environment variables

Secrets set with type `Environment Variable` are visible to the cloud agent. These are best used for non-sensitive configuration that is helpful for the agent to view, such as flags or public URLs. They are still encrypted at rest and in transit as with other secret types.

### Runtime secrets

> [!NOTE]
>
> Previously, Runtime Secrets were called Redacted Secrets.

Secrets set with type `Runtime Secret` are still loaded as environment variables, but their contents are redacted from the agent's tool call results, chat transcript, commits, and commit messages, and replaced with the placeholder string `[REDACTED]`. These are best used for sensitive credentials that should not be exposed to the agent and should never be committed to the repository.

Because Runtime Secrets still function internally as environment variables, while they are not shown to the agent, they are still visible to users interacting with the agent's environment via the Terminal.

### Build secrets

Secrets set with type `Build Secret` are only available to the [Docker build process](/build/agents-window/cloud-agent/docker-image#set-up-with-a-dockerfile) (if you have configured one) and are not exposed to the running agent's environment. These are best used for private package registries or build-time credentials that should not be exposed to the agent.

In order to securely use a Build Secret within your Dockerfile, reference them from a `RUN` step using a [Docker secret mount](https://docs.docker.com/build/building/secrets/#secret-mounts), for example:

```text
RUN --mount=type=secret,id=MY_TOKEN,env=MY_TOKEN,required=true \
    ./scripts/install-private-deps.sh
```

### HTTP secrets

Secrets set with type `HTTP secret` keep credentials off the Cloud Agent VM. Inside the VM, environment variables hold inert placeholders, and the egress proxy injects the real credential outside the VM only on HTTPS requests to the configured host. See [HTTP secrets](/build/agents-window/cloud-agent/http-secrets) for schemes, migration, and limitations.

## OIDC identity tokens

For cloud roles and internal APIs, prefer short-lived [OIDC tokens](/build/agents-window/cloud-agent/identity) over long-lived keys in Secrets. A Cloud Agent can mint a Grok Build-signed JWT from a local socket and present it to AWS, GCP, Azure, Vault, or any OIDC verifier.

## Signed commits

Cloud Agents sign every commit with a HSM-backed Ed25519 key. On GitHub, these commits display a "Verified" badge so your team can confirm the commit came from Grok Build.

This works automatically for all Cloud Agents. No setup is required.

If your GitHub repository enforces branch protection rules that require signed commits, Cloud Agent PRs satisfy those rules without extra configuration.

### Commit author

On GitHub, Cloud Agents author and commit as `Cursor Agent <cursoragent@cursor.com>`, not as the person who started the agent. On GitLab, they commit as the project access token's bot user. See [GitLab commit author](/build/agents-window/integrations/gitlab#commit-author).

When Grok Build can look up the person who started the agent, it adds them to each commit as a `Co-authored-by` trailer. Agents started by service accounts, such as automations, don't get that trailer.

## Protected Git scopes

Team admins can lock a Git organization to your Grok Build organization so only your teams can start Cloud Agents on its repositories. See [Protected Git Scopes](/build/agents-window/enterprise/model-and-integration-management#protected-git-scopes).

## What you should know

1. Grant the Cursor GitHub App read-write access to the repos you want to edit. It uses that access to clone the repo and make changes.
2. Your code runs in isolated VMs on Grok Build's AWS infrastructure and is stored on VM disks while the agent is accessible.
3. The agent has internet access by default. You can configure [network egress controls](#network-access) for users, teams, and saved environments to restrict the domains the agent can access.
4. The agent auto-runs all terminal commands, letting it iterate on tests. This differs from the foreground agent, which requires user approval for every command. Auto-running introduces data exfiltration risk: attackers could execute prompt injection attacks, tricking the agent to upload code to malicious websites. See [OpenAI's explanation about risks of prompt injection for cloud agents](https://platform.openai.com/docs/codex/agent-network#risks-of-agent-internet-access).
5. If privacy mode is disabled, Grok Build collects prompts and dev environments to improve the product.
6. If you disable privacy mode when starting a cloud agent, then enable it during the agent's run, the agent continues with privacy mode disabled until it completes.

## Data retention

Cloud Agents store two types of data for every run:

* **Conversation history.** The prompts, model responses, tool calls, and demo artifacts that make up the agent's transcript. This is the data you see when you open an agent on the web or from a desktop client.
* **Environment snapshots.** Encrypted point-in-time copies of the virtual machine disk. Snapshots let you customize VM environments and allow agents to start or resume without recloning the repository or running the setup again.

Conversation history is kept indefinitely by default so you can revisit and resume past runs. Environment snapshots are stored for a maximum of **30 days** of inactivity. Each time an agent starts or resumes from a snapshot, its expiry extends for another 30 days. Once a snapshot goes unused for 30 days, it's deleted automatically, regardless of plan or policy.

You can use the [Delete Agent API](/build/agents-window/cloud-agent/api/endpoints#delete-an-agent-permanently) to explicitly delete a cloud agent's conversation history. This endpoint removes the conversation transcript and its artifacts. It doesn't delete environment snapshots, which can't be deleted on demand and instead follow the retention window above.

### Cloud Agent retention policies

> [!NOTE]
>
> For custom retention windows, [contact sales](https://cursor.com/contact-sales?source=docs-cloud-agent-retention).

Enterprise team admins can cap how long the team's Cloud Agent data is kept from **Team Settings** on the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents). The available windows are **Indefinite** and **90 days**.

When you set the policy to **90 days**:

* A background job deletes conversations older than the retention policy window.
* Environment snapshots continue to follow the rolling 30-day inactivity window.
* The policy applies to every agent run the team owns, including runs from saved environments and the [API](/build/agents-window/cloud-agent/api/v0).

Switching back to **Indefinite** stops further conversation deletions but doesn't restore data that's already been removed.

## Network access

Control which network resources your Cloud Agents can reach. These settings are available on the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents) for individual users, saved environments, and team admins. They apply to managed Cloud Agents. Runs on [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted#environments-on-self-hosted-machines) use the machine's own network, firewall, and proxy.

### Private network access

Cloud Agents do not need to run on your hardware to reach private resources. For services in a VPC or intranet, use Tailscale userspace networking, Cloudflare Tunnel, or a similar private-network client in the Cloud Agent environment. See [VPN configuration](/build/agents-window/cloud-agent/vpn) for setup.

For private GitHub Enterprise Server, GitLab Enterprise, source control APIs, package registries such as Artifactory or Nexus, and related webhook traffic, Enterprise teams can use [private connectivity](/build/agents-window/cloud-agent/private-connectivity) with AWS PrivateLink or Cloudflare Tunnel.

### Access modes

Three modes control outbound network access for Cloud Agents:

| Mode | Behavior |
| :--- | :------- |
| **Allow all network access** | Cloud Agents can reach any external host. No domain restrictions apply. |
| **Default + allowlist** | Cloud Agents can reach the [default domains](/build/agents-window/agent/security/run-modes#network-access) plus any domains you add to your allowlist. |
| **Allowlist only** | Cloud Agents can only reach the domains you explicitly add to your allowlist. |

> [!NOTE]
>
> Even in **Allowlist only** mode, a small set of domains remain accessible so Cloud Agents can function. These include Grok Build's own services and source control management (SCM) providers.

### Artifact uploads

Cloud Agents upload [artifacts](/build/agents-window/cloud-agent/capabilities#demos-and-artifacts) (screenshots, videos, and log references shown on PRs) to `cloud-agent-artifacts.s3.us-east-1.amazonaws.com`.

If you use **Default + allowlist** or **Allowlist only**, add the exact host to your allowlist so artifact uploads succeed. Don't broaden the entry to `*.s3.us-east-1.amazonaws.com`: the wildcard opens egress to every bucket in the region and creates an exfiltration path for a prompt-injected agent. Blocking the host disables uploads; agent sessions and other tool calls keep working.

### User-level settings

Individual users can configure their network access mode from the [Cloud Agents dashboard](https://grok.com/dashboard/cloud-agents) under the **Security** header. Your user-level setting applies to all Cloud Agents you create.

When you select a mode that includes an allowlist (**Default + allowlist** or **Allowlist only**), an allowlist configuration section appears below the setting where you can add your custom domains.

### Environment-level settings

Saved environments can have their own network access mode and allowlist. Use environment-level settings when one repo or repo group needs stricter egress than the rest of your team.

For example, you can keep a production-adjacent environment on **Allowlist only** while leaving a less sensitive environment on **Default + allowlist**. Agents that use the stricter environment inherit those restrictions.

Environment-level settings include two inheritance options:

| Mode | Behavior |
| :--- | :------- |
| **Inherit settings** | Uses the applicable user or team network access setting. |
| **Inherit settings + environment allowlist** | Uses the applicable user or team setting and adds domains from the environment allowlist. |

You can also set an environment directly to **Allow all network access**, **Default + allowlist**, or **Allowlist only**.

### Team-level settings

Team admins can set a default network access mode for the entire team from the same dashboard. The team-level allowlist is the same allowlist that admins configure for the [sandbox default network allowlist](/build/agents-window/agent/security/run-modes#network-access). There is no separate allowlist to manage; one allowlist controls both Cloud Agent network access and the sandbox defaults.

When a team-level setting exists and isn't locked:

* If an environment defines its own mode, the **environment setting applies** to agents that use that environment.
* If an environment inherits settings and a user has configured their own setting, the **user setting takes precedence**.
* If neither the environment nor the user has configured a setting, the **team default applies**.

### Locking the setting (Enterprise)

> [!NOTE]
>
> Locking is available for Enterprise teams only.

Enterprise team admins can lock the network access setting using the **Lock Network Access Policy** option. When locked:

* The team-level setting applies to every member, regardless of their individual preference.
* Users cannot override the locked setting from their own dashboard.
* The team-level setting overrides a saved environment that sets its own network access mode. The environment's mode and allowlist can't open access the team setting blocks.

This gives admins full control over network access for managed Cloud Agents across the organization. A locked setting doesn't reach Self-Hosted Machines, including runs routed there by **Require self-hosted and personal machines**.

### Relationship to sandbox network policy

The "Default" domains in the **Default + allowlist** mode are the same [default network allowlist](/build/agents-window/agent/security/run-modes#network-access) used by the desktop Agent's sandbox. The team-level allowlist is also shared: when an admin configures an allowlist on the dashboard, it applies to both Cloud Agent network access and the [sandbox network policy](/build/agents-window/reference/sandbox).

## Egress IP ranges

Cloud Agents make network connections from specific IP address ranges when accessing external services, APIs, or repositories.

### API endpoint

The IP ranges are available via a [JSON API endpoint](/build/agents-window/ips.json):

```bash
curl /build/agents-window/ips.json
```

#### Response format

```json
{
  "version": 1,
  "modified": "2025-09-24T16:00:00.000Z",
  "cloudAgents": {
    "us3p": ["100.26.13.169/32", "34.195.201.10/32", "..."],
    "us4p": ["54.184.235.255/32", "35.167.37.158/32", "..."],
    "us5p": ["3.12.82.200/32", "52.14.104.140/32", "..."]
  },
  "gitEgressProxy": ["184.73.225.134/32", "3.209.66.12/32", "52.44.113.131/32"]
}
```

* **version**: Schema version number for the API response
* **modified**: ISO 8601 timestamp of when the IP ranges were last updated
* **cloudAgents**: Object containing IP ranges, keyed by cluster
* **gitEgressProxy**: IP addresses used by the [git egress proxy](#git-egress-proxy-and-ip-allow-list)

IP ranges published in [CIDR notation](https://en.wikipedia.org/wiki/Classless_Inter-Domain_Routing). You can use an online conversion tool to convert from CIDR notation to IP address ranges if needed.

### Using the IP ranges

These published IP ranges may be used by Cloud Agents to:

* Clone and push to remote repositories (unless using the [git egress proxy](/build/agents-window/integrations/github#ip-allow-list-configuration))
* Download packages and dependencies
* Make API calls to external services
* Access web resources during agent execution

If your organization uses firewall rules or IP allowlists to control network access, you may need to allowlist these IP ranges to ensure Cloud Agents can properly access your services.

**Important considerations:**

* These IP addresses change from time to time for scaling and operational needs.
* Don't use an IP allowlist as your primary security mechanism.
* If you must use these IP ranges, monitor the JSON API endpoint regularly.

### Git egress proxy and IP allow list

Grok Build supports a similar but distinct feature to [use a git egress proxy for IP allow lists](/build/agents-window/integrations/github#ip-allow-list-configuration). This proxy routes all git traffic through a narrower set of IPs and works across all git hosts, including GitHub, GitLab, Azure DevOps, and Bitbucket. Only git traffic uses the proxy. Other requests from the agent, including GitHub API calls and `gh`, come from the [Cloud Agent ranges](#api-endpoint).

For git hosts, use the IP allow list configuration described in the link above, as it integrates directly with the Cursor GitHub App.

If you need to add the proxy IPs directly to an allowlist, use these addresses:

```text
184.73.225.134
3.209.66.12
52.44.113.131
100.63.97.141
100.63.144.57
18.210.232.136
3.208.51.163
3.224.130.48
3.234.118.132
34.197.19.148
34.198.251.120
34.199.187.247
35.170.160.152
44.215.226.85
52.202.172.69
54.81.109.217
54.204.61.44
54.236.99.119
67.202.63.191
184.193.125.229
184.193.223.40
184.194.140.210
184.194.175.144
184.194.208.56
```

> [!NOTE]
>
> The 21 addresses from `100.63.97.141` through `184.194.208.56` are allocated but not yet serving traffic. They are published ahead of time so you can add them to your allowlist before they go into use. They are not yet returned by the [API endpoint](#api-endpoint) above.

### Origin IPs

If your team uses Cloud Agents alongside [Origin](/build/agents-window/origin), allowlist these additional IPs on top of the git egress proxy IPs above:

```text
34.192.39.182
50.16.106.255
44.217.29.124
3.223.245.201
54.164.185.10
34.194.133.23
35.170.116.221
```

> [!NOTE]
>
> These IP addresses are stable. If the list ever changes, teams using IP allow
> lists will get advance notice before any address is added or removed.

> [!NOTE]
>
> Enterprise customers with private GitHub Enterprise Server or GitLab Enterprise deployments can use [private connectivity options](/build/agents-window/cloud-agent/private-connectivity), so Cloud Agents and Bugbot can access private source control systems.
