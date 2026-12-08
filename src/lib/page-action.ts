import { useEffect, useRef } from "react";
import { useSearchParams } from "react-router";

/**
 * Commands from the palette open a page with `?action=<name>[&path=<value>]` (ROADMAP 6.3).
 * The page handles the action once, then the parameters are removed so Back / refresh don't repeat it.
 */
export function actionPath(page: string, action: string, value?: string): string {
  const params = new URLSearchParams({ action });
  if (value != null) params.set("path", value);
  return `${page}?${params.toString()}`;
}

export function usePageAction(handlers: Record<string, (value: string | null) => void>) {
  const [params, setParams] = useSearchParams();
  const latest = useRef(handlers);
  latest.current = handlers;
  const action = params.get("action");
  const value = params.get("path");

  useEffect(() => {
    if (action == null) return;
    latest.current[action]?.(value);
    setParams(
      (prev) => {
        const next = new URLSearchParams(prev);
        next.delete("action");
        next.delete("path");
        return next;
      },
      { replace: true },
    );
  }, [action, value, setParams]);
}
