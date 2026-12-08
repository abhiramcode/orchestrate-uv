import { Steps } from "antd";
import type { ReactNode } from "react";

/** Multi-step flow progress (antd Steps), e.g. onboarding Detect → Install → Verify. */
export interface StepItem {
  key: string;
  title: ReactNode;
  description?: ReactNode;
}

export interface StepIndicatorProps {
  items: readonly StepItem[];
  /** Index of the current step. */
  current: number;
  /** Status of the current step. */
  status?: "wait" | "process" | "finish" | "error";
}

export function StepIndicator({ items, current, status = "process" }: StepIndicatorProps) {
  return (
    <Steps
      size="small"
      current={current}
      status={status}
      items={items.map((item) => ({ key: item.key, title: item.title, description: item.description }))}
    />
  );
}
