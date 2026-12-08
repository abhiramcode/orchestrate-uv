import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { queryKeys } from "@/lib/query";
import { useUiStore } from "@/stores/ui";
import { renderWithApp } from "@/test/render";

// Loaded after mockIPC so `isTauri` is true when ipc.ts is evaluated.
let Palette: ComponentType;
let Hotkeys: ComponentType;

function Shell() {
  return (
    <>
      <Hotkeys />
      <Palette />
    </>
  );
}

beforeAll(async () => {
  mockIPC((cmd) => {
    switch (cmd) {
      case "get_uv_status":
        return {
          found: true,
          meetsMinimum: true,
          updateSupported: true,
          capabilities: { cacheSize: true, cacheBreakdown: true, toolOutdated: false },
        };
      case "check_uv_update":
        return { state: "available", latest: "0.14.0", error: null };
      case "list_tools":
        return { tools: [], binDir: null, binOnPath: true, updateShellCommand: "", upgradeAllCommand: "" };
      default:
        return null;
    }
  });
  Palette = (await import("./CommandPalette")).CommandPalette;
  Hotkeys = (await import("@/components/hotkeys/AppHotkeys")).GlobalHotkeys;
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => useUiStore.setState({ paletteOpen: false }));

it("opens with Ctrl+K and starts an action on another page", async () => {
  renderWithApp(<Shell />);
  act(() => {
    fireEvent.keyDown(document, { key: "k", code: "KeyK", which: 75, keyCode: 75, ctrlKey: true });
  });
  fireEvent.click(await screen.findByText("Install tool…"));
  expect(screen.getByTestId("location")).toHaveTextContent("/tools?action=install");
  expect(useUiStore.getState().paletteOpen).toBe(false);
});

it("offers the uv update only when one is available, and lists known projects", async () => {
  const { client } = renderWithApp(<Shell />);
  client.setQueryData(queryKeys.projectsList, {
    roots: [],
    added: [
      {
        summary: {
          path: "A:/proj/solo",
          name: "solo",
          version: null,
          requiresPython: null,
          isWorkspaceRoot: false,
          workspaceRoot: null,
          hasLock: true,
          hasVenv: false,
          venvPython: null,
          problem: null,
        },
        members: [],
      },
    ],
  });
  act(() => useUiStore.getState().setPaletteOpen(true));
  expect(await screen.findByText("Update uv to 0.14.0…")).toBeInTheDocument();
  fireEvent.click(await screen.findByText("solo"));
  await waitFor(() =>
    expect(screen.getByTestId("location")).toHaveTextContent(
      "/projects?action=select&path=A%3A%2Fproj%2Fsolo",
    ),
  );
});
