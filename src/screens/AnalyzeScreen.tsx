import { useEffect, useRef, useState, type ReactNode } from "react";
import type { HiddenFolders, StartPlace, ScanError, ScanMeta, ScanNode, TrashJob } from "../types";
import * as api from "../api";
import { Breadcrumb, type Crumb } from "../components/Breadcrumb";
import { FolderIcon, ItemsIcon, RescanIcon, SpinnerIcon, TotalIcon, TrashIcon, TypesIcon, WarnIcon } from "../components/icons";
import { Treemap } from "../components/Treemap";
import { formatBytes } from "../format";
import type { Mode } from "../theme";
import { usePendingTrash } from "../usePendingTrash";
import { DetailPanel } from "./analyze/DetailPanel";
import { SimpleView } from "./analyze/SimpleView";
import { StartScreen } from "./analyze/StartScreen";

const SIMPLE_SCAN_PARAMS = { maxDepth: 40, includeHidden: true };

interface AnalyzeScreenProps {
  mode: Mode;
  scan: ScanMeta | null;
  startPlaces: StartPlace[] | null;
  /** Why the last scan could not start or stop. */
  error: string | null;
  reclaimTotalLabel: string;
  suggestCount: number;
  onStartScan: (rootPath: string, options: { maxDepth?: number; includeHidden?: boolean }) => Promise<ScanMeta | null>;
  onCancelScan: () => Promise<void>;
  onGoCleanup: () => void;
  onOpenTypes: () => void;
  trashEvent: TrashJob | null;
  askAiHint: ReactNode;
  hiddenFolders: ReactNode;
  hidden: HiddenFolders | null;
}

export function AnalyzeScreen({
  mode,
  scan,
  startPlaces,
  error,
  reclaimTotalLabel,
  suggestCount,
  onStartScan,
  onCancelScan,
  onGoCleanup,
  onOpenTypes,
  trashEvent,
  askAiHint,
  hiddenFolders,
  hidden
}: AnalyzeScreenProps) {
  const [rootPathInput, setRootPathInput] = useState(scan?.rootPath ?? "");
  const [depth, setDepth] = useState(20);
  const [includeHidden, setIncludeHidden] = useState(true);
  const [starting, setStarting] = useState(false);
  const [picking, setPicking] = useState(false);

  const browseForFolder = async () => {
    setPicking(true);
    try {
      const picked = await api.pickFolder("Choose a folder to scan");
      if (picked) setRootPathInput(picked);
    } finally {
      setPicking(false);
    }
  };

  const [stack, setStack] = useState<Crumb[]>(scan ? [{ name: scan.rootPath, path: scan.rootPath }] : []);
  const [children, setChildren] = useState<ScanNode[]>([]);
  const [node, setNode] = useState<ScanNode | null>(null);
  const [errors, setErrors] = useState<ScanError[]>([]);
  const [folderLoading, setFolderLoading] = useState(false);
  const [reloadTick, setReloadTick] = useState(0);
  const pendingTrash = usePendingTrash(scan?.id, trashEvent, () => setReloadTick((tick) => tick + 1));
  const treemapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!scan) {
      setStack([]);
      return;
    }
    setStack((current) => (current.length ? current : [{ name: scan.rootPath, path: scan.rootPath }]));
  }, [scan?.id]);

  const currentPath = stack.length ? stack[stack.length - 1]?.path : null;

  useEffect(() => {
    if (!scan || !currentPath) return;
    let cancelled = false;
    // Only signal loading when the *folder* changed — periodic progress
    // refetches during a running scan shouldn't flash the indicator.
    setFolderLoading((current) => current || currentPath !== node?.path);
    const timer = setTimeout(() => {
      api
        .getFolder(scan.id, currentPath)
        .then((payload) => {
          if (cancelled) return;
          setNode(payload.node);
          setChildren(payload.children);
          setErrors(payload.errors);
          pendingTrash.forgetApplied();
        })
        .catch((error: Error) => {
          if (!cancelled) console.error("Folder load failed:", error.message);
        })
        .finally(() => {
          if (!cancelled) setFolderLoading(false);
        });
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [scan?.id, scan?.status, scan?.progress.entriesScanned, currentPath, reloadTick]);

  const drill = (child: ScanNode) => {
    if (child.kind !== "directory") return;
    setStack((current) => [...current, { name: child.name, path: child.path }]);
  };

  const goToCrumb = (index: number) => setStack((current) => current.slice(0, index + 1));

  const advanced = mode === "advanced";

  const startScan = async (folder: string) => {
    setStarting(true);
    try {
      // Simple mode always scans everything (full depth, hidden included);
      // Advanced exposes the manual depth stepper + hidden toggle.
      const params = advanced ? { maxDepth: depth, includeHidden } : SIMPLE_SCAN_PARAMS;
      await onStartScan(folder, params);
    } finally {
      setStarting(false);
    }
  };

  const isScanning = scan?.status === "running";
  // Another folder typed or picked: the button starts a new scan, not a rescan.
  const isNewTarget = Boolean(scan) && rootPathInput.trim() !== scan?.rootPath;

  // Stop is acknowledged at once; the scan reports "cancelled" a moment later
  // over the socket. Without this the button looked dead in between.
  const [stopping, setStopping] = useState(false);
  useEffect(() => {
    if (!isScanning) setStopping(false);
  }, [isScanning]);
  const handleStop = async () => {
    setStopping(true);
    try {
      await onCancelScan();
    } catch {
      setStopping(false);
    }
  };
  const stopButton = (
    <button type="button" className="btn-secondary" disabled={stopping} onClick={() => void handleStop()}>
      {stopping ? "Stopping…" : "Stop"}
    </button>
  );

  const { toast } = pendingTrash;
  const { node: shownNode, children: shownChildren } = pendingTrash.applyTo(node, children);
  const totalLabel = formatBytes(Math.max(0, (scan?.progress.bytesScanned || 0) - pendingTrash.bytesStillInTotal));
  const largest = shownChildren.find((item) => item.kind === "directory") || shownChildren[0] || null;

  if (!scan) {
    return (
      <StartScreen places={startPlaces} starting={starting} error={error} onStart={(folder) => void startScan(folder)} hiddenFolders={hiddenFolders} />
    );
  }

  return (
    <div className="analyze-screen">
      <div className="scan-bar">
        <div className="scan-bar-field">
          <div className="field-label">Folder</div>
          <div className="path-input path-input-with-browse">
            <FolderIcon />
            <input
              className="mono"
              value={rootPathInput}
              onChange={(event) => setRootPathInput(event.target.value)}
              disabled={isScanning}
            />
            <button type="button" className="browse-btn" disabled={picking || isScanning} onClick={browseForFolder}>
              Browse…
            </button>
          </div>
        </div>
        {advanced ? (
          <div>
            <div className="field-label">Depth</div>
            <div className="depth-stepper">
              <span className="mono">{depth}</span>
              <div className="depth-stepper-buttons">
                <button type="button" onClick={() => setDepth((value) => Math.min(64, value + 1))}>
                  ▲
                </button>
                <button type="button" onClick={() => setDepth((value) => Math.max(1, value - 1))}>
                  ▼
                </button>
              </div>
            </div>
          </div>
        ) : null}
        {advanced ? (
          <label className="hidden-toggle">
            <span className={`switch ${includeHidden ? "on" : ""}`} onClick={() => setIncludeHidden((value) => !value)}>
              <span className="switch-knob" />
            </span>
            <span>Hidden files</span>
          </label>
        ) : null}
        <button type="button" className="btn-primary" disabled={starting || isScanning} onClick={() => void startScan(rootPathInput)}>
          <RescanIcon /> {isNewTarget ? "Scan" : "Rescan"}
        </button>
        {advanced && isScanning ? stopButton : null}
      </div>

      {error ? <div className="scan-error">{error}</div> : null}

      {isScanning ? (
        <div className="scan-progress-bar">
          <div className="scan-progress-row">
            <SpinnerIcon />
            <span style={{ fontSize: 13, fontWeight: 600 }}>{stopping ? "Stopping" : "Scanning"}</span>
            <span className="mono" style={{ fontSize: 12.5, color: "var(--fg-3)" }}>
              {scan.rootPath} · {scan.progress.entriesScanned.toLocaleString()} files · {totalLabel}
            </span>
            <div style={{ flex: 1 }} />
            {stopButton}
          </div>
          <div className="progress-track">
            <div className="progress-fill-indeterminate" />
          </div>
        </div>
      ) : (
        <div className="status-bar">
          <span className="pill pill-accent">
            <TotalIcon /> {totalLabel} total
          </span>
          {pendingTrash.movedBytes > 0 ? (
            <span className="pill pill-ok" title="Moved to Trash from this scan. Empty Trash to free the space on disk.">
              <TrashIcon /> −{formatBytes(pendingTrash.movedBytes)} moved to Trash
            </span>
          ) : null}
          {largest ? (
            <span className="pill pill-muted">
              Largest · <b style={{ marginLeft: 5, color: "var(--fg)" }}>{largest.name}</b>
              <span style={{ marginLeft: 5, color: "var(--fg-3)" }}>{formatBytes(largest.size)}</span>
            </span>
          ) : null}
          <div style={{ flex: 1 }} />
          {advanced ? (
            <div style={{ display: "flex", alignItems: "center", gap: 14, marginRight: 2 }}>
              <span className="stat-inline" title={`${scan.progress.entriesScanned.toLocaleString()} items scanned`}>
                <ItemsIcon /> {scan.progress.entriesScanned.toLocaleString()}
              </span>
              {scan.progress.errors > 0 ? (
                <span className="stat-inline stat-warn" title={`${scan.progress.errors} items skipped (permissions)`}>
                  <WarnIcon /> {scan.progress.errors}
                </span>
              ) : null}
            </div>
          ) : null}
          <button type="button" className="btn-tinted" onClick={onOpenTypes}>
            <TypesIcon /> Break down by file type
          </button>
        </div>
      )}

      {advanced ? (
        <div className={`analyze-advanced-body ${folderLoading ? "folder-loading" : ""}`}>
          <div className="treemap-column">
            <Breadcrumb stack={stack} onGoTo={goToCrumb} />
            <div className="treemap-frame">
              <div className="treemap-frame-inner">
                <Treemap nodes={shownChildren} refEl={treemapRef} onSelect={drill} emptyText="No scan loaded" />
              </div>
            </div>
          </div>

          <DetailPanel
            scanId={scan.id}
            node={shownNode}
            folderItems={shownChildren}
            errors={errors}
            totalErrors={scan.progress.errors || 0}
            reclaimTotalLabel={reclaimTotalLabel}
            suggestCount={suggestCount}
            onDrill={drill}
            onTrash={pendingTrash.trash}
            onGoCleanup={onGoCleanup}
            askAiHint={askAiHint}
            hiddenFolders={hiddenFolders}
            hidden={hidden}
          />
        </div>
      ) : (
        <SimpleView
          scanId={scan.id}
          node={shownNode}
          folderItems={shownChildren}
          reclaimTotalLabel={reclaimTotalLabel}
          suggestCount={suggestCount}
          onGoCleanup={onGoCleanup}
          stack={stack}
          folderLoading={folderLoading}
          onDrill={drill}
          onTrash={pendingTrash.trash}
          onGoToCrumb={goToCrumb}
          askAiHint={askAiHint}
          hiddenFolders={hiddenFolders}
          hidden={hidden}
        />
      )}

      {toast ? (
        <div className="trash-toast">
          <TrashIcon />
          {toast.committed ? (
            <span className="trash-toast-text">
              <b>{toast.name}</b> is in Trash · empty it to free the space
            </span>
          ) : (
            <>
              <span className="trash-toast-text">
                Moved <b>{toast.name}</b> to Trash · {formatBytes(toast.size)}
              </span>
              <button type="button" className="trash-toast-undo" onClick={pendingTrash.undo}>
                Undo
              </button>
            </>
          )}
        </div>
      ) : null}
    </div>
  );
}
