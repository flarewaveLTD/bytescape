import { useEffect, useMemo, useState, type ReactNode } from "react";
import * as api from "../api";
import { CheckIcon, SearchIcon, SparkIcon } from "../components/icons";
import { formatBytes } from "../format";
import type { CleanupSuggestion, DuplicateSet, ScanMeta, TrashJob } from "../types";
import { DuplicatesTab } from "./cleanup/DuplicatesTab";
import { shownSets, totalSize } from "./cleanup/duplicates";
import { NothingHere, type Selection } from "./cleanup/parts";
import { SuggestedTab } from "./cleanup/SuggestedTab";

interface CleanupScreenProps {
  scan: ScanMeta | null;
  /** null while the scan is being looked through. */
  suggestions: CleanupSuggestion[] | null;
  /** null while files are being compared. */
  duplicates: DuplicateSet[] | null;
  /** Paths on their way to Trash, or there. */
  trashed: ReadonlySet<string>;
  onHide: (paths: string[]) => void;
  onUnhide: (paths: string[]) => void;
  trashEvent: TrashJob | null;
  askAiHint: ReactNode;
}

interface PendingTrash extends Selection {
  jobId: string;
  firesAt: number;
  committed: boolean;
}

type Tab = "suggested" | "duplicates";

const ABOUT: Record<Tab, string> = {
  suggested: "What can be made again and was not used for a month is selected; the rest is for you to review. Nothing is gone until you empty Trash.",
  duplicates: "Files with exactly the same contents, whatever they are called. One of each always stays."
};

export function CleanupScreen({ scan, suggestions, duplicates, trashed, onHide, onUnhide, trashEvent, askAiHint }: CleanupScreenProps) {
  const [tab, setTab] = useState<Tab>("suggested");
  const [pending, setPending] = useState<PendingTrash | null>(null);
  /** For each set, the file the user chose to keep. */
  const [chosen, setChosen] = useState<ReadonlyMap<string, string>>(new Map());

  useEffect(() => {
    if (!pending) return;
    // The items are already hidden: clear the banner a few seconds after they
    // moved (the fallback covers a missed update).
    const delay = pending.committed ? 4000 : Math.max(0, pending.firesAt - Date.now()) + 10000;
    const timer = setTimeout(() => setPending(null), delay);
    return () => clearTimeout(timer);
  }, [pending]);

  useEffect(() => {
    if (!trashEvent || trashEvent.id !== pending?.jobId) return;
    if (trashEvent.status === "committed") setPending({ ...pending, committed: true });
    if (trashEvent.status === "failed") {
      onUnhide(pending.paths);
      setPending(null);
    }
  }, [trashEvent]);

  const trash = async (selection: Selection) => {
    if (!scan) return;
    onHide(selection.paths);
    try {
      const job = await api.trashPaths(scan.id, selection.paths);
      setPending({ ...selection, jobId: job.id, firesAt: job.firesAt, committed: false });
    } catch {
      onUnhide(selection.paths);
    }
  };

  const undo = async () => {
    if (!pending) return;
    const isUndone = await api.undoTrash(pending.jobId).catch(() => true);
    if (!isUndone) return; // too late: the banner stays
    onUnhide(pending.paths);
    setPending(null);
  };

  const sets = useMemo(() => duplicates && shownSets(duplicates, trashed, chosen), [duplicates, trashed, chosen]);
  const sizes: Record<Tab, number | null> = {
    suggested: suggestions && suggestions.reduce((sum, item) => sum + item.size, 0),
    duplicates: sets && sets.reduce((sum, set) => sum + totalSize(set.copies), 0)
  };
  const tabButton = (name: Tab, label: string) => (
    <button type="button" role="tab" aria-selected={tab === name} className={`cleanup-tab ${tab === name ? "active" : ""}`} onClick={() => setTab(name)}>
      {label} <span>{sizes[name] === null ? "…" : formatBytes(sizes[name])}</span>
    </button>
  );

  return (
    <div className="cleanup-screen">
      <div className="cleanup-header">
        <div>
          <div className="cleanup-header-title-row">
            <div className="cleanup-header-icon">
              <SparkIcon />
            </div>
            <div className="cleanup-header-title">Cleanup</div>
          </div>
          <div className="cleanup-header-sub">{ABOUT[tab]}</div>
        </div>
        {scan ? (
          <div style={{ textAlign: "right", flex: "0 0 auto" }}>
            <div style={{ fontSize: 11, color: "var(--fg-3)" }}>You get back up to</div>
            <div style={{ fontSize: 26, fontWeight: 700, color: "var(--ok)" }}>{sizes[tab] === null ? "…" : formatBytes(sizes[tab])}</div>
          </div>
        ) : null}
      </div>

      {scan ? (
        <div className="cleanup-tabs" role="tablist">
          {tabButton("suggested", "Suggested")}
          {tabButton("duplicates", "Duplicates")}
        </div>
      ) : null}

      {pending ? (
        <div className="trashed-banner">
          <CheckIcon size={17} />
          <span style={{ flex: 1, fontSize: 13, fontWeight: 600 }}>
            {pending.committed
              ? `In Trash · empty it to free ${formatBytes(pending.size)}`
              : `Moved ${pending.count} item${pending.count === 1 ? "" : "s"} to Trash · ${formatBytes(pending.size)}`}
          </span>
          {pending.committed ? null : (
            <button type="button" className="undo-btn" onClick={() => void undo()}>
              Undo
            </button>
          )}
        </div>
      ) : null}

      {askAiHint}

      {!scan ? (
        <NothingHere icon={<SearchIcon size={26} />} title="No scan yet" text="Scan a folder in Analyze first. Then you see here what can go." />
      ) : tab === "suggested" ? (
        <SuggestedTab scanId={scan.id} suggestions={suggestions} onTrash={(selection) => void trash(selection)} />
      ) : (
        <DuplicatesTab
          scanId={scan.id}
          sets={sets}
          onKeep={(id, path) => setChosen((current) => new Map(current).set(id, path))}
          onTrash={(selection) => void trash(selection)}
        />
      )}
    </div>
  );
}
