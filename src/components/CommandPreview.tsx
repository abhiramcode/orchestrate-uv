import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";

/** The exact uv command an action will run, shown in monospace with a copy button. */
export function CommandPreview({ command }: { command: string }) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // clipboard unavailable: ignore
    }
  };

  return (
    <div className="flex items-start gap-2 rounded-md border bg-muted/60 px-3 py-2">
      <code className="flex-1 break-all font-mono text-xs leading-5">
        <span className="select-none text-muted-foreground">$ </span>
        {command}
      </code>
      <Button variant="ghost" size="icon" className="size-6" onClick={copy} aria-label="Copy command">
        {copied ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
      </Button>
    </div>
  );
}
