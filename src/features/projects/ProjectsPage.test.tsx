import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import type { ProjectDetail, ProjectStatus, ProjectSummary, ProjectsOverview } from "@/lib/ipc";
import { renderWithApp } from "@/test/render";
import { buildTree } from "./components/ProjectNavigator";

const summary = (path: string, name: string, extra: Partial<ProjectSummary> = {}): ProjectSummary => ({
  path,
  name,
  version: "0.1.0",
  requiresPython: ">=3.12",
  isWorkspaceRoot: false,
  workspaceRoot: null,
  hasLock: true,
  hasVenv: true,
  venvPython: "3.12.13",
  problem: null,
  ...extra,
});

const WS = "A:/proj/ws";
const ws = summary(WS, "ws", { isWorkspaceRoot: true });
const memberA = summary(`${WS}/packages/a`, "a", { workspaceRoot: WS, hasVenv: false });
const memberB = summary(`${WS}/packages/b`, "b", { workspaceRoot: WS, hasVenv: false });
const solo = summary("A:/proj/solo", "solo");

let overview: ProjectsOverview;
let listFails = false;
let status: ProjectStatus;
const calls: { cmd: string; args: unknown }[] = [];
let ProjectsPage: ComponentType;

const soloDetail: ProjectDetail = {
  summary: solo,
  members: [],
  groups: [
    {
      kind: "main",
      name: "",
      deps: [
        {
          name: "six",
          specifier: ">=1.16",
          extras: [],
          marker: null,
          locked: "1.17.0",
          requirement: "six>=1.16",
          removeCommand: "uv remove six",
        },
      ],
    },
    {
      kind: "group",
      name: "dev",
      deps: [
        {
          name: "pytest",
          specifier: null,
          extras: [],
          marker: null,
          locked: "8.3.4",
          requirement: "pytest",
          removeCommand: "uv remove pytest --group dev",
        },
      ],
    },
  ],
};

beforeAll(async () => {
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    switch (cmd) {
      case "list_projects":
        if (listFails) throw { code: "io", path: null, message: "disk on fire" };
        return overview;
      case "get_project": {
        const path = (args as { path: string }).path;
        if (path === WS) return { summary: ws, groups: [], members: [memberA, memberB] };
        return soloDetail;
      }
      case "get_project_status":
        return status;
      case "list_env_packages":
        return [
          { name: "six", version: "1.17.0" },
          { name: "pytest", version: "8.3.4" },
        ];
      case "preview_project_add": {
        const { requirement, target } = args as { requirement: string; target: { name: string } | null };
        if (requirement.startsWith("-")) throw { code: "invalidInput", field: "requirement", reason: "bad" };
        return `uv add ${requirement}${target ? ` --group ${target.name}` : ""}`;
      }
      case "plugin:dialog|open":
        return "A:/proj";
      case "project_sync":
      case "project_add":
      case "project_remove":
        return { id: 1 };
      default:
        return null;
    }
  });
  ProjectsPage = (await import("./ProjectsPage")).default;
}, 60_000);
afterAll(() => clearMocks());
beforeEach(() => {
  calls.length = 0;
  listFails = false;
  overview = {
    roots: [
      {
        path: "A:/proj",
        exists: true,
        truncated: false,
        projects: [
          { summary: ws, members: [memberA, memberB] },
          { summary: solo, members: [] },
        ],
      },
    ],
    added: [],
  };
  status = {
    lock: "upToDate",
    env: "outOfSync",
    changes: [{ name: "six", version: "1.17.0", action: "installed" }],
    envPython: "3.12.13",
    error: null,
  };
});

function renderPage() {
  return renderWithApp(<ProjectsPage />);
}

async function selectProject(name: string) {
  fireEvent.click(await screen.findByText(name, { selector: ".bp6-tree-node-label button" }));
  return screen.findByRole("heading", { name });
}

it("groups workspace members under their root and filters by search", () => {
  const all = buildTree(overview, "");
  expect(all).toHaveLength(1);
  const [wsNode, soloNode] = all[0]?.children ?? [];
  expect(wsNode?.children?.map((c) => c.label)).toEqual(["a", "b"]);
  expect(soloNode?.children).toBeUndefined();

  const searched = buildTree(overview, "B");
  expect(searched[0]?.children?.map((c) => c.label)).toEqual(["ws"]);
  expect(searched[0]?.children?.[0]?.children?.map((c) => c.label)).toEqual(["b"]);
  expect(buildTree(overview, "nothing")).toEqual([]);
});

it("shows a project's status, pending changes and syncs it", async () => {
  renderPage();
  await selectProject("solo");
  expect(await screen.findByText("Up to date")).toBeInTheDocument();
  expect(screen.getByText("Out of sync")).toBeInTheDocument();
  expect(screen.getByText("Sync would change 1 package")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Sync" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "project_sync", args: { path: solo.path } }));
});

it("lists workspace members and navigates to one", async () => {
  renderPage();
  await selectProject("ws");
  expect(await screen.findByText("Workspace members")).toBeInTheDocument();
  const row = screen.getAllByText("a").find((el) => el.closest("tr")) as HTMLElement;
  fireEvent.click(row);
  await waitFor(() => expect(calls).toContainEqual({ cmd: "get_project", args: { path: memberA.path } }));
});

it("removes a dependency from its group through a confirmation", async () => {
  renderPage();
  await selectProject("solo");
  fireEvent.mouseDown(screen.getByRole("tab", { name: /Dependencies/ }));
  fireEvent.click(screen.getByRole("tab", { name: /Dependencies/ }));
  expect(await screen.findByText("1.17.0")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Remove pytest" }));
  const dialog = await screen.findByRole("alertdialog");
  expect(within(dialog).getByText("uv remove pytest --group dev")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(calls).toContainEqual({
      cmd: "project_remove",
      args: { path: solo.path, name: "pytest", target: { kind: "group", name: "dev" } },
    }),
  );
});

it("adds a dependency after showing the validated command", async () => {
  renderPage();
  await selectProject("solo");
  fireEvent.mouseDown(screen.getByRole("tab", { name: /Dependencies/ }));
  fireEvent.click(screen.getByRole("tab", { name: /Dependencies/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Add dependency…" }));
  const dialog = await screen.findByRole("dialog");
  const input = within(dialog).getByLabelText("Package");

  fireEvent.change(input, { target: { value: "--index-url=x" } });
  expect(await within(dialog).findByRole("alert")).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "Add" })).toBeDisabled();

  fireEvent.change(input, { target: { value: "requests" } });
  expect(await within(dialog).findByText("uv add requests")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
  await waitFor(() =>
    expect(calls).toContainEqual({
      cmd: "project_add",
      args: { path: solo.path, requirement: "requests", target: null },
    }),
  );
});

it("shows the environment's packages", async () => {
  renderPage();
  await selectProject("solo");
  fireEvent.mouseDown(screen.getByRole("tab", { name: "Environment" }));
  fireEvent.click(screen.getByRole("tab", { name: "Environment" }));
  expect(await screen.findByText("2 packages installed")).toBeInTheDocument();
});

it("offers to add a folder when there are no projects", async () => {
  overview = { roots: [], added: [] };
  renderPage();
  expect(await screen.findByText("No projects yet")).toBeInTheDocument();
  fireEvent.click(screen.getAllByRole("button", { name: /Add folder/ })[0] as HTMLElement);
  await waitFor(() => expect(calls).toContainEqual({ cmd: "add_watch_root", args: { path: "A:/proj" } }));
});

it("shows an error with retry when listing fails", async () => {
  listFails = true;
  renderPage();
  expect(await screen.findByText("Couldn't list projects")).toBeInTheDocument();
  listFails = false;
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  expect(await screen.findByText("solo")).toBeInTheDocument();
});

it("selects and collapses tree nodes from the keyboard", async () => {
  renderPage();
  const ws = await screen.findByRole("button", { name: "ws", expanded: true });
  fireEvent.keyDown(ws, { key: "ArrowLeft" });
  expect(await screen.findByRole("button", { name: "ws", expanded: false })).toBeInTheDocument();
  fireEvent.keyDown(ws, { key: "ArrowRight" });
  expect(await screen.findByRole("button", { name: "ws", expanded: true })).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "solo" }));
  expect(await screen.findByRole("heading", { name: "solo" })).toBeInTheDocument();
});
