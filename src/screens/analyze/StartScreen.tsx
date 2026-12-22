import { useState, type ReactNode } from "react";
import * as api from "../../api";
import { DiskIcon, FolderIcon, HomeIcon } from "../../components/icons";
import { formatBytes } from "../../format";
import type { StartPlace } from "../../types";

interface StartScreenProps {
  /** null while the disks are being asked. */
  places: StartPlace[] | null;
  starting: boolean;
  /** Why the last scan could not start. */
  error: string | null;
  onStart: (folder: string) => void;
  hiddenFolders: ReactNode;
}

/** A disk this full is worth a warning. */
const NEARLY_FULL = 0.9;

function PlaceCard({ place, selected, onSelect }: { place: StartPlace; selected: boolean; onSelect: () => void }) {
  const isHome = place.kind === "home";
  const used = place.totalBytes ? 1 - place.freeBytes / place.totalBytes : 0;
  const space = `${formatBytes(place.freeBytes)} free of ${formatBytes(place.totalBytes)}`;
  return (
    <button type="button" role="radio" aria-checked={selected} className={`start-place ${selected ? "selected" : ""}`} onClick={onSelect}>
      <span className="start-place-icon">{isHome ? <HomeIcon /> : <DiskIcon />}</span>
      <span className="start-place-body">
        <span className="start-place-name">
          {place.name} {place.label ? <span>{place.label}</span> : null}
        </span>
        <span className={`start-place-sub ${isHome ? "mono" : ""}`}>{isHome ? place.path : space}</span>
        <span className="start-place-bar">
          <span className={used >= NEARLY_FULL ? "full" : ""} style={{ width: `${used * 100}%` }} />
        </span>
        {isHome ? <span className="start-place-sub">Disk: {space}</span> : null}
      </span>
    </button>
  );
}

/** Shown until there is a scan: where to start. */
export function StartScreen({ places, starting, error, onStart, hiddenFolders }: StartScreenProps) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const place = places?.find((item) => item.path === chosen) ?? places?.[0];
  const isBusy = starting || picking;

  const chooseFolder = async () => {
    setPicking(true);
    try {
      const folder = await api.pickFolder("Choose a folder to scan");
      if (folder) onStart(folder);
    } finally {
      setPicking(false);
    }
  };

  return (
    <div className="start-screen">
      <h1>What&rsquo;s eating your disk?</h1>
      <p>
        {!places ? "Looking for your disks…" : place?.kind === "disk" ? "Pick the disk to look into." : "Start with your home folder. It holds your files, and usually most of the space."}
      </p>
      <div className={`start-places ${places && places.length > 1 ? "several" : ""}`} role="radiogroup" aria-label="Where to start">
        {places ? null : <div className="start-place-loading" />}
        {places?.map((item) => (
          <PlaceCard key={item.path} place={item} selected={item === place} onSelect={() => setChosen(item.path)} />
        ))}
      </div>
      <div className="start-actions">
        <button type="button" className="btn-primary" disabled={!place || isBusy} onClick={() => place && onStart(place.path)}>
          {place?.kind === "disk" ? `Scan ${place.name}` : places ? "Scan home folder" : "Scan"}
        </button>
        <button type="button" className="start-other" disabled={isBusy} onClick={() => void chooseFolder()}>
          <FolderIcon size={19} /> Choose another folder…
        </button>
      </div>
      {error ? <div className="scan-error">{error}</div> : null}
      {hiddenFolders ? <div className="start-access">{hiddenFolders}</div> : null}
    </div>
  );
}
