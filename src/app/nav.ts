import {
  Activity,
  Box,
  Database,
  FolderGit2,
  LayoutDashboard,
  type LucideIcon,
  Palette,
  Settings,
  Wrench,
} from "lucide-react";

export interface NavItem {
  path: string;
  label: string;
  icon: LucideIcon;
  /** Ctrl/Cmd + digit shortcut. */
  shortcutDigit?: number;
  section: "main" | "footer";
}

export const NAV_ITEMS: readonly NavItem[] = [
  { path: "/", label: "Overview", icon: LayoutDashboard, shortcutDigit: 1, section: "main" },
  { path: "/python", label: "Python", icon: Box, shortcutDigit: 2, section: "main" },
  { path: "/tools", label: "Tools", icon: Wrench, shortcutDigit: 3, section: "main" },
  { path: "/cache", label: "Cache", icon: Database, shortcutDigit: 4, section: "main" },
  { path: "/projects", label: "Projects", icon: FolderGit2, shortcutDigit: 5, section: "main" },
  { path: "/activity", label: "Activity", icon: Activity, section: "footer" },
  { path: "/settings", label: "Settings", icon: Settings, shortcutDigit: 6, section: "footer" },
  // Dev builds only: the UI-library consistency page (ROADMAP 0.2b). Removed before v0.1.
  ...(import.meta.env.DEV
    ? [{ path: "/dev/kitchen-sink", label: "Kitchen sink", icon: Palette, section: "footer" as const }]
    : []),
];
