export { cn } from "cn"

/**
 * What an action says it did, without the command that attaches to it: that
 * is for whoever is at the terminal, and here the Terminal button does it.
 */
export const forPage = (message: string) => message.replace(/ — attach with `[^`]*`/, "");
