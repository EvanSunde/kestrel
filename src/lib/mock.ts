// Demo backend used when the UI runs in a plain browser (npm run dev without Tauri).
import type { Game, Overview, Settings, Runner, ReleaseInfo, GameStats, SaveInfo, Backup, Check } from "./api";

const cdn = (id: number, f: string) => `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${id}/${f}`;
const now = Math.floor(Date.now() / 1000);
const day = 86400;

type Seed = [string, number, string[], string, number, string, "windows" | "native" | "steam"];
const seeds: Seed[] = [
  ["Hollow Knight", 367520, ["Action", "Adventure", "Indie"], "Team Cherry", 61, "platinum", "windows"],
  ["Elden Ring", 1245620, ["Action", "RPG"], "FromSoftware Inc.", 142, "gold", "steam"],
  ["Cyberpunk 2077", 1091500, ["RPG"], "CD PROJEKT RED", 88, "platinum", "windows"],
  ["Baldur's Gate 3", 1086940, ["Adventure", "RPG", "Strategy"], "Larian Studios", 173, "platinum", "windows"],
  ["Hades II", 1145350, ["Action", "Indie", "RPG"], "Supergiant Games", 34, "platinum", "windows"],
  ["Celeste", 504230, ["Action", "Adventure", "Indie"], "Maddy Makes Games Inc.", 19, "native", "native"],
  ["Disco Elysium - The Final Cut", 632470, ["RPG"], "ZA/UM", 27, "platinum", "windows"],
  ["Stardew Valley", 413150, ["Indie", "RPG", "Simulation"], "ConcernedApe", 96, "native", "native"],
  ["The Witcher 3: Wild Hunt", 292030, ["RPG"], "CD PROJEKT RED", 0, "platinum", "windows"],
  ["Sekiro: Shadows Die Twice", 814380, ["Action", "Adventure"], "FromSoftware", 0, "platinum", "windows"],
  ["Red Dead Redemption 2", 1174180, ["Action", "Adventure"], "Rockstar Games", 54, "gold", "steam"],
  ["Deep Rock Galactic", 548430, ["Action"], "Ghost Ship Games", 41, "platinum", "windows"],
  ["Balatro", 2379780, ["Casual", "Indie", "Strategy"], "LocalThunk", 63, "platinum", "windows"],
  ["Outer Wilds", 753640, ["Adventure", "Indie"], "Mobius Digital", 0, "platinum", "windows"],
  ["Terraria", 105600, ["Action", "Adventure", "Indie", "RPG"], "Re-Logic", 12, "native", "native"],
  ["My Unmatched Indie Game", 0, [], "", 2, "", "windows"],
  ["Divinity: Original Sin 2", 435150, ["Adventure", "RPG", "Strategy"], "Larian Studios", 38, "platinum", "windows"],
];

const games: Game[] = seeds.map(([title, appid, genres, dev, hrs, tier, kind], i) => ({
  id: i + 1, title, kind, exe: `/home/you/Games/${title.replace(/[^\w]+/g, "")}/game.exe`, work_dir: "", args: "", install_dir: `/home/you/Games/${title}`,
  runner: "", prefix: "", env: [], launch: { mangohud: null, gamemode: null, gamescope: i === 0 ? true : null, gamescope_args: null, wayland: null, nvapi: null, online_fix: null, fsr: null, dxvk_hud: null, disable_esync: null, disable_fsync: null, ntsync: null, hdr: null, wrapper: null,
    gamescope_opts: i === 0 ? { output_w: 2560, output_h: 1440, game_w: 1920, game_h: 1080, refresh: 165, fps_limit: 0, mode: "fullscreen", filter: "fsr", scaler: "", sharpness: 4, grab_cursor: false, adaptive_sync: true, extra_args: "" } : null },
  pre_launch: "", post_exit: "", steam_appid: appid || null,
  description: appid ? `${title} is one of the games in this demo library. In the real app this text comes from the Steam store page.` : "",
  developer: dev, publisher: dev, release_date: appid ? "Feb 24, 2017" : "", genres, tags: appid ? ["Single-player", "Full controller support"] : [],
  cover: appid ? cdn(appid, "library_600x900_2x.jpg") : "", hero: appid ? cdn(appid, "library_hero.jpg") : "", logo: appid ? cdn(appid, "logo.png") : "", icon: "",
  protondb_tier: tier, metacritic: appid ? 87 : null, favorite: [0, 3, 6].includes(i), hidden: false,
  status: (["playing", "playing", "completed", "playing", "playing", "completed", "completed", "playing", "backlog", "backlog", "none", "none", "playing", "backlog", "none", "none"] as const)[i],
  rating: i < 4 ? 5 : null, playtime: hrs ? hrs * 3600 + i * 517 : 0, last_played: hrs ? now - i * day * 1.7 - 3600 : null, play_count: hrs ? Math.round(hrs / 2) : 0,
  added_at: now - i * day * 9, notes: "", save_paths: [], metadata_source: appid ? "steam" : "none",
  gog_id: null, vndb_id: null, vndb_minutes: null, imported_playtime: i === 3 ? 40 * 3600 : 0, uninstalled: i === 16, origin: i === 16 ? "lutris" : "scan", origin_ref: i === 16 ? "12" : "", installed: i !== 16,
}));

let settings: Settings = {
  library_folders: ["/home/you/Games"], watch_folders: true, auto_metadata: true, import_steam: true, min_session_minutes: 3, default_runner: "managed:GE-Proton10-26",
  check_runner_updates: true, auto_update_runner: false, prefer_umu: true, wine_auto_dxvk: true, prefix_mode: "shared", shared_prefix: "", show_uninstalled: true,
  tray: true, close_to_tray: true, start_in_tray: false, library_start: "last",
  defaults: { mangohud: false, gamemode: true, gamescope: false, gamescope_args: "", wayland: false, nvapi: false, fsr: false, dxvk_hud: false, disable_esync: false, disable_fsync: false, ntsync: true, hdr: false, env: [], wrapper: "",
    gamescope_opts: { output_w: 2560, output_h: 1440, game_w: 0, game_h: 0, refresh: 165, fps_limit: 0, mode: "fullscreen", filter: "", scaler: "", sharpness: null, grab_cursor: false, adaptive_sync: true, extra_args: "" } },
  steamgriddb_key: "", backups_dir: "/home/you/.local/share/kestrel/backups", auto_backup_on_exit: true, backups_to_keep: 5,
  minimize_on_launch: true, start_in_big_picture: false, accent: "#F2B544", grid_size: 190, big_picture_sounds: true,
};

// Deterministic pseudo-random sessions for a year.
let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const days = Array.from({ length: 371 }, (_, k) => {
  const d = new Date(Date.now() - (370 - k) * day * 1000);
  const wk = d.getDay() === 0 || d.getDay() === 6;
  const r = rnd();
  const s = r < (wk ? 0.25 : 0.45) ? 0 : Math.round((rnd() * (wk ? 5 : 2.6) + 0.2) * 3600 * (k > 300 ? 1.25 : 1));
  return { date: d.toISOString().slice(0, 10), seconds: s };
});

function overview(range: number): Overview {
  const played = games.filter((g) => g.playtime > 0).sort((a, b) => b.playtime - a.playtime);
  const rt = days.slice(-range).reduce((a, b) => a + b.seconds, 0);
  const prev = days.slice(-range * 2, -range).reduce((a, b) => a + b.seconds, 0);
  const tot = (g: Game, f: number) => ({ game_id: g.id, title: g.title, cover: g.cover, seconds: Math.round(g.playtime * f), sessions: Math.max(1, Math.round(g.play_count * f)), last_played: g.last_played });
  const share = played.slice(0, 7).map((g, i) => tot(g, [0.3, 0.22, 0.15, 0.1, 0.08, 0.05, 0.03][i] * rt / Math.max(1, g.playtime)));
  const genreMap = new Map<string, number>();
  share.forEach((s) => games.find((g) => g.id === s.game_id)!.genres.forEach((x) => genreMap.set(x, (genreMap.get(x) ?? 0) + s.seconds)));
  return {
    total_playtime: games.reduce((a, g) => a + g.playtime, 0), total_sessions: 412, games_played: played.length, library_size: games.length,
    avg_session: 5520, longest_session: { game_id: 4, title: "Baldur's Gate 3", cover: "", started_at: now - 40 * day, duration: 9.4 * 3600 },
    current_streak: 6, longest_streak: 23, days, top_all_time: played.slice(0, 10).map((g) => tot(g, 1)), top_range: share,
    genres: [...genreMap].map(([genre, seconds]) => ({ genre, seconds })).sort((a, b) => b.seconds - a.seconds),
    hours: Array.from({ length: 24 }, (_, h) => Math.round((h < 2 ? 0.5 : h < 8 ? 0.03 : h < 17 ? 0.2 : h < 23 ? 1 : 0.7) * (0.6 + rnd() * 0.6) * rt / 10)),
    weekdays: [0.7, 0.6, 0.8, 0.7, 1.1, 1.6, 1.4].map((f) => Math.round((f * rt) / 8)),
    range_days: range, range_total: rt, prev_range_total: prev, range_sessions: Math.round(rt / 5500),
    recent: played.slice(0, 10).map((g, i) => ({ game_id: g.id, title: g.title, cover: g.cover, started_at: now - i * day * 0.8 - 7200, duration: 3600 + i * 900 })),
  };
}

const runners: Runner[] = [
  { id: "managed:GE-Proton10-26", name: "GE-Proton10-26", path: "/home/you/.local/share/kestrel/runners/GE-Proton10-26", source: "managed", removable: true, compatible: true, kind: "proton" },
  { id: "managed:GE-Proton10-25", name: "GE-Proton10-25", path: "/home/you/.local/share/kestrel/runners/GE-Proton10-25", source: "managed", removable: true, compatible: true, kind: "proton" },
  { id: "steam:Proton - Experimental", name: "Proton - Experimental", path: "/home/you/.local/share/Steam/steamapps/common/Proton - Experimental", source: "steam", removable: false, compatible: true, kind: "proton" },
  { id: "steam:Proton 10.0", name: "Proton 10.0", path: "/home/you/.local/share/Steam/steamapps/common/Proton 10.0", source: "steam", removable: false, compatible: true, kind: "proton" },
  { id: "wine:system", name: "System Wine (wine-10.20 (Staging))", path: "/usr", source: "system", removable: false, compatible: true, kind: "wine" },
];
const rel = (n: number, inst: boolean): ReleaseInfo => ({ source: "ge", tag: `GE-Proton10-${n}`, name: `GE-Proton10-${n}`, published_at: new Date(Date.now() - (28 - n) * 12 * day * 1000).toISOString(), asset_url: "", asset_name: `GE-Proton10-${n}.tar.gz`, size: 512_000_000 + n * 1_000_000, checksum_url: "", partial_size: 0, installed: inst, notes_url: "https://github.com/GloriousEggroll/proton-ge-custom/releases" });

const listeners = new Map<string, ((p: unknown) => void)[]>();
export function listen(event: string, cb: (p: unknown) => void) {
  listeners.set(event, [...(listeners.get(event) ?? []), cb]);
  return () => listeners.set(event, (listeners.get(event) ?? []).filter((x) => x !== cb));
}
function emit(event: string, p: unknown) { (listeners.get(event) ?? []).forEach((cb) => cb(p)); }

let demoUser: string | null = null;
export async function handle(cmd: string, a: any = {}): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 40));
  switch (cmd) {
    case "get_settings": return structuredClone(settings);
    case "save_settings": settings = a.settings; return;
    case "installation_state": return games.map(g => [g.id,g.installed]);
    case "list_games": return structuredClone(games);
    case "get_game": return structuredClone(games.find((g) => g.id === a.id));
    case "update_game": { const i = games.findIndex((g) => g.id === a.game.id); games[i] = a.game; return a.game; }
    case "running_games": return {};
    case "launch_game": { const info = { game_id: a.id, started_at: now, pgid: 1, tool: false }; setTimeout(() => emit("game-started", { ...info, started_at: Math.floor(Date.now() / 1000) }), 50); return info; }
    case "stop_game": setTimeout(() => emit("game-stopped", { game_id: a.id, duration: 1260, recorded: true, tool: false }), 200); return;
    case "session_detail": return days.filter(d => d.date >= a.date && d.seconds && (Date.parse(d.date)-Date.parse(a.date)) / 86400000 < a.days).map((d,i) => {
      const started_at = new Date(d.date + "T10:00:00").getTime()/1000;
      return { id:i, game_id:a.gameId ?? games[i % games.length].id, started_at, ended_at:started_at+d.seconds, duration:d.seconds, seconds:d.seconds };
    });
    case "stats_overview": return overview(a.rangeDays);
    case "game_stats": {
      const g = games.find((x) => x.id === a.id)!;
      const weeks = Array.from({ length: 16 }, (_, i) => ({ date: new Date(Date.now() - (15 - i) * 7 * day * 1000).toISOString().slice(0, 10), seconds: g.playtime ? Math.round(rnd() * 14 * 3600 * (rnd() > 0.25 ? 1 : 0)) : 0 }));
      return { sessions: g.playtime ? Array.from({ length: 8 }, (_, i) => ({ id: i, game_id: g.id, started_at: now - i * day * 1.3 - 5000, ended_at: now - i * day * 1.3, duration: 2400 + Math.round(rnd() * 9000) })) : [], weeks, avg_session: 5400, longest_session: 6.2 * 3600, first_played: g.playtime ? now - 200 * day : null, this_week: 7.5 * 3600, this_month: 21 * 3600 } satisfies GameStats;
    }
    case "list_runners": return runners;
    case "runner_sources": return [["ge", "GE-Proton"], ["cachyos", "Proton-CachyOS"], ["umu", "UMU-Proton"]];
    case "runner_releases": return [27, 26, 25, 24, 23, 22, 21].map((n) => rel(n, n === 26 || n === 25));
    case "launch_command": return "KESTREL_GAME_ID=1 WINEPREFIX=/home/you/.local/share/kestrel/prefixes/hollow-knight-1 PROTONPATH=/home/you/.local/share/kestrel/runners/GE-Proton10-26 GAMEID=umu-367520 STORE=none PROTON_USE_NTSYNC=1 gamemoderun umu-run '/home/you/Games/Hollow Knight/hollow_knight.exe'";
    case "prefix_path": return "/home/you/.local/share/kestrel/prefixes/hollow-knight-1";
    case "read_log": return "# Kestrel 0.1.0 — 2026-12-14 21:04:11\n# Hollow Knight\n# Runner: GE-Proton10-26 (via umu-run)\n\nProtonFixes[1234] INFO: Running protonfix for gameid 367520\nfsync: up and running.\n0024:err:module:import_dll Library MSVCR120.dll not found\nwine: Unhandled page fault on read access\nGame exited normally\n";
    case "save_info": return { manifest_entry: "Hollow Knight", manifest_loaded: true, manifest_age_days: 2, locations: [
      { pattern: "<home>/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat", resolved: "/home/you/.local/share/kestrel/prefixes/hollow-knight-1/drive_c/users/steamuser/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat", paths: ["/home/you/.local/share/kestrel/prefixes/hollow-knight-1/drive_c/users/steamuser/AppData/LocalLow/Team Cherry/Hollow Knight"], files: 6, size: 4_200_000, tags: ["save"], custom: false },
      { pattern: "<winProgramData>/Packages/x", resolved: "/home/you/.local/share/kestrel/prefixes/hollow-knight-1/drive_c/ProgramData/Packages/TeamCherry/SystemAppData/wgs", paths: [], files: 0, size: 0, tags: ["save"], custom: false },
    ], total_files: 6, total_size: 4_200_000, has_registry: false, prefix: "/home/you/.local/share/kestrel/prefixes/hollow-knight-1" } satisfies SaveInfo;
    case "list_backups": return [0, 1, 3].map((i) => ({ game_id: a.id, file: `/x/${i}.tar.gz`, created_at: now - i * day - 4000, label: i === 0 ? "manual" : "auto", size: 1_300_000, files: 6 })) satisfies Backup[];
    case "system_checks": return [
      { id: "vulkan", label: "Vulkan driver", ok: true, detail: "radeon_icd.x86_64.json, radeon_icd.i686.json", fix: "", required: true },
      { id: "vulkan32", label: "32-bit Vulkan loader", ok: true, detail: "Installed", fix: "", required: true },
      { id: "umu", label: "umu-launcher", ok: true, detail: "/usr/bin/umu-run", fix: "", required: false },
      { id: "gamemode", label: "GameMode", ok: true, detail: "/usr/bin/gamemoderun", fix: "", required: false },
      { id: "mangohud", label: "MangoHud", ok: false, detail: "Not installed", fix: "sudo pacman -S mangohud lib32-mangohud", required: false },
      { id: "gamescope", label: "Gamescope", ok: true, detail: "/usr/bin/gamescope", fix: "", required: false },
      { id: "ntsync", label: "NTSync", ok: true, detail: "/dev/ntsync available", fix: "", required: false },
    ] satisfies Check[];
    case "startup_flags": return { big_picture: false, fullscreen: false, tray: false, launch: null };
    case "list_gamepads": return [{ id: 0, name: "Xbox Wireless Controller" }];
    case "app_paths": return { data: "/home/you/.local/share/kestrel", config: "/home/you/.config/kestrel", prefixes: "/home/you/.local/share/kestrel/prefixes", runners: "/home/you/.local/share/kestrel/runners", logs: "/home/you/.local/share/kestrel/logs" };
    case "import_roms": return 0;
    case "vndb_account": return a.disconnect ? (demoUser = null) : demoUser;
    case "vndb_login": return demoUser = "Demo";
    case "vndb_list": {
      const results = [
        {id:"v2002",vote:90,labels:[{id:2,label:"Finished"}],vn:{title:"Steins;Gate",length_minutes:2160,released:"2009-10-15",rating:90,developers:[{name:"5pb."}],description:"A group of friends in Akihabara discovers a way to send messages into the past.",image:{thumbnail:cdn(412830,"library_600x900.jpg"),sexual:0,violence:0}}},
        {id:"v1405",vote:null,labels:[{id:5,label:"Wishlist"}],vn:{title:"The House in Fata Morgana",length_minutes:1700,released:"2012-12-31",rating:89,developers:[{name:"NOVECT"}],description:"An old mansion holds stories from different eras.",image:{thumbnail:cdn(303310,"library_600x900.jpg"),sexual:0,violence:0}}},
      ];
      return {more:false,results:results.filter(e=>(!a.label || e.labels[0].id===a.label) && e.vn.title.toLowerCase().includes((a.search||"").toLowerCase()))};
    }
    case "search_roms": return [{source:a.source,id:"52000",name:"Metroid Fusion",image:"",year:"GBA · Europe · Nov 17, 2002",score:1}];
    case "apply_metadata": {
      const g = games.find(g=>g.id===a.id)!;
      if(a.name) g.title=a.name;
      g.metadata_source=a.source;
      return structuredClone(g);
    }
    case "beat_times": return a.lookup && a.id === 1 ? {source:"HowLongToBeat via GOG", url:"https://www.gog.com/en/game/hollow_knight", times:[["Main",1620],["Main + Sides",2490],["Completionist",3930]]} : null;
    case "similar_games": {
      const related: Record<number,[number,string][]> = {
        367520: [[1030300,"Hollow Knight: Silksong"],[387290,"Ori and the Blind Forest"]],
        1086940: [[640820,"Pathfinder: Kingmaker"],[1184370,"Pathfinder: Wrath of the Righteous"]]
      };
      return (related[a.appid] ?? [[570940,"Dark Souls Remastered"],[1627720,"Lies of P"]]).map(([id,name])=>({source:"steam",id:String(id),name,image:cdn(id,"header.jpg"),year:"",score:1}));
    }
    case "search_metadata": return a.source === "gog"
      ? [{ source: "gog", id: "1308320804", name: "Hollow Knight", image: "", year: "2017", score: 1 }]
      : [{ source: "steam", id: "367520", name: "Hollow Knight", image: cdn(367520, "capsule_231x87.jpg"), year: "", score: 1 }, { source: "steam", id: "1030300", name: "Hollow Knight: Silksong", image: cdn(1030300, "capsule_231x87.jpg"), year: "", score: 0.8 }];
    case "lutris_status": return { found: true, path: "/home/you/.local/share/lutris", games: 42, installed: 31, hours: 618, imported: 0 };
    case "import_lutris": return { added: 27, linked: 9, updated: 0, playtime_added: 618 * 3600, new_ids: [] };
    case "import_steam_playtime": return { games: 11, playtime_added: 402 * 3600, found: true };
    case "scan_library": return { added: [], steam_added: 0 };
    default: return null;
  }
}
