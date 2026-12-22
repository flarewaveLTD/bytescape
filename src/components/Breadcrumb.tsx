import { ChevronLeftIcon } from "./icons";

export interface Crumb {
  name: string;
  path: string;
}

export function Breadcrumb({ stack, onGoTo }: { stack: Crumb[]; onGoTo: (index: number) => void }) {
  const last = stack.length - 1;
  return (
    <div className="breadcrumb-row">
      <button type="button" className="btn-up" disabled={last < 1} onClick={() => onGoTo(last - 1)}>
        <ChevronLeftIcon size={14} /> Up
      </button>
      <div className="breadcrumb">
        {stack.map((crumb, index) => (
          <span key={crumb.path} style={{ display: "inline-flex", alignItems: "center" }}>
            {index > 0 ? <span style={{ color: "var(--fg-3)", fontSize: 12, margin: "0 2px" }}>/</span> : null}
            <button
              type="button"
              className="breadcrumb-crumb"
              style={{ fontWeight: index === last ? 700 : 500, color: index === last ? "var(--fg)" : "var(--fg-3)" }}
              onClick={() => onGoTo(index)}
            >
              {/* The first one is the scanned folder, whose name is its whole path. */}
              {index === 0 ? crumb.name.split(/[\\/]/).filter(Boolean).pop() || crumb.name : crumb.name}
            </button>
          </span>
        ))}
      </div>
    </div>
  );
}
