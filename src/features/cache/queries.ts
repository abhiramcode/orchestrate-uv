import { useQuery } from "@tanstack/react-query";
import { useStartOp } from "@/features/activity/queries";
import { ipc } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

// Both reads walk a multi-GB folder (seconds), so they aren't refetched on focus; operations invalidate them.
const SLOW = { staleTime: 5 * 60_000, refetchOnWindowFocus: false } as const;

export function useCacheSummary() {
  return useQuery({ queryKey: queryKeys.cacheSummary, queryFn: ipc.getCacheSummary, ...SLOW });
}

export function useCacheBreakdown() {
  return useQuery({ queryKey: queryKeys.cacheBreakdown, queryFn: ipc.getCacheBreakdown, ...SLOW });
}

export const useCachePrune = () => useStartOp(ipc.cachePrune, "Couldn't start the cleanup");
export const useCacheClean = () => useStartOp(ipc.cacheClean, "Couldn't start removing from the cache");
