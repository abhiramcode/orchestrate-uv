import { lazy, Suspense } from "react";
import { createHashRouter, type RouteObject } from "react-router";
import { Skeleton } from "@/components/ui/skeleton";
import { AppLayout } from "./AppLayout";

// Route-level code splitting keeps antd/Blueprint-heavy pages out of the initial bundle.
const OverviewPage = lazy(() => import("@/features/overview/OverviewPage"));
const PythonPage = lazy(() => import("@/features/python/PythonPage"));
const ToolsPage = lazy(() => import("@/features/tools/ToolsPage"));
const CachePage = lazy(() => import("@/features/cache/CachePage"));
const ProjectsPage = lazy(() => import("@/features/projects/ProjectsPage"));
const ActivityPage = lazy(() => import("@/features/activity/ActivityPage"));
const SettingsPage = lazy(() => import("@/features/settings/SettingsPage"));

function PageFallback() {
  return (
    <div className="space-y-3 p-6">
      <Skeleton className="h-6 w-40" />
      <Skeleton className="h-4 w-72" />
      <Skeleton className="mt-6 h-48 w-full" />
    </div>
  );
}

const page = (Component: React.ComponentType) => (
  <Suspense fallback={<PageFallback />}>
    <Component />
  </Suspense>
);

const children: RouteObject[] = [
  { index: true, element: page(OverviewPage) },
  { path: "python", element: page(PythonPage) },
  { path: "tools", element: page(ToolsPage) },
  { path: "cache", element: page(CachePage) },
  { path: "projects", element: page(ProjectsPage) },
  { path: "activity", element: page(ActivityPage) },
  { path: "settings", element: page(SettingsPage) },
];

if (import.meta.env.DEV) {
  // Throwaway visual-consistency check (ROADMAP 0.2b). Delete before v0.1.
  // The import lives inside the DEV branch so production builds drop the chunk entirely.
  const KitchenSinkPage = lazy(() => import("@/features/dev/KitchenSinkPage"));
  children.push({ path: "dev/kitchen-sink", element: page(KitchenSinkPage) });
}

// Hash router: works with Tauri's custom protocol without server-side fallbacks.
export const router = createHashRouter([{ path: "/", element: <AppLayout />, children }]);
