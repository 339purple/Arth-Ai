import { ChevronDown, Globe, Menu, MessageSquare, MoreHorizontal, Plus, Search, Settings, Sparkles, Trash2, WifiOff } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandMark } from "./components/BrandMark";
import { Button } from "./components/ui/Button";
import { Composer } from "./features/chat/Composer";
import { MessageBubble } from "./features/chat/MessageBubble";
import { SettingsPanel } from "./features/settings/SettingsPanel";
import { ConversationImages } from "./features/vision/ConversationImages";
import { ConversationDocuments } from "./features/documents/ConversationDocuments";
import { desktop } from "./lib/desktop";
import { applyTheme, watchSystemTheme } from "./lib/theme";
import type { Conversation, GenerationEvent, Message, ModelSummary, ResearchProgress } from "./types";

export default function App() {
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [messages, setMessages] = useState<Message[]>([]);
  const [models, setModels] = useState<ModelSummary[]>([]);
  const [activeModel, setActiveModel] = useState<string | null>(null);
  const [requestId, setRequestId] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [imagesOpen, setImagesOpen] = useState(false);
  const [selectedImage, setSelectedImage] = useState<{ conversationId: string; id: string; name: string } | null>(null);
  const [webActive, setWebActive] = useState(false);
  const [webProgress, setWebProgress] = useState<ResearchProgress | null>(null);
  const [isOnline, setIsOnline] = useState(navigator.onLine);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);
  const activeIdRef = useRef(activeId);
  activeIdRef.current = activeId;
  const sendingRef = useRef(false);
  const generationEpoch = useRef(0);
  const streamState = useRef(new Map<string, "streaming" | "complete" | "error">());

  const refresh = useCallback(async () => {
    const [items, available, settings] = await Promise.all([
      desktop.listConversations(), desktop.installedModels(), desktop.settings(),
    ]);
    setConversations(items); setModels(available); setActiveModel(settings.activeModelId); applyTheme(settings.theme);
    setActiveId((current) => current ?? items[0]?.id ?? null);
  }, []);

  useEffect(() => { void refresh().catch(caught => setError(String(caught))); }, [refresh]);
  useEffect(watchSystemTheme, []);

  useEffect(() => {
    const onOnline = () => setIsOnline(true);
    const onOffline = () => setIsOnline(false);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, []);

  useEffect(() => {
    if (!activeId) { setMessages([]); return; }
    let cancelled = false;
    if (!sendingRef.current) void desktop.messages(activeId).then(items => {
      if (!cancelled && !sendingRef.current) setMessages(items);
    }).catch(e => setError(String(e)));
    return () => { cancelled = true; };
  }, [activeId]);
  useEffect(() => { bottomRef.current?.scrollIntoView({ behavior: "smooth" }); }, [messages]);

  useEffect(() => {
    const patch = (event: GenerationEvent) => {
      streamState.current.set(event.messageId, "streaming");
      if (activeIdRef.current !== event.conversationId) return;
      setMessages(items => items.some(m => m.id === event.messageId)
        ? items.map(message => message.id === event.messageId ? { ...message, content: message.content + (event.token ?? ""), reasoning: (message.reasoning ?? "") + (event.reasoningToken ?? "") } : message)
        : [...items, { id: event.messageId, conversationId: event.conversationId, role: "assistant", content: event.token ?? "", reasoning: event.reasoningToken ?? "", status: "streaming", createdAt: new Date().toISOString() }]);
    };
    const finish = (event: GenerationEvent) => {
      const epoch = generationEpoch.current;
      streamState.current.set(event.messageId, "complete");
      setMessages((items) => items.map((message) => message.id === event.messageId ? { ...message, status: "complete" } : message));
      setRequestId(null);
      setWebProgress(null);
      void refresh();
      void desktop.messages(event.conversationId).then(items => {
        if (generationEpoch.current === epoch && activeIdRef.current === event.conversationId && !items.some(m => m.status === "streaming")) setMessages(items);
      }).catch(e => setError(String(e)));
    };
    const fail = (event: GenerationEvent) => {
      streamState.current.set(event.messageId, "error");
      setMessages((items) => items.filter((message) => message.id !== event.messageId));
      setError(event.error ?? "Generation failed"); setRequestId(null);
      setWebProgress(null);
    };
    const cleaners = Promise.all([
      desktop.onToken(patch),
      desktop.onDone(finish),
      desktop.onError(fail),
      desktop.onWarning(event => setError(event.error ?? "Operation warning")),
      desktop.onWebProgress(progress => {
        setWebProgress(progress);
        if (progress.stage === "done" || progress.stage === "error") {
          window.setTimeout(() => setWebProgress(null), 3000);
        }
      }),
    ]);
    return () => { void cleaners.then((items) => items.forEach((clean) => clean())); };
  }, [refresh]);

  const create = async () => {
    if (requestId) { setError("Stop generation before creating another conversation."); return; }
    const item = await desktop.createConversation();
    setConversations((items) => [item, ...items]); setActiveId(item.id); setMessages([]);
  };
  const remove = async (id: string) => {
    if (requestId) { setError("Stop generation before deleting a conversation."); return; }
    await desktop.deleteConversation(id);
    const next = conversations.filter((item) => item.id !== id);
    setConversations(next); if (activeId === id) setActiveId(next[0]?.id ?? null);
  };
  const send = async (content: string, useWeb = false) => {
    if (sendingRef.current || requestId) return;
    sendingRef.current = true;
    generationEpoch.current += 1;
    setRequestId("starting");
    streamState.current.clear();
    let conversationId = activeId;
    try {
      if (!conversationId) { const created = await desktop.createConversation(); conversationId = created.id; setActiveId(created.id); setConversations((items) => [created, ...items]); }
      activeIdRef.current = conversationId;
      const optimistic: Message = { id: crypto.randomUUID(), conversationId, role: "user", content, status: "complete", createdAt: new Date().toISOString(), imageId: selectedImage?.conversationId === conversationId ? selectedImage.id : null, imageName: selectedImage?.conversationId === conversationId ? selectedImage.name : null };
      setMessages((items) => [...items, optimistic]); setError(null);
      const event = await desktop.generate(conversationId, content, selectedImage?.conversationId === conversationId ? selectedImage.id : null, useWeb);
      const status = streamState.current.get(event.messageId);
      setRequestId(status === "complete" || status === "error" ? null : event.requestId);
      if (activeIdRef.current !== conversationId) return;
      setMessages(items => status === "error" || items.some(m => m.id === event.messageId) ? items : [...items, { id: event.messageId, conversationId: event.conversationId, role: "assistant", content: "", status: status ?? "streaming", createdAt: new Date().toISOString() }]);
      if (status === "complete") setMessages(await desktop.messages(conversationId));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught)); setRequestId(null);
      setWebProgress(null);
      if (conversationId) {
        const items = await desktop.messages(conversationId).catch(() => null);
        if (items && activeIdRef.current === conversationId) setMessages(items);
      }
      throw caught;
    }
    finally { sendingRef.current = false; }
  };

  const shown = useMemo(() => conversations.filter((item) => item.title.toLowerCase().includes(query.toLowerCase())), [conversations, query]);
  const currentModel = models.find((m) => m.id === activeModel);
  const currentConversation = conversations.find(c => c.id === activeId);

  return (
    <div className="flex h-screen overflow-hidden bg-canvas text-ink">
      <aside className={`${sidebarOpen ? "w-[284px]" : "w-0"} shrink-0 overflow-hidden border-r border-line bg-panel/75 transition-[width] duration-300`}>
        <div className="flex h-full w-[284px] flex-col p-3">
          <div className="flex items-center gap-3 px-2 py-2"><BrandMark /><span className="font-semibold tracking-tight">Arthai</span><span className="ml-auto rounded-md border border-line px-1.5 py-0.5 text-[9px] font-bold tracking-widest text-muted">LOCAL</span></div>
          <Button variant="outline" className="mt-4 justify-start bg-canvas" onClick={() => void create()}><Plus size={17} /> New conversation</Button>
          <div className="relative mt-3"><Search className="absolute left-3 top-2.5 text-muted" size={15} /><input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search conversations" className="h-9 w-full rounded-xl bg-transparent pl-9 pr-3 text-xs outline-none placeholder:text-muted/65 focus:bg-canvas" /></div>
          <p className="mb-2 mt-6 px-2 text-[10px] font-semibold uppercase tracking-[.16em] text-muted">Conversations</p>
          <div className="min-h-0 flex-1 space-y-1 overflow-y-auto">
            {shown.map((conversation) => (
              <div key={conversation.id} className={`group flex items-center rounded-xl ${activeId === conversation.id ? "bg-ink/[.07]" : "hover:bg-ink/[.035]"}`}>
                <button className="flex min-w-0 flex-1 items-center gap-2.5 px-3 py-2.5 text-left text-sm" onClick={() => setActiveId(conversation.id)}><MessageSquare size={15} className="shrink-0 text-muted" /><span className="truncate">{conversation.title}</span></button>
                <button className="mr-1 rounded-lg p-2 text-muted opacity-0 hover:bg-ink/5 hover:text-ink group-hover:opacity-100" onClick={() => void remove(conversation.id)} title="Delete"><Trash2 size={14} /></button>
              </div>
            ))}
          </div>
          <button onClick={() => setSettingsOpen(true)} className="flex items-center gap-3 rounded-xl px-3 py-3 text-sm text-muted hover:bg-ink/5 hover:text-ink"><Settings size={17} /> Settings</button>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-16 shrink-0 items-center border-b border-line px-4">
          <Button variant="ghost" size="icon" onClick={() => setSidebarOpen((value) => !value)}><Menu size={19} /></Button>
          <button onClick={() => setSettingsOpen(true)} className="ml-2 flex items-center gap-2 rounded-xl px-3 py-2 text-sm font-medium hover:bg-ink/5">
            <span>{currentModel?.name ?? "No model selected"}</span><ChevronDown size={14} className="text-muted" />
          </button>
          <div className="ml-auto flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${isOnline ? "bg-accent" : "bg-amber-500"}`} />
            <span className="text-xs text-muted flex items-center gap-1">
              {!isOnline && <WifiOff size={12} className="text-amber-500" />}
              {isOnline ? "Private & local" : "Offline mode"}
            </span>
            <Button variant="ghost" size="icon"><MoreHorizontal size={18} /></Button>
          </div>
        </header>

        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto flex min-h-full max-w-4xl flex-col px-6 pb-6 pt-10">
            {messages.length === 0 ? (
              <div className="my-auto pb-24 text-center">
                <div className="mx-auto grid h-14 w-14 place-items-center rounded-2xl bg-accent/10 text-accent"><Sparkles size={25} /></div>
                <h1 className="mt-5 text-3xl font-semibold tracking-[-.03em]">A private space to think</h1>
                <p className="mx-auto mt-3 max-w-md text-sm leading-6 text-muted">Ask questions, explore ideas, and work with your own local AI. Nothing in this chat is sent to an inference cloud.</p>
              </div>
            ) : (
              <div className="space-y-9">{messages.map((message) => <MessageBubble key={message.id} message={message} />)}<div ref={bottomRef} /></div>
            )}
          </div>
        </div>
        <div className="shrink-0 bg-gradient-to-t from-canvas via-canvas to-transparent px-5 pb-5 pt-3">
          <div className="mx-auto max-w-3xl">
            {currentConversation && <label className="mb-2 flex items-center gap-2 text-xs text-muted"><input type="checkbox" checked={currentConversation.memoryEnabled ?? true} disabled={Boolean(requestId)} onChange={e => { const enabled = e.target.checked; void desktop.setConversationMemory(currentConversation.id, enabled).then(() => setConversations(items => items.map(c => c.id === currentConversation.id ? { ...c, memoryEnabled: enabled } : c))).catch(error => setError(String(error))); }}/> Allow memory in this conversation <span className="text-muted/60">(when enabled in Settings)</span></label>}
            {error && <div className="mb-2 rounded-xl border border-red-500/20 bg-red-500/5 px-4 py-2.5 text-xs text-red-500">{error}</div>}
            {webProgress && (
              <div className="mb-2 flex items-center gap-2 rounded-xl border border-accent/20 bg-accent/5 px-3 py-2 text-xs text-accent">
                <Globe size={14} className="animate-spin" />
                <span>{webProgress.message}</span>
              </div>
            )}
            {selectedImage?.conversationId === activeId && <div className="mb-2 flex items-center gap-2 text-xs text-muted"><span>Each message will re-analyze: {selectedImage.name}</span><Button size="sm" variant="ghost" disabled={Boolean(requestId)} onClick={() => setSelectedImage(null)}>Clear image</Button></div>}
            {imagesOpen && activeId && <div className="mb-2 max-h-[40vh] overflow-y-auto">
              <ConversationDocuments key={`docs-${activeId}`} conversationId={activeId} disabled={Boolean(requestId)}/>
              <ConversationImages key={activeId} conversationId={activeId} disabled={Boolean(requestId)} selectedId={selectedImage?.conversationId === activeId ? selectedImage.id : null} onSelect={image => setSelectedImage(image ? { conversationId: activeId, id: image.id, name: image.originalName } : null)}/>
            </div>}
            <Composer
              generating={Boolean(requestId)}
              disabled={!activeModel}
              webAvailable={isOnline}
              webActive={webActive}
              onToggleWeb={() => setWebActive(v => !v)}
              onSend={send}
              onStop={() => requestId && void desktop.cancel(requestId)}
              onAttach={() => { if (!activeId) { void create().then(() => setImagesOpen(true)).catch(e => setError(String(e))); } else setImagesOpen(value => !value); }}
            />
            <p className="mt-2 text-center text-[10px] text-muted/70">Arthai can make mistakes. Verify important information.</p>
          </div>
        </div>
      </main>

      {settingsOpen && <SettingsPanel models={models} activeModel={activeModel} onClose={() => setSettingsOpen(false)} onModelsChanged={() => void refresh()} onAddModel={async () => { const model = await desktop.chooseAndRegisterModel(); if (model) { setModels((items) => [...items, model]); await desktop.setActiveModel(model.id); setActiveModel(model.id); } }} onSelectModel={async (id) => { await desktop.setActiveModel(id); setActiveModel(id); }} />}
    </div>
  );
}
