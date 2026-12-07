import { StyleProvider } from "@ant-design/cssinjs";
import { ConfigProvider } from "antd";
import { type ReactNode, useEffect, useState } from "react";
import { buildAntdTheme } from "./antd-theme";
import { ThemeProvider, useTheme } from "./theme-provider";

/**
 * Keeps shadcn (Tailwind `dark`), Blueprint (`bp6-dark`) and antd (ConfigProvider algorithm)
 * on the same theme. antd styles go into the `antd` cascade layer declared in globals.css
 * (`<StyleProvider layer>`, the antd-documented Tailwind integration).
 */
function AntdThemeSync({ children }: { children: ReactNode }) {
  const { resolvedTheme } = useTheme();
  const [themeConfig, setThemeConfig] = useState(() => buildAntdTheme(resolvedTheme));

  // Passive effect: runs after ThemeProvider's layout effect has switched the root classes,
  // so the CSS variables read here belong to the new theme.
  useEffect(() => {
    setThemeConfig(buildAntdTheme(resolvedTheme));
  }, [resolvedTheme]);

  return (
    <StyleProvider layer>
      <ConfigProvider theme={themeConfig} componentSize="small">
        {children}
      </ConfigProvider>
    </StyleProvider>
  );
}

export function ThemeBridge({ children }: { children: ReactNode }) {
  return (
    <ThemeProvider>
      <AntdThemeSync>{children}</AntdThemeSync>
    </ThemeProvider>
  );
}
