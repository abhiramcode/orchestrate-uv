import { Empty } from "antd";
import type { ReactNode } from "react";

/** Empty state for data views (antd Empty): icon + one sentence + optional action. */
export interface EmptyStateProps {
  title: ReactNode;
  description?: ReactNode;
  action?: ReactNode;
}

export function EmptyState({ title, description, action }: EmptyStateProps) {
  return (
    <Empty
      className="py-8"
      image={Empty.PRESENTED_IMAGE_SIMPLE}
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
