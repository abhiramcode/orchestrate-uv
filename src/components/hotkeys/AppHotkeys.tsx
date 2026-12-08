import { HotkeysContext, HotkeysProvider, useHotkeys } from "@blueprintjs/core";
import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useCallback, useContext, useMemo } from "react";
import { useLocation, useNavigate } from "react-router";
import { NAV_ITEMS } from "@/app/nav";
import { refreshPage } from "@/app/refresh";
import { useUiStore } from "@/stores/ui";

/**
 * Global keyboard shortcuts (Blueprint hotkeys, see docs/UI_DESIGN.md).
 * Blueprint provides the "?" shortcuts help dialog automatically.
 */
export function AppHotkeysProvider({ children }: { children: ReactNode }) {
  return <HotkeysProvider>{children}</HotkeysProvider>;
}

/** Opens Blueprint's list of shortcuts (same as pressing "?"), e.g. from the command palette. */
export function useShowShortcuts(): () => void {
  const [, dispatch] = useContext(HotkeysContext);
  return useCallback(() => dispatch({ type: "OPEN_DIALOG" }), [dispatch]);
}

/** Registers the app-wide shortcuts; render once inside the router. */
export function GlobalHotkeys() {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const client = useQueryClient();
  const setPaletteOpen = useUiStore((s) => s.setPaletteOpen);

  const hotkeys = useMemo(
    () => [
      {
        combo: "mod+k",
        global: true,
        allowInInput: true,
        group: "General",
        label: "Open the command palette",
        preventDefault: true,
        onKeyDown: () => setPaletteOpen(!useUiStore.getState().paletteOpen),
      },
      {
        // Blocks the webview's own reload, which would throw away the app state.
        combo: "mod+r",
        global: true,
        group: "General",
        label: "Refresh this page",
        preventDefault: true,
        onKeyDown: () => void refreshPage(client, pathname),
      },
      ...NAV_ITEMS.filter((item) => item.shortcutDigit != null).map((item) => ({
        combo: `mod+${item.shortcutDigit}`,
        global: true,
        group: "Navigation",
        label: `Go to ${item.label}`,
        preventDefault: true,
        onKeyDown: () => navigate(item.path),
      })),
    ],
    [navigate, client, pathname, setPaletteOpen],
  );

  // Global hotkeys are bound to the document by Blueprint, so the returned local handlers are unused.
  useHotkeys(hotkeys);
  return null;
}
