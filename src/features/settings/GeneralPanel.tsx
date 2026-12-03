import { Download, FileText, Moon, Sliders, Sun } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop } from "../../lib/desktop";
import { applyTheme } from "../../lib/theme";
import type { AppSettings, DiagnosticReport } from "../../types";

export function GeneralPanel() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [diagnostics, setDiagnostics] = useState<DiagnosticReport | null>(null);
  const [exporting, setExporting] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void desktop.settings().then(setSettings).catch(e => setError(String(e)));
  }, []);

  const checkUpdate = async () => {
    setCheckingUpdate(true);
    setUpdateStatus(null);
    try {
      const res = await desktop.checkAppUpdate();
      if (res.available && res.version) {
        setUpdateStatus(`Version ${res.version} is available!`);
      } else {
        setUpdateStatus(`You are on the latest version (${res.currentVersion}).`);
      }
    } catch (e) {
      setUpdateStatus("Could not reach update server. You are running the latest installed version.");
    } finally {
      setCheckingUpdate(false);
    }
  };

  const save = async (updates: Partial<AppSettings>) => {
    if (!settings) return;
    const next = { ...settings, ...updates };
    setSettings(next);
    if (updates.theme) applyTheme(updates.theme);
    try {
      await desktop.saveSettings(updates);
      setSaved(true);
      window.setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      setSettings(settings);
      if (updates.theme) applyTheme(settings.theme);
      setError(String(e));
    }
  };

  const exportDiagnostics = async () => {
    setExporting(true);
    setError(null);
    try {
      const report = await desktop.exportDiagnostics();
      setDiagnostics(report);
      // Trigger download of diagnostic JSON
      const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `arthai-diagnostics-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  };

  if (!settings) return <div className="p-8 text-sm text-muted">Loading settings…</div>;

  return (
    <div className="space-y-6">
      {/* Theme selection */}
      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <label className="text-sm font-semibold tracking-tight text-ink block">Appearance</label>
        <div className="flex gap-2">
          {(["dark", "light", "system"] as const).map(theme => (
            <button
              key={theme}
              onClick={() => void save({ theme })}
              className={`flex items-center gap-2 rounded-xl border px-4 py-2 text-xs font-medium capitalize transition-all ${
                settings.theme === theme
                  ? "border-accent bg-accent/10 text-accent font-semibold"
                  : "border-line bg-canvas text-muted hover:text-ink"
              }`}
            >
              {theme === "dark" ? <Moon size={14} /> : theme === "light" ? <Sun size={14} /> : <Sliders size={14} />}
              {theme}
            </button>
          ))}
        </div>
      </div>

      {/* Generation Parameters */}
      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-4">
        <h4 className="text-sm font-semibold tracking-tight text-ink">Inference Parameters</h4>

        <div className="space-y-2">
          <div className="flex justify-between text-xs">
            <span className="text-muted">Creativity (Temperature)</span>
            <span className="font-mono text-ink font-medium">{settings.temperature}</span>
          </div>
          <input
            type="range"
            min={0.1}
            max={1.5}
            step={0.05}
            value={settings.temperature}
            onChange={(e) => void save({ temperature: Number(e.target.value) })}
            className="w-full accent-accent"
          />
        </div>

        <div className="space-y-2">
          <div className="flex justify-between text-xs">
            <span className="text-muted">Max Response Length (Tokens)</span>
            <span className="font-mono text-ink font-medium">{settings.maxTokens}</span>
          </div>
          <input
            type="range"
            min={256}
            max={4096}
            step={128}
            value={settings.maxTokens}
            onChange={(e) => void save({ maxTokens: Number(e.target.value) })}
            className="w-full accent-accent"
          />
        </div>

        <div className="space-y-2">
          <div className="flex justify-between text-xs">
            <span className="text-muted">Context Window Size</span>
            <span className="font-mono text-ink font-medium">{settings.contextSize}</span>
          </div>
          <input
            type="range"
            min={2048}
            max={32768}
            step={2048}
            value={settings.contextSize}
            onChange={(e) => void save({ contextSize: Number(e.target.value) })}
            className="w-full accent-accent"
          />
        </div>
      </div>

      {/* System Prompt */}
      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-2">
        <label className="text-sm font-semibold tracking-tight text-ink block">System Instructions</label>
        <p className="text-xs text-muted">
          Base instructions sent to the model for all conversations.
        </p>
        <textarea
          rows={3}
          value={settings.systemPrompt}
          onChange={(e) => void save({ systemPrompt: e.target.value })}
          className="w-full rounded-xl border border-line bg-canvas p-3 text-xs text-ink outline-none placeholder:text-muted/60"
        />
      </div>

      {/* Diagnostic Logs (Requirement 30) */}
      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div className="space-y-0.5">
            <h4 className="text-sm font-semibold tracking-tight text-ink flex items-center gap-2">
              <FileText size={16} className="text-accent" />
              Diagnostic Logs & Privacy Report
            </h4>
            <p className="text-xs text-muted">
              Export system diagnostics for troubleshooting. Never contains conversation text, memories, or documents.
            </p>
          </div>
          <Button size="sm" variant="outline" onClick={() => void exportDiagnostics()} disabled={exporting}>
            <Download size={13} className="mr-1.5" />
            {exporting ? "Exporting…" : "Export Logs"}
          </Button>
        </div>

        {diagnostics && (
          <div className="mt-3 rounded-xl border border-line/60 bg-canvas/60 p-3 text-xs space-y-1 font-mono">
            <p className="text-accent font-semibold">Diagnostic bundle exported:</p>
            <p className="text-muted">OS: {diagnostics.os} ({diagnostics.architecture}) · RAM: {diagnostics.totalRamGb} GB</p>
            <p className="text-muted">Backend: {diagnostics.backend} · Managed models: {diagnostics.installedModelsCount}</p>
            <p className="text-muted">Stored conversations: {diagnostics.conversationsCount} · Documents: {diagnostics.documentsCount}</p>
          </div>
        )}
      </div>

      {/* Application Updates (Requirement 22) */}
      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div className="space-y-0.5">
            <h4 className="text-sm font-semibold tracking-tight text-ink">Application Updates</h4>
            <p className="text-xs text-muted">
              Software updates are separate from model downloads. Models are never downloaded silently.
            </p>
          </div>
          <Button size="sm" variant="outline" onClick={() => void checkUpdate()} disabled={checkingUpdate}>
            {checkingUpdate ? "Checking…" : "Check for Updates"}
          </Button>
        </div>
        {updateStatus && <p className="text-xs text-accent">{updateStatus}</p>}
      </div>

      {error && <div className="rounded-xl border border-red-500/20 bg-red-500/5 px-3 py-2 text-xs text-red-500">{error}</div>}
      {saved && <p className="text-xs text-accent">Settings updated.</p>}
    </div>
  );
}
