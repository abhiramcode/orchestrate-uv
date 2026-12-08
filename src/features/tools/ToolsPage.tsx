import {
  ArrowUpCircle,
  CircleCheck,
  MoreHorizontal,
  Plus,
  SearchX,
  Terminal,
  Trash2,
  TriangleAlert,
  Wrench,
} from "lucide-react";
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
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useUvStatus } from "@/features/overview/queries";
import { matchesQuery } from "@/lib/filter";
import type { OutdatedTool, Tool, ToolsOverview } from "@/lib/ipc";
import { usePageAction } from "@/lib/page-action";
import { useActivityStore } from "@/stores/activity";
import { InstallToolDialog } from "./components/InstallToolDialog";
import { useOutdatedTools, useTools, useToolUninstall, useToolUpdateShell, useToolUpgrade } from "./queries";

type Row = Tool & { latest: string | null };

export default function ToolsPage() {
  const tools = useTools();
  const status = useUvStatus();
  const canCheckUpdates = status.data?.capabilities?.toolOutdated === true;
  const outdated = useOutdatedTools(canCheckUpdates && tools.isSuccess);
  const upgrade = useToolUpgrade();
  const uninstall = useToolUninstall();

  const [installOpen, setInstallOpen] = useState(false);
  usePageAction({ install: () => setInstallOpen(true) });
  const [toRemove, setToRemove] = useState<Tool | null>(null);
  const [upgradeAllOpen, setUpgradeAllOpen] = useState(false);
  const [onlyUpdates, setOnlyUpdates] = useState(false);
  const [filter, setFilter] = useState("");

  const rows = mergeLatest(tools.data?.tools ?? [], outdated.data ?? []);
  const updatable = rows.filter((r) => r.latest != null);
  const shown = (onlyUpdates ? updatable : rows).filter((t) =>
    matchesQuery(filter, t.name, t.version, ...t.executables.map((e) => e.name)),
  );

  const columns: DataTableColumns<Row> = [
    {
      title: "Name",
      key: "name",
      width: 220,
      render: (_, t) => (
        <span className="flex items-center gap-2">
          <span className="font-medium">{t.name}</span>
          {t.extras.length > 0 ? (
            <span className="text-muted-foreground text-xs">[{t.extras.join(", ")}]</span>
          ) : null}
          {t.problem ? (
            <Tooltip>
              <TooltipTrigger asChild>
                <TriangleAlert className="size-3.5 text-warning" aria-label="Problem" />
              </TooltipTrigger>
              <TooltipContent className="max-w-sm">{t.problem}</TooltipContent>
            </Tooltip>
          ) : null}
        </span>
      ),
    },
    {
      title: "Version",
      key: "version",
      width: 200,
      render: (_, t) => <VersionCell tool={t} />,
    },
    {
      title: "Python",
      key: "python",
      width: 100,
      render: (_, t) => <span className="tabular-nums">{t.pythonVersion ?? t.pythonRequest ?? "—"}</span>,
    },
    {
      title: "Commands",
      key: "executables",
      render: (_, t) =>
        t.executables.length === 0 ? (
          <span className="text-muted-foreground">—</span>
        ) : (
          <span className="flex flex-wrap gap-1">
            {t.executables.map((e) => (
              <Tooltip key={e.name}>
                <TooltipTrigger asChild>
                  <Badge variant="outline" className="font-mono font-normal">
                    {e.name}
                  </Badge>
                </TooltipTrigger>
                <TooltipContent className="font-mono">
                  {e.path ?? "Not found in the tools folder"}
                </TooltipContent>
              </Tooltip>
            ))}
          </span>
        ),
    },
    {
      title: "",
      key: "actions",
      align: "right",
      width: 48,
      render: (_, t) => (
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon" className="size-7" aria-label={`Actions for ${t.name}`}>
              <MoreHorizontal />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem
              disabled={t.pinned || upgrade.isPending}
              onSelect={() => upgrade.mutate([t.name])}
            >
              <ArrowUpCircle /> {t.pinned ? "Upgrade (pinned to an exact version)" : "Upgrade"}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem variant="destructive" onSelect={() => setToRemove(t)}>
              <Trash2 /> Uninstall…
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      ),
    },
  ];

  return (
    <>
      <PageHeader
        title="Tools"
        description="Command-line tools installed with uv, each in its own isolated environment."
        actions={
          <>
            <Button
              size="sm"
              variant="outline"
              disabled={!tools.data || tools.data.tools.length === 0}
              onClick={() => setUpgradeAllOpen(true)}
            >
              <ArrowUpCircle /> Upgrade all…
            </Button>
            <Button size="sm" onClick={() => setInstallOpen(true)}>
              <Plus /> Install tool…
            </Button>
          </>
        }
      />
      <div className="space-y-4 p-6">
        {tools.isPending ? (
          <Skeleton className="h-40 w-full" />
        ) : tools.isError ? (
          <ErrorState error={tools.error} onRetry={() => void tools.refetch()} title="Couldn't list tools" />
        ) : (
          <>
            {tools.data.binOnPath ? null : <PathWarning overview={tools.data} />}
            {tools.data.tools.length > 0 ? (
              <FilterInput value={filter} onChange={setFilter} label="Filter tools" />
            ) : null}
            {tools.data.tools.length > 0 ? (
              <UpdatesBar
                canCheck={canCheckUpdates}
                checking={outdated.isFetching}
                failed={outdated.isError}
                count={updatable.length}
                onlyUpdates={onlyUpdates}
                onOnlyUpdatesChange={setOnlyUpdates}
                onRecheck={() => void outdated.refetch()}
              />
            ) : null}
            <DataTable
              rows={shown}
              columns={columns}
              rowKey="name"
              empty={
                filter.trim() ? (
                  <EmptyState icon={SearchX} title="No tools match" />
                ) : onlyUpdates ? (
                  <EmptyState icon={CircleCheck} title="Everything is up to date" />
                ) : (
                  <EmptyState
                    icon={Wrench}
                    title="No tools installed"
                    description="Install a command-line tool like ruff or black; it gets its own environment."
                    action={
                      <Button size="sm" onClick={() => setInstallOpen(true)}>
                        <Plus /> Install tool…
                      </Button>
                    }
                  />
                )
              }
            />
          </>
        )}
      </div>

      <InstallToolDialog open={installOpen} onOpenChange={setInstallOpen} />

      <ConfirmDialog
        open={upgradeAllOpen}
        onOpenChange={setUpgradeAllOpen}
        title="Upgrade all tools?"
        description="uv upgrades every tool to the newest version its constraints allow. Tools pinned to an exact version stay as they are."
        command={tools.data?.upgradeAllCommand}
        confirmLabel="Upgrade all"
        onConfirm={() => {
          upgrade.mutate([null]);
          setUpgradeAllOpen(false);
        }}
      />

      <ConfirmDialog
        open={toRemove != null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`Uninstall ${toRemove?.name ?? ""}?`}
        description="uv removes the tool's environment and its commands from the tools folder."
        command={toRemove?.uninstallCommand}
        impact={
          toRemove && toRemove.executables.length > 0
            ? `These commands will stop working: ${toRemove.executables.map((e) => e.name).join(", ")}.`
            : undefined
        }
        confirmLabel="Uninstall"
        destructive
        onConfirm={() => {
          if (toRemove) uninstall.mutate([toRemove.name]);
          setToRemove(null);
        }}
      />
    </>
  );
}

function mergeLatest(tools: readonly Tool[], outdated: readonly OutdatedTool[]): Row[] {
  const latest = new Map(outdated.map((o) => [o.name.toLowerCase(), o.latest]));
  return tools.map((t) => ({ ...t, latest: latest.get(t.name.toLowerCase()) ?? null }));
}

function VersionCell({ tool }: { tool: Row }) {
  return (
    <span className="flex items-center gap-2">
      <span className="tabular-nums">{tool.version ?? "—"}</span>
      {tool.specifier ? (
        <Tooltip>
          <TooltipTrigger asChild>
            <Badge variant="outline" className="font-mono font-normal">
              {tool.specifier}
            </Badge>
          </TooltipTrigger>
          <TooltipContent>
            {tool.pinned
              ? "Pinned: upgrades leave this version alone. Reinstall with a different version to change it."
              : "Version constraint from install time; upgrades stay within it."}
          </TooltipContent>
        </Tooltip>
      ) : null}
      {tool.latest ? (
        <Tooltip>
          <TooltipTrigger asChild>
            <Badge variant="secondary" className="tabular-nums">
              {tool.latest} available
            </Badge>
          </TooltipTrigger>
          <TooltipContent className="max-w-sm">
            {tool.specifier
              ? `Newest release is ${tool.latest}. Your constraint ${tool.specifier} may keep the current version when you upgrade.`
              : `Newest release is ${tool.latest}.`}
          </TooltipContent>
        </Tooltip>
      ) : null}
    </span>
  );
}

function UpdatesBar({
  canCheck,
  checking,
  failed,
  count,
  onlyUpdates,
  onOnlyUpdatesChange,
  onRecheck,
}: {
  canCheck: boolean;
  checking: boolean;
  failed: boolean;
  count: number;
  onlyUpdates: boolean;
  onOnlyUpdatesChange: (v: boolean) => void;
  onRecheck: () => void;
}) {
  if (!canCheck) {
    return (
      <p className="text-muted-foreground text-xs">
        Update this app's uv to see which tools have newer versions.
      </p>
    );
  }
  return (
    <div className="flex items-center justify-between gap-4">
      <p className="text-muted-foreground text-xs" aria-live="polite">
        {checking
          ? "Checking for updates…"
          : failed
            ? "Couldn't check for updates."
            : count === 0
              ? "All tools are up to date."
              : `${count} ${count === 1 ? "tool has" : "tools have"} a newer version.`}
        {!checking ? (
          <Button variant="link" size="sm" className="h-auto px-1.5 text-xs" onClick={onRecheck}>
            Check again
          </Button>
        ) : null}
      </p>
      <div className="flex items-center gap-2">
        <Switch id="tools-only-updates" checked={onlyUpdates} onCheckedChange={onOnlyUpdatesChange} />
        <Label htmlFor="tools-only-updates" className="font-normal text-xs">
          Updates available only
        </Label>
      </div>
    </div>
  );
}

/** The tools folder isn't on PATH: tool commands won't be found in a terminal. Offer `uv tool update-shell`. */
function PathWarning({ overview }: { overview: ToolsOverview }) {
  const [confirmOpen, setConfirmOpen] = useState(false);
  const updateShell = useToolUpdateShell();
  // This app's environment was captured at startup, so a successful update shows up only after a restart.
  const updated = useActivityStore((s) =>
    Object.values(s.ops).some((o) => o.kind === "toolUpdateShell" && o.status === "succeeded"),
  );

  return (
    <div
      role="status"
      className="flex items-start gap-3 rounded-md border border-warning/50 bg-warning/10 p-3"
    >
      <Terminal className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
      <div className="min-w-0 flex-1 space-y-1 text-sm">
        {updated ? (
          <>
            <p className="font-medium">The tools folder was added to PATH</p>
            <p className="text-muted-foreground text-xs">
              New terminals will find your tools. This app will notice the change after it restarts.
            </p>
          </>
        ) : (
          <>
            <p className="font-medium">Tool commands aren't on your PATH</p>
            <p className="text-muted-foreground text-xs">
              Terminals won't find commands installed here until{" "}
              {overview.binDir ? <PathText path={overview.binDir} max={48} /> : "the tools folder"} is on
              PATH.
            </p>
          </>
        )}
      </div>
      {updated ? null : (
        <Button
          size="sm"
          variant="outline"
          onClick={() => setConfirmOpen(true)}
          disabled={updateShell.isPending}
        >
          Add to PATH…
        </Button>
      )}
      <ConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        title="Add the tools folder to PATH?"
        description="uv adds its tools folder to your PATH by editing your shell profile (on Windows, your user environment variables)."
        command={overview.updateShellCommand}
        impact="Open terminals keep their old PATH; new ones pick up the change."
        confirmLabel="Add to PATH"
        onConfirm={() => {
          updateShell.mutate([]);
          setConfirmOpen(false);
        }}
      />
    </div>
  );
}
