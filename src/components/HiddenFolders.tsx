import { useState } from "react";
import * as api from "../api";
import { formatBytes } from "../format";
import type { HiddenFolders as Hidden } from "../types";
import { LockIcon } from "./icons";

const SHOWN = 6;

/** What macOS does not let the app read, and how to change it. Without `hidden` it is not known yet what a scan will miss. */
export function HiddenFolders({ hidden }: { hidden: Hidden | null }) {
  const [isAsked, setIsAsked] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const places = hidden?.places ?? [];
  const shown = showAll ? places : places.slice(0, SHOWN);
  const more = places.length - shown.length;
  const title = !hidden ? "Let Bytescape see everything" : hidden.atLeastBytes ? `At least ${formatBytes(hidden.atLeastBytes)} is missing here` : "Some folders are missing here";
  return (
    <section className="hidden-folders">
      <span className="hidden-folders-icon">
        <LockIcon size={20} />
      </span>
      <div className="hidden-folders-text">
        <b>{title}</b>
        {isAsked ? (
          <ol>
            <li>Switch on <b>Bytescape</b> in the settings that just opened.</li>
            <li>Quit Bytescape and open it again.</li>
            <li>{hidden ? "Scan again." : "Start the scan."}</li>
          </ol>
        ) : !hidden ? (
          <span>macOS hides some folders, like iPhone backups, Mail and Messages. Without access, a scan misses them.</span>
        ) : (
          <>
            <span>macOS doesn&rsquo;t let Bytescape look into:</span>
            <ul>
              {shown.map((place) => (
                <li key={place.name}>
                  <button type="button" title={`Show in Finder\n${place.path}`} onClick={() => void api.openInFolder(place.path)}>
                    {place.name}
                  </button>
                </li>
              ))}
              {more > 0 ? (
                <li className="more">
                  <button type="button" onClick={() => setShowAll(true)}>
                    {more} more
                  </button>
                </li>
              ) : null}
            </ul>
          </>
        )}
      </div>
      <button
        type="button"
        className="hidden-folders-btn"
        onClick={() => {
          setIsAsked(true);
          void api.openPrivacySettings();
        }}
      >
        {isAsked ? "Open settings again" : "Allow access"}
      </button>
    </section>
  );
}
