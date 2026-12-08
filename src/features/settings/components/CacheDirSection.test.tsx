import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { TooltipProvider } from "@/components/ui/tooltip";

const calls: { cmd: string; args: unknown }[] = [];
let source: "env" | "default" = "default";
let CacheDirSection: ComponentType;

const change = {
  path: "C:/Users/me/AppData/Roaming/uv/uv.toml",
  createsFile: false,
  value: "D:/uv-cache",
  diff: [
    { kind: "same", text: "# mine" },
    { kind: "removed", text: 'cache-dir = "C:/old"' },
    { kind: "added", text: 'cache-dir = "D:/uv-cache"' },
  ],
  backupPath: "C:/Users/me/AppData/Roaming/uv/uv.toml.bak",
  overriddenBy: null,
  configDisabled: false,
  base: "abc123",
};

beforeAll(async () => {
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    switch (cmd) {
      case "get_uv_dirs":
        return {
          cache: {
            path: "C:/old",
            source,
            setBy: source === "env" ? "UV_CACHE_DIR" : null,
            configFile: null,
          },
          python: null,
          pythonBin: null,
          tool: null,
          toolBin: null,
        };
      case "preview_uv_config_change":
        return change;
      case "set_uv_config_value":
        return {
          change,
          previousCacheDir: "C:/old",
          cleanPreviousCommand: "uv cache clean --cache-dir C:/old",
        };
      case "cache_clean_previous":
        return { id: 1 };
      default:
        return null;
    }
  });
  CacheDirSection = (await import("./CacheDirSection")).CacheDirSection;
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
  source = "default";
});

function renderSection() {
  return render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <TooltipProvider>
        <CacheDirSection />
      </TooltipProvider>
    </QueryClientProvider>,
  );
}

it("reviews the diff, saves with the preview's base, then offers clearing the old folder", async () => {
  renderSection();
  fireEvent.change(screen.getByLabelText("New cache folder"), { target: { value: "D:/uv-cache" } });
  fireEvent.click(screen.getByRole("button", { name: "Review change…" }));

  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText('cache-dir = "D:/uv-cache"')).toBeInTheDocument();
  expect(within(dialog).getByText("C:/Users/me/AppData/Roaming/uv/uv.toml.bak")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(calls).toContainEqual({
      cmd: "set_uv_config_value",
      args: { key: "cacheDir", value: "D:/uv-cache", base: "abc123" },
    }),
  );

  const clear = await screen.findByRole("alertdialog");
  expect(within(clear).getByText("uv cache clean --cache-dir C:/old")).toBeInTheDocument();
  fireEvent.click(within(clear).getByRole("button", { name: "Clear old cache" }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "cache_clean_previous")).toBe(true));
});

it("warns when an environment variable sets the cache folder", async () => {
  source = "env";
  renderSection();
  expect(await screen.findByText(/variable sets the cache folder now/)).toBeInTheDocument();
});
