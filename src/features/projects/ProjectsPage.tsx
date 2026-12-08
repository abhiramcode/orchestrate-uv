import {
  FolderGit2,
  FolderOpen,
  FolderPlus,
  MousePointerClick,
  PackagePlus,
  RefreshCw,
  TriangleAlert,
} from "lucide-react";
import { useState } from "react";
import { DetailList } from "@/components/data/DetailList";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import type { ProjectsOverview, WatchedRoot } from "@/lib/ipc";
import { usePageAction } from "@/lib/page-action";
import { ProjectDetailPanel, type ProjectTab } from "./components/ProjectDetailPanel";
import { ADDED_ID, ProjectNavigator, projectId, rootId } from "./components/ProjectNavigator";
import {
  chooseFolder,
  useAddProject,
  useAddWatchRoot,
  useOpenFolder,
  useProjects,
  useRemoveProject,
  useRemoveWatchRoot,
} from "./queries";

export default function ProjectsPage() {
  const projects = useProjects();
  const addRoot = useAddWatchRoot();
  const addProject = useAddProject();
  const [selected, setSelected] = useState<string | null>(null);
  const [tab, setTab] = useState<ProjectTab>("overview");

  const addFolder = () =>
    void chooseFolder("Choose a folder to scan for projects", (path) =>
      addRoot.mutate(path, { onSuccess: () => setSelected(rootId(path)) }),
    );
  const addOne = () =>
    void chooseFolder("Choose a project folder (with pyproject.toml)", (path) =>
      addProject.mutate(path, { onSuccess: () => setSelected(projectId(path)) }),
    );

  usePageAction({
    "add-folder": addFolder,
    "add-project": addOne,
    select: (path) => {
      if (path) setSelected(projectId(path));
    },
  });

  const overview = projects.data;
  const empty = overview != null && overview.roots.length === 0 && overview.added.length === 0;

  return (
    <>
      <PageHeader
        title="Projects"
        description="Python projects managed by uv: dependencies, lock file and environment."
        actions={
          <>
            <Button
              size="sm"
              variant="ghost"
              aria-label="Scan again"
              disabled={projects.isFetching}
              onClick={() => void projects.refetch()}
            >
              <RefreshCw className={projects.isFetching ? "animate-spin" : undefined} />
            </Button>
            <Button size="sm" variant="outline" onClick={addOne} disabled={addProject.isPending}>
              <PackagePlus /> Add project…
            </Button>
            <Button size="sm" onClick={addFolder} disabled={addRoot.isPending}>
              <FolderPlus /> Add folder…
            </Button>
          </>
        }
      />
      <div className="p-6">
        {projects.isPending ? (
          <div className="grid grid-cols-[16rem_1fr] gap-6">
            <Skeleton className="h-64 w-full" />
            <Skeleton className="h-64 w-full" />
          </div>
        ) : projects.isError ? (
          <ErrorState
            error={projects.error}
            onRetry={() => void projects.refetch()}
            title="Couldn't list projects"
          />
        ) : empty ? (
          <EmptyState
            icon={FolderGit2}
            title="No projects yet"
            description="Add a folder and every uv project inside it shows up here, or add a single project."
            action={
              <div className="flex justify-center gap-2">
                <Button size="sm" variant="outline" onClick={addOne}>
                  <PackagePlus /> Add project…
                </Button>
                <Button size="sm" onClick={addFolder}>
                  <FolderPlus /> Add folder…
                </Button>
              </div>
            }
          />
        ) : overview ? (
          <div className="grid grid-cols-[16rem_minmax(0,1fr)] gap-6">
            <aside className="min-w-0 border-r pr-4">
              <ProjectNavigator overview={overview} selectedId={selected} onSelect={setSelected} />
            </aside>
            <section className="min-w-0">
              <Selection
                overview={overview}
                selected={selected}
                tab={tab}
                onTabChange={setTab}
                onSelect={setSelected}
              />
            </section>
          </div>
        ) : null}
      </div>
    </>
  );
}

function Selection({
  overview,
  selected,
  tab,
  onTabChange,
  onSelect,
}: {
  overview: ProjectsOverview;
  selected: string | null;
  tab: ProjectTab;
  onTabChange: (tab: ProjectTab) => void;
  onSelect: (id: string | null) => void;
}) {
  const removeProject = useRemoveProject();

  if (selected?.startsWith("proj:")) {
    const path = selected.slice("proj:".length);
    const added = overview.added.some((n) => n.summary.path === path);
    return (
      <ProjectDetailPanel
        key={path}
        path={path}
        tab={tab}
        onTabChange={onTabChange}
        onNavigate={(p) => onSelect(projectId(p))}
        onForget={added ? () => removeProject.mutate(path, { onSuccess: () => onSelect(null) }) : undefined}
      />
    );
  }
  if (selected?.startsWith("root:")) {
    const root = overview.roots.find((r) => rootId(r.path) === selected);
    if (root) return <RootPanel root={root} onRemoved={() => onSelect(null)} />;
  }
  if (selected === ADDED_ID) {
    return (
      <p className="text-muted-foreground text-sm">
        Projects added one at a time, outside any watched folder. Select one to see its details.
      </p>
    );
  }
  return (
    <EmptyState
      icon={MousePointerClick}
      title="Select a project"
      description="Pick a project on the left to see its details."
    />
  );
}

function RootPanel({ root, onRemoved }: { root: WatchedRoot; onRemoved: () => void }) {
  const remove = useRemoveWatchRoot();
  const openFolder = useOpenFolder();
  const count = root.projects.reduce((n, p) => n + 1 + p.members.length, 0);

  return (
    <div className="space-y-4">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0 space-y-1">
          <h2 className="font-semibold text-base">Watched folder</h2>
          <PathText path={root.path} onReveal={root.exists ? (p) => openFolder.mutate(p) : undefined} />
        </div>
        <div className="flex shrink-0 gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={!root.exists}
            onClick={() => openFolder.mutate(root.path)}
          >
            <FolderOpen /> Open folder
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={remove.isPending}
            onClick={() => remove.mutate(root.path, { onSuccess: onRemoved })}
          >
            Stop watching
          </Button>
        </div>
      </div>
      {!root.exists ? (
        <Banner>This folder no longer exists. Stop watching it, or restore the folder and scan again.</Banner>
      ) : root.truncated ? (
        <Banner>
          The scan stopped early because the folder is very large; some projects may be missing.
        </Banner>
      ) : null}
      <DetailList
        items={[
          { key: "projects", label: "Projects found", value: count },
          {
            key: "workspaces",
            label: "Workspaces",
            value: root.projects.filter((p) => p.summary.isWorkspaceRoot).length,
          },
        ]}
      />
      <p className="text-muted-foreground text-xs">
        Stopping watching only removes the folder from this list. Nothing on disk changes.
      </p>
    </div>
  );
}

function Banner({ children }: { children: React.ReactNode }) {
  return (
    <div
      role="status"
      className="flex items-start gap-2 rounded-md border border-warning/50 bg-warning/10 p-3 text-sm"
    >
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
      <p>{children}</p>
    </div>
  );
}
