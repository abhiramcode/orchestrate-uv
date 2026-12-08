import { Bug, Check, Copy, FolderOpen, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { ErrorState } from "@/components/feedback/ErrorState";
import { notify } from "@/components/feedback/notify";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { usePageAction } from "@/lib/page-action";
import { useDiagnostics, useOpenLogFolder, useReloadEnvironment } from "../queries";

/**
 * Settings → Diagnostics (ROADMAP 6.5). The report is shown in full before it can be copied
 * (docs/SECURITY.md → Privacy); nothing is sent anywhere.
 */
export function DiagnosticsSection() {
  const [shown, setShown] = useState(false);
  const [copied, setCopied] = useState(false);
  const report = useDiagnostics(shown);
  const openLogs = useOpenLogFolder();
  const reloadEnv = useReloadEnvironment();
  const ref = useRef<HTMLElement>(null);

  // The command palette's "Show debug info" lands here.
  usePageAction({
    diagnostics: () => {
      setShown(true);
      ref.current?.scrollIntoView({ block: "start" });
    },
  });
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(t);
  }, [copied]);

  const copy = async () => {
    if (!report.data) return;
    try {
      await navigator.clipboard.writeText(report.data);
      setCopied(true);
    } catch {
      notify.error("Couldn't copy", "Select the text and copy it by hand.");
    }
  };

  return (
    <section ref={ref} className="space-y-3" aria-labelledby="diagnostics-heading">
      <div className="space-y-1">
        <h2 id="diagnostics-heading" className="font-medium text-sm">
          Diagnostics
        </h2>
        <p className="text-muted-foreground text-xs">
          For bug reports: app and uv versions, uv's folders, and the names (not values) of UV_* variables.
          Check it before you share it; it contains paths on this computer. Changed PATH or a UV_* variable
          while the app was open? Reload the environment so uv uses the new values.
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        {shown ? (
          <Button size="sm" onClick={() => void copy()} disabled={!report.data}>
            {copied ? <Check /> : <Copy />} {copied ? "Copied" : "Copy debug info"}
          </Button>
        ) : (
          <Button size="sm" variant="outline" onClick={() => setShown(true)}>
            <Bug /> Show debug info
          </Button>
        )}
        <Button size="sm" variant="outline" onClick={() => openLogs.mutate()} disabled={openLogs.isPending}>
          <FolderOpen /> Open logs folder
        </Button>
        <Button size="sm" variant="outline" onClick={() => reloadEnv.mutate()} disabled={reloadEnv.isPending}>
          <RefreshCw /> Reload environment
        </Button>
      </div>
      {!shown ? null : report.isPending ? (
        <Skeleton className="h-48 w-full" />
      ) : report.isError ? (
        <ErrorState
          error={report.error}
          onRetry={() => void report.refetch()}
          title="Couldn't collect debug info"
        />
      ) : (
        <pre className="ui-selectable max-h-80 overflow-auto rounded-md border bg-muted/60 p-3 font-mono text-xs">
          {report.data}
        </pre>
      )}
    </section>
  );
}
