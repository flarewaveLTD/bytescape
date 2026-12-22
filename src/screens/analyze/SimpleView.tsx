import type { ReactNode } from "react";
import type { HiddenFolders, ScanNode } from "../../types";
import * as api from "../../api";
import { Breadcrumb, type Crumb } from "../../components/Breadcrumb";
import { rowsToShow, sizeLabel, trashTitle } from "../../hidden";
import { HiddenRows } from "../../components/HiddenRows";
import { FileDatesLine } from "../../components/FileDatesLine";
import { CheckIcon, ChevronRightIcon, CopyIcon, FolderIcon, OpenIcon, SparkIcon, TrashIcon } from "../../components/icons";
import { formatBytes, paletteColor } from "../../format";
import { useCopied } from "../../useCopied";
import { useFileDates } from "../../useFileDates";

const PLATFORM = navigator.userAgent;
const FILE_MANAGER = /Mac/i.test(PLATFORM) ? "Finder" : /Windows/i.test(PLATFORM) ? "Explorer" : "file manager";

/** Simple mode: the biggest items of the open folder as a list. */
export function SimpleView({
  scanId,
  node,
  folderItems,
  reclaimTotalLabel,
  suggestCount,
  onGoCleanup,
  stack,
  folderLoading,
  onDrill,
  onTrash,
  onGoToCrumb,
  askAiHint,
  hiddenFolders,
  hidden
}: {
  scanId: string | undefined;
  node: ScanNode | null;
  folderItems: ScanNode[];
  reclaimTotalLabel: string;
  suggestCount: number;
  onGoCleanup: () => void;
  stack: Crumb[];
  folderLoading: boolean;
  onDrill: (node: ScanNode) => void;
  onTrash: (node: ScanNode) => void;
  onGoToCrumb: (index: number) => void;
  askAiHint: ReactNode;
  hiddenFolders: ReactNode;
  hidden: HiddenFolders | null;
}) {
  const { rows: top, hidden: hiddenHere } = rowsToShow(folderItems, 8);
  const dates = useFileDates(scanId, top.map((item) => item.path));
  const largest = Math.max(1, ...top.map((item) => item.size));
  const biggest = top[0];
  const [copiedPath, copyPath] = useCopied();

  return (
    <div className={`simple-view ${folderLoading ? "folder-loading" : ""}`}>
      <div className="simple-view-inner">
        {stack.length > 1 ? <Breadcrumb stack={stack} onGoTo={onGoToCrumb} /> : null}
        <div style={{ display: "flex", gap: 16 }}>
          <div className="card">
            <div style={{ fontSize: 12.5, color: "var(--fg-2)" }}>This folder</div>
            {node ? (
              <div className="simple-folder-path">
                <span className="mono simple-folder-path-text" title={node.path}>
                  {/* rtl on the box clips the start of a long path; bdi keeps the path itself in order */}
                  <bdi dir="ltr">{node.path}</bdi>
                </span>
                <button type="button" className="simple-path-btn" title={`Open in ${FILE_MANAGER}`} onClick={() => void api.openPath(node.path)}>
                  <OpenIcon /> Open
                </button>
                <button type="button" className="simple-path-btn" title="Copy the full path" onClick={() => copyPath(node.path)}>
                  {copiedPath === node.path ? <CheckIcon /> : <CopyIcon />} {copiedPath === node.path ? "Copied" : "Copy path"}
                </button>
              </div>
            ) : null}
            <div style={{ fontSize: 34, fontWeight: 700, marginTop: 3 }}>
              {(node ? sizeLabel(node) : formatBytes(0))
                .split(" ")
                .map((part, i) => (i === 0 ? part : <span key={i} style={{ fontSize: 18, color: "var(--fg-2)" }}> {part}</span>))}
            </div>
            <div style={{ fontSize: 12.5, color: "var(--fg-3)", marginTop: 4 }}>
              {node?.totalChildren || 0} items{biggest ? (
                <>
                  {" "}
                  · biggest is <b style={{ color: "var(--fg-2)" }}>{biggest.name}</b>
                </>
              ) : null}
            </div>
            <div className="simple-bar-track">
              {top.slice(0, 6).map((item, index) => (
                <div key={item.path} style={{ width: `${(item.size / (node?.size || 1)) * 100}%`, background: paletteColor(index), height: "100%" }} />
              ))}
            </div>
          </div>
          {suggestCount > 0 ? (
            <button type="button" className="cleanup-card" onClick={onGoCleanup}>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                <span className="cleanup-cta-icon">
                  <SparkIcon size={18} />
                </span>
                <span style={{ fontSize: 13, fontWeight: 600, color: "#2f9e6b" }}>Cleanup</span>
              </div>
              <div style={{ fontSize: 26, fontWeight: 700, marginTop: 12 }}>Free up {reclaimTotalLabel}</div>
              <div style={{ fontSize: 12.5, color: "var(--fg-2)", marginTop: 3 }}>{suggestCount} {suggestCount === 1 ? "item" : "items"} can go to Trash →</div>
            </button>
          ) : null}
        </div>

        {hiddenFolders}
        {askAiHint}

        <div className="card" style={{ overflow: "hidden", padding: 0 }}>
          <div style={{ padding: "15px 20px", borderBottom: "1px solid var(--border-2)", fontSize: 14, fontWeight: 700 }}>
            What&rsquo;s taking the most space
          </div>
          {top.map((item, index) => {
            const clickable = item.kind === "directory";
            return (
              <div
                key={item.path}
                className={`simple-list-row ${clickable ? "clickable" : ""}`}
                onClick={clickable ? () => onDrill(item) : undefined}
                title={item.path}
              >
                <span className="simple-list-dot" style={{ background: paletteColor(index) }} />
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div style={{ display: "flex", alignItems: "baseline", justifyContent: "space-between", gap: 10 }}>
                    <span style={{ fontSize: 14, fontWeight: 600 }}>{item.name}</span>
                    <span className="mono" style={{ fontSize: 13.5, fontWeight: 700 }}>
                      {sizeLabel(item)}
                    </span>
                  </div>
                  <div className="content-bar-track" style={{ height: 6, marginTop: 7 }}>
                    <div className="content-bar-fill" style={{ width: `${(item.size / largest) * 100}%`, background: paletteColor(index) }} />
                  </div>
                  <FileDatesLine dates={dates.get(item.path)} hiddenCount={item.hiddenCount} />
                </div>
                <div className="simple-row-actions">
                  <button
                    type="button"
                    className="row-action-btn"
                    title={item.kind === "directory" ? `Open folder in ${FILE_MANAGER}` : "Open file"}
                    onClick={(event) => {
                      event.stopPropagation();
                      void api.openPath(item.path);
                    }}
                  >
                    <OpenIcon />
                  </button>
                  {item.kind === "directory" ? null : (
                    <button
                      type="button"
                      className="row-action-btn"
                      title={`Show in ${FILE_MANAGER}`}
                      onClick={(event) => {
                        event.stopPropagation();
                        void api.openInFolder(item.path);
                      }}
                    >
                      <FolderIcon size={14} />
                    </button>
                  )}
                  <button
                    type="button"
                    className={`row-action-btn ${copiedPath === item.path ? "done" : ""}`}
                    title={copiedPath === item.path ? "Copied" : `Copy full path: ${item.path}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      copyPath(item.path);
                    }}
                  >
                    {copiedPath === item.path ? <CheckIcon /> : <CopyIcon />}
                  </button>
                </div>
                <button
                  type="button"
                  className="row-trash-btn"
                  title={trashTitle(item)}
                  disabled={item.hiddenCount > 0}
                  onClick={(event) => {
                    event.stopPropagation();
                    onTrash(item);
                  }}
                >
                  <TrashIcon />
                </button>
                <span style={{ color: clickable ? "var(--fg-3)" : "transparent", flex: "0 0 auto", display: "inline-flex" }}>
                  <ChevronRightIcon />
                </span>
              </div>
            );
          })}
          <HiddenRows items={hiddenHere} hidden={hidden} />
        </div>
      </div>
    </div>
  );
}
