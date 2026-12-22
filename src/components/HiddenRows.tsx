import { useState } from "react";
import * as api from "../api";
import type { HiddenFolders, ScanNode } from "../types";
import { LockIcon } from "./icons";

const SHOWN = 5;

/** The folders here that the system protects, below those with a size. Finder may open them. */
export function HiddenRows({ items, hidden }: { items: ScanNode[]; hidden: HiddenFolders | null }) {
  const [showAll, setShowAll] = useState(false);
  const nameOf = (path: string) => hidden?.places.find((place) => place.path === path)?.name;
  const shown = showAll ? items : items.slice(0, SHOWN);
  const more = items.length - shown.length;
  return (
    <>
      {shown.map((item) => {
        const known = nameOf(item.path);
        return (
          <button key={item.path} type="button" className="hidden-row" title={`Show in Finder\n${item.path}`} onClick={() => void api.openInFolder(item.path)}>
            <LockIcon size={14} />
            <span>
              <b>{item.name}</b>
              {known && known !== item.name ? <small>{known}</small> : null}
            </span>
            <em>Hidden by macOS</em>
          </button>
        );
      })}
      {more > 0 ? (
        <button type="button" className="hidden-row" onClick={() => setShowAll(true)}>
          <LockIcon size={14} />
          <span>{more} more hidden folders</span>
        </button>
      ) : null}
    </>
  );
}
