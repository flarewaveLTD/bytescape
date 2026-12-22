import { formatBytes } from "./format";
import type { ScanNode } from "./types";

/** Folders shown past the biggest ones, because protected folders are inside. */
const EXTRA_SHOWN = 6;

/** The biggest items, then those that lead to protected folders and would be cut off, as their size is not known. */
export function rowsToShow(items: ScanNode[], count: number): { rows: ScanNode[]; hidden: ScanNode[] } {
  const known = items.filter((item) => !item.isHidden);
  const leading = known.slice(count).filter((item) => item.hiddenCount > 0);
  return { rows: [...known.slice(0, count), ...leading.slice(0, EXTRA_SHOWN)], hidden: items.filter((item) => item.isHidden) };
}

/** Never "0 B" for a folder that only has things in it nobody could look at. */
export function sizeLabel(item: ScanNode): string {
  return item.size === 0 && item.hiddenCount > 0 ? "Size unknown" : formatBytes(item.size);
}

/** Why it can't go to Trash, if so: nobody should delete what they can't see. */
export function trashTitle(item: ScanNode): string {
  return item.hiddenCount > 0 ? "macOS hides some of what is inside, so it can't go to Trash from here" : `Move ${item.name} to Trash`;
}
