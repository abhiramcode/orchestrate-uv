import { CheckCircle2, CircleDashed, CircleSlash, Loader2, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import type { OpStatus } from "@/lib/ipc";
import { cn } from "@/lib/utils";

export const OP_STATUS_LABEL: Record<OpStatus, string> = {
  queued: "Queued",
  running: "Running",
  succeeded: "Succeeded",
  failed: "Failed",
  cancelled: "Cancelled",
};

const ICON = {
  queued: { Icon: CircleDashed, tone: "text-muted-foreground", spin: false },
  running: { Icon: Loader2, tone: "text-primary", spin: true },
  succeeded: { Icon: CheckCircle2, tone: "text-primary", spin: false },
  failed: { Icon: XCircle, tone: "text-destructive", spin: false },
  cancelled: { Icon: CircleSlash, tone: "text-muted-foreground", spin: false },
} as const;

export function OpStatusIcon({
  status,
  className = "size-3.5",
  colored = true,
}: {
  status: OpStatus;
  className?: string;
  /** false inside a Badge, which sets its own foreground color. */
  colored?: boolean;
}) {
  const { Icon, tone, spin } = ICON[status];
  return (
    <Icon
      aria-label={OP_STATUS_LABEL[status]}
      className={cn(className, colored && tone, spin && "animate-spin")}
    />
  );
}

export function OpStatusBadge({ status }: { status: OpStatus }) {
  const variant = status === "failed" ? "destructive" : status === "running" ? "default" : "secondary";
  return (
    <Badge variant={variant}>
      <OpStatusIcon status={status} className="size-3" colored={false} />
      {OP_STATUS_LABEL[status]}
    </Badge>
  );
}
