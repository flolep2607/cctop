#### Enterprise

# Compliance and monitoring

Compliance requires visibility into who did what, when, and why. Use audit logs, AI code tracking, and Grok Build's certifications to meet regulatory requirements.

## Audit logs

Audit logs record who changed what in your team and organization: sign-ins, membership, roles, API keys, settings, integrations, Cloud Agent environments, Grok Bot configuration, and Origin repositories. Every event records the time, and names the actor, client IP, and product surface when a request carried them. Payloads carry identifiers, names, and changed settings, never prompts, agent output, generated code, or credentials. Audit logs are available on the [Enterprise plan](https://cursor.com/contact-sales?source=docs-audit-logs).

### What is not logged

* Agent responses, prompts, and generated code. Use [hooks](/build/agents-window/hooks) to log development activity.
* Grok Bot actions such as shell commands and browser navigation. Those are [Action Recording](/grok-bot/security/logging-and-audit#action-recording) events, delivered over [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export).
* Cloud Agent automation runs. `grok_bot_routine` covers Grok Bot routines only.
* Failed sign-in attempts. `login` records successful sign-ins.
* Secret values. `cloud_agent_secret` records the secret name and scope, `cloud_agent_secret_read` records only a count, and `grok_bot_resource` records a Bot secret's name.

### Log format

The Admin API returns one flat object per event:

```json
{
  "event_id": "8a1f0f0e-0d1b-4c7e-9b3a-2f6e1c9d4a55",
  "timestamp": "2026-09-14T18:30:45.123Z",
  "team_id": "12345",
  "ip_address": "203.0.113.42",
  "user_email": "alice@company.com",
  "event_type": "add_user",
  "application_type": "cursor",
  "event_data": {
    "user_email": "bob@company.com",
    "role": "member",
    "source": "invite",
    "invited_by_email": "alice@company.com",
    "invite_id": "3f9a1c2b"
  }
}
```

| Field | Meaning |
|---|---|
| `event_id` | UUID for one event. It doesn't group related events. |
| `timestamp` | When the action happened, in UTC. |
| `team_id` | Team the event belongs to, as the numeric team ID (for example `"12345"`). It's the same value as `teams[].teamId` in [`GET /organizations/members`](/build/agents-window/account/organizations/organization-admin-api#list-organization-members). Only the organization endpoint returns it, and it's empty for organization-level events. |
| `ip_address` | Client IP of the request. |
| `user_email` | The actor. Members appear as their email. `Api Key: <name>` is an API key with no associated user, `Bot: <owner email>` is a Grok Bot acting during its owner's turn, `SCIM` is a membership change driven by your identity provider, and on Origin events `App: <id>` or `Service Account: <id>` is an installed app or service account acting on its own. When no actor was identified, Grok Bot events show `System` and other events show `unknown`. Changes Grok Build Support makes on your behalf appear as `hi@cursor.com` or `Cursor`. The email is captured when the event is written. Later changes, such as a directory-sync rename, don't update past events. It isn't unique either, so don't use it as a stable user key. On Origin events, use `user_id` instead. The API `users` filter matches it exactly and is case-sensitive. |
| `user_id` | On Origin events, the actor's public `user_…` ID, the same form [`GET /teams/members`](/build/agents-window/account/teams/admin-api#get-team-members) returns as `id`. Empty when the actor isn't a user, such as an app, service account, Admin API key, the system, or Grok Build Support. Empty on rows written before the field existed; older rows aren't backfilled. |
| `event_type` | One of the values in [Event types](#event-types). |
| `application_type` | `grok_bot` for Grok Bot; `cursor` for Grok Build desktop, iOS, CLI, the Agent SDK, [the web app](https://cursor.com), and the Admin API. Empty when the application can't be determined and on rows written before the field existed. |
| `event_data` | Event-specific fields. `old_value` and `new_value` come back as parsed JSON when the stored value is JSON, otherwise as a string. |

Streamed events use the raw message shape. The envelope fields are the same, the event id and timestamp sit under `metadata.id` and `metadata.timestamp`, and the event-specific fields sit under a key named after the event type. Streamed messages also carry `metadata.context` (`request_id`, the actor's `auth_id` at `metadata.context.auth_id`, and the `ghost_mode` and `privacy_mode` flags in effect) and `customer_actor_display`, which is `Cursor Support` when Grok Build Support acted for you, `<email> (performed via App: <id>)` or `<email> (performed via Service Account: <id>)` when a member acted through an app installation or service account on Origin, and empty otherwise. The REST audit log endpoints don't return `auth_id`:

```json
{
  "metadata": { "id": "8a1f0f0e-0d1b-4c7e-9b3a-2f6e1c9d4a55", "timestamp": "2026-09-14T18:30:45.123Z" },
  "team_id": "12345",
  "org_id": "678",
  "ip_address": "203.0.113.42",
  "user_email": "alice@company.com",
  "application_type": "cursor",
  "add_user": { "user_email": "bob@company.com", "role": "member", "source": "invite" }
}
```

Audit logs don't include OpenTelemetry trace or span ids. To group recorded Grok Bot actions by Bot or turn, use [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export#joining-sessions).

### Event types

Field names are keys in Admin API `event_data` and in the equivalent CSV or streamed payload. Values in parentheses are the possible `action` values or enumerations.

#### Authentication and membership

| `event_type` | When it fires | Fields |
|---|---|---|
| `login` | A member signs in | `success`, `login_type` (`LOGIN_TYPE_WEB`). Use `application_type` to tell the surface apart |
| `logout` | A member signs out or revokes their session | none |
| `add_user` | A member joins the team | `user_email`, `role`, `source` (how the member joined), `team_id`, `invited_by_email`, `invited_by_user_id`, `invite_id` |
| `remove_user` | A member is removed | `user_email` |
| `credentials_revoked` | Emitted with `remove_user`; records what happened to the removed member's access | `user_email`, `sessions` (`revoked`, `retained`, `revoke_failed`), `repo_grants` (`cleared`, `retained`), `cloud_agent_git_tokens` (`denied_on_next_use`, `retained`), `personal_api_keys` (`retained`) |
| `update_user_role` | A member's role changes | `old_role`, `new_role` (`OWNER`, `MEMBER`, `FREE_OWNER`; lowercase when Grok Build Support made the change), `user_email` |
| `authz_write` | A role or permission changes, including every custom role that is created, updated, or deleted and every custom role a member is given or loses. `rpc` names the change; see [Custom role events](#custom-role-events) | `rpc`, `actor_type`, `actor_id`, `custom_role_id`, `custom_role_name`, `custom_role_scopes`, `previous_custom_role_id`, `previous_custom_role_name`, `previous_custom_role_scopes`, `deleted`, `owner_type`, `owner_id`, `principal_type`, `principal_id`, `resource_type`, `resource_id`, `role`, `previous_role` |
| `invite_link` | An admin creates or revokes an invite link | `action` (`create`, `revoke`), `role`, `expires_in_seconds`, `invite_id`, `creator_email` |
| `invite_email_sent` | An invite email is sent | `recipient_email`, `role`, `invite_id`, `sender_email` |
| `privacy_mode` | Privacy Mode changes for a member or the team | `old_privacy_mode`, `new_privacy_mode`, `scope` (`user`, `team`) |
| `user_spend_limit` | A member's spending limit changes | `target_user_email`, `old_limit_cents`, `new_limit_cents` |

`credentials_revoked` with `sessions: retained` or `repo_grants: retained` means the member still belongs to another team in your organization, so their sessions and repository grants stay valid.

##### Custom role events

[Custom role](/build/agents-window/enterprise/custom-roles) changes are `authz_write` events. The dashboard lists them under **Members** as **Role or permission changed**, with a summary of the change. They're organization-level events, including changes to a role held on a team in the Organization: `team_id` is empty and they appear in the organization feed. `user_email` and `ip_address` are `unknown`. `actor_type` and `actor_id` identify who made the change, and `principal_type` and `principal_id` identify the member it applied to. Fields a change doesn't use are empty.

| `rpc` | When it fires | What the event records |
|---|---|---|
| `create_custom_role` | An org admin creates a role | The role's `custom_role_id`, `custom_role_name`, and `custom_role_scopes` |
| `update_custom_role` | A role's name, description, or scopes change. Saving without a change writes no event | The name and scopes before and after. The description isn't recorded |
| `delete_custom_role` | A role is deleted | One event for each member who held it, with `previous_custom_role_id` set to the role, then one for the role itself with `deleted` set to `true` and its last name and scopes |
| `assign_custom_role` | A member is given a custom role | `custom_role_id`, the member, the team or organization in `resource_type` and `resource_id`, and the role they held before in `previous_role` or `previous_custom_role_id` |
| `assign_member_roles` | A batch role change gives members a custom role. One event per member | The same fields as `assign_custom_role` |
| `clear_custom_role` | A member's custom role is removed | `previous_custom_role_id`, the member, and the team or organization |

#### API keys and service accounts

| `event_type` | When it fires | Fields |
|---|---|---|
| `team_api_key` | A team API key is created or revoked | `action` (`create`, `revoke`) |
| `user_api_key` | A user API key is created or revoked | `action` (`create`, `revoke`) |
| `organization_api_key` | An organization API key is created or revoked | `action` (`create`, `revoke`), `organization_id`, `api_key_id`, `api_key_name` |
| `service_account` | A service account is created, archived, or gets a spend limit | `action` (`create`, `archive`, `set_spend_limit`), `service_account_id`, `service_account_name`, `old_spend_limit_cents`, `new_spend_limit_cents` |
| `api_key` | A service account key is created, rotated, or rescoped | `action` (`create`, `rotate`, `update_repo_scope`), `service_account_id`, `service_account_name`, `api_key_id`, `repo_scope`, `repo_scope_enabled` |
| `cloud_agent_sub_token` | A service account key mints a delegated token for a member through `POST /v1/sub-tokens`. `user_email` is the key; the member is in the payload | `subject_user_email`, `service_account_id`, `api_key_id`, `ttl_seconds` |

To review one key's activity, go to the API Keys page and select **View audit logs** from the menu on the key's row or the service account's row. The audit log opens filtered to that key. The same page shows when each key was last used. See [Review key activity](/build/agents-window/security/api-keys#review-key-activity).

#### Team settings and integrations

| `event_type` | When it fires | Fields |
|---|---|---|
| `team_settings` | A team-wide setting changes, including changes made through the Admin API | `setting_name`, `old_value`, `new_value` |
| `team_rule` | A team rule is created, updated, or deleted | `action` (`create`, `update`, `delete`), `rule_id`, `rule_name`, `is_active`, `is_required` |
| `team_repo` | A repository is added to or removed from the [repository blocklist](/build/agents-window/enterprise/model-and-integration-management#repository-blocklist-and-allowlist), or its file patterns change, in the dashboard or through the Admin API | `repo_name`, `action` (`create`, `delete`, `update_settings`), `metadata` |
| `team_command` | A custom command is created, updated, or deleted | `action` (`create`, `update`, `delete`), `command_id`, `command_name`, `is_active` |
| `team_hook` | A team hook is created, updated, or deleted. The payload includes the hook's script or prompt text | `action` (`create`, `update`, `delete`), `hook_id`, `hook_step`, `hook_type` (`command`, `prompt`), `script_name`, `operating_systems`, `is_active`, `script_content`, `prompt_content`, `prompt_model` |
| `mcp_server_config` | A user or team MCP server is configured | `action` (`create`, `update`, `rename`, `delete`), `server_name`, `server_type` (`HTTP`, `STDIO`), `scope` (`user`, `team`) |
| `mcp_authentication` | A member authenticates to, disconnects from, or removes an account for an MCP server. An empty `action` means `authenticate` | `server_name`, `scope` (`user`, `service_account`), `service_account_id`, `action` (`authenticate`, `revoke`, `remove_account`) |
| `mcp_allowlist_rule` | An MCP allowlist rule is added, changed, or removed, one event per rule. Command arguments, URL credentials and query strings, environment values, headers, and tokens aren't recorded | `action` (`add`, `update`, `remove`, `bulk`), `scope` (`team`, `group`), `group_id`, `group_name`, `source` (`settings`, `plugin_server_access`, `import`), `rule_kind` (`server`, `pattern`, `builtin`), `server_name`, `server_type` (`url`, `command`, `builtin`), `server_target`, `old_applies_to`, `new_applies_to` (`local`, `cloud`, `local_and_cloud`, `off`), old and new tool access per surface (`all`, `reads`, `custom`, `off`), and `rules_added`, `rules_updated`, `rules_removed` for `bulk` |
| `mcp_access_setting` | A team or group MCP access setting changes, one event per setting | `setting` (`allowlist_enforcement`, `cloud_agent_allowlist`, `mcp_servers`, `user_mcp_extensions`, `user_mcp_network_denylist`, `require_team_network_allowlist`, `builtin_tool`), `scope`, `surface` (`local`, `cloud`, `local_and_cloud`), `old_value`, `new_value` (`on`, `off`, `unset`), `tool` for `builtin_tool` (`browser_automation`, `computer_use`, `admin_cloud_agent_runs`), and added and removed counts and entries for `user_mcp_network_denylist` |
| `slack_account_link` | A member links or relinks their Slack account | `action` (`link`, `relink`), `slack_team_id`, `slack_user_id`, `workspace_changed` |
| `team_marketplace` | An admin creates, updates, or deletes a plugin marketplace, or adds, removes, pins, links, or reconfigures its plugins | `action`, `marketplace_id`, `marketplace_name`, `plugin_id`, `plugin_name`, plus before and after values for the changed install mode, access groups, or source repository |
| `team_data_export_download` | An admin requests a download link for a team data export. The request is recorded, not the download | `task_handle`, `url_ttl_seconds` |

`setting_name` on `team_settings` names the setting. Common names, not an exhaustive list:

| Category | Setting names |
|---|---|
| Spending limits | `team_hard_limit_dollars`, `team_hard_limit_per_user_dollars`, `per_user_monthly_limit_dollars`, `admin_only_usage_pricing` |
| Team | `team_admin_settings`, `team_name`, `default_member_billing_tier` |
| Access controls | `scim_require_user_directory`, `domain_join`, `require_private_workers`, `dashboard_analytics_requires_admin`, `mcp_allowlist_import`, `no_zdr_model_consent` |
| Network egress | `network_allowlist`, `network_denylist`, `cloud_agent_egress_allowlist`, `mirror_sandbox_allowlist_for_egress`, `cloud_agent_egress_protection_mode`, `lock_egress_protection_mode`, `sandbox_networking`, `mcp_server_network_allowlists` |
| Origin | `origin_disabled` |
| Slack defaults | `slack_default_repo`, `slack_default_branch`, `slack_default_model`, `slack_share_summary`, `slack_share_summary_in_external_channel` |

SSO and organization-level domain join changes are `organization_identity_provider` events. Setting changes applied through [Agentic settings](/build/agents-window/account/teams/agentic-settings#audit-log) carry a `(Cloud Agent)` qualifier and approval metadata.

#### Directory groups and organizations

| `event_type` | When it fires | Fields |
|---|---|---|
| `create_directory_group` | A directory group is created | `directory_group_id`, `metadata` |
| `update_directory_group` | A directory group is renamed or updated | `directory_group_id`, `old_value`, `new_value` |
| `update_directory_group_permissions` | A directory group's permissions change | `directory_group_id`, `directory_group_name`, `old_value`, `new_value` |
| `delete_directory_group` | A directory group is deleted | `directory_group_id` |
| `add_user_to_directory_group` | A member is added to a directory group, including by SCIM | `directory_group_id`, `user_email` |
| `remove_user_from_directory_group` | A member is removed from a directory group, including by SCIM | `directory_group_id`, `user_email` |
| `organization_group` | An organization group is created or deleted | `action` (`create`, `delete`), `organization_group_id`, `organization_group_name` |
| `organization_group_settings` | An organization group's name, visibility, spending limit, or admin settings change | `organization_group_id`, `organization_group_name`, `setting_name`, `old_value`, `new_value` |
| `organization_group_anthropic_cyber` | An admin starts an organization group's application to Anthropic's Cyber Verification Program, or Anthropic's decision changes the group's status. Status changes come from a sync, so the actor is `System` | `action` (`enrollment_started`, `status_changed`), `organization_group_id`, `organization_group_name`, `previous_status`, `status` (`none`, `pending`, `active`, `rejected`) |
| `cyber_model_access` | A model settings change turns Cyber on or off for one or more models, in the team's settings or an organization group's. A member's Cyber access combines their team's and their groups' settings, so a removal here doesn't mean every member lost access | `organization_group_id` and `organization_group_name` (empty for the team's own settings), `enabled_models`, `disabled_models` |
| `organization_identity_provider` | SSO or domain join is turned on or off, or a domain is added or removed | `action` (`update_sso_settings`, `set_allow_domain_join`, `add_domain_join`, `remove_domain_join`), `organization_id`, `identity_provider_public_id`, `setting_name` (`allow_sso`, `allow_domain_join`; empty for per-domain changes), `old_value`, `new_value`, `domain` |
| `organization_team_settings_copy` | Selected settings are copied into a newly created organization team | `source_team_id`, `target_team_id`, `categories`, `outcomes` |
| `xai_team_link` | A SpaceXSI team link is confirmed | `action` (`confirm`), `organization_id`, `xai_team_id` |
| `xai_credit_transfer` | A SpaceXSI credit transfer completes | `action` (`complete`), `transfer_id`, `organization_id`, `xai_team_id`, `amount_cents` |

`organization_group`, `organization_group_settings`, `organization_group_anthropic_cyber`, `organization_team_settings_copy`, `xai_team_link`, and `xai_credit_transfer` are organization-level events, and so is `cyber_model_access` when it names an organization group. They have an empty `team_id` and appear in the organization feed, not in a team's feed.

#### Telemetry export and LLM gateway

| `event_type` | When it fires | Fields |
|---|---|---|
| `customer_telemetry_destination` | An OpenTelemetry export destination is created, updated, or deleted. Header values are never logged | `action` (`create`, `update`, `delete`), `destination_id`, `endpoint_url`, `enabled`, `metrics_enabled`, `logs_enabled`, `credentials_changed`, `enabled_families`, `disabled_families`, `content_prompts_enabled`, `content_responses_enabled`, `content_tool_io_enabled` |
| `customer_telemetry_content_opt_in` | The team turns conversation-content export on or off | `enabled` |
| `llm_gateway_settings` | LLM Gateway settings or credentials change. Credential values and endpoint URLs are never logged | `action` (`update`, `credential_create`, `credential_replace`, `credential_clear`), `changed_settings`, `enabled`, `audience`, `auth_mode`, `endpoint_families`, `credentials_changed` |

#### Bugbot

| `event_type` | When it fires | Fields |
|---|---|---|
| `bugbot_installation` | A GitHub installation is connected or disconnected | `action` (`connect`, `disconnect`), `installation_id`, `github_app_type` (`dotcom`, `enterprise`), `github_hostname` |
| `bugbot_installation_settings` | An installation-level setting changes | `installation_id`, `setting_name`, `old_value`, `new_value` |
| `bugbot_repo_settings` | A repository-level setting changes | `repo_url`, `repo_node_id`, `setting_name`, `old_value`, `new_value` |
| `bugbot_team_settings` | A Bugbot team setting changes | `setting_name`, `old_value`, `new_value` |
| `bugbot_team_rule` | A Bugbot rule is created, updated, or deleted | `action` (`create`, `update`, `delete`), `rule_id`, `rule_name`, `is_active`, `is_required` |
| `bugbot_bulk_repo_update` | Bugbot is enabled or disabled across many repositories at once | `installation_id`, `repos_updated`, `bugbot_enabled` |

#### Cloud Agents

| `event_type` | When it fires | Fields |
|---|---|---|
| `cloud_agent_secret` | A user or team secret is created, updated, or deleted | `action` (`create`, `update`, `delete`), `secret_name`, `scope` (`user`, `team`), `scoped_to_repos` |
| `cloud_agent_secret_read` | A Cloud Agent run or environment build loads an environment's secrets | `environment_id`, `secret_count` |
| `cloud_agent_user_settings` | A member's Cloud Agent settings change | `setting_name`, `old_value`, `new_value`, `source` (`ide`, `dashboard`, `slack`) |
| `cloud_agent_environment_settings` | An environment's network egress allowlist or mode changes | `environment_id`, `old_allowlist`, `new_allowlist`, `old_egress_mode`, `new_egress_mode`, `source` (`dashboard`, `agent`) |
| `automation` | An automation shared with the team is created, updated, turned on or off, or deleted. Private automations aren't recorded | `action` (`create`, `update`, `enable`, `disable`, `delete`), `automation_id`, `scope`, `enabled`, `changed_fields`, `trigger_types`, `action_types` |
| `cloud_agent_environment_lifecycle` | An environment is created, updated, or deleted | `environment_id`, `action` (`created`, `updated`, `deleted`), `source` (`dashboard`, `agent`), `repo_url`, `environment_name`, `snapshot_promoted_to_team` |
| `protected_git_scope` | A protected Git scope is created or deleted. `git_org_owner` is hashed | `action` (`create`, `delete`), `scope_id`, `git_org_owner`, `git_provider`, `user_id` |
| `protected_git_scope_access_check` | A member's access to a protected Git scope is allowed. `git_org_owner` is hashed | `git_org_owner`, `git_provider`, `result` (`allowed`), `reason`, `user_id` |

#### Remote control

[Remote Control](/build/agents-window/cloud-agent/mobile#remote-control) lets members control an agent on their computer from another device, such as a phone. Each `remote_control` event records one computer or device gaining or losing access. Payloads carry computer and device IDs and names, never prompts or agent output.

| `event_type` | When it fires | Fields |
|---|---|---|
| `remote_control` | A computer or device gains or loses Remote Control access. See the `action` table below | `action` (`computer_registered`, `computer_unregistered`, `controller_paired`, `controller_unpaired`, `controller_revoked`), `computer_id`, `computer_name`, `controller_id`, `controller_name`, `trigger` (`automatic`, `manual`), `target_user_id`, `target_user_email` |

| `action` | When it fires | Fields |
|---|---|---|
| `computer_registered` | A member turns on Remote Control for a computer, or the computer registers automatically. Registering a computer again adds no event | `computer_id`, `computer_name`, `trigger` |
| `computer_unregistered` | A member turns off Remote Control for a computer, or an admin revokes it. Revoking all of a member's devices adds one event per computer | `computer_id`, plus `computer_name` when an admin revokes it |
| `controller_paired` | A member approves a device, such as a phone, to control a computer | `computer_id`, `computer_name`, `controller_id`, `controller_name` |
| `controller_unpaired` | A device stops controlling one computer. The member removes it from the computer or the device, or an admin revokes it | `computer_id`, `controller_id` |
| `controller_revoked` | A member revokes a device from every computer it can control | `controller_id` |

`controller_id` is the thumbprint of the device's key. `computer_registered` goes to the team the member registered the computer under. `computer_unregistered`, `controller_paired`, and `controller_unpaired` go to every team the computer is registered in. `controller_revoked` goes only to the teams of computers the device could still control, and writes no event if there are none. Personal computers with no team log to the organization's log instead.

When an admin revokes a computer or device, the admin is the actor, and `target_user_id` and `target_user_email` name the member. Both fields are empty when members act on their own computers and devices. An organization admin's revoke writes one event to each affected team, or to the organization when no team is affected.

Admin changes to Remote Control settings are `team_settings` events with `setting_name` set to `remote_control_v2`. `old_value` and `new_value` are JSON objects. Saving without a change writes no event.

* **Organization settings** go to the organization. The objects hold `enabled`, `automaticRegistrationEnabled`, `enabledScope`, `automaticRegistrationScope`, `allowedTeamIds`, and `automaticRegistrationAllowedTeamIds`. Each scope is `off`, `selected_teams`, or `all_teams`, and its list of numeric team IDs appears only with `selected_teams`.
* **Settings for a team outside an organization** go to that team. The objects hold `enabled` and `automaticRegistrationEnabled`.

A missing key means the setting is unset, so its default applies: off on the Enterprise plan and on for other plans.

#### Grok Bot

Grok Bot payloads carry identifiers and changed field names, never content such as instructions, template bodies, Group Rule or Setup Script text, MCP URLs, or credentials.

| `event_type` | When it fires | Fields |
|---|---|---|
| `sand_onboarding` | Grok Bot is enabled or disabled for the team. `new_completed=true` means enabled | `old_completed`, `new_completed`, `source` |
| `grok_bot_created` | A Bot is created | `agent_id`, `name`, `source` (`direct`, `template`, `agent_sdk`, `system`), `template_id` |
| `grok_bot_lifecycle` | A Bot's profile, visibility, or primary status changes, it is published to or unpublished from the team, or it is deleted | `agent_id`, `action` (`update`, `rename`, `delete`, `visibility_changed`, `primary_bot_changed`, `published`, `unpublished`), `changed_fields`, `primary_bot_cleared`, `old_visibility`, `new_visibility` (`OWNER`, `TEAM`), `previous_agent_id` |
| `grok_bot_access_changed` | Member access to Grok Bot changes. Group lists are the post-change allowlist; empty when mode is `all` | `old_mode`, `new_mode` (`all`, `limited`), `old_group_ids`, `new_group_ids`, `old_group_names`, `new_group_names` |
| `grok_bot_team_setup_manifest` | A Team Setup manifest is saved or deleted | `action` (`save`, `delete`), `manifest_id`, `revision`, `entry_count`, `entry_ids` |
| `grok_bot_group_settings` | A group-owned Grok Bot setting changes | `group_id`, `group_name`, `setting_name`, `old_value`, `new_value` |
| `grok_bot_group_resource` | A Group Rule is created, updated, or deleted, or a Group Setup Script is saved or deleted | `group_id`, `group_name`, `resource` (`rule`, `setup_manifest`), `action` (`create`, `update`, `delete`, `save`), `resource_id`, `resource_name` |
| `grok_bot_resource` | A Bot template, room, or setup file is created, published, deleted, or changes visibility or membership; a Bot's secret is saved or deleted; or a file is uploaded to a Bot. For a secret, `resource_id` is its name, never its value; for a Bot file, it's the file name | `resource_type` (`room`, `template`, `setup_file`, `secret`, `bot_file`), `resource_id`, `action` (`create`, `delete`, `membership_changed`, `publish`, `visibility_changed`, `save`, `upload`), `visibility` (`TEAM`, `PUBLIC`), `previous_visibility`, `agent_id` (secrets and Bot files) |
| `grok_bot_sharing` | Who a Team Bot is shared with changes: its access list, or the Slack channels and workspaces it's shared in. One row lists every principal added, removed, or given a new role | `agent_id`, `action` (`access_list_updated`, `slack_sharing_updated`), `changes`, each with `principal_type` (`team`, `user`, `group`, `other_team`, `organization`, `slack_channel`, `slack_workspace`), `principal_id`, `user_email`, `previous_role`, `role` (`user`, `manager`) |
| `grok_bot_app` | A Bot's own Slack or Microsoft Teams app is installed, updated, or removed, or waits for a workspace or tenant admin to approve it | `agent_id`, `platform` (`slack`, `teams`), `action` (`install`, `install_requested`, `reinstall`, `reinstall_requested`, `uninstall`, `uninstall_unconfirmed`), `workspace_id`, `workspace_name` |
| `grok_bot_user_settings` | A member changes their own Auto-review approval mode or rules, links or unlinks a phone for texting their Bots, or turns **Route traffic through this computer** on or off. The desktop app reports the last one, so its `provenance` is `client`. Rule text and phone numbers aren't recorded | `setting` (`auto_review`, `phone`, `local_egress`), `action` (`update`, `link`, `unlink`, `on`, `off`), `previous_approval_mode`, `approval_mode` (`auto_review`, `read_only`, `run_everything`), `previous_allow_rule_count`, `allow_rule_count`, `previous_block_rule_count`, `block_rule_count`, `phone_last_four`, `provenance` |
| `grok_bot_skill` | A skill is added to, updated on, or removed from a shared Bot | `action` (`add`, `update`, `remove`), `agent_id`, `skill_slug` |
| `grok_bot_machine` | A local computer is registered or renamed | `action` (`register`, `rename`), `machine_id` |
| `grok_bot_vm` | A Grok Bot Computer is reset, recreated, upgraded, or killed. `target_user_*` name the member whose computer an admin acted on; empty for self-service | `action` (`image_update_completed`, `reset`, `force_recreate`, `upgrade_scheduled`, `upgrade_rescheduled`, `upgrade_cancelled`, `upgrade_completed`, `kill`), `operation_id`, `schedule_id`, `target_user_id`, `target_user_email`, `deleted_count` |
| `grok_bot_vm_bulk` | A bulk computer operation completes. Its child operations emit no rows | `action` (`bulk_recreate`, `bulk_kill`, `bulk_permanent_delete`, `bulk_delete_grok_bot_data`), `operation_id`, `target_count`, `succeeded_count`, `skipped_count`, `failed_count` |
| `grok_bot_routine` | A routine is created, updated, enabled, disabled, or deleted | `action` (`create`, `update`, `enable`, `disable`, `delete`), `automation_id`, `name`, `sand_agent_id`, `trigger_type`, `creation_source`, `enabled`, `previous_schedules` and `schedules` (the routine's cron expressions before and after the change, including any `CRON_TZ` prefix) |

Inference hook settings changes, denials, and failed checks have their own `inference_hooks_*` events, listed on [Grok Bot inference hooks](/grok-bot/inference-hooks#audit-log).

#### Origin

Origin events go to the team that owns the namespace or repository. Payloads carry identifiers, names, refs, and commit SHAs, never file contents or comment bodies. Every row includes `repo_namespace` and `repo_name` (or `namespace_slug` for namespace events).

| `event_type` | When it fires | Fields |
|---|---|---|
| `origin_repository_created`, `origin_new_repository_synced` | A repository is created on Origin, natively or by syncing from GitHub | `repo_uuid`, `repo_kind`, `mirror_status` (empty for native repositories) |
| `origin_repository_pushed` | Refs are pushed | `repo_uuid`, `ref_update_count`, `ref_updates` (each with `ref`, `before`, `after`, `forced`) |
| `origin_repository_pulled` | A member clones or fetches a repository. Background autofetches and app or service-account pulls are not recorded | `repo_uuid`, `transport` (`http`, `ssh`) |
| `origin_repository_metadata_updated` | The default branch changes | `repo_id`, `default_branch` |
| `origin_repo_access_changed` | A repository access grant is set or cleared | `repo_uuid`, `principal_kind` (`user`, `group`, `team_admins`, `team_members`), `principal_id`, `principal_display`, `operation` (`set`, `clear`), `policy_name`, `group_scope` (`org`, `team`) |
| `origin_change_created`, `origin_change_published`, `origin_change_head_ref_pushed`, `origin_change_base_ref_updated`, `origin_change_metadata_updated`, `origin_change_closed`, `origin_change_merged` | A change (pull request) is created, published, pushed to, retargeted, edited, closed, or merged | `repo_uuid`, `change_id`, `change_number`, `change_title`, `change_status`, `head_ref`, `base_ref`, `version_number`, `head_sha`; `merge_commit_sha` on merge; `ruleset_bypasses` when a merge skipped failing rules through a ruleset bypass, each with `ruleset_id`, `ruleset_name`, `rule_type`, and `bypass_mode` (`always` or `pull_request_only`) |
| `origin_change_approved` | A review approves a change | `repo_uuid`, `change_id`, `change_number`, `review_id`, `version_number`, `author_id`, `author_kind`, `verdict` |
| `origin_comment_created`, `origin_comment_updated`, `origin_comment_deleted`, `origin_comment_thread_resolved`, `origin_comment_thread_reopened` | A review comment is written, edited, or deleted, or its thread is resolved or reopened | `repo_uuid`, `change_id`, `change_number`, `thread_id`, `comment_id` |
| `origin_check_run_rerequested` | Someone asks an app to run a check again | `repo_uuid`, `check_run_id`, `check_run_name`, `head_sha` |
| `origin_namespace_created` | A namespace is created | `namespace_slug` |
| `origin_namespace_access_changed` | A namespace access grant is set or cleared, one row per grant | `namespace_slug`, `grant_id`, `principal_kind` (`user`, `group`, `team_admins`, `team_members`, `installation`, `app`, `service_account`), `principal_id`, `principal_display`, `operation` (`set`, `clear`), `policy_name`, `group_scope` |
| `origin_namespace_ssh_certificate_authority_added`, `origin_namespace_ssh_certificate_authority_removed` | An SSH certificate authority is added to or removed from a namespace | `namespace_slug`, `certificate_authority_id`, `certificate_authority_name`, `algo`, `fingerprint` |
| `origin_namespace_ssh_certificate_requirement_changed` | The namespace starts or stops requiring SSH certificates | `namespace_slug`, `require_certificates` |
| `origin_installation_created`, `origin_installation_updated`, `origin_installation_suspended`, `origin_installation_unsuspended`, `origin_installation_deleted` | An app installation on a namespace is created, is updated (repository selection, re-consent, or a namespace rename), is suspended or unsuspended, or is removed | `namespace_slug`, `installation_id`, `app_id`, `app_display_name`, `app_owner_namespace`, `repo_selection_mode`, `selected_repo_count` |

On the access-change events, the form of `principal_id` depends on `principal_kind`:

* `user`: the public `user_…` ID, the same form [`GET /teams/members`](/build/agents-window/account/teams/admin-api#get-team-members) returns as `id`.
* `group`: the group's `grp_…` `publicId`, the ID that Origin access grants use. It's set for deleted groups too.
* `team_admins` and `team_members`: the numeric team ID, the same value as the row's `team_id` and as `teams[].teamId` in [`GET /organizations/members`](/build/agents-window/account/organizations/organization-admin-api#list-organization-members).
* `installation`: the app installation's `i_…` ID.
* `app`: the app's `app_…` ID.
* `service_account`: the service account's `sa_…` ID.

Rows written before Grok Build switched to public IDs keep a numeric `principal_id` for users and groups, and aren't rewritten. Handle both forms when you read older events.

### Accessing audit logs

View audit logs in the [team dashboard](https://grok.com/dashboard/audit-logs). This requires an Enterprise plan and admin access. Filter by date range, event type, actor, or application, then export the filtered result to CSV. The export includes Application and User ID columns.

Pull audit logs programmatically with the Admin API:

* [`GET /teams/audit-logs`](/build/agents-window/account/teams/admin-api#get-audit-logs) with a Team API key returns one team's events.
* [`GET /organizations/audit-logs`](/build/agents-window/account/organizations/organization-admin-api#get-audit-logs) with an Organization API key (`auditlogs:read` or `admin:*` scope) returns events for every linked team plus organization-level events, or one team when you pass `teamId`.

Both endpoints default to the last 7 days, accept up to a 30-day window and 500 events per page, filter by `eventTypes` and `users`, and return events oldest first. Page through longer periods with consecutive windows.

### Streaming audit logs

Grok Build can stream your team's or organization's audit events to a Splunk HTTP Event Collector, Sumo Logic, an HTTPS webhook (including Cribl, SentinelOne, Rapid7, Cortex XDR, and Google Chronicle endpoints), or an S3 bucket. Every destination receives events in the raw message shape shown in [Log format](#log-format), including `application_type`, with batch framing suited to the destination (gzipped JSON Lines files on S3, HEC events for Splunk, newline-delimited JSON for webhooks, a JSON array per batch for Rapid7, and Cribl deliveries without `team_hook` script and prompt text when the acting member had Privacy Mode on). Contact [support@x.ai](mailto:support@x.ai) to set up streaming.

### Privacy mode

Privacy Mode doesn't suppress audit events. Administrative actions are recorded whether or not the acting member has Privacy Mode on, and payloads carry identifiers and setting values, never prompts, agent output, or generated code. The one payload with free text is `team_hook`, which includes the hook's script or prompt.

## Usage telemetry over OpenTelemetry

Audit logs cover administrative and security events. If you want usage or activity data instead, such as token, tool call, and cost metrics, API request and cloud agent logs, and recorded Grok Bot actions (with [Action Recording](/grok-bot/security/logging-and-audit#action-recording) enabled) delivered over OTLP to your own collector, use [OpenTelemetry Export](/build/agents-window/enterprise/opentelemetry-export). It's a separate pipeline from audit-log SIEM streaming and is available on the Enterprise plan.

## Using hooks for compliance logging

Audit logs track administrative actions, but some compliance requirements need logging of development activity. Use hooks to log:

### Prompts submitted hook

```bash
#!/bin/bash
input=$(cat)
prompt=$(echo "$input" | jq -r '.prompt')
user_id=$(echo "$input" | jq -r '.user_id')

# Log to your compliance system
curl -X POST "https://compliance.company.com/log" \
  -H "Content-Type: application/json" \
  -d "{\"type\":\"prompt\",\"user\":\"$user_id\",\"timestamp\":\"$(date -u +%Y-%m-%dT%H:%M:%SZ)\"}"

cat << EOF
{
  "continue": true
}
EOF
```

### Code generated hook

```bash
#!/bin/bash
input=$(cat)
file_path=$(echo "$input" | jq -r '.file_path')
edits=$(echo "$input" | jq -r '.edits')

# Log the code generation event (not the actual code)
curl -X POST "https://compliance.company.com/log" \
  -H "Content-Type: application/json" \
  -d "{\"type\":\"generation\",\"file\":\"$file_path\",\"timestamp\":\"$(date -u +%Y-%m-%dT%H:%M:%SZ)\"}"

exit 0
```

**Important:** Be careful logging actual code or prompts. They may contain sensitive information. Log metadata (who, when, what file) rather than content when possible.

See [Hooks](/build/agents-window/hooks) for hook implementation details.

## Certifications and compliance

Grok Build maintains compliance with industry standards, including SOC 2 Type II, GDPR, and more.

Access compliance documentation through the [Trust Center](https://trust.cursor.com/) including:

* SOC 2 reports
* Penetration test summaries
* Security architecture documentation
* Data flow diagrams

## Responsible disclosure

If you discover a security vulnerability in Grok Build, report it through the Grok Build responsible disclosure program:

Submit a report through the [public bug bounty program on HackerOne](https://hackerone.com/spacexsi) with the following information:

1. A detailed description of the vulnerability
2. Steps to reproduce the issue
3. Any relevant screenshots or proof of concept
