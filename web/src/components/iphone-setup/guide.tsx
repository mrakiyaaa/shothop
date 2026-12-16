"use client";

// The interactive iPhone setup guide: one step at a time, with the phone illustration beside
// it (desktop) or above it (mobile). The current step lives in the URL hash (#step-3), so
// steps can be linked to; Back/Next, the dots, the arrow keys and a swipe on the phone move
// between them.
import { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { Rich } from "@/components/markdown";
import { Button } from "@/components/ui/button";
import { iphoneSetupSteps, sectionStarts, type SetupItem } from "@/content/iphone-setup";
import { PhoneMockup } from "./phone-screens";

const total = iphoneSetupSteps.length;
const STEP_EVENT = "iphone-setup-step";

/** "#step-3" → 2 (zero-based); anything else → 0. */
export function stepFromHash(hash: string): number {
  const match = /^#step-(\d+)$/.exec(hash);
  if (!match) return 0;
  const n = Number(match[1]);
  return n >= 1 && n <= total ? n - 1 : 0;
}

function subscribe(onChange: () => void) {
  window.addEventListener("hashchange", onChange);
  window.addEventListener(STEP_EVENT, onChange);
  return () => {
    window.removeEventListener("hashchange", onChange);
    window.removeEventListener(STEP_EVENT, onChange);
  };
}

function Items({ items, start }: { items: readonly SetupItem[]; start?: number }) {
  const children = items.map((item, i) => {
    const text = typeof item === "string" ? item : item.text;
    return (
      <li key={i}>
        <Rich text={text} />
        {typeof item === "string" ? null : <Items items={item.sub} />}
      </li>
    );
  });
  return start === undefined ? (
    <ul className="mt-2 list-disc space-y-2 pl-6">{children}</ul>
  ) : (
    <ol start={start} className="list-decimal space-y-2 pl-8">
      {children}
    </ol>
  );
}

export function IphoneSetupGuide() {
  const index = useSyncExternalStore(
    subscribe,
    () => stepFromHash(window.location.hash),
    () => 0,
  );
  const step = iphoneSetupSteps[index];
  const starts = sectionStarts(step);

  const go = useCallback((next: number) => {
    const clamped = Math.max(0, Math.min(total - 1, next));
    window.history.replaceState(null, "", `#step-${clamped + 1}`);
    window.dispatchEvent(new Event(STEP_EVENT));
  }, []);

  // Arrow keys move between steps, unless the focus is somewhere that uses them itself.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest("input, textarea, select, [contenteditable]")) return;
      const current = stepFromHash(window.location.hash);
      if (e.key === "ArrowRight") go(current + 1);
      else if (e.key === "ArrowLeft") go(current - 1);
      else return;
      e.preventDefault();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);

  // A horizontal swipe on the phone (touch, pen or mouse drag).
  const swipeStart = useRef<{ x: number; y: number } | null>(null);
  function onPointerDown(e: React.PointerEvent) {
    swipeStart.current = { x: e.clientX, y: e.clientY };
  }
  function onPointerUp(e: React.PointerEvent) {
    const start = swipeStart.current;
    swipeStart.current = null;
    if (!start) return;
    const dx = e.clientX - start.x;
    const dy = e.clientY - start.y;
    if (Math.abs(dx) < 40 || Math.abs(dx) < Math.abs(dy)) return;
    go(index + (dx < 0 ? 1 : -1));
  }

  return (
    <div className="grid gap-8 md:grid-cols-[minmax(0,1fr)_300px] md:gap-12">
      <figure className="mx-auto w-44 sm:w-56 md:sticky md:top-6 md:col-start-2 md:row-start-1 md:w-full md:self-start">
        <div
          className="touch-pan-y select-none"
          onPointerDown={onPointerDown}
          onPointerUp={onPointerUp}
          onPointerCancel={() => (swipeStart.current = null)}
        >
          <PhoneMockup step={index} label={step.screenAlt} />
        </div>
        <figcaption className="mt-3 text-center text-xs text-muted-foreground">
          Illustration: your screen may look slightly different.
        </figcaption>
      </figure>

      <div className="space-y-8 md:col-start-1 md:row-start-1">
        <nav aria-label="Steps" className="flex flex-wrap items-center justify-between gap-3">
          <p aria-live="polite" className="text-sm font-medium text-muted-foreground">
            Step {index + 1} of {total}
          </p>
          <ol className="flex items-center gap-1">
            {iphoneSetupSteps.map((s, i) => (
              <li key={s.title}>
                <button
                  type="button"
                  onClick={() => go(i)}
                  aria-label={`Step ${i + 1}: ${s.title}`}
                  aria-current={i === index ? "step" : undefined}
                  className="group flex size-6 items-center justify-center rounded-full focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:outline-none"
                >
                  <span
                    className={`block rounded-full transition-all ${
                      i === index
                        ? "h-2.5 w-5 bg-brand"
                        : "size-2.5 bg-muted-foreground/40 group-hover:bg-muted-foreground"
                    }`}
                  />
                </button>
              </li>
            ))}
          </ol>
          <div className="flex gap-2">
            <Button
              variant="outline"
              size="lg"
              onClick={() => go(index - 1)}
              disabled={index === 0}
            >
              <ArrowLeft aria-hidden="true" />
              Back
            </Button>
            <Button
              size="lg"
              onClick={() => go(index + 1)}
              disabled={index === total - 1}
              className="bg-brand text-brand-foreground hover:bg-brand/85"
            >
              Next
              <ArrowRight aria-hidden="true" />
            </Button>
          </div>
        </nav>

        <section
          aria-labelledby="step-title"
          data-testid="step"
          className="space-y-4 leading-relaxed"
        >
          <h2 id="step-title" className="text-2xl font-bold tracking-tight">
            {index + 1}. {step.title}
          </h2>
          <p className="text-muted-foreground">
            <Rich text={step.summary} />
          </p>
          {step.sections.map((section, i) => (
            <div key={i} className="space-y-2">
              {section.heading ? <h3 className="pt-2 font-semibold">{section.heading}</h3> : null}
              {section.intro ? (
                <p>
                  <Rich text={section.intro} />
                </p>
              ) : null}
              <Items items={section.items} start={section.bullets ? undefined : starts[i]} />
            </div>
          ))}
          {step.outro ? (
            <p>
              <Rich text={step.outro} />
            </p>
          ) : null}
        </section>
      </div>
    </div>
  );
}
