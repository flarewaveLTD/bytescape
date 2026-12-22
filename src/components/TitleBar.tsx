import type { CSSProperties } from "react";
import type { Mode, Theme } from "../theme";
import { MoonIcon, SunIcon } from "./icons";

interface TitleBarProps {
  mode: Mode;
  onSetMode: (mode: Mode) => void;
  theme: Theme;
  onToggleTheme: () => void;
}

function segButtonStyle(active: boolean): CSSProperties {
  return {
    padding: "0 13px",
    height: 26,
    border: "none",
    cursor: "pointer",
    fontSize: 12,
    fontWeight: 600,
    background: active ? "var(--accent)" : "transparent",
    color: active ? "var(--accent-fg)" : "var(--fg-2)"
  };
}

export function TitleBar({ mode, onSetMode, theme, onToggleTheme }: TitleBarProps) {
  return (
    <div className="title-bar" data-tauri-drag-region>
      <div className="title-bar-name" data-tauri-drag-region>Bytescape</div>
      <div className="segmented">
        <button type="button" style={segButtonStyle(mode === "simple")} onClick={() => onSetMode("simple")}>
          Simple
        </button>
        <button type="button" style={segButtonStyle(mode === "advanced")} onClick={() => onSetMode("advanced")}>
          Advanced
        </button>
      </div>
      <button type="button" className="btn-ghost theme-toggle" onClick={onToggleTheme}>
        <span style={{ width: 15, height: 15, display: "inline-flex" }}>{theme === "dark" ? <SunIcon /> : <MoonIcon />}</span>
        {theme === "dark" ? "Light" : "Dark"}
      </button>
    </div>
  );
}
