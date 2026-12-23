import { readOnlyRow } from "./remote";

// What the server knows and the page cannot: fetched from `/api/config` by the
// script at the top of index.html, which starts it before this one is parsed.
export interface Config {
  token: string;
  /** Whether this run serves the routes that act on a session. */
  actions: boolean;
  /** The `--host` machines, whose rows are read over ssh and cannot be acted on. */
  sshHosts: string[];
  /** The operator's home directory, so paths read `~/…`. */
  home: string;
  version: string;
}

declare global {
  interface Window {
    cctopConfig?: Promise<Partial<Config>>;
  }
}

async function read(): Promise<Config> {
  const fallback: Config = { token: "", actions: false, sshHosts: [], home: "", version: "dev" };
  try {
    return { ...fallback, ...(await window.cctopConfig) };
  } catch {
    return fallback;
  }
}

// The script in index.html has already asked for the config with the token,
// so from here the `?t=` in the address bar is only a credential in history
// and screenshots — and it goes before the wait for the answer, not after.
// Captured first: a page that wants something else from the query (`?find=`)
// reads it from here, not from a URL that has already been rewritten.
//
// ponytail: stripped here rather than by a server redirect. A 303 that
// dropped `?t=` would have to re-issue `Set-Cookie` on the way, and the
// cookie it could set is the credential *this* link carries — so opening a
// read-only link in a browser already holding the full one would replace
// that full cookie with the read-only one, and every other dashboard tab
// would drop to read-only until the full link was opened again. What the
// server can do safely it already does: mint a cookie that is not sent over
// plain http (`app_page`), and this strip needs no server round trip, so
// the history API stays the one thing asked of the browser.
export const OPENING_QUERY = new URLSearchParams(location.search);
try {
  const here = new URL(location.href);
  if (here.searchParams.has("t")) {
    here.searchParams.delete("t");
    history.replaceState(history.state, "", here.pathname + here.search + here.hash);
  }
} catch {
  /* a context that forbids it keeps the URL it opened with */
}

// Awaited here, at the top level, so every module that imports these reads
// them as the plain values they always were: nothing renders before it lands.
export const config = await read();
export const TOKEN = config.token;
export const QUERY = TOKEN ? "?t=" + encodeURIComponent(TOKEN) : "";
export const CAN_ACT = config.actions;

/** Whether this page may act on `row`: not one that is only read over ssh. */
export const canAct = (row: { host?: string | null } | null | undefined) => CAN_ACT && !readOnlyRow(row, config.sshHosts);

/** A URL with the token appended — every request, link and frame needs it. */
export function withToken(path: string, extra?: Record<string, string | number | null | undefined>): string {
  const params = new URLSearchParams();
  if (TOKEN) params.set("t", TOKEN);
  for (const [k, v] of Object.entries(extra ?? {})) if (v !== null && v !== undefined) params.set(k, String(v));
  const q = params.toString();
  const hash = path.indexOf("#");
  const [base, frag] = hash >= 0 ? [path.slice(0, hash), path.slice(hash)] : [path, ""];
  return base + (q ? (base.includes("?") ? "&" : "?") + q : "") + frag;
}
