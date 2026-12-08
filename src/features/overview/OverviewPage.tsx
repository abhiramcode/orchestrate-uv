import { Activity } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { DetailList } from "@/components/data/DetailList";
import { StatGroup } from "@/components/data/StatGroup";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import { OperationList } from "@/features/activity/components/OperationList";
import { useCacheSummary } from "@/features/cache/queries";
import { useProjects } from "@/features/projects/queries";
import { usePythons } from "@/features/python/queries";
import { useTools } from "@/features/tools/queries";
import { formatBytes } from "@/lib/format";
import type { UvStatus } from "@/lib/ipc";
import { usePageAction } from "@/lib/page-action";
import { sortedOps, useActivityStore } from "@/stores/activity";
import { LocationsList } from "./components/LocationsList";
import { Onboarding } from "./components/Onboarding";
import { UpdateUvButton } from "./components/UpdateUvButton";
import { useUvStatus } from "./queries";
import { useAvailableUpdates } from "./updates";

export default function OverviewPage() {
  const status = useUvStatus();
  const usable = status.data?.found === true && status.data.meetsMinimum;
  const updates = useAvailableUpdates();
  const [updateOpen, setUpdateOpen] = useState(false);
  usePageAction({ "update-uv": () => setUpdateOpen(true) });

  return (
    <>
      <PageHeader
        title="Overview"
        description="Your Python setup at a glance."
        actions={
          usable && status.data?.updateSupported ? (
            <UpdateUvButton
              status={status.data}
              check={updates.uvCheck}
              checking={updates.uvChecking}
              onRecheck={updates.recheckUv}
              open={updateOpen}
              onOpenChange={setUpdateOpen}
            />
          ) : null
        }
      />
      {status.isPending ? (
        <div className="space-y-4 p-6">
          <Skeleton className="h-16 w-full" />
          <Skeleton className="h-36 w-full" />
        </div>
      ) : status.isError ? (
        <ErrorState error={status.error} onRetry={() => void status.refetch()} title="Couldn't check uv" />
      ) : usable ? (
        <Dashboard status={status.data} />
      ) : (
        <Onboarding status={status.data} onRecheck={() => void status.refetch()} />
      )}
    </>
  );
}

function Dashboard({ status }: { status: UvStatus }) {
  const navigate = useNavigate();
  const pythons = usePythons();
  const tools = useTools();
  const cache = useCacheSummary();
  const projects = useProjects();
  const { outdatedTools } = useAvailableUpdates();
  const projectCount = projects.data
    ? [...projects.data.roots.flatMap((r) => r.projects), ...projects.data.added].reduce(
        (n, p) => n + 1 + p.members.length,
        0,
      )
    : null;

  return (
    <div className="space-y-6 p-6">
      <StatGroup
        items={[
          {
            key: "python",
            label: "Python versions",
            value: pythons.data?.length,
            hint: pythons.data
              ? `${pythons.data.filter((p) => p.managed).length} installed by uv`
              : undefined,
            onClick: () => navigate("/python"),
          },
          {
            key: "tools",
            label: "Tools",
            value: tools.data?.tools.length,
            hint: outdatedTools > 0 ? `${outdatedTools} with updates` : undefined,
            onClick: () => navigate("/tools"),
          },
          {
            key: "cache",
            label: "Cache size",
            value: cache.data?.totalBytes,
            format: formatBytes,
            hint: cache.isPending ? "Measuring…" : undefined,
            onClick: () => navigate("/cache"),
          },
          {
            key: "projects",
            label: "Projects",
            value: projectCount,
            onClick: () => navigate("/projects"),
          },
        ]}
      />

      <section className="space-y-2">
        <h2 className="font-medium text-sm">uv</h2>
        <DetailList
          items={[
            { key: "version", label: "Version", value: <UvVersion status={status} /> },
            {
              key: "path",
              label: "Executable",
              value: status.path ? <PathText path={status.path} /> : "—",
            },
            { key: "method", label: "Installed via", value: status.installMethod },
          ]}
        />
      </section>

      <section className="space-y-2">
        <h2 className="font-medium text-sm">Locations</h2>
        <LocationsList />
      </section>

      <section className="space-y-2">
        <h2 className="font-medium text-sm">Recent activity</h2>
        <RecentActivity />
      </section>
    </div>
  );
}

function RecentActivity() {
  const ops = useActivityStore((s) => s.ops);
  const select = useActivityStore((s) => s.select);
  const open = useActivityStore((s) => s.setDrawerOpen);
  const recent = sortedOps(ops).slice(0, 5);

  if (recent.length === 0) {
    return (
      <EmptyState
        icon={Activity}
        title="Nothing has run yet"
        description="Changes you make from this app appear here."
      />
    );
  }
  return (
    <OperationList
      ops={recent}
      selectedId={null}
      onSelect={(id) => {
        select(id);
        open(true);
      }}
      className="max-w-xl"
    />
  );
}

function UvVersion({ status }: { status: UvStatus }) {
  const { uvLatest } = useAvailableUpdates();
  return (
    <span className="flex items-center gap-2">
      <span className="tabular-nums">{status.version ?? "—"}</span>
      {uvLatest != null ? (
        <Badge variant="secondary" className="tabular-nums">
          {uvLatest ? `${uvLatest} available` : "Update available"}
        </Badge>
      ) : null}
    </span>
  );
}
