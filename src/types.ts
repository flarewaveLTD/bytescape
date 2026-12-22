// What the Rust side sends; see core/src/model.rs. Times are milliseconds since 1970.

export type ScanStatus = "running" | "complete" | "cancelled" | "failed";

export type NodeKind = "file" | "directory" | "symlink" | "inaccessible" | "other";

export interface ScanProgress {
  entriesScanned: number;
  dirsScanned: number;
  filesScanned: number;
  bytesScanned: number;
  errors: number;
}

export interface ScanMeta {
  id: string;
  status: ScanStatus;
  rootPath: string;
  startedAt: number;
  finishedAt: number | null;
  maxDepth: number;
  includeHidden: boolean;
  error: string | null;
  /** The scan stopped because the drive holding scan data ran low on space. */
  outOfSpace: boolean;
  progress: ScanProgress;
}

export interface ScanNode {
  path: string;
  name: string;
  kind: NodeKind;
  size: number;
  totalChildren: number;
  errorCount: number;
  /** The system does not let anyone look inside: it has no size. */
  isHidden: boolean;
  /** How many of those are inside, at any depth. */
  hiddenCount: number;
  modifiedAt: number | null;
}

export interface ScanError {
  path: string;
  code: string;
  message: string;
}

export interface Folder {
  scan: ScanMeta;
  node: ScanNode;
  /** Largest first. */
  children: ScanNode[];
  errors: ScanError[];
}

/** Where a first scan could start. */
export interface StartPlace {
  kind: "home" | "disk";
  path: string;
  /** "Home folder", or the letter of a disk: "C:". */
  name: string;
  /** What the user called the disk. */
  label: string;
  /** Of the disk it is on. */
  freeBytes: number;
  totalBytes: number;
}

export type FileCategory = "images" | "videos" | "audio" | "archives" | "documents" | "code" | "data" | "apps" | "other";

export interface FileTotal {
  count: number;
  totalSize: number;
}

export interface CategoryTotal extends FileTotal {
  category: FileCategory;
  label: string;
}

export interface ExtensionTotal extends FileTotal {
  /** Without the dot; empty for files that have none. */
  extension: string;
  category: FileCategory;
  categoryLabel: string;
}

export interface FileTypes {
  all: FileTotal;
  categories: CategoryTotal[];
  extensions: ExtensionTotal[];
}

/** Which files to look at. Empty: all of them. */
export interface FileFilter {
  category?: FileCategory;
  /** Part of an extension, or all of it when `exact`. */
  extension?: string;
  exact?: boolean;
}

export interface FileRecord {
  path: string;
  name: string;
  size: number;
  modifiedAt: number;
  category: FileCategory;
  extension: string;
}

export interface Files extends FileTotal {
  /** Largest first. */
  files: FileRecord[];
}

/** null when the system does not know, or for a folder's last read. */
export interface FileDates {
  path: string;
  createdAt: number | null;
  lastReadAt: number | null;
}

export interface CleanupSuggestion {
  id: string;
  name: string;
  path: string;
  /** What goes to Trash: usually just `path`. */
  paths: string[];
  /** What deleting it frees. */
  size: number;
  reason: string;
  category: "cache" | "other";
  /** Can be made again, so it is ticked from the start. */
  safe: boolean;
}

/** Two or more files with the same contents, the oldest first. */
export interface DuplicateSet {
  files: DuplicateFile[];
}

export interface DuplicateFile {
  path: string;
  name: string;
  /** What deleting it frees. */
  size: number;
}

export interface TrashJob {
  id: string;
  scanId: string;
  paths: string[];
  firesAt: number;
  status: "pending" | "committed" | "cancelled" | "failed";
  error: string | null;
  /** Bytes taken out of the scan once committed; null if it could not be updated. */
  freedBytes: number | null;
}

/** What an AI app wants to move to Trash, if the user says yes. */
export interface TrashRequest {
  id: string;
  bytes: number;
  /** The biggest first. */
  items: { path: string; name: string; kind: ScanNode["kind"]; size: number }[];
}

export type LogLevel = "info" | "scan" | "warn" | "error" | "success";

export interface LogEntry {
  scanId: string;
  at: number;
  level: LogLevel;
  message: string;
}

/** What the system kept the scan from reading. */
export interface HiddenFolders {
  /** null unless a whole disk was scanned: only then is there something to compare with. */
  atLeastBytes: number | null;
  /** As people know them, the ones most worth seeing first. */
  places: { name: string; path: string }[];
}

export type AppEvent =
  | { type: "scan-update"; scan: ScanMeta }
  | { type: "scan-deleted"; scanId: string }
  | ({ type: "log" } & LogEntry)
  | { type: "trash-update"; job: TrashJob }
  | { type: "trash-asked"; request: TrashRequest }
  | { type: "trash-answered"; id: string; job: TrashJob | null };

/** When the saved scan is deleted: on quit, some days after it finished, or when a new one starts. */
export type KeepScans = "quit" | "1d" | "3d" | "7d" | "next";

export interface StorageSettings {
  scanRoot: string;
  freeBytes: number;
  keepScans: KeepScans;
  /** Disk use of the saved scan. */
  storeBytes: number;
}
