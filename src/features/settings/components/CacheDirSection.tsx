import { TriangleAlert } from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DiffView } from "@/components/DiffView";
import { notify } from "@/components/feedback/notify";
import { PathText } from "@/components/PathText";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { ProvenanceBadge } from "@/features/overview/components/LocationsList";
import { useUvDirs } from "@/features/overview/queries";
import { describeError } from "@/lib/errors";
import type { UvConfigChange, UvConfigSaved } from "@/lib/ipc";
import { useCacheCleanPrevious, usePreviewUvConfig, useSetUvConfig } from "../queries";

/**
 * Move uv's cache by setting `cache-dir` in the user uv.toml (docs/UV_INTEGRATION.md → Files we WRITE).
 * Flow: type a folder → review the diff → save (backup first) → optionally clear the old folder through uv.
 */
export function CacheDirSection() {
  const dirs = useUvDirs();
  const preview = usePreviewUvConfig();
  const save = useSetUvConfig();
  const cleanPrevious = useCacheCleanPrevious();
  const [draft, setDraft] = useState("");
  const [change, setChange] = useState<UvConfigChange | null>(null);
  const [saved, setSaved] = useState<UvConfigSaved | null>(null);

  const current = dirs.data?.cache;

  const review = () => {
    if (!draft.trim()) return;
    preview.mutate({ key: "cacheDir", value: draft }, { onSuccess: setChange });
  };

  return (
    <section className="space-y-3">
      <div className="space-y-1">
        <h2 className="font-medium text-sm">Cache folder</h2>
        <p className="text-muted-foreground text-xs">
          Where uv keeps downloaded and built packages. Changing it edits your user uv.toml; nothing is moved.
        </p>
      </div>
      <div className="flex min-w-0 items-center gap-2 text-sm">
        <span className="shrink-0 text-muted-foreground">Now:</span>
        {dirs.isPending ? (
          <Skeleton className="h-4 w-64" />
        ) : current ? (
          <>
            <PathText path={current.path} />
            <ProvenanceBadge loc={current} />
          </>
        ) : (
          <span className="text-muted-foreground">Not reported by uv</span>
        )}
      </div>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          review();
        }}
      >
        <Input
          value={draft}
          onChange={(e) => {
            setDraft(e.target.value);
            preview.reset();
          }}
          placeholder="New folder, e.g. D:\uv-cache"
          aria-label="New cache folder"
          className="font-mono text-xs"
          spellCheck={false}
        />
        <Button type="submit" size="sm" disabled={!draft.trim() || preview.isPending}>
          Review change…
        </Button>
      </form>
      {preview.isError ? (
        <p role="alert" className="text-destructive text-xs">
          {describeError(preview.error).summary}
        </p>
      ) : null}
      {current?.source === "env" ? (
        <p className="flex items-start gap-1.5 text-xs">
          <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-warning" aria-hidden />
          <span>
            The {current.setBy ?? "environment"} variable sets the cache folder now, and it wins over uv.toml.
            To move the cache, change or remove that variable instead.
          </span>
        </p>
      ) : null}

      <ConfirmDialog
        open={change != null}
        onOpenChange={(open) => !open && setChange(null)}
        title="Save the new cache folder to uv.toml?"
        description={
          change ? (
            <>
              {change.createsFile ? "Creates " : "Edits "}
              <span className="break-all font-mono">{change.path}</span>
              {change.backupPath ? (
                <>
                  {" "}
                  after copying it to <span className="break-all font-mono">{change.backupPath}</span>
                </>
              ) : null}
              .
            </>
          ) : null
        }
        impact={
          change?.configDisabled
            ? "UV_NO_CONFIG is set, so uv ignores uv.toml: this change has no effect until it's removed."
            : change?.overriddenBy
              ? `${change.overriddenBy} is set and wins over uv.toml: uv keeps using the current folder until that variable is removed.`
              : "Keep the cache on the same drive as your projects: across drives uv copies files instead of linking them, which is slower and uses more space."
        }
        confirmLabel="Save"
        onConfirm={() => {
          if (!change) return;
          save.mutate(
            { key: "cacheDir", value: change.value, base: change.base },
            {
              onSuccess: (result) => {
                setDraft("");
                if (result.previousCacheDir) setSaved(result);
                else notify.success("Saved uv.toml", "uv's cache folder didn't change (see the warning).");
              },
            },
          );
          setChange(null);
        }}
      >
        {change ? <DiffView lines={change.diff} /> : null}
      </ConfirmDialog>

      <ConfirmDialog
        open={saved != null}
        onOpenChange={(open) => !open && setSaved(null)}
        title="Clear the old cache folder?"
        description={
          <>
            uv now uses the new folder. The old one,{" "}
            <span className="break-all font-mono">{saved?.previousCacheDir}</span>, still holds its files. You
            can clear it now, or keep it and do it later.
          </>
        }
        command={saved?.cleanPreviousCommand ?? undefined}
        confirmLabel="Clear old cache"
        destructive
        onConfirm={() => {
          cleanPrevious.mutate([]);
          setSaved(null);
        }}
      />
    </section>
  );
}
