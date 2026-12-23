#### AI features

# How do I use Grok Build for Android?

Grok Build for Android is the Grok Build mobile app for controlling agents running [in the cloud](/build/agents-window/help/ai-features/cloud-agents) and on your own computer. You start agents, watch them work in real time, and review and merge their pull requests from your Android phone or tablet.

Search Google Play for **Grok Build**. Updating the app keeps your sign-in and agents.

[Get it on Google Play](https://play.google.com/store/apps/details?id=ai.x.grok.build)

> [!NOTE]
>
> Grok Build for Android is in beta. Features and layouts may change between updates.

## Which devices and versions are supported?

Phones, tablets, and foldables running Android 9 or later, with Google Play installed.

## Which languages does the Android app support?

The interface is English only for now.

## Who can use the app?

The same people who can use [Grok Build for iOS](/build/agents-window/help/ai-features/mobile-app#who-can-use-the-app). Cloud agents and Remote Control both need a plan that includes them: Premium and higher, Enterprise, or a legacy Pro, Pro+, or Ultra plan, but not Free or Plus. On a team, Cloud Agents and Remote Control follow your team admin's settings. Anyone who can sign in to [the Grok Build web app](https://cursor.com/agents) can sign in to the app. Free accounts can sign in, but won't be able to start agents.

## Why don't I see any repositories in the Android app?

The repository picker pulls from the source control you've connected on the web. The app can't set up integrations; it only uses what's already connected.

1. Open [the web app](https://cursor.com/agents) and connect [GitHub or GitLab](/build/agents-window/help/integrations/github-gitlab) in your settings.
2. Back in the app, pull down on the inbox to refresh. Your repositories appear once the connection syncs.

If repos show on the web but not in the app, sign out and back in to re-sync.

## Can I edit code or use a terminal in the Android app?

No. The app is for directing and reviewing agents. There's no editor, terminal, or file browser. You see an agent's changed files in the diff view, then review and merge from there. For full editing, use the desktop app or [the web app](https://cursor.com/agents).

## Where do agents I start on Android show up?

Everywhere. Agents you start in the app appear in [the web app](https://cursor.com/agents), in the desktop [Agents Window](/build/agents-window/agent/agents-window), and in Grok Build for iOS. Start an agent on your phone and pick it up on your laptop later.

## Can I direct agents running on my own computer from Android?

Yes. With Remote Control, you hand off an agent you're running in the [Agents Window](/build/agents-window/agent/agents-window), then keep directing it from your phone. The setup is the same as on iOS: see [Remote Control](/build/agents-window/cloud-agent/mobile#remote-control) for the steps and requirements.

## How do notifications work on Android?

The app posts to two notification channels, which you can turn on or off in Android **Settings > Apps > Grok Build > Notifications**:

* **Agent updates**: alerts about your agents, such as when one finishes. Tap an alert to open the agent, or tap **Archive** to archive the agent without opening the app.
* **Agent activity**: an ongoing notification that shows the status of your running agents.

On Android 13 and later, the app asks for permission to send notifications. If you declined, allow them in the same settings page.

## What if the Android app looks stuck or out of date?

Try these in order:

1. **Update the app.** Open Google Play, search for **Grok Build**, and tap **Update**.
2. **Refresh.** Pull down on the inbox to re-sync from the backend.
3. **Clear the app's storage as a last resort.** In Android **Settings > Apps > Grok Build > Storage**, tap **Clear storage**, then sign in again. This removes local data and re-syncs on next launch.

## How do I report a problem with the Android app?

Include these details so support can help fast:

* Your device model and Android version, from **Settings > About phone**.
* Your app version, shown at the bottom of your profile in the app.
* If a Cloud Agent is involved, its background composer ID, which you can find for that agent in [the web app](https://cursor.com/agents).
* A screenshot or screen recording of the problem, if you can capture one.

## Related

* [How do I use Grok Build for iOS?](/build/agents-window/help/ai-features/mobile-app)
* [Grok Build mobile reference](/build/agents-window/cloud-agent/mobile)
* [Cloud Agents](/build/agents-window/help/ai-features/cloud-agents)
* [Cloud Agent reference](/build/agents-window/cloud-agent)
