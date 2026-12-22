import { useEffect, useRef, useState } from "react";
import type { ScanNode, TrashJob } from "./types";
import * as api from "./api";

/**
 * An item sent to Trash that the folder data on screen still includes. It is
 * hidden and its size taken off, from the click until a fetch made after the
 * server took it out of the scan ("applied") arrives without it. "committed"
 * means it is in Trash but the scan could not be updated (it was running).
 */
interface PendingItem {
  jobId: string | null;
  size: number;
  state: "pending" | "committed" | "applied";
}
type PendingItems = Map<string, PendingItem>;

export interface TrashToast {
  jobId: string;
  name: string;
  size: number;
  committed: boolean;
}

function isInside(target: string, dir: string): boolean {
  if (target === dir || !target.startsWith(dir)) return false;
  const next = target[dir.length];
  return dir.endsWith("/") || dir.endsWith("\\") || next === "/" || next === "\\";
}

function withoutPaths(current: PendingItems, keep: (path: string, entry: PendingItem) => boolean): PendingItems {
  let next: PendingItems | null = null;
  for (const [path, entry] of current) {
    if (keep(path, entry)) continue;
    next ??= new Map(current);
    next.delete(path);
  }
  return next ?? current;
}

/**
 * A folder as it will be: pending items are gone, and their size is off every
 * folder that holds them (trash deep, then go Up).
 */
export function withoutPending(
  items: ReadonlyMap<string, { size: number }>,
  node: ScanNode | null,
  children: ScanNode[]
): { node: ScanNode | null; children: ScanNode[] } {
  if (!items.size) return { node, children };
  const bytesInside = (folder: string) => [...items].reduce((sum, [path, item]) => sum + (isInside(path, folder) ? item.size : 0), 0);
  const shown = children
    .filter((child) => !items.has(child.path))
    .map((child) => (child.kind === "directory" ? { ...child, size: Math.max(0, child.size - bytesInside(child.path)) } : child))
    .sort((a, b) => b.size - a.size);
  if (!node) return { node, children: shown };
  const size = Math.max(0, node.size - bytesInside(node.path));
  const totalChildren = Math.max(0, node.totalChildren - (children.length - shown.length));
  return { node: { ...node, size, totalChildren }, children: shown };
}

/** Moving items to Trash from a folder view: hides them at once, offers undo, and follows the server's updates. */
export function usePendingTrash(scanId: string | undefined, trashEvent: TrashJob | null, onApplied: () => void) {
  const [items, setItems] = useState<PendingItems>(new Map());
  const itemsRef = useRef(items);
  itemsRef.current = items;
  const [toast, setToast] = useState<TrashToast | null>(null);
  // Bytes this view has sent to Trash and the server has committed.
  const [trashedBytes, setTrashedBytes] = useState(0);

  const trash = async (item: ScanNode) => {
    if (!scanId) return;
    const { path, name, size } = item;
    setItems((current) => new Map(current).set(path, { jobId: null, size, state: "pending" }));
    try {
      const job = await api.trashPaths(scanId, [path]);
      setItems((current) => (current.has(path) ? new Map(current).set(path, { jobId: job.id, size, state: "pending" }) : current));
      setToast({ jobId: job.id, name, size, committed: false });
    } catch {
      // Restore the row if the request was rejected.
      setItems((current) => withoutPaths(current, (other) => other !== path));
    }
  };

  const undo = async () => {
    if (!toast) return;
    setToast(null);
    const isUndone = await api.undoTrash(toast.jobId).catch(() => true);
    if (isUndone) {
      setItems((current) => withoutPaths(current, (_path, item) => item.jobId !== toast.jobId));
    } else {
      // Too late, it is going to Trash: keep it hidden and bring the toast
      // back so the commit update can show what was freed.
      const isMoving = [...itemsRef.current.values()].some((item) => item.jobId === toast.jobId && item.state === "pending");
      setToast({ ...toast, committed: !isMoving });
    }
  };

  useEffect(() => {
    const job = trashEvent;
    if (!job || job.scanId !== scanId) return;
    const affected = [...itemsRef.current].filter(([, item]) => item.jobId === job.id && item.state === "pending");
    if (!affected.length) return;
    if (job.status === "committed") {
      const state = job.freedBytes === null ? "committed" : "applied";
      setItems((current) => new Map([...current, ...affected.map(([path, item]) => [path, { ...item, state }] as const)]));
      setTrashedBytes((total) => total + (job.freedBytes ?? affected.reduce((sum, [, item]) => sum + item.size, 0)));
      setToast((current) => (current?.jobId === job.id ? { ...current, size: job.freedBytes ?? current.size, committed: true } : current));
      if (job.freedBytes !== null) onApplied();
    } else if (job.status === "cancelled" || job.status === "failed") {
      setItems((current) => withoutPaths(current, (_path, item) => item.jobId !== job.id));
      setToast((current) => (current?.jobId === job.id ? null : current));
    }
  }, [trashEvent]);

  // Dismiss the toast a few seconds after the trash commits; the long
  // fallback covers a commit update that never arrives.
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(
      () => setToast((current) => (current?.jobId === toast.jobId ? null : current)),
      toast.committed ? 5000 : 15000
    );
    return () => clearTimeout(timer);
  }, [toast]);

  /** Call when folder data arrives: it was fetched after every applied item was taken out of the scan. */
  const forgetApplied = () => setItems((current) => withoutPaths(current, (_path, item) => item.state !== "applied"));

  const bytesWhere = (test: (item: PendingItem) => boolean) => [...items.values()].reduce((sum, item) => sum + (test(item) ? item.size : 0), 0);

  return {
    trash,
    undo,
    toast,
    applyTo: (node: ScanNode | null, children: ScanNode[]) => withoutPending(items, node, children),
    forgetApplied,
    /** Still counted in the scan's total: scan:update takes applied items out of it. */
    bytesStillInTotal: bytesWhere((item) => item.state !== "applied"),
    movedBytes: trashedBytes + bytesWhere((item) => item.state === "pending")
  };
}
