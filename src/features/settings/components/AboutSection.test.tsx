import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import type { AppUpdateCheck } from "@/lib/ipc";
import { renderWithApp } from "@/test/render";

let answer: AppUpdateCheck;
const calls: string[] = [];
let AboutSection: ComponentType;

beforeAll(async () => {
  mockIPC((cmd) => {
    calls.push(cmd);
    return cmd === "check_app_update" ? answer : null;
  });
  ({ AboutSection } = await import("./AboutSection"));
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
});

it("says it's unofficial and only checks for updates when asked", async () => {
  answer = { state: "notConfigured", currentVersion: "0.1.0", version: null, notes: null, error: null };
  renderWithApp(<AboutSection />);
  expect(screen.getByText(/Not affiliated with or endorsed by Astral/)).toBeInTheDocument();
  expect(calls).not.toContain("check_app_update");
  fireEvent.click(screen.getByRole("button", { name: /Check for updates/ }));
  expect(await screen.findByText(/aren't set up in this build/)).toBeInTheDocument();
});

it("installs an available update only after confirmation", async () => {
  answer = {
    state: "available",
    currentVersion: "0.1.0",
    version: "0.2.0",
    notes: "Faster scans",
    error: null,
  };
  renderWithApp(<AboutSection />);
  fireEvent.click(screen.getByRole("button", { name: /Check for updates/ }));
  fireEvent.click(await screen.findByRole("button", { name: /Install 0\.2\.0 and restart/ }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText(/Faster scans/)).toBeInTheDocument();
  expect(calls).not.toContain("install_app_update");
  fireEvent.click(within(dialog).getByRole("button", { name: "Install and restart" }));
  await waitFor(() => expect(calls).toContain("install_app_update"));
});
