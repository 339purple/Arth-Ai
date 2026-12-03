import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  CatalogModel,
  Conversation,
  GenerationEvent,
  Message,
  ModelSummary,
  HardwareProfile,
  InferenceStatus,
  DownloadEvent,
  SavedMemory,
  MemoryStatus,
  WebSettings,
  WebResearchResult,
  SearchResult,
  PageContent,
  ResearchProgress,
  EntitlementInfo,
  BenchmarkResult,
  DiagnosticReport,
  AppUpdateInfo,
} from "../types";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export const isTauri = () => "__TAURI_INTERNALS__" in window;
const now = () => new Date().toISOString();

const demoConversation: Conversation = {
  id: "welcome",
  title: "Welcome to Arthai",
  modelId: null,
  createdAt: now(),
  updatedAt: now(),
  temporary: false,
  memoryEnabled: true,
};

const previewCatalog: CatalogModel[] = [
  ["qwen3-1.7b-q4", "Qwen3 1.7B", "1.7B", 1_282_439_264, 4, 2, "Fast", "Excellent"],
  ["qwen3-4b-q4", "Qwen3 4B", "4B", 2_497_280_256, 7, 4, "Balanced", "Recommended"],
  ["qwen3-8b-q4", "Qwen3 8B", "8B", 5_027_783_488, 11, 6, "Maximum Quality", "Usable"],
  ["qwen3-14b-q4", "Qwen3 14B", "14B", 9_001_752_960, 18, 10, "Maximum Quality", "Not recommended"],
].map(([id, name, parameters, size, ram, vram, profile, level]) => ({
  id: id as string, name: name as string, family: "Qwen3", parameters: parameters as string,
  quantization: "Q4_K_M", downloadSizeBytes: size as number, minimumRamGb: ram as number,
  recommendedVramGb: vram as number, capabilities: ["chat", "reasoning", "tools", "multilingual"],
  contextWindow: 32768, downloadUrl: "", filename: "", sha256: "", license: "Apache-2.0", sourceUrl: "",
  profile: profile as CatalogModel["profile"], installed: false,
  compatibility: { level: level as CatalogModel["compatibility"]["level"], compatible: level !== "Not recommended", reason: level === "Excellent" ? "Accelerated on this computer" : level === "Not recommended" ? "Needs more memory" : "Runs locally on this computer" },
}));

function readPreview(): { conversations: Conversation[]; messages: Message[] } {
  const stored = localStorage.getItem("arthai-preview");
  if (stored) return JSON.parse(stored);
  return {
    conversations: [demoConversation],
    messages: [
      {
        id: "welcome-message",
        conversationId: "welcome",
        role: "assistant",
        content:
          "Hello — I’m **Arthai**, your private AI workspace. Install a local model in Settings to begin. Your conversations and model traffic stay on this computer.",
        status: "complete",
        createdAt: now(),
      },
    ],
  };
}

function writePreview(value: ReturnType<typeof readPreview>) {
  localStorage.setItem("arthai-preview", JSON.stringify(value));
}

export const desktop = {
  onDocumentDrop(handler: (paths: string[]) => void): Promise<UnlistenFn> {
    return isTauri() ? getCurrentWebview().onDragDropEvent(event => {
      if (event.payload.type === "drop") handler(event.payload.paths);
    }) : Promise.resolve(() => undefined);
  },
  async documents(conversationId: string): Promise<LocalDocument[]> {
    return isTauri() ? invoke("list_documents", { conversationId }) : [];
  },
  async chooseDocument(conversationId: string, chunkBytes: number, overlapBytes: number): Promise<LocalDocument | null> {
    if (!isTauri()) throw new Error("Document indexing requires the desktop app; this preview does not simulate retrieval.");
    const path = await open({ multiple: false, filters: [{ name: "Local documents", extensions: ["pdf", "docx", "txt", "md", "markdown", "csv", "rs", "py", "js", "jsx", "ts", "tsx", "json", "yaml", "yml", "toml", "html", "css", "go", "c", "cpp", "h", "java", "sql", "log"] }] });
    return path ? desktop.importDocument(conversationId, path, chunkBytes, overlapBytes) : null;
  },
  async importDocument(conversationId: string, path: string, chunkBytes: number, overlapBytes: number): Promise<LocalDocument> {
    if (!isTauri()) throw new Error("Document imports require the desktop app.");
    return invoke("import_document", { conversationId, path, chunkBytes, overlapBytes });
  },
  async documentSource(conversationId: string, id: string): Promise<DocumentSection[]> {
    return isTauri() ? invoke("document_source", { conversationId, id }) : [];
  },
  async indexDocument(conversationId: string, id: string): Promise<void> {
    if (!isTauri()) throw new Error("Local embeddings require the desktop app.");
    return invoke("index_document", { conversationId, id });
  },
  async pauseDocument(conversationId: string, id: string): Promise<void> {
    if (isTauri()) return invoke("pause_document", { conversationId, id });
  },
  async removeDocument(conversationId: string, id: string): Promise<void> {
    if (isTauri()) return invoke("remove_document", { conversationId, id });
  },
  async enableDocument(conversationId: string, id: string, enabled: boolean): Promise<void> {
    if (isTauri()) return invoke("enable_document", { conversationId, id, enabled });
  },
  async images(conversationId: string): Promise<ImageAttachment[]> {
    return isTauri() ? invoke("list_images", { conversationId }) : [];
  },
  async chooseImage(conversationId: string): Promise<ImageAttachment | null> {
    if (!isTauri()) throw new Error("Image attachments are stored locally by the desktop app, not this browser preview.");
    const path = await open({ multiple: false, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }] });
    return path ? invoke("import_image", { conversationId, path }) : null;
  },
  async removeImage(conversationId: string, id: string): Promise<void> {
    if (isTauri()) return invoke("remove_image", { conversationId, id });
  },
  async visionStatus(): Promise<VisionStatus> {
    return isTauri() ? invoke("vision_status") : { ocrRuntimeAvailable: false, ocrModelsAvailable: false, generalVisionAvailable: false };
  },
  async readImage(conversationId: string, imageId: string): Promise<OcrResult> {
    if (!isTauri()) throw new Error("Local OCR requires the desktop application.");
    return invoke("extract_image_text", { conversationId, imageId });
  },
  async memories(): Promise<SavedMemory[]> {
    return isTauri() ? invoke("list_memories") : JSON.parse(localStorage.getItem("arthai-preview-memories") ?? "[]");
  },
  async memoryStatus(): Promise<MemoryStatus> {
    if (isTauri()) return invoke("memory_status");
    const items = await desktop.memories();
    const preferences = JSON.parse(localStorage.getItem("arthai-preview-memory-settings") ?? '{"enabled":false,"automatic":false}');
    return { ...preferences, modelInstalled: false, total: items.length, indexed: 0 };
  },
  async setMemorySettings(enabled: boolean, automatic: boolean): Promise<void> {
    if (isTauri()) return invoke("set_memory_settings", { enabled, automatic });
    localStorage.setItem("arthai-preview-memory-settings", JSON.stringify({ enabled, automatic }));
  },
  async addMemory(content: string): Promise<void> {
    if (isTauri()) return invoke("add_memory", { content });
    if (!content.trim() || content.length > 500) throw new Error("A memory must contain 1–500 characters");
    const items = await desktop.memories();
    if (!items.some(m => m.content.toLowerCase() === content.trim().toLowerCase())) items.unshift({ id: crypto.randomUUID(), content: content.trim(), importance: 1, category: "manual", sourceConversationId: null, createdAt: now(), updatedAt: now(), indexed: false });
    localStorage.setItem("arthai-preview-memories", JSON.stringify(items));
  },
  async updateMemory(id: string, content: string): Promise<void> {
    if (isTauri()) return invoke("update_memory", { id, content });
    if (!content.trim() || content.length > 500) throw new Error("A memory must contain 1–500 characters");
    localStorage.setItem("arthai-preview-memories", JSON.stringify((await desktop.memories()).map(m => m.id === id ? { ...m, content: content.trim(), indexed: false, updatedAt: now() } : m)));
  },
  async deleteMemory(id: string): Promise<void> {
    if (isTauri()) return invoke("delete_memory", { id });
    localStorage.setItem("arthai-preview-memories", JSON.stringify((await desktop.memories()).filter(m => m.id !== id)));
  },
  async clearMemories(): Promise<void> {
    if (isTauri()) return invoke("clear_memories");
    localStorage.setItem("arthai-preview-memories", "[]");
  },
  async indexMemories(): Promise<number> {
    if (!isTauri()) throw new Error("Semantic indexing runs in the desktop application, not this browser preview.");
    return invoke("index_memories");
  },
  async setConversationMemory(id: string, enabled: boolean): Promise<void> {
    if (isTauri()) return invoke("set_conversation_memory", { id, enabled });
    const state = readPreview();
    state.conversations = state.conversations.map(c => c.id === id ? { ...c, memoryEnabled: enabled } : c);
    writePreview(state);
  },
  async listConversations(): Promise<Conversation[]> {
    return isTauri() ? invoke("list_conversations") : readPreview().conversations;
  },
  async messages(conversationId: string): Promise<Message[]> {
    return isTauri()
      ? invoke("list_messages", { conversationId })
      : readPreview().messages.filter((m) => m.conversationId === conversationId);
  },
  async createConversation(temporary = false): Promise<Conversation> {
    if (isTauri()) return invoke("create_conversation", { temporary });
    const state = readPreview();
    const conversation: Conversation = {
      id: crypto.randomUUID(),
      title: "New conversation",
      modelId: null,
      createdAt: now(),
      updatedAt: now(),
      temporary,
      memoryEnabled: true,
    };
    state.conversations.unshift(conversation);
    writePreview(state);
    return conversation;
  },
  async renameConversation(id: string, title: string) {
    if (isTauri()) return invoke<void>("rename_conversation", { id, title });
    const state = readPreview();
    const conversation = state.conversations.find((item) => item.id === id);
    if (conversation) conversation.title = title;
    writePreview(state);
  },
  async deleteConversation(id: string) {
    if (isTauri()) return invoke<void>("delete_conversation", { id });
    const state = readPreview();
    state.conversations = state.conversations.filter((item) => item.id !== id);
    state.messages = state.messages.filter((item) => item.conversationId !== id);
    writePreview(state);
  },
  async installedModels(): Promise<ModelSummary[]> {
    return isTauri() ? invoke("list_installed_models") : [];
  },
  async inferenceStatus(): Promise<InferenceStatus> {
    if (isTauri()) return invoke("inference_status");
    return { backend: "Browser preview — no inference", loaded: false, gpuLayers: 0, totalLayers: 0, availableBackends: [], fallback: false };
  },
  async hardware(): Promise<HardwareProfile> {
    if (isTauri()) return invoke("detect_hardware");
    return { os: "Windows", architecture: "x86_64", cpu: "Detected in the desktop app", logicalCores: navigator.hardwareConcurrency || 8, physicalCores: null, totalRamBytes: 16 * 1024 ** 3, availableRamBytes: 10 * 1024 ** 3, gpu: { name: "Local graphics", vendor: "GPU", vramBytes: 8 * 1024 ** 3 }, availableDiskBytes: 100 * 1024 ** 3, backend: "Vulkan", accelerated: true, unifiedMemory: false };
  },
  async modelCatalog(): Promise<CatalogModel[]> {
    return isTauri() ? invoke("list_model_catalog") : previewCatalog;
  },
  async installModel(modelId: string, allowIncompatible = false): Promise<DownloadEvent> {
    if (!isTauri()) throw new Error("Model downloads are available in the installed desktop application.");
    return invoke("install_catalog_model", { modelId, allowIncompatible });
  },
  async pauseModel(modelId: string): Promise<void> {
    if (isTauri()) await invoke("pause_model_download", { modelId });
  },
  async removeModel(modelId: string): Promise<void> {
    if (isTauri()) await invoke("remove_model", { modelId });
  },
  async chooseAndRegisterModel(): Promise<ModelSummary | null> {
    if (!isTauri()) return null;
    const path = await open({ multiple: false, filters: [{ name: "GGUF model", extensions: ["gguf"] }] });
    if (!path) return null;
    return invoke("register_local_model", { path });
  },
  async setActiveModel(modelId: string): Promise<void> {
    if (isTauri()) await invoke("set_active_model", { modelId });
  },
  async settings(): Promise<AppSettings> {
    if (isTauri()) return invoke("get_settings");
    return JSON.parse(localStorage.getItem("arthai-preview-settings") ?? JSON.stringify({
      theme: "dark",
      activeModelId: null,
      temperature: 0.7,
      maxTokens: 1024,
      contextSize: 4096,
      systemPrompt: "You are Arthai, a thoughtful and concise local AI assistant. User data is private and local.",
    }));
  },
  async saveSettings(settings: Partial<AppSettings>): Promise<void> {
    if (isTauri()) {
      return invoke("save_settings", {
        theme: settings.theme,
        temperature: settings.temperature,
        maxTokens: settings.maxTokens,
        contextSize: settings.contextSize,
        systemPrompt: settings.systemPrompt,
      });
    }
    const current = await desktop.settings();
    const updated = { ...current, ...settings };
    localStorage.setItem("arthai-preview-settings", JSON.stringify(updated));
  },
  async generate(conversationId: string, content: string, imageId: string | null = null, useWeb = false): Promise<GenerationEvent> {
    if (!isTauri()) {
      const state = readPreview();
      const user: Message = {
        id: crypto.randomUUID(), conversationId, role: "user", content,
        status: "complete", createdAt: now(),
      };
      state.messages.push(user);
      writePreview(state);
      throw new Error("Run `npm run tauri dev` and install a local model to generate responses.");
    }
    return invoke("generate_message", { conversationId, content, imageId, useWeb });
  },
  async cancel(requestId: string) {
    return isTauri() ? invoke<void>("cancel_generation", { requestId }) : undefined;
  },
  async webSettings(): Promise<WebSettings> {
    if (isTauri()) return invoke("get_web_settings");
    return JSON.parse(localStorage.getItem("arthai-preview-web-settings") ?? '{"enabled":false,"maxPages":4}');
  },
  async setWebSettings(enabled: boolean, maxPages: number): Promise<void> {
    if (isTauri()) return invoke("set_web_settings", { enabled, maxPages });
    localStorage.setItem("arthai-preview-web-settings", JSON.stringify({ enabled, maxPages }));
  },
  async webResearch(conversationId: string, query: string, maxPages = 4): Promise<WebResearchResult> {
    if (!isTauri()) throw new Error("Web research runs in the desktop application.");
    return invoke("web_research", { conversationId, query, maxPages });
  },
  async webSearch(query: string): Promise<SearchResult[]> {
    if (!isTauri()) return [];
    return invoke("web_search", { query });
  },
  async webReadPage(url: string): Promise<PageContent> {
    if (!isTauri()) throw new Error("Web reader runs in the desktop application.");
    return invoke("web_read_page", { url });
  },
  onWebProgress(handler: (event: ResearchProgress) => void): Promise<UnlistenFn> {
    return isTauri()
      ? listen<ResearchProgress>("web://progress", ({ payload }) => handler(payload))
      : Promise.resolve(() => undefined);
  },
  async entitlements(): Promise<EntitlementInfo> {
    if (isTauri()) return invoke("get_entitlements");
    return { plan: "Starter", licenseId: null, expiresAt: null, features: ["web_research"] };
  },
  async checkFeature(featureId: string): Promise<boolean> {
    if (isTauri()) {
      const res: { allowed: boolean } = await invoke("check_feature", { featureId });
      return res.allowed;
    }
    return true; // dev preview allows previewing UI
  },
  async loadLicense(json: string): Promise<EntitlementInfo> {
    if (!isTauri()) throw new Error("License validation requires the desktop application.");
    return invoke("load_license_file", { json });
  },
  async hardwareBenchmark(): Promise<BenchmarkResult> {
    if (isTauri()) return invoke("run_hardware_benchmark");
    return {
      testedAt: now(),
      cpuBrand: "Preview CPU Benchmark",
      logicalCores: navigator.hardwareConcurrency || 8,
      memoryBandwidthEstimateGbps: 34.5,
      estimatedTokensPerSecond: { model1_7B: 21.5, model4B: 10.4, model8B: 5.2, model14B: 2.9 },
      recommendedClass: "Balanced",
    };
  },
  async exportDiagnostics(): Promise<DiagnosticReport> {
    if (isTauri()) return invoke("export_diagnostic_bundle");
    const hw = await desktop.hardware();
    return {
      exportedAt: now(),
      os: hw.os,
      architecture: hw.architecture,
      cpu: hw.cpu,
      totalRamGb: Math.round(hw.totalRamBytes / (1024 ** 3) * 10) / 10,
      gpu: hw.gpu ? `${hw.gpu.name} (${hw.gpu.vendor})` : null,
      backend: hw.backend,
      installedModelsCount: 0,
      conversationsCount: 1,
      messagesCount: 1,
      documentsCount: 0,
      memoriesCount: 0,
      webResearchEnabled: false,
      plan: "Starter",
    };
  },
  async checkAppUpdate(): Promise<AppUpdateInfo> {
    if (isTauri()) return invoke("check_app_update");
    return {
      currentVersion: "0.1.2",
      available: false,
      version: null,
      date: null,
      body: null,
    };
  },
  async installAppUpdate(): Promise<boolean> {
    if (isTauri()) return invoke("install_app_update");
    return false;
  },
  onToken(handler: (event: GenerationEvent) => void): Promise<UnlistenFn> {
    return isTauri()
      ? listen<GenerationEvent>("generation://token", ({ payload }) => handler(payload))
      : Promise.resolve(() => undefined);
  },
  onDone(handler: (event: GenerationEvent) => void): Promise<UnlistenFn> {
    return isTauri()
      ? listen<GenerationEvent>("generation://done", ({ payload }) => handler(payload))
      : Promise.resolve(() => undefined);
  },
  onError(handler: (event: GenerationEvent) => void): Promise<UnlistenFn> {
    return isTauri()
      ? listen<GenerationEvent>("generation://error", ({ payload }) => handler(payload))
      : Promise.resolve(() => undefined);
  },
  onModelProgress(handler: (event: DownloadEvent) => void): Promise<UnlistenFn> {
    return isTauri()
      ? listen<DownloadEvent>("model://progress", ({ payload }) => handler(payload))
      : Promise.resolve(() => undefined);
  },
  onWarning(handler: (event: GenerationEvent) => void): Promise<UnlistenFn> {
    return isTauri() ? listen<GenerationEvent>("generation://warning", ({ payload }) => handler(payload)) : Promise.resolve(() => undefined);
  },
};

export interface ImageAttachment {
  id: string; conversationId: string; originalName: string;
  mediaType: string; sizeBytes: number; createdAt: string;
}
export interface LocalDocument {
  id: string; name: string; status: "pending" | "indexing" | "ready"; enabled: boolean;
  sizeBytes: number; chunks: number; indexed: number; chunkBytes: number; overlapBytes: number;
}
export interface DocumentSection { locator: string; content: string }
export interface VisionStatus {
  ocrRuntimeAvailable: boolean; ocrModelsAvailable: boolean; generalVisionAvailable: boolean;
}
export interface OcrResult {
  width: number; height: number;
  lines: { text: string; confidence: number; polygon: [number, number][] }[];
}
