import { Check, Copy } from "lucide-react";
import { useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Button } from "../../components/ui/Button";
import type { Message } from "../../types";

export function MessageBubble({ message }: { message: Message }) {
  const [copied, setCopied] = useState(false);
  const [openedSource, setOpenedSource] = useState<string | null>(null);
  const sources = message.citations ?? [];
  const citedContent = message.content.replace(/\[(D\d+)\]/g, (original, label: string) => sources.some(s => s.label === label) ? `[${label}](#source-${message.id}-${label})` : original);
  const copy = async () => {
    await navigator.clipboard.writeText(message.content);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  if (message.role === "user") {
    return (
      <div className="ml-auto max-w-[78%] rounded-[22px] rounded-br-md bg-ink px-5 py-3.5 text-[15px] leading-6 text-canvas">
        {message.imageName && <p className="mb-1 text-xs opacity-70">Image: {message.imageName}</p>}
        {message.content}
      </div>
    );
  }

  return (
    <article className="group relative max-w-3xl text-[15px] leading-7 text-ink">
      {Boolean(message.reasoning) && <details className="mb-4 rounded-xl border border-line bg-panel/60 text-sm leading-6">
        <summary className="cursor-pointer select-none px-4 py-2.5 font-medium text-muted hover:text-ink">
          {message.status === "streaming" && !message.content ? "Thinking…" : "Show thinking"}
        </summary>
        <div className="max-h-72 overflow-y-auto whitespace-pre-wrap break-words border-t border-line px-4 py-3 text-muted">{message.reasoning}</div>
      </details>}
      <div className="prose-local">
        <ReactMarkdown remarkPlugins={[remarkGfm]} components={{
          img: ({ alt }) => <span>[Image not loaded: {alt}]</span>,
          a: ({ href, children }) => {
            const source = sources.find(s => href === `#source-${message.id}-${s.label}`);
            return source ? <button className="text-accent underline" onClick={() => setOpenedSource(source.label)}>{children}</button> : <a href={href} rel="noreferrer">{children}</a>;
          },
        }}>{citedContent || (message.status === "streaming" && !message.reasoning ? "▍" : "")}</ReactMarkdown>
      </div>
      {sources.length > 0 && <div aria-label="Document sources" className="mt-3 space-y-2 text-xs leading-5">
        <p className="text-muted">Retrieved evidence · check excerpts against the answer</p>
        {sources.map(source => <details key={source.label} id={`source-${message.id}-${source.label}`} open={openedSource === source.label} onToggle={event => { if (event.currentTarget.open) setOpenedSource(source.label); else if (openedSource === source.label) setOpenedSource(null); }} className="rounded-xl border border-line p-3">
          <summary className="cursor-pointer">[{source.label}] {source.name} · {source.locator}</summary>
          <blockquote className="mt-2 whitespace-pre-wrap break-words">{source.excerpt}</blockquote>
          <p className="mt-2 break-all text-[10px] text-muted">Imported file SHA-256: {source.sha256}</p>
          <p className="text-muted">Saved excerpt from the imported version; later edits to your original file are not reflected here.</p>
        </details>)}
      </div>}
      {message.status !== "streaming" && (
        <Button variant="ghost" size="icon" className="mt-2 opacity-0 group-hover:opacity-100" onClick={copy} aria-label="Copy response">
          {copied ? <Check size={15} /> : <Copy size={15} />}
        </Button>
      )}
    </article>
  );
}
