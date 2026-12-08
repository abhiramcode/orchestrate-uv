import { create } from "zustand";
import type { OpEvent, Operation, OpStatus, OutputLine } from "@/lib/ipc";

/** Same cap as the backend's history (docs/ARCHITECTURE.md → Operations). */
export const MAX_LOG_LINES = 500;

const FINISHED: ReadonlySet<OpStatus> = new Set(["succeeded", "failed", "cancelled"]);
export const isFinished = (status: OpStatus) => FINISHED.has(status);

interface ActivityState {
  /** Operations by id. */
  ops: Record<number, Operation>;
  /** Output lines received so far, by op id (last MAX_LOG_LINES). */
  logs: Record<number, OutputLine[]>;
  drawerOpen: boolean;
  selectedId: number | null;
  /** Ops that finished while the drawer was closed (badge count). */
  unseen: number;

  /** Replace everything with the backend's history (on startup). */
  hydrate: (ops: Operation[]) => void;
  /** Apply one backend event. Returns the op if this event moved it to a finished state. */
  apply: (event: OpEvent) => Operation | null;
  /** Set the full log fetched from the backend (when selecting an op from history). */
  setLog: (id: number, lines: OutputLine[]) => void;
  setDrawerOpen: (open: boolean) => void;
  select: (id: number | null) => void;
}

function appendCapped(prev: OutputLine[] | undefined, lines: OutputLine[]): OutputLine[] {
  const next = prev ? prev.concat(lines) : lines.slice();
  return next.length > MAX_LOG_LINES ? next.slice(next.length - MAX_LOG_LINES) : next;
}

export const useActivityStore = create<ActivityState>()((set, get) => ({
  ops: {},
  logs: {},
  drawerOpen: false,
  selectedId: null,
  unseen: 0,

  hydrate: (ops) =>
    set((s) => {
      const merged: Record<number, Operation> = {};
      for (const op of ops) merged[op.id] = op;
      // Events that arrived before hydration are newer than the snapshot: keep them.
      return { ops: { ...merged, ...s.ops } };
    }),

  apply: (event) => {
    if (event.type === "output") {
      set((s) => ({ logs: { ...s.logs, [event.id]: appendCapped(s.logs[event.id], event.lines) } }));
      return null;
    }
    const op = event.op;
    const prev = get().ops[op.id];
    const justFinished = isFinished(op.status) && (!prev || !isFinished(prev.status));
    set((s) => ({
      ops: { ...s.ops, [op.id]: op },
      unseen: justFinished && !s.drawerOpen ? s.unseen + 1 : s.unseen,
      selectedId: s.selectedId ?? op.id,
    }));
    return justFinished ? op : null;
  },

  setLog: (id, lines) => set((s) => ({ logs: { ...s.logs, [id]: lines.slice(-MAX_LOG_LINES) } })),

  setDrawerOpen: (open) => set((s) => ({ drawerOpen: open, unseen: open ? 0 : s.unseen })),

  select: (id) => set({ selectedId: id }),
}));

/** Operations newest first. */
export function sortedOps(ops: Record<number, Operation>): Operation[] {
  return Object.values(ops).sort((a, b) => b.id - a.id);
}

export function runningCount(ops: Record<number, Operation>): number {
  let n = 0;
  for (const op of Object.values(ops)) if (op.status === "running" || op.status === "queued") n++;
  return n;
}
