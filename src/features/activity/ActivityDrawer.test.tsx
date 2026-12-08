import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import type { OpEvent, Operation } from "@/lib/ipc";

// `isTauri` is read when src/lib/ipc.ts loads, so the IPC mock must exist before app modules are imported.
let mods: {
  ActivityDrawer: typeof import("./components/ActivityDrawer").ActivityDrawer;
  startActivityBridge: typeof import("./bridge").startActivityBridge;
  queryKeys: typeof import("@/lib/query").queryKeys;
};
const calls: string[] = [];

beforeAll(async () => {
  mockIPC(
    (cmd) => {
      calls.push(cmd);
      if (cmd === "list_operations") return [];
      if (cmd === "get_operation_log") return [];
      return null;
    },
    { shouldMockEvents: true },
  );
  mods = {
    ActivityDrawer: (await import("./components/ActivityDrawer")).ActivityDrawer,
    startActivityBridge: (await import("./bridge")).startActivityBridge,
    queryKeys: (await import("@/lib/query")).queryKeys,
  };
}, 60_000); // cold import of antd + Radix is slow on the first run
afterAll(() => clearMocks());

const op = (status: Operation["status"]): Operation => ({
  id: 7,
  kind: "uvSelfUpdate",
  title: "Update uv",
  command: "uv --color never --no-progress self update",
  resource: "uv",
  status,
  cancellable: true,
  queuedAt: 1,
  startedAt: status === "queued" ? null : 2,
  finishedAt: status === "succeeded" ? 3 : null,
  exitCode: status === "succeeded" ? 0 : null,
  error: null,
});

const send = (event: OpEvent) => act(() => emit("op-event-payload", event));

it("shows a live operation's output and refreshes uv status when it finishes", async () => {
  const client = new QueryClient();
  const invalidate = vi.spyOn(client, "invalidateQueries");
  const { ActivityDrawer, startActivityBridge, queryKeys } = mods;

  render(
    <QueryClientProvider client={client}>
      <MemoryRouter>
        <ActivityDrawer />
      </MemoryRouter>
    </QueryClientProvider>,
  );
  const stop = startActivityBridge(client);
  await waitFor(() => expect(calls).toContain("list_operations"));

  expect(screen.getByText("Nothing has run yet")).toBeInTheDocument();

  await send({ type: "updated", op: op("running") });
  // Auto-open (default setting) shows the drawer with the exact command.
  expect(await screen.findByRole("log")).toBeInTheDocument();
  expect(screen.getByText(op("running").command)).toBeInTheDocument();

  await send({ type: "output", id: 7, lines: [{ stream: "stderr", text: "Upgraded uv to v0.12.0" }] });
  expect(await screen.findByText("Upgraded uv to v0.12.0")).toBeInTheDocument();

  await send({ type: "updated", op: op("succeeded") });
  await waitFor(() => expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.uvStatus }));
  expect(screen.getAllByText("Succeeded").length).toBeGreaterThan(0);

  // Closing via the bar keeps the history.
  fireEvent.click(screen.getByRole("button", { name: /activity/i, expanded: true }));
  await waitFor(() => expect(screen.queryByRole("log")).not.toBeInTheDocument());
  stop();
});
