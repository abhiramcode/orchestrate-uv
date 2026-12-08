import { screen } from "@testing-library/react";
import type { UvStatus } from "@/lib/ipc";
import { renderWithApp } from "@/test/render";
import { UpdateUvButton } from "./UpdateUvButton";

const status = { version: "0.13.13", updateCommand: "uv self update" } as UvStatus;

it("names the new version when an update is available", () => {
  renderWithApp(
    <UpdateUvButton status={status} check={{ state: "available", latest: "0.14.0", error: null }} />,
  );
  expect(screen.getByRole("button", { name: /Update uv to 0\.14\.0/ })).toBeInTheDocument();
});

it("says uv is up to date and offers a re-check", () => {
  renderWithApp(
    <UpdateUvButton
      status={status}
      check={{ state: "upToDate", latest: null, error: null }}
      onRecheck={() => {}}
    />,
  );
  expect(screen.getByText("uv is up to date")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Check for uv updates again" })).toBeInTheDocument();
});

it("falls back to the plain button when the check failed", () => {
  renderWithApp(
    <UpdateUvButton status={status} check={{ state: "unknown", latest: null, error: "offline" }} />,
  );
  expect(screen.getByRole("button", { name: "Update uv" })).toBeInTheDocument();
});
