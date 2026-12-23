#### Teams

# Get started

## Grok Build for Teams

Grok Build works for individuals and teams. The Teams plan provides tools for organizations: SSO, team management, access controls, and usage analytics.

## Creating a team

Create a team by following these steps:

1. **Set up Teams plan**

   To create a Team, follow these steps:

   1. **For new users**: [Create a new account and team](https://cursor.com/team/new-team)
   2. **For existing users**: Go to your [dashboard](/build/agents-window/account/teams/dashboard) and click "Upgrade to Teams"

2. **Enter Team details**

   Select a Team name and billing cycle

3. **Invite members**

   Invite team members. User counts are prorated - you only pay for the time users are members.

   You can opt in to domain matching so teammates with verified, matching email domains can join your team without an invite. Configure it in [team settings](https://grok.com/dashboard/workspace-settings).

4. **Enable SSO (optional)**

   Enable [SSO](/build/agents-window/account/teams/sso) for security and automated onboarding.

## FAQ

**My team uses ZScalar / a proxy / a VPN, will Grok Build work?**

Grok Build uses HTTP/2 by default. Some proxies and VPNs block this.

Go to **Grok Build Settings > Network**, then set `HTTP Compatibility Mode` to `HTTP/1.1`.

**How can I purchase licenses for my company?**

Grok Build bills per active user, not seats. Add or remove users anytime - new members are charged pro-rata for their remaining time. If a removed user has used any credits, their seat remains occupied until the end of the billing cycle.

Your renewal date stays the same. See [Team pricing](/build/agents-window/account/teams/pricing) for rates.

**How can I set up a team when I'm not using Grok Build?**

Set yourself as an [Unpaid Admin](/build/agents-window/account/teams/members) to manage without a license.

> [!WARNING]
>
> Teams need at least one paid member. You can set up, invite a member, then change your role before billing.

**How can I add Grok Build to my company's MDM?**

Download links for all platforms are on [the download page](https://cursor.com/downloads).

MDM instructions:

* [Omnissa Workspace ONE](https://docs.omnissa.com/bundle/MobileApplicationManagementVSaaS/page/DeployInternalApplications.html) (formerly VMware)
* [Microsoft Intune (Windows)](https://learn.microsoft.com/en-us/mem/intune-service/apps/apps-win32-app-management)
* [Microsoft Intune (Mac)](https://learn.microsoft.com/en-us/mem/intune-service/apps/lob-apps-macos-dmg)
* [Kandji MDM](https://support.kandji.io/kb/custom-apps-overview)

**Can I be a member of more than one team?**

On a Teams plan, a Grok Build account is one team at a time. Leave your current team before joining another. In an Enterprise Organization, you can belong to multiple teams in the same org, with a different role in each. See [Organizations](/build/agents-window/enterprise/organizations).
