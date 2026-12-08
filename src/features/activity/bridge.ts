import type { QueryClient } from "@tanstack/react-query";
import { notify } from "@/components/feedback/notify";
import { invalidateFor } from "@/lib/invalidation";
import { type AppSettings, ipc, type OpEvent, type Operation, onOpEvent } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";
import { useActivityStore } from "@/stores/activity";

/**
 * Feeds backend operation events into the activity store, and reacts to them app-wide:
 * open the drawer when an op starts (if enabled), refresh affected queries and toast when it ends.
 */
export function handleOpEvent(event: OpEvent, client: QueryClient): void {
  const store = useActivityStore.getState();

  if (event.type === "updated" && !store.ops[event.op.id]) {
    const settings = client.getQueryData<AppSettings>(queryKeys.settings);
    store.select(event.op.id);
    if (settings?.autoOpenActivity ?? true) store.setDrawerOpen(true);
  }

  const finished = store.apply(event);
  if (finished) {
    void invalidateFor(client, finished);
    announce(finished);
  }
}

function announce(op: Operation): void {
  switch (op.status) {
    case "succeeded":
      notify.success(op.title, "Finished successfully.");
      break;
    case "failed":
      notify.error(op.title, op.error ?? "Failed. See Activity for the output.");
      break;
    case "cancelled":
      notify.info(op.title, "Cancelled.");
      break;
    default:
      break;
  }
}

/** Load history and subscribe to events. Returns a disposer. */
export function startActivityBridge(client: QueryClient): () => void {
  let disposed = false;
  let unlisten: () => void = () => {};

  void onOpEvent((event) => handleOpEvent(event, client)).then((u) => {
    if (disposed) u();
    else unlisten = u;
  });

  ipc
    .listOperations()
    .then((ops) => {
      if (!disposed) useActivityStore.getState().hydrate(ops);
    })
    .catch(() => {
      // Browser preview or backend not ready: the Activity view just starts empty.
    });

  return () => {
    disposed = true;
    unlisten();
  };
}
