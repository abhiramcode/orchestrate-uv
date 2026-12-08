import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { notify } from "@/components/feedback/notify";
import { useStartOp } from "@/features/activity/queries";
import { describeError } from "@/lib/errors";
import { type DepTarget, ipc, pickFolder } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

/** Scans every watched folder (bounded by a time budget). Not refetched on focus; Rescan refetches. */
export function useProjects() {
  return useQuery({
    queryKey: queryKeys.projectsList,
    queryFn: ipc.listProjects,
    staleTime: 5 * 60_000,
    refetchOnWindowFocus: false,
  });
}

/** The last scan, without starting one (command palette). */
export function useCachedProjects() {
  return useQuery({ queryKey: queryKeys.projectsList, queryFn: ipc.listProjects, enabled: false });
}

/** pyproject.toml / uv.lock / .venv as files: cheap, so it refreshes on focus after edits in an editor. */
export function useProject(path: string | null) {
  return useQuery({
    queryKey: queryKeys.project(path ?? ""),
    queryFn: () => ipc.getProject(path ?? ""),
    enabled: path != null,
  });
}

/** Lock / environment status from `uv sync --dry-run`. May contact the index, so no retry. */
export function useProjectStatus(path: string | null) {
  return useQuery({
    queryKey: queryKeys.projectStatus(path ?? ""),
    queryFn: () => ipc.getProjectStatus(path ?? ""),
    enabled: path != null,
    retry: false,
  });
}

export function useEnvPackages(path: string | null, enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.projectEnv(path ?? ""),
    queryFn: () => ipc.listEnvPackages(path ?? ""),
    enabled: enabled && path != null,
  });
}

/** Live, validated preview of `uv add …` for what the user typed. */
export function useProjectAddPreview(requirement: string, target: DepTarget | null) {
  return useQuery({
    queryKey: queryKeys.projectAddPreview(requirement, target?.kind ?? "main", target?.name ?? ""),
    queryFn: () => ipc.previewProjectAdd(requirement, target),
    enabled: requirement.trim().length > 0,
    retry: false,
    staleTime: Number.POSITIVE_INFINITY,
    placeholderData: keepPreviousData,
  });
}

/** Changes to the watch list (nothing on disk changes): refresh the list afterwards. */
function useWatchListChange(change: (path: string) => Promise<null>, failTitle: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSuccess: () => client.invalidateQueries({ queryKey: queryKeys.projectsList }),
    onError: (error) => notify.error(failTitle, describeError(error).summary),
  });
}

export const useAddWatchRoot = () => useWatchListChange(ipc.addWatchRoot, "Couldn't add the folder");
export const useRemoveWatchRoot = () => useWatchListChange(ipc.removeWatchRoot, "Couldn't stop watching");
export const useAddProject = () => useWatchListChange(ipc.addProject, "Couldn't add the project");
export const useRemoveProject = () => useWatchListChange(ipc.removeProject, "Couldn't forget the project");

/** Ask for a folder, then hand it to `mutate`. Cancelling does nothing. */
export async function chooseFolder(title: string, mutate: (path: string) => void) {
  try {
    const path = await pickFolder(title);
    if (path) mutate(path);
  } catch (error) {
    notify.error("Couldn't open the folder picker", describeError(error).summary);
  }
}

/** Open in the file manager / a terminal. Failures are toasts; nothing to refresh. */
function useOpen(open: (path: string) => Promise<null>, failTitle: string) {
  return useMutation({
    mutationFn: open,
    onError: (error) => notify.error(failTitle, describeError(error).summary),
  });
}

export const useOpenFolder = () => useOpen(ipc.openFolder, "Couldn't open the folder");
export const useOpenTerminal = () => useOpen(ipc.openTerminal, "Couldn't open a terminal");

export const useProjectSync = () => useStartOp(ipc.projectSync, "Couldn't start the sync");
export const useProjectLock = () => useStartOp(ipc.projectLock, "Couldn't start locking");
export const useProjectAdd = () => useStartOp(ipc.projectAdd, "Couldn't add the dependency");
export const useProjectRemove = () => useStartOp(ipc.projectRemove, "Couldn't remove the dependency");
