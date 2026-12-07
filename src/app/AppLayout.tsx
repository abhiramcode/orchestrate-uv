import { Outlet } from "react-router";
import { GlobalHotkeys } from "@/components/hotkeys/AppHotkeys";
import { SidebarProvider } from "@/components/ui/sidebar";
import { AppSidebar } from "./AppSidebar";

/** Sidebar + scrollable page area. The Activity drawer is added in Phase 1.7. */
export function AppLayout() {
  return (
    <SidebarProvider className="h-full min-h-0">
      <GlobalHotkeys />
      <AppSidebar />
      <main data-ui-scroll-container className="min-w-0 flex-1">
        <Outlet />
      </main>
    </SidebarProvider>
  );
}
