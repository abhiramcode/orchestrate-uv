import { Copy, FolderOpen } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { truncateMiddle } from "@/lib/format";
import { cn } from "@/lib/utils";

/** Monospace, middle-truncated path with copy / reveal actions on hover. */
export interface PathTextProps {
  path: string;
  max?: number;
  onReveal?: (path: string) => void;
  className?: string;
}

export function PathText({ path, max = 60, onReveal, className }: PathTextProps) {
  return (
    <span className={cn("group inline-flex max-w-full items-center gap-1.5", className)}>
      <Tooltip>
        <TooltipTrigger asChild>
          <code className="ui-selectable truncate font-mono text-xs">{truncateMiddle(path, max)}</code>
        </TooltipTrigger>
        <TooltipContent className="max-w-xl break-all font-mono">{path}</TooltipContent>
      </Tooltip>
      <span className="inline-flex gap-1 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
        <button
          type="button"
          aria-label="Copy path"
          className="rounded-sm text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onClick={() => void navigator.clipboard?.writeText(path)}
        >
          <Copy className="size-3.5" />
        </button>
        {onReveal ? (
          <button
            type="button"
            aria-label="Open in file manager"
            className="rounded-sm text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            onClick={() => onReveal(path)}
          >
            <FolderOpen className="size-3.5" />
          </button>
        ) : null}
      </span>
    </span>
  );
}
