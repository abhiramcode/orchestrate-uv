import { DetailList } from "@/components/data/DetailList";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PathText } from "@/components/PathText";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { Location, UvDirs } from "@/lib/ipc";
import { useUvDirs } from "../queries";

const ROWS: { key: keyof UvDirs; label: string }[] = [
  { key: "cache", label: "Cache" },
  { key: "python", label: "Python installs" },
  { key: "pythonBin", label: "Python executables" },
  { key: "tool", label: "Tools" },
  { key: "toolBin", label: "Tool executables" },
];

/** Where uv keeps its data, and why (docs/UI_DESIGN.md → Overview). */
export function LocationsList() {
  const dirs = useUvDirs();

  if (dirs.isPending) return <Skeleton className="h-36 w-full" />;
  if (dirs.isError) {
    return (
      <ErrorState
        error={dirs.error}
        onRetry={() => void dirs.refetch()}
        title="Couldn't read uv's locations"
      />
    );
  }

  return (
    <DetailList
      items={ROWS.map(({ key, label }) => {
        const loc = dirs.data[key];
        return {
          key,
          label,
          value: loc ? (
            <span className="flex min-w-0 items-center gap-2">
              <PathText path={loc.path} />
              <ProvenanceBadge loc={loc} />
            </span>
          ) : (
            <span className="text-muted-foreground">Not reported by this uv version</span>
          ),
        };
      })}
    />
  );
}

export function ProvenanceBadge({ loc }: { loc: Location }) {
  const { label, detail } = describeProvenance(loc);
  const badge = (
    <Badge variant={loc.source === "default" ? "outline" : "secondary"} className="shrink-0 font-normal">
      {label}
    </Badge>
  );
  if (!detail) return badge;
  return (
    <Tooltip>
      <TooltipTrigger asChild>{badge}</TooltipTrigger>
      <TooltipContent className="max-w-md break-all">{detail}</TooltipContent>
    </Tooltip>
  );
}

export function describeProvenance(loc: Location): { label: string; detail?: string } {
  switch (loc.source) {
    case "default":
      return { label: "uv default" };
    case "env":
      return {
        label: loc.setBy ?? "environment",
        detail: loc.setBy ? `Set by the ${loc.setBy} environment variable` : "Set by an environment variable",
      };
    case "userConfig":
      return {
        label: "user uv.toml",
        detail: [loc.setBy ? `${loc.setBy} in` : null, loc.configFile].filter(Boolean).join(" ") || undefined,
      };
    case "systemConfig":
      return {
        label: "system uv.toml",
        detail: [loc.setBy ? `${loc.setBy} in` : null, loc.configFile].filter(Boolean).join(" ") || undefined,
      };
  }
}
