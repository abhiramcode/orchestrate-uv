# UI design

## Character

A calm, compact developer utility: think of the sidebar of a good IDE or the settings of a well-made
macOS app. Neutral greys, one accent color, generous whitespace, dense but readable tables.

## UI libraries (source of truth for components)

We build on four open-source projects. **Use their components; don't hand-roll a component one of them already provides.**

| #   | Library                                | GitHub                                                      | Role in this app                                                                                                                                                                                                                                                                                              |
| --- | -------------------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | **tauri-ui** (`create-tauri-ui`)       | https://github.com/agmmnn/tauri-ui                          | **Scaffold + base layer.** Tauri 2 + React/Vite + **shadcn/ui** (Radix primitives) + Tailwind. Gives us the desktop defaults (no startup flash, no overscroll, external-link guard, theme provider, dev debug panel, release workflow). shadcn/ui is our **primary** component set and owns the design tokens |
| 2   | **tiktoka-studio-app-tauri-ui**        | https://github.com/wanghaisheng/tiktoka-studio-app-tauri-ui | A fork of an older tauri-ui snapshot. **Reference only, no runtime dependency.** Borrow: (a) the size-optimised `Cargo.toml` release profile, (b) the `tauri-controls` native-looking window controls, if we later switch to a custom title bar (v0.1 keeps native decorations)                               |
| 3   | **Blueprint** v6 (`@blueprintjs/core`) | https://github.com/palantir/blueprint                       | Built for **dense desktop UIs**. Owns **trees** and **keyboard shortcuts**                                                                                                                                                                                                                                    |
| 4   | **Ant Design** v6 (`antd`)             | https://github.com/ant-design/ant-design                    | Owns **data tables** and **data-display** components (descriptions, statistics, results, steps)                                                                                                                                                                                                               |

### Component source map: one library per need (enforced)

Mixing four libraries only stays consistent if **each UI need has exactly one owner**. If a need isn't
listed here, use shadcn/ui. If shadcn doesn't have it either, add a row here _before_ using a component from another library.

| Need                                                                                 | Owner                      | Component(s)                                                       | Used in                                                                                                                                            |
| ------------------------------------------------------------------------------------ | -------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| Buttons, inputs, selects, switches, checkboxes, labels, forms                        | shadcn                     | `Button`, `Input`, `Select`, `Switch`, `Checkbox`, `Label`, `Form` | everywhere                                                                                                                                         |
| App sidebar / navigation                                                             | shadcn                     | `Sidebar`                                                          | shell                                                                                                                                              |
| Dialogs & confirmations                                                              | shadcn                     | `Dialog`, `AlertDialog` (→ our `ConfirmDialog`)                    | all mutating actions                                                                                                                               |
| Menus                                                                                | shadcn                     | `DropdownMenu`, `ContextMenu`                                      | row actions                                                                                                                                        |
| Tabs, badges, tooltips, separators, scroll areas, skeletons                          | shadcn                     | `Tabs`, `Badge`, `Tooltip`, `Separator`, `ScrollArea`, `Skeleton`  | everywhere                                                                                                                                         |
| Activity drawer                                                                      | shadcn                     | `Sheet` / `Drawer` (bottom)                                        | shell                                                                                                                                              |
| Toasts                                                                               | shadcn                     | `Sonner`                                                           | op completion                                                                                                                                      |
| Command palette                                                                      | shadcn                     | `Command` (cmdk)                                                   | Phase 6                                                                                                                                            |
| **Data tables** (sorting, filtering, row selection, virtual scroll)                  | **antd**                   | `Table` (with `virtual` for long lists)                            | Python, Python downloads, Tools, Cache breakdown, Dependencies, Env packages                                                                       |
| **Key–value detail panels**                                                          | **antd**                   | `Descriptions`                                                     | Project overview, Python details, Settings → locations                                                                                             |
| **Headline numbers**                                                                 | **antd**                   | `Statistic`                                                        | Overview                                                                                                                                           |
| **Outcome screens**                                                                  | **antd**                   | `Result`                                                           | Onboarding success/failure, uv-too-old screen                                                                                                      |
| **Multi-step flows**                                                                 | **antd**                   | `Steps`                                                            | Onboarding (detect → install → verify)                                                                                                             |
| Empty states                                                                         | **antd**                   | `Empty` (wrapped in our `EmptyState`)                              | all data views                                                                                                                                     |
| **Trees** (projects navigator: watched folder → workspace → member; dependency tree) | **Blueprint**              | `Tree`                                                             | Projects                                                                                                                                           |
| **Keyboard shortcuts + shortcuts help dialog**                                       | **Blueprint**              | `HotkeysProvider`, `useHotkeys` (built-in `?` dialog)              | shell, all pages                                                                                                                                   |
| Icons                                                                                | Lucide (comes with shadcn) | `lucide-react`                                                     | everywhere. Pass Lucide icons into antd/Blueprint `icon` props. **Do not add `@ant-design/icons`**, and don't use Blueprint icon names in our code |

Explicitly **not** used, even though the libraries provide them, to avoid duplicates: antd `Button/Modal/Menu/Layout/message/notification/Tabs/Form`,
Blueprint `Button/Dialog/Drawer/Toaster/Tabs/Omnibar/Table` (`@blueprintjs/table`), and TanStack Table (replaced by antd `Table`).

### Wrapping rule

Feature code imports UI **only from `@/components/...`**. Third-party components are wrapped once in an adapter:

```
src/components/
├── ui/                 # shadcn components (generated by `pnpm dlx shadcn@latest add …`, then owned)
├── data/DataTable.tsx  # wraps antd Table: our defaults (size="small", sticky header, virtual > 100 rows, our empty/loading states)
├── data/DetailList.tsx # wraps antd Descriptions
├── data/StatGroup.tsx  # wraps antd Statistic
├── feedback/ResultPanel.tsx, EmptyState.tsx, ErrorState.tsx   # antd Result / Empty
├── tree/TreeView.tsx   # wraps Blueprint Tree (controlled, Lucide icons)
├── hotkeys/            # Blueprint HotkeysProvider + app shortcut registry
├── ConfirmDialog.tsx, CommandPreview.tsx, PageHeader.tsx, PathText.tsx
```
A Biome `noRestrictedImports` rule blocks `antd` and `@blueprintjs/*` imports outside `src/components/**`.
This keeps styling consistent in one place and lets us swap a library later.

### Theming: one set of tokens, three consumers

shadcn's CSS variables (`src/styles/globals.css`) are the **single source of truth**. The other two libraries are themed from them:

- **antd**: `src/theme/antd-theme.ts` builds a `ThemeConfig` (`cssVar: true`, `hashed: false`,
  `token: { colorPrimary, borderRadius: 8, fontFamily, fontSize: 14, controlHeight: 32 }`, plus `components.Table` tweaks: compact
  row height, no zebra, border color from `--border`), with `algorithm: [darkAlgorithm | defaultAlgorithm, compactAlgorithm]`
  picked by the current theme. Wrapped as `<StyleProvider layer><ConfigProvider theme={…}>` (the antd-documented Tailwind integration).
- **Blueprint**: import its CSS into a cascade layer and add a small `src/theme/blueprint-overrides.css` that maps
  `bp6-` colors/radius/fonts to our variables. Dark mode = toggle the `bp6-dark` class on `<html>` together with shadcn's `dark` class.
- `src/theme/ThemeBridge.tsx` listens to tauri-ui's theme provider and keeps all three in sync (system/light/dark).

CSS cascade layer order in `globals.css` (Tailwind v4):

```css
@layer theme, base, blueprint, antd, components, utilities;
@import "tailwindcss";
@import "@blueprintjs/core/lib/css/blueprint.css" layer(blueprint);
```
Utilities always win, so Tailwind classes can adjust any library component. Don't import antd's `reset.css`; Tailwind preflight is the reset.

### Bundle discipline

- antd and Blueprint are tree-shaken (ESM). Import named components only, never whole bundles.
- Lazy-load route chunks (`React.lazy`) so Blueprint `Tree` is loaded only by Projects.
- Budget: initial JS ≤ 350 KB gzipped; check with `vite-bundle-visualizer` in CI (Phase 6).

## Layout

```
┌──────────────┬───────────────────────────────────────────────┐
│ ● uv 0.11.26 │  Page title                    [primary action]│
│              │  One-line plain-language description           │
│ Overview     │ ───────────────────────────────────────────────│
│ Python       │                                                │
│ Tools        │   content (DataTable / DetailList / TreeView)  │
│ Cache        │                                                │
│ Projects     │                                                │
│ ──────────── │                                                │
│ Activity (2) │                                                │
│ Settings     ├───────────────────────────────────────────────│
│              │ ▸ Activity drawer (collapsible, bottom)        │
└──────────────┴───────────────────────────────────────────────┘
```

- Sidebar (shadcn `Sidebar`): 220 px. Top: uv status dot (green ok / amber update available / red missing) and version.
- Activity drawer: bottom panel, collapsed by default. It opens automatically when an op starts if enabled in settings; otherwise it shows a badge. Selecting an op shows its command plus a monospace log.
- Min window 960×600, default 1200×780. Native title bar in v0.1.

## Pages (v0.1)

| Page       | Primary content                                                                                                                                                                                                                   | Primary action                                                                               |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Overview   | `StatGroup` (Python, Tools, Cache, Projects) in _one_ compact row; "Locations" `DetailList` with provenance; recent activity (5)                                                                                                  | none, or "Update uv" when available                                                          |
| Python     | `DataTable`: Version, Implementation, Arch, Managed/System `Badge`, Default star, Path (`PathText`)                                                                                                                               | "Install Python…" (`Dialog` containing a virtual `DataTable` of downloads, grouped by minor) |
| Tools      | `DataTable`: Name, Version, Python, Commands; row actions (`DropdownMenu`) Upgrade / Uninstall; "Updates available" filter                                                                                                        | "Install tool…" (`Dialog` + `Input`)                                                         |
| Cache      | `DetailList` (location + provenance, total size), Prune / Clean… buttons, approximate per-package virtual `DataTable` with "Remove from cache" per row                                                                            | Prune                                                                                        |
| Projects   | Left: `TreeView` (watched folder → workspace → members) + search `Input`. Right: `Tabs`: _Overview_ (`DetailList` + status `Badge`s), _Dependencies_ (`DataTable`; later a `TreeView` for `uv tree`), _Environment_ (`DataTable`) | "Add folder…"                                                                                |
| Settings   | uv executable; uv locations (editable → writes uv.toml, shows diff); appearance; project scanning; diagnostics                                                                                                                    |                                                                                              |
| Onboarding | `Steps` (Detect → Install → Verify), install command in `CommandPreview`, `ResultPanel` at the end                                                                                                                                | Install uv                                                                                   |

## Patterns

- **Every mutating button** opens either nothing (safe, idempotent ops like Prune) or a `ConfirmDialog` (shadcn `AlertDialog`) that
  shows: what will happen in plain words, the **exact command** in a `CommandPreview`, and the irreversible impact.
  Destructive confirm buttons use the `destructive` variant and are never the default focus.
- **States**: every data view handles `loading` (`DataTable` loading / `Skeleton`), `empty` (`EmptyState`: icon + one sentence + action),
  `error` (`ErrorState` with "Retry" and "Show details"), and `populated`.
- **Paths**: `PathText`, monospace, middle-truncated, with copy and "Open in file manager" on hover.
- **Sizes**: binary units (KiB/MiB/GiB), 1 decimal.
- **Language**: say "Remove from cache", not "cache clean"; "Python versions", not "interpreters". Tooltips explain uv terms.
- **Toasts** (Sonner): only for op completion/failure, with "View log".
- **Keyboard** (Blueprint hotkeys): `Ctrl/Cmd+1..6` switches pages, `Ctrl/Cmd+K` opens the command palette, `Ctrl/Cmd+R` refreshes the current page, `?` shows all shortcuts, `Esc` closes dialogs.

## Visual tokens (defined once in `globals.css`, consumed by all libraries)

- shadcn "neutral" base, light + dark + follow-system.
- Accent: one hue (violet `oklch(0.55 0.2 290)`, a nod to "ultraviolet") → shadcn `--primary`, antd `colorPrimary`, Blueprint intent-primary override.
- Status: green/amber/red, used only for status.
- Font: system UI stack; monospace: `ui-monospace, "Cascadia Code", "SF Mono", Menlo, monospace`.
- Radius 8 px; borders over shadows; 14 px base text, 13 px tables (antd `compactAlgorithm`).
- Icons: Lucide, 16 px, stroke 1.75.
- No charts in v0.1. A single horizontal usage bar is allowed on Cache.
