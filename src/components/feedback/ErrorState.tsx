import { AlertTriangle, ChevronDown, RotateCw } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { describeError } from "@/lib/errors";

/** Plain-language error with Retry and expandable technical details. */
export interface ErrorStateProps {
  error: unknown;
  onRetry?: () => void;
  title?: string;
}

export function ErrorState({ error, onRetry, title }: ErrorStateProps) {
  const [open, setOpen] = useState(false);
  const { summary, detail } = describeError(error);

  return (
    <div role="alert" className="flex flex-col items-center gap-3 px-6 py-10 text-center">
      <AlertTriangle className="size-6 text-destructive" strokeWidth={1.75} />
      <div className="space-y-1">
        <div className="font-medium">{title ?? "Something went wrong"}</div>
        <div className="max-w-md text-muted-foreground text-sm">{summary}</div>
      </div>
      <div className="flex gap-2">
        {onRetry ? (
          <Button variant="outline" size="sm" onClick={onRetry}>
            <RotateCw /> Retry
          </Button>
        ) : null}
        {detail ? (
          <Button variant="ghost" size="sm" onClick={() => setOpen((v) => !v)} aria-expanded={open}>
            <ChevronDown className={open ? "rotate-180 transition-transform" : "transition-transform"} />
            {open ? "Hide details" : "Show details"}
          </Button>
        ) : null}
      </div>
      {open && detail ? (
        <pre className="max-h-60 w-full max-w-2xl overflow-auto rounded-md bg-muted p-3 text-left font-mono text-xs">
          {detail}
        </pre>
      ) : null}
    </div>
  );
}
