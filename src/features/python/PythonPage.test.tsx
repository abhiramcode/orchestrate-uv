import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import type { PythonInstall } from "@/lib/ipc";
import { renderWithApp } from "@/test/render";

const py = (version: string, extra: Partial<PythonInstall> = {}): PythonInstall => ({
  key: `cpython-${version}-windows-x86_64-none`,
  version,
  minor: version.split(".").slice(0, 2).join("."),
  implementation: "cpython",
  variant: "default",
  arch: "x86_64",
  os: "windows",
  libc: "none",
  path: `A:\\py\\cpython-${version}\\python.exe`,
  aliases: [],
  managed: true,
  isDefault: false,
  request: version,
  uninstallCommand: `uv python uninstall cpython-${version}-windows-x86_64-none`,
  ...extra,
});

const calls: { cmd: string; args: unknown }[] = [];
let PythonPage: ComponentType;

// `isTauri` is read when src/lib/ipc.ts loads, so the IPC mock must exist before app modules are imported.
beforeAll(async () => {
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    if (cmd === "list_pythons") {
      return [
        py("3.14.6", { isDefault: true }),
        py("3.12.13"),
        py("3.11.9", { managed: false, uninstallCommand: null }),
      ];
    }
    if (cmd === "python_uninstall") return { id: 1 };
    return null;
  });
  PythonPage = (await import("./PythonPage")).default;
}, 60_000); // cold import of antd + Radix is slow on the first run
afterAll(() => clearMocks());

function renderPage() {
  return renderWithApp(<PythonPage />);
}

it("lists installs with default and source, and uninstalls through a confirmation", async () => {
  renderPage();

  const row = (await screen.findByText("3.12.13")).closest("tr") as HTMLElement;
  expect(screen.getByText("Default").closest("tr")).toHaveTextContent("3.14.6");
  expect(within(row).getByText("Installed by uv")).toBeInTheDocument();
  expect(screen.getByText("System").closest("tr")).toHaveTextContent("3.11.9");

  // Open the row menu (Radix opens on keyboard in jsdom) and choose Uninstall.
  fireEvent.keyDown(within(row).getByRole("button", { name: "Actions for Python 3.12.13" }), {
    key: "Enter",
  });
  fireEvent.click(await screen.findByRole("menuitem", { name: /uninstall/i }));

  const dialog = await screen.findByRole("alertdialog");
  expect(
    within(dialog).getByText("uv python uninstall cpython-3.12.13-windows-x86_64-none"),
  ).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Uninstall" }));

  await waitFor(() =>
    expect(calls).toContainEqual({
      cmd: "python_uninstall",
      args: { key: "cpython-3.12.13-windows-x86_64-none" },
    }),
  );
});
