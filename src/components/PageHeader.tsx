import type { ReactNode } from "react";

/** Page title, one-line plain-language description, and the primary action. */
export function PageHeader({
  title,
  description,
  actions,
}: {
  title: ReactNode;
  description?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <header className="flex items-start justify-between gap-4 border-b px-6 pt-5 pb-4">
      <div className="min-w-0 space-y-1">
        <h1 className="font-semibold text-lg tracking-tight">{title}</h1>
        {description ? <p className="text-muted-foreground text-sm">{description}</p> : null}
      </div>
      {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
    </header>
  );
}
