import { Cpu, Database, Globe, Key, ShieldCheck, SlidersHorizontal, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import type { CatalogModel, DownloadEvent, HardwareProfile, ModelSummary } from "../../types";
import { Button } from "../../components/ui/Button";
import { HardwarePanel } from "../hardware/HardwarePanel";
import { ModelCatalog } from "../models/ModelCatalog";
import { desktop } from "../../lib/desktop";
import { MemoryPanel } from "../memory/MemoryPanel";
import { WebPanel } from "../web/WebPanel";
import { LicensePanel } from "../licensing/LicensePanel";
import { GeneralPanel } from "./GeneralPanel";
import { Dialog, DialogContent, DialogTitle, DialogDescription } from "../../components/ui/Dialog";

export function SettingsPanel({ models, activeModel, onClose, onAddModel, onSelectModel, onModelsChanged }: {
  models: ModelSummary[];
  activeModel: string | null;
  onClose: () => void;
  onAddModel: () => void | Promise<void>;
  onSelectModel: (id: string) => void | Promise<void>;
  onModelsChanged: () => void;
}) {
  const [section, setSection] = useState("Models");
  const [catalog, setCatalog] = useState<CatalogModel[]>([]);
  const [hardware, setHardware] = useState<HardwareProfile | null>(null);
  const [downloads, setDownloads] = useState<Record<string, DownloadEvent>>({});
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const changedRef = useRef(onModelsChanged);
  changedRef.current = onModelsChanged;

  const sections = [
    [SlidersHorizontal, "General"],
    [Database, "Models"],
    [Database, "Memory"],
    [Globe, "Web Research"],
    [Cpu, "AI & Hardware"],
    [Key, "Licensing & Pro"],
  ] as const;

  const refresh = useCallback(async () => {
    try {
      setLoading(true);
      const [nextHardware, nextCatalog] = await Promise.all([desktop.hardware(), desktop.modelCatalog()]);
      setHardware(nextHardware);
      setCatalog(nextCatalog);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh().catch(caught => setError(String(caught)));
    const listener = desktop.onModelProgress((event) => {
      setDownloads((current) => ({ ...current, [event.modelId]: event }));
      if (event.state === "installed") { void refresh(); changedRef.current(); }
    });
    return () => { void listener.then((unlisten) => unlisten()).catch(caught => setError(String(caught))); };
  }, [refresh]);

  const run = async (action: () => Promise<unknown>) => {
    try { setError(null); await action(); }
    catch (caught) { setError(caught instanceof Error ? caught.message : String(caught)); }
  };

  return <Dialog open onOpenChange={open => { if (!open) onClose(); }}>
    <DialogContent>
      <DialogTitle className="sr-only">Arthai settings</DialogTitle>
      <DialogDescription className="sr-only">Manage local models, memory and application preferences.</DialogDescription>
      <aside className="w-60 shrink-0 border-r border-line bg-panel/60 p-4">
        <p className="mb-4 px-3 text-xs font-semibold uppercase tracking-[.18em] text-muted">Settings</p>
        <nav className="space-y-1">
          {sections.map(([Icon, name]) => (
            <button
              key={name}
              onClick={() => setSection(name)}
              className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm ${section === name ? "bg-ink text-canvas font-medium" : "text-muted hover:bg-ink/5 hover:text-ink"}`}
            >
              <Icon size={16} />{name}
            </button>
          ))}
        </nav>
      </aside>
      <main className="min-w-0 flex-1 overflow-y-auto p-8">
        <div className="flex items-start justify-between">
          <div>
            <h2 className="text-2xl font-semibold tracking-tight">
              {section === "Models" ? "Local models" : section === "AI & Hardware" ? "Your computer" : section === "Web Research" ? "Restricted Web Research" : section === "Licensing & Pro" ? "Licensing & Entitlements" : section}
            </h2>
            <p className="mt-1 text-sm text-muted">
              {section === "Models" ? "Download, choose, and manage private AI models." :
               section === "Memory" ? "Choose what your local AI remembers." :
               section === "Web Research" ? "Configure DuckDuckGo search and public web page extraction." :
               section === "AI & Hardware" ? "Automatic detection and hardware performance benchmarks." :
               section === "Licensing & Pro" ? "Feature checklist, plan status, and offline license activation." :
               "Customize system instructions, creativity parameters, and diagnostics."}
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose}><X size={18} /></Button>
        </div>

        {error && <div role="alert" className="mt-5 rounded-xl border border-red-500/20 bg-red-500/5 px-4 py-3 text-xs text-red-500">{error}</div>}
        {loading && <p role="status" className="mt-4 text-sm text-muted">Loading local model catalog… You can still close settings or switch tabs.</p>}

        <div className="mt-6">
          {section === "General" ? <GeneralPanel /> :
           section === "Memory" ? <MemoryPanel /> :
           section === "Web Research" ? <WebPanel /> :
           section === "Licensing & Pro" ? <LicensePanel /> :
           section === "Models" ? <ModelCatalog catalog={catalog.filter(m => !m.capabilities.includes("embedding"))} installed={models.filter(m => m.id !== "bge-small-en-v1.5-q8")} activeModel={activeModel} downloads={downloads}
            onInstall={(id, override) => void run(async () => { const event = await desktop.installModel(id, override); setDownloads((current) => ({ ...current, [id]: event })); })}
            onPause={(id) => void run(() => desktop.pauseModel(id))} onSelect={id => void run(async () => onSelectModel(id))}
            onRemove={(model) => { if (window.confirm(`${model.managed ? "Delete" : "Forget"} ${model.name}?`)) void run(async () => { await desktop.removeModel(model.id); onModelsChanged(); await refresh(); }); }}
            onAddLocal={() => void run(async () => onAddModel())} /> :
           section === "AI & Hardware" ? <HardwarePanel hardware={hardware} /> :
           null}
        </div>
      </main>
    </DialogContent>
  </Dialog>;
}
