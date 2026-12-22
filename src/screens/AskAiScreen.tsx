import { useEffect, useState } from "react";
import * as api from "../api";
import { CheckIcon, CloseIcon, CopyIcon } from "../components/icons";

/** Lets an AI app on this computer read the scan, through a message the user pastes into it. */
export function AskAiScreen() {
  /** What the user pastes into an AI app; null while none may read scans. */
  const [message, setMessage] = useState<string | null>(null);
  const [isCopied, setIsCopied] = useState(false);
  const [mayDelete, setMayDelete] = useState(false);
  const [isTextShown, setIsTextShown] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = (answer: Promise<string | null>, copied: boolean) => {
    setError(null);
    answer.then(
      (next) => {
        setMessage(next);
        setIsCopied(copied);
      },
      (caught: Error) => setError(caught.message)
    );
  };
  useEffect(() => {
    load(api.getAgentMessage(), false);
    api.getAgentsMayTrash().then(setMayDelete, () => {});
  }, []);

  // The message says whether AI may delete, so an older copy of it is out of date.
  const changeMayDelete = (may: boolean) => {
    setMayDelete(may);
    load(
      api.letAgentsTrash(may).then(() => api.getAgentMessage()),
      false
    );
  };
  const stop = () => {
    setMayDelete(false);
    load(api.stopAgents(), false);
  };

  // With the real key in it, so that copying by hand works too.
  const showText = () => {
    if (!message) load(api.allowAgents(false), false);
    setIsTextShown(true);
  };

  const copyButton = (
    <button type="button" className={`ask-ai-btn ${isCopied ? "copied" : ""}`} onClick={() => load(api.allowAgents(true), true)}>
      {isCopied ? <CheckIcon size={20} /> : <CopyIcon size={20} />}
      {isCopied ? "Copied! Now paste it into your AI app" : "Copy message for AI"}
    </button>
  );
  return (
    <div className="ask-ai">
      <h1>Let AI tell you what to delete</h1>
      <ol className="ask-ai-steps">
        <li>
          <i>{isCopied ? <CheckIcon size={15} /> : 1}</i>
          <span>Press the button below</span>
        </li>
        <li className={isCopied ? "now" : ""}>
          <i>2</i>
          <span>
            Paste it into Claude Code, Codex or Cursor
            <small>The app on this computer, not the website. In the Claude app, open the Code tab.</small>
          </span>
        </li>
        <li>
          <i>3</i>
          <span>It looks at your scan and tells you what is safe to delete</span>
        </li>
        <li>
          <i>4</i>
          <label>
            <span>
              Let AI delete files for you
              <small>{mayDelete ? "Bytescape asks you first, every time. Files go to Trash." : "Off. You delete the files yourself."}</small>
              <small className="risk">AI can make mistakes. Check the files before you delete them. You use this at your own risk.</small>
            </span>
            <input type="checkbox" role="switch" checked={mayDelete} onChange={(event) => changeMayDelete(event.target.checked)} />
            <span className={`switch ${mayDelete ? "on" : ""}`}>
              <span className="switch-knob" />
            </span>
          </label>
        </li>
      </ol>
      {copyButton}
      {error ? <div className="storage-modal-error">{error}</div> : null}
      <p>AI sees names, sizes and dates, never what is inside your files. Its access ends when you close Bytescape.</p>
      <div>
        <button type="button" className="ask-ai-link" onClick={showText}>
          See what gets copied
        </button>
        {message ? (
          <button type="button" className="ask-ai-link" onClick={stop}>
            Turn off AI access
          </button>
        ) : null}
      </div>

      {isTextShown && message ? (
        <div className="modal-backdrop" onClick={() => setIsTextShown(false)}>
          <div className="ask-ai-text" role="dialog" aria-label="What gets copied" onClick={(event) => event.stopPropagation()}>
            <div>
              <b>This is everything that gets copied</b>
              <button type="button" className="icon-btn" title="Close" onClick={() => setIsTextShown(false)}>
                <CloseIcon />
              </button>
            </div>
            <pre>{message}</pre>
            {copyButton}
          </div>
        </div>
      ) : null}
    </div>
  );
}
