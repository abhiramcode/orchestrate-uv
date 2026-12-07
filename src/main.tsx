import "@/styles/globals.css";
import { QueryClientProvider } from "@tanstack/react-query";
import React from "react";
import ReactDOM from "react-dom/client";
import { RouterProvider } from "react-router";
import { router } from "@/app/routes";
import { ExternalLinkGuard } from "@/components/external-link-guard";
import { AppHotkeysProvider } from "@/components/hotkeys/AppHotkeys";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { queryClient } from "@/lib/query";
import { ThemeBridge } from "@/theme/ThemeBridge";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThemeBridge>
      <QueryClientProvider client={queryClient}>
        <AppHotkeysProvider>
          <TooltipProvider delayDuration={400}>
            <ExternalLinkGuard />
            <RouterProvider router={router} />
            <Toaster position="bottom-right" />
          </TooltipProvider>
        </AppHotkeysProvider>
      </QueryClientProvider>
    </ThemeBridge>
  </React.StrictMode>,
);
