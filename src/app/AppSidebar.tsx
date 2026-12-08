import { Search } from "lucide-react";
import { NavLink, useLocation } from "react-router";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar";
import { useAvailableUpdates } from "@/features/overview/updates";
import { useUiStore } from "@/stores/ui";
import { NAV_ITEMS, type NavItem } from "./nav";
import { UvStatusBadge } from "./UvStatusBadge";

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);

/** Short badge text plus its accessible description, per nav path. */
type Badges = Partial<Record<string, { text: string; label: string }>>;

function NavMenu({ items, badges = {} }: { items: readonly NavItem[]; badges?: Badges }) {
  const { pathname } = useLocation();
  return (
    <SidebarMenu>
      {items.map((item) => {
        const active = item.path === "/" ? pathname === "/" : pathname.startsWith(item.path);
        const badge = badges[item.path];
        return (
          <SidebarMenuItem key={item.path}>
            <SidebarMenuButton asChild isActive={active} tooltip={item.label}>
              <NavLink to={item.path} aria-label={badge ? `${item.label} (${badge.label})` : undefined}>
                <item.icon strokeWidth={1.75} />
                <span>{item.label}</span>
                {item.shortcutDigit != null && !badge ? (
                  <kbd className="ml-auto font-mono text-[10px] text-muted-foreground opacity-0 transition-opacity group-hover/menu-item:opacity-100">
                    {isMac ? "⌘" : "Ctrl+"}
                    {item.shortcutDigit}
                  </kbd>
                ) : null}
              </NavLink>
            </SidebarMenuButton>
            {badge ? (
              <SidebarMenuBadge aria-hidden className="bg-primary/15 text-primary">
                {badge.text}
              </SidebarMenuBadge>
            ) : null}
          </SidebarMenuItem>
        );
      })}
    </SidebarMenu>
  );
}

export function AppSidebar() {
  const updates = useAvailableUpdates();
  const badges: Badges = {};
  if (updates.uvLatest != null) badges["/"] = { text: "uv ↑", label: "uv update available" };
  if (updates.outdatedTools > 0) {
    badges["/tools"] = {
      text: String(updates.outdatedTools),
      label: `${updates.outdatedTools} ${updates.outdatedTools === 1 ? "update" : "updates"} available`,
    };
  }
  return (
    <Sidebar collapsible="none" className="h-full border-r">
      <SidebarHeader className="gap-2 px-3 pt-3">
        <UvStatusBadge />
        <PaletteButton />
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <NavMenu items={NAV_ITEMS.filter((i) => i.section === "main")} badges={badges} />
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter className="border-t">
        <NavMenu items={NAV_ITEMS.filter((i) => i.section === "footer")} />
      </SidebarFooter>
    </Sidebar>
  );
}

/** Opens the command palette; also shows its shortcut so it's discoverable. */
function PaletteButton() {
  const setOpen = useUiStore((s) => s.setPaletteOpen);
  return (
    <button
      type="button"
      onClick={() => setOpen(true)}
      className="flex h-8 w-full items-center gap-2 rounded-md border bg-background px-2 text-muted-foreground text-xs transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Search className="size-3.5" aria-hidden />
      <span className="flex-1 text-left">Search or run…</span>
      <kbd className="font-mono text-[10px]">{isMac ? "⌘K" : "Ctrl+K"}</kbd>
    </button>
  );
}
