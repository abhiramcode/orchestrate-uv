import { Tree, type TreeNodeInfo } from "@blueprintjs/core";
import type { JSX, ReactNode } from "react";
import { useCallback, useState } from "react";

/**
 * The app's only tree component (Blueprint Tree, see docs/UI_DESIGN.md).
 * Controlled selection, internal expand state, Lucide icons passed as elements.
 * Keyboard: Blueprint's nodes aren't focusable, so each label is a button (Tab to it, Enter/Space selects:
 * the click bubbles to Blueprint's node handler) and ArrowRight / ArrowLeft expand / collapse.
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
  setOpen: (id: string, open: boolean) => void,
): TreeNodeInfo<string>[] {
  return items.map((item) => {
    const hasChildren = (item.children?.length ?? 0) > 0;
    const isOpen = expanded.has(item.id);
    return {
      id: item.id,
      nodeData: item.id,
      label: (
        <button
          type="button"
          disabled={item.disabled}
          aria-current={item.id === selectedId ? "true" : undefined}
          aria-expanded={hasChildren ? isOpen : undefined}
          onKeyDown={(e) => {
            if (!hasChildren) return;
            if (e.key === "ArrowRight" && !isOpen) {
              e.preventDefault();
              setOpen(item.id, true);
            } else if (e.key === "ArrowLeft" && isOpen) {
              e.preventDefault();
              setOpen(item.id, false);
            }
          }}
          className="w-full truncate rounded-sm text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          {item.label}
        </button>
      ),
      icon: item.icon ? <span className="mr-1.5 inline-flex [&_svg]:size-4">{item.icon}</span> : undefined,
      secondaryLabel: item.secondary,
      disabled: item.disabled,
      isSelected: item.id === selectedId,
      isExpanded: isOpen,
      hasCaret: hasChildren,
      childNodes: item.children ? toNodes(item.children, expanded, selectedId, setOpen) : undefined,
    };
  });
}

export function TreeView({ items, selectedId, onSelect, defaultExpanded }: TreeViewProps) {
  const [expanded, setExpanded] = useState<Set<string>>(
    () => new Set(defaultExpanded ?? items.map((i) => i.id)),
  );

  const setOpen = useCallback((id: string, open: boolean) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (open) next.add(id);
      else next.delete(id);
      return next;
    });
  }, []);
  const toggle = useCallback(
    (node: TreeNodeInfo<string>, open: boolean) => setOpen(String(node.id), open),
    [setOpen],
  );

  return (
    <Tree<string>
      contents={toNodes(items, expanded, selectedId, setOpen)}
      onNodeClick={(node) => onSelect?.(String(node.id))}
      onNodeExpand={(node) => toggle(node, true)}
      onNodeCollapse={(node) => toggle(node, false)}
    />
  );
}
