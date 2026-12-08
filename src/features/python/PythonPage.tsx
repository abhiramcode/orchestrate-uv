import { Box, MoreHorizontal, Plus, SearchX, Star, Trash2 } from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DataTable, type DataTableColumns } from "@/components/data/DataTable";
import { FilterInput } from "@/components/FilterInput";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { PathText } from "@/components/PathText";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { matchesQuery } from "@/lib/filter";
import type { PythonInstall } from "@/lib/ipc";
import { usePageAction } from "@/lib/page-action";
import { InstallPythonDialog } from "./components/InstallPythonDialog";
import { implementationLabel } from "./components/labels";
import { usePythonPinGlobal, usePythons, usePythonUninstall } from "./queries";

export default function PythonPage() {
  const pythons = usePythons();
  const [installOpen, setInstallOpen] = useState(false);
  usePageAction({ install: () => setInstallOpen(true) });
  const [toRemove, setToRemove] = useState<PythonInstall | null>(null);
  const [filter, setFilter] = useState("");
  const pin = usePythonPinGlobal();
  const uninstall = usePythonUninstall();

  const columns: DataTableColumns<PythonInstall> = [
    {
      title: "Version",
      key: "version",
      width: 190,
      render: (_, p) => (
        <span className="flex items-center gap-2">
          <span className="font-medium tabular-nums">{p.version}</span>
          {p.variant !== "default" ? (
            <Badge variant="outline" className="font-normal">
              {p.variant === "freethreaded" ? "free-threaded" : p.variant}
            </Badge>
          ) : null}
          {p.isDefault ? (
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex items-center gap-1 text-primary text-xs">
                  <Star className="size-3.5 fill-current" aria-hidden /> Default
                </span>
              </TooltipTrigger>
              <TooltipContent>The Python uv uses outside of projects</TooltipContent>
            </Tooltip>
          ) : null}
        </span>
      ),
    },
    {
      title: "Implementation",
      key: "implementation",
      width: 130,
      render: (_, p) => implementationLabel(p.implementation),
    },
    { title: "Architecture", dataIndex: "arch", key: "arch", width: 110 },
    {
      title: "Source",
      key: "managed",
      width: 140,
      render: (_, p) =>
        p.managed ? (
          <Badge variant="secondary">Installed by uv</Badge>
        ) : (
          <Badge variant="outline">System</Badge>
        ),
    },
    {
      title: "Location",
      key: "path",
      render: (_, p) => (
        <span className="flex min-w-0 items-center gap-2">
          <PathText path={p.path} max={36} />
          {p.aliases.length > 0 ? (
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="shrink-0 text-muted-foreground text-xs">+{p.aliases.length}</span>
              </TooltipTrigger>
              <TooltipContent className="max-w-xl font-mono">
                <div className="mb-1 font-sans">Also available as:</div>
                {p.aliases.map((a) => (
                  <div key={a} className="break-all">
                    {a}
                  </div>
                ))}
              </TooltipContent>
            </Tooltip>
          ) : null}
        </span>
      ),
    },
    {
      title: "",
      key: "actions",
      align: "right",
      width: 48,
      render: (_, p) => (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              className="size-7"
              aria-label={`Actions for Python ${p.version}`}
            >
              <MoreHorizontal />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem
              disabled={p.isDefault || pin.isPending}
              onSelect={() => pin.mutate([p.request])}
            >
              <Star /> Make default
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem variant="destructive" disabled={!p.managed} onSelect={() => setToRemove(p)}>
              <Trash2 /> {p.managed ? "Uninstall…" : "Uninstall (not installed by uv)"}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      ),
    },
  ];

  return (
    <>
      <PageHeader
        title="Python"
        description="Python versions on this computer. uv installs its own builds without touching system Python."
        actions={
          <Button size="sm" onClick={() => setInstallOpen(true)}>
            <Plus /> Install Python…
          </Button>
        }
      />
      <div className="space-y-3 p-6">
        {pythons.isPending ? (
          <Skeleton className="h-40 w-full" />
        ) : pythons.isError ? (
          <ErrorState
            error={pythons.error}
            onRetry={() => void pythons.refetch()}
            title="Couldn't list Python versions"
          />
        ) : (
          <>
            {pythons.data.length > 0 ? (
              <FilterInput value={filter} onChange={setFilter} label="Filter Python versions" />
            ) : null}
            <DataTable
              rows={pythons.data.filter((p) =>
                matchesQuery(
                  filter,
                  p.version,
                  implementationLabel(p.implementation),
                  p.path,
                  p.variant,
                  p.arch,
                ),
              )}
              columns={columns}
              rowKey="path"
              empty={
                filter ? (
                  <EmptyState icon={SearchX} title="No Python versions match" />
                ) : (
                  <EmptyState
                    icon={Box}
                    title="No Python versions found"
                    description="Install one with uv; it won't affect any Python you already have."
                    action={
                      <Button size="sm" onClick={() => setInstallOpen(true)}>
                        <Plus /> Install Python…
                      </Button>
                    }
                  />
                )
              }
            />
          </>
        )}
      </div>

      <InstallPythonDialog open={installOpen} onOpenChange={setInstallOpen} />

      <ConfirmDialog
        open={toRemove != null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`Uninstall Python ${toRemove?.version ?? ""}?`}
        description="uv removes this Python build from its Python folder."
        command={toRemove?.uninstallCommand ?? undefined}
        impact={
          toRemove?.isDefault
            ? "This is your default Python. Virtual environments and tools that use it will stop working until they're recreated."
            : "Virtual environments and tools that use it will stop working until they're recreated."
        }
        confirmLabel="Uninstall"
        destructive
        onConfirm={() => {
          if (toRemove) uninstall.mutate([toRemove.key]);
          setToRemove(null);
        }}
      />
    </>
  );
}
