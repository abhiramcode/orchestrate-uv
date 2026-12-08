import { ArrowUpCircle, Check, RefreshCw } from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { UvStatus, UvUpdateCheck } from "@/lib/ipc";
import { useUvSelfUpdate } from "../queries";

/**
 * "Update uv" → confirm with the exact command → `uv self update` as an operation.
 * With an update check (ROADMAP 6.2): names the new version, or says uv is up to date (with a re-check).
 * An unknown check result falls back to the plain button, so updating is never blocked by the check.
 */
export function UpdateUvButton({
  status,
  check,
  checking,
  onRecheck,
  open: openProp,
  onOpenChange,
}: {
  status: UvStatus;
  check?: UvUpdateCheck;
  checking?: boolean;
  onRecheck?: () => void;
  /** Controlled confirm dialog (the command palette opens it); uncontrolled when omitted. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}) {
  const [openState, setOpenState] = useState(false);
  const open = openProp ?? openState;
  const setOpen = onOpenChange ?? setOpenState;
  const update = useUvSelfUpdate();

  if (check?.state === "upToDate") {
    return (
      <span className="flex items-center gap-1 text-muted-foreground text-xs">
        <Check className="size-3.5 text-success" aria-hidden /> uv is up to date
        {onRecheck ? (
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className="size-7"
                aria-label="Check for uv updates again"
                disabled={checking}
                onClick={onRecheck}
              >
                <RefreshCw className={checking ? "animate-spin" : undefined} />
              </Button>
            </TooltipTrigger>
            <TooltipContent>Check again</TooltipContent>
          </Tooltip>
        ) : null}
      </span>
    );
  }

  const available = check?.state === "available";
  const target = available && check.latest ? ` ${check.latest}` : "";

  return (
    <>
      <Button
        size="sm"
        variant={available ? "default" : "outline"}
        onClick={() => setOpen(true)}
        disabled={update.isPending}
      >
        <ArrowUpCircle /> {available ? `Update uv to${target || " the latest version"}` : "Update uv"}
      </Button>
      <ConfirmDialog
        open={open}
        onOpenChange={setOpen}
        title={available && target ? `Update uv to${target}?` : "Update uv?"}
        description={`Replaces uv ${status.version ?? ""} with the latest release from Astral. Your Python versions, tools and cache are kept.`}
        command={status.updateCommand}
        confirmLabel="Update"
        onConfirm={() => update.mutate([])}
      />
    </>
  );
}
