import { Box, FolderGit2, FolderOpen, Package } from "lucide-react";
import { useState } from "react";
import { CommandPreview } from "@/components/CommandPreview";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DataTable } from "@/components/data/DataTable";
import { DetailList } from "@/components/data/DetailList";
import { StatGroup } from "@/components/data/StatGroup";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { ResultPanel } from "@/components/feedback/ResultPanel";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { TreeView } from "@/components/tree/TreeView";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatBytes } from "@/lib/format";
import { useTheme } from "@/theme/theme-provider";

/**
 * DEV ONLY (ROADMAP 0.2b): one of each mapped component from every library, to check visual
 * consistency in light and dark mode. Delete before v0.1.
 */
interface Row {
  key: string;
  version: string;
  implementation: string;
  arch: string;
  managed: boolean;
  path: string;
}

const ROWS: Row[] = [
  {
    key: "cpython-3.14.6",
    version: "3.14.6",
    implementation: "CPython",
    arch: "x86_64",
    managed: true,
    path: "A:\\PythonWorkspace\\python_versions\\cpython-3.14-windows-x86_64-none\\python.exe",
  },
  {
    key: "cpython-3.12.13",
    version: "3.12.13",
    implementation: "CPython",
    arch: "x86_64",
    managed: true,
    path: "A:\\PythonWorkspace\\python_versions\\cpython-3.12-windows-x86_64-none\\python.exe",
  },
  {
    key: "system-3.11",
    version: "3.11.9",
    implementation: "CPython",
    arch: "x86_64",
    managed: false,
    path: "C:\\Python311\\python.exe",
  },
];

export default function KitchenSinkPage() {
  const { resolvedTheme, setTheme } = useTheme();
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [selected, setSelected] = useState<string | null>("proj-a");

  return (
    <>
      <PageHeader
        title="Kitchen sink"
        description="shadcn/ui · antd · Blueprint, side by side."
        actions={
          <div className="flex items-center gap-2 text-sm">
            Dark
            <Switch
              checked={resolvedTheme === "dark"}
              onCheckedChange={(on) => setTheme(on ? "dark" : "light")}
              aria-label="Dark mode"
            />
          </div>
        }
      />
      <div className="space-y-8 p-6">
        <section className="space-y-3">
          <h2 className="font-medium text-sm">shadcn/ui: controls</h2>
          <div className="flex flex-wrap items-center gap-2">
            <Button>Install Python…</Button>
            <Button variant="outline">Prune</Button>
            <Button variant="secondary">Secondary</Button>
            <Button variant="ghost">Ghost</Button>
            <Button variant="destructive" onClick={() => setConfirmOpen(true)}>
              Clean cache…
            </Button>
            <Badge>Managed</Badge>
            <Badge variant="secondary">System</Badge>
            <Badge variant="outline">Outdated</Badge>
            <Input className="w-56" placeholder="Search packages" />
          </div>
          <CommandPreview command="uv cache clean" />
          <PathText path={ROWS[0]?.path ?? ""} onReveal={() => undefined} />
        </section>

        <section className="space-y-3">
          <h2 className="font-medium text-sm">antd: StatGroup / DataTable / DetailList</h2>
          <StatGroup
            items={[
              { key: "py", label: "Python versions", value: 4 },
              { key: "tools", label: "Tools", value: 8 },
              { key: "cache", label: "Cache size", value: 2.4 * 1024 ** 3, format: formatBytes },
              { key: "proj", label: "Projects", value: 12 },
            ]}
          />
          <DataTable<Row>
            rows={ROWS}
            rowKey="key"
            columns={[
              {
                title: "Version",
                dataIndex: "version",
                sorter: (a, b) => a.version.localeCompare(b.version),
              },
              { title: "Implementation", dataIndex: "implementation" },
              { title: "Arch", dataIndex: "arch" },
              {
                title: "Source",
                dataIndex: "managed",
                render: (managed: boolean) => (
                  <Badge variant={managed ? "default" : "secondary"}>{managed ? "Managed" : "System"}</Badge>
                ),
              },
              { title: "Path", dataIndex: "path", render: (p: string) => <PathText path={p} max={40} /> },
            ]}
          />
          <DetailList
            columns={2}
            items={[
              { key: "name", label: "Name", value: "my-project" },
              { key: "py", label: "Requires Python", value: ">=3.12" },
              { key: "lock", label: "Lockfile", value: <Badge variant="outline">Up to date</Badge> },
              { key: "env", label: "Environment", value: <Badge variant="outline">In sync</Badge> },
            ]}
          />
        </section>

        <section className="grid gap-6 md:grid-cols-2">
          <div className="space-y-3">
            <h2 className="font-medium text-sm">Blueprint: TreeView</h2>
            <div className="rounded-lg border p-2">
              <TreeView
                selectedId={selected}
                onSelect={setSelected}
                items={[
                  {
                    id: "root-code",
                    label: "A:\\Code",
                    icon: <FolderOpen />,
                    children: [
                      {
                        id: "proj-a",
                        label: "orchestrate-uv-helpers",
                        icon: <FolderGit2 />,
                        secondary: "3.12",
                      },
                      {
                        id: "ws",
                        label: "monorepo (workspace)",
                        icon: <Package />,
                        children: [
                          { id: "ws-api", label: "api", icon: <Box /> },
                          { id: "ws-core", label: "core", icon: <Box /> },
                        ],
                      },
                    ],
                  },
                ]}
              />
            </div>
            <p className="text-muted-foreground text-xs">Press ? for the Blueprint hotkeys dialog.</p>
          </div>
          <div className="space-y-3">
            <h2 className="font-medium text-sm">shadcn Tabs + antd Empty</h2>
            <Tabs defaultValue="deps">
              <TabsList>
                <TabsTrigger value="deps">Dependencies</TabsTrigger>
                <TabsTrigger value="env">Environment</TabsTrigger>
              </TabsList>
              <TabsContent value="deps">
                <EmptyState
                  title="No dependencies"
                  description="Add one with the button above."
                  action={<Button size="sm">Add dependency</Button>}
                />
              </TabsContent>
              <TabsContent value="env">
                <ErrorState
                  error={{
                    code: "uvFailed",
                    exitCode: 2,
                    command: "uv sync",
                    stderrTail: "error: No `pyproject.toml` found",
                  }}
                  onRetry={() => undefined}
                />
              </TabsContent>
            </Tabs>
          </div>
        </section>

        <section className="space-y-3">
          <h2 className="font-medium text-sm">antd: ResultPanel</h2>
          <div className="rounded-lg border">
            <ResultPanel
              status="success"
              title="uv is installed"
              description="uv 0.11.26 was found at C:\\Users\\you\\.local\\bin\\uv.exe"
              actions={<Button>Continue</Button>}
            />
          </div>
        </section>
      </div>

      <ConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        destructive
        title="Clean the entire cache?"
        description="uv will delete everything it has downloaded or built. Projects keep working, but the next installs will be slower."
        command="uv cache clean"
        impact="This frees about 2.4 GiB and can't be undone."
        confirmLabel="Clean cache"
        onConfirm={() => setConfirmOpen(false)}
      />
    </>
  );
}
