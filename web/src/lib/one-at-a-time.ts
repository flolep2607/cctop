/**
 * `read`, never twice at once. A call made while one is out is not dropped: it
 * is read for once, after. What prompts these calls is news that is not
 * repeated, and the read already out may have been answered before it.
 */
export function oneAtATime(read: () => Promise<void>): () => Promise<void> {
  let out: Promise<void> | null = null;
  let again = false;
  const go = (): Promise<void> => {
    if (out) {
      again = true;
      return out;
    }
    out = read().finally(() => {
      out = null;
      if (!again) return;
      again = false;
      return go();
    });
    return out;
  };
  return go;
}
