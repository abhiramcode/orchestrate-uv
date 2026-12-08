import { Database, Eraser, History, RefreshCw, SearchX, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DataTable, type DataTableColumns } from "@/components/data/DataTable";
import { DetailList } from "@/components/data/DetailList";
import { FilterInput } from "@/components/FilterInput";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { ProvenanceBadge } from "@/features/overview/components/LocationsList";
import { useUvDirs } from "@/features/overview/queries";
import { matchesQuery } from "@/lib/filter";
import { formatBytes } from "@/lib/format";
import type { CachePackage } from "@/lib/ipc";
import { useCacheBreakdown, useCacheClean, useCachePrune, useCacheSummary } from "./queries";

const HARDLINK_NOTE =
  "uv links files from its cache into virtual environments, so removing cache entries can free less disk space than shown.";

export default function CachePage() {
  const summary = useCacheSummary();
  const prune = useCachePrune();
  const clean = useCacheClean();
  const [clearAllOpen, setClearAllOpen] = useState(false);
  const [toRemove, setToRemove] = useState<CachePackage | null>(null);

  return (
    <>
      <PageHeader
        title="Cache"
        description="Downloaded and built packages uv keeps so installs are fast and work offline."
        actions={
          <>
            <Button
              size="sm"
              variant="outline"
              className="text-destructive"
              disabled={!summary.data}
              onClick={() => setClearAllOpen(true)}
            >
              <Trash2 /> Clear cache…
            </Button>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button size="sm" disabled={prune.isPending} onClick={() => prune.mutate([])}>
                  <Eraser /> Clean up
                </Button>
              </TooltipTrigger>
              <TooltipContent className="max-w-xs">
                Removes entries nothing uses anymore, including leftovers from older uv versions (
                <code>uv cache prune</code>). Safe to run any time.
              </TooltipContent>
            </Tooltip>
          </>
        }
      />
      <div className="space-y-6 p-6">
        <SummarySection />
        <BreakdownSection onRemove={setToRemove} onPrune={() => prune.mutate([])} pruning={prune.isPending} />
      </div>

      <ConfirmDialog
        open={clearAllOpen}
        onOpenChange={setClearAllOpen}
        title="Clear the whole cache?"
        description="uv deletes everything in its cache. Nothing installed is affected, but the next installs download and build packages again."
        command={summary.data?.cleanAllCommand}
        impact={HARDLINK_NOTE}
        confirmLabel="Clear cache"
        destructive
        onConfirm={() => {
          clean.mutate([[]]);
          setClearAllOpen(false);
        }}
      />

      <ConfirmDialog
        open={toRemove != null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`Remove ${toRemove?.name ?? ""} from the cache?`}
        description="uv deletes every cached version of this package. The next install downloads it again."
        command={toRemove?.removeCommand}
        impact={HARDLINK_NOTE}
        confirmLabel="Remove from cache"
        destructive
        onConfirm={() => {
          if (toRemove) clean.mutate([[toRemove.name]]);
          setToRemove(null);
        }}
      />
    </>
  );
}

function SummarySection() {
  const dirs = useUvDirs();
  const summary = useCacheSummary();
  const loc = dirs.data?.cache;

  return (
    <section className="space-y-2">
      <DetailList
        items={[
          {
            key: "location",
            label: "Location",
            value: dirs.isPending ? (
              <Skeleton className="h-4 w-64" />
            ) : loc ? (
              <span className="flex min-w-0 items-center gap-2">
                <PathText path={loc.path} />
                <ProvenanceBadge loc={loc} />
              </span>
            ) : (
              <span className="text-muted-foreground">Not reported by uv</span>
            ),
          },
          {
            key: "size",
            label: "Total size",
            value: summary.isPending ? (
              <Skeleton className="h-4 w-24" />
            ) : summary.isError ? (
              <span className="text-destructive">Couldn't measure the cache</span>
            ) : summary.data.totalBytes == null ? (
              <span className="text-muted-foreground">Not available with this uv version</span>
            ) : (
              <span className="font-medium tabular-nums">{formatBytes(summary.data.totalBytes)}</span>
            ),
          },
        ]}
      />
      <p className="text-muted-foreground text-xs">{HARDLINK_NOTE}</p>
    </section>
  );
}

function BreakdownSection({
  onRemove,
  onPrune,
  pruning,
}: {
  onRemove: (p: CachePackage) => void;
  onPrune: () => void;
  pruning: boolean;
}) {
  const breakdown = useCacheBreakdown();
  const [filter, setFilter] = useState("");

  const data = breakdown.data?.status === "available" ? breakdown.data : null;
  const rows = useMemo(() => {
    const all = data?.packages ?? [];
    return all.filter((p) => matchesQuery(filter, p.name));
  }, [data, filter]);

  const columns: DataTableColumns<CachePackage> = [
    {
      title: "Package",
      dataIndex: "name",
      key: "name",
      width: 260,
      render: (n: string) => <span className="font-medium">{n}</span>,
    },
    {
      title: "Versions",
      key: "versions",
      render: (_, p) =>
        p.versions.length === 0 ? (
          <span className="text-muted-foreground">—</span>
        ) : (
          <span className="text-muted-foreground tabular-nums">{p.versions.join(", ")}</span>
        ),
    },
    {
      title: "Size",
      key: "bytes",
      align: "right",
      width: 120,
      sorter: (a, b) => a.bytes - b.bytes,
      defaultSortOrder: "descend",
      render: (_, p) => <span className="tabular-nums">{formatBytes(p.bytes)}</span>,
    },
    {
      title: "",
      key: "actions",
      align: "right",
      width: 48,
      render: (_, p) => (
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              className="size-7"
              aria-label={`Remove ${p.name} from cache`}
              onClick={() => onRemove(p)}
            >
              <Trash2 />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Remove from cache…</TooltipContent>
        </Tooltip>
      ),
    },
  ];

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between gap-4">
        <div>
          <h2 className="font-medium text-sm">By package</h2>
          <p className="text-muted-foreground text-xs">
            Approximate: worked out from the cache's folders, which uv may change between versions.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <FilterInput
            value={filter}
            onChange={setFilter}
            label="Filter packages"
            className="w-48"
            disabled={!data}
          />
          <Button
            variant="ghost"
            size="icon"
            className="size-8"
            aria-label="Measure again"
            disabled={breakdown.isFetching}
            onClick={() => void breakdown.refetch()}
          >
            <RefreshCw className={breakdown.isFetching ? "animate-spin" : undefined} />
          </Button>
        </div>
      </div>

      {breakdown.isPending ? (
        <Skeleton className="h-64 w-full" />
      ) : breakdown.isError ? (
        <ErrorState
          error={breakdown.error}
          onRetry={() => void breakdown.refetch()}
          title="Couldn't measure the cache"
        />
      ) : breakdown.data.status === "unavailable" ? (
        <EmptyState title="Per-package sizes aren't available" description={breakdown.data.reason} />
      ) : (
        <>
          {breakdown.data.staleBytes > 0 ? (
            <div
              role="status"
              className="flex items-center gap-3 rounded-md border border-warning/50 bg-warning/10 p-3 text-sm"
            >
              <History className="size-4 shrink-0 text-warning" aria-hidden />
              <p className="min-w-0 flex-1">
                <span className="font-medium tabular-nums">{formatBytes(breakdown.data.staleBytes)}</span> is
                left over from older uv versions. It isn't listed per package because removing a package only
                affects what this uv uses; <span className="font-medium">Clean up</span> removes the
                leftovers.
              </p>
              <Button size="sm" variant="outline" disabled={pruning} onClick={onPrune}>
                <Eraser /> Clean up
              </Button>
            </div>
          ) : null}
          <DataTable
            rows={rows}
            columns={columns}
            rowKey="name"
            height={420}
            empty={
              filter.trim() ? (
                <EmptyState icon={SearchX} title="No matching packages" />
              ) : (
                <EmptyState
                  icon={Database}
                  title="The cache is empty"
                  description="uv fills it as you install packages."
                />
              )
            }
          />
          {breakdown.data.other.length > 0 ? (
            <DetailList
              title={<span className="font-medium text-sm">Not tied to one package</span>}
              items={breakdown.data.other.map((c) => ({
                key: c.label,
                label: c.label,
                value: <span className="tabular-nums">{formatBytes(c.bytes)}</span>,
              }))}
            />
          ) : null}
        </>
      )}
    </section>
  );
}
