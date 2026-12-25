import { ImageUp } from "lucide-react";

/** The picture button at the right end of a reply box, which must be `relative`. */
export function AttachButton({ onFile }: { onFile: (file: File) => void }) {
  return (
    <label
      className="text-muted-foreground hover:text-foreground focus-within:ring-ring absolute right-0 bottom-0 grid h-full max-h-9 w-7 cursor-pointer place-items-center rounded-lg focus-within:ring-2 pointer-coarse:max-h-11 pointer-coarse:w-11"
      title="Attach a picture, or paste one into the box"
    >
      <ImageUp className="size-3.5 pointer-coarse:size-4" aria-hidden />
      <input
        type="file"
        accept="image/*"
        className="sr-only"
        aria-label="Attach a picture"
        onChange={(e) => {
          const file = e.target.files?.[0];
          // Cleared, so picking the same picture again is a change.
          e.target.value = "";
          if (file) onFile(file);
        }}
      />
    </label>
  );
}
