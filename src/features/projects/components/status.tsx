import { Badge } from "@/components/ui/badge";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { EnvStatus, LockStatus } from "@/lib/ipc";
import { cn } from "@/lib/utils";

type Tone = "good" | "warn" | "muted";

const TONE: Record<Tone, string> = {
  good: "border-success/40 bg-success/10 text-success-text",
  warn: "border-warning/50 bg-warning/10 text-warning-text",
  muted: "text-muted-foreground",
};

export const LOCK_LABEL: Record<LockStatus, { label: string; tone: Tone; hint: string }> = {
  upToDate: { label: "Up to date", tone: "good", hint: "uv.lock matches pyproject.toml." },
  outdated: {
    label: "Out of date",
    tone: "warn",
    hint: "pyproject.toml changed since uv.lock was written. Lock or Sync updates it.",
  },
  missing: { label: "No lock file", tone: "warn", hint: "Lock or Sync creates uv.lock." },
  unknown: { label: "Unknown", tone: "muted", hint: "uv couldn't check the lock file." },
};

export const ENV_LABEL: Record<EnvStatus, { label: string; tone: Tone; hint: string }> = {
  inSync: { label: "In sync", tone: "good", hint: "The environment has exactly the locked packages." },
  outOfSync: {
    label: "Out of sync",
    tone: "warn",
    hint: "Sync would install, upgrade or remove packages in the environment.",
  },
  missing: { label: "Not created", tone: "warn", hint: "Sync creates the environment (.venv)." },
  unknown: { label: "Unknown", tone: "muted", hint: "uv couldn't check the environment." },
};

export function StatusBadge({
  entry,
  detail,
}: {
  entry: { label: string; tone: Tone; hint: string };
  /** Extra explanation (e.g. uv's error) appended to the tooltip. */
  detail?: string | null;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Badge variant="outline" className={cn("font-normal", TONE[entry.tone])}>
          {entry.label}
        </Badge>
      </TooltipTrigger>
      <TooltipContent className="max-w-sm whitespace-pre-wrap">
        {detail ? `${entry.hint}\n\n${detail}` : entry.hint}
      </TooltipContent>
    </Tooltip>
  );
}

/** Last path segment (folder name), for labels. */
export function baseName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}
