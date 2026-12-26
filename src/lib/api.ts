import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export type Kind = "windows" | "native" | "steam";
export type Status = "none" | "backlog" | "playing" | "completed" | "dropped";

export interface GamescopeOpts {
  output_w: number; output_h: number; game_w: number; game_h: number;
  refresh: number; fps_limit: number;
  mode: "fullscreen" | "borderless" | "windowed";
  filter: "" | "linear" | "nearest" | "fsr" | "nis" | "pixel";
  scaler: "" | "auto" | "integer" | "fit" | "fill" | "stretch";
  sharpness: number | null;
  grab_cursor: boolean; adaptive_sync: boolean; extra_args: string;
}

export const defaultGamescope = (): GamescopeOpts => ({ output_w: 0, output_h: 0, game_w: 0, game_h: 0, refresh: 0, fps_limit: 0, mode: "fullscreen", filter: "", scaler: "", sharpness: null, grab_cursor: false, adaptive_sync: false, extra_args: "" });

/** Same flag order as the backend (models.rs GamescopeOpts::flags). */
export function gamescopeFlags(o: GamescopeOpts): string {
  const f: string[] = [];
  const pair = (k: string, v: number) => { if (v > 0) f.push(k, String(v)); };
  pair("-W", o.output_w); pair("-H", o.output_h); pair("-w", o.game_w); pair("-h", o.game_h);
  pair("-r", o.refresh); pair("--framerate-limit", o.fps_limit);
  if (o.mode === "fullscreen") f.push("-f"); else if (o.mode === "borderless") f.push("-b");
  if (o.filter) f.push("-F", o.filter);
  if (o.scaler) f.push("-S", o.scaler);
  if (o.sharpness != null && (o.filter === "fsr" || o.filter === "nis")) f.push("--sharpness", String(o.sharpness));
  if (o.grab_cursor) f.push("--force-grab-cursor");
  if (o.adaptive_sync) f.push("--adaptive-sync");
  if (o.extra_args.trim()) f.push(o.extra_args.trim());
  return f.join(" ");
}

export interface LaunchOverrides {
  mangohud: boolean | null;
  gamemode: boolean | null;
  gamescope: boolean | null;
  gamescope_args: string | null;
  wayland: boolean | null;
  nvapi: boolean | null;
  online_fix: boolean | null;
  fsr: boolean | null;
  dxvk_hud: boolean | null;
  disable_esync: boolean | null;
  disable_fsync: boolean | null;
  ntsync: boolean | null;
  hdr: boolean | null;
  gamescope_opts: GamescopeOpts | null;
  wrapper: string | null;
}

export interface Game {
  id: number;
  title: string;
  kind: Kind;
  exe: string;
  work_dir: string;
  args: string;
  install_dir: string;
  runner: string;
  prefix: string;
  env: [string, string][];
  launch: LaunchOverrides;
  pre_launch: string;
  post_exit: string;
  steam_appid: number | null;
  description: string;
  developer: string;
  publisher: string;
  release_date: string;
  genres: string[];
  tags: string[];
  cover: string;
  hero: string;
  logo: string;
  icon: string;
  protondb_tier: string;
  metacritic: number | null;
  favorite: boolean;
  hidden: boolean;
  status: Status;
  rating: number | null;
  playtime: number;
  last_played: number | null;
  play_count: number;
  added_at: number;
  notes: string;
  save_paths: string[];
  metadata_source: string;
  gog_id: string | null;
  vndb_id: string | null;
  vndb_minutes: number | null;
  imported_playtime: number;
  uninstalled: boolean;
  origin: string;
  origin_ref: string;
  installed: boolean;
}

export interface LaunchDefaults {
  mangohud: boolean;
  gamemode: boolean;
  gamescope: boolean;
  gamescope_args: string;
  wayland: boolean;
  nvapi: boolean;
  fsr: boolean;
  dxvk_hud: boolean;
  disable_esync: boolean;
  disable_fsync: boolean;
  ntsync: boolean;
  hdr: boolean;
  env: [string, string][];
  gamescope_opts: GamescopeOpts;
  wrapper: string;
}

export interface Settings {
  library_folders: string[];
  watch_folders: boolean;
  auto_metadata: boolean;
  import_steam: boolean;
  min_session_minutes: number;
  default_runner: string | null;
  check_runner_updates: boolean;
  auto_update_runner: boolean;
  prefer_umu: boolean;
  wine_auto_dxvk: boolean;
  prefix_mode: "per_game" | "shared";
  shared_prefix: string;
  show_uninstalled: boolean;
  defaults: LaunchDefaults;
  steamgriddb_key: string;
  backups_dir: string;
  auto_backup_on_exit: boolean;
  backups_to_keep: number;
  minimize_on_launch: boolean;
  start_in_big_picture: boolean;
  tray: boolean;
  close_to_tray: boolean;
  start_in_tray: boolean;
  library_start: "last" | "all" | "installed" | "favorites";
  accent: string;
  grid_size: number;
  big_picture_sounds: boolean;
}

export interface RunningInfo { game_id: number; started_at: number; pgid: number; tool: boolean; prefix: string | null; runner: string | null }
export interface Runner { id: string; name: string; path: string; source: "managed" | "steam" | "system"; removable: boolean; compatible: boolean; kind: "proton" | "wine" }
export interface Flags { big_picture: boolean; fullscreen: boolean; tray: boolean; launch: string | null }
export interface ReleaseInfo { source: string; tag: string; name: string; published_at: string; asset_url: string; asset_name: string; size: number; checksum_url: string; partial_size: number; installed: boolean; notes_url: string }
export interface RunnerProgress { tag: string; stage: "download" | "retry" | "verify" | "extract" | "done" | "stopped"; done: number; total: number }
export type MetaSource = "steam" | "gog" | "vndb" | "openvgdb" | "libretro";
export interface SearchHit { source: MetaSource; id: string; name: string; image: string; year: string; score: number }
export interface LutrisStatus { found: boolean; path: string; games: number; installed: number; hours: number; imported: number }
export interface LutrisImport { added: number; linked: number; updated: number; playtime_added: number; new_ids: number[] }
export interface SteamImport { games: number; playtime_added: number; found: boolean }
export interface Session { id: number; game_id: number; started_at: number; ended_at: number; duration: number }
export interface Day { date: string; seconds: number }
export interface GameTotal { game_id: number; title: string; cover: string; seconds: number; sessions: number; last_played: number | null }
export interface RecentSession { game_id: number; title: string; cover: string; started_at: number; duration: number }
export interface Overview {
  total_playtime: number; total_sessions: number; games_played: number; library_size: number;
  avg_session: number; longest_session: RecentSession | null; current_streak: number; longest_streak: number;
  days: Day[]; top_all_time: GameTotal[]; top_range: GameTotal[]; genres: { genre: string; seconds: number }[];
  hours: number[]; weekdays: number[]; range_days: number; range_total: number; prev_range_total: number; range_sessions: number; recent: RecentSession[];
}
export interface GameStats { sessions: Session[]; weeks: Day[]; avg_session: number; longest_session: number; first_played: number | null; this_week: number; this_month: number }
export interface SaveLocation { pattern: string; resolved: string; paths: string[]; files: number; size: number; tags: string[]; custom: boolean }
export interface SaveInfo { manifest_entry: string | null; manifest_loaded: boolean; manifest_age_days: number | null; locations: SaveLocation[]; total_files: number; total_size: number; has_registry: boolean; prefix: string | null }
export interface Backup { game_id: number; file: string; created_at: number; label: string; size: number; files: number }
export interface Check { id: string; label: string; ok: boolean; detail: string; fix: string; required: boolean }
export interface ScanResult { added: Game[]; steam_added: number }
export interface PadInfo { id: number; name: string }

let mock: typeof import("./mock") | undefined;

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) return invoke<T>(cmd, args);
  mock ??= await import("./mock");
  return mock.handle(cmd, args) as Promise<T>;
}

/** URL for a local image path (cache-busted with a version counter after art changes). */
export function img(path: string | null | undefined, v = 0): string {
  if (!path) return "";
  if (!isTauri || /^https?:/.test(path)) return path;
  return convertFileSrc(path) + (v ? `?v=${v}` : "");
}

export async function on<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  if (!isTauri) {
    mock ??= await import("./mock");
    return mock.listen(event, cb as (p: unknown) => void);
  }
  return listen<T>(event, (e) => cb(e.payload));
}

export const api = {
  settings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  installationState: () => call<[number, boolean][]>("installation_state"),
  games: () => call<Game[]>("list_games"),
  game: (id: number) => call<Game>("get_game", { id }),
  updateGame: (game: Game) => call<Game>("update_game", { game }),
  deleteGame: (id: number, forget: boolean, deletePrefix: boolean) => call<void>("delete_game", { id, forget, deletePrefix }),
  clearIgnored: () => call<number>("clear_ignored"),
  scan: () => call<ScanResult>("scan_library"),
  addGame: (exe: string, title?: string, skipMetadata = false) => call<Game>("add_game", { exe, title, skipMetadata }),
  installFromSetup: (setup: string, title: string) => call<number>("install_from_setup", { setup, title }),
  searchRoms: (term:string, system:string, source:MetaSource) => call<SearchHit[]>("search_roms", {term,system,source}),
  searchMetadata: (term: string, source: MetaSource) => call<SearchHit[]>("search_metadata", { term, source }),
  applyMetadata: (id: number, source: MetaSource, sourceId: string, name?: string) => call<Game>("apply_metadata", { id, source, sourceId, name }),
  lutrisStatus: () => call<LutrisStatus>("lutris_status"),
  importLutris: (keepPrefixes: boolean) => call<LutrisImport>("import_lutris", { keepPrefixes }),
  importSteamPlaytime: () => call<SteamImport>("import_steam_playtime"),
  refreshMetadata: (ids: number[]) => call<void>("refresh_metadata", { ids }),
  setCustomArt: (id: number, kind: string, path: string) => call<Game>("set_custom_art", { id, kind, path }),
  launch: (id: number) => call<RunningInfo>("launch_game", { id }),
  stop: (id: number) => call<void>("stop_game", { id }),
  running: () => call<Record<string, RunningInfo>>("running_games"),
  launchCommand: (id: number) => call<string>("launch_command", { id }),
  readLog: (id: number) => call<string>("read_log", { id }),
  runInPrefix: (id: number, tool: string, exe?: string, args?: string[]) => call<void>("run_in_prefix", { id, tool, exe, args }),
  prefixPath: (id: number) => call<string>("prefix_path", { id }),
  resetPrefix: (id: number) => call<void>("reset_prefix", { id }),
  desktopEntry: (id: number) => call<string>("create_desktop_entry", { id }),
  runners: () => call<Runner[]>("list_runners"),
  runnerSources: () => call<[string, string][]>("runner_sources"),
  releases: (source: string, force = false) => call<ReleaseInfo[]>("runner_releases", { source, force }),
  installRunner: (release: ReleaseInfo, makeDefault: boolean) => call<string | null>("install_runner", { source: release.source, tag: release.tag, makeDefault }),
  pauseDownload: (tag: string) => call<void>("cancel_runner_download", { tag }),
  removeRunner: (id: string) => call<void>("remove_runner", { id }),
  stats: (rangeDays: number) => call<Overview>("stats_overview", { rangeDays }),
  gameStats: (id: number) => call<GameStats>("game_stats", { id }),
  adjustPlaytime: (id: number, seconds: number) => call<void>("adjust_playtime", { id, seconds }),
  saveInfo: (id: number) => call<SaveInfo>("save_info", { id }),
  backup: (id: number) => call<Backup | null>("backup_saves", { id }),
  backups: (id: number) => call<Backup[]>("list_backups", { id }),
  restore: (id: number, file: string) => call<number>("restore_backup", { id, file }),
  deleteBackup: (id: number, file: string) => call<void>("delete_backup", { id, file }),
  updateManifest: () => call<number>("update_save_manifest"),
  checks: () => call<Check[]>("system_checks"),
  pads: () => call<PadInfo[]>("list_gamepads"),
  paths: () => call<Record<string, string>>("app_paths"),
  startupFlags: () => call<Flags>("startup_flags"),
};

export async function openPath(path: string) {
  if (!isTauri) return;
  const { openPath } = await import("@tauri-apps/plugin-opener");
  await openPath(path);
}

export async function openUrl(url: string) {
  if (!isTauri) { window.open(url, "_blank"); return; }
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

export async function pickFile(filters?: { name: string; extensions: string[] }[], title?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ multiple: false, directory: false, filters, title });
  return typeof r === "string" ? r : null;
}

export async function pickFolder(title?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ multiple: false, directory: true, title });
  return typeof r === "string" ? r : null;
}
