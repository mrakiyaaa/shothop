import { ArrowRight, Check, Clipboard } from "lucide-react";

/**
 * Stand-in for the demo video or GIF: a phone, the hop and a PC window, drawn in HTML
 * so it costs no download. Replace it with a real recording (see docs/deploying-web.md).
 */
export function DemoPlaceholder() {
  return (
    <figure className="w-full" data-testid="demo-placeholder">
      <div className="flex items-center justify-center gap-3 rounded-2xl border bg-muted/40 p-6 sm:gap-5 sm:p-8">
        <div
          aria-hidden="true"
          className="flex h-44 w-24 shrink-0 flex-col rounded-2xl border-4 border-foreground/80 bg-background p-1.5 sm:h-52 sm:w-28"
        >
          <div className="flex-1 rounded-lg bg-gradient-to-br from-brand/25 to-brand/5" />
          <div className="mx-auto mt-1.5 h-1 w-8 rounded-full bg-foreground/60" />
        </div>
        <ArrowRight aria-hidden="true" className="size-8 shrink-0 text-brand" />
        <div
          aria-hidden="true"
          className="flex min-w-0 flex-1 flex-col overflow-hidden rounded-lg border bg-background shadow-sm"
        >
          <div className="flex items-center gap-1.5 border-b px-3 py-2">
            <span className="size-2.5 rounded-full bg-foreground/20" />
            <span className="size-2.5 rounded-full bg-foreground/20" />
            <span className="size-2.5 rounded-full bg-foreground/20" />
          </div>
          <div className="space-y-2 p-3">
            <div className="flex items-center gap-2 text-xs font-medium">
              <Clipboard className="size-3.5 text-brand" />
              Ctrl+V
            </div>
            <div className="h-20 rounded-md bg-gradient-to-br from-brand/25 to-brand/5" />
            <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
              <Check className="size-3.5 text-brand" />
              Screenshot copied
            </div>
          </div>
        </div>
      </div>
      <figcaption className="mt-3 text-center text-sm text-muted-foreground">
        A screenshot on the phone lands on the PC clipboard in about two seconds. (Demo video coming
        soon.)
      </figcaption>
    </figure>
  );
}
