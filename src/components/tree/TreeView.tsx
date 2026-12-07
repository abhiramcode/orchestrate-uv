import { Tree, type TreeNodeInfo } from "@blueprintjs/core";
import type { JSX, ReactNode } from "react";
import { useCallback, useState } from "react";

/**
 * The app's only tree component (Blueprint Tree, see docs/UI_DESIGN.md).
 * Controlled selection, internal expand state, Lucide icons passed as elements.
 */
export interface TreeItem {
  id: string;
  label: string | JSX.Element;
  icon?: ReactNode;
  secondary?: string | JSX.Element;
  children?: TreeItem[];
  disabled?: boolean;
}

export interface TreeViewProps {
  items: readonly TreeItem[];
  selectedId?: string | null;
  onSelect?: (id: string) => void;
  /** Ids expanded initially (default: all top-level nodes). */
  defaultExpanded?: readonly string[];
}

function toNodes(
  items: readonly TreeItem[],
  expanded: ReadonlySet<string>,
  selectedId: string | null | undefined,
): TreeNodeInfo<string>[] {
  return items.map((item) => ({
    id: item.id,
    nodeData: item.id,
    label: item.label,
    icon: item.icon ? <span className="mr-1.5 inline-flex [&_svg]:size-4">{item.icon}</span> : undefined,
    secondaryLabel: item.secondary,
    disabled: item.disabled,
    isSelected: item.id === selectedId,
    isExpanded: expanded.has(item.id),
    hasCaret: (item.children?.length ?? 0) > 0,
    childNodes: item.children ? toNodes(item.children, expanded, selectedId) : undefined,
  }));
}

export function TreeView({ items, selectedId, onSelect, defaultExpanded }: TreeViewProps) {
  const [expanded, setExpanded] = useState<Set<string>>(
    () => new Set(defaultExpanded ?? items.map((i) => i.id)),
  );

  const toggle = useCallback((node: TreeNodeInfo<string>, open: boolean) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (open) next.add(String(node.id));
      else next.delete(String(node.id));
      return next;
    });
  }, []);

  return (
    <Tree<string>
      contents={toNodes(items, expanded, selectedId)}
      onNodeClick={(node) => onSelect?.(String(node.id))}
      onNodeExpand={(node) => toggle(node, true)}
      onNodeCollapse={(node) => toggle(node, false)}
    />
  );
}
