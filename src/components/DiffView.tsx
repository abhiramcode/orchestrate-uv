import type { DiffLine } from "@/lib/ipc";
import { cn } from "@/lib/utils";

const MARK = { same: " ", added: "+", removed: "-" } as const;

/** A before/after line diff of a small text file (e.g. uv.toml), shown before it is written. */
export function DiffView({ lines, className }: { lines: readonly DiffLine[]; className?: string }) {
  return (
    <pre
      className={cn(
        "max-h-56 overflow-auto rounded-md border bg-muted/60 py-2 font-mono text-xs leading-5",
        className,
      )}
    >
      {lines.map((line, i) => (
        <div
          // Lines can repeat; their position is their identity in a static diff.
          // biome-ignore lint/suspicious/noArrayIndexKey: static list, never reordered
          key={i}
          className={cn(
            "whitespace-pre-wrap break-all px-3",
            line.kind === "added" && "bg-success/15",
            line.kind === "removed" && "bg-destructive/15 text-muted-foreground line-through",
          )}
        >
          <span className="select-none text-muted-foreground">{MARK[line.kind]} </span>
          {line.text || " "}
        </div>
      ))}
    </pre>
  );
}
