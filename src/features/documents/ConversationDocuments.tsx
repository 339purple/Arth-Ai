import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop, type LocalDocument, type DocumentSection } from "../../lib/desktop";

export function ConversationDocuments({ conversationId, disabled }: { conversationId: string; disabled: boolean }) {
  const [documents, setDocuments] = useState<LocalDocument[]>([]);
  const [model, setModel] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [chunk, setChunk] = useState(448);
  const [overlap, setOverlap] = useState(64);
  const [source, setSource] = useState<{ name: string; sections: DocumentSection[] } | null>(null);
  const [download, setDownload] = useState<string | null>(null);
  const dropAction = useRef<(paths: string[]) => void>(() => undefined);
  const refresh = useCallback(async () => {
    const [items, status] = await Promise.all([desktop.documents(conversationId), desktop.memoryStatus()]);
    setDocuments(items); setModel(status.modelInstalled);
  }, [conversationId]);
  useEffect(() => {
    void refresh().catch(e => setError(String(e)));
    const timer = window.setInterval(() => void refresh().catch(e => setError(String(e))), 1500);
    const stop = desktop.onModelProgress(event => {
      if (event.modelId === "bge-small-en-v1.5-q8") { setDownload(event.state); if (event.error) setError(event.error); void refresh().catch(e => setError(String(e))); }
    });
    const stopDrop = desktop.onDocumentDrop(paths => dropAction.current(paths));
    return () => { window.clearInterval(timer); void stop.then(clean => clean()); void stopDrop.then(clean => clean()); };
  }, [refresh]);
  const run = async (action: () => Promise<unknown>) => {
    setBusy(true); setError(null);
    try { await action(); } catch (e) { setError(String(e)); }
    finally { setBusy(false); await refresh().catch(e => setError(String(e))); }
  };
  const indexing = documents.some(d => d.status === "indexing");
  const locked = disabled || busy || indexing;
  const valid = Number.isInteger(chunk) && chunk >= 64 && chunk <= 480 && Number.isInteger(overlap) && overlap >= 0 && overlap <= chunk / 2;
  dropAction.current = paths => {
    if (locked || !valid) { setError("Wait for the current operation and check chunk settings before dropping a document."); return; }
    if (paths.length !== 1) { setError("Drop one document at a time."); return; }
    void run(() => desktop.importDocument(conversationId, paths[0], chunk, overlap));
  };
  return <section aria-label="Conversation documents" className="mb-3 max-h-80 space-y-3 overflow-y-auto rounded-2xl border border-line bg-panel p-4">
    <div className="flex items-center justify-between gap-3"><div><h3 className="text-sm font-semibold">Local documents</h3><p className="mt-1 text-xs text-muted">PDF · DOCX · TXT · Markdown · CSV · code</p></div><Button size="sm" disabled={locked || !valid} onClick={() => void run(() => desktop.chooseDocument(conversationId, chunk, overlap))}>Add document</Button></div>
    <p className="text-xs text-muted">Drop one document while this panel is open, or choose Add document. Up to 20 MiB per file, 1 MiB extracted text. Text-searchable PDFs only. DOCX body text and tables; no layout or embedded images. Originals are unchanged.</p>
    <details className="text-xs"><summary className="cursor-pointer">Chunk settings for new imports</summary><div className="mt-2 flex flex-wrap gap-3"><label>Chunk bytes <input aria-label="Chunk bytes" type="number" min={64} max={480} value={chunk} disabled={locked} onChange={e => setChunk(Number(e.target.value))} className="w-20 rounded border border-line bg-canvas px-2 py-1"/></label><label>Overlap bytes <input aria-label="Overlap bytes" type="number" min={0} max={Math.floor(chunk / 2)} value={overlap} disabled={locked} onChange={e => setOverlap(Number(e.target.value))} className="w-20 rounded border border-line bg-canvas px-2 py-1"/></label></div>{!valid && <p role="alert">Use 64–480 bytes; overlap must be at most half.</p>}</details>
    {!model && <div className="text-xs text-muted"><p>Document search needs the local BGE embedding model. Memory can remain disabled.</p><Button size="sm" variant="outline" disabled={locked || download === "downloading" || download === "verifying"} onClick={() => void run(async () => { const event = await desktop.installModel("bge-small-en-v1.5-q8"); setDownload(event.state); })}>Download embedding model (35 MB)</Button>{download && <span className="ml-2">{download}</span>}</div>}
    <p className="text-xs text-muted">Checked documents are searched for every question in this conversation. Index them first, or uncheck to continue without them.</p>
    {error && <p role="alert" className="text-xs text-red-400">{error}</p>}
    {busy && <p role="status" className="text-xs text-muted">Working locally… completed chunks are saved.</p>}
    {documents.map(doc => <div key={doc.id} className="space-y-2 rounded-xl border border-line p-3">
      <label className="flex items-center gap-2 text-xs"><input aria-label={`Include ${doc.name}`} type="checkbox" checked={doc.enabled} disabled={locked} onChange={e => void run(() => desktop.enableDocument(conversationId, doc.id, e.target.checked))}/><span className="min-w-0 flex-1 break-words">{doc.name}</span><span>{doc.indexed}/{doc.chunks} · {doc.status}</span></label>
      <div className="flex flex-wrap gap-2"><Button size="sm" variant="outline" disabled={locked || !model || (doc.status === "ready" && doc.indexed === doc.chunks)} onClick={() => void run(() => desktop.indexDocument(conversationId, doc.id))}>{doc.indexed ? "Resume indexing" : "Index locally"}</Button>{doc.status === "indexing" && <Button size="sm" variant="outline" onClick={() => void desktop.pauseDocument(conversationId, doc.id).catch(e => setError(String(e)))}>Pause</Button>}<Button size="sm" variant="ghost" onClick={() => void run(async () => setSource({ name: doc.name, sections: await desktop.documentSource(conversationId, doc.id) }))} disabled={locked}>View extracted text</Button><Button size="sm" variant="ghost" disabled={locked} onClick={() => { if (window.confirm("Remove this document and its index? Original files stay unchanged. Source excerpts saved with answers remain until the conversation is deleted.")) void run(async () => { await desktop.removeDocument(conversationId, doc.id); setSource(null); }); }}>Remove</Button></div>
    </div>)}
    {source && <div className="rounded-xl border border-line p-3"><div className="flex justify-between"><h4 className="text-xs font-medium">{source.name}</h4><button aria-label="Close extracted text" onClick={() => setSource(null)}>×</button></div>{source.sections.map((section, i) => <div key={i}><p className="mt-3 text-xs text-muted">{section.locator || "Source text"}</p><pre className="whitespace-pre-wrap break-words text-xs">{section.content}</pre></div>)}</div>}
  </section>;
}
