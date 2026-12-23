import { useEffect, useState } from "react";
import type { ExtensionTotal, FileCategory, FileFilter, FileRecord, FileTypes, ScanMeta } from "./types";
import * as api from "./api";
import { copyText } from "./clipboard";
import { datesTooltip } from "./components/FileDatesLine";
import { categoryColor, formatBytes, formatDate, normalizeExtension, timeAgo } from "./format";
import { useFileDates } from "./useFileDates";
import { CloseIcon, RescanIcon, SearchIcon, TypesIcon } from "./components/icons";

const FILES_PER_PAGE = 50;

interface FilesByTypeModalProps {
  open: boolean;
  scan: ScanMeta | null;
  onClose: () => void;
}

interface GroupFilesState {
  files: FileRecord[];
  totalCount: number;
  loading: boolean;
  error: string;
}

function extensionLabel({ extension }: ExtensionTotal): string {
  return extension ? `.${extension}` : "No extension";
}

export function FilesByTypeModal({ open, scan, onClose }: FilesByTypeModalProps) {
  const [activeCat, setActiveCat] = useState<FileCategory | null>(null);
  const [query, setQuery] = useState("");
  const [types, setTypes] = useState<FileTypes | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [loadedAt, setLoadedAt] = useState<number | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [groupFiles, setGroupFiles] = useState<Map<string, GroupFilesState>>(new Map());
  const [refreshTick, setRefreshTick] = useState(0);

  useEffect(() => {
    if (!open) return;
    setActiveCat(null);
    setQuery("");
    setExpanded(new Set());
    setGroupFiles(new Map());
  }, [open, scan?.id]);

  const filter: FileFilter = { category: activeCat ?? undefined, extension: normalizeExtension(query) };

  useEffect(() => {
    if (!open || !scan) return;
    let cancelled = false;
    setLoading(true);
    setError("");
    const load = async () => {
      try {
        const found = await api.getFileTypes(scan.id, filter);
        if (cancelled) return;
        setTypes(found);
        setLoadedAt(Date.now());
      } catch (caught) {
        if (!cancelled) setError((caught as Error).message);
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    // Every request reads the whole scan, so wait for a pause in typing.
    const timer = setTimeout(() => void load(), query ? 200 : 0);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [open, scan?.id, activeCat, query, refreshTick]);

  const shownFiles = open ? [...expanded].flatMap((key) => groupFiles.get(key)?.files ?? []) : [];
  const dates = useFileDates(scan?.id, shownFiles.map((file) => file.path));

  if (!open) return null;

  const loadGroupFiles = (group: ExtensionTotal, offset: number) => {
    if (!scan) return;
    setGroupFiles((current) => {
      const next = new Map(current);
      const existing = next.get(group.extension) || { files: [], totalCount: group.count, loading: false, error: "" };
      next.set(group.extension, { ...existing, loading: true, error: "" });
      return next;
    });
    api
      .getFiles(scan.id, { extension: group.extension, exact: true }, offset, FILES_PER_PAGE)
      .then((found) => {
        setGroupFiles((current) => {
          const next = new Map(current);
          const before = offset > 0 ? (next.get(group.extension)?.files ?? []) : [];
          next.set(group.extension, { files: [...before, ...found.files], totalCount: found.count, loading: false, error: "" });
          return next;
        });
      })
      .catch((err: Error) => {
        setGroupFiles((current) => {
          const next = new Map(current);
          const existing = next.get(group.extension);
          if (existing) next.set(group.extension, { ...existing, loading: false, error: err.message });
          return next;
        });
      });
  };

  const toggleGroup = (group: ExtensionTotal) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(group.extension)) next.delete(group.extension);
      else {
        next.add(group.extension);
        if (!groupFiles.has(group.extension)) loadGroupFiles(group, 0);
      }
      return next;
    });
  };

  const copyTop10 = async (group: ExtensionTotal) => {
    if (!scan) return;
    const { files } = await api.getFiles(scan.id, { extension: group.extension, exact: true }, 0, 10);
    const title = `Top ${files.length} ${extensionLabel(group)} files by size`;
    const lines = [title, ...files.map((file, index) => `${index + 1}. ${file.name} | ${formatBytes(file.size)} | ${file.path}`)];
    await copyText(lines.join("\n"));
  };

  const groups = types?.extensions ?? [];
  const all = types?.all ?? { count: 0, totalSize: 0 };
  const chips = [{ category: null, label: "All", ...all }, ...(types?.categories ?? [])];
  const maxGroupSize = groups.length ? Math.max(...groups.map((item) => item.totalSize), 1) : 1;

  return (
    <div className="modal-backdrop">
      <div className="files-modal">
        <div className="files-modal-header">
          <div>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <div className="files-modal-icon">
                <TypesIcon size={17} />
              </div>
              <span style={{ fontSize: 18, fontWeight: 700 }}>Files by type</span>
            </div>
            <div className="files-modal-summary">
              <span className="mono" style={{ color: "var(--fg-3)" }}>
                {scan?.rootPath}
              </span>
              <span style={{ color: "var(--fg-2)" }}>
                <b style={{ color: "var(--fg)" }}>{(all.count).toLocaleString()}</b> files ·{" "}
                <b style={{ color: "var(--fg)" }}>{formatBytes(all.totalSize)}</b>
              </span>
              {loadedAt ? <span style={{ color: "var(--fg-3)" }}>Snapshot {new Date(loadedAt).toLocaleTimeString()}</span> : null}
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 8, flex: "0 0 auto" }}>
            <button type="button" className="btn-secondary" disabled={!scan || loading} onClick={() => setRefreshTick((v) => v + 1)}>
              <RescanIcon size={13} /> Refresh
            </button>
            <button type="button" className="icon-btn" onClick={onClose}>
              <CloseIcon />
            </button>
          </div>
        </div>

        <div className="files-modal-chips">
          {chips.map((item) => (
            <button
              key={item.label}
              type="button"
              className={`type-chip ${activeCat === item.category ? "active" : ""}`}
              onClick={() => setActiveCat(item.category)}
            >
              <span style={{ display: "flex", alignItems: "center", gap: 7, fontSize: 12.5, fontWeight: 600 }}>
                <span className="type-chip-dot" style={{ background: item.category ? categoryColor(item.category) : "var(--accent)" }} />
                {item.label}
              </span>
              <span style={{ fontSize: 12, fontWeight: 600, opacity: 0.66, marginTop: 6 }}>{formatBytes(item.totalSize)}</span>
            </button>
          ))}
        </div>

        <div className="files-modal-search">
          <div className="path-input">
            <SearchIcon />
            <input placeholder="Find an extension, e.g. .epub" value={query} onChange={(event) => setQuery(event.target.value)} />
          </div>
        </div>

        <div className={`files-modal-body ${loading ? "files-modal-loading" : ""}`}>
          {loading ? (
            <div className="files-modal-spinner-overlay">
              <span className="dv-spinner" />
              <span>Analyzing files…</span>
            </div>
          ) : null}
          {error ? <div className="files-modal-empty">{error}</div> : null}
          {!loading && !error && !groups.length ? <div className="files-modal-empty">No files found for this filter.</div> : null}
          <div className="files-modal-table-head">
            <span style={{ flex: 1 }}>Extension</span>
            <span style={{ width: 96, textAlign: "right" }}>Files</span>
            <span style={{ width: 112, textAlign: "right" }}>Size</span>
            <span style={{ width: 200 }} />
          </div>
          {groups.map((group) => {
            const isOpen = expanded.has(group.extension);
            const record = groupFiles.get(group.extension);
            const color = categoryColor(group.category);
            return (
              <div key={group.extension} className="file-group">
                <div className="file-group-row" onClick={() => toggleGroup(group)}>
                  <span className="file-group-icon" style={{ background: `${color}24`, color }}>
                    {group.extension ? group.extension.slice(0, 4).toUpperCase() : "?"}
                  </span>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontSize: 14, fontWeight: 600 }}>{extensionLabel(group)}</div>
                    <span className="reason-tag">
                      {group.categoryLabel}
                    </span>
                  </div>
                  <div style={{ width: 96, textAlign: "right" }}>
                    <div className="mono" style={{ fontSize: 13.5, fontWeight: 600 }}>
                      {group.count.toLocaleString()}
                    </div>
                    <div style={{ fontSize: 11, color: "var(--fg-3)" }}>files</div>
                  </div>
                  <div style={{ width: 112, textAlign: "right" }}>
                    <div className="mono" style={{ fontSize: 13.5, fontWeight: 600 }}>
                      {formatBytes(group.totalSize)}
                    </div>
                    <div className="group-size-bar-track">
                      <div className="group-size-bar-fill" style={{ width: `${(group.totalSize / maxGroupSize) * 100}%`, background: color }} />
                    </div>
                  </div>
                  <div style={{ width: 200, display: "flex", gap: 8, justifyContent: "flex-end" }}>
                    <button
                      type="button"
                      className="link-btn"
                      onClick={(event) => {
                        event.stopPropagation();
                        copyTop10(group);
                      }}
                    >
                      Copy top 10
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={(event) => {
                        event.stopPropagation();
                        toggleGroup(group);
                      }}
                    >
                      {isOpen ? "Hide" : "View files"}
                    </button>
                  </div>
                </div>
                {isOpen ? (
                  <div className="file-list">
                    {record?.error ? <div className="file-list-note">{record.error}</div> : null}
                    {record?.files.length ? (
                      <div className="file-list-row file-list-head">
                        <span style={{ flex: 1 }}>File</span>
                        <span className="file-list-date">Created</span>
                        <span className="file-list-date">Last read</span>
                        <span className="file-list-size">Size</span>
                      </div>
                    ) : null}
                    {(record?.files || []).map((file) => {
                      const fileDates = dates.get(file.path);
                      return (
                        <div key={file.path} className="file-list-row">
                          <div style={{ flex: 1, minWidth: 0 }}>
                            <strong style={{ fontSize: 13, fontWeight: 600 }}>{file.name}</strong>
                            <div className="mono file-list-path">{file.path}</div>
                          </div>
                          <span className="file-list-date" title={datesTooltip(fileDates)}>
                            {fileDates?.createdAt ? formatDate(fileDates.createdAt) : null}
                          </span>
                          <span className="file-list-date" title={datesTooltip(fileDates)}>
                            {fileDates?.lastReadAt ? timeAgo(fileDates.lastReadAt) : null}
                          </span>
                          <span className="mono file-list-size">{formatBytes(file.size)}</span>
                        </div>
                      );
                    })}
                    {record?.loading ? <div className="file-list-note">Loading…</div> : null}
                    {record && !record.loading && record.files.length < record.totalCount ? (
                      <button type="button" className="link-btn" onClick={() => loadGroupFiles(group, record.files.length)}>
                        Load more ({Math.max(0, record.totalCount - record.files.length).toLocaleString()} remaining)
                      </button>
                    ) : null}
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
