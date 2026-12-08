import { useEffect, useState } from "react";
import { DetailList } from "@/components/data/DetailList";
import { ErrorState } from "@/components/feedback/ErrorState";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { describeError } from "@/lib/errors";
import type { AppSettings, ThemePref } from "@/lib/ipc";
import { useTheme } from "@/theme/theme-provider";
import { AboutSection } from "./components/AboutSection";
import { CacheDirSection } from "./components/CacheDirSection";
import { DiagnosticsSection } from "./components/DiagnosticsSection";
import { useSetThemePersisted, useSettings, useUpdateSettings } from "./queries";

export default function SettingsPage() {
  const { theme } = useTheme();
  const setTheme = useSetThemePersisted();
  const settings = useSettings();

  return (
    <>
      <PageHeader
        title="Settings"
        description="Appearance, the uv executable, uv's cache folder, activity behavior, diagnostics and app updates."
      />
      <div className="max-w-2xl space-y-8 p-6">
        <section className="space-y-3">
          <h2 className="font-medium text-sm">Appearance</h2>
          <DetailList
            items={[
              {
                key: "theme",
                label: "Theme",
                value: (
                  <Select value={theme} onValueChange={(v) => setTheme(v as ThemePref)}>
                    <SelectTrigger size="sm" className="w-40" aria-label="Theme">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="system">Follow system</SelectItem>
                      <SelectItem value="light">Light</SelectItem>
                      <SelectItem value="dark">Dark</SelectItem>
                    </SelectContent>
                  </Select>
                ),
              },
            ]}
          />
        </section>

        {settings.isPending ? (
          <Skeleton className="h-32 w-full" />
        ) : settings.isError ? (
          <ErrorState
            error={settings.error}
            onRetry={() => void settings.refetch()}
            title="Couldn't load settings"
          />
        ) : (
          <>
            <UvSection settings={settings.data} />
            <CacheDirSection />
            <ActivitySection settings={settings.data} />
          </>
        )}
        <DiagnosticsSection />
        <AboutSection />
      </div>
    </>
  );
}

function UvSection({ settings }: { settings: AppSettings }) {
  const update = useUpdateSettings();
  const saved = settings.uvPathOverride ?? "";
  const [draft, setDraft] = useState(saved);
  useEffect(() => setDraft(saved), [saved]);

  const save = (value: string) => update.mutate({ uvPathOverride: value.trim() });

  return (
    <section className="space-y-3">
      <div className="space-y-1">
        <h2 className="font-medium text-sm">uv executable</h2>
        <p className="text-muted-foreground text-xs">
          Leave empty to use the uv found on your PATH. Set a full path to use a different uv.
        </p>
      </div>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          save(draft);
        }}
      >
        <Input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder="Use uv from PATH"
          aria-label="uv executable path"
          className="font-mono text-xs"
          spellCheck={false}
        />
        <Button type="submit" size="sm" disabled={update.isPending || draft.trim() === saved}>
          Save
        </Button>
        {saved ? (
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={update.isPending}
            onClick={() => save("")}
          >
            Reset
          </Button>
        ) : null}
      </form>
      {update.isError ? (
        <p role="alert" className="text-destructive text-xs">
          {describeError(update.error).summary}
        </p>
      ) : null}
    </section>
  );
}

function ActivitySection({ settings }: { settings: AppSettings }) {
  const update = useUpdateSettings();
  return (
    <section className="space-y-3">
      <h2 className="font-medium text-sm">Activity</h2>
      <div className="flex items-center justify-between gap-4 text-sm">
        <Label htmlFor="auto-open-activity" className="block font-normal">
          Open the Activity panel when an operation starts
          <span className="block text-muted-foreground text-xs">
            Otherwise a badge shows on the Activity bar.
          </span>
        </Label>
        <Switch
          id="auto-open-activity"
          checked={settings.autoOpenActivity}
          disabled={update.isPending}
          onCheckedChange={(checked) => update.mutate({ autoOpenActivity: checked })}
        />
      </div>
    </section>
  );
}
