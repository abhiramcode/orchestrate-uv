import { DetailList } from "@/components/data/DetailList";
import { PageHeader } from "@/components/PageHeader";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { type Theme, useTheme } from "@/theme/theme-provider";

export default function SettingsPage() {
  const { theme, setTheme } = useTheme();

  return (
    <>
      <PageHeader title="Settings" description="Appearance, uv locations and diagnostics." />
      <div className="max-w-2xl space-y-8 p-6">
        <section className="space-y-3">
          <h2 className="font-medium text-sm">Appearance</h2>
          <DetailList
            items={[
              {
                key: "theme",
                label: "Theme",
                value: (
                  <Select value={theme} onValueChange={(v) => setTheme(v as Theme)}>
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
        <p className="text-muted-foreground text-xs">
          uv executable, locations and project scanning settings arrive in Phases 1, 4 and 5.
        </p>
      </div>
    </>
  );
}
