import { Download, RefreshCw, Settings } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { CommandPreview } from "@/components/CommandPreview";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { ResultPanel } from "@/components/feedback/ResultPanel";
import { StepIndicator } from "@/components/flow/StepIndicator";
import { Button } from "@/components/ui/button";
import { OperationDetail } from "@/features/activity/components/OperationDetail";
import type { Operation, UvStatus } from "@/lib/ipc";
import { isFinished, sortedOps, useActivityStore } from "@/stores/activity";
import { useUvInstall } from "../queries";
import { UpdateUvButton } from "./UpdateUvButton";

const STEPS = [
  { key: "detect", title: "Detect" },
  { key: "install", title: "Install" },
  { key: "verify", title: "Verify" },
] as const;

/** Shown instead of the Overview when uv is missing or too old (docs/UI_DESIGN.md → Pages). */
export function Onboarding({ status, onRecheck }: { status: UvStatus; onRecheck: () => void }) {
  if (status.found && !status.meetsMinimum) return <TooOld status={status} onRecheck={onRecheck} />;
  return <InstallUv status={status} onRecheck={onRecheck} />;
}

function InstallUv({ status, onRecheck }: { status: UvStatus; onRecheck: () => void }) {
  const [confirm, setConfirm] = useState(false);
  const install = useUvInstall();
  const op = useLatestOp("uvInstall");

  // A succeeded install refreshes uv status (invalidation map); once uv is found this screen unmounts.
  const step = op?.status === "succeeded" ? 2 : 1;
  const stepStatus = op?.status === "failed" || op?.status === "cancelled" ? "error" : "process";

  return (
    <div className="mx-auto max-w-2xl space-y-6 p-6">
      <StepIndicator items={STEPS} current={step} status={stepStatus} />

      {op?.status === "succeeded" ? (
        <ResultPanel
          status="success"
          title="uv is installed"
          description="Checking the new installation…"
          actions={
            <Button variant="outline" onClick={onRecheck}>
              <RefreshCw /> Check again
            </Button>
          }
        />
      ) : (
        <section className="space-y-4">
          <div className="space-y-1">
            <h2 className="font-semibold text-base">uv isn't installed</h2>
            <p className="text-muted-foreground text-sm">
              This app manages Python through uv, Astral's Python package and project manager. Install it with
              the official installer: it puts a single <code className="font-mono text-xs">uv</code> program
              in your user folder and needs no administrator rights.
            </p>
          </div>
          <CommandPreview command={status.installCommand} />
          <div className="flex flex-wrap gap-2">
            <Button
              onClick={() => setConfirm(true)}
              disabled={install.isPending || (op != null && !isFinished(op.status))}
            >
              <Download /> {op?.status === "failed" ? "Try again" : "Install uv"}
            </Button>
            <Button variant="outline" onClick={onRecheck}>
              <RefreshCw /> I installed it myself
            </Button>
            <Button asChild variant="ghost">
              <Link to="/settings">
                <Settings /> Use a uv at a custom path
              </Link>
            </Button>
          </div>
          {op ? <OperationDetail op={op} className="h-72" /> : null}
        </section>
      )}

      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title="Install uv?"
        description="Downloads and runs Astral's official installer script from astral.sh."
        command={status.installCommand}
        impact="Installs uv into your user folder and may add it to your PATH."
        confirmLabel="Install"
        onConfirm={() => install.mutate([])}
      />
    </div>
  );
}

function TooOld({ status, onRecheck }: { status: UvStatus; onRecheck: () => void }) {
  return (
    <div className="mx-auto max-w-2xl p-6">
      <ResultPanel
        status="warning"
        title={`uv ${status.version} is too old`}
        description={
          status.updateSupported
            ? `This app needs uv ${status.minimumVersion} or newer. Update it to continue.`
            : `This app needs uv ${status.minimumVersion} or newer. uv was installed with ${status.installMethod}; update it with that tool, then check again.`
        }
        actions={
          <div className="flex justify-center gap-2">
            {status.updateSupported ? <UpdateUvButton status={status} /> : null}
            <Button variant="outline" onClick={onRecheck}>
              <RefreshCw /> Check again
            </Button>
          </div>
        }
      />
    </div>
  );
}

/** Newest operation of a kind (from history or live). */
export function useLatestOp(kind: Operation["kind"]): Operation | undefined {
  const ops = useActivityStore((s) => s.ops);
  return sortedOps(ops).find((op) => op.kind === kind);
}
