import { ChevronRight } from "lucide-react";
import { Emphasis } from "@/components/Emphasis";
import { TROUBLESHOOTING, type TroubleTopic } from "@/lib/troubleshooting";

interface TroubleshootingProps {
  /** The topic to open first. */
  topic?: TroubleTopic;
}

/** Answers to common problems, one expandable section each. */
export function Troubleshooting({ topic }: TroubleshootingProps) {
  return (
    <div className="space-y-2" data-testid="troubleshooting">
      {TROUBLESHOOTING.map((item) => (
        <details
          key={item.id}
          open={item.id === topic}
          data-topic={item.id}
          className="group rounded-xl border bg-card"
        >
          <summary className="flex cursor-pointer list-none items-center gap-2 rounded-xl p-3 text-sm font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50 [&::-webkit-details-marker]:hidden">
            <ChevronRight
              aria-hidden
              className="size-4 shrink-0 transition-transform group-open:rotate-90"
            />
            {item.title}
          </summary>
          <ul className="list-disc space-y-1.5 pr-3 pb-3 pl-10 text-sm">
            {item.steps.map((step) => (
              <li key={step}>
                <Emphasis text={step} />
              </li>
            ))}
          </ul>
        </details>
      ))}
    </div>
  );
}
