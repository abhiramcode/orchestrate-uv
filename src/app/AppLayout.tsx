import { Outlet } from "react-router";
import { GlobalHotkeys } from "@/components/hotkeys/AppHotkeys";
import { SidebarProvider } from "@/components/ui/sidebar";
import { ActivityDrawer } from "@/features/activity/components/ActivityDrawer";
import { useActivityBridge } from "@/features/activity/queries";
import { useThemeSync } from "@/features/settings/queries";
import { AppSidebar } from "./AppSidebar";
import { CommandPalette } from "./CommandPalette";

/** Sidebar + scrollable page area + Activity bar/drawer. */
export function AppLayout() {
  useActivityBridge();
  useThemeSync();

  return (
    <SidebarProvider className="h-full min-h-0">
      <GlobalHotkeys />
      <CommandPalette />
      <AppSidebar />
      <main className="flex h-dvh min-w-0 flex-1 flex-col">
        <div data-ui-scroll-container className="flex-1">
          <Outlet />
        </div>
        <ActivityDrawer />
      </main>
    </SidebarProvider>
  );
}
