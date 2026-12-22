import { useState } from "react";
import { datesTooltip } from "../../components/FileDatesLine";
import { FileIcon, TrashIcon } from "../../components/icons";
import { formatBytes, formatDate, timeAgo } from "../../format";
import type { CleanupSuggestion } from "../../types";
import { useFileDates } from "../../useFileDates";
import { Checkbox, NothingHere, Toolbar, Working, type Selection } from "./parts";

interface SuggestedTabProps {
  scanId: string | undefined;
  /** null while the scan is being looked through. */
  suggestions: CleanupSuggestion[] | null;
  onTrash: (selection: Selection) => void;
}

function toSelection(items: CleanupSuggestion[]): Selection {
  return {
    paths: items.flatMap((item) => item.paths),
    count: items.length,
    size: items.reduce((sum, item) => sum + item.size, 0)
  };
}

export function SuggestedTab({ scanId, suggestions: found, onTrash }: SuggestedTabProps) {
  const suggestions = found ?? [];
  const [picked, setPicked] = useState<Set<string> | null>(null);
  // Until the user picks, what can be made again is selected.
  const selectedIds = picked ?? new Set(suggestions.filter((item) => item.safe).map((item) => item.id));
  const selected = suggestions.filter((item) => selectedIds.has(item.id));
  const selection = toSelection(selected);
  const allSelected = suggestions.length > 0 && selected.length === suggestions.length;
  // A suggestion covering many files (old logs) has no single date.
  const dates = useFileDates(scanId, suggestions.filter((item) => item.paths.length === 1).map((item) => item.path));

  const toggle = (id: string) => {
    const next = new Set(selectedIds);
    if (!next.delete(id)) next.add(id);
    setPicked(next);
  };

  if (!found) return <Working text="Looking for what can go…" />;
  if (!suggestions.length) return <NothingHere title="All cleaned up" text="No more suggestions for this folder." />;
  return (
    <>
      <Toolbar
        allLabel="Select all"
        allSelected={allSelected}
        onToggleAll={() => setPicked(new Set(allSelected ? [] : suggestions.map((item) => item.id)))}
        count={selection.count}
        size={selection.size}
        onTrash={() => onTrash(selection)}
      />
      <div className="cleanup-list">
        {suggestions.map((item) => {
          const isSelected = selectedIds.has(item.id);
          const itemDates = dates.get(item.path);
          return (
            <div key={item.id} className={`cleanup-row ${isSelected ? "selected" : ""}`}>
              <button type="button" className="row-checkbox-btn" aria-label={`Select ${item.name}`} onClick={() => toggle(item.id)}>
                <Checkbox checked={isSelected} />
              </button>
              <div className="cleanup-row-icon">
                <FileIcon />
              </div>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className="cleanup-row-name">{item.name}</div>
                <div style={{ display: "flex", alignItems: "center", gap: 9, marginTop: 4 }}>
                  <span className="mono cleanup-row-path">{item.path}</span>
                  <span className="reason-tag">{item.reason}</span>
                </div>
              </div>
              <div className="cleanup-row-dates" title={datesTooltip(itemDates)}>
                {itemDates?.createdAt ? <div>Created {formatDate(itemDates.createdAt)}</div> : null}
                {itemDates?.lastReadAt ? <div>Last read {timeAgo(itemDates.lastReadAt)}</div> : null}
              </div>
              <div className="mono cleanup-row-size">{formatBytes(item.size)}</div>
              <button type="button" className="row-trash-btn" title="Move to Trash" onClick={() => onTrash(toSelection([item]))}>
                <TrashIcon />
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}
