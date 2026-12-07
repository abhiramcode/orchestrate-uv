import { describeError } from "./errors";

describe("describeError", () => {
  it("explains uv failures and keeps the command and stderr as details", () => {
    const { summary, detail } = describeError({
      code: "uvFailed",
      exitCode: 2,
      stderrTail: "error: No `pyproject.toml` found",
      command: "uv sync",
    });
    expect(summary).toContain("exit code 2");
    expect(detail).toContain("$ uv sync");
    expect(detail).toContain("pyproject.toml");
  });

  it("explains timeouts in plain language", () => {
    expect(describeError({ code: "timeout", command: "uv cache size", seconds: 30 }).summary).toContain(
      "30 seconds",
    );
  });

  it("handles plain Errors and unknown values", () => {
    expect(describeError(new Error("boom")).summary).toBe("boom");
    expect(describeError(42).summary).toBe("An unexpected error occurred.");
  });
});
