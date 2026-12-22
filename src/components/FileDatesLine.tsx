import type { FileDates } from "../types";
import { LockIcon } from "./icons";
import { formatDate, formatDateTime, timeAgo } from "../format";

/** Exact times, plus why "last read" can be older than the truth. */
export function datesTooltip(dates: FileDates | undefined): string | undefined {
  if (!dates) return undefined;
  const lines: string[] = [];
  if (dates.createdAt) lines.push(`Created ${formatDateTime(dates.createdAt)}`);
  if (dates.lastReadAt) {
    lines.push(`Last read ${formatDateTime(dates.lastReadAt)}`);
    lines.push("Your system does not record every read, so it may have been read more recently.");
  }
  return lines.join("\n") || undefined;
}

/** "Created 21 Jun 2024 · Last read 8 months ago". The space is kept while dates load, so rows do not jump. */
export function FileDatesLine({ dates, short = false, hiddenCount = 0 }: { dates: FileDates | undefined; short?: boolean; hiddenCount?: number }) {
  const parts: string[] = [];
  if (dates?.createdAt) parts.push(`Created ${formatDate(dates.createdAt)}`);
  if (dates?.lastReadAt) parts.push(`${short ? "Read" : "Last read"} ${timeAgo(dates.lastReadAt)}`);
  return (
    <div className="file-dates" title={datesTooltip(dates)}>
      {parts.join(" · ") || "\u00a0"}
      {hiddenCount ? (
        <span className="hidden-inside">
          <LockIcon size={11} /> {hiddenCount} hidden inside
        </span>
      ) : null}
    </div>
  );
}
