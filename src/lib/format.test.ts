import { formatBytes, formatDuration, truncateMiddle } from "./format";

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

describe("formatDuration", () => {
  it("formats short, medium and long spans", () => {
    expect(formatDuration(0, 400)).toBe("0.4 s");
    expect(formatDuration(0, 12_300)).toBe("12 s");
    expect(formatDuration(0, 185_000)).toBe("3 m 05 s");
    expect(formatDuration(0, 3_720_000)).toBe("1 h 02 m");
  });

  it("returns a dash when a timestamp is missing or reversed", () => {
    expect(formatDuration(null, 5)).toBe("—");
    expect(formatDuration(10, null)).toBe("—");
    expect(formatDuration(10, 5)).toBe("—");
  });
});
