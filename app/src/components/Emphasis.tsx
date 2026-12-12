import { emphasisParts } from "@/lib/phoneGuides";

/** Text with `**bold**` parts. */
export function Emphasis({ text }: { text: string }) {
  return (
    <>
      {emphasisParts(text).map((part, i) =>
        part.bold ? (
          <strong key={i} className="font-semibold">
            {part.text}
          </strong>
        ) : (
          <span key={i}>{part.text}</span>
        ),
      )}
    </>
  );
}
