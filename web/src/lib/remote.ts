// What the page has to know about a session on another machine. Pure, and kept
// apart from the components, so it can be checked without a page around it.

/**
 * Whether a row is one this server only reads: a `--host`, polled over ssh,
 * with nothing listening there to act through. A sibling's row has a host too,
 * and its actions are forwarded to it.
 */
export const readOnlyRow = (row: { host?: string | null } | null | undefined, sshHosts: string[]) =>
  !!row?.host && sshHosts.includes(row.host);

/**
 * Where to ask for the size of the rmux window behind a terminal link.
 *
 * `name` is a session of the rmux the agent runs under, so a sibling's is asked
 * of the sibling. The link says which: its socket goes through this server's
 * relay, `/api/peer/<machine>/rmux-ws/`.
 */
export function windowRoute(url: string, name: string): string {
  const relay = /[#&]e=wss?:\/\/[^/&]+(\/api\/peer\/[^/&]+)\/rmux-ws\//.exec(url);
  return (relay ? relay[1] : "") + "/api/window/" + encodeURIComponent(name);
}
