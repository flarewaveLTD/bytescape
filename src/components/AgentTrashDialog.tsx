import { useEffect, useRef, useState } from "react";
import type { TrashRequest } from "../types";
import * as api from "../api";
import { formatBytes } from "../format";
import { FolderIcon } from "./icons";

/** It can come up in the middle of a click meant for something else. */
const READING_MS = 1000;

/** An AI app wants to delete something: nothing happens until the user says yes. */
export function AgentTrashDialog({ request }: { request: TrashRequest }) {
  const [isReady, setIsReady] = useState(false);
  const [isMoving, setIsMoving] = useState(false);
  const noButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    noButton.current?.focus();
    const timer = setTimeout(() => setIsReady(true), READING_MS);
    return () => clearTimeout(timer);
  }, []);

  const answer = (yes: boolean) => {
    if (isMoving) return;
    setIsMoving(yes);
    void api.answerTrash(request.id, yes).catch(() => setIsMoving(false));
  };
  const count = request.items.length;
  return (
    <div className="modal-backdrop" onKeyDown={(event) => event.key === "Escape" && answer(false)}>
      <div className="agent-trash" role="alertdialog" aria-labelledby="agent-trash-title" aria-describedby="agent-trash-text">
        <h2 id="agent-trash-title">
          AI wants to delete {count === 1 ? "this" : `these ${count} items`} ({formatBytes(request.bytes)})
        </h2>
        <p id="agent-trash-text">
          They go to Trash, so you can still put them back. <span className="risk">AI can make mistakes. Check each one.</span>
        </p>
        <ul>
          {request.items.map((item) => (
            <li key={item.path}>
              <span>
                {item.name}
                <small>
                  {item.kind === "directory" ? "Whole folder: " : ""}
                  {item.path}
                </small>
              </span>
              <span className="agent-trash-size mono">{formatBytes(item.size)}</span>
              <button type="button" className="icon-btn" title={`Show ${item.name}`} onClick={() => void api.openInFolder(item.path).catch(() => {})}>
                <FolderIcon />
              </button>
            </li>
          ))}
        </ul>
        <div className="agent-trash-actions">
          <button type="button" ref={noButton} disabled={isMoving} onClick={() => answer(false)}>
            No, keep {count === 1 ? "it" : "them"}
          </button>
          <button type="button" className="yes" disabled={!isReady || isMoving} onClick={() => answer(true)}>
            {isMoving ? "Moving…" : "Move to Trash"}
          </button>
        </div>
      </div>
    </div>
  );
}
