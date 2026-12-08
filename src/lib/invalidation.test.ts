import { QueryClient } from "@tanstack/react-query";
import { INVALIDATES, invalidateFor } from "./invalidation";
import { queryKeys } from "./query";

describe("invalidation map", () => {
  it("refreshes uv status after a self update", async () => {
    const client = new QueryClient();
    const spy = vi.spyOn(client, "invalidateQueries");
    await invalidateFor(client, { kind: "uvSelfUpdate" });
    expect(spy).toHaveBeenCalledWith({ queryKey: queryKeys.uvStatus });
  });

  it("refreshes everything uv reports after an install", () => {
    expect(INVALIDATES.uvInstall).toEqual(expect.arrayContaining([queryKeys.uvStatus, queryKeys.uvDirs]));
  });

  it("refreshes every tools query (installed and outdated) after any tool operation", () => {
    for (const kind of ["toolInstall", "toolUpgrade", "toolUninstall", "toolUpdateShell"] as const) {
      expect(INVALIDATES[kind]).toContainEqual(queryKeys.tools);
    }
    expect(queryKeys.toolsOutdated.slice(0, 1)).toEqual(queryKeys.tools);
  });
});
