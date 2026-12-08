import { useOutdatedTools, useTools } from "@/features/tools/queries";
import { useUvStatus, useUvUpdate } from "./queries";

/**
 * What can be updated right now (ROADMAP 6.2): a newer uv (standalone installs only) and outdated tools.
 * Used by the sidebar badges and the Overview; both checks are cached, so mounting it twice costs nothing.
 */
export function useAvailableUpdates() {
  const status = useUvStatus();
  const usable = status.data?.found === true && status.data.meetsMinimum;
  const uv = useUvUpdate(usable && status.data?.updateSupported === true);
  const tools = useTools(usable);
  const canCheckTools =
    usable && status.data?.capabilities.toolOutdated === true && (tools.data?.tools.length ?? 0) > 0;
  const outdated = useOutdatedTools(canCheckTools);

  return {
    /** The uv check result (undefined until checked or when it can't be checked). */
    uvCheck: uv.data,
    uvChecking: uv.isFetching,
    recheckUv: () => void uv.refetch(),
    /** Newer uv version ("" when uv says "the latest version" without naming it), null when none. */
    uvLatest: uv.data?.state === "available" ? (uv.data.latest ?? "") : null,
    outdatedTools: outdated.data?.length ?? 0,
  };
}
