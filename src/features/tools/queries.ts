import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useStartOp } from "@/features/activity/queries";
import { ipc } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

export function useTools(enabled = true) {
  return useQuery({ queryKey: queryKeys.toolsInstalled, queryFn: ipc.listTools, enabled });
}

/** Newer releases on the index. Hits the network: cached for a while, not refetched on focus. */
export function useOutdatedTools(enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.toolsOutdated,
    queryFn: ipc.listOutdatedTools,
    enabled,
    staleTime: 10 * 60_000,
    refetchOnWindowFocus: false,
    retry: false,
  });
}

/** Live, validated preview of the install command for what the user typed. */
export function useToolInstallPreview(spec: string, python: string) {
  return useQuery({
    queryKey: queryKeys.toolInstallPreview(spec, python),
    queryFn: () => ipc.previewToolInstall(spec, python.trim() || null),
    enabled: spec.trim().length > 0,
    retry: false,
    staleTime: Number.POSITIVE_INFINITY,
    placeholderData: keepPreviousData,
  });
}

export const useToolInstall = () => useStartOp(ipc.toolInstall, "Couldn't start the tool install");
export const useToolUpgrade = () => useStartOp(ipc.toolUpgrade, "Couldn't start the upgrade");
export const useToolUninstall = () => useStartOp(ipc.toolUninstall, "Couldn't start the uninstall");
export const useToolUpdateShell = () => useStartOp(ipc.toolUpdateShell, "Couldn't update PATH");
