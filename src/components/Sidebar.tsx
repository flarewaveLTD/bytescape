import type { CSSProperties } from "react";
import { formatBytes } from "../format";
import { AskAiIcon, AnalyzeIcon, ChevronLeftIcon, ChevronRightIcon, ClockIcon, LogsIcon, SparklesIcon } from "./icons";

export type Screen = "analyze" | "cleanup" | "scans" | "logs" | "ask-ai";

const NAV: Array<{ screen: Screen; label: string; Icon: typeof AnalyzeIcon }> = [
  { screen: "analyze", label: "Analyze", Icon: AnalyzeIcon },
  { screen: "cleanup", label: "Cleanup", Icon: SparklesIcon },
  { screen: "scans", label: "Scans", Icon: ClockIcon },
  { screen: "logs", label: "Logs", Icon: LogsIcon },
  { screen: "ask-ai", label: "Ask AI", Icon: AskAiIcon }
];

interface SidebarProps {
  collapsed: boolean;
  onToggleCollapsed: () => void;
  screen: Screen;
  onSetScreen: (screen: Screen) => void;
  reclaimTotalLabel: string | null;
  diskUsage: { used: number } | null;
}

function navStyle(active: boolean, collapsed: boolean): CSSProperties {
  return {
    display: "flex",
    alignItems: "center",
    gap: collapsed ? 0 : 11,
    height: 38,
    padding: collapsed ? 0 : "0 12px",
    justifyContent: collapsed ? "center" : "flex-start",
    borderRadius: 10,
    border: "none",
    cursor: "pointer",
    width: "100%",
    textAlign: "left",
    fontSize: 13.5,
    fontWeight: active ? 600 : 500,
    background: active ? "var(--nav-active)" : "transparent",
    color: active ? "var(--fg)" : "var(--fg-2)"
  };
}

export function Sidebar({ collapsed, onToggleCollapsed, screen, onSetScreen, reclaimTotalLabel, diskUsage }: SidebarProps) {
  return (
    <div className="sidebar" style={{ flex: `0 0 ${collapsed ? 66 : 224}px`, width: collapsed ? 66 : 224, padding: collapsed ? "16px 10px" : "16px 12px" }}>
      <div className="sidebar-brand-row" style={{ padding: collapsed ? "6px 0 16px" : "6px 8px 16px", justifyContent: collapsed ? "center" : "flex-start" }}>
        <div className="sidebar-brand-icon">
          <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2}>
            <rect x={3} y={3} width={8} height={18} rx={1.6} />
            <rect x={13} y={3} width={8} height={8} rx={1.6} />
            <rect x={13} y={13} width={8} height={8} rx={1.6} />
          </svg>
        </div>
        {!collapsed ? (
          <div style={{ minWidth: 0 }}>
            <div style={{ fontSize: 13.5, fontWeight: 700, color: "var(--fg)", lineHeight: 1.1 }}>Bytescape</div>
            <div style={{ fontSize: 11, color: "var(--fg-3)", lineHeight: 1.3 }}>Disk space map</div>
          </div>
        ) : null}
      </div>

      {NAV.map(({ screen: target, label, Icon }) => (
        <button key={target} type="button" className="nav-item" style={navStyle(screen === target, collapsed)} title={label} onClick={() => onSetScreen(target)}>
          <Icon />
          {collapsed ? null : <span style={{ flex: 1 }}>{label}</span>}
          {!collapsed && target === "cleanup" && reclaimTotalLabel ? <span className="pill pill-ok">{reclaimTotalLabel}</span> : null}
        </button>
      ))}

      <div style={{ flex: 1 }} />

      {!collapsed && diskUsage ? (
        <div className="sidebar-disk-card">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 8 }}>
            <span style={{ fontSize: 11.5, fontWeight: 600, color: "var(--fg-2)" }}>Scanned</span>
          </div>
          <div style={{ height: 7, borderRadius: 6, background: "var(--inset)", overflow: "hidden" }}>
            <div style={{ width: "100%", height: "100%", background: "var(--accent)" }} />
          </div>
          <div style={{ marginTop: 8, fontSize: 11, color: "var(--fg-3)" }}>{formatBytes(diskUsage.used)} scanned</div>
        </div>
      ) : null}

      <button
        type="button"
        className="nav-item sidebar-toggle"
        style={{ display: "flex", alignItems: "center", gap: collapsed ? 0 : 11, justifyContent: collapsed ? "center" : "flex-start", height: 38, padding: collapsed ? 0 : "0 12px", marginTop: 4, borderRadius: 10, border: "none", cursor: "pointer", width: "100%", fontSize: 13, fontWeight: 500, background: "transparent", color: "var(--fg-3)" }}
        title="Toggle sidebar"
        onClick={onToggleCollapsed}
      >
        <span style={{ width: 16, height: 16, display: "inline-flex", flex: "0 0 auto" }}>
          {collapsed ? <ChevronRightIcon /> : <ChevronLeftIcon />}
        </span>
        {!collapsed ? <span>Collapse</span> : null}
      </button>
    </div>
  );
}
