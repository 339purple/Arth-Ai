import { useCallback, useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop, type ImageAttachment, type OcrResult, type VisionStatus } from "../../lib/desktop";

export function ConversationImages({ conversationId, disabled, selectedId, onSelect }: { conversationId: string; disabled: boolean; selectedId?: string | null; onSelect?: (image: ImageAttachment | null) => void }) {
  const [images, setImages] = useState<ImageAttachment[]>([]);
  const [status, setStatus] = useState<VisionStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<{ id: string; name: string; value: OcrResult } | null>(null);
  const refresh = useCallback(async () => {
    const [items, available] = await Promise.all([desktop.images(conversationId), desktop.visionStatus()]);
    setImages(items); setStatus(available);
  }, [conversationId]);
  useEffect(() => { void refresh().catch(e => setError(String(e))); }, [refresh]);
  const run = async (action: () => Promise<unknown>) => {
    setBusy(true); setError(null);
    try { await action(); await refresh(); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    finally { setBusy(false); }
  };
  const locked = busy || disabled;
  const ready = status?.ocrRuntimeAvailable && status.ocrModelsAvailable;
  return <section aria-label="Conversation images" className="mb-3 max-h-80 space-y-3 overflow-y-auto rounded-2xl border border-line bg-panel p-4">
    <div className="flex items-center justify-between gap-3"><div><h3 className="text-sm font-semibold">Conversation images</h3><p className="mt-1 text-xs text-muted">Originals stay on this device · PNG/JPEG · up to 20 MB each</p></div><Button size="sm" disabled={locked} onClick={() => void run(() => desktop.chooseImage(conversationId))}>Add image</Button></div>
    {!ready && <p className="text-xs leading-5 text-muted">Images can be saved now. Reading text requires the bundled OpenCV/PaddleOCR runtime and models, which are not available in this build.</p>}
    {!status?.generalVisionAvailable && <p className="text-xs text-muted">General visual understanding requires both Qwen3-VL components in Settings. OCR-only questions can use the bundled text reader. Downloads never start automatically.</p>}
    {onSelect && <p className="text-xs text-muted">Select an image for chat, then ask your question below. Follow-ups re-analyze that original until you clear the selection.</p>}
    {error && <p role="alert" className="text-xs text-red-400">{error}</p>}
    {busy && <p role="status" className="text-xs text-muted">Working locally…</p>}
    {images.map(image => <div key={image.id} className="flex flex-wrap items-center gap-2 rounded-xl border border-line p-3"><span className="min-w-0 flex-1 truncate text-xs" title={image.originalName}>{image.originalName} · {(image.sizeBytes / 1024 / 1024).toFixed(1)} MB</span>{onSelect && <Button size="sm" variant="outline" aria-pressed={selectedId === image.id} disabled={locked} onClick={() => onSelect(selectedId === image.id ? null : image)}>{selectedId === image.id ? "Selected for chat" : "Use in chat"}</Button>}<Button size="sm" variant="outline" disabled={locked || !ready} onClick={() => void run(async () => setResult({ id: image.id, name: image.originalName, value: await desktop.readImage(conversationId, image.id) }))}>Read text</Button><Button size="sm" variant="ghost" disabled={locked} onClick={() => { if (window.confirm("Remove the app's copy of this image? Your original file will not be changed.")) void run(async () => { await desktop.removeImage(conversationId, image.id); if (result?.id === image.id) setResult(null); if (selectedId === image.id) onSelect?.(null); }); }}>Remove</Button></div>)}
    {result && <div className="rounded-xl border border-line p-3"><h4 className="text-xs font-medium">Text from {result.name}</h4><p className="mt-2 whitespace-pre-wrap break-words text-sm">{result.value.lines.map(line => line.text).join("\n") || "No readable text found."}</p><p className="mt-2 text-xs text-muted">OCR can misread text. Check the original before relying on it.</p></div>}
  </section>;
}
