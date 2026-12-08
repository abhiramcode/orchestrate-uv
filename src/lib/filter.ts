/**
 * Case-insensitive "contains" match used by every table filter. Every whitespace-separated word of the
 * query must appear in at least one of the values, so "py 3.12" finds "cpython 3.12.13".
 */
export function matchesQuery(query: string, ...values: (string | null | undefined)[]): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = values
    .filter((v): v is string => typeof v === "string")
    .join("\n")
    .toLowerCase();
  return words.every((w) => haystack.includes(w));
}
