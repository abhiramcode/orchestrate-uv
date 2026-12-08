/** Display names for uv's implementation ids (presentation only). */
const NAMES: Record<string, string> = {
  cpython: "CPython",
  pypy: "PyPy",
  graalpy: "GraalPy",
  pyodide: "Pyodide",
};

export function implementationLabel(id: string): string {
  return NAMES[id] ?? id;
}
