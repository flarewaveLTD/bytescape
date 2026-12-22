import type { ReactNode } from "react";

interface IconStyle {
  size: number;
  stroke: number;
  color?: string;
  className?: string;
}

/** An outline icon on a 24 x 24 grid. `size` can be overridden where it is used. */
function icon({ size: defaultSize, stroke, color = "currentColor", className }: IconStyle, shape: ReactNode) {
  return function Icon({ size = defaultSize }: { size?: number }) {
    return (
      <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth={stroke} className={className} style={{ flex: "0 0 auto" }}>
        {shape}
      </svg>
    );
  };
}

export const AnalyzeIcon = icon(
  { size: 17, stroke: 2 },
  <>
    <rect x={3} y={3} width={8} height={18} rx={1.6} />
    <rect x={13} y={3} width={8} height={8} rx={1.6} />
    <rect x={13} y={13} width={8} height={8} rx={1.6} />
  </>
);
export const SparklesIcon = icon(
  { size: 17, stroke: 2 },
  <>
    <path d="M12 3l1.6 4L18 8.6l-4.4 1.6L12 15l-1.6-4.8L6 8.6 10.4 7z" />
    <path d="M18.5 14.5l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8z" />
  </>
);
export const SparkIcon = icon(
  { size: 17, stroke: 2 },
  <path d="M12 3l1.6 4L18 8.6l-4.4 1.6L12 15l-1.6-4.8L6 8.6 10.4 7z" />
);
export const ClockIcon = icon(
  { size: 17, stroke: 2 },
  <>
    <circle cx={12} cy={12} r={9} />
    <polyline points="12 7 12 12 15.5 14" />
  </>
);
export const LogsIcon = icon(
  { size: 17, stroke: 2 },
  <>
    <line x1={4} y1={7} x2={20} y2={7} />
    <line x1={4} y1={12} x2={20} y2={12} />
    <line x1={4} y1={17} x2={14} y2={17} />
  </>
);
export const AskAiIcon = icon(
  { size: 17, stroke: 2 },
  <>
    <rect x={4} y={8} width={16} height={12} rx={2.5} />
    <line x1={12} y1={4} x2={12} y2={8} />
    <circle cx={9} cy={14} r={1} />
    <circle cx={15} cy={14} r={1} />
  </>
);
export const SunIcon = icon(
  { size: 15, stroke: 2 },
  <>
    <circle cx={12} cy={12} r={4} />
    <path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5L19 19M19 5l-1.5 1.5M6.5 17.5L5 19" />
  </>
);
export const MoonIcon = icon(
  { size: 15, stroke: 2 },
  <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" />
);
export const FolderIcon = icon(
  { size: 17, stroke: 2 },
  <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
);
export const HomeIcon = icon({ size: 23, stroke: 2 }, <path d="M4 11l8-7 8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z" />);
export const DiskIcon = icon(
  { size: 23, stroke: 2 },
  <>
    <rect x={3} y={13} width={18} height={7} rx={2} />
    <path d="M5 13l2.6-7.6A2 2 0 0 1 9.5 4h5a2 2 0 0 1 1.9 1.4L19 13M7 16.5h.01M11 16.5h6" />
  </>
);
export const FileIcon = icon(
  { size: 17, stroke: 1.9 },
  <>
    <path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
    <polyline points="13 2 13 9 20 9" />
  </>
);
export const RescanIcon = icon(
  { size: 15, stroke: 2.4 },
  <>
    <path d="M4 12a8 8 0 1 1 2.3 5.6" />
    <polyline points="4 20 4 14 10 14" />
  </>
);
export const SpinnerIcon = icon(
  { size: 15, stroke: 2.6, color: "var(--accent-text)", className: "spin" },
  <path d="M21 12a9 9 0 1 1-6.2-8.5" strokeLinecap="round" />
);
export const TotalIcon = icon(
  { size: 13, stroke: 2.4 },
  <path d="M6 3v18M6 8h12l-3-2.5M18 16H6" />
);
export const ItemsIcon = icon(
  { size: 15, stroke: 1.9, color: "var(--fg-3)" },
  <>
    <path d="M13 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
    <polyline points="13 2 13 9 20 9" />
  </>
);
export const LockIcon = icon(
  { size: 20, stroke: 2 },
  <>
    <rect x={5} y={11} width={14} height={9.500} rx={2.200} />
    <path d="M8 11V7.800a4 4 0 0 1 8 0V11" />
  </>
);
export const WarnIcon = icon(
  { size: 15, stroke: 1.9 },
  <>
    <path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" />
    <line x1={12} y1={9} x2={12} y2={13.5} />
    <circle cx={12} cy={17} r={0.6} fill="currentColor" />
  </>
);
export const TypesIcon = icon(
  { size: 14, stroke: 2.2 },
  <>
    <path d="M3 3v18h18" />
    <rect x={7} y={12} width={3} height={6} rx={1} />
    <rect x={12} y={8} width={3} height={10} rx={1} />
    <rect x={17} y={5} width={3} height={13} rx={1} />
  </>
);
export const SearchIcon = icon(
  { size: 16, stroke: 2, color: "var(--fg-3)" },
  <>
    <circle cx={11} cy={11} r={7} />
    <line x1={21} y1={21} x2={16.5} y2={16.5} />
  </>
);
export const CopyIcon = icon(
  { size: 14, stroke: 2 },
  <>
    <rect x={9} y={9} width={11} height={11} rx={2} />
    <path d="M5 15V5a2 2 0 0 1 2-2h10" />
  </>
);
export const OpenIcon = icon(
  { size: 14, stroke: 2 },
  <>
    <path d="M14 4h6v6" />
    <path d="M20 4l-9 9" />
    <path d="M19 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h4" />
  </>
);
export const CheckIcon = icon(
  { size: 14, stroke: 2.4 },
  <polyline points="20 6 9 17 4 12" />
);
export const CloseIcon = icon(
  { size: 15, stroke: 2.2 },
  <>
    <line x1={6} y1={6} x2={18} y2={18} />
    <line x1={18} y1={6} x2={6} y2={18} />
  </>
);
export const PlusIcon = icon(
  { size: 15, stroke: 2.4 },
  <>
    <line x1={12} y1={5} x2={12} y2={19} />
    <line x1={5} y1={12} x2={19} y2={12} />
  </>
);
export const TrashIcon = icon(
  { size: 15, stroke: 2 },
  <>
    <polyline points="3 6 5 6 21 6" />
    <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" />
    <path d="M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" />
  </>
);
export const ChevronRightIcon = icon(
  { size: 16, stroke: 2.2 },
  <polyline points="9 6 15 12 9 18" />
);

export const ChevronLeftIcon = icon({ size: 16, stroke: 2 }, <polyline points="15 18 9 12 15 6" />);
