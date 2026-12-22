import { useCallback, useState } from "react";

/** A set of paths that is changed by whole groups. */
export function usePaths() {
  const [paths, setPaths] = useState<ReadonlySet<string>>(new Set());
  const add = useCallback((added: string[]) => setPaths((current) => new Set([...current, ...added])), []);
  const remove = useCallback((removed: string[]) => {
    const gone = new Set(removed);
    setPaths((current) => new Set([...current].filter((path) => !gone.has(path))));
  }, []);
  const clear = useCallback(() => setPaths(new Set()), []);
  return { paths, add, remove, clear };
}
