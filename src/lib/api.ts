import { invoke } from "@tauri-apps/api/core";

export type Kind = "rss" | "html" | "json";
export type View = "all" | "unread" | "starred";

export interface Scrape {
  item: string;
  title: string;
  link: string;
  content: string;
  author: string;
  date: string;
  image: string;
}
export interface Feed {
  id: number;
  categoryId: number | null;
  url: string;
  siteUrl: string;
  title: string;
  description: string;
  kind: Kind;
  scrape: Scrape | null;
  icon: string | null;
  refreshSec: number | null;
  nextFetchAt: number;
  lastFetchAt: number | null;
  errorCount: number;
  lastError: string | null;
  keepDays: number | null;
  keepMax: number | null;
  fetchFull: boolean;
  muted: boolean;
  unread: number;
}
export type FeedEdit = Pick<
  Feed,
  "title" | "url" | "categoryId" | "refreshSec" | "keepDays" | "keepMax" | "fetchFull" | "muted" | "scrape"
>;
export interface Category {
  id: number;
  name: string;
}
export interface Label {
  id: number;
  name: string;
  count: number;
}
export interface SavedQuery {
  id: number;
  name: string;
  query: string;
  unread: number;
}
export interface Sidebar {
  feeds: Feed[];
  categories: Category[];
  labels: Label[];
  queries: SavedQuery[];
  unread: number;
  starred: number;
}
export interface Row {
  id: number;
  feedId: number;
  feedTitle: string;
  title: string;
  author: string;
  link: string;
  excerpt: string;
  image: string | null;
  publishedAt: number;
  isRead: boolean;
  isStarred: boolean;
  hasAudio: boolean;
  videoId: string | null;
  labels: number[];
}
export interface Entry extends Row {
  content: string;
  fullContent: string | null;
  categories: string[];
  enclosure: { url: string; mime: string; length: number | null; duration: number | null } | null;
  playPos: number;
}
export interface Cursor {
  at: number;
  id: number;
}
export interface Filter {
  query?: string;
  feedId?: number;
  categoryId?: number;
  labelId?: number;
  view?: View;
  sort?: "newest" | "oldest";
  cursor?: Cursor | null;
  limit?: number;
}
export interface Page {
  entries: Row[];
  next: Cursor | null;
  maxId: number;
}
export interface Rule {
  id: number;
  name: string;
  query: string;
  actions: { markRead: boolean; star: boolean; notify: boolean; labels: string[] };
  enabled: boolean;
}
export interface Settings {
  lang: string;
  theme: string;
  customCss: string;
  fontSize: number;
  readerWidth: number;
  readerSerif: boolean;
  loadImages: boolean;
  markReadOnOpen: boolean;
  markReadOnScroll: boolean;
  sortOldest: boolean;
  refreshMin: number | null;
  keepDays: number | null;
  keepMax: number | null;
  notifyNew: boolean;
  closeToTray: boolean;
  checkUpdates: boolean;
  feedServer: boolean;
  feedServerPort: number;
  feedServerKey: string;
  share: { name: string; url: string }[];
  keys: Record<string, string>;
  playbackRate: number;
}
export interface Profile {
  id: string;
  name: string;
}
export interface Boot {
  settings: Settings;
  systemLang: string;
  version: string;
  platform: string;
  profiles: Profile[];
  activeProfile: string;
}
export interface Candidate {
  url: string;
  title: string;
  siteUrl: string;
  note: "noShorts" | "comments" | null;
}
export interface Preview {
  title: string;
  count: number;
  entries: { title: string; link: string; content: string; author: string; publishedAt: number | null; image: string | null }[];
}
export interface Stats {
  total: number;
  unread: number;
  starred: number;
  dbBytes: number;
  heatmap: number[][];
  daily: number[];
  feeds: {
    feedId: number;
    title: string;
    total: number;
    last30: number;
    perWeek: number;
    readRatio: number;
    lastEntryAt: number | null;
    errorCount: number;
    lastError: string | null;
  }[];
}
export interface Update {
  version: string;
  url: string;
  notes: string;
  canInstall: boolean;
}
export interface PluginInfo {
  id: string;
  name: string;
  enabled: boolean;
  size: number;
}
export interface AppError {
  code: string;
  detail: string;
  pos: number | null;
}

type Args = Record<string, unknown>;
const call = <T>(cmd: string, args?: Args) => invoke<T>(cmd, args);

export const api = {
  boot: () => call<Boot>("boot"),
  ready: () => call<void>("ready"),
  sidebar: () => call<Sidebar>("sidebar"),
  saveSettings: (settings: Settings) => call<Settings>("settings_save", { settings }),
  entries: (filter: Filter) => call<Page>("entries", { filter }),
  count: (filter: Filter) => call<number>("entries_count", { filter }),
  open: (id: number) => call<Entry>("entry_open", { id }),
  full: (id: number) => call<string>("entry_full", { id }),
  read: (ids: number[], read: boolean) => call<void>("entries_read", { ids, read }),
  star: (ids: number[], starred: boolean) => call<void>("entries_star", { ids, starred }),
  readAll: (filter: Filter, upTo: number) => call<number[]>("entries_read_all", { filter, upTo }),
  playPos: (id: number, pos: number) => call<void>("entry_play_pos", { id, pos }),
  playerUrl: (video: string) => call<string>("player_url", { video }),
  checkQuery: (q: string) => call<void>("query_check", { q }),
  discover: (url: string) => call<Candidate[]>("feed_discover", { url }),
  addFeed: (feed: Args) => call<number>("feed_add", { feed }),
  editFeed: (id: number, feed: FeedEdit, newCategory: string) => call<void>("feed_edit", { id, feed, newCategory }),
  moveFeed: (id: number, categoryId: number | null) => call<void>("feed_move", { id, categoryId }),
  deleteFeed: (id: number) => call<void>("feed_delete", { id }),
  refresh: (ids?: number[]) => call<{ added: number; failed: number }>("feeds_refresh", { ids: ids ?? null }),
  saveCategory: (id: number, name: string) => call<number>("category_save", { id, name }),
  deleteCategory: (id: number) => call<void>("category_delete", { id }),
  toggleLabel: (entryId: number, name: string, on: boolean) => call<number>("label_toggle", { entryId, name, on }),
  renameLabel: (id: number, name: string) => call<void>("label_rename", { id, name }),
  deleteLabel: (id: number) => call<void>("label_delete", { id }),
  saveSearch: (id: number, name: string, query: string) => call<number>("search_save", { id, name, query }),
  deleteSearch: (id: number) => call<void>("search_delete", { id }),
  rules: () => call<Rule[]>("rules"),
  saveRule: (rule: Rule) => call<number>("rule_save", { rule }),
  deleteRule: (id: number) => call<void>("rule_delete", { id }),
  runRule: (id: number) => call<number>("rule_run", { id }),
  scrapePreview: (url: string, kind: Kind, config: Scrape) => call<Preview>("scrape_preview", { url, kind, config }),
  picker: (url: string) => call<{ url: string; json: string | null }>("picker_open", { url }),
  importOpml: () => call<{ added: number; skipped: number; invalid: number } | null>("opml_import"),
  exportOpml: () => call<boolean>("opml_export"),
  exportEntries: (format: "rss" | "html", name: string, filter: Filter) => call<boolean>("entries_export", { format, name, filter }),
  backup: () => call<boolean>("backup_create"),
  restore: () => call<boolean>("backup_restore"),
  openExternal: (url: string) => call<void>("open_external", { url }),
  share: (id: number, target: number) => call<void>("share", { id, target }),
  stats: () => call<Stats>("statistics"),
  saveProfile: (id: string, name: string) => call<Profile[]>("profile_save", { id, name }),
  deleteProfile: (id: string) => call<Profile[]>("profile_delete", { id }),
  switchProfile: (id: string) => call<void>("profile_switch", { id }),
  plugins: () => call<PluginInfo[]>("plugins"),
  installPlugin: () => call<boolean>("plugin_install"),
  enablePlugin: (id: string, on: boolean) => call<void>("plugin_enable", { id, on }),
  deletePlugin: (id: string) => call<void>("plugin_delete", { id }),
  checkUpdate: () => call<Update | null>("update_check"),
  installUpdate: () => call<void>("update_install"),
};
