export type Role = "user" | "assistant" | "system";

export interface Conversation {
  id: string;
  title: string;
  modelId: string | null;
  createdAt: string;
  updatedAt: string;
  temporary: boolean;
  memoryEnabled: boolean;
}

export interface Message {
  id: string;
  conversationId: string;
  role: Role;
  content: string;
  reasoning?: string;
  status: "complete" | "streaming" | "error";
  createdAt: string;
  imageId?: string | null;
  imageName?: string | null;
  citations?: DocumentCitation[];
}

export interface DocumentCitation {
  label: string; documentId: string; name: string; locator: string;
  excerpt: string; sha256: string; score: number;
}

export interface ModelSummary {
  id: string;
  name: string;
  path: string;
  quantization?: string;
  sizeBytes: number;
  installed: boolean;
  managed: boolean;
}

export interface GpuInfo {
  name: string;
  vendor: string;
  vramBytes: number | null;
}

export interface HardwareProfile {
  os: string;
  architecture: string;
  cpu: string;
  logicalCores: number;
  physicalCores: number | null;
  totalRamBytes: number;
  availableRamBytes: number;
  gpu: GpuInfo | null;
  availableDiskBytes: number;
  backend: string;
  accelerated: boolean;
  unifiedMemory: boolean;
}

export interface InferenceStatus {
  backend: string;
  loaded: boolean;
  gpuLayers: number;
  totalLayers: number;
  availableBackends: string[];
  fallback: boolean;
}

export interface Compatibility {
  level: "Excellent" | "Recommended" | "Usable" | "Not recommended";
  compatible: boolean;
  reason: string;
}

export interface CatalogModel {
  id: string;
  name: string;
  family: string;
  parameters: string;
  quantization: string;
  downloadSizeBytes: number;
  minimumRamGb: number;
  recommendedVramGb: number;
  capabilities: string[];
  contextWindow: number;
  downloadUrl: string;
  filename: string;
  sha256: string;
  license: string;
  sourceUrl: string;
  profile: "Fast" | "Balanced" | "Maximum Quality" | "Memory" | "Vision · install both components";
  compatibility: Compatibility;
  installed: boolean;
}

export interface DownloadEvent {
  modelId: string;
  state: "downloading" | "paused" | "verifying" | "installed" | "error";
  downloadedBytes: number;
  totalBytes: number;
  error?: string;
}

export interface GenerationOptions {
  temperature: number;
  maxTokens: number;
  contextSize: number;
  systemPrompt: string;
}

export interface AppSettings extends GenerationOptions {
  theme: "light" | "dark" | "system";
  activeModelId: string | null;
}

export interface GenerationEvent {
  requestId: string;
  conversationId: string;
  messageId: string;
  token?: string;
  reasoningToken?: string;
  error?: string;
}

export interface SavedMemory {
  id: string;
  content: string;
  importance: number;
  category: string;
  sourceConversationId: string | null;
  createdAt: string;
  updatedAt: string;
  indexed: boolean;
}

export interface MemoryStatus {
  enabled: boolean;
  automatic: boolean;
  modelInstalled: boolean;
  total: number;
  indexed: number;
}

export interface WebSource {
  label: string;
  url: string;
  title: string;
  excerpt: string;
}

export interface SearchResult {
  title: string;
  url: string;
  snippet: string;
}

export interface PageContent {
  url: string;
  title: string;
  text: string;
  wordCount: number;
}

export interface ResearchProgress {
  stage: "searching" | "reading" | "done" | "error";
  message: string;
  resultsFound: number;
  pagesRead: number;
}

export interface WebSettings {
  enabled: boolean;
  maxPages: number;
}

export interface WebResearchResult {
  pages: PageContent[];
  searchResults: SearchResult[];
  sources: WebSource[];
}

export type Plan = "Starter" | "Pro" | "Dev";

export interface EntitlementInfo {
  plan: Plan;
  licenseId: string | null;
  expiresAt: string | null;
  features: string[];
}

export interface FeatureCheckResult {
  feature: string;
  allowed: boolean;
}

export interface DiagnosticReport {
  exportedAt: string;
  os: string;
  architecture: string;
  cpu: string;
  totalRamGb: number;
  gpu: string | null;
  backend: string;
  installedModelsCount: number;
  conversationsCount: number;
  messagesCount: number;
  documentsCount: number;
  memoriesCount: number;
  webResearchEnabled: boolean;
  plan: Plan;
}

export interface BenchmarkResult {
  testedAt: string;
  cpuBrand: string;
  logicalCores: number;
  memoryBandwidthEstimateGbps: number;
  estimatedTokensPerSecond: {
    model1_7B: number;
    model4B: number;
    model8B: number;
    model14B: number;
  };
  recommendedClass: "Fast" | "Balanced" | "Maximum Quality";
}

export interface StorageBreakdown {
  modelsBytes: number;
  documentsBytes: number;
  attachmentsBytes: number;
  databaseBytes: number;
  totalBytes: number;
}

export interface AppUpdateInfo {
  currentVersion: string;
  available: boolean;
  version: string | null;
  date: string | null;
  body: string | null;
}

