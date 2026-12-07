import { DetailList } from "@/components/data/DetailList";
import { StatGroup } from "@/components/data/StatGroup";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { Skeleton } from "@/components/ui/skeleton";
import { useUvStatus } from "./queries";

export default function OverviewPage() {
  const status = useUvStatus();

  return (
    <>
      <PageHeader title="Overview" description="Your Python setup at a glance." />
      <div className="space-y-6 p-6">
        <StatGroup
          loading={status.isPending}
          items={[
            { key: "python", label: "Python versions", value: null, hint: "Phase 2" },
            { key: "tools", label: "Tools", value: null, hint: "Phase 3" },
            { key: "cache", label: "Cache size", value: null, hint: "Phase 4" },
            { key: "projects", label: "Projects", value: null, hint: "Phase 5" },
          ]}
        />

        <section className="space-y-2">
          <h2 className="font-medium text-sm">uv</h2>
          {status.isPending ? (
            <Skeleton className="h-20 w-full" />
          ) : status.isError ? (
            <ErrorState
              error={status.error}
              onRetry={() => void status.refetch()}
              title="Couldn't check uv"
            />
          ) : (
            <DetailList
              items={[
                { key: "version", label: "Version", value: status.data.version ?? "Not found" },
                {
                  key: "path",
                  label: "Executable",
                  value: status.data.path ? <PathText path={status.data.path} /> : "—",
                },
                { key: "method", label: "Installed via", value: status.data.installMethod },
              ]}
            />
          )}
        </section>
      </div>
    </>
  );
}
