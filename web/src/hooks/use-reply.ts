import { useState } from "react";
import { toast } from "sonner";
import { ask } from "@/lib/api";

const KEY = "cctop-draft:";

// A reply half typed. A phone throws a page away as soon as another app is
// opened over it, so it is kept for as long as the browser tab is.
export function useDraft(id: string) {
  const [text, setText] = useState(() => {
    try {
      return sessionStorage.getItem(KEY + id) ?? "";
    } catch {
      return "";
    }
  });
  const keep = (next: string | ((was: string) => string)) =>
    setText((was) => {
      const now = typeof next === "function" ? next(was) : next;
      try {
        if (now) sessionStorage.setItem(KEY + id, now);
        else sessionStorage.removeItem(KEY + id);
      } catch {
        /* best effort */
      }
      return now;
    });
  return [text, keep] as const;
}

// A picture pasted or picked into the box reaches an agent on a machine you are only
// sshed into: the bytes land in a file over there and the box gets its path,
// which is how every one of these agents reads an image.
export function useAttach(id: string, setText: (next: (was: string) => string) => void) {
  const attach = (file: File) => {
    const reader = new FileReader();
    reader.onerror = () => toast.error("Could not read that image");
    reader.onload = async () => {
      try {
        const res = await ask("/api/act/image/" + encodeURIComponent(id), {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ data: String(reader.result) }),
        });
        const filed = await res.json();
        setText((t) => t + (t && !t.endsWith(" ") ? " " : "") + filed.path + " ");
        toast.success("Image filed on that machine");
      } catch (err) {
        toast.error(String((err as Error).message || err));
      }
    };
    reader.readAsDataURL(file);
  };
  const onPaste = (e: React.ClipboardEvent) => {
    const picture = Array.from(e.clipboardData?.items ?? []).find((i) => i.type?.startsWith("image/"));
    const file = picture?.getAsFile();
    if (!file) return;
    e.preventDefault();
    attach(file);
  };
  return { attach, onPaste };
}
