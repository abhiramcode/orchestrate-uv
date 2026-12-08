import { Statistic } from "antd";
import type { ReactNode } from "react";
import { Skeleton } from "@/components/ui/skeleton";

/** A single compact row of headline numbers (antd Statistic). */
export interface StatItem {
  key: string;
  label: ReactNode;
  value: number | string | null | undefined;
  /** Optional formatter, e.g. formatBytes. */
  format?: (value: number) => string;
  hint?: ReactNode;
  onClick?: () => void;
}

export function StatGroup({ items, loading = false }: { items: readonly StatItem[]; loading?: boolean }) {
  return (
    <div className="grid grid-cols-2 divide-border rounded-lg border md:grid-cols-4 md:divide-x">
      {items.map((item) => {
        const display =
          item.value == null
            ? "—"
            : typeof item.value === "number" && item.format
              ? item.format(item.value)
              : item.value;
        const body = (
          <>
            {loading ? (
              <div className="space-y-2 py-1">
                <Skeleton className="h-3 w-16" />
                <Skeleton className="h-6 w-24" />
              </div>
            ) : (
              <Statistic title={item.label} value={display} />
            )}
            {item.hint ? <div className="mt-1 text-muted-foreground text-xs">{item.hint}</div> : null}
          </>
        );
        return item.onClick ? (
          <button
            key={item.key}
            type="button"
            onClick={item.onClick}
            className="px-4 py-3 text-left transition-colors hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
          >
            {body}
          </button>
        ) : (
          <div key={item.key} className="px-4 py-3">
            {body}
          </div>
        );
      })}
    </div>
  );
}
