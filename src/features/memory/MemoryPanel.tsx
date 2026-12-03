import { useCallback, useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop, isTauri } from "../../lib/desktop";
import type { DownloadEvent, MemoryStatus, SavedMemory } from "../../types";

export function MemoryPanel() {
  const [items, setItems] = useState<SavedMemory[]>([]);
  const [status, setStatus] = useState<MemoryStatus | null>(null);
  const [draft, setDraft] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [download, setDownload] = useState<DownloadEvent | null>(null);
  const refresh = useCallback(async () => {
    const [memories, nextStatus] = await Promise.all([desktop.memories(), desktop.memoryStatus()]);
    setItems(memories); setStatus(nextStatus);
  }, []);
  useEffect(() => {
    void refresh().catch(e => setError(String(e)));
    const listener = desktop.onModelProgress(event => {
      if (event.modelId !== "bge-small-en-v1.5-q8") return;
      setDownload(event);
      if (event.state === "installed") void refresh().catch(e => setError(String(e)));
    });
    return () => { void listener.then(fn => fn()); };
  }, [refresh]);
  const run = async (action: () => Promise<unknown>) => {
    setBusy(true); setError(null);
    try { await action(); await refresh(); }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    finally { setBusy(false); }
  };
  return <div className="mt-7 space-y-5">
    {!isTauri() && <p className="rounded-xl border border-line p-3 text-xs text-muted">Browser preview: facts use browser storage. Local indexing and retrieval require the desktop app.</p>}
    {error && <p role="alert" className="rounded-xl bg-red-500/10 p-3 text-sm text-red-400">{error}</p>}
    <div className="rounded-2xl border border-line bg-panel p-5 space-y-4">
      <label className="flex items-start gap-3"><input type="checkbox" className="mt-1" checked={status?.enabled ?? false} disabled={busy || !status} onChange={e => void run(() => desktop.setMemorySettings(e.target.checked, status?.automatic ?? false))}/><span><strong className="text-sm">Use memory</strong><span className="mt-1 block text-xs leading-5 text-muted">Relevant facts follow you across chats and model switches. Turning this off stops automatic saving and retrieval without deleting facts.</span></span></label>
      <label className="flex items-start gap-3"><input type="checkbox" className="mt-1" checked={status?.automatic ?? false} disabled={busy || !status?.enabled} onChange={e => void run(() => desktop.setMemorySettings(status?.enabled ?? false, e.target.checked))}/><span><strong className="text-sm">Automatically remember useful facts</strong><span className="mt-1 block text-xs leading-5 text-muted">Recognizes direct English declarations such as “My project is called Atlas” and “I prefer short answers.” Review saved facts below; sensitive-data filtering is not comprehensive.</span></span></label>
    </div>
    <div className="flex items-center gap-4 rounded-2xl border border-accent/20 bg-accent/5 p-4"><div className="flex-1"><p className="text-sm font-medium">Local memory engine</p><p className="mt-1 text-xs leading-5 text-muted">{status?.modelInstalled ? `${status.indexed} of ${status.total} facts indexed · English semantic search` : "One-time 36.8 MB download. No cloud inference or account."}</p>{download && download.state !== "installed" && <p role="status" className="text-xs text-muted mt-2">{download.state === "error" ? download.error : `${download.state} · ${Math.round(download.downloadedBytes / download.totalBytes * 100)}%`}</p>}</div>{status?.modelInstalled ? <Button size="sm" variant="outline" disabled={busy || !status.enabled} onClick={() => void run(() => desktop.indexMemories())}>{busy ? "Working…" : "Index facts"}</Button> : download?.state === "downloading" ? <Button size="sm" variant="outline" onClick={() => void run(() => desktop.pauseModel("bge-small-en-v1.5-q8"))}>Pause</Button> : <Button size="sm" disabled={busy || download?.state === "verifying"} onClick={() => void run(async () => setDownload(await desktop.installModel("bge-small-en-v1.5-q8")))}>{download?.state === "paused" ? "Resume" : "Install"}</Button>}</div>
    <form className="rounded-2xl border border-line p-4" onSubmit={e => { e.preventDefault(); void run(async () => { if (editing) await desktop.updateMemory(editing, draft); else await desktop.addMemory(draft); setDraft(""); setEditing(null); }); }}>
      <label htmlFor="memory-fact" className="text-sm font-medium">{editing ? "Edit saved fact" : "Add a fact"}</label>
      <textarea id="memory-fact" value={draft} maxLength={500} onChange={e => setDraft(e.target.value)} placeholder="My project is called Atlas." className="mt-3 min-h-20 w-full resize-y rounded-xl border border-line bg-panel p-3 text-sm outline-none focus:border-accent/50"/>
      <div className="mt-2 flex justify-end gap-2">{editing && <Button type="button" variant="ghost" size="sm" onClick={() => { setEditing(null); setDraft(""); }}>Cancel</Button>}<Button size="sm" disabled={busy || !draft.trim()}>Save fact</Button></div>
    </form>
    <div className="flex items-center justify-between"><h3 className="text-sm font-semibold">Saved facts ({items.length})</h3><Button size="sm" variant="ghost" disabled={busy || !items.length} onClick={() => { if (window.confirm("Delete all saved memories? This cannot be undone.")) void run(() => desktop.clearMemories()); }}>Clear all</Button></div>
    {items.length === 0 ? <div className="rounded-2xl border border-dashed border-line p-8 text-center text-sm text-muted">Nothing remembered yet. You control what stays.</div> : items.map(item => <div key={item.id} className="flex items-start gap-3 rounded-2xl border border-line bg-panel p-4"><div className="min-w-0 flex-1"><p className="whitespace-pre-wrap break-words text-sm">{item.content}</p><p className="mt-2 text-[11px] text-muted">{item.category} · {item.indexed ? "Ready for retrieval" : "Awaiting local indexing"}</p></div><Button variant="ghost" size="sm" disabled={busy} onClick={() => { setEditing(item.id); setDraft(item.content); }}>Edit</Button><Button variant="ghost" size="sm" disabled={busy} onClick={() => { if (window.confirm("Delete this saved fact?")) void run(() => desktop.deleteMemory(item.id)); }}>Delete</Button></div>)}
    <p className="text-xs leading-5 text-muted">Deleting a conversation does not delete its saved memories. Temporary chats never read or create memories.</p>
  </div>;
}
