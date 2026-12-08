import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { MemoryRouter, useLocation } from "react-router";
import { AppHotkeysProvider } from "@/components/hotkeys/AppHotkeys";
import { TooltipProvider } from "@/components/ui/tooltip";

/** Shows the current URL so tests can assert navigation. */
function LocationProbe() {
  const { pathname, search } = useLocation();
  return <output data-testid="location">{pathname + search}</output>;
}

/** The providers every page needs: a fresh query client (no retries), router, tooltips, hotkeys. */
export function renderWithApp(ui: ReactElement, { route = "/" }: { route?: string } = {}) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return {
    client,
    ...render(
      <QueryClientProvider client={client}>
        <MemoryRouter initialEntries={[route]}>
          <AppHotkeysProvider>
            <TooltipProvider>
              {ui}
              <LocationProbe />
            </TooltipProvider>
          </AppHotkeysProvider>
        </MemoryRouter>
      </QueryClientProvider>,
    ),
  };
}
