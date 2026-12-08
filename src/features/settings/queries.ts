import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { notify } from "@/components/feedback/notify";
import { useStartOp } from "@/features/activity/queries";
import { describeError } from "@/lib/errors";
import { ALL_UV_QUERIES, invalidateKeys } from "@/lib/invalidation";
import { type AppSettings, ipc, type SettingsPatch, type ThemePref, type UvConfigKey } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";
import { useTheme } from "@/theme/theme-provider";

/** Preview a user uv.toml change (diff, backup, env override). Writes nothing. */
export function usePreviewUvConfig() {
  return useMutation({
    mutationFn: ({ key, value }: { key: UvConfigKey; value: string }) =>
      ipc.previewUvConfigChange(key, value),
  });
}

/** Write a previewed uv.toml change. Everything uv reports may move with it. */
export function useSetUvConfig() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ key, value, base }: { key: UvConfigKey; value: string; base: string }) =>
      ipc.setUvConfigValue(key, value, base),
    onSuccess: () => void invalidateKeys(client, [...ALL_UV_QUERIES, queryKeys.cache]),
    onError: (error) => notify.error("Couldn't save uv.toml", describeError(error).summary),
  });
}

export const useCacheCleanPrevious = () =>
  useStartOp(ipc.cacheCleanPrevious, "Couldn't start clearing the old cache folder");

export function useSettings() {
  return useQuery({
    queryKey: queryKeys.settings,
    queryFn: ipc.getSettings,
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function useUpdateSettings() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (patch: SettingsPatch) => ipc.updateSettings(patch),
    onSuccess: (settings, patch) => {
      client.setQueryData<AppSettings>(queryKeys.settings, settings);
      // A different uv executable changes everything uv reports.
      if (patch.uvPathOverride !== undefined) void invalidateKeys(client, ALL_UV_QUERIES);
    },
  });
}

/**
 * settings.json is the source of truth for the theme; localStorage is only a first-paint cache
 * (no flash before the backend answers). Adopt the stored theme once at startup.
 */
export function useThemeSync() {
  const { theme, setTheme } = useTheme();
  const settings = useSettings();
  const synced = useRef(false);

  useEffect(() => {
    if (synced.current || !settings.data) return;
    synced.current = true;
    if (settings.data.theme !== theme) setTheme(settings.data.theme);
  }, [settings.data, theme, setTheme]);
}

/** Change the theme now and persist it in settings.json. */
export function useSetThemePersisted() {
  const { setTheme } = useTheme();
  const update = useUpdateSettings();
  return (next: ThemePref) => {
    setTheme(next);
    update.mutate({ theme: next });
  };
}

/** The debug report, fetched when the user asks to see it; refetched each time it is shown. */
export function useDiagnostics(enabled: boolean) {
  return useQuery({ queryKey: queryKeys.diagnostics, queryFn: ipc.getDiagnostics, enabled, staleTime: 0 });
}

export function useOpenLogFolder() {
  return useMutation({
    mutationFn: () => ipc.openLogFolder(),
    onError: (error) => notify.error("Couldn't open the logs folder", describeError(error).summary),
  });
}

/** Re-read PATH / UV_* changed since the app started, then refetch everything that depends on them. */
export function useReloadEnvironment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => ipc.reloadEnvironment(),
    onSuccess: () => {
      void queryClient.invalidateQueries();
      notify.success("Environment reloaded", "uv now runs with your current environment variables.");
    },
    onError: (error) => notify.error("Couldn't reload the environment", describeError(error).summary),
  });
}

/** This app's update check: only when the user asks (no background requests to GitHub). */
export function useAppUpdate(enabled: boolean) {
  return useQuery({
    queryKey: queryKeys.appUpdate,
    queryFn: ipc.checkAppUpdate,
    enabled,
    staleTime: 0,
    refetchOnWindowFocus: false,
    retry: false,
  });
}

export function useInstallAppUpdate() {
  return useMutation({
    mutationFn: () => ipc.installAppUpdate(),
    onError: (error) => notify.error("Couldn't install the update", describeError(error).summary),
  });
}
