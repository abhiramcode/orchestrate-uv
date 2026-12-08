import { queryKeys } from "@/lib/query";
import { pageQueries } from "./refresh";

it("refreshes the current page's data, never the network checks", () => {
  expect(pageQueries("/tools")).toEqual([queryKeys.toolsInstalled]);
  expect(pageQueries("/projects")).toEqual([queryKeys.projects]);
  expect(pageQueries("/")).toContainEqual(queryKeys.uvStatus);
  expect(pageQueries("/")).not.toContainEqual(queryKeys.uvUpdate);
  expect(pageQueries("/")).not.toContainEqual(queryKeys.toolsOutdated);
  expect(pageQueries("/activity")).toEqual([]);
});
