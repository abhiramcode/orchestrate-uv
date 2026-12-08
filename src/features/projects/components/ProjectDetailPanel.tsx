import {
  Boxes,
  FolderOpen,
  Lock,
  MoreHorizontal,
  Package,
  Plus,
  RefreshCw,
  SearchX,
  SquareTerminal,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DataTable, type DataTableColumns } from "@/components/data/DataTable";
import { DetailList } from "@/components/data/DetailList";
import { FilterInput } from "@/components/FilterInput";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PathText } from "@/components/PathText";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { describeError } from "@/lib/errors";
import { matchesQuery } from "@/lib/filter";
import type { Dep, DepGroup, EnvPackage, ProjectDetail, ProjectStatus, ProjectSummary } from "@/lib/ipc";
import {
  useEnvPackages,
  useOpenFolder,
  useOpenTerminal,
  useProject,
  useProjectLock,
  useProjectRemove,
  useProjectStatus,
  useProjectSync,
} from "../queries";
import { AddDependencyDialog, targetValue } from "./AddDependencyDialog";
import { baseName, ENV_LABEL, LOCK_LABEL, StatusBadge } from "./status";

export type ProjectTab = "overview" | "dependencies" | "environment";

export function ProjectDetailPanel({
  path,
  tab,
  onTabChange,
  onNavigate,
  onForget,
}: {
  path: string;
  tab: ProjectTab;
  onTabChange: (tab: ProjectTab) => void;
  /** Select another project (workspace root or member). */
  onNavigate: (path: string) => void;
  /** Present for individually added projects. */
  onForget?: () => void;
}) {
  const detail = useProject(path);
  const status = useProjectStatus(path);
  const sync = useProjectSync();
  const lock = useProjectLock();
  const openFolder = useOpenFolder();
  const openTerminal = useOpenTerminal();

  if (detail.isPending) {
    return (
      <div className="space-y-3">
        <Skeleton className="h-6 w-48" />
        <Skeleton className="h-4 w-80" />
        <Skeleton className="mt-4 h-48 w-full" />
      </div>
    );
  }
  if (detail.isError) {
    return (
      <ErrorState
        error={detail.error}
        onRetry={() => void detail.refetch()}
        title="Couldn't read the project"
      />
    );
  }

  const d = detail.data;
  const s = d.summary;
  const name = s.name ?? baseName(s.path);
  const depCount = d.groups.reduce((n, g) => n + g.deps.length, 0);

  return (
    <div className="space-y-4">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0 space-y-1">
          <div className="flex items-center gap-2">
            <h2 className="truncate font-semibold text-base">{name}</h2>
            {s.version ? (
              <span className="text-muted-foreground text-sm tabular-nums">{s.version}</span>
            ) : null}
            {s.isWorkspaceRoot ? <Badge variant="secondary">Workspace</Badge> : null}
            {s.workspaceRoot ? <Badge variant="outline">Workspace member</Badge> : null}
          </div>
          <PathText path={s.path} onReveal={(p) => openFolder.mutate(p)} />
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <Button size="sm" onClick={() => sync.mutate([s.path])} disabled={sync.isPending}>
            <RefreshCw /> Sync
          </Button>
          <Button size="sm" variant="outline" onClick={() => lock.mutate([s.path])} disabled={lock.isPending}>
            <Lock /> Lock
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="size-8" aria-label="More project actions">
                <MoreHorizontal />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => openFolder.mutate(s.path)}>
                <FolderOpen /> Open folder
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => openTerminal.mutate(s.path)}>
                <SquareTerminal /> Open terminal here
              </DropdownMenuItem>
              {onForget ? (
                <DropdownMenuItem onSelect={onForget}>
                  <Trash2 /> Remove from list
                </DropdownMenuItem>
              ) : null}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      {s.problem ? (
        <div
          role="alert"
          className="flex items-start gap-2 rounded-md border border-warning/50 bg-warning/10 p-3 text-sm"
        >
          <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
          <div className="min-w-0">
            <p className="font-medium">pyproject.toml couldn't be read</p>
            <p className="break-words text-muted-foreground text-xs">{s.problem}</p>
          </div>
        </div>
      ) : null}

      <Tabs value={tab} onValueChange={(v) => onTabChange(v as ProjectTab)}>
        <TabsList>
          <TabsTrigger value="overview">Overview</TabsTrigger>
          <TabsTrigger value="dependencies">Dependencies ({depCount})</TabsTrigger>
          <TabsTrigger value="environment">Environment</TabsTrigger>
        </TabsList>
        <TabsContent value="overview" className="pt-2">
          <OverviewTab detail={d} status={status} onNavigate={onNavigate} />
        </TabsContent>
        <TabsContent value="dependencies" className="pt-2">
          <DependenciesTab detail={d} />
        </TabsContent>
        <TabsContent value="environment" className="pt-2">
          <EnvironmentTab
            summary={s}
            active={tab === "environment"}
            envMissing={status.data?.env === "missing"}
            onSync={() => sync.mutate([s.path])}
          />
        </TabsContent>
      </Tabs>
    </div>
  );
}

type StatusQuery = ReturnType<typeof useProjectStatus>;

function OverviewTab({
  detail,
  status,
  onNavigate,
}: {
  detail: ProjectDetail;
  status: StatusQuery;
  onNavigate: (path: string) => void;
}) {
  const s = detail.summary;
  const st: ProjectStatus | undefined = status.data;
  const queryError = status.isError ? describeError(status.error).summary : null;

  const badge = (kind: "lock" | "env") =>
    status.isPending ? (
      <Skeleton className="h-5 w-20" />
    ) : kind === "lock" ? (
      <StatusBadge entry={LOCK_LABEL[st?.lock ?? "unknown"]} detail={st?.error ?? queryError} />
    ) : (
      <StatusBadge entry={ENV_LABEL[st?.env ?? "unknown"]} detail={st?.error ?? queryError} />
    );

  const python = st?.envPython ?? s.venvPython;

  return (
    <div className="space-y-5">
      <DetailList
        items={[
          {
            key: "python",
            label: "Requires Python",
            value: s.requiresPython ? (
              <code className="font-mono text-xs">{s.requiresPython}</code>
            ) : (
              "Not specified"
            ),
          },
          {
            key: "lock",
            label: "Lock file",
            value: <span className="flex items-center gap-2">{badge("lock")}</span>,
          },
          {
            key: "env",
            label: "Environment",
            value: (
              <span className="flex items-center gap-2">
                {badge("env")}
                {python ? <span className="text-muted-foreground text-xs">Python {python}</span> : null}
              </span>
            ),
          },
          ...(s.workspaceRoot
            ? [
                {
                  key: "workspace",
                  label: "Workspace",
                  value: (
                    <Button
                      variant="link"
                      size="sm"
                      className="h-auto p-0"
                      onClick={() => onNavigate(s.workspaceRoot ?? "")}
                    >
                      {baseName(s.workspaceRoot)}
                    </Button>
                  ),
                },
              ]
            : []),
        ]}
      />

      {st && st.changes.length > 0 ? (
        <section className="space-y-2">
          <h3 className="font-medium text-sm">
            Sync would change {st.changes.length} {st.changes.length === 1 ? "package" : "packages"}
          </h3>
          <ul className="space-y-0.5 font-mono text-xs">
            {st.changes.map((c) => (
              <li key={`${c.name}-${c.action}`} className="flex gap-2">
                <span className="w-24 text-muted-foreground">{c.action}</span>
                <span>
                  {c.name}
                  {c.version ? ` ${c.version}` : ""}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      {detail.members.length > 0 ? (
        <section className="space-y-2">
          <h3 className="font-medium text-sm">Workspace members</h3>
          <DataTable<ProjectSummary>
            rows={detail.members}
            rowKey="path"
            onRowClick={(m) => onNavigate(m.path)}
            columns={[
              {
                title: "Name",
                key: "name",
                render: (_, m) => <span className="font-medium">{m.name ?? baseName(m.path)}</span>,
              },
              { title: "Version", key: "version", width: 120, render: (_, m) => m.version ?? "—" },
              { title: "Folder", key: "path", render: (_, m) => <PathText path={m.path} max={48} /> },
            ]}
          />
        </section>
      ) : null}
    </div>
  );
}

type DepRow = Dep & { key: string; group: DepGroup };

function groupLabel(g: DepGroup): string {
  return g.kind === "main" ? "Dependencies" : g.kind === "group" ? `Group: ${g.name}` : `Extra: ${g.name}`;
}

function DependenciesTab({ detail }: { detail: ProjectDetail }) {
  const s = detail.summary;
  const remove = useProjectRemove();
  const [filter, setFilter] = useState("");
  const [addOpen, setAddOpen] = useState(false);
  const [toRemove, setToRemove] = useState<DepRow | null>(null);

  const rows: DepRow[] = detail.groups.flatMap((g) =>
    g.deps.map((dep) => ({ ...dep, key: `${targetValue(g.kind, g.name)}/${dep.name}`, group: g })),
  );
  const q = filter.trim();
  const shown = rows.filter((r) => matchesQuery(q, r.name, groupLabel(r.group), r.locked));

  const columns: DataTableColumns<DepRow> = [
    {
      title: "Package",
      key: "name",
      width: 220,
      render: (_, r) => (
        <span className="flex items-center gap-1.5">
          <span className="font-medium">{r.name}</span>
          {r.extras.length > 0 ? (
            <span className="text-muted-foreground text-xs">[{r.extras.join(", ")}]</span>
          ) : null}
        </span>
      ),
    },
    {
      title: "Requirement",
      key: "specifier",
      render: (_, r) => (
        <span className="font-mono text-xs">
          {r.specifier ?? <span className="text-muted-foreground">any</span>}
          {r.marker ? <span className="text-muted-foreground"> ; {r.marker}</span> : null}
        </span>
      ),
    },
    {
      title: "Locked",
      key: "locked",
      width: 120,
      render: (_, r) => (
        <span className="tabular-nums">{r.locked ?? <span className="text-muted-foreground">—</span>}</span>
      ),
    },
    {
      title: "Group",
      key: "group",
      width: 160,
      render: (_, r) => (
        <Badge variant={r.group.kind === "main" ? "secondary" : "outline"} className="font-normal">
          {groupLabel(r.group)}
        </Badge>
      ),
    },
    {
      title: "",
      key: "actions",
      align: "right",
      width: 48,
      render: (_, r) => (
        <Button
          variant="ghost"
          size="icon"
          className="size-7"
          aria-label={`Remove ${r.name}`}
          disabled={!r.removeCommand}
          onClick={() => setToRemove(r)}
        >
          <Trash2 />
        </Button>
      ),
    },
  ];

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <FilterInput value={filter} onChange={setFilter} label="Filter dependencies" />
        <Button size="sm" onClick={() => setAddOpen(true)} disabled={s.problem != null}>
          <Plus /> Add dependency…
        </Button>
      </div>
      <DataTable
        rows={shown}
        columns={columns}
        rowKey="key"
        empty={
          q ? (
            <EmptyState icon={SearchX} title="No dependencies match" />
          ) : (
            <EmptyState
              icon={Package}
              title="No dependencies yet"
              description="Add a package; uv records it in pyproject.toml and locks it."
              action={
                <Button size="sm" onClick={() => setAddOpen(true)} disabled={s.problem != null}>
                  <Plus /> Add dependency…
                </Button>
              }
            />
          )
        }
      />

      <AddDependencyDialog
        open={addOpen}
        onOpenChange={setAddOpen}
        projectPath={s.path}
        projectName={s.name ?? baseName(s.path)}
        groups={detail.groups}
      />

      <ConfirmDialog
        open={toRemove != null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`Remove ${toRemove?.name ?? ""}?`}
        description={`uv removes it from ${toRemove ? groupLabel(toRemove.group).toLowerCase() : ""} in pyproject.toml, updates uv.lock and uninstalls whatever nothing else needs.`}
        command={toRemove?.removeCommand ?? undefined}
        confirmLabel="Remove"
        destructive
        onConfirm={() => {
          if (toRemove) {
            const g = toRemove.group;
            remove.mutate([s.path, toRemove.name, g.kind === "main" ? null : { kind: g.kind, name: g.name }]);
          }
          setToRemove(null);
        }}
      />
    </div>
  );
}

function EnvironmentTab({
  summary,
  active,
  envMissing,
  onSync,
}: {
  summary: ProjectSummary;
  active: boolean;
  envMissing: boolean;
  onSync: () => void;
}) {
  const packages = useEnvPackages(summary.path, active);
  const [filter, setFilter] = useState("");

  if (packages.isPending) return <Skeleton className="h-40 w-full" />;
  if (packages.isError) {
    return (
      <ErrorState
        error={packages.error}
        onRetry={() => void packages.refetch()}
        title="Couldn't list the environment's packages"
      />
    );
  }

  const q = filter.trim();
  const shown = packages.data.filter((p) => matchesQuery(q, p.name, p.version));
  const columns: DataTableColumns<EnvPackage> = [
    { title: "Package", key: "name", render: (_, p) => <span className="font-medium">{p.name}</span> },
    {
      title: "Version",
      key: "version",
      width: 160,
      render: (_, p) => <span className="tabular-nums">{p.version}</span>,
    },
  ];

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <FilterInput
          value={filter}
          onChange={setFilter}
          label="Filter packages"
          disabled={packages.data.length === 0}
        />
        <span className="text-muted-foreground text-xs">
          {packages.data.length} {packages.data.length === 1 ? "package" : "packages"} installed
        </span>
      </div>
      <DataTable
        rows={shown}
        columns={columns}
        rowKey="name"
        empty={
          q ? (
            <EmptyState icon={SearchX} title="No packages match" />
          ) : !envMissing ? (
            <EmptyState title="No packages installed" description="The environment exists but is empty." />
          ) : (
            <EmptyState
              icon={Boxes}
              title="No environment yet"
              description="Sync creates the project's .venv and installs the locked packages."
              action={
                <Button size="sm" onClick={onSync}>
                  <RefreshCw /> Sync
                </Button>
              }
            />
          )
        }
      />
    </div>
  );
}
