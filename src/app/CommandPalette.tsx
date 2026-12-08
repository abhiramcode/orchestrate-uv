import { useQueryClient } from "@tanstack/react-query";
import {
  ArrowUpCircle,
  Bug,
  FolderPlus,
  Keyboard,
  Package,
  PackagePlus,
  Plus,
  RefreshCw,
  Wrench,
} from "lucide-react";
import type { ReactNode } from "react";
import { useLocation, useNavigate } from "react-router";
import { useShowShortcuts } from "@/components/hotkeys/AppHotkeys";
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from "@/components/ui/command";
import { useAvailableUpdates } from "@/features/overview/updates";
import { useCachedProjects } from "@/features/projects/queries";
import { actionPath } from "@/lib/page-action";
import { useUiStore } from "@/stores/ui";
import { NAV_ITEMS } from "./nav";
import { refreshPage } from "./refresh";

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);
const mod = isMac ? "⌘" : "Ctrl+";

/** Ctrl/Cmd+K (ROADMAP 6.3): jump to a page or project, or start a common action. */
export function CommandPalette() {
  const open = useUiStore((s) => s.paletteOpen);
  const setOpen = useUiStore((s) => s.setPaletteOpen);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const client = useQueryClient();
  const showShortcuts = useShowShortcuts();
  const { uvLatest } = useAvailableUpdates();
  const projects = useCachedProjects();

  const run = (action: () => void) => () => {
    setOpen(false);
    action();
  };
  const go = (path: string) => run(() => navigate(path));

  const projectRows = projects.data
    ? [...projects.data.roots.flatMap((r) => r.projects), ...projects.data.added].flatMap((n) => [
        n.summary,
        ...n.members,
      ])
    : [];

  return (
    <CommandDialog
      open={open}
      onOpenChange={setOpen}
      title="Command palette"
      description="Go to a page or project, or run an action"
    >
      <CommandInput placeholder="Type a page, project or action…" />
      <CommandList>
        <CommandEmpty>Nothing matches.</CommandEmpty>
        <CommandGroup heading="Actions">
          {uvLatest != null ? (
            <Item icon={<ArrowUpCircle />} onSelect={go(actionPath("/", "update-uv"))}>
              {uvLatest ? `Update uv to ${uvLatest}…` : "Update uv…"}
            </Item>
          ) : null}
          <Item icon={<Plus />} onSelect={go(actionPath("/python", "install"))}>
            Install Python…
          </Item>
          <Item icon={<Wrench />} onSelect={go(actionPath("/tools", "install"))}>
            Install tool…
          </Item>
          <Item icon={<FolderPlus />} onSelect={go(actionPath("/projects", "add-folder"))}>
            Add a folder of projects…
          </Item>
          <Item icon={<PackagePlus />} onSelect={go(actionPath("/projects", "add-project"))}>
            Add a project…
          </Item>
          <Item
            icon={<RefreshCw />}
            shortcut={`${mod}R`}
            onSelect={run(() => void refreshPage(client, pathname))}
          >
            Refresh this page
          </Item>
          <Item icon={<Bug />} onSelect={go(actionPath("/settings", "diagnostics"))}>
            Show debug info
          </Item>
          <Item icon={<Keyboard />} shortcut="?" onSelect={run(showShortcuts)}>
            Keyboard shortcuts
          </Item>
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Pages">
          {NAV_ITEMS.map((item) => (
            <Item
              key={item.path}
              icon={<item.icon />}
              shortcut={item.shortcutDigit != null ? `${mod}${item.shortcutDigit}` : undefined}
              onSelect={go(item.path)}
            >
              {item.label}
            </Item>
          ))}
        </CommandGroup>
        {projectRows.length > 0 ? (
          <>
            <CommandSeparator />
            <CommandGroup heading="Projects">
              {projectRows.map((p) => (
                <Item
                  key={p.path}
                  icon={<Package />}
                  value={`project ${p.path}`}
                  keywords={[p.name ?? "", p.path]}
                  onSelect={go(actionPath("/projects", "select", p.path))}
                >
                  {p.name ?? p.path}
                </Item>
              ))}
            </CommandGroup>
          </>
        ) : null}
      </CommandList>
    </CommandDialog>
  );
}

function Item({
  icon,
  shortcut,
  value,
  keywords,
  onSelect,
  children,
}: {
  icon: ReactNode;
  shortcut?: string;
  /** Unique cmdk value; defaults to the text (fine unless two items share it). */
  value?: string;
  keywords?: string[];
  onSelect: () => void;
  children: ReactNode;
}) {
  return (
    <CommandItem onSelect={onSelect} value={value} keywords={keywords}>
      {icon}
      <span className="truncate">{children}</span>
      {shortcut ? <CommandShortcut>{shortcut}</CommandShortcut> : null}
    </CommandItem>
  );
}
