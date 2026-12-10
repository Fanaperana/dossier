import { invoke } from '@tauri-apps/api/core';

/* Types mirror crates/core/src/model.rs and friends. Dates are ISO YYYY-MM-DD. */

export type Status = 'valid' | 'expiring' | 'expired' | 'no_expiry';

export interface DocSummary {
  id: string;
  title: string;
  doc_type: string;
  country: string | null;
  holder: string | null;
  doc_number: string | null;
  issuer: string | null;
  issue_date: string | null;
  expiry_date: string | null;
  status: Status;
  tags: string[];
  file_name: string;
  ext: string;
  mime: string;
  size: number;
  pages: number;
  has_thumb: boolean;
  ai_state: 'pending' | 'done' | 'failed' | string;
  starred: boolean;
  source_path: string | null;
  added_at: string;
  updated_at: string;
}

export interface DocDetail extends DocSummary {
  notes: string;
  summary: string;
  fields: Record<string, string>;
  text: string;
  ai_confidence: number | null;
}

export interface DocPatch {
  title?: string;
  doc_type?: string;
  country?: string;
  holder?: string;
  doc_number?: string;
  issuer?: string;
  issue_date?: string;
  expiry_date?: string;
  notes?: string;
  summary?: string;
  fields?: Record<string, string>;
  starred?: boolean;
}

export interface DocFilter {
  query?: string;
  doc_type?: string;
  country?: string;
  tag?: string;
  status?: Status;
  starred?: boolean;
}

export interface Facet {
  key: string;
  count: number;
}

export interface Facets {
  total: number;
  types: Facet[];
  countries: Facet[];
  tags: Facet[];
  expired: number;
  expiring: number;
  starred: number;
  inbox: number;
}

export interface Guess {
  is_document: boolean;
  doc_type: string;
  title: string;
  country: string | null;
  holder: string | null;
  doc_number: string | null;
  issuer: string | null;
  issue_date: string | null;
  expiry_date: string | null;
  tags: string[];
  summary: string;
  fields: Record<string, string>;
  confidence: number;
  source: 'ai' | 'keywords' | string;
}

export type CandidateState = 'queued' | 'pending' | 'imported' | 'ignored' | 'not_doc' | 'duplicate' | 'error';

export interface Candidate {
  id: string;
  path: string;
  file_name: string;
  ext: string;
  size: number;
  mtime: number;
  state: CandidateState;
  score: number;
  guess: Guess | null;
  has_thumb: boolean;
  reason: string | null;
  found_at: string;
  duplicate_of: string | null;
  excerpt: string;
}

export type InboxCounts = Record<Exclude<CandidateState, never>, number>;

export interface Source {
  path: string;
  enabled: boolean;
  last_scan: string | null;
  found: number;
  exists: boolean;
}

export interface Suggestion {
  path: string;
  label: string;
  kind: 'folder' | 'cloud' | 'drive';
}

export interface Progress {
  phase: 'idle' | 'sweeping' | 'reading' | 'understanding' | 'indexing' | 'paused';
  queued: number;
  done: number;
  current: string | null;
  swept_files: number;
  last_error: string | null;
  ai_ready: boolean;
}

export interface PackItem {
  id: string;
  label: string;
  types: string[];
  proves: string | null;
  tags_any: string[];
  /** Whole words; one must be in the title, tags, summary or text. */
  words_any: string[];
  country: string | null;
  /** Days the document must stay valid; 0 = not expired. */
  min_valid_days: number | null;
  /** Issued within this many days. */
  max_age_days: number | null;
  optional: boolean;
  note: string;
  /** How many documents the item needs (default 1). */
  count: number;
}

export interface Pack {
  id: string;
  name: string;
  description: string;
  items: PackItem[];
  builtin: boolean;
  updated_at: string;
  /** The person the pack is for: only their documents count. */
  holder: string | null;
  /** A Lucide icon name from the editor's set, or an emoji; empty for the default. */
  icon: string;
  /** A Tone name; empty for grey. */
  tone: string;
}

export interface ItemCheck {
  item: PackItem;
  state: 'ok' | 'missing' | 'partial' | 'expired' | 'too_old' | 'expires_soon' | 'needs_date';
  problem: string | null;
  chosen: DocSummary | null;
  /** Every picked document, best first, at most `item.count`. */
  chosen_all: DocSummary[];
  /** How many of `chosen_all` meet every rule. */
  good: number;
  picked_by_user: boolean;
  options: DocSummary[];
}

export interface PackCheck {
  pack: Pack;
  items: ItemCheck[];
  ready: boolean;
  have: number;
  need: number;
}

export interface ExportReport {
  path: string;
  files: number;
  pages: number;
  skipped: string[];
  millis: number;
}

export interface Scope {
  tags_any: string[];
  types_any: string[];
  read_files: boolean;
  write: boolean;
}

export interface TokenInfo {
  id: string;
  name: string;
  scope: Scope;
  created_at: string;
  expires_at: string | null;
  last_used: string | null;
  revoked: boolean;
}

export interface McpInfo {
  enabled: boolean;
  port: number;
  url: string;
  error: string | null;
}

export interface DocType {
  id: string;
  label: string;
  group: string;
  icon: string;
  expires: boolean;
  proves: string[];
}

export interface Country {
  code: string;
  alpha3: string;
  name: string;
}

export interface Meta {
  doc_types: DocType[];
  countries: Country[];
  ocr_languages: string[];
}

export type AiBackend = 'builtin' | 'ollama';

export interface AiConfig {
  enabled: boolean;
  /** null: built-in when its models are installed, else Ollama. */
  backend?: AiBackend | null;
  /** Ollama ("Use my own Ollama"). */
  url: string;
  text_model: string;
  vision_model: string;
  embed_model: string;
  /** Built-in: registry model ids per role. */
  vision_id: string;
  brain_id: string;
  embed_id: string;
}

export interface AiStatus {
  /** The backend in use (after the automatic choice). */
  backend: AiBackend;
  reachable: boolean;
  models: string[];
  text_ready: boolean;
  vision_ready: boolean;
  embed_ready: boolean;
  error: string | null;
}

export type ModelRole = 'vision' | 'brain' | 'embed';

/** A model of the built-in AI (registry entry and what is on disk). */
export interface ModelInfo {
  id: string;
  name: string;
  roles: ModelRole[];
  license: string;
  notes: string;
  /** Bytes to download (all files). */
  size: number;
  min_ram_gb: number;
  min_vram_gb: number;
  installed: boolean;
  /** Bytes on disk now, partial downloads included. */
  have: number;
  /** Used where it is (linked), not copied. */
  linked: boolean;
}

export interface ModelsView {
  models: ModelInfo[];
  dir: string;
  /** The helper program (dossier-ai) is installed. */
  helper: boolean;
  downloading: string[];
  /** Built-in search embeddings run on llama.cpp (GPU) or candle (CPU). */
  embed_engine: 'llama' | 'candle';
}

export interface Gpu {
  name: string;
  vram_total: number;
  vram_free: number;
  integrated: boolean;
}

/** This PC's memory and the GPUs the built-in AI can use. */
export interface SystemInfo {
  ram_total: number;
  gpus: Gpu[];
  /** cuda, vulkan, metal or cpu; null without the helper program. */
  helper_backend: string | null;
}

/** The `ai-model` event. */
export interface ModelEvent {
  id: string;
  state: 'downloading' | 'done' | 'failed' | 'cancelled';
  have: number;
  total: number;
  error: string | null;
}

export interface AppSettings {
  auto_lock_minutes: number;
  mcp_enabled: boolean;
  mcp_port: number;
}

export interface Settings {
  ai: AiConfig;
  auto_import: boolean;
  watch: boolean;
  last_backup: string | null;
  app: AppSettings;
}

export interface VaultInfo {
  id: string;
  name: string;
  dir: string;
  created_at: string;
  documents: number;
  disk_bytes: number;
  /** vault.json format and index schema version. */
  format: number;
  schema: number;
  /** Problems with the vault folder, such as sync conflict copies of the index. */
  warnings: string[];
}

export interface Workspace {
  path: string;
  name: string;
  last_opened: string | null;
  exists: boolean;
}

export interface AuditEntry {
  id: number;
  at: string;
  actor: string;
  action: string;
  target: string | null;
  detail: string | null;
}

/** Every change goes through one command; the core writes the audit log. */
export type Change =
  | { op: 'update_doc'; id: string; patch: DocPatch }
  | { op: 'set_tags'; id: string; tags: string[] }
  | { op: 'add_tags'; id: string; tags: string[] }
  | { op: 'delete_doc'; id: string }
  | { op: 'rename_tag'; from: string; to: string }
  | { op: 'set_tag_color'; name: string; color: string | null }
  | { op: 'delete_tag'; name: string }
  | { op: 'import_candidate'; id: string }
  | { op: 'ignore_candidate'; id: string }
  | { op: 'restore_candidate'; id: string }
  | { op: 'add_source'; path: string }
  | { op: 'remove_source'; path: string }
  | { op: 'save_pack'; pack: Pack }
  | { op: 'delete_pack'; id: string }
  | { op: 'pick_for_pack'; pack_id: string; item: string; doc_id: string | null }
  | { op: 'create_token'; name: string; scope: Scope; expires_at: string | null }
  | { op: 'revoke_token'; id: string }
  /** Only a revoked token: deletes it from the list; the audit log keeps its history. */
  | { op: 'remove_token'; id: string }
  | { op: 'set_setting'; key: string; value: string }
  | { op: 'save_page'; page: PageInput }
  | { op: 'delete_page'; id: string }
  | { op: 'restore_version'; doc_id: string; version: number }
  | { op: 'delete_versions'; doc_id: string };

export interface PageSummary {
  id: string;
  title: string;
  icon: string;
  tags: string[];
  starred: boolean;
  excerpt: string;
  updated_at: string;
}

export interface Page {
  id: string;
  title: string;
  icon: string;
  body: string;
  tags: string[];
  starred: boolean;
  created_at: string;
  updated_at: string;
}

export interface PageInput {
  id: string;
  title: string;
  icon: string;
  body: string;
  tags: string[];
  starred: boolean;
}

export interface Related {
  backlinks: PageSummary[];
  links_docs: DocSummary[];
  links_pages: PageSummary[];
  docs: [DocSummary, string][];
  pages: [PageSummary, string][];
}

export interface Version {
  id: number;
  size: number;
  note: string;
  created_at: string;
  has_thumb: boolean;
}

export interface Answer {
  answer: string;
  docs: DocSummary[];
  pages: PageSummary[];
  steps: string[];
}

export interface FormField {
  name: string;
  kind: 'text' | 'checkbox' | 'dropdown' | 'radio' | string;
  options: string[];
}

export interface BackupManifest {
  format: number;
  app_version: string;
  vault_id: string;
  vault_name: string;
  created_at: string;
  documents: number;
  pages: number;
  files: Record<string, string>;
}

export interface ClipIdea {
  kind: 'note' | 'document' | 'snippet';
  title: string;
  tags: string[];
  summary: string;
}

export interface AboutInfo {
  version: string;
  /** This build has an updater public key and address. */
  updates: boolean;
  update_url: string | null;
  os: string;
  debug: boolean;
}

export const api = {
  about: () => invoke<AboutInfo>('about_info'),
  /** A plain-text report made on this PC (versions, counts, scrubbed recent errors). Sent nowhere. */
  diagnostics: () => invoke<string>('diagnostics'),
  lockState: () => invoke<{ unlocked: boolean; info: VaultInfo | null }>('lock_state'),
  workspaces: () => invoke<Workspace[]>('workspaces_list'),
  workspaceAdd: (path: string) => invoke<Workspace>('workspace_add', { path }),
  workspaceForget: (path: string) => invoke<void>('workspace_forget', { path }),
  defaultVaultDir: (name: string) => invoke<string>('default_vault_dir', { name }),
  /** A Diceware passphrase (EFF large wordlist, OS random generator); nothing is stored. */
  generatePassphrase: (words: number) => invoke<string>('generate_passphrase', { words }),
  create: (path: string, name: string, passphrase: string) => invoke<{ info: VaultInfo; recovery_key: string }>('vault_create', { path, name, passphrase }),
  /** `force`: open even though another PC holds the vault ("Open anyway"). */
  unlock: (path: string, secret: string, recovery: boolean, force = false) => invoke<VaultInfo>('vault_unlock', { path, secret, recovery, force }),
  lock: () => invoke<void>('vault_lock'),
  changePassphrase: (current: string, next: string) => invoke<void>('vault_change_passphrase', { current, new: next }),
  /** Replace the data key; `current` is the passphrase or the recovery key. Returns the new recovery key. */
  rotateKey: (current: string, next: string) => invoke<string>('vault_rotate_key', { current, new: next }),

  docs: (filter: DocFilter) => invoke<DocSummary[]>('docs_list', { filter }),
  doc: (id: string) => invoke<DocDetail>('doc_get', { id }),
  facets: () => invoke<Facets>('facets'),
  apply: (change: Change) => invoke<Record<string, unknown>>('apply', { change }),
  reanalyze: (id: string) => invoke<void>('doc_reanalyze', { id }),
  saveOriginal: (id: string, path: string) => invoke<void>('doc_save_original', { id, path }),
  audit: (limit = 200) => invoke<AuditEntry[]>('audit_list', { limit }),

  inbox: (state: CandidateState) => invoke<Candidate[]>('inbox_list', { state }),
  inboxCounts: () => invoke<InboxCounts>('inbox_counts'),
  inboxGet: (id: string) => invoke<{ candidate: Candidate; text: string }>('inbox_get', { id }),
  inboxBulk: (ids: string[], action: 'import' | 'ignore' | 'restore') => invoke<{ ok: number; errors: string[] }>('inbox_bulk', { ids, action }),
  /** Files are queued; folders are walked (subfolders too), or become sources with `asSources`. */
  addFiles: (paths: string[], asSources = false) => invoke<{ files: number; sources: number; folders: number; errors: string[] }>('add_files', { paths, asSources }),
  sources: () => invoke<Source[]>('sources_list'),
  suggestSources: () => invoke<Suggestion[]>('suggest_sources'),
  sweep: () => invoke<void>('sweep_now'),
  progress: () => invoke<Progress | null>('jobs_progress'),
  pause: (paused: boolean) => invoke<void>('jobs_pause', { paused }),

  packs: () => invoke<Pack[]>('packs_list'),
  packCheck: (id: string) => invoke<PackCheck>('pack_check', { id }),
  packPreview: (pack: Pack) => invoke<PackCheck>('pack_preview', { pack }),
  packHolders: () => invoke<string[]>('pack_holders'),
  packExport: (id: string, path: string, format: 'pdf' | 'zip') => invoke<ExportReport>('pack_export', { id, path, format }),
  docsExport: (ids: string[], path: string, format: 'pdf' | 'zip') => invoke<ExportReport>('docs_export', { ids, path, format }),

  tokens: () => invoke<TokenInfo[]>('tokens_list'),
  mcpInfo: () => invoke<McpInfo>('mcp_info'),

  meta: () => invoke<Meta>('meta'),
  settings: () => invoke<Settings>('settings_get'),
  setAi: (ai: AiConfig) => invoke<void>('settings_set_ai', { ai }),
  setApp: (settings: AppSettings) => invoke<void>('settings_set_app', { settings }),
  aiStatus: () => invoke<AiStatus>('ai_status'),
  aiModels: () => invoke<ModelsView>('ai_models'),
  /** Starts in the background; progress and the end come as `ai-model` events (ModelEvent). */
  aiModelDownload: (id: string) => invoke<void>('ai_model_download', { id }),
  aiModelCancel: (id: string) => invoke<void>('ai_model_cancel', { id }),
  /** Import a model file (copied, or used where it is with link). Returns the model id. */
  aiModelImport: (path: string, link: boolean) => invoke<string>('ai_model_import', { path, link }),
  aiModelDelete: (id: string) => invoke<void>('ai_model_delete', { id }),
  aiSystem: () => invoke<SystemInfo>('ai_system'),
  touch: () => invoke<void>('touch'),
  /** Tell the core the UI has unsaved edits, so auto-lock warns first (`locking-soon`). */
  setUnsaved: (unsaved: boolean) => invoke<void>('set_unsaved', { unsaved }),

  pages: (tag?: string) => invoke<PageSummary[]>('pages_list', { tag: tag ?? null }),
  page: (id: string) => invoke<Page>('page_get', { id }),
  related: (kind: 'file' | 'page', id: string) => invoke<Related>('related', { kind, id }),
  searchAll: (query: string, limit = 20) => invoke<{ docs: DocSummary[]; pages: PageSummary[] }>('search_all', { query, limit }),
  /** Add raw bytes (paste, drop, export of a page) as a new document. Returns its id. */
  importBytes: (name: string, bytes: Uint8Array, hint?: { title?: string; tags?: string[] }) =>
    invoke<string>('doc_import_bytes', bytes, {
      headers: { 'x-name': encodeURIComponent(name), 'x-title': encodeURIComponent(hint?.title ?? ''), 'x-tags': encodeURIComponent((hint?.tags ?? []).join(',')) },
    }),
  /** Replace a document's file; the old one is kept as a version. */
  saveVersion: (id: string, bytes: Uint8Array, note: string) => invoke<void>('doc_save_version', bytes, { headers: { 'x-id': encodeURIComponent(id), 'x-note': encodeURIComponent(note) } }),
  versions: (id: string) => invoke<Version[]>('doc_versions', { id }),
  writeExport: (path: string, bytes: Uint8Array) => invoke<void>('write_export', bytes, { headers: { 'x-path': encodeURIComponent(path) } }),
  ask: (question: string) => invoke<Answer>('ask', { question }),
  aiWrite: (instruction: string, page: string, docIds: string[]) => invoke<string>('ai_write', { instruction, page, docIds }),
  /** `formId`: the form's own document, so the AI also reads its printed labels and instructions. */
  aiFillForm: (fields: FormField[], docIds: string[], formId?: string) => invoke<Record<string, string>>('ai_fill_form', { fields, docIds, formId: formId ?? null }),
  clipIdea: (text: string) => invoke<ClipIdea>('clip_idea', { text }),
  backupExport: (path: string) => invoke<{ path: string; files: number; bytes: number; millis: number }>('backup_export', { path }),
  backupInspect: (path: string) => invoke<BackupManifest>('backup_inspect', { path }),
  backupRestore: (path: string, dest: string) => invoke<Workspace>('backup_restore', { path, dest }),
};

/** Decrypted bytes come from the custom protocol, straight from memory. */
export const fileUrl = (id: string, what: 'file' | 'thumb' | 'view') => `http://dossier.localhost/doc/${encodeURIComponent(id)}/${what}`;
export const versionUrl = (id: string, version: number) => `http://dossier.localhost/doc/${encodeURIComponent(id)}/v/${version}`;
export const thaiFontUrl = 'http://dossier.localhost/font/thai';
export const candUrl = (id: string, what: 'thumb' | 'file') => `http://dossier.localhost/cand/${encodeURIComponent(id)}/${what}`;
