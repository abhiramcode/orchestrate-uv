import { describeProvenance } from "./LocationsList";

describe("describeProvenance", () => {
  it("names the environment variable that set a location", () => {
    expect(
      describeProvenance({ path: "/a/uv_cache", source: "env", setBy: "UV_CACHE_DIR", configFile: null }),
    ).toEqual({ label: "UV_CACHE_DIR", detail: "Set by the UV_CACHE_DIR environment variable" });
  });

  it("points at the config file for uv.toml settings", () => {
    const out = describeProvenance({
      path: "/c",
      source: "userConfig",
      setBy: "cache-dir",
      configFile: "/home/me/.config/uv/uv.toml",
    });
    expect(out.label).toBe("user uv.toml");
    expect(out.detail).toBe("cache-dir in /home/me/.config/uv/uv.toml");
  });

  it("labels defaults without a tooltip", () => {
    expect(describeProvenance({ path: "/c", source: "default", setBy: null, configFile: null })).toEqual({
      label: "uv default",
    });
  });
});
