import { theme as antdTheme, type ThemeConfig } from "antd";
import type { ResolvedTheme } from "./theme-provider";

/**
 * antd theme derived from the CSS variables in globals.css (the single token source).
 * antd needs concrete sRGB colors to derive its palettes, so the live oklch values
 * are resolved to hex through a 1×1 canvas. Fallbacks are used when that isn't possible (tests).
 */
const FALLBACK: Record<ResolvedTheme, Record<string, string>> = {
  light: {
    primary: "#6e4fd8",
    background: "#ffffff",
    foreground: "#0a0a0a",
    border: "#e5e5e5",
    muted: "#f5f5f5",
    mutedForeground: "#737373",
    destructive: "#e7000b",
    success: "#1f9d55",
    warning: "#e0a100",
  },
  dark: {
    primary: "#9a82f0",
    background: "#141414",
    foreground: "#fafafa",
    border: "#2a2a2a",
    muted: "#262626",
    mutedForeground: "#a1a1a1",
    destructive: "#ff6467",
    success: "#3cc27a",
    warning: "#f0b429",
  },
};

let canvasCtx: CanvasRenderingContext2D | null | undefined;

function toHex(cssColor: string): string | null {
  if (!cssColor) return null;
  if (canvasCtx === undefined) {
    try {
      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      canvasCtx = canvas.getContext("2d", { willReadFrequently: true });
    } catch {
      canvasCtx = null;
    }
  }
  if (!canvasCtx) return null;
  canvasCtx.clearRect(0, 0, 1, 1);
  canvasCtx.fillStyle = "#000";
  canvasCtx.fillStyle = cssColor;
  canvasCtx.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0, a = 0] = canvasCtx.getImageData(0, 0, 1, 1).data;
  if (a === 0) return null;
  return `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function token(name: string, fallback: string): string {
  try {
    return toHex(cssVar(name)) ?? fallback;
  } catch {
    return fallback;
  }
}

export function buildAntdTheme(resolved: ResolvedTheme): ThemeConfig {
  const f = FALLBACK[resolved];
  const colors = {
    primary: token("--primary", f.primary as string),
    background: token("--background", f.background as string),
    foreground: token("--foreground", f.foreground as string),
    border: token("--border", f.border as string),
    muted: token("--muted", f.muted as string),
    mutedForeground: token("--muted-foreground", f.mutedForeground as string),
    destructive: token("--destructive", f.destructive as string),
    success: token("--success", f.success as string),
    warning: token("--warning", f.warning as string),
  };

  return {
    cssVar: { key: "uvd" },
    hashed: false,
    algorithm: [
      resolved === "dark" ? antdTheme.darkAlgorithm : antdTheme.defaultAlgorithm,
      antdTheme.compactAlgorithm,
    ],
    token: {
      colorPrimary: colors.primary,
      colorInfo: colors.primary,
      colorError: colors.destructive,
      colorSuccess: colors.success,
      colorWarning: colors.warning,
      colorBgBase: colors.background,
      colorTextBase: colors.foreground,
      colorBorder: colors.border,
      colorBorderSecondary: colors.border,
      colorTextDescription: colors.mutedForeground,
      borderRadius: 8,
      fontSize: 14,
      fontFamily: "var(--font-sans)",
      fontFamilyCode: "var(--font-mono)",
      controlHeight: 32,
      motionDurationMid: "0.15s",
    },
    components: {
      Table: {
        headerBg: colors.muted,
        headerColor: colors.mutedForeground,
        headerSplitColor: "transparent",
        rowHoverBg: colors.muted,
        borderColor: colors.border,
        cellFontSizeSM: 13,
        cellPaddingBlockSM: 6,
      },
      Descriptions: {
        labelColor: colors.mutedForeground,
        titleColor: colors.foreground,
      },
      Statistic: {
        contentFontSize: 22,
        titleFontSize: 12,
      },
    },
  };
}
