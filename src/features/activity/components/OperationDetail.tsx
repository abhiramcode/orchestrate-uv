import { Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { CommandPreview } from "@/components/CommandPreview";
import { Button } from "@/components/ui/button";
import { formatDuration } from "@/lib/format";
import type { Operation, OutputLine } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { isFinished, useActivityStore } from "@/stores/activity";
import { useCancelOperation, useEnsureLog } from "../queries";
import { OpStatusBadge } from "./OpStatusBadge";

const EMPTY: OutputLine[] = [];

/** One operation: status, exact command, and its output (live while running). */
export function OperationDetail({ op, className }: { op: Operation; className?: string }) {
  useEnsureLog(op.id);
  const lines = useActivityStore((s) => s.logs[op.id] ?? EMPTY);
  const cancel = useCancelOperation();
  const active = !isFinished(op.status);
  const now = useNow(active && op.startedAt != null);

  return (
    <div className={cn("flex min-h-0 flex-col gap-3", className)}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium text-sm">{op.title}</span>
        <OpStatusBadge status={op.status} />
        <span className="text-muted-foreground text-xs tabular-nums">
          {op.startedAt != null ? formatDuration(op.startedAt, op.finishedAt ?? now) : null}
          {op.exitCode != null ? ` · exit code ${op.exitCode}` : null}
        </span>
        {active && op.cancellable ? (
          <Button
            variant="outline"
            size="sm"
            className="ml-auto h-7"
            disabled={cancel.isPending}
            onClick={() => cancel.mutate(op.id)}
          >
            <Square /> Cancel
          </Button>
        ) : null}
      </div>
      <CommandPreview command={op.command} />
      {op.error ? <p className="text-destructive text-sm">{op.error}</p> : null}
      <LogView lines={lines} running={active} />
    </div>
  );
}

/** Monospace output that follows the tail unless the user scrolls up. */
function LogView({ lines, running }: { lines: OutputLine[]; running: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll whenever new lines arrive
  useEffect(() => {
    const el = ref.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [lines.length]);

  return (
    <div
      ref={ref}
      role="log"
      aria-live="polite"
      // biome-ignore lint/a11y/noNoninteractiveTabindex: scrollable regions must be keyboard-focusable to scroll
      tabIndex={0}
      onScroll={(e) => {
        const el = e.currentTarget;
        stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
      }}
      className="min-h-24 flex-1 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs leading-5 select-text"
    >
      {lines.length === 0 ? (
        <span className="text-muted-foreground">{running ? "Waiting for output…" : "No output."}</span>
      ) : (
        lines.map((line, i) => (
          // uv writes progress and info to stderr, so stderr is muted rather than red.
          <div
            // biome-ignore lint/suspicious/noArrayIndexKey: log lines are append-only
            key={i}
            className={cn(
              "whitespace-pre-wrap break-all",
              line.stream === "stderr" && "text-muted-foreground",
            )}
          >
            {line.text || " "}
          </div>
        ))
      )}
    </div>
  );
}

/** Ticks once a second while `enabled`, for the live duration. */
function useNow(enabled: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!enabled) return;
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [enabled]);
  return now;
}
