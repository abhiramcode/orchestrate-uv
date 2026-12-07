import { NavLink, useLocation } from "react-router";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar";
import { NAV_ITEMS, type NavItem } from "./nav";
import { UvStatusBadge } from "./UvStatusBadge";

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);

function NavMenu({ items }: { items: readonly NavItem[] }) {
  const { pathname } = useLocation();
  return (
    <SidebarMenu>
      {items.map((item) => {
        const active = item.path === "/" ? pathname === "/" : pathname.startsWith(item.path);
        return (
          <SidebarMenuItem key={item.path}>
            <SidebarMenuButton asChild isActive={active} tooltip={item.label}>
              <NavLink to={item.path}>
                <item.icon strokeWidth={1.75} />
                <span>{item.label}</span>
                {item.shortcutDigit != null ? (
                  <kbd className="ml-auto font-mono text-[10px] text-muted-foreground opacity-0 transition-opacity group-hover/menu-item:opacity-100">
                    {isMac ? "⌘" : "Ctrl+"}
                    {item.shortcutDigit}
                  </kbd>
                ) : null}
              </NavLink>
            </SidebarMenuButton>
          </SidebarMenuItem>
        );
      })}
    </SidebarMenu>
  );
}

export function AppSidebar() {
  return (
    <Sidebar collapsible="none" className="h-full border-r">
      <SidebarHeader className="px-3 pt-3">
        <UvStatusBadge />
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <NavMenu items={NAV_ITEMS.filter((i) => i.section === "main")} />
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter className="border-t">
        <NavMenu items={NAV_ITEMS.filter((i) => i.section === "footer")} />
      </SidebarFooter>
    </Sidebar>
  );
}
