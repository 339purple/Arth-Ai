import { Check, Key, Shield, ShieldCheck, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop } from "../../lib/desktop";
import type { EntitlementInfo } from "../../types";

export function LicensePanel() {
  const [info, setInfo] = useState<EntitlementInfo | null>(null);
  const [licenseInput, setLicenseInput] = useState("");
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  useEffect(() => {
    void desktop.entitlements().then(setInfo).catch(e => setError(String(e)));
  }, []);

  const handleLoad = async () => {
    if (!licenseInput.trim()) return;
    setError(null);
    setSuccess(null);
    try {
      const updated = await desktop.loadLicense(licenseInput.trim());
      setInfo(updated);
      setSuccess(`License verified successfully! Active plan: ${updated.plan}`);
      setLicenseInput("");
    } catch (e) {
      setError(String(e));
    }
  };

  const featureLabels: Record<string, string> = {
    multiple_models: "Multiple concurrent primary chat models",
    advanced_settings: "Advanced inference controls (GPU offload, CPU threads)",
    web_research: "Restricted local web research (DuckDuckGo + page reader)",
    expanded_catalog: "Expanded community GGUF catalog",
    pro_model_catalog: "Priority model recommendations & custom architectures",
  };

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-line bg-panel/50 p-5">
        <div className="flex items-center justify-between">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <Shield className="text-accent" size={18} />
              <h3 className="text-base font-semibold text-ink">
                Current Plan: <span className="text-accent font-bold">{info?.plan ?? "Starter"}</span>
              </h3>
            </div>
            <p className="text-xs text-muted">
              {info?.plan === "Pro"
                ? "All advanced features and multi-model switching unlocked."
                : "Standard privacy-first local workspace. Free and fully functional offline."}
            </p>
          </div>
          <span className="rounded-full border border-line bg-canvas px-3 py-1 text-xs font-semibold text-muted tracking-wider uppercase">
            {info?.plan ?? "Starter"}
          </span>
        </div>

        {info?.licenseId && (
          <div className="mt-4 pt-3 border-t border-line/60 grid grid-cols-2 gap-2 text-xs">
            <div>
              <span className="text-muted">License ID: </span>
              <span className="font-mono text-ink font-medium">{info.licenseId}</span>
            </div>
            <div>
              <span className="text-muted">Expires: </span>
              <span className="text-ink font-medium">{info.expiresAt ?? "Perpetual (no expiry)"}</span>
            </div>
          </div>
        )}
      </div>

      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-4">
        <h4 className="text-sm font-semibold tracking-tight text-ink flex items-center gap-2">
          <ShieldCheck size={16} className="text-accent" />
          Feature Entitlements
        </h4>
        <div className="space-y-2">
          {Object.entries(featureLabels).map(([key, label]) => {
            const hasFeature = info?.features.includes(key) || info?.plan === "Pro" || info?.plan === "Dev";
            return (
              <div key={key} className="flex items-center gap-2.5 text-xs">
                <span className={`grid h-4 w-4 place-items-center rounded-full ${hasFeature ? "bg-accent/15 text-accent" : "bg-ink/5 text-muted/40"}`}>
                  <Check size={11} />
                </span>
                <span className={hasFeature ? "text-ink font-medium" : "text-muted"}>
                  {label}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h4 className="text-sm font-semibold tracking-tight text-ink flex items-center gap-2">
            <Key size={16} className="text-accent" />
            Install Signed Offline License
          </h4>
          <Button size="sm" variant="outline" onClick={() => setImporting(!importing)}>
            <Upload size={13} className="mr-1.5" />
            {importing ? "Cancel" : "Enter License"}
          </Button>
        </div>
        <p className="text-xs text-muted">
          Offline licenses are cryptographically verified locally with our public key. No internet connection is required to activate.
        </p>

        {importing && (
          <div className="pt-2 space-y-2">
            <textarea
              rows={4}
              value={licenseInput}
              onChange={(e) => setLicenseInput(e.target.value)}
              placeholder='Paste signed license JSON (e.g. {"payload":{...},"signature":"..."})'
              className="w-full rounded-xl border border-line bg-canvas p-3 text-xs font-mono text-ink outline-none placeholder:text-muted/60"
            />
            <Button size="sm" onClick={() => void handleLoad()} disabled={!licenseInput.trim()}>
              Verify & Activate
            </Button>
          </div>
        )}

        {error && <div className="rounded-xl border border-red-500/20 bg-red-500/5 px-3 py-2 text-xs text-red-500">{error}</div>}
        {success && <div className="rounded-xl border border-emerald-500/20 bg-emerald-500/5 px-3 py-2 text-xs text-emerald-500">{success}</div>}
      </div>
    </div>
  );
}
