import { formatTimestamp } from "@/lib/format";
import type { Operation } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { OpStatusIcon } from "./OpStatusBadge";

/** Compact, selectable list of operations (newest first). */
export function OperationList({
  ops,
  selectedId,
  onSelect,
  className,
}: {
  ops: Operation[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  className?: string;
}) {
  return (
    <ul className={cn("flex flex-col gap-0.5", className)} aria-label="Operations">
      {ops.map((op) => (
        <li key={op.id}>
          <button
            type="button"
            aria-current={op.id === selectedId ? "true" : undefined}
            onClick={() => onSelect(op.id)}
            className={cn(
              "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-accent",
              op.id === selectedId && "bg-accent",
            )}
          >
            <OpStatusIcon status={op.status} />
            <span className="min-w-0 flex-1 truncate">{op.title}</span>
            <span className="shrink-0 text-muted-foreground text-xs tabular-nums">
              {formatTimestamp(op.startedAt ?? op.queuedAt)}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
