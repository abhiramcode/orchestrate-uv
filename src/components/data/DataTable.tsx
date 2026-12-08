import { Table, type TableProps } from "antd";
import type { ReactNode } from "react";
import { EmptyState } from "@/components/feedback/EmptyState";

/**
 * The app's only data table (antd Table, see docs/UI_DESIGN.md).
 * Defaults: compact size, sticky header, no pagination, virtual scroll for long lists.
 */
export type DataTableColumns<T> = NonNullable<TableProps<T>["columns"]>;

export interface DataTableProps<T> {
  rows: readonly T[];
  columns: DataTableColumns<T>;
  rowKey: keyof T & string;
  loading?: boolean;
  /** Shown when there are no rows (and not loading). */
  empty?: ReactNode;
  /** Height of the scroll body in px. Enables virtual scroll above VIRTUAL_THRESHOLD rows. */
  height?: number;
  onRowClick?: (row: T) => void;
  selectedKey?: string | null;
}

const VIRTUAL_THRESHOLD = 100;

export function DataTable<T extends object>({
  rows,
  columns,
  rowKey,
  loading = false,
  empty,
  height = 480,
  onRowClick,
  selectedKey,
}: DataTableProps<T>) {
  const virtual = rows.length > VIRTUAL_THRESHOLD;

  return (
    <Table<T>
      size="small"
      sticky
      virtual={virtual}
      scroll={virtual ? { y: height } : undefined}
      pagination={false}
      loading={loading}
      dataSource={rows as T[]}
      columns={columns}
      rowKey={rowKey}
      locale={{ emptyText: loading ? " " : (empty ?? <EmptyState title="Nothing here yet" />) }}
      rowClassName={(row) =>
        selectedKey != null && String(row[rowKey]) === selectedKey ? "ant-table-row-selected" : ""
      }
      onRow={
        onRowClick
          ? (row) => ({
              onClick: () => onRowClick(row),
              // Clickable rows are reachable with Tab and open with Enter / Space, like buttons.
              tabIndex: 0,
              onKeyDown: (e: React.KeyboardEvent<HTMLElement>) => {
                if (e.target !== e.currentTarget) return;
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onRowClick(row);
                }
              },
              className:
                "cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
            })
          : undefined
      }
    />
  );
}
