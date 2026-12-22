export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const exp = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, exp);
  const digits = value >= 100 || exp === 0 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[exp]}`;
}

export function normalizeExtension(value: string): string {
  return String(value || "").trim().toLowerCase().replace(/^\./, "");
}

export function formatDate(time: number): string {
  return new Date(time).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

export function formatDateTime(time: number): string {
  return new Date(time).toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

/** "today", "3 days ago", "8 months ago". Counts calendar days, so last night is "yesterday". */
export function timeAgo(time: number, now = Date.now()): string {
  const midnight = (value: number) => new Date(value).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(now) - midnight(time)) / (24 * 60 * 60 * 1000));
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  const ago = (count: number, unit: string) => `${count} ${unit}${count === 1 ? "" : "s"} ago`;
  if (days < 31) return ago(days, "day");
  if (days < 365) return ago(Math.floor(days / 30.44) || 1, "month");
  return ago(Math.floor(days / 365.25) || 1, "year");
}

/** How many `--folder-…` colours there are. */
const FOLDER_COLORS = 9;

export function paletteColor(index: number): string {
  return `var(--folder-${index % FOLDER_COLORS})`;
}

const CATEGORY_COLORS: Record<string, string> = {
  images: "var(--folder-0)",
  videos: "var(--folder-1)",
  audio: "var(--folder-3)",
  archives: "var(--folder-2)",
  documents: "var(--folder-6)",
  code: "var(--folder-5)",
  data: "var(--folder-7)",
  apps: "var(--folder-4)",
  other: "var(--folder-8)"
};

export function categoryColor(category: string): string {
  return CATEGORY_COLORS[category] || "var(--folder-8)";
}
