import { useEffect, useRef, useState } from "react";
import type { FileDates } from "./types";
import { getFileDates } from "./api";

/** One call answers this many; see MAX_PATHS in core/src/dates.rs. */
const PATHS_PER_CALL = 200;

const NONE: ReadonlyMap<string, FileDates> = new Map();

/** Dates for the paths on screen, fetched as rows appear and kept for the scan. */
export function useFileDates(scanId: string | undefined, paths: string[]): ReadonlyMap<string, FileDates> {
  const [dates, setDates] = useState(NONE);
  const requested = useRef(new Set<string>());

  useEffect(() => {
    requested.current = new Set();
    setDates(NONE);
  }, [scanId]);

  const key = paths.join("\n");
  useEffect(() => {
    const missing = paths.filter((item) => !requested.current.has(item));
    if (!scanId || !missing.length) return;
    const asked = requested.current;
    for (const item of missing) asked.add(item);
    for (let start = 0; start < missing.length; start += PATHS_PER_CALL) {
      const part = missing.slice(start, start + PATHS_PER_CALL);
      getFileDates(scanId, part)
        .then((found) => {
          // A different scan was opened meanwhile.
          if (requested.current !== asked) return;
          setDates((current) => new Map([...current, ...found.map((item) => [item.path, item] as const)]));
        })
        .catch(() => {
          // Dates are an extra; let the next change of rows ask again.
          for (const item of part) asked.delete(item);
        });
    }
  }, [scanId, key]);

  return dates;
}
