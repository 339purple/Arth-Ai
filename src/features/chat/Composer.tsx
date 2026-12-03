import { ArrowUp, Globe, Paperclip, Square } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Button } from "../../components/ui/Button";

export function Composer({
  generating,
  disabled,
  webAvailable = true,
  webActive = false,
  onToggleWeb,
  onSend,
  onStop,
  onAttach,
}: {
  generating: boolean;
  disabled?: boolean;
  webAvailable?: boolean;
  webActive?: boolean;
  onToggleWeb?: () => void;
  onSend: (value: string, useWeb?: boolean) => Promise<void>;
  onStop: () => void;
  onAttach: () => void;
}) {
  const [value, setValue] = useState("");
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (!ref.current) return;
    ref.current.style.height = "auto";
    ref.current.style.height = `${Math.min(ref.current.scrollHeight, 180)}px`;
  }, [value]);

  const send = async () => {
    const text = value.trim();
    if (!text || generating || disabled) return;
    setValue("");
    try {
      if (webActive) {
        await onSend(text, true);
      } else {
        await onSend(text);
      }
    }
    catch { setValue(current => current || text); }
  };
  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void send();
    }
  };

  return (
    <div className="rounded-[22px] border border-line bg-panel/95 p-2 shadow-[0_12px_48px_rgba(0,0,0,.08)] backdrop-blur-xl focus-within:border-muted/50">
      <textarea
        ref={ref}
        value={value}
        onChange={(event) => setValue(event.target.value)}
        onKeyDown={keyDown}
        rows={1}
        disabled={disabled}
        placeholder={disabled ? "Install a model to start chatting" : "Ask anything privately…"}
        className="max-h-44 min-h-12 w-full resize-none bg-transparent px-3 py-3 text-[15px] text-ink outline-none placeholder:text-muted/70"
      />
      <div className="flex items-center justify-between px-1 pb-1">
        <div className="flex items-center gap-1">
          <Button variant="ghost" size="icon" aria-label="Conversation attachments" title="Manage local images and documents" onClick={onAttach} disabled={generating}>
            <Paperclip size={18} />
          </Button>
          {webAvailable && onToggleWeb && (
            <Button
              variant="ghost"
              size="icon"
              aria-label="Toggle web research"
              title={webActive ? "Web research active (click to disable)" : "Web research off (click to search & read web sources)"}
              onClick={onToggleWeb}
              disabled={generating}
              className={webActive ? "bg-accent/15 text-accent hover:bg-accent/20" : "text-muted hover:text-ink"}
            >
              <Globe size={18} />
            </Button>
          )}
        </div>
        {generating ? (
          <Button size="icon" onClick={onStop} aria-label="Stop generation"><Square size={14} fill="currentColor" /></Button>
        ) : (
          <Button size="icon" disabled={!value.trim() || disabled} onClick={() => void send()} aria-label="Send message"><ArrowUp size={19} /></Button>
        )}
      </div>
    </div>
  );
}
