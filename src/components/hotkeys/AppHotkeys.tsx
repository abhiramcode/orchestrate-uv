import { HotkeysProvider, useHotkeys } from "@blueprintjs/core";
import { type ReactNode, useMemo } from "react";
import { useNavigate } from "react-router";
import { NAV_ITEMS } from "@/app/nav";

/**
 * Global keyboard shortcuts (Blueprint hotkeys, see docs/UI_DESIGN.md).
 * Blueprint provides the "?" shortcuts help dialog automatically.
 */
export function AppHotkeysProvider({ children }: { children: ReactNode }) {
  return <HotkeysProvider>{children}</HotkeysProvider>;
}

/** Registers the app-wide shortcuts; render once inside the router. */
export function GlobalHotkeys() {
  const navigate = useNavigate();

  const hotkeys = useMemo(
    () =>
      NAV_ITEMS.filter((item) => item.shortcutDigit != null).map((item) => ({
        combo: `mod+${item.shortcutDigit}`,
        global: true,
        group: "Navigation",
        label: `Go to ${item.label}`,
        preventDefault: true,
        onKeyDown: () => navigate(item.path),
      })),
    [navigate],
  );

  // Global hotkeys are bound to the document by Blueprint, so the returned local handlers are unused.
  useHotkeys(hotkeys);
  return null;
}
