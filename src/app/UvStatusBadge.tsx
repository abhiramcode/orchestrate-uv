import { useUvStatus } from "@/features/overview/queries";
import { cn } from "@/lib/utils";

/** Sidebar header: status dot + uv version (docs/UI_DESIGN.md → Layout). */
export function UvStatusBadge() {
  const { data, isPending, isError } = useUvStatus();

  const tone = isPending ? "pending" : isError || !data?.found ? "missing" : "ok";
  const label = isPending
    ? "Detecting uv…"
    : isError || !data?.found
      ? "uv not found"
      : `uv ${data.version ?? ""}`.trim();

  return (
    <div className="flex items-center gap-2 px-1 py-1">
      <span
        aria-hidden
        className={cn(
          "size-2 rounded-full",
          tone === "ok" && "bg-success",
          tone === "missing" && "bg-destructive",
          tone === "pending" && "animate-pulse bg-muted-foreground",
        )}
      />
      <span className="truncate font-medium text-sm">{label}</span>
    </div>
  );
}
