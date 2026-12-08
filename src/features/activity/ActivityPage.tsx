import { Activity } from "lucide-react";
import { useState } from "react";
import { FilterInput } from "@/components/FilterInput";
import { EmptyState } from "@/components/feedback/EmptyState";
import { PageHeader } from "@/components/PageHeader";
import { matchesQuery } from "@/lib/filter";
import { sortedOps, useActivityStore } from "@/stores/activity";
import { OperationDetail } from "./components/OperationDetail";
import { OperationList } from "./components/OperationList";

export default function ActivityPage() {
  const ops = useActivityStore((s) => s.ops);
  const selectedId = useActivityStore((s) => s.selectedId);
  const select = useActivityStore((s) => s.select);

  const [filter, setFilter] = useState("");
  const list = sortedOps(ops);
  const shown = list.filter((op) => matchesQuery(filter, op.title, op.command, op.status));
  const selected = (selectedId != null ? ops[selectedId] : undefined) ?? shown[0];

  return (
    <div className="flex h-full flex-col">
      <PageHeader title="Activity" description="Everything this app has run, with full output." />
      {list.length === 0 ? (
        <EmptyState
          icon={Activity}
          title="No activity yet"
          description="Updates, installs and other changes you start will show up here, with their exact commands."
        />
      ) : (
        <div className="flex min-h-0 flex-1">
          <div className="flex w-72 shrink-0 flex-col gap-2 border-r p-2">
            <FilterInput value={filter} onChange={setFilter} label="Filter activity" className="w-full" />
            {shown.length === 0 ? (
              <p className="px-2 py-4 text-muted-foreground text-xs">Nothing matches “{filter.trim()}”.</p>
            ) : (
              <OperationList
                ops={shown}
                selectedId={selected?.id ?? null}
                onSelect={select}
                className="min-h-0 flex-1 overflow-y-auto"
              />
            )}
          </div>
          {selected ? <OperationDetail op={selected} className="flex-1 p-6" /> : null}
        </div>
      )}
    </div>
  );
}
