import { useQuery } from "@tanstack/react-query";
import { useStartOp } from "@/features/activity/queries";
import { ipc } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

export function useUvStatus() {
  return useQuery({ queryKey: queryKeys.uvStatus, queryFn: ipc.getUvStatus });
}

/** Only mounted once uv is found and new enough. */
export function useUvDirs() {
  return useQuery({ queryKey: queryKeys.uvDirs, queryFn: ipc.getUvDirs });
}

/**
 * Is a newer uv available? Only asked for installs that can self-update. It contacts GitHub,
 * so it's cached for an hour and not refetched on focus; updating uv invalidates it.
 */
export function useUvUpdate(enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.uvUpdate,
    queryFn: ipc.checkUvUpdate,
    enabled,
    staleTime: 60 * 60_000,
    refetchOnWindowFocus: false,
    retry: false,
  });
}

export const useUvSelfUpdate = () => useStartOp(ipc.uvSelfUpdate, "Couldn't start the uv update");
export const useUvInstall = () => useStartOp(ipc.uvInstall, "Couldn't start the uv installer");
