#### Security and privacy

# Compromised account

If you suspect someone has gained unauthorized access to your Grok Build account, act quickly to secure it.

## What are signs of unauthorized account access?

Watch for these warning signs:

* Unexpected usage or charges on your billing page
* Login notifications you don't recognize
* Settings or preferences you didn't change
* Team invitations you didn't send (for team admins)

## How do I secure my Grok Build account?

Start by securing your login method:

1. **For Google or GitHub login**: Change your password on that provider immediately. Enable two-factor authentication if you haven't already.
2. **For email magic link login**: Secure the email account used to log in. Change its password and enable two-factor authentication.

Next, sign out all active Grok Build sessions:

1. Open [grok.com/dashboard/my-settings?section=sessions](https://grok.com/dashboard/my-settings?section=sessions)
2. Under **Active Sessions** or **Sessions**, click **Sign out everywhere**
3. Select **Also revoke my personal API keys** if a Grok Build API key may be exposed
4. Confirm with **Sign out everywhere**

This signs your account out of every device and Grok Build client, including the desktop app, the TUI, mobile, and other browsers. **Keep this browser signed in** leaves your current browser session active so you can keep working in the dashboard.

To end one session instead, click **Revoke** next to it. Learn more in [Session management](/build/agents-window/security/sessions).

## What if I use SSO to log in?

If your organization uses single sign-on (SSO), contact your IT administrator. Your identity provider controls access to Grok Build. Ask them to:

* Revoke your active sessions in the IdP
* Check for suspicious login activity
* Reset your corporate credentials if needed

## Should I contact Grok Build support?

Contact support at [support@x.ai](mailto:support@x.ai) if you:

* See charges for purchases you didn't make
* Cannot regain access to your account
* Notice team members added without your knowledge (for admins)
* Believe your API keys were exposed

Include any relevant details: dates of suspicious activity, unexpected charges, or screenshots of unfamiliar settings.

## How do I check for unauthorized usage?

Review your account for signs of misuse:

1. Go to [grok.com/dashboard/billing](https://grok.com/dashboard/billing)
2. Check your invoices for unexpected charges
3. Review usage patterns for unusual activity
4. For team admins: check the member list for unfamiliar users

## What if my API keys were exposed?

If you suspect your own API keys (OpenAI, Anthropic, etc.) were leaked:

1. Revoke the compromised keys immediately on the provider's dashboard
2. Generate new keys
3. Update your Grok Build Settings with the new keys

Grok Build-provided API access is tied to your account. Securing your login method protects this access.

## Related

* [Privacy and data](/build/agents-window/help/security-and-privacy/privacy)
* [SSO and authentication](/build/agents-window/help/security-and-privacy/sso)
* [API keys](/build/agents-window/help/models-and-usage/api-keys)
