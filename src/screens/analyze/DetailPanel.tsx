import type { ReactNode } from "react";
import type { HiddenFolders, ScanError, ScanNode } from "../../types";
import * as api from "../../api";
import { rowsToShow, sizeLabel, trashTitle } from "../../hidden";
import { HiddenRows } from "../../components/HiddenRows";
import { FileDatesLine, datesTooltip } from "../../components/FileDatesLine";
import { CheckIcon, ChevronRightIcon, CopyIcon, FolderIcon, SparkIcon, TrashIcon } from "../../components/icons";
import { formatBytes, formatDate, paletteColor } from "../../format";
import { useCopied } from "../../useCopied";
import { useFileDates } from "../../useFileDates";

/** Advanced mode's side panel: the open folder and what is in it. */
export function DetailPanel({
  scanId,
  node,
  folderItems,
  errors,
  totalErrors,
  reclaimTotalLabel,
  suggestCount,
  onDrill,
  onTrash,
  onGoCleanup,
  askAiHint,
  hiddenFolders,
  hidden
}: {
  scanId: string | undefined;
  node: ScanNode | null;
  folderItems: ScanNode[];
  errors: ScanError[];
  totalErrors: number;
  reclaimTotalLabel: string;
  suggestCount: number;
  onDrill: (node: ScanNode) => void;
  onTrash: (node: ScanNode) => void;
  onGoCleanup: () => void;
  askAiHint: ReactNode;
  hiddenFolders: ReactNode;
  hidden: HiddenFolders | null;
}) {
  const { rows, hidden: hiddenHere } = rowsToShow(folderItems, 12);
  const largest = Math.max(1, ...rows.map((row) => row.size));
  const dates = useFileDates(scanId, [...(node ? [node.path] : []), ...rows.map((row) => row.path)]);
  const folderDates = node ? dates.get(node.path) : undefined;
  const [copiedPath, copyPath] = useCopied();
  return (
    <div className="detail-panel">
      <div className="detail-panel-header">
        <div className="field-label">Selected</div>
        <div style={{ fontSize: 17, fontWeight: 700 }}>{node?.name}</div>
        <div className="mono" style={{ fontSize: 11.5, color: "var(--fg-3)", marginTop: 2 }}>
          {node?.path}
        </div>
        <div style={{ display: "flex", gap: 8, marginTop: 14 }}>
          <button type="button" className="btn-secondary" style={{ flex: 1 }} onClick={() => node && api.openInFolder(node.path)}>
            <FolderIcon size={14} /> Reveal
          </button>
          <button
            type="button"
            className="btn-secondary"
            style={{ flex: 1 }}
            onClick={() => node && copyPath(node.path)}
          >
            {node && copiedPath === node.path ? (
              <>
                <CheckIcon /> Copied
              </>
            ) : (
              <>
                <CopyIcon /> Copy path
              </>
            )}
          </button>
        </div>
      </div>
      <div className="detail-panel-stats">
        <div style={{ flex: 1 }}>
          <div style={{ fontSize: 11, color: "var(--fg-3)", marginBottom: 3 }}>Size</div>
          <div style={{ fontSize: 22, fontWeight: 700 }}>{node ? sizeLabel(node) : formatBytes(0)}</div>
        </div>
        <div className="detail-stat">
          <div style={{ fontSize: 11, color: "var(--fg-3)", marginBottom: 3 }}>Items</div>
          <div style={{ fontSize: 22, fontWeight: 700 }}>{node?.totalChildren || 0}</div>
        </div>
        {folderDates?.createdAt ? (
          <div className="detail-stat" title={datesTooltip(folderDates)}>
            <div style={{ fontSize: 11, color: "var(--fg-3)", marginBottom: 3 }}>Created</div>
            <div className="detail-stat-date">{formatDate(folderDates.createdAt)}</div>
          </div>
        ) : null}
      </div>
      {hiddenFolders ? <div className="detail-panel-cta">{hiddenFolders}</div> : null}
      {suggestCount > 0 ? (
        <div className="detail-panel-cta">
          <button type="button" className="cleanup-cta" onClick={onGoCleanup}>
            <span className="cleanup-cta-icon">
              <SparkIcon size={18} />
            </span>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{ fontSize: 13, fontWeight: 700 }}>Free up {reclaimTotalLabel}</div>
              <div style={{ fontSize: 11.5, color: "var(--fg-2)", marginTop: 1 }}>{suggestCount} {suggestCount === 1 ? "item" : "items"} suggested for cleanup</div>
            </div>
            <span style={{ color: "var(--ok)", display: "inline-flex" }}>
              <ChevronRightIcon />
            </span>
          </button>
        </div>
      ) : null}
      {askAiHint ? <div className="detail-panel-cta">{askAiHint}</div> : null}
      <div className="detail-panel-contents">
        <div className="detail-panel-contents-head">
          <span style={{ fontSize: 13, fontWeight: 700 }}>Contents</span>
        </div>
        {rows.map((row, index) => (
          <div key={row.path} className="content-row" onClick={() => onDrill(row)}>
            <span className="content-dot" style={{ background: paletteColor(index) }} />
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{ display: "flex", alignItems: "baseline", justifyContent: "space-between", gap: 8 }}>
                <span className="content-name">{row.name}</span>
                <span className="mono content-size">{sizeLabel(row)}</span>
              </div>
              <div className="content-bar-track">
                <div className="content-bar-fill" style={{ width: `${(row.size / largest) * 100}%`, background: paletteColor(index) }} />
              </div>
              <FileDatesLine dates={dates.get(row.path)} hiddenCount={row.hiddenCount} short />
            </div>
            <button
              type="button"
              className="row-trash-btn row-trash-btn-sm"
              title={trashTitle(row)}
              disabled={row.hiddenCount > 0}
              onClick={(event) => {
                event.stopPropagation();
                onTrash(row);
              }}
            >
              <TrashIcon />
            </button>
            <span style={{ color: row.kind === "directory" ? "var(--fg-3)" : "transparent" }}>
              <ChevronRightIcon />
            </span>
          </div>
        ))}
        <HiddenRows items={hiddenHere} hidden={hidden} />
      </div>
      {errors.length > 0 && !hiddenFolders ? (
        <div className="detail-panel-skipped">
          <div className="detail-panel-skipped-head">
            <span style={{ fontSize: 13, fontWeight: 700 }}>Skipped · permissions</span>
            <span className="pill pill-warn">{totalErrors}</span>
          </div>
          {errors.slice(-3).map((error) => (
            <div key={`${error.path}-${error.code}`} className="skipped-row">
              <span className="pill pill-warn skipped-code">{error.code}</span>
              <span className="mono skipped-path">{error.path}</span>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}
