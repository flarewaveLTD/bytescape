import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CleanupSuggestion, DuplicateSet, HiddenFolders as HiddenFoldersOfScan, LogEntry, ScanMeta, StartPlace, StorageSettings, TrashJob, TrashRequest } from "./types";
import * as api from "./api";
import { applyTheme, loadStoredTheme, storeTheme, systemTheme, type Mode, type Theme, loadShowAiHint, storeHideAiHint } from "./theme";
import { formatBytes } from "./format";
import { TitleBar } from "./components/TitleBar";
import { Sidebar, type Screen } from "./components/Sidebar";
import { AnalyzeScreen } from "./screens/AnalyzeScreen";
import { CleanupScreen } from "./screens/CleanupScreen";
import { ScansScreen } from "./screens/ScansScreen";
import { LogsScreen } from "./screens/LogsScreen";
import { AskAiScreen } from "./screens/AskAiScreen";
import { FilesByTypeModal } from "./FilesByTypeModal";
import { LoadingSheet } from "./components/LoadingSheet";
import { HiddenFolders } from "./components/HiddenFolders";
import { AgentTrashDialog } from "./components/AgentTrashDialog";
import { AskAiHint } from "./components/AskAiHint";
import { usePaths } from "./usePaths";
import { StorageDialog, type StoragePrompt } from "./components/StorageDialog";

/** Newest first. News can come in the wrong order: a scan that has ended stays so. */
function withScan(scans: ScanMeta[], scan: ScanMeta): ScanMeta[] {
  const known = scans.find((item) => item.id === scan.id);
  if (known?.finishedAt && !scan.finishedAt) return scans;
  return [scan, ...scans.filter((item) => item !== known)].sort((a, b) => b.startedAt - a.startedAt);
}

export function App() {
  const [theme, setTheme] = useState<Theme>(() => loadStoredTheme() ?? systemTheme());
  // Not remembered: everyone starts in the view that needs no explaining.
  const [mode, setMode] = useState<Mode>("simple");
  const [sbCollapsed, setSbCollapsed] = useState(false);
  const [screen, setScreen] = useState<Screen>("analyze");
  const [showTypes, setShowTypes] = useState(false);

  /** null until the disks have answered: a sleeping one takes seconds. */
  const [startPlaces, setStartPlaces] = useState<StartPlace[] | null>(null);
  const [scans, setScans] = useState<ScanMeta[]>([]);
  /** The scan from last time is still being opened: a big one takes a moment. */
  const [isOpening, setIsOpening] = useState(true);
  const [chosenScanId, setChosenScanId] = useState<string | null>(null);
  const currentScan = scans.find((scan) => scan.id === chosenScanId) ?? scans[0] ?? null;
  const [logs, setLogs] = useState<LogEntry[]>([]);
  // Shown on the Analyze screen until the next scan starts.
  const [error, setError] = useState<string | null>(null);

  /** null while the scan is being looked through. */
  const [suggestions, setSuggestions] = useState<CleanupSuggestion[] | null>(null);
  const [duplicates, setDuplicates] = useState<DuplicateSet[] | null>(null);
  /** Sent to Trash from the Cleanup screen since the scan was looked through. */
  const trashed = usePaths();
  // Latest Trash job update from the server, for the screens that started one.
  const [trashEvent, setTrashEvent] = useState<TrashJob | null>(null);
  /** What an AI app wants to delete, until the user answers. */
  const [trashRequest, setTrashRequest] = useState<TrashRequest | null>(null);
  /** How often that was a yes: then what was found for cleanup is out of date. */
  const [agentTrashCount, setAgentTrashCount] = useState(0);

  const [storage, setStorage] = useState<StorageSettings | null>(null);
  const [storagePrompt, setStoragePrompt] = useState<StoragePrompt | null>(null);
  // Scan to start again once the user has picked a roomier location.
  const pendingScanRef = useRef<{ rootPath: string; options: { maxDepth?: number; includeHidden?: boolean } } | null>(null);
  const promptedForScanRef = useRef<string | null>(null);

  useEffect(() => applyTheme(theme), [theme]);

  const toggleTheme = useCallback(() => {
    setTheme((current) => {
      const next: Theme = current === "dark" ? "light" : "dark";
      storeTheme(next);
      api.setTheme(next).catch(() => {});
      return next;
    });
  }, []);

  useEffect(() => {
    api
      .getStartPlaces()
      .then(setStartPlaces)
      .catch((error: Error) => {
        setStartPlaces([]);
        setError(error.message);
      });
    api
      .listScans()
      .then(setScans)
      .catch((error: Error) => setError(error.message))
      .finally(() => setIsOpening(false));
    api.getStorage().then(setStorage).catch(() => {});
  }, []);

  // Disk use of saved scans changes when one finishes or is deleted (also by
  // the retention sweep), not on every progress tick.
  const settledScansKey = scans.map((scan) => `${scan.id}:${scan.status}`).join(",");
  useEffect(() => {
    api.getStorage().then(setStorage).catch(() => {});
  }, [settledScansKey]);

  // A scan that stopped because its storage drive filled up: ask where to
  // save scan data instead (once per scan).
  useEffect(() => {
    if (!currentScan || !currentScan.outOfSpace) return;
    if (promptedForScanRef.current === currentScan.id) return;
    promptedForScanRef.current = currentScan.id;
    pendingScanRef.current = {
      rootPath: currentScan.rootPath,
      options: { maxDepth: currentScan.maxDepth, includeHidden: currentScan.includeHidden }
    };
    api
      .getStorage()
      .then((settings) => {
        setStorage(settings);
        setStoragePrompt({ reason: "stopped", storagePath: settings.scanRoot, freeBytes: settings.freeBytes });
      })
      .catch(() => setStoragePrompt({ reason: "stopped", storagePath: storage?.scanRoot || "" }));
  }, [currentScan?.id, currentScan?.outOfSpace]);

  // Once a scan has ended, look through it. Duplicates come later: finding them
  // means reading files.
  const settledScanId = currentScan && currentScan.status !== "running" ? currentScan.id : null;
  useEffect(() => {
    setSuggestions(null);
    setDuplicates(null);
    trashed.clear();
    if (!settledScanId) return;
    let isCurrent = true;
    const unlessOutdated =
      <T,>(set: (found: T) => void) =>
      (found: T) => {
        if (isCurrent) set(found);
      };
    api
      .getCleanupSuggestions(settledScanId)
      .catch(() => [])
      .then(unlessOutdated(setSuggestions));
    api
      .getDuplicates(settledScanId)
      .catch(() => [])
      .then(unlessOutdated(setDuplicates));
    return () => {
      isCurrent = false;
    };
  }, [settledScanId, agentTrashCount, trashed.clear]);

  useEffect(() => {
    return api.onEvent((event) => {
      if (event.type === "scan-update") {
        setScans((items) => withScan(items, event.scan));
      } else if (event.type === "scan-deleted") {
        setScans((items) => items.filter((item) => item.id !== event.scanId));
      } else if (event.type === "trash-update") {
        setTrashEvent(event.job);
      } else if (event.type === "trash-asked") {
        setTrashRequest(event.request);
      } else if (event.type === "trash-answered") {
        setTrashRequest((request) => (request?.id === event.id ? null : request));
        if (event.job) setAgentTrashCount((count) => count + 1);
        if (event.job?.error) setError(event.job.error);
      } else {
        setLogs((items) => [...items.slice(-799), event]);
      }
    });
  }, []);

  const startScan = useCallback(
    async (rootPath: string, options: { maxDepth?: number; includeHidden?: boolean } = {}) => {
      const trimmed = rootPath.trim() || "~";
      setError(null);
      setLogs([]);
      let scan: ScanMeta;
      try {
        scan = await api.startScan({
          folder: trimmed,
          maxDepth: options.maxDepth ?? 20,
          includeHidden: options.includeHidden ?? true
        });
      } catch (caught) {
        if (caught instanceof api.ApiError && caught.notEnoughSpace) {
          pendingScanRef.current = { rootPath: trimmed, options };
          setStoragePrompt({ reason: "start", ...caught.notEnoughSpace });
          return null;
        }
        setError((caught as Error).message);
        return null;
      }
      setChosenScanId(scan.id);
      setScans((items) => withScan(items, scan));
      return scan;
    },
    []
  );

  const storageChanged = useCallback(
    (settings: StorageSettings) => {
      setStorage(settings);
      setStoragePrompt(null);
      const pending = pendingScanRef.current;
      pendingScanRef.current = null;
      if (pending) void startScan(pending.rootPath, pending.options);
    },
    [startScan]
  );

  const openStorageSettings = useCallback(() => {
    pendingScanRef.current = null;
    setStoragePrompt({ reason: "manual", storagePath: storage?.scanRoot || "", freeBytes: storage?.freeBytes });
  }, [storage]);

  const cancelScan = useCallback(async () => {
    if (!currentScan || currentScan.status !== "running") return;
    try {
      await api.stopScan(currentScan.id);
    } catch (caught) {
      setError((caught as Error).message);
      throw caught;
    }
  }, [currentScan]);

  const deleteScans = useCallback(async (ids: string[]) => {
    const deleted = new Set<string>();
    for (const id of ids) {
      try {
        await api.deleteScan(id);
        deleted.add(id);
      } catch (caught) {
        setError((caught as Error).message);
      }
    }
    setScans((items) => items.filter((item) => !deleted.has(item.id)));
  }, []);

  const loadScan = useCallback((scan: ScanMeta) => {
    setScreen("analyze");
    setChosenScanId(scan.id);
  }, []);

  const diskUsage = useMemo(() => {
    if (!currentScan) return null;
    return { used: currentScan.progress.bytesScanned };
  }, [currentScan]);

  const visibleSuggestions = useMemo(
    () => suggestions && suggestions.filter((item) => !item.paths.some((path) => trashed.paths.has(path))),
    [suggestions, trashed.paths]
  );
  const reclaimTotal = useMemo(() => (visibleSuggestions ?? []).reduce((sum, item) => sum + item.size, 0), [visibleSuggestions]);
  const reclaimTotalLabel = formatBytes(reclaimTotal);

  // Asked again when the window comes back to the front: the settings may have changed.
  const [needsAccess, setNeedsAccess] = useState(false);
  useEffect(() => {
    const ask = () => void api.needsAccess().then(setNeedsAccess, () => {});
    ask();
    window.addEventListener("focus", ask);
    return () => window.removeEventListener("focus", ask);
  }, []);
  /** undefined until a finished scan tells. */
  const [hidden, setHidden] = useState<HiddenFoldersOfScan | null>();
  useEffect(() => {
    setHidden(undefined);
    if (settledScanId) void api.getHiddenFolders(settledScanId).then(setHidden, () => {});
  }, [settledScanId]);
  const hiddenFolders = hidden || (hidden === undefined && needsAccess) ? <HiddenFolders hidden={hidden ?? null} /> : null;

  const [showAiHint, setShowAiHint] = useState(loadShowAiHint);
  const hideAiHint = () => {
    storeHideAiHint();
    setShowAiHint(false);
  };
  // Not only for a finished scan: a whole disk takes a while, and a stopped scan has results too.
  const askAiHint =
    showAiHint && currentScan && currentScan.status !== "failed" ? <AskAiHint onOpen={() => setScreen("ask-ai")} onDismiss={hideAiHint} /> : null;

  return (
    <div className="app-shell">
      <TitleBar mode={mode} onSetMode={setMode} theme={theme} onToggleTheme={toggleTheme} />
      <div className="app-body">
        <Sidebar
          collapsed={sbCollapsed}
          onToggleCollapsed={() => setSbCollapsed((value) => !value)}
          screen={screen}
          onSetScreen={setScreen}
          reclaimTotalLabel={visibleSuggestions?.length ? reclaimTotalLabel : null}
          diskUsage={diskUsage}
        />
        <main className="app-main">
          {isOpening && (screen === "analyze" || screen === "cleanup") ? (
            <LoadingSheet />
          ) : screen === "analyze" ? (
            <AnalyzeScreen
              key={currentScan?.id || "empty"}
              mode={mode}
              scan={currentScan}
              startPlaces={startPlaces}
              error={error}
              reclaimTotalLabel={reclaimTotalLabel}
              suggestCount={visibleSuggestions?.length ?? 0}
              onStartScan={startScan}
              onCancelScan={cancelScan}
              onGoCleanup={() => setScreen("cleanup")}
              onOpenTypes={() => setShowTypes(true)}
              trashEvent={trashEvent}
              askAiHint={askAiHint}
              hiddenFolders={hiddenFolders}
              hidden={hidden ?? null}
            />
          ) : screen === "cleanup" ? (
            <CleanupScreen
              scan={currentScan}
              key={currentScan?.id || "empty"}
              suggestions={visibleSuggestions}
              duplicates={duplicates}
              trashed={trashed.paths}
              onHide={trashed.add}
              onUnhide={trashed.remove}
              trashEvent={trashEvent}
              askAiHint={askAiHint}
            />
          ) : screen === "scans" ? (
            <ScansScreen
              scans={scans}
              storage={storage}
              onOpen={loadScan}
              onDelete={deleteScans}
              onChangeStorage={openStorageSettings}
              onKeepScansChange={(value) => void api.setKeepScans(value).then(setStorage).catch(() => {})}
              onNewScan={() => setScreen("analyze")}
            />
          ) : screen === "logs" ? (
            <LogsScreen logs={logs} scan={currentScan} />
          ) : (
            <AskAiScreen />
          )}
        </main>
      </div>
      <FilesByTypeModal open={showTypes} scan={currentScan} onClose={() => setShowTypes(false)} />
      {storagePrompt ? (
        <StorageDialog
          prompt={storagePrompt}
          onClose={() => {
            pendingScanRef.current = null;
            setStoragePrompt(null);
          }}
          onChanged={storageChanged}
        />
      ) : null}
      {trashRequest ? <AgentTrashDialog key={trashRequest.id} request={trashRequest} /> : null}
    </div>
  );
}
