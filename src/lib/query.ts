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
  overview: ["overview"] as const,
  pythons: ["python", "installed"] as const,
  tools: ["tools"] as const,
  cache: ["cache"] as const,
  projects: ["projects"] as const,
} as const;
