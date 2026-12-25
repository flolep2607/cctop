import { useEffect, useState } from "react";
import { getJson } from "@/lib/api";
import { canAct } from "@/lib/config";
import type { Question } from "@/lib/gen/Question";
import type { Session } from "@/lib/types";

/**
 * The choices of the question a session is holding, or null while it holds none
 * this page can answer — the caller then shows what it always did.
 */
export function useQuestions(s: Session | null): Question[] | null {
  const id = s?.running && s.asking_question && s.provider === "claude" && canAct(s) ? s.session_id : "";
  const key = id && id + "\n" + (s?.asking_for ?? "");
  const [found, setFound] = useState<{ key: string; list: Question[] } | null>(null);
  useEffect(() => {
    if (!key) return;
    let stale = false;
    // Asked again while it is open: the row can be ahead of the transcript the
    // choices are read from, and the next question can say the same words.
    const look = () =>
      getJson<Question[]>("/api/question/" + encodeURIComponent(id)).then(
        (list) => {
          if (!stale) setFound((was) => (was?.key === key && JSON.stringify(was.list) === JSON.stringify(list) ? was : { key, list }));
        },
        // A sibling machine on an older cctop: the terminal has the question.
        () => {},
      );
    look();
    const again = setInterval(look, 3000);
    return () => {
      stale = true;
      clearInterval(again);
    };
  }, [id, key]);
  return key && found?.key === key && found.list.length ? found.list : null;
}
