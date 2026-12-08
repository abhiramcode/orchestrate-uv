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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { describeError } from "@/lib/errors";
import type { DepGroup, DepTarget } from "@/lib/ipc";
import { useProjectAdd, useProjectAddPreview } from "../queries";

const NEW_GROUP = "new:group";
const NEW_EXTRA = "new:optional";

/** Select value for a target; `main` has no name. */
export const targetValue = (kind: DepGroup["kind"], name: string) =>
  kind === "main" ? "main" : `${kind}:${name}`;

function toTarget(choice: string, newName: string): DepTarget | null {
  if (choice === "main") return null;
  if (choice === NEW_GROUP) return { kind: "group", name: newName.trim() };
  if (choice === NEW_EXTRA) return { kind: "optional", name: newName.trim() };
  const [kind, ...rest] = choice.split(":");
  return { kind: kind as DepTarget["kind"], name: rest.join(":") };
}

/** "Add dependency…": a requirement plus where it goes; the exact `uv add` command is shown before running. */
export function AddDependencyDialog({
  open,
  onOpenChange,
  projectPath,
  projectName,
  groups,
  initialTarget = "main",
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  projectPath: string;
  projectName: string;
  groups: readonly DepGroup[];
  /** Select value to start with (see `targetValue`). */
  initialTarget?: string;
}) {
  const [requirement, setRequirement] = useState("");
  const [choice, setChoice] = useState(initialTarget);
  const [newName, setNewName] = useState("");
  const isNew = choice === NEW_GROUP || choice === NEW_EXTRA;
  const target = toTarget(choice, newName);
  const preview = useProjectAddPreview(requirement, target);
  const add = useProjectAdd();

  const trimmed = requirement.trim();
  const valid =
    trimmed.length > 0 &&
    (!isNew || newName.trim().length > 0) &&
    preview.isSuccess &&
    !preview.isPlaceholderData;

  const close = () => {
    setRequirement("");
    setNewName("");
    setChoice(initialTarget);
    onOpenChange(false);
  };

  const submit = () => {
    if (!valid) return;
    add.mutate([projectPath, trimmed, target], { onSuccess: close });
  };

  const named = groups.filter((g) => g.kind !== "main");

  return (
    <Dialog open={open} onOpenChange={(o) => (o ? onOpenChange(true) : close())}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Add dependency</DialogTitle>
          <DialogDescription>
            uv adds the requirement to {projectName}'s pyproject.toml, updates uv.lock and installs it into
            the project environment.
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
            <Label htmlFor="dep-requirement">Package</Label>
            <Input
              id="dep-requirement"
              value={requirement}
              onChange={(e) => setRequirement(e.target.value)}
              placeholder="requests, httpx>=0.27, rich[jupyter] …"
              spellCheck={false}
              autoComplete="off"
              className="font-mono text-xs"
            />
          </div>
          <div className="flex gap-3">
            <div className="flex-1 space-y-1.5">
              <Label htmlFor="dep-target">Add to</Label>
              <Select value={choice} onValueChange={setChoice}>
                <SelectTrigger id="dep-target" size="sm" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="main">Dependencies</SelectItem>
                  {named.map((g) => (
                    <SelectItem key={targetValue(g.kind, g.name)} value={targetValue(g.kind, g.name)}>
                      {g.kind === "group" ? `Group: ${g.name}` : `Extra: ${g.name}`}
                    </SelectItem>
                  ))}
                  <SelectItem value={NEW_GROUP}>New group…</SelectItem>
                  <SelectItem value={NEW_EXTRA}>New extra…</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {isNew ? (
              <div className="flex-1 space-y-1.5">
                <Label htmlFor="dep-new-name">{choice === NEW_GROUP ? "Group name" : "Extra name"}</Label>
                <Input
                  id="dep-new-name"
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  placeholder={choice === NEW_GROUP ? "dev, test, docs …" : "cli, all …"}
                  spellCheck={false}
                  autoComplete="off"
                  className="h-8 font-mono text-xs"
                />
              </div>
            ) : null}
          </div>
          {trimmed.length === 0 || (isNew && newName.trim().length === 0) ? null : preview.isError ? (
            <p role="alert" className="text-destructive text-xs">
              {describeError(preview.error).summary}
            </p>
          ) : preview.data ? (
            <CommandPreview command={preview.data} />
          ) : null}
          <button type="submit" hidden aria-hidden tabIndex={-1} />
        </form>

        <DialogFooter>
          <Button variant="outline" onClick={close}>
            Cancel
          </Button>
          <Button onClick={submit} disabled={!valid || add.isPending}>
            Add
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
