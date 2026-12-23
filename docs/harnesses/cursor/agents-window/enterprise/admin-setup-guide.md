#### Enterprise

# Admin setup guide

Grok Build is designed with enterprise rollouts in mind. On the [Grok Build Admin Dashboard](https://grok.com/dashboard), you'll find everything you need to manage Grok Build usage for your organization.

Grok Build is highly configurable. Grok Build recommends exploring the full [Enterprise Docs](/build/agents-window/enterprise) for a comprehensive understanding of how you can govern and safeguard your team's Grok Build usage.

This page serves as a brief digest of key actions Grok Build recommends taking to set up your Org in Grok Build.

## Understand Grok Build's security processes & certifications

* [Review the Trust Center](https://trust.cursor.com/) for information on audits, certifications, policies and subprocessors
* Read [Grok Build's security brief](https://cursor.com/security)

## Set up identity and access

1. Complete [SSO](/build/agents-window/account/teams/sso) with Okta, Entra, or any SAML 2.0 provider
2. Optionally enable [SCIM](/build/agents-window/account/teams/scim) for automated provisioning
3. Optionally [configure Organizations, Teams & Groups](/build/agents-window/enterprise/organizations) if further organization beyond a single Team is necessary. Grok Build recommends consulting with your account team for guidance on the ideal org setup for your needs.

## Connect your Git platform

Before anyone can start a Cloud Agent from a repository, a Grok Build account admin needs to connect source control for the account. Set up [GitHub (Cloud and Enterprise Server)](/build/agents-window/integrations/github), [GitLab (Cloud and Self-Hosted)](/build/agents-window/integrations/gitlab), [Bitbucket Cloud](/build/agents-window/integrations/bitbucket), or [Azure DevOps](/build/agents-window/integrations/azure-devops).

## Deploy and monitor

1. Deploy Grok Build and configure [MDM policies](/build/agents-window/enterprise/deployment-patterns#mdm-configuration) for managed devices and extensions
2. [Configure AllowedTeamIDs via MDM](/build/agents-window/enterprise/identity-and-access-management#allowed-team-ids), to restrict personal Grok Build account use on company devices
3. Use the [Dashboard](/build/agents-window/account/teams/dashboard) to monitor usage and set alerts
4. For a deeper security pass, follow [Security and Privacy Hardening](/build/agents-window/enterprise/security-hardening)

## Enable suggested features for your team

* Enable [browser automation](/build/agents-window/agent/tools/browser#enabling-browser-for-enterprise) for built-in agent browser testing
* For JetBrains IDEs (IntelliJ, and others), install the [Grok Build Agent via ACP](/build/agents-window/integrations/jetbrains). This is included with Grok Build and does not require a separate JetBrains AI license

## Related

* [Enterprise overview](/build/agents-window/enterprise)
* [Identity and Access Management](/build/agents-window/enterprise/identity-and-access-management)
* [Deployment patterns](/build/agents-window/enterprise/deployment-patterns)
* [Security and Privacy Hardening](/build/agents-window/enterprise/security-hardening)
