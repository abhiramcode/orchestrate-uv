import type { Operation } from "@/lib/ipc";
import { MAX_LOG_LINES, runningCount, sortedOps, useActivityStore } from "./activity";

function op(id: number, status: Operation["status"], extra: Partial<Operation> = {}): Operation {
  return {
    id,
    kind: "uvSelfUpdate",
    title: "Update uv",
    command: "uv self update",
    resource: "uv",
    status,
    cancellable: true,
    queuedAt: id,
    startedAt: null,
    finishedAt: null,
    exitCode: null,
    error: null,
    ...extra,
  };
}

const initial = useActivityStore.getState();
beforeEach(() => useActivityStore.setState(initial, true));

describe("activity store", () => {
  it("reports an op only on the transition into a finished state", () => {
    const { apply } = useActivityStore.getState();
    expect(apply({ type: "updated", op: op(1, "running") })).toBeNull();
    expect(apply({ type: "updated", op: op(1, "succeeded") })?.id).toBe(1);
    // A repeated finished update (e.g. history reload) is not a new completion.
    expect(apply({ type: "updated", op: op(1, "succeeded") })).toBeNull();
  });

  it("counts unseen completions only while the drawer is closed", () => {
    const s = useActivityStore.getState();
    s.apply({ type: "updated", op: op(1, "failed") });
    expect(useActivityStore.getState().unseen).toBe(1);
    s.setDrawerOpen(true);
    expect(useActivityStore.getState().unseen).toBe(0);
    s.apply({ type: "updated", op: op(2, "succeeded") });
    expect(useActivityStore.getState().unseen).toBe(0);
  });

  it("appends output and caps it", () => {
    const { apply } = useActivityStore.getState();
    const lines = Array.from({ length: MAX_LOG_LINES + 10 }, (_, i) => ({
      stream: "stdout" as const,
      text: `l${i}`,
    }));
    apply({ type: "output", id: 3, lines: lines.slice(0, 5) });
    apply({ type: "output", id: 3, lines: lines.slice(5) });
    const log = useActivityStore.getState().logs[3];
    expect(log).toHaveLength(MAX_LOG_LINES);
    expect(log?.at(-1)?.text).toBe(`l${MAX_LOG_LINES + 9}`);
  });

  it("hydrate keeps live events that are newer than the snapshot", () => {
    const s = useActivityStore.getState();
    s.apply({ type: "updated", op: op(2, "running") });
    s.hydrate([op(1, "succeeded"), op(2, "queued")]);
    const { ops } = useActivityStore.getState();
    expect(ops[2]?.status).toBe("running");
    expect(sortedOps(ops).map((o) => o.id)).toEqual([2, 1]);
    expect(runningCount(ops)).toBe(1);
  });
});
