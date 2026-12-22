// Every call to the Rust side; see src-tauri/src/commands.rs.
import type { Theme } from "./theme";
import type { HiddenFolders } from "./types";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppEvent,
  CleanupSuggestion,
  DuplicateSet,
  FileDates,
  FileFilter,
  FileTypes,
  Files,
  Folder,
  KeepScans,
  ScanMeta,
  StartPlace,
  StorageSettings,
  TrashJob
} from "./types";

interface NotEnoughSpace {
  storagePath: string;
  freeBytes: number;
  requiredBytes: number;
}

export class ApiError extends Error {
  constructor(
    message: string,
    readonly notEnoughSpace: NotEnoughSpace | null
  ) {
    super(message);
  }
}

async function call<T>(command: string, input?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, input);
  } catch (failure) {
    if (typeof failure === "string") throw new ApiError(failure, null);
    const { message, notEnoughSpace } = failure as ApiError;
    throw new ApiError(message, notEnoughSpace);
  }
}

/** Calls `handle` for everything that happens, until the returned function is called. */
export function onEvent(handle: (event: AppEvent) => void): () => void {
  const listening = listen<AppEvent>("bytescape", ({ payload }) => handle(payload));
  return () => void listening.then((stop) => stop());
}

export const getStartPlaces = () => call<StartPlace[]>("start_places");

export const listScans = () => call<ScanMeta[]>("scans");

export const startScan = (input: { folder: string; maxDepth: number; includeHidden: boolean }) => call<ScanMeta>("start_scan", input);

/** The scan says "cancelled" a moment later, as an event. */
export const stopScan = (scanId: string) => call<void>("stop_scan", { scanId });

export const deleteScan = (scanId: string) => call<void>("delete_scan", { scanId });

export const getFolder = (scanId: string, path: string) => call<Folder>("folder", { scanId, path });

export const getCleanupSuggestions = (scanId: string) => call<CleanupSuggestion[]>("suggestions", { scanId });

/** Compares whole files, so it can take a while. */
export const getDuplicates = (scanId: string) => call<DuplicateSet[]>("duplicates", { scanId });

export const getFileTypes = (scanId: string, filter: FileFilter) => call<FileTypes>("file_types", { scanId, filter });

export const getFiles = (scanId: string, filter: FileFilter, offset: number, limit: number) =>
  call<Files>("files", { scanId, filter, offset, limit });

export const getFileDates = (scanId: string, paths: string[]) => call<FileDates[]>("file_dates", { scanId, paths });

/** Moves files to Trash after a moment in which `undoTrash` still works. */
export const trashPaths = (scanId: string, paths: string[]) => call<TrashJob>("trash", { scanId, paths });

/** Whether it was in time. */
export const undoTrash = (jobId: string) => call<boolean>("undo_trash", { jobId });

/** Shows the item in the file manager: a folder opens, a file is selected. */
export const openInFolder = (path: string) => call<void>("open_item", { path, action: "reveal" });

/** Opens a folder in the file manager, or a file in its app unless that would run it. */
export const openPath = (path: string) => call<void>("open_item", { path, action: "open" });

export const pickFolder = (title: string) => call<string | null>("pick_folder", { title });

/** Asks before doing something; `action` is the button that does it. */
export const confirm = (message: string, action: string) => call<boolean>("confirm", { message, action });

export const getStorage = () => call<StorageSettings>("storage");

export const setKeepScans = (keep: KeepScans) => call<StorageSettings>("set_keep_scans", { keep });

/** For what is drawn before the page is: the title bar, and the next start. */
export const setTheme = (theme: Theme) => call<null>("set_theme", { theme });

export const getHiddenFolders = (scanId: string) => call<HiddenFolders | null>("hidden_folders", { scanId });

/** Whether macOS hides parts of the home folder, known before any scan. */
export const needsAccess = () => call<boolean>("needs_access");

export const openPrivacySettings = () => call<null>("open_privacy_settings");

/** null: the usual place. */
export const setStorage = (folder: string | null) => call<StorageSettings>("set_storage", { folder });

/** What the user pastes into an AI app; null while none may read scans. */
export const getAgentMessage = () => call<string | null>("agent_message");

/** Lets AI apps in that get the message. */
export const allowAgents = (copy: boolean) => call<string | null>("allow_agents", { copy });

export const stopAgents = () => call<null>("stop_agents");

export const getAgentsMayTrash = () => call<boolean>("agents_may_trash");

/** Lets AI apps ask to move files to Trash; the user still answers each time. */
export const letAgentsTrash = (may: boolean) => call<null>("let_agents_trash", { may });

export const answerTrash = (id: string, yes: boolean) => call<null>("answer_trash", { id, yes });
