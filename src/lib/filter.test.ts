import { matchesQuery } from "./filter";

it("matches every word case-insensitively across the values", () => {
  expect(matchesQuery("", "anything")).toBe(true);
  expect(matchesQuery("  ", null)).toBe(true);
  expect(matchesQuery("RUFF", "ruff")).toBe(true);
  expect(matchesQuery("py 3.12", "cpython", "3.12.13")).toBe(true);
  expect(matchesQuery("py 3.11", "cpython", "3.12.13")).toBe(false);
  expect(matchesQuery("x", null, undefined)).toBe(false);
});
