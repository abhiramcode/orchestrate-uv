import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { notify } from "@/components/feedback/notify";
import { describeError } from "@/lib/errors";
import { ipc } from "@/lib/ipc";
import { useActivityStore } from "@/stores/activity";
import { startActivityBridge } from "./bridge";

/** Mount once in the app shell: history + live operation events. */
export function useActivityBridge() {
  const client = useQueryClient();
  useEffect(() => startActivityBridge(client), [client]);
}

/** Make sure the log of an op from history is loaded (live ops stream it in already). */
export function useEnsureLog(id: number | null) {
  const hasLog = useActivityStore((s) => (id == null ? true : s.logs[id] !== undefined));
  useEffect(() => {
    if (id == null || hasLog) return;
    let cancelled = false;
    ipc
      .getOperationLog(id)
      .then((lines) => {
        if (!cancelled) useActivityStore.getState().setLog(id, lines);
      })
      .catch(() => {
        if (!cancelled) useActivityStore.getState().setLog(id, []);
      });
    return () => {
      cancelled = true;
    };
  }, [id, hasLog]);
}

export function useCancelOperation() {
  return useMutation({
    mutationFn: (id: number) => ipc.cancelOperation(id),
    onError: (error) => notify.error("Couldn't cancel", describeError(error).summary),
  });
}

/**
 * Start an operation. The returned op is queued/running; progress, completion,
 * toasts and query refresh all come through the Activity bridge.
 */
export function useStartOp<A extends unknown[]>(start: (...args: A) => Promise<unknown>, failTitle: string) {
  return useMutation({
    mutationFn: (args: A) => start(...args),
    onError: (error) => notify.error(failTitle, describeError(error).summary),
  });
}
