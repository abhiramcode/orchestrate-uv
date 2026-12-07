import { formatBytes, truncateMiddle } from "./format";

describe("formatBytes", () => {
  it("uses binary units with one decimal", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1023)).toBe("1023 B");
    expect(formatBytes(1024)).toBe("1.0 KiB");
    expect(formatBytes(1536)).toBe("1.5 KiB");
    expect(formatBytes(2.4 * 1024 ** 3)).toBe("2.4 GiB");
  });

  it("rejects invalid input", () => {
    expect(formatBytes(-1)).toBe("—");
    expect(formatBytes(Number.NaN)).toBe("—");
  });
});

describe("truncateMiddle", () => {
  it("keeps short strings intact", () => {
    expect(truncateMiddle("C:\\short", 20)).toBe("C:\\short");
  });

  it("truncates in the middle to the requested length", () => {
    const out = truncateMiddle(
      "A:\\PythonWorkspace\\python_versions\\cpython-3.14-windows-x86_64-none\\python.exe",
      40,
    );
    expect(out).toHaveLength(40);
    expect(out).toContain("…");
    expect(out.endsWith("python.exe")).toBe(true);
  });
});
