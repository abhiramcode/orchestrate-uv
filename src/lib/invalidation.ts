import type { QueryClient, QueryKey } from "@tanstack/react-query";
import type { Operation, OpKind } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

/** Everything uv reports. Changes when uv itself changes (fresh install, different executable). */
export const ALL_UV_QUERIES: readonly QueryKey[] = [
  queryKeys.uvStatus,
  queryKeys.uvDirs,
  queryKeys.uvUpdate,
  queryKeys.overview,
];

/**
 * Which cached queries an operation can change (docs/ARCHITECTURE.md → Operations).
 * `Record<OpKind, …>` makes this exhaustive: a new OpKind doesn't compile until it is mapped here.
 */
export const INVALIDATES: Record<OpKind, readonly QueryKey[]> = {
  uvSelfUpdate: [queryKeys.uvStatus, queryKeys.uvUpdate],
  uvInstall: ALL_UV_QUERIES,
  pythonInstall: [queryKeys.python, queryKeys.overview, queryKeys.cache],
  pythonUninstall: [queryKeys.python, queryKeys.overview],
  pythonPin: [queryKeys.python],
  toolInstall: [queryKeys.tools, queryKeys.cache],
  toolUpgrade: [queryKeys.tools, queryKeys.cache],
  toolUninstall: [queryKeys.tools],
  toolUpdateShell: [queryKeys.tools],
  cachePrune: [queryKeys.cache],
  cacheClean: [queryKeys.cache],
  // Sync and add install packages (filling the cache); all four can change pyproject.toml, uv.lock or .venv.
  projectSync: [queryKeys.projects, queryKeys.cache],
  projectLock: [queryKeys.projects],
  projectAdd: [queryKeys.projects, queryKeys.cache],
  projectRemove: [queryKeys.projects],
};

export function invalidateKeys(client: QueryClient, keys: readonly QueryKey[]): Promise<void> {
  return Promise.all(keys.map((queryKey) => client.invalidateQueries({ queryKey }))).then(() => undefined);
}

/** Refresh the queries an operation touched. Failed/cancelled ops may have done partial work, so they count too. */
export function invalidateFor(client: QueryClient, op: Pick<Operation, "kind">): Promise<void> {
  return invalidateKeys(client, INVALIDATES[op.kind]);
}
