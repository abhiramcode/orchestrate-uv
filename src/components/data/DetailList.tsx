import { Descriptions } from "antd";
import type { ReactNode } from "react";

/** Key–value detail panel (antd Descriptions). */
export interface DetailItem {
  key: string;
  label: ReactNode;
  value: ReactNode;
  /** Columns this item spans (default 1). */
  span?: number;
}

export interface DetailListProps {
  items: readonly DetailItem[];
  title?: ReactNode;
  columns?: number;
  bordered?: boolean;
}

export function DetailList({ items, title, columns = 1, bordered = false }: DetailListProps) {
  return (
    <Descriptions
      size="small"
      title={title}
      column={columns}
      bordered={bordered}
      items={items.map((item) => ({
        key: item.key,
        label: item.label,
        children: item.value,
        span: item.span,
      }))}
    />
  );
}
