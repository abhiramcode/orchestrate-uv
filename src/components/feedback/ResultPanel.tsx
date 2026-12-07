import { Result } from "antd";
import type { ReactNode } from "react";

/** Outcome screen (antd Result), e.g. onboarding success/failure, uv too old. */
export interface ResultPanelProps {
  status: "success" | "error" | "info" | "warning";
  title: ReactNode;
  description?: ReactNode;
  icon?: ReactNode;
  actions?: ReactNode;
  children?: ReactNode;
}

export function ResultPanel({ status, title, description, icon, actions, children }: ResultPanelProps) {
  return (
    <Result status={status} title={title} subTitle={description} icon={icon} extra={actions}>
      {children}
    </Result>
  );
}
