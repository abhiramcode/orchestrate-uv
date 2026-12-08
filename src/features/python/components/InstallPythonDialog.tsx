import { SearchX } from "lucide-react";
import { useState } from "react";
import { CommandPreview } from "@/components/CommandPreview";
import { DataTable, type DataTableColumns } from "@/components/data/DataTable";
import { FilterInput } from "@/components/FilterInput";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorState } from "@/components/feedback/ErrorState";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { describeError } from "@/lib/errors";
import { matchesQuery } from "@/lib/filter";
import type { PythonDownload } from "@/lib/ipc";
import { useInstallPreview, usePythonDownloads, usePythonInstall } from "../queries";
import { implementationLabel } from "./labels";

const COLUMNS: DataTableColumns<PythonDownload> = [
  {
    title: "Version",
    key: "version",
    render: (_, d) => (
      <span className="flex items-center gap-2">
        <span className="font-medium tabular-nums">{d.version}</span>
        {d.variant !== "default" ? (
          <Badge variant="outline" className="font-normal">
            {d.variant === "freethreaded" ? "free-threaded" : d.variant}
          </Badge>
        ) : null}
      </span>
    ),
  },
  { title: "Implementation", key: "implementation", render: (_, d) => implementationLabel(d.implementation) },
  { title: "Architecture", dataIndex: "arch", key: "arch" },
  {
    title: "",
    key: "installed",
    align: "right",
    render: (_, d) => (d.installed ? <Badge variant="secondary">Installed</Badge> : null),
  },
];

/** "Install Python…": type a version or pick a download; the exact command is shown before running. */
export function InstallPythonDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [request, setRequest] = useState("");
  const [setDefault, setSetDefault] = useState(false);
  const [allVersions, setAllVersions] = useState(false);
  const [filter, setFilter] = useState("");

  const downloads = usePythonDownloads(allVersions, open);
  const preview = useInstallPreview(request, setDefault);
  const install = usePythonInstall();

  const trimmed = request.trim();
  // The preview query validates the request in the backend; only a fresh success enables Install.
  const valid = trimmed.length > 0 && preview.isSuccess && !preview.isPlaceholderData;
  const selectedKey = downloads.data?.find((d) => d.request === trimmed)?.key ?? null;

  const submit = () => {
    if (!valid) return;
    install.mutate([trimmed, setDefault], { onSuccess: () => onOpenChange(false) });
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Install Python</DialogTitle>
          <DialogDescription>
            uv downloads a standalone Python build into its Python folder. Nothing system-wide is changed.
          </DialogDescription>
        </DialogHeader>

        <form
          className="space-y-3"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="space-y-1.5">
            <Label htmlFor="python-request">Version</Label>
            <Input
              id="python-request"
              value={request}
              onChange={(e) => setRequest(e.target.value)}
              placeholder="3.13, 3.12.4, 3.14t, pypy@3.10 … or pick one below"
              spellCheck={false}
              autoComplete="off"
              className="font-mono text-xs"
            />
          </div>
          <div className="flex items-center gap-2">
            <Checkbox
              id="python-default"
              checked={setDefault}
              onCheckedChange={(checked) => setSetDefault(checked === true)}
            />
            <Label htmlFor="python-default" className="font-normal">
              Make it the default Python (used outside projects)
            </Label>
          </div>
          {trimmed.length === 0 ? null : preview.isError ? (
            <p role="alert" className="text-destructive text-xs">
              {describeError(preview.error).summary}
            </p>
          ) : preview.data ? (
            <CommandPreview command={preview.data} />
          ) : null}
        </form>

        <section className="space-y-2">
          <div className="flex items-center justify-between">
            <h3 className="font-medium text-sm">Available downloads</h3>
            <div className="flex items-center gap-3">
              <FilterInput value={filter} onChange={setFilter} label="Filter downloads" className="w-40" />
              <Switch id="python-all-versions" checked={allVersions} onCheckedChange={setAllVersions} />
              <Label htmlFor="python-all-versions" className="font-normal text-xs">
                Show every patch version
              </Label>
            </div>
          </div>
          {downloads.isError ? (
            <ErrorState
              error={downloads.error}
              onRetry={() => void downloads.refetch()}
              title="Couldn't load the list of downloads"
            />
          ) : (
            <div className="max-h-72 overflow-auto rounded-md border">
              <DataTable
                rows={(downloads.data ?? []).filter((d) =>
                  matchesQuery(filter, d.version, implementationLabel(d.implementation), d.variant, d.arch),
                )}
                columns={COLUMNS}
                rowKey="key"
                loading={downloads.isPending}
                height={260}
                selectedKey={selectedKey}
                onRowClick={(d) => setRequest(d.request)}
                empty={
                  filter.trim() ? (
                    <EmptyState icon={SearchX} title="No downloads match" />
                  ) : (
                    <EmptyState title="No downloads available" description="uv found nothing to install." />
                  )
                }
              />
            </div>
          )}
        </section>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button onClick={submit} disabled={!valid || install.isPending}>
            Install
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
