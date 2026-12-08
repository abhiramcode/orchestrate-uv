import { ChevronUp, ListTree } from "lucide-react";
import { Link } from "react-router";
import { EmptyState } from "@/components/feedback/EmptyState";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { runningCount, sortedOps, useActivityStore } from "@/stores/activity";
import { OperationDetail } from "./OperationDetail";
import { OperationList } from "./OperationList";
import { OpStatusIcon } from "./OpStatusBadge";

/**
 * Bottom Activity bar + drawer (docs/UI_DESIGN.md → Layout).
 * The bar is always visible; the drawer is a non-modal bottom Sheet, so the app stays usable while an op runs.
 */
export function ActivityDrawer() {
  const ops = useActivityStore((s) => s.ops);
  const open = useActivityStore((s) => s.drawerOpen);
  const unseen = useActivityStore((s) => s.unseen);
  const selectedId = useActivityStore((s) => s.selectedId);
  const setOpen = useActivityStore((s) => s.setDrawerOpen);
  const select = useActivityStore((s) => s.select);

  const list = sortedOps(ops);
  const latest = list[0];
  const running = runningCount(ops);
  const selected = (selectedId != null ? ops[selectedId] : undefined) ?? latest;

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(!open)}
        aria-expanded={open}
        className="flex h-8 shrink-0 items-center gap-2 border-t bg-sidebar px-3 text-left text-muted-foreground text-xs hover:text-foreground"
      >
        <ChevronUp className="size-3.5" />
        <span className="font-medium">Activity</span>
        {running > 0 ? <Badge className="h-4 px-1.5 text-[10px]">{running} running</Badge> : null}
        {unseen > 0 ? (
          <Badge variant="secondary" className="h-4 px-1.5 text-[10px]">
            {unseen} new
          </Badge>
        ) : null}
        {latest ? (
          <span className="ml-auto flex min-w-0 items-center gap-1.5">
            <OpStatusIcon status={latest.status} className="size-3" />
            <span className="truncate">{latest.title}</span>
          </span>
        ) : (
          <span className="ml-auto">Nothing has run yet</span>
        )}
      </button>

      <Sheet open={open} onOpenChange={setOpen} modal={false}>
        <SheetContent
          side="bottom"
          className="h-[45vh] gap-0"
          // Non-modal: clicking the page doesn't close it, and auto-opening doesn't steal focus.
          onInteractOutside={(e) => e.preventDefault()}
          onOpenAutoFocus={(e) => e.preventDefault()}
        >
          <SheetHeader className="flex-row items-center gap-3 border-b px-4 py-2">
            <SheetTitle className="text-sm">Activity</SheetTitle>
            <SheetDescription className="text-xs">
              Commands this app has run, with their output.
            </SheetDescription>
            <Button asChild variant="ghost" size="sm" className="mr-8 ml-auto h-7">
              <Link to="/activity" onClick={() => setOpen(false)}>
                <ListTree /> Open full view
              </Link>
            </Button>
          </SheetHeader>
          {list.length === 0 ? (
            <EmptyState
              title="No activity yet"
              description="Updates, installs and other changes you start will show up here."
            />
          ) : (
            <div className="flex min-h-0 flex-1">
              <OperationList
                ops={list}
                selectedId={selected?.id ?? null}
                onSelect={select}
                className="w-64 shrink-0 overflow-y-auto border-r p-2"
              />
              {selected ? <OperationDetail op={selected} className="flex-1 p-4" /> : null}
            </div>
          )}
        </SheetContent>
      </Sheet>
    </>
  );
}
