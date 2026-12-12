import { ImageOff } from "lucide-react";
import type { KeyboardEvent, MouseEvent } from "react";
import type { ScreenshotCopied } from "@/lib/api";
import { formatTime } from "@/lib/format";

interface ScreenshotGridProps {
  items: ScreenshotCopied[];
  notice: string | null;
  error: string | null;
  onCopy: (item: ScreenshotCopied) => void;
  onShowInFolder: (item: ScreenshotCopied) => void;
}

/**
 * The last 20 screenshots. Click (or Enter/Space) copies one again;
 * right-click (or Shift+F10 / the menu key) opens its folder.
 */
export function ScreenshotGrid({
  items,
  notice,
  error,
  onCopy,
  onShowInFolder,
}: ScreenshotGridProps) {
  function contextMenu(event: MouseEvent, item: ScreenshotCopied) {
    event.preventDefault();
    onShowInFolder(item);
  }

  function keyDown(event: KeyboardEvent, item: ScreenshotCopied) {
    // Some keyboards have no menu key; Shift+F10 is the Windows shortcut for it.
    if (event.key === "F10" && event.shiftKey) {
      event.preventDefault();
      onShowInFolder(item);
    }
  }

  return (
    <section aria-labelledby="recent-title" className="space-y-2" data-testid="screenshot-grid">
      <div className="flex items-baseline justify-between gap-2">
        <h2 id="recent-title" className="text-sm font-medium">
          Recent screenshots
        </h2>
        {items.length > 0 && <p className="text-xs text-muted-foreground">Click to copy again</p>}
      </div>
      {items.length === 0 ? (
        <p className="text-sm text-muted-foreground" data-testid="grid-empty">
          Screenshots you take on your phone will show up here.
        </p>
      ) : (
        <ul className="grid grid-cols-4 gap-2">
          {items.map((item) => (
            <li key={item.id}>
              <button
                type="button"
                className="group relative flex aspect-[9/16] w-full items-center justify-center overflow-hidden rounded-md border bg-muted outline-none transition-shadow hover:ring-2 hover:ring-ring/40 focus-visible:ring-3 focus-visible:ring-ring"
                title={`${item.file}, ${formatTime(item.time)}. Click to copy again; right-click to show in folder.`}
                aria-label={`Copy ${item.file} again (${formatTime(item.time)})`}
                onClick={() => onCopy(item)}
                onContextMenu={(e) => contextMenu(e, item)}
                onKeyDown={(e) => keyDown(e, item)}
                data-testid="grid-item"
              >
                {item.thumbnail ? (
                  <img
                    src={item.thumbnail}
                    alt=""
                    className="size-full object-cover object-top"
                    draggable={false}
                  />
                ) : (
                  <ImageOff aria-hidden className="size-5 text-muted-foreground" />
                )}
              </button>
            </li>
          ))}
        </ul>
      )}
      <p role="status" aria-live="polite" className="text-sm text-muted-foreground">
        {notice}
      </p>
      {error && (
        <p role="alert" className="text-sm text-destructive" data-testid="grid-error">
          {error}
        </p>
      )}
    </section>
  );
}
