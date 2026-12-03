import { Globe, Search, ShieldCheck } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop } from "../../lib/desktop";
import type { SearchResult, WebSettings } from "../../types";

export function WebPanel() {
  const [settings, setSettings] = useState<WebSettings>({ enabled: false, maxPages: 4 });
  const [testQuery, setTestQuery] = useState("");
  const [testing, setTesting] = useState(false);
  const [results, setResults] = useState<SearchResult[]>([]);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void desktop.webSettings().then(setSettings).catch(e => setError(String(e)));
  }, []);

  const save = async (next: WebSettings) => {
    setSettings(next);
    try {
      await desktop.setWebSettings(next.enabled, next.maxPages);
      setSaved(true);
      window.setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      setError(String(e));
    }
  };

  const runTestSearch = async () => {
    if (!testQuery.trim() || testing) return;
    setTesting(true);
    setError(null);
    try {
      const items = await desktop.webSearch(testQuery.trim());
      setResults(items);
    } catch (e) {
      setError(String(e));
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-line bg-panel/50 p-5">
        <div className="flex items-center justify-between">
          <div className="space-y-0.5">
            <label className="text-sm font-semibold tracking-tight text-ink flex items-center gap-2">
              <Globe size={16} className="text-accent" />
              Enable web research
            </label>
            <p className="text-xs text-muted">
              Allow the local AI to search DuckDuckGo and read public web pages when requested.
            </p>
          </div>
          <input
            type="checkbox"
            checked={settings.enabled}
            onChange={(e) => void save({ ...settings, enabled: e.target.checked })}
            className="h-4 w-4 rounded accent-accent"
          />
        </div>
      </div>

      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-4">
        <label className="text-sm font-semibold tracking-tight text-ink block">
          Maximum pages to read per search
        </label>
        <p className="text-xs text-muted">
          Number of search result pages fetched and summarized into the model context (1–8 pages).
        </p>
        <div className="flex items-center gap-4">
          <input
            type="range"
            min={1}
            max={8}
            value={settings.maxPages}
            disabled={!settings.enabled}
            onChange={(e) => void save({ ...settings, maxPages: Number(e.target.value) })}
            className="flex-1 accent-accent"
          />
          <span className="text-sm font-mono font-medium text-ink w-8 text-right">
            {settings.maxPages}
          </span>
        </div>
      </div>

      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <div className="flex items-center gap-2 text-xs font-semibold text-accent">
          <ShieldCheck size={16} />
          <span>Local & Privacy Boundary</span>
        </div>
        <ul className="text-xs text-muted space-y-1.5 list-disc pl-4 leading-relaxed">
          <li>Only GET requests to public http/https URLs are permitted.</li>
          <li>Local network addresses (localhost, 127.x, 192.168.x) are strictly blocked (SSRF protection).</li>
          <li>No cookies, personal accounts, or credentials are used or stored.</li>
          <li>Web text is extracted locally and sent to your chosen offline model.</li>
        </ul>
      </div>

      <div className="rounded-2xl border border-line bg-panel/50 p-5 space-y-3">
        <h4 className="text-sm font-semibold tracking-tight text-ink">Test search connectivity</h4>
        <p className="text-xs text-muted">
          Verify DuckDuckGo HTML search and source extraction without generating an LLM response.
        </p>
        <div className="flex gap-2">
          <input
            type="text"
            value={testQuery}
            onChange={(e) => setTestQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && void runTestSearch()}
            placeholder="Search topic (e.g. quantum computing news)"
            className="flex-1 rounded-xl border border-line bg-canvas px-3 py-2 text-xs text-ink outline-none placeholder:text-muted/60"
          />
          <Button size="sm" onClick={() => void runTestSearch()} disabled={testing || !testQuery.trim()}>
            <Search size={14} className="mr-1" />
            {testing ? "Searching…" : "Search"}
          </Button>
        </div>

        {error && <div className="rounded-xl border border-red-500/20 bg-red-500/5 px-3 py-2 text-xs text-red-500">{error}</div>}
        {saved && <p className="text-xs text-accent">Settings saved.</p>}

        {results.length > 0 && (
          <div className="mt-3 space-y-2 max-h-60 overflow-y-auto pr-1">
            <p className="text-xs font-medium text-ink">Found {results.length} results:</p>
            {results.map((r, i) => (
              <div key={i} className="rounded-xl border border-line/60 bg-canvas/60 p-2.5 text-xs space-y-1">
                <a href={r.url} target="_blank" rel="noreferrer" className="font-medium text-accent hover:underline block truncate">
                  {r.title}
                </a>
                <p className="text-muted/80 line-clamp-2">{r.snippet}</p>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
