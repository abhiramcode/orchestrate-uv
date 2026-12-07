const UNITS = ["B", "KiB", "MiB", "GiB", "TiB"] as const;

/** Binary units, 1 decimal (docs/UI_DESIGN.md → Patterns). */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${value} B` : `${value.toFixed(1)} ${UNITS[unit]}`;
}

/** Middle-truncate long paths, keeping the start and the most informative tail. */
export function truncateMiddle(text: string, max = 60): string {
  if (text.length <= max) return text;
  const keep = max - 1;
  const head = Math.ceil(keep * 0.4);
  const tail = keep - head;
  return `${text.slice(0, head)}…${text.slice(text.length - tail)}`;
}
