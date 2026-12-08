import { Boxes, Folder, FolderX, Package, TriangleAlert } from "lucide-react";
import { useMemo, useState } from "react";
import { FilterInput } from "@/components/FilterInput";
import { type TreeItem, TreeView } from "@/components/tree/TreeView";
import type { ProjectNode, ProjectSummary, ProjectsOverview } from "@/lib/ipc";
import { baseName } from "./status";

export const ADDED_ID = "added";
export const rootId = (path: string) => `root:${path}`;
export const projectId = (path: string) => `proj:${path}`;

const matches = (s: ProjectSummary, q: string) =>
  q === "" || (s.name ?? "").toLowerCase().includes(q) || s.path.toLowerCase().includes(q);

function projectItem(s: ProjectSummary, children?: TreeItem[]): TreeItem {
  return {
    id: projectId(s.path),
    label: s.name ?? baseName(s.path),
    icon: s.isWorkspaceRoot ? <Boxes /> : <Package />,
    secondary: s.problem ? (
      <TriangleAlert className="size-3.5 text-warning" aria-label="pyproject.toml problem" />
    ) : undefined,
    children,
  };
}

/** A project node (with its workspace members) if it or a member matches the search. */
function nodeItem(node: ProjectNode, q: string): TreeItem | null {
  const members = node.members.filter((m) => matches(m, q));
  if (!matches(node.summary, q) && members.length === 0) return null;
  // A matching root keeps all its members; otherwise only the matching ones show.
  const shown = matches(node.summary, q) ? node.members : members;
  return projectItem(node.summary, shown.length > 0 ? shown.map((m) => projectItem(m)) : undefined);
}

export function buildTree(overview: ProjectsOverview, query: string): TreeItem[] {
  const q = query.trim().toLowerCase();
  const items: TreeItem[] = [];
  for (const root of overview.roots) {
    const children = root.projects.map((n) => nodeItem(n, q)).filter((i): i is TreeItem => i != null);
    if (q !== "" && children.length === 0) continue;
    items.push({
      id: rootId(root.path),
      label: baseName(root.path),
      icon: root.exists ? <Folder /> : <FolderX />,
      secondary: root.exists ? String(root.projects.length) : "missing",
      children,
    });
  }
  const added = overview.added.map((n) => nodeItem(n, q)).filter((i): i is TreeItem => i != null);
  if (added.length > 0) {
    items.push({ id: ADDED_ID, label: "Added projects", icon: <Folder />, children: added });
  }
  return items;
}

/** Every id with children: folders and workspaces start expanded. */
function expandable(items: readonly TreeItem[]): string[] {
  return items.flatMap((i) => (i.children?.length ? [i.id, ...expandable(i.children)] : []));
}

export function ProjectNavigator({
  overview,
  selectedId,
  onSelect,
}: {
  overview: ProjectsOverview;
  selectedId: string | null;
  onSelect: (id: string) => void;
}) {
  const [query, setQuery] = useState("");
  const items = useMemo(() => buildTree(overview, query), [overview, query]);
  // Remount when the set of nodes changes so new folders and search results start expanded.
  const shape = useMemo(() => expandable(items).join("|"), [items]);

  return (
    <div className="space-y-2">
      <FilterInput value={query} onChange={setQuery} label="Search projects" className="w-full" />
      {items.length === 0 ? (
        <p className="px-2 py-4 text-muted-foreground text-xs">No projects match “{query.trim()}”.</p>
      ) : (
        <TreeView
          key={shape}
          items={items}
          selectedId={selectedId}
          onSelect={onSelect}
          defaultExpanded={expandable(items)}
        />
      )}
    </div>
  );
}
