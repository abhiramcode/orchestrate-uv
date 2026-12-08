import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { TooltipProvider } from "@/components/ui/tooltip";
import type { CacheBreakdown } from "@/lib/ipc";

const GiB = 1024 ** 3;
type Available = Extract<CacheBreakdown, { status: "available" }>;
let available: Available;
let breakdown: CacheBreakdown;
const calls: { cmd: string; args: unknown }[] = [];
let CachePage: ComponentType;

beforeAll(async () => {
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    switch (cmd) {
      case "get_uv_dirs":
        return {
          cache: { path: "A:/uv_cache", source: "env", setBy: "UV_CACHE_DIR", configFile: null },
          python: null,
          pythonBin: null,
          tool: null,
          toolBin: null,
        };
      case "get_cache_summary":
        return { totalBytes: 7.4 * GiB, pruneCommand: "uv cache prune", cleanAllCommand: "uv cache clean" };
      case "get_cache_breakdown":
        return breakdown;
      case "cache_prune":
      case "cache_clean":
        return { id: 1 };
      default:
        return null;
    }
  });
  CachePage = (await import("./CachePage")).default;
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
  breakdown = available = {
    status: "available",
    packages: [
      {
        name: "torch",
        bytes: 1.3 * GiB,
        versions: ["2.12.1", "2.13.0"],
        removeCommand: "uv cache clean torch",
      },
      { name: "numpy", bytes: 0.3 * GiB, versions: ["2.5.1"], removeCommand: "uv cache clean numpy" },
    ],
    other: [{ label: "Package index metadata", bytes: 0.2 * GiB }],
    scannedBytes: 1.8 * GiB,
    staleBytes: 0,
  };
});

it("points leftovers from older uv versions at Clean up instead of listing them per package", async () => {
  breakdown = { ...available, staleBytes: 6.4 * GiB };
  renderPage();
  const banner = (await screen.findByText(/left over from older uv versions/)).closest(
    "[role=status]",
  ) as HTMLElement;
  expect(banner).toHaveTextContent("6.4 GiB");
  fireEvent.click(within(banner).getByRole("button", { name: /clean up/i }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "cache_prune")).toBe(true));
});

function renderPage() {
  return render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <TooltipProvider>
        <CachePage />
      </TooltipProvider>
    </QueryClientProvider>,
  );
}

it("shows location, total and the per-package breakdown, and filters it", async () => {
  renderPage();
  expect(await screen.findByText("7.4 GiB")).toBeInTheDocument();
  expect(screen.getByText("UV_CACHE_DIR")).toBeInTheDocument();
  const torch = (await screen.findByText("torch")).closest("tr") as HTMLElement;
  expect(torch).toHaveTextContent("1.3 GiB");
  expect(torch).toHaveTextContent("2.12.1, 2.13.0");
  expect(screen.getByText("Package index metadata")).toBeInTheDocument();

  fireEvent.change(screen.getByLabelText("Filter packages"), { target: { value: "num" } });
  expect(screen.queryByText("torch")).not.toBeInTheDocument();
  expect(screen.getByText("numpy")).toBeInTheDocument();
});

it("removes one package through a confirmation", async () => {
  renderPage();
  const torch = (await screen.findByText("torch")).closest("tr") as HTMLElement;
  fireEvent.click(within(torch).getByRole("button", { name: "Remove torch from cache" }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText("uv cache clean torch")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove from cache" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "cache_clean", args: { packages: ["torch"] } }));
});

it("prunes directly and clears everything only after confirming", async () => {
  renderPage();
  await screen.findByText("7.4 GiB");
  fireEvent.click(screen.getByRole("button", { name: /clean up/i }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "cache_prune")).toBe(true));

  fireEvent.click(screen.getByRole("button", { name: /clear cache/i }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText("uv cache clean")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Clear cache" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "cache_clean", args: { packages: [] } }));
});

it("explains when the breakdown is unavailable", async () => {
  breakdown = { status: "unavailable", reason: "The per-package breakdown needs a newer uv." };
  renderPage();
  expect(await screen.findByText("Per-package sizes aren't available")).toBeInTheDocument();
  expect(screen.getByText("The per-package breakdown needs a newer uv.")).toBeInTheDocument();
});
