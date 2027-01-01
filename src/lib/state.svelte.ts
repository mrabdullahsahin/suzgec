import { listen } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { api, type AppError, type Boot, type Entry, type Feed, type Filter, type Row, type Settings, type Sidebar, type View } from "./api";
import { describeError, isLang, type Key, type Lang, type Params, translate } from "./i18n";

export type Scope =
  | { type: "all" }
  | { type: "starred" }
  | { type: "feed" | "category" | "label" | "query"; id: number };
export type Layout = "panels" | "cards" | "focus";
export type DialogState =
  | { type: "add"; url?: string }
  | { type: "scrape"; url: string }
  | { type: "feed"; feed: Feed }
  | { type: "settings"; tab?: string }
  | { type: "stats" }
  | { type: "keys" }
  | { type: "confirm"; text: string; action: string; run: () => Promise<unknown>; back?: DialogState }
  | { type: "prompt"; title: string; label: string; value: string; run: (v: string) => Promise<unknown>; back?: DialogState };
export interface Toast {
  id: number;
  text: string;
  error?: boolean;
  action?: { label: string; run: () => void };
}

const NONE: Sidebar = { feeds: [], categories: [], labels: [], queries: [], unread: 0, starred: 0 };

/** Pencereye özgü küçük tercihler; kaybolursa sorun olmaz. */
const local = {
  get(k: string, d: string): string {
    try {
      return localStorage.getItem(k) ?? d;
    } catch {
      return d;
    }
  },
  set(k: string, v: string) {
    try {
      localStorage.setItem(k, v);
    } catch {
      /* depolama kapalı */
    }
  },
};

class State {
  boot = $state<Boot | null>(null);
  settings = $state<Settings>({} as Settings);
  side = $state<Sidebar>(NONE);
  scope = $state<Scope>({ type: "all" });
  view = $state<View>(local.get("view", "unread") as View);
  layout = $state<Layout>(local.get("layout", "panels") as Layout);
  sidebarOpen = $state(local.get("sidebar", "1") === "1");
  widths = $state({ side: Number(local.get("w-side", "240")), list: Number(local.get("w-list", "380")) });
  query = $state("");
  queryError = $state<string | null>(null);
  rows = $state<Row[]>([]);
  next = $state<{ at: number; id: number } | null>(null);
  maxId = $state(0);
  loading = $state(true);
  loadingMore = $state(false);
  index = $state(-1);
  entry = $state<Entry | null>(null);
  showFull = $state(false);
  fullLoading = $state(false);
  arrivals = $state(0);
  progress = $state<{ done: number; total: number } | null>(null);
  toasts = $state<Toast[]>([]);
  dialog = $state<DialogState | null>(null);
  playing = $state<Entry | null>(null);
  labelMenu = $state(false);
  /** Arama kutusunda düzenlenen kayıtlı arama. */
  editing = $state<{ id: number; name: string } | null>(null);
  /** Liste konumu burada durur; liste kaldırılıp geri gelse de yerini korur. */
  listTop = 0;
  /** Her artışta liste `listTop` konumuna gider. */
  listEpoch = $state(0);

  /** Ekrandaki satırları üreten süzgeç. Yazılmakta olan, belki hatalı sorgudan ayrıdır. */
  #loaded: Filter = {};
  #seq = 0;
  #entrySeq = 0;
  #toast = 0;
  #sideTimer: ReturnType<typeof setTimeout> | undefined;

  get lang(): Lang {
    const l = this.settings.lang === "system" || !this.settings.lang ? this.boot?.systemLang : this.settings.lang;
    return l && isLang(l) ? l : "en";
  }
  t = (key: Key, params?: Params) => translate(this.lang, key, params);
  get mac() {
    return this.boot?.platform === "macos";
  }

  get title(): string {
    const s = this.scope;
    const by = (v: { id: number; name?: string; title?: string }[]) => {
      const x = v.find((i) => "id" in s && i.id === s.id);
      return x?.name ?? x?.title ?? "";
    };
    switch (s.type) {
      case "all":
        return this.t("all");
      case "starred":
        return this.t("starred");
      case "feed":
        return by(this.side.feeds);
      case "category":
        return s.id === 0 ? this.t("uncategorized") : by(this.side.categories);
      case "label":
        return by(this.side.labels);
      case "query":
        return by(this.side.queries);
    }
  }

  /** Ekrandaki listeyi üreten süzgeç; dışa aktarma ve "hepsini okundu yap" da bunu kullanır. */
  get filter(): Filter {
    const f: Filter = { query: this.query.trim(), view: this.view, sort: this.settings.sortOldest ? "oldest" : "newest" };
    const s = this.scope;
    if (s.type === "starred") f.view = "starred";
    if (s.type === "feed") f.feedId = s.id;
    if (s.type === "category") f.categoryId = s.id;
    if (s.type === "label") f.labelId = s.id;
    if (s.type === "query") {
      const q = this.side.queries.find((x) => x.id === s.id)?.query ?? "";
      f.query = f.query ? `(${q || "e:0"}) (${f.query})` : q;
    }
    return f;
  }

  // ------------------------------------------------------------ açılış

  async start() {
    await this.reboot();
    await listen<{ added: number }>("changed", (e) => {
      this.refreshSide();
      if (e.payload.added > 0) this.#countArrivals();
    });
    await listen<{ done: number; total: number }>("progress", (e) => {
      this.progress = e.payload.done < e.payload.total ? e.payload : null;
    });
    if (this.settings.checkUpdates) {
      api
        .checkUpdate()
        .then((u) => u && this.toast(this.t("updateReady", { v: u.version }), { action: { label: this.t("s_about"), run: () => (this.dialog = { type: "settings", tab: "about" }) } }))
        .catch(() => {});
    }
  }

  /** Profil değişince ya da yedek dönünce her şey baştan okunur. */
  async reboot() {
    this.closeEntry();
    this.boot = await api.boot();
    this.settings = this.boot.settings;
    this.scope = { type: "all" };
    this.query = "";
    this.editing = null;
    this.side = await api.sidebar();
    await this.load();
  }

  /** Çalan bölümün konumu, veritabanı değişmeden önce kaydedilir; kimlikler profile özeldir. */
  async stopPlaying() {
    this.playing = null;
    await tick();
  }

  closeEntry() {
    this.#entrySeq++;
    this.entry = null;
    this.index = -1;
    this.labelMenu = false;
  }

  /** Yalnızca bu listeye girecek yeni haberleri sayar; başka kaynağınkiler için düğme çıkmaz. */
  async #countArrivals() {
    const seq = this.#seq;
    try {
      const p = await api.entries({ ...this.#loaded, cursor: null });
      if (seq === this.#seq) this.arrivals = p.entries.filter((r) => r.id > this.maxId).length;
    } catch {
      /* sayaç için hata göstermeye değmez */
    }
  }

  refreshSide() {
    clearTimeout(this.#sideTimer);
    this.#sideTimer = setTimeout(async () => {
      try {
        this.side = await api.sidebar();
        const s = this.scope;
        // Görüntülenen kaynak silindiyse boş ekranda kalma.
        const gone =
          (s.type === "feed" && !this.side.feeds.some((f) => f.id === s.id)) ||
          (s.type === "category" && s.id !== 0 && !this.side.categories.some((c) => c.id === s.id)) ||
          (s.type === "label" && !this.side.labels.some((l) => l.id === s.id)) ||
          (s.type === "query" && !this.side.queries.some((q) => q.id === s.id));
        const alive = new Set(this.side.feeds.map((f) => f.id));
        if (this.rows.some((r) => !alive.has(r.feedId))) {
          this.rows = this.rows.filter((r) => alive.has(r.feedId));
          if (this.entry && !alive.has(this.entry.feedId)) this.closeEntry();
          else this.index = this.entry ? this.rows.findIndex((r) => r.id === this.entry!.id) : -1;
        }
        if (gone) this.go({ type: "all" });
        // İlk kaynak eklenirken liste boştu; kendiliğinden dolsun.
        else if (this.rows.length === 0 && !this.loading) this.load();
      } catch (e) {
        this.fail(e);
      }
    }, 120);
  }

  // ------------------------------------------------------------- liste

  /** Başarılıysa true. Hatalı sorguda eski liste ekranda kalır. */
  async load(): Promise<boolean> {
    const seq = ++this.#seq;
    const filter = this.filter;
    this.loading = true;
    this.arrivals = 0;
    try {
      const p = await api.entries(filter);
      if (seq !== this.#seq) return false;
      this.#loaded = filter;
      this.listTop = 0;
      this.listEpoch++;
      this.rows = p.entries;
      this.next = p.next;
      this.maxId = p.maxId;
      this.queryError = null;
      this.index = this.entry ? this.rows.findIndex((r) => r.id === this.entry!.id) : -1;
      return true;
    } catch (e) {
      if (seq !== this.#seq) return false;
      if ((e as AppError)?.code === "query") this.queryError = this.describe(e);
      else this.fail(e);
      return false;
    } finally {
      if (seq === this.#seq) this.loading = false;
    }
  }

  async loadMore() {
    if (!this.next || this.loadingMore || this.loading) return;
    const seq = this.#seq;
    this.loadingMore = true;
    try {
      const p = await api.entries({ ...this.#loaded, cursor: this.next });
      if (seq !== this.#seq) return;
      const have = new Set(this.rows.map((r) => r.id));
      this.rows.push(...p.entries.filter((r) => !have.has(r.id)));
      this.next = p.next;
    } catch (e) {
      this.fail(e);
    } finally {
      this.loadingMore = false;
    }
  }

  go(scope: Scope) {
    this.scope = scope;
    this.query = "";
    this.queryError = null;
    this.editing = null;
    this.closeEntry();
    this.load();
  }

  /** Bulunulan listeyi sorgu olarak yazar; kayıtlı arama kapsamını kaybetmesin. */
  get scopedQuery(): string {
    const q = this.query.trim();
    const s = this.scope;
    const own = s.type === "query" ? (this.side.queries.find((x) => x.id === s.id)?.query ?? "") : "";
    const pre = s.type === "feed" ? `f:${s.id}` : s.type === "category" && s.id ? `c:${s.id}` : s.type === "label" ? `L:${s.id}` : s.type === "starred" ? "is:starred" : own && `(${own})`;
    return pre && q ? `${pre} (${q})` : pre || q;
  }

  setView(v: View) {
    this.view = v;
    local.set("view", v);
    this.load();
  }
  setLayout(l: Layout) {
    this.layout = l;
    local.set("layout", l);
  }
  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
    local.set("sidebar", this.sidebarOpen ? "1" : "0");
  }
  setWidth(which: "side" | "list", px: number) {
    const [min, max] = which === "side" ? [180, 420] : [280, 720];
    this.widths[which] = Math.round(Math.min(max, Math.max(min, px)));
    local.set(`w-${which}`, String(this.widths[which]));
  }

  // ------------------------------------------------------------ makale

  async select(i: number) {
    const row = this.rows[i];
    if (!row) return;
    this.index = i;
    await this.openEntry(row.id);
    if (i > this.rows.length - 20) this.loadMore();
  }

  async openEntry(id: number) {
    this.labelMenu = false;
    const seq = ++this.#entrySeq;
    try {
      const e = await api.open(id);
      if (seq !== this.#entrySeq) return;
      this.entry = e;
      this.showFull = e.fullContent !== null;
      this.fullLoading = false;
      if (this.settings.markReadOnOpen && !e.isRead) this.setRead([id], true);
    } catch (e) {
      this.fail(e);
    }
  }

  async step(d: 1 | -1) {
    if (d === 1 && this.index >= this.rows.length - 1 && this.next) await this.loadMore();
    const i = this.index < 0 ? (d === 1 ? 0 : -1) : this.index + d;
    if (i >= 0 && i < this.rows.length) await this.select(i);
  }

  async nextUnread() {
    for (;;) {
      const i = this.rows.findIndex((r, i) => i > this.index && !r.isRead);
      if (i >= 0) return this.select(i);
      if (!this.next) return;
      const before = this.rows.length;
      await this.loadMore();
      if (this.rows.length === before) return;
    }
  }

  #patch(ids: number[], p: Partial<Row>) {
    const set = new Set(ids);
    for (const r of this.rows) if (set.has(r.id)) Object.assign(r, p);
    if (this.entry && set.has(this.entry.id)) Object.assign(this.entry, p);
  }

  async setRead(ids: number[], isRead: boolean) {
    this.#patch(ids, { isRead });
    try {
      await api.read(ids, isRead);
      this.refreshSide();
    } catch (e) {
      this.#patch(ids, { isRead: !isRead });
      this.fail(e);
    }
  }

  async setStar(id: number, isStarred: boolean) {
    this.#patch([id], { isStarred });
    try {
      await api.star([id], isStarred);
      this.refreshSide();
    } catch (e) {
      this.#patch([id], { isStarred: !isStarred });
      this.fail(e);
    }
  }

  async setLabel(name: string, on: boolean) {
    const e = this.entry;
    if (!e || !name.trim()) return;
    await this.attempt(async () => {
      const id = await api.toggleLabel(e.id, name, on);
      const labels = on ? [...new Set([...e.labels, id])] : e.labels.filter((l) => l !== id);
      this.#patch([e.id], { labels });
    });
  }

  async readAll() {
    await this.attempt(async () => {
      const ids = await api.readAll({ ...this.#loaded, cursor: null }, this.maxId);
      if (!ids.length) return this.toast(this.t("readAllNone"));
      this.#patch(ids, { isRead: true });
      this.refreshSide();
      this.toast(this.t("readAllDone", { n: ids.length }), { action: { label: this.t("undo"), run: () => this.setRead(ids, false) } });
    });
  }

  async toggleFull() {
    const e = this.entry;
    if (!e) return;
    if (e.fullContent !== null) {
      this.showFull = !this.showFull;
      return;
    }
    if (this.fullLoading) return;
    this.fullLoading = true;
    try {
      const html = await api.full(e.id);
      if (this.entry?.id === e.id) {
        this.entry.fullContent = html;
        this.showFull = true;
      }
    } catch (x) {
      this.fail(x);
    } finally {
      if (this.entry?.id === e.id) this.fullLoading = false;
    }
  }

  async refresh(ids?: number[]) {
    await this.attempt(async () => {
      await api.refresh(ids);
      this.refreshSide();
      // Listenin başındaysa yeni haberler doğrudan girer; aşağıdaysa yeri bozulmaz, düğme çıkar.
      if (!this.entry && this.listTop < 40) await this.load();
    });
  }

  async saveSettings(p: Partial<Settings>) {
    const old = this.settings;
    this.settings = { ...old, ...p };
    try {
      this.settings = await api.saveSettings($state.snapshot(this.settings) as Settings);
      if (p.sortOldest !== undefined) this.load();
    } catch (e) {
      this.settings = old;
      this.fail(e);
      // Örneğin kapı doluysa Rust tarafı ayarı kapatmış olabilir; ekranda gerçek durum görünsün.
      this.settings = await api.boot().then((b) => b.settings).catch(() => old);
    }
  }

  // ---------------------------------------------------------- bildirim

  describe = (e: unknown) => describeError(this.lang, e);

  toast(text: string, o: Partial<Toast> = {}) {
    const id = ++this.#toast;
    this.toasts = [...this.toasts.slice(-2), { id, text, ...o }];
    setTimeout(() => this.dismiss(id), o.action || o.error ? 8000 : 3500);
  }
  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }
  fail(e: unknown) {
    console.error(e);
    this.toast(this.describe(e), { error: true });
  }
  /** Hata olursa kullanıcıya gösterir; başarıyı bildirir. */
  async attempt(fn: () => Promise<unknown>): Promise<boolean> {
    try {
      await fn();
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }
  async copy(text: string) {
    await this.attempt(async () => {
      await navigator.clipboard.writeText(text);
      this.toast(this.t("copied"));
    });
  }
}

export const app = new State();
export const t = (key: Key, params?: Params) => app.t(key, params);
