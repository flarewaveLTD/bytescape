import type { ReactNode } from "react";
import { CheckIcon, TrashIcon } from "../../components/icons";
import { formatBytes } from "../../format";

export function Checkbox({ checked }: { checked: boolean }) {
  return <span className={`checkbox ${checked ? "on" : ""}`}>{checked ? <CheckIcon size={12} /> : null}</span>;
}

interface ToolbarProps {
  /** What the box that ticks everything says. */
  allLabel: string;
  allSelected: boolean;
  onToggleAll: () => void;
  count: number;
  size: number;
  onTrash: () => void;
}

export function Toolbar({ allLabel, allSelected, onToggleAll, count, size, onTrash }: ToolbarProps) {
  return (
    <div className="cleanup-toolbar">
      <button type="button" className="select-all-btn" onClick={onToggleAll}>
        <Checkbox checked={allSelected} />
        <span style={{ fontSize: 13, fontWeight: 600 }}>{allLabel}</span>
      </button>
      <span style={{ fontSize: 13, color: "var(--fg-2)" }}>
        {count} selected · {formatBytes(size)}
      </span>
      <div style={{ flex: 1 }} />
      <button type="button" className={`trash-selected-btn ${count ? "active" : ""}`} disabled={!count} onClick={onTrash}>
        <TrashIcon /> Move to Trash
      </button>
    </div>
  );
}

export function NothingHere({ title, text, icon = <CheckIcon size={28} /> }: { title: string; text: string; icon?: ReactNode }) {
  return (
    <div className="cleanup-all-clean">
      <div className="cleanup-all-clean-icon">
        {icon}
      </div>
      <div style={{ fontSize: 16, fontWeight: 700, color: "var(--fg)" }}>{title}</div>
      <div style={{ fontSize: 13, marginTop: 5 }}>{text}</div>
    </div>
  );
}

export function Working({ text }: { text: string }) {
  return (
    <div className="cleanup-all-clean">
      <span className="dv-spinner" />
      <div style={{ fontSize: 13, marginTop: 14 }}>{text}</div>
    </div>
  );
}

/** What is going to Trash together. */
export interface Selection {
  paths: string[];
  count: number;
  size: number;
}
