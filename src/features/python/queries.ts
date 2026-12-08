import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useStartOp } from "@/features/activity/queries";
import { ipc } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

export function usePythons() {
  return useQuery({ queryKey: queryKeys.pythons, queryFn: ipc.listPythons });
}

/** Downloadable versions. Hits the network, so only fetched while the install dialog is open. */
export function usePythonDownloads(allVersions: boolean, enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.pythonDownloads(allVersions),
    queryFn: () => ipc.listPythonDownloads(allVersions),
    enabled,
    staleTime: 10 * 60_000,
    placeholderData: keepPreviousData,
  });
}

/** Live, validated preview of the install command for what the user typed. */
export function useInstallPreview(request: string, setDefault: boolean) {
  return useQuery({
    queryKey: queryKeys.pythonInstallPreview(request, setDefault),
    queryFn: () => ipc.previewPythonInstall(request, setDefault),
    enabled: request.trim().length > 0,
    retry: false,
    staleTime: Number.POSITIVE_INFINITY,
    placeholderData: keepPreviousData,
  });
}

export const usePythonInstall = () => useStartOp(ipc.pythonInstall, "Couldn't start the Python install");
export const usePythonUninstall = () => useStartOp(ipc.pythonUninstall, "Couldn't start the uninstall");
export const usePythonPinGlobal = () => useStartOp(ipc.pythonPinGlobal, "Couldn't change the default Python");
