#### Security

# Network controls

Grok Build has two kinds of network controls. The IP allowlist limits where your members can reach Grok Build from. Network access settings limit what agents can reach. Both are on the **Security** page of the organization or team [dashboard](https://grok.com/dashboard).

The IP allowlist and the team network access lists are available on Enterprise plans.

| Control | Direction | What it limits |
| :--- | :--- | :--- |
| **Ingress IP Allowlist** | Inbound | The addresses that can sign in to Grok Build and call it for your team. |
| **Network access control** | Outbound | The destinations that agents can connect to. |

These controls are separate from the firewall rules that let your network reach Grok Build. For those, see [Network configuration](/build/agents-window/enterprise/network-configuration).

## IP allowlist

The IP allowlist is a list of IP addresses and CIDR ranges. It doesn't take domain names. While it is enforced, Grok Build refuses the requests listed below unless they come from one of those addresses.

### What it applies to

An enforced allowlist refuses these requests from addresses outside the list:

* **Sign-in.** Signing in from the desktop app, the web, the TUI, and mobile, and refreshing an existing session.
* **The dashboard.** Viewing and changing team settings.
* **API requests.** Calls to the Grok Build API with a key or token that belongs to the team.
* **Trusted issuer exchanges.** Each [trusted issuer](/build/agents-window/security/trusted-issuers) token exchange, checked against the lists of the teams and organization of the member the token is for.
* **Cloud Agents.** Starting and managing Cloud Agents, and calling an automation's own webhook URL.

A person who belongs to more than one team is checked against each team's list.

A refused request returns `403` with a message that names the address and the team. If Grok Build can't read a list, the request returns `503` and can be retried. A member who opens Grok Build on the web from a blocked network sees a notice that their network is not on the team's IP allowlist.

### Set up the allowlist

1. **Add your addresses**

   Find **Ingress IP Allowlist**. Under **Allowed Addresses**, select **Add** or **New entry**. To add several together, use **Paste Addresses** or **Paste a list**. Enter one address or CIDR range per line, each optionally followed by a description.

2. **Check the list against your egress addresses**

   Compare the list with the egress addresses of your offices, VPN, CI, and integrations, and add any that are missing.

3. **Turn the list on**

   Turn on **Limit access by IP address**. A new list has **Shadow mode** on, which still allows requests from addresses outside the list. To enforce the list, turn off **Shadow mode** and confirm with **Enforce**. From then on, the requests listed under [What it applies to](#what-it-applies-to) are refused from addresses outside the list, for every member of the team, including you.

Entries follow these rules:

* IPv4 and IPv6 addresses and CIDR ranges are accepted, for example `203.0.113.0/24`.
* A list holds up to 1,000 entries. Each can carry a description.
* A range that covers every address, such as `0.0.0.0/0` or `::/0`, isn't allowed. Turn the list off to allow every address.
* A list that is on but has no entries doesn't apply, and every address is allowed.

To read or replace a team's allowlist programmatically, use the [Admin API](/build/agents-window/account/teams/admin-api#ip-allowlist) (`GET /settings/ip-allowlist` and `PUT /settings/ip-allowlist`).

### Avoid locking yourself out

Grok Build checks your own address when you save. If enforcing the list would block the address you're saving from, the save is refused. Add your address first.

That check covers only the admin who saves. Before you turn the list on, account for everyone else:

* **Remote and traveling members.** Include your VPN or secure web gateway egress addresses, and require members to connect through them.
* **Automation.** Include the addresses of CI runners, scripts, and servers that call Grok Build with a team API key or service account.
* **Trusted issuers.** Include the servers of any [trusted issuer](/build/agents-window/security/trusted-issuers) that exchanges tokens for your members.
* **A second admin on a second network.** Keep one who can change the list if your primary egress address changes.

If members are blocked after you turn the list on, an admin on an allowed address can edit the list or turn off **Limit access by IP address**.

### Organization IP allowlist

An organization can set one IP policy for every team linked to it. Organization admins manage it on the organization's **Security** page.

While the organization's policy is on and enforced, it replaces each team's own allowlist. Team admins then see it as a read-only **Organization IP Allowlist** and can't change it from the team.

### Origin

An enforced allowlist also covers Origin: git over SSH and HTTPS, the [Origin API](/build/agents-window/api/origin), [Origin MCP](/build/agents-window/api/origin/mcp), and file downloads. Origin checks requests against these lists:

* **The owning team's list.** A request must pass the list of the team that owns the repository or namespace it names.
* **The requester's own list.** Requests from a team's members and service accounts must also pass that team's own list, wherever they go. Git over SSH and HTTPS checks only the owning team's list.

A refused Origin API request returns `PermissionDenied` (HTTP 403), as does one whose address Origin can't determine. If Origin can't read a list, it applies the last copy it read for up to ten minutes, then refuses the requests that list checks. Requests from Grok Build's own services, such as Cloud Agents on Grok Build's network, aren't checked.

To let installed apps through from their own servers, turn on **Trust IP addresses declared by installed apps**. The team's list then also admits an installation access token or an installation user token calling from an egress IP range its app declares. This covers every app installed on the team's namespace, including apps installed later. It applies to the team's own list only, and not to other credentials, [Get Repo Tarball](/build/agents-window/api/origin#get-repo-tarball), or file downloads.

## Agent network access

Agents run commands that make network requests. Network access settings decide which destinations those commands can reach. They apply in two places: the sandbox that runs agent commands in Grok Build and the legacy CLI (`cursor-agent`), and the egress proxy in front of Grok Build-hosted Cloud Agents. They don't configure the Grok Build Terminal UI (`grok`), which uses `[sandbox]` in [`config.toml`](/build/settings/reference#sandbox-configtoml).

### Team lists

Enterprise team admins manage these lists under **Network access control** on the team's **Security** page:

| List | Applies to | Effect |
| :--- | :--- | :--- |
| **Sandbox allowed destinations** | Commands agents run in Grok Build and the legacy CLI (`cursor-agent`) | If you add any, agents can reach only these destinations, instead of Grok Build's default list and members' own lists. |
| **Blocked domains and IPs** | The sandbox | Always blocked, even if allowed elsewhere. Cloud Agents don't use this list. |
| **Cloud agent allowed destinations** | Grok Build-hosted Cloud Agents | Applied at the Cloud Agent's egress proxy. An entry can allow a public IPv4 address or range on one port. |

The lists may also be labeled **Sandbox Allowed Destinations**, **Cloud Agent Egress Allowed Destinations**, and **Blocked Domains/IPs**.

**Cloud agent egress uses the sandbox allowlist** makes Cloud Agents use the sandbox list. Turn it off to give Cloud Agents their own list.

A command that a member approves for full network access skips the team's lists. To stop members from approving that, restrict the available [run modes](/build/agents-window/agent/security/run-modes#team-controls).

### Cloud Agent access modes and locking

Cloud Agents also have a network access mode. For the team, **Network access policy** offers **Allow all network access**, **Defaults + team allowlist**, and **Team allowlist only**. **Team allowlist only** is available on Enterprise plans. Members and saved environments get the same choices for their own allowlists.

**Lock network access policy** applies the team setting to every member and every saved environment, so neither can override it. On Enterprise teams the lock is on unless an admin turns it off. On other teams, a member's or environment's setting takes precedence over the team default unless an admin turns the lock on.

See [Cloud Agent network access](/build/agents-window/cloud-agent/security-network#network-access) for each mode, the precedence rules, and locking.

### Organization network blocklist

Organization admins can keep one blocklist for every team in the organization. Grok Bot computers and Grok Build-hosted Cloud Agents block the domains on the list. To block by address in the sandbox, use a team's **Blocked domains and IPs** list.

On the organization's **Security** page, import a `.txt` file with one domain per line under **Network blocklist**, then turn on **Enforce network blocklist**.

While **Enforce network blocklist** is on, the list applies to every team's Grok Bot computers and Grok Build-hosted Cloud Agents. It applies in addition to each team's own blocked sites. Team admins see it as **Organization network blocklist** and can't remove its entries.

For Cloud Agents, keep these limits in mind:

* **New agents only.** New, forked, and recreated Cloud Agents apply the list. Running agents keep the policy they started with.
* **Hostname matching.** When a team allows all network access, Cloud Agents match blocked sites by hostname. Use **Team allowlist only** when you need a strict boundary.

#### File format and limits

The file is plain UTF-8 text with up to 50,000 domains, one per line. It can be up to 8 MB.

* **Subdomains.** Each domain also blocks all of its subdomains. A leading `*.` is optional and means the same thing.
* **Plain domain names only.** Write `example.com`, not `https://example.com`. Schemes, URL paths, and underscores are rejected.
* **Comments.** A line that starts with `#` is a comment. To add a note after a domain, put a space before the `#`. A comment can be up to 200 characters.

```text
# Phishing domains
example.com
*.example.net # covers example.net too
```

One invalid line rejects the whole file. The error lists the problems by line.

To update the list, upload the full file again. Each upload replaces the previous list.

#### Browse the list

To read the saved list without downloading it, select **View** on the **Browse entries** row under **Network blocklist**. The view is read-only and shows 50 entries per page, each with its line number in the file, the entry, its kind, and its comment. It also shows how many entries the list holds and when the list was last updated.

* **Search.** Finds entries and comments that contain your text.
* **Filter.** Under **Kind**, choose **Hosts** or **IP addresses**. The count then shows how many entries match.

Anyone who can open the organization's **Security** page can browse the list: org admins, and members whose organization-level role includes [**Manage security settings**](/build/agents-window/enterprise/custom-roles#organization-scopes). To download the list or import a new one, use the **Blocklist file** row.

### Self-hosted machines

These settings apply to Grok Build-hosted Cloud Agents. Agents on [Self-Hosted Machines](/build/agents-window/cloud-agent/self-hosted) use the machine's own network, firewall, and proxy.

## Related

* [Cloud Agent network access](/build/agents-window/cloud-agent/security-network#network-access)
* [Sandbox network access](/build/agents-window/agent/security/run-modes#network-access)
* [Network configuration](/build/agents-window/enterprise/network-configuration)
* [Private connectivity](/build/agents-window/cloud-agent/private-connectivity)
* [Security overview](/build/agents-window/security)
