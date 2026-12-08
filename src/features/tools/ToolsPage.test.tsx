import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import type { Tool, ToolsOverview } from "@/lib/ipc";
import { renderWithApp } from "@/test/render";

const tool = (name: string, version: string, extra: Partial<Tool> = {}): Tool => ({
  name,
  version,
  requirement: name,
  specifier: null,
  pinned: false,
  extras: [],
  with: [],
  pythonRequest: null,
  pythonVersion: "3.12.13",
  envPath: `A:\tools\${name}`,
  executables: [{ name, path: `A:\bin\${name}.exe` }],
  problem: null,
  upgradeCommand: `uv tool upgrade ${name}`,
  uninstallCommand: `uv tool uninstall ${name}`,
  ...extra,
});

let overview: ToolsOverview;
const calls: { cmd: string; args: unknown }[] = [];
let ToolsPage: ComponentType;

beforeAll(async () => {
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    switch (cmd) {
      case "list_tools":
        return overview;
      case "list_outdated_tools":
        return [{ name: "ruff", current: "0.8.0", latest: "0.9.1" }];
      case "get_uv_status":
        return { found: true, meetsMinimum: true, capabilities: { cacheSize: true, toolOutdated: true } };
      case "tool_uninstall":
      case "tool_upgrade":
      case "tool_update_shell":
        return { id: 1 };
      default:
        return null;
    }
  });
  ToolsPage = (await import("./ToolsPage")).default;
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
  overview = {
    tools: [tool("black", "24.10.0", { specifier: "==24.10.0", pinned: true }), tool("ruff", "0.8.0")],
    binDir: "A:\bin",
    binOnPath: true,
    updateShellCommand: "uv tool update-shell",
    upgradeAllCommand: "uv tool upgrade --all",
  };
});

function renderPage() {
  return renderWithApp(<ToolsPage />);
}

async function openRowMenu(name: string) {
  const row = (await screen.findByText(name, { selector: "span.font-medium" })).closest("tr") as HTMLElement;
  fireEvent.keyDown(within(row).getByRole("button", { name: `Actions for ${name}` }), { key: "Enter" });
  return row;
}

it("shows versions, pins and available updates, and filters to updatable tools", async () => {
  renderPage();
  const ruff = (await screen.findByText("ruff", { selector: "span.font-medium" })).closest(
    "tr",
  ) as HTMLElement;
  expect(await within(ruff).findByText("0.9.1 available")).toBeInTheDocument();
  expect(screen.getByText("==24.10.0")).toBeInTheDocument();
  expect(screen.getByText("1 tool has a newer version.")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("switch", { name: "Updates available only" }));
  expect(screen.queryByText("black", { selector: "span.font-medium" })).not.toBeInTheDocument();
  expect(screen.getByText("ruff", { selector: "span.font-medium" })).toBeInTheDocument();
});

it("upgrades one tool directly but not a pinned one", async () => {
  renderPage();
  await openRowMenu("black");
  expect(await screen.findByRole("menuitem", { name: /pinned/i })).toHaveAttribute("data-disabled");
  fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });

  await openRowMenu("ruff");
  fireEvent.click(await screen.findByRole("menuitem", { name: "Upgrade" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "tool_upgrade", args: { name: "ruff" } }));
});

it("uninstalls through a confirmation showing the command", async () => {
  renderPage();
  await openRowMenu("ruff");
  fireEvent.click(await screen.findByRole("menuitem", { name: /uninstall/i }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText("uv tool uninstall ruff")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Uninstall" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "tool_uninstall", args: { name: "ruff" } }));
});

it("warns when the tools folder isn't on PATH and offers update-shell", async () => {
  overview = { ...overview, binOnPath: false };
  renderPage();
  fireEvent.click(await screen.findByRole("button", { name: "Add to PATH…" }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText("uv tool update-shell")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Add to PATH" }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "tool_update_shell")).toBe(true));
});

it("shows an empty state with no tools", async () => {
  overview = { ...overview, tools: [] };
  renderPage();
  expect(await screen.findByText("No tools installed")).toBeInTheDocument();
});

it("filters tools by name or command", async () => {
  renderPage();
  await screen.findByText("ruff", { selector: "span.font-medium" });
  fireEvent.change(screen.getByRole("searchbox", { name: "Filter tools" }), { target: { value: "RUF" } });
  expect(screen.queryByText("black", { selector: "span.font-medium" })).not.toBeInTheDocument();
  expect(screen.getByText("ruff", { selector: "span.font-medium" })).toBeInTheDocument();
  fireEvent.change(screen.getByRole("searchbox", { name: "Filter tools" }), { target: { value: "nope" } });
  expect(await screen.findByText("No tools match")).toBeInTheDocument();
});
