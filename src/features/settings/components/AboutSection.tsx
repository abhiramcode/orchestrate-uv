import { ArrowUpCircle, Check, RefreshCw } from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { DetailList } from "@/components/data/DetailList";
import { Button } from "@/components/ui/button";
import { describeError } from "@/lib/errors";
import { useAppUpdate, useInstallAppUpdate } from "../queries";

/**
 * Settings → About: version, the "unofficial" note, and this app's own updates (ROADMAP Phase 7).
 * The update check runs only when asked: the app makes no background requests to GitHub.
 */
export function AboutSection() {
  const [asked, setAsked] = useState(false);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const check = useAppUpdate(asked);
  const install = useInstallAppUpdate();
  const data = check.data;

  const status = !asked ? null : check.isFetching ? (
    "Checking…"
  ) : check.isError ? (
    <span className="text-destructive">{describeError(check.error).summary}</span>
  ) : data?.state === "upToDate" ? (
    <span className="flex items-center gap-1">
      <Check className="size-3.5 text-success" aria-hidden /> You have the latest version.
    </span>
  ) : data?.state === "available" ? (
    `Version ${data.version ?? ""} is available.`
  ) : data?.state === "notConfigured" ? (
    "Automatic updates aren't set up in this build. Download new versions from the project's releases page."
  ) : data?.state === "unknown" ? (
    <span className="text-destructive">Couldn't check for updates{data.error ? `: ${data.error}` : "."}</span>
  ) : null;

  return (
    <section className="space-y-3" aria-labelledby="about-heading">
      <h2 id="about-heading" className="font-medium text-sm">
        About
      </h2>
      <DetailList
        items={[
          { key: "version", label: "Version", value: data?.currentVersion ?? __APP_VERSION__ },
          {
            key: "note",
            label: "Note",
            value:
              "An unofficial, community-made app. Not affiliated with or endorsed by Astral, the makers of uv.",
          },
        ]}
      />
      <div className="flex flex-wrap items-center gap-3">
        {data?.state === "available" ? (
          <Button size="sm" onClick={() => setConfirmOpen(true)} disabled={install.isPending}>
            <ArrowUpCircle />{" "}
            {install.isPending ? "Installing…" : `Install ${data.version ?? "update"} and restart`}
          </Button>
        ) : (
          <Button
            size="sm"
            variant="outline"
            disabled={check.isFetching}
            onClick={() => (asked ? void check.refetch() : setAsked(true))}
          >
            <RefreshCw className={check.isFetching ? "animate-spin" : undefined} /> Check for updates
          </Button>
        )}
        {status ? (
          <p className="text-muted-foreground text-xs" aria-live="polite">
            {status}
          </p>
        ) : null}
      </div>
      <ConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        title={`Install version ${data?.version ?? ""}?`}
        description="The update is downloaded from the project's GitHub releases, its signature is checked, and the app restarts into the new version. Running operations are stopped."
        impact={data?.notes ? `What's new: ${data.notes}` : undefined}
        confirmLabel="Install and restart"
        onConfirm={() => {
          setConfirmOpen(false);
          install.mutate();
        }}
      />
    </section>
  );
}
