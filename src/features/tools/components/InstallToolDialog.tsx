import { useState } from "react";
import { CommandPreview } from "@/components/CommandPreview";
import { Button } from "@/components/ui/button";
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
import { describeError } from "@/lib/errors";
import { useToolInstall, useToolInstallPreview } from "../queries";

/** "Install tool…": a package spec plus an optional Python; the exact command is shown before running. */
export function InstallToolDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [spec, setSpec] = useState("");
  const [python, setPython] = useState("");
  const preview = useToolInstallPreview(spec, python);
  const install = useToolInstall();

  const trimmed = spec.trim();
  // The preview query validates in the backend; only a fresh success enables Install.
  const valid = trimmed.length > 0 && preview.isSuccess && !preview.isPlaceholderData;

  const submit = () => {
    if (!valid) return;
    install.mutate([trimmed, python.trim() || null], {
      onSuccess: () => {
        setSpec("");
        setPython("");
        onOpenChange(false);
      },
    });
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Install tool</DialogTitle>
          <DialogDescription>
            uv installs the package into its own isolated environment and puts its commands in the tools
            folder.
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
            <Label htmlFor="tool-spec">Package</Label>
            <Input
              id="tool-spec"
              value={spec}
              onChange={(e) => setSpec(e.target.value)}
              placeholder="ruff, black[d]>=24, httpie==3.2.4 …"
              spellCheck={false}
              autoComplete="off"
              className="font-mono text-xs"
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="tool-python">Python (optional)</Label>
            <Input
              id="tool-python"
              value={python}
              onChange={(e) => setPython(e.target.value)}
              placeholder="Default Python, or e.g. 3.12"
              spellCheck={false}
              autoComplete="off"
              className="font-mono text-xs"
            />
          </div>
          {trimmed.length === 0 ? null : preview.isError ? (
            <p role="alert" className="text-destructive text-xs">
              {describeError(preview.error).summary}
            </p>
          ) : preview.data ? (
            <CommandPreview command={preview.data} />
          ) : null}
          {/* Lets Enter submit; the visible button lives in the footer. */}
          <button type="submit" hidden aria-hidden tabIndex={-1} />
        </form>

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
