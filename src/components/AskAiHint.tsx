import { AskAiIcon, CloseIcon } from "./icons";

interface AskAiHintProps {
  onOpen: () => void;
  onDismiss: () => void;
}

/** Points people who are unsure to the AI app they may already have. */
export function AskAiHint({ onOpen, onDismiss }: AskAiHintProps) {
  return (
    <div className="ask-ai-hint">
      <span className="ask-ai-hint-icon">
        <AskAiIcon size={20} />
      </span>
      <div className="ask-ai-hint-text">
        <b>Not sure what to delete?</b>
        <span>Let AI look at your scan and tell you what is safe.</span>
      </div>
      <button type="button" className="ask-ai-hint-btn" onClick={onOpen}>
        Ask AI
      </button>
      <button type="button" className="ask-ai-hint-close" title="Don't show this again" onClick={onDismiss}>
        <CloseIcon />
      </button>
    </div>
  );
}
