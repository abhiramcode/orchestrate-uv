import { EmptyState } from "@/components/feedback/EmptyState";
import { PageHeader } from "@/components/PageHeader";

/** Temporary page body for sections that aren't built yet (removed as each phase lands). */
export function PlaceholderPage({
  title,
  description,
  phase,
}: {
  title: string;
  description: string;
  phase: string;
}) {
  return (
    <>
      <PageHeader title={title} description={description} />
      <div className="p-6">
        <EmptyState title="Not built yet" description={`Arrives in ${phase} of docs/ROADMAP.md.`} />
      </div>
    </>
  );
}
