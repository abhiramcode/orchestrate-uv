import { Empty } from "antd";
import { Inbox, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** Empty state for data views (antd Empty): Lucide icon + one sentence + optional action. */
export interface EmptyStateProps {
  title: ReactNode;
  description?: ReactNode;
  action?: ReactNode;
  /** What's missing, e.g. `Wrench` for tools; `SearchX` for "nothing matches the filter". Default `Inbox`. */
  icon?: LucideIcon;
}

export function EmptyState({ title, description, action, icon: Icon = Inbox }: EmptyStateProps) {
  return (
    <Empty
      className="py-8"
      image={<Icon className="mx-auto size-10 text-muted-foreground/70" strokeWidth={1.25} aria-hidden />}
      styles={{ image: { height: 40, marginBottom: 12 } }}
      description={
        <div className="space-y-1">
          <div className="font-medium text-foreground">{title}</div>
          {description ? <div className="text-muted-foreground text-xs">{description}</div> : null}
        </div>
      }
    >
      {action}
    </Empty>
  );
}
