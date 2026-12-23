#### Cloud Agents

# Webhooks

When you create an agent with a webhook URL, Grok Build will send HTTP POST requests to notify you about status changes. Currently, only `statusChange` events are supported, specifically when an agent encounters an `ERROR` or `FINISHED` state.

## Webhook verification

To ensure the webhook requests are authentically from Grok Build, verify the signature included with each request:

### Headers

Each webhook request includes the following headers:

* **`X-Webhook-Signature`** – Contains the HMAC-SHA256 signature in the format `sha256=<hex_digest>`
* **`X-Webhook-ID`** – A unique identifier for this delivery (useful for logging)
* **`X-Webhook-Event`** – The event type (currently only `statusChange`)
* **`User-Agent`** – Always set to `Cursor-Agent-Webhook/1.0`

### Signature verification

To verify the webhook signature, compute the expected signature and compare it with the received signature:

```javascriptWithoutSDK
const crypto = require("crypto");

function verifyWebhook(secret, rawBody, signature) {
  const expectedSignature =
    "sha256=" +
    crypto.createHmac("sha256", secret).update(rawBody).digest("hex");

  return signature === expectedSignature;
}
```

```pythonWithoutSDK
import hmac
import hashlib

def verify_webhook(secret, raw_body, signature):
    expected_signature = 'sha256=' + hmac.new(
        secret.encode(),
        raw_body,
        hashlib.sha256
    ).hexdigest()

    return signature == expected_signature
```

Always use the raw request body (before any parsing) when computing the signature.

## Payload format

The webhook payload is sent as JSON with the following structure:

```json
{
  "event": "statusChange",
  "timestamp": "2024-01-15T10:30:00Z",
  "id": "bc_abc123",
  "status": "FINISHED",
  "source": {
    "repository": "https://github.com/your-org/your-repo",
    "ref": "main"
  },
  "target": {
    "url": "https://cursor.com/agents?id=bc_abc123",
    "branchName": "cursor/add-readme-1234",
    "prUrl": "https://github.com/your-org/your-repo/pull/1234"
  },
  "summary": "Added README.md with installation instructions"
}
```

Note that some fields are optional and will only be included when available.

## Project chat runs

A [Project chat](/build/agents-window/cloud-agent/api/endpoints#project-chats) takes its `webhook` from the request that starts it. A later request that reaches the chat through its `conversationKey` doesn't change it. Grok Build then sends one `statusChange` when each run of the chat finishes or errors, including runs your integration didn't start, such as the turns the chat takes when its workers report back. It doesn't send one when a run starts. The payload has the fields above except `summary`, with the chat's agent ID as `id`, the finished run's `runId`, and a `chat` object that names the chat. Trimmed to those fields:

```json
{
  "event": "statusChange",
  "timestamp": "2026-04-13T18:45:00Z",
  "id": "bc-00000000-0000-0000-0000-000000000003",
  "runId": "run-00000000-0000-0000-0000-000000000002",
  "status": "FINISHED",
  "chat": {
    "id": "bc-00000000-0000-0000-0000-000000000003",
    "projectId": "bc-00000000-0000-0000-0000-000000000001",
    "conversationKey": "support-ticket-4821"
  }
}
```

`chat.conversationKey` is omitted when the chat was opened without one. The webhook doesn't carry the chat's replies. On a `FINISHED` webhook, call [Get A Run](/build/agents-window/cloud-agent/api/endpoints#get-a-run) with `id` and `runId` and read its `result`. One run can answer several worker reports that arrived while the chat was busy.

## Best practices

* **Verify signatures** – Always verify the webhook signature to ensure the request is from Grok Build
* **Handle retries** – Grok Build makes up to 3 attempts per webhook, a few seconds apart, and waits 3 seconds for each response. It retries after a timeout, a network error, or any status outside `2xx` and `3xx` except `400`, `401`, `403`, `404`, `405`, and `410`. It doesn't follow or retry redirects. A retry keeps the same `X-Webhook-ID`, so use it to drop duplicates
* **Return quickly** – Return a 2xx status code as soon as possible
* **Use HTTPS** – Always use HTTPS URLs for webhook endpoints in production
* **Store raw payloads** – Store the raw webhook payload for debugging and future verification
