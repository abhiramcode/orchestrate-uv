import { QueryClient } from "@tanstack/react-query";

/** System data lives in uv; cache it briefly and refresh when the window regains focus. No polling. */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      refetchOnWindowFocus: true,
      retry: 1,
    },
  },
});

/** Central query keys; op completion invalidates by these (src/lib/invalidation.ts, Phase 1.7). */
export const queryKeys = {
  uvStatus: ["uv", "status"] as const,
  uvDirs: ["uv", "dirs"] as const,
  /** `uv self update --dry-run` (network). */
  uvUpdate: ["uv", "update"] as const,
  diagnostics: ["diagnostics"] as const,
  /** This app's own update (GitHub Releases); checked only when asked. */
  appUpdate: ["app", "update"] as const,
  settings: ["settings"] as const,
  overview: ["overview"] as const,
  /** Prefix of every Python query (invalidated by Python operations). */
  python: ["python"] as const,
  pythons: ["python", "installed"] as const,
  pythonDownloads: (allVersions: boolean) => ["python", "downloads", allVersions] as const,
  pythonInstallPreview: (request: string, setDefault: boolean) =>
    ["python", "install-preview", request, setDefault] as const,
  /** Prefix of every tools query (invalidated by tool operations). */
  tools: ["tools"] as const,
  toolsInstalled: ["tools", "installed"] as const,
  toolsOutdated: ["tools", "outdated"] as const,
  toolInstallPreview: (spec: string, python: string) => ["tools", "install-preview", spec, python] as const,
  /** Prefix of every cache query (invalidated by cache operations and by installs that fill the cache). */
  cache: ["cache"] as const,
  cacheSummary: ["cache", "summary"] as const,
  cacheBreakdown: ["cache", "breakdown"] as const,
  /** Prefix of every project query (invalidated by project operations and watch-list changes). */
  projects: ["projects"] as const,
  projectsList: ["projects", "list"] as const,
  project: (path: string) => ["projects", "detail", path] as const,
  projectStatus: (path: string) => ["projects", "status", path] as const,
  projectEnv: (path: string) => ["projects", "env", path] as const,
  projectAddPreview: (requirement: string, kind: string, group: string) =>
    ["projects", "add-preview", requirement, kind, group] as const,
} as const;
