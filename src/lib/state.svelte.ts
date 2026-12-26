import { progress, recentGames, inactiveAfter } from "./recommend";
import { localDay } from "./format";
import { api, on, pickFile, type Game, type ReleaseInfo, type RunnerProgress, type RunningInfo, type Settings, type Backup } from "./api";

export type View =
  | { name: "library" }
  | { name: "game"; id: number; tab?: string }
  | { name: "discover" }
  | { name: "stats" }
  | { name: "runners" }
  | { name: "settings" };

export interface Toast { id: number; text: string; kind: "info" | "error" | "success"; action?: { label: string; run: () => void } }

/** UI state that survives switching sections (and restarts, via localStorage). */
export interface UiState {
  libFilter: string;
  libSort: "title" | "recent" | "playtime" | "added" | "release";
  libGenre: string;
  statsRange: number;
  statsWeekly: boolean;
  dismissed: string[];
  settingsCat: string;
  runnersSource: string;
  gameTab: Record<string, string>;
  bpTab: string;
  bpGameId: number | null;
  scroll: Record<string, number>;
}

const UI_KEY = "kestrel.ui.v1";
function loadUi(): UiState {
  const d: UiState = { libFilter: "all", libSort: "recent", libGenre: "", statsRange: 30, statsWeekly: false, dismissed: [], settingsCat: "library", runnersSource: "ge", gameTab: {}, bpTab: "recent", bpGameId: null, scroll: {} };
  try { return { ...d, ...JSON.parse(localStorage.getItem(UI_KEY) ?? "{}") }; } catch { return d; }
}

export function viewKey(v: View): string { return v.name === "game" ? `game:${v.id}` : v.name; }

export interface ConfirmOpts { title: string; body?: string; confirm?: string; danger?: boolean; check?: string }

export type SessionQuery = { date: string; days: number; gameId?: number; weekday?: number; hour?: number };

type Dialog =
  | { kind: "sessions"; query: SessionQuery }
  | { kind: "add" }
  | { kind: "match"; id: number }
  | { kind: "confirm"; opts: ConfirmOpts; resolve: (v: { ok: boolean; checked: boolean }) => void }
  | null;

class AppState {
  games = $state<Game[]>([]);
  progressTime = $state(Math.floor(Date.now()/1000));
  recent = $derived(recentGames(this.games));
  status(g: Game) {
    const run = this.running[g.id];
    return progress(g, this.progressTime, !!run && !run.tool);
  }
  statsRevision = $state(0);
  discoverTab = $state<"forYou" | "store" | "vndb">("forYou");
  vnPage = $state(1);
  vnLabel = $state(0);
  vnTerm = $state("");
  discoverUnplayed = $state(false);
  discoverLimit = $state(12);
  settings = $state<Settings | null>(null);
  running = $state<Record<number, RunningInfo>>({});
  view = $state<View>({ name: "library" });
  bigPicture = $state(false);
  scanning = $state(false);
  meta = $state<{ done: number; total: number; title: string } | null>(null);
  artV = $state<Record<number, number>>({});
  toasts = $state<Toast[]>([]);
  progress = $state<Record<string, RunnerProgress & { speed?: number }>>({});
  runnerRevision = $state(0);
  update = $state<ReleaseInfo | null>(null);
  noRunner = $state(false);
  dialog = $state<Dialog>(null);
  now = $state(Math.floor(Date.now() / 1000));
  search = $state("");
  ready = $state(false);
  ui = $state<UiState>(loadUi());
  /** The main scrolling area, registered by App so we can remember positions per section. */
  scroller: HTMLElement | null = null;
  private history = $state.raw<View[]>([]);
  private future = $state.raw<View[]>([]);
  canBack = $derived(this.history.length > 0 || this.view.name !== "library");
  canForward = $derived(this.future.length > 0);
  returnGame: number | null = null;
  private toastId = 0;

  byId(id: number) { return this.games.find((g) => g.id === id); }

  private rememberScroll() {
    if (this.scroller) this.ui.scroll[viewKey(this.view)] = Math.round(this.scroller.scrollTop);
  }

  go(v: View) {
    if (JSON.stringify(v) === JSON.stringify(this.view)) return;
    this.rememberScroll();
    // Opening a game from a list starts at its top; returning to a section restores where you were.
    if (v.name === "game") delete this.ui.scroll[viewKey(v)];
    this.history = [...this.history.slice(-29), $state.snapshot(this.view) as View];
    this.future = [];
    this.view = v;
  }

  back(): boolean {
    if (!this.canBack) return false;
    this.rememberScroll();
    this.future = [...this.future, $state.snapshot(this.view) as View];
    const prev = this.history.at(-1);
    this.returnGame = this.view.name === "game" && prev?.name === "library" ? this.view.id : null;
    this.history = this.history.slice(0, -1);
    this.view = prev ?? { name: "library" };
    return true;
  }

  forward() {
    const next = this.future.at(-1);
    if (!next) return;
    this.rememberScroll();
    this.history = [...this.history, $state.snapshot(this.view) as View];
    this.future = this.future.slice(0, -1);
    this.view = next;
  }

  recentSessions(g: Game) {
    const day = g.last_played ? new Date(g.last_played * 1000) : new Date();
    day.setDate(day.getDate() - 29);
    this.sessions(localDay(day), 30, {gameId:g.id});
  }

  sessions(date: string, days = 1, filters: Partial<SessionQuery> = {}) {
    this.dialog = { kind: "sessions", query: { date, days, ...filters } };
  }

  library(filter = "all", genre = "") {
    this.search = "";
    this.ui.libGenre = genre;
    this.ui.libFilter = filter;
    this.go({ name: "library" });
    this.ui.scroll.library = 0;
  }

  toast(text: string, kind: Toast["kind"] = "info", action?: Toast["action"]) {
    const id = ++this.toastId;
    this.toasts.push({ id, text, kind, action });
    setTimeout(() => this.dismiss(id), kind === "error" ? 9000 : action ? 12000 : 4500);
  }
  dismiss(id: number) { this.toasts = this.toasts.filter((t) => t.id !== id); }

  confirm(opts: ConfirmOpts): Promise<{ ok: boolean; checked: boolean }> {
    return new Promise((resolve) => { this.dialog = { kind: "confirm", opts, resolve }; });
  }

  async refresh() { this.games = await api.games(); }

  async refreshGame(id: number) {
    try {
      const g = await api.game(id);
      const i = this.games.findIndex((x) => x.id === id);
      if (i >= 0) this.games[i] = g; else this.games.push(g);
      this.artV[id] = (this.artV[id] ?? 0) + 1;
    } catch { /* deleted */ }
  }

  async save(g: Game) {
    const n = await api.updateGame($state.snapshot(g) as Game);
    const i = this.games.findIndex((x) => x.id === n.id);
    if (i >= 0) this.games[i] = n;
    return n;
  }

  async saveSettings(s: Settings) {
    await api.saveSettings($state.snapshot(s) as Settings);
    this.settings = s;
    this.applyAccent();
  }

  applyAccent() {
    const a = this.settings?.accent || "#F2B544";
    document.documentElement.style.setProperty("--accent", a);
  }

  /** Point a game at its executable again (moved or not-installed games). */
  async locate(id: number) {
    const g = this.byId(id);
    if (!g) return;
    const f = await pickFile(undefined, `Where is ${g.title}'s executable?`);
    if (!f) return;
    const dir = f.substring(0, f.lastIndexOf("/"));
    const kind = g.origin === "rom" ? "native" : f.toLowerCase().endsWith(".exe") ? "windows" : g.kind === "steam" ? "native" : g.kind;
    await this.save({ ...g, exe: f, kind, work_dir: dir, install_dir: g.install_dir || dir, uninstalled: false });
    await this.refreshGame(id);
    this.toast(`${g.title} is ready to play`, "success");
  }

  async play(id: number) {
    if (this.running[id]) { this.toast("Already running"); return; }
    const g0 = this.byId(id);
    if (g0 && !g0.installed) {
      this.toast(`${g0.title} isn't installed`, "info", { label: "Locate…", run: () => this.locate(id) });
      return;
    }
    try {
      const info = await api.launch(id);
      this.running[id] = info;
      const g = this.byId(id);
      this.toast(`Starting ${g?.title ?? "game"}…`);
    } catch (e) {
      this.toast(String(e), "error");
    }
  }

  async stop(id: number) {
    try { await api.stop(id); } catch (e) { this.toast(String(e), "error"); }
  }

  async scan() {
    this.scanning = true;
    try {
      const r = await api.scan();
      await this.refresh();
      if (r.added.length) this.toast(`Added ${r.added.length} game${r.added.length > 1 ? "s" : ""}`, "success");
      else this.toast("No new games found");
    } catch (e) { this.toast(String(e), "error"); }
    finally { this.scanning = false; }
  }

  async init() {
    this.settings = await api.settings();
    this.applyAccent();
    if (this.settings.library_start !== "last") this.ui.libFilter = this.settings.library_start;
    this.ui.scroll = {};
    $effect.root(() => {
      $effect(() => {
        if (!Object.keys(this.running).length) return;
        const updateClock = () => { this.now = Math.floor(Date.now() / 1000); };
        updateClock();
        const timer = setInterval(updateClock, 1000);
        return () => clearInterval(timer);
      });
      // One wake-up at the next inactivity boundary, even if the window stays open.
      $effect(() => {
        let next = Infinity;
        for (const g of this.games) {
          if (!g.last_played) continue;
          const due = g.last_played + inactiveAfter;
          if (due > this.progressTime) next = Math.min(next, due);
        }
        if (!Number.isFinite(next)) return;
        const timer = setTimeout(() => {
          this.progressTime = Math.floor(Date.now() / 1000);
        }, Math.min(2_147_483_647, next * 1000 - Date.now()));
        return () => clearTimeout(timer);
      });
      $effect(() => {
        const snap = JSON.stringify(this.ui);
        try { localStorage.setItem(UI_KEY, snap); } catch { /* storage full or disabled */ }
      });
    });
    await this.refresh();
    // Uninstalls can happen outside Kestrel. Recheck on return without polling
    // or replacing game objects while an editor is open.
    let checking = false;
    window.addEventListener("focus", async () => {
      if (checking) return;
      checking = true;
      this.progressTime = Math.floor(Date.now()/1000);
      try {
        const installed = new Map(await api.installationState());
        for (const game of this.games) {
          const present = installed.get(game.id);
          if (present !== undefined && game.installed !== present) game.installed = present;
        }
      } catch (error) { console.warn("Could not recheck installed games", error); }
      finally { checking = false; }
    });
    const r = await api.running();
    for (const [k, v] of Object.entries(r)) this.running[Number(k)] = v;
    const flags = await api.startupFlags().catch(() => null);
    if (this.settings.start_in_big_picture || flags?.big_picture) this.bigPicture = true;
    on("open-big-picture", () => (this.bigPicture = true));
    this.ready = true;

    on("library-changed", () => this.refresh());
    on<number>("game-updated", (id) => this.refreshGame(id));
    on<boolean>("scan-state", (s) => (this.scanning = s));
    on<{ done: number; total: number; title: string }>("metadata-progress", (p) => {
      this.meta = p.done >= p.total ? null : p;
    });
    on<RunningInfo>("game-started", (i) => (this.running[i.game_id] = i));
    on<{ game_id: number; duration: number; recorded: boolean; tool: boolean }>("game-stopped", (e) => {
      delete this.running[e.game_id];
      this.progressTime = Math.floor(Date.now()/1000);
      if (e.recorded) this.statsRevision++;
      this.refreshGame(e.game_id);
      const g = this.byId(e.game_id);
      if (e.recorded && g) this.toast(`${g.title}: played ${Math.round(e.duration / 60)} min`, "success");
      if (!e.tool && g && e.duration < 8) this.toast(`${g.title} closed right away. Check the log for errors.`, "error", { label: "Open log", run: () => this.go({ name: "game", id: g.id, tab: "logs" }) });
    });
    // Measure only new bytes in this attempt, excluding any resumed prefix.
    const starts = new Map<string, { time: number; offset: number }>();
    on<RunnerProgress>("runner-progress", (p) => {
      if (p.stage !== "download") starts.delete(p.tag);
      if (p.stage === "download") {
        const time = performance.now();
        const start = starts.get(p.tag);
        if (!start || p.done < start.offset) starts.set(p.tag, { time, offset: p.done });
        else if (time - start.time >= 1000) {
          const speed = (p.done - start.offset) * 1000 / (time - start.time);
          this.progress[p.tag] = { ...p, speed };
          return;
        }
      }
      if (p.stage === "done" || p.stage === "stopped") {
        delete this.progress[p.tag];
        if (p.stage === "stopped") this.runnerRevision++;
      } else this.progress[p.tag] = p;
    });
    on<ReleaseInfo>("runner-update-available", (r) => {
      this.update = r;
      this.toast(`${r.tag} is available`, "info", { label: "Install", run: () => this.installUpdate() });
    });
    on<string>("runner-updated", (tag) => this.toast(`Updated to ${tag} and set it as default`, "success"));
    on("no-runner", () => (this.noRunner = true));
    on("runners-changed", async () => { this.runnerRevision++; this.settings = await api.settings(); this.noRunner = false; });
    on<string[]>("auto-added", (titles) => this.toast(`New: ${titles.slice(0, 3).join(", ")}${titles.length > 3 ? ` +${titles.length - 3}` : ""}`, "success"));
    on<Backup>("backup-created", (b) => {
      const g = this.byId(b.game_id);
      this.toast(`Saves backed up${g ? ` for ${g.title}` : ""}`, "success");
    });
    on<string>("toast-error", (t) => this.toast(t, "error"));
    on<{ game_id: number; found: boolean }>("installer-finished", (e) => {
      const g = this.byId(e.game_id);
      if (e.found) this.toast(`${g?.title ?? "Game"} installed`, "success", { label: "Open", run: () => this.go({ name: "game", id: e.game_id }) });
      else this.toast("Installer finished, but no game executable was found. Set it in the game's Launch tab.", "error", { label: "Open", run: () => this.go({ name: "game", id: e.game_id, tab: "launch" }) });
    });
  }

  async installUpdate() {
    if (!this.update || this.progress[this.update.tag]) return;
    const r = this.update;
    try {
      const id = await api.installRunner(r, true);
      if (id === null) return;
      this.toast(`${r.tag} installed and set as default`, "success");
      this.update = null;
    } catch (e) { this.toast(String(e), "error"); }
  }
}

export const app = new AppState();
