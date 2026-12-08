import type { QueryClient, QueryKey } from "@tanstack/react-query";
import { invalidateKeys } from "@/lib/invalidation";
import { queryKeys } from "@/lib/query";

/**
 * What Ctrl/Cmd+R refreshes on each page (ROADMAP 6.4). Network checks (uv / tool updates) stay out:
 * they have their own "Check again" buttons.
 */
const PAGE_QUERIES: Record<string, readonly QueryKey[]> = {
  "/": [
    queryKeys.uvStatus,
    queryKeys.uvDirs,
    queryKeys.pythons,
    queryKeys.toolsInstalled,
    queryKeys.cacheSummary,
    queryKeys.projectsList,
  ],
  "/python": [queryKeys.python],
  "/tools": [queryKeys.toolsInstalled],
  "/cache": [queryKeys.cache, queryKeys.uvDirs],
  "/projects": [queryKeys.projects],
  "/settings": [queryKeys.settings, queryKeys.uvDirs, queryKeys.diagnostics],
};

export function pageQueries(pathname: string): readonly QueryKey[] {
  if (pathname === "/" || pathname === "") return PAGE_QUERIES["/"] ?? [];
  const page = Object.keys(PAGE_QUERIES).find((p) => p !== "/" && pathname.startsWith(p));
  return page ? (PAGE_QUERIES[page] ?? []) : [];
}

export function refreshPage(client: QueryClient, pathname: string): Promise<void> {
  return invalidateKeys(client, pageQueries(pathname));
}
