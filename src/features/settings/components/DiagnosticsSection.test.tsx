import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { renderWithApp } from "@/test/render";

const REPORT = "Orchestrate uv 0.1.0\nOS: windows (x86_64, windows)\n\n[uv]\nversion: 0.13.13";
const calls: string[] = [];
let DiagnosticsSection: ComponentType;

beforeAll(async () => {
  mockIPC((cmd) => {
    calls.push(cmd);
    return cmd === "get_diagnostics" ? REPORT : null;
  });
  ({ DiagnosticsSection } = await import("./DiagnosticsSection"));
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
});

it("shows the report in full before it can be copied", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.assign(navigator, { clipboard: { writeText } });
  renderWithApp(<DiagnosticsSection />);
  expect(calls).not.toContain("get_diagnostics");
  fireEvent.click(screen.getByRole("button", { name: /Show debug info/ }));
  expect(await screen.findByText(/version: 0\.13\.13/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /Copy debug info/ }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(REPORT));
  expect(await screen.findByRole("button", { name: /Copied/ })).toBeInTheDocument();
});

it("opens the logs folder and reacts to the palette's action", async () => {
  renderWithApp(<DiagnosticsSection />, { route: "/settings?action=diagnostics" });
  expect(await screen.findByText(/Orchestrate uv 0\.1\.0/)).toBeInTheDocument();
  expect(screen.getByTestId("location")).toHaveTextContent(/^\/settings$/);
  fireEvent.click(screen.getByRole("button", { name: /Open logs folder/ }));
  await waitFor(() => expect(calls).toContain("open_log_folder"));
});

it("reloads the environment on request", async () => {
  renderWithApp(<DiagnosticsSection />);
  fireEvent.click(screen.getByRole("button", { name: /Reload environment/ }));
  await waitFor(() => expect(calls).toContain("reload_environment"));
});
