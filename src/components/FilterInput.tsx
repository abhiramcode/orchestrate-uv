import { Search, X } from "lucide-react";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";

/**
 * The search box above every table and list (docs/UI_DESIGN.md → Patterns): Lucide search icon,
 * compact height, Esc or the clear button empties it. Filtering itself is the caller's (`matchesQuery`).
 */
export function FilterInput({
  value,
  onChange,
  label,
  className,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  /** Placeholder and accessible name, e.g. "Filter packages". */
  label: string;
  className?: string;
  disabled?: boolean;
}) {
  return (
    <div className={cn("relative w-56", className)}>
      <Search
        className="-translate-y-1/2 pointer-events-none absolute top-1/2 left-2 size-3.5 text-muted-foreground"
        aria-hidden
      />
      <Input
        type="search"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && value !== "") {
            e.stopPropagation();
            onChange("");
          }
        }}
        placeholder={label}
        aria-label={label}
        disabled={disabled}
        spellCheck={false}
        autoComplete="off"
        className="h-8 w-full pr-7 pl-7 text-xs [&::-webkit-search-cancel-button]:hidden"
      />
      {value !== "" ? (
        <button
          type="button"
          aria-label="Clear filter"
          onClick={() => onChange("")}
          className="-translate-y-1/2 absolute top-1/2 right-2 rounded-sm text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <X className="size-3.5" />
        </button>
      ) : null}
    </div>
  );
}
