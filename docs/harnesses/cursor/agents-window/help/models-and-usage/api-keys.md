#### Models and usage

# Bring your own API key

You can add your own API keys so Grok Build uses your preferred AI models. Your provider (OpenAI, Anthropic, Google, and others) bills you directly for the model cost of those requests. On individual plans, this means unlimited AI messages at your own cost. On Teams and Enterprise plans, the [Grok Build Token Rate](/x-subscription/cursor-token-rate) still applies on models that include it. See [Does using my own API key count against my included usage?](#does-using-my-own-api-key-count-against-my-included-usage).

## How do I add an API key?

1. Open **Grok Build Settings** > **Models**
2. Find the provider you want (OpenAI, Anthropic, Google, Azure, or AWS Bedrock)
3. Paste your API key into the text field
4. Click **Save**

Grok Build now uses your key for that provider's models. They appear in the model picker. If a key is invalid or rejected by the provider, requests using that provider fail until you update or remove the key.

## What providers are supported?

* **OpenAI**: Standard, non-reasoning chat models. The model picker shows which OpenAI models are available.
* **Anthropic**: All Claude models available through the Anthropic API.
* **Google**: Gemini models available through the Google AI API.
* **Azure OpenAI**: Models deployed in your Azure OpenAI Service instance.
* **AWS Bedrock**: Use AWS access keys and secret keys in the IDE, or configure an IAM role in [Workspace Settings](https://grok.com/dashboard/workspace-settings?section=external-id) on the Grok Dashboard. Works with models available in your Bedrock configuration. See the [AWS Bedrock setup guide](/build/agents-window/customizing/aws-bedrock) for detailed instructions.

Custom API keys only work with chat models. Tab completion continues using Grok Build's built-in models.

## Does using my own API key count against my included usage?

It depends on your plan.

* **Individual plans (Premium, Super, and Ultra, and the legacy Pro, Pro+, and Ultra plans)**: No. Your provider bills you for the model cost, and those requests don't draw from your included usage or prepaid credit.
* **Teams and Enterprise plans**: Yes, for models that include the rate. Your provider still bills the model cost, and Grok Build charges nothing for it. Eligible third-party model requests carry the [Grok Build Token Rate](/x-subscription/cursor-token-rate) of $0.25 per million tokens (input, output, and cached), including requests made with your own key. Third-party models are exempt when their [cache-read price is strictly below $0.10 per million tokens across every pricing tier](/build/agents-window/models-and-pricing), including when you use your own key. The amount charged is the Grok Build Token Rate for those tokens, not the model cost you paid your provider, so you aren't billed twice for the same request.

On a team on The X Subscription, the Grok Build Token Rate for your own-key requests is paid from the team's prepaid credit. On a legacy Teams plan, it appears under **Other Models** on your [Billing](https://grok.com/dashboard/billing) page and draws from that included allowance; when the allowance runs out, requests keep working if on-demand usage is enabled and the team is billed the Grok Build Token Rate as on-demand usage. If on-demand usage is turned off, those requests stop until the next billing cycle. See [Usage-based charges](/build/agents-window/help/account-and-billing/overages) for how top-ups, on-demand usage, and spend limits work.

## Does Grok Build's zero data retention policy apply when using my own API keys?

No. Grok Build's [Zero Data Retention policy](/build/agents-window/account/teams/dashboard#settings) does not apply when you use your own API keys. Your data handling follows the privacy policy of your chosen provider (OpenAI, Anthropic, Google, Azure, or AWS).

If your team relies on Zero Data Retention, use Grok Build's built-in models instead.

## Will my API key be stored or leave my device?

Grok Build does not store your API key. It is sent to the Grok Build backend with every request because all requests are routed through Grok Build's servers for final prompt building. The key is transmitted over encrypted connections and is not persisted after the request completes.

## Related

* [AWS Bedrock setup guide](/build/agents-window/customizing/aws-bedrock)
* [Available models](/build/agents-window/help/models-and-usage/available-models)
* [Grok Build Token Rate](/x-subscription/cursor-token-rate)
* [Usage and limits](/build/agents-window/help/models-and-usage/usage-limits)
* [Privacy and data](/build/agents-window/help/security-and-privacy/privacy)
