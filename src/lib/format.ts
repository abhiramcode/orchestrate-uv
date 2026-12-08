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

/** Elapsed time between two epoch-ms timestamps: "0.4 s", "12 s", "3 m 05 s", "1 h 02 m". */
export function formatDuration(startMs: number | null, endMs: number | null): string {
  if (startMs == null || endMs == null || endMs < startMs) return "—";
  const ms = endMs - startMs;
  if (ms < 10_000) return `${(ms / 1000).toFixed(1)} s`;
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m} m ${String(s % 60).padStart(2, "0")} s`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} m`;
}

/** Local time for today's timestamps, date + time otherwise. */
export function formatTimestamp(ms: number | null, now: Date = new Date()): string {
  if (ms == null) return "—";
  const d = new Date(ms);
  const sameDay = d.toDateString() === now.toDateString();
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  return sameDay ? time : `${d.toLocaleDateString()} ${time}`;
}
