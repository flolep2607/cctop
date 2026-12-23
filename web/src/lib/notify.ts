import type { Session } from "./types";

/**
 * Raise a notification from the open page, and say whether one was shown.
 *
 * Through the service worker where there is one: Android's Chrome has the
 * `Notification` constructor but throws from it, and a tap then opens the
 * session as a pushed one does. Never throws, because it is called from an
 * effect, where an error takes the whole page down.
 */
export async function showNotification(title: string, body: string, s: Pick<Session, "session_id">): Promise<boolean> {
  try {
    const registration = await navigator.serviceWorker?.getRegistration("/");
    // `data.session` is what `sw.js` reads on a tap.
    if (registration) {
      await registration.showNotification(title, { body, tag: s.session_id, data: { session: s.session_id }, icon: "/favicon.svg" });
      return true;
    }
  } catch {
    /* a worker that cannot show one: the page may still be able to */
  }
  try {
    new Notification(title, { body, tag: s.session_id });
    return true;
  } catch {
    return false;
  }
}
