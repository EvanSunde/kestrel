# Kestrel

A fast, good-looking game launcher for Linux. Point it at your games folder and it does the rest: finds each game, pulls art and info, runs Windows games through a managed Proton with their own prefix, tracks every minute you play and backs up your saves.

Built with Tauri 2 (Rust backend, Svelte 5 UI), so it starts fast and uses little memory.

![Library](docs/screenshots/library.png)

## What it does

**Library that fills itself**
- Scans your library folders and finds the right executable in each game folder. It skips installers, redistributables, crash handlers and anti-cheat setup, and it handles Unreal `-Shipping` binaries.
- Reads GOG `goggame-*.info` files for the exact title and launch task.
- Finds games already installed inside Wine prefixes (Lutris/Bottles style) and keeps using that prefix.
- Detects native Linux builds (`.x86_64`, AppImage, ELF binaries, GOG `start.sh`).
- Imports installed Steam games. They launch through Steam and their playtime is still tracked.
- Watches your folders: copy or install a game and it appears on its own.
- Matches each game automatically, trying **Steam** (with **ProtonDB tier**), then **GOG**, then **VNDB** for visual novels. You get cover, background, logo, description, genres, developer and release date. SteamGridDB (optional key) fills remaining art gaps.
- Lets you fix a wrong match by searching Steam, GOG, VNDB, OpenVGDB or Libretro, or set your own cover, background or logo.
- Keeps games that aren't installed (imported, or files moved) in the library, dimmed, with their playtime. **Locate** re-links them.

**ROMs and visual novels**
- Go to **Settings → Import → ROMs**. Select a folder for one system, a Linux emulator executable and any arguments it needs. Kestrel passes the ROM path as the last argument. Adjust individual games under **Launch**.
- Kestrel scans common cartridge, disc and archive formats, including ZIP and 7z. Use a dedicated ROM folder. EmulationStation’s `gamelist.xml` in that folder supplies names, descriptions, dates, studios, genres and local covers. Artwork must be inside the selected folder. Repeating the import skips existing games. Open **Find metadata → ROMs** to search OpenVGDB by title and console and choose a regional release. The first search downloads a verified 9 MB catalog for offline searches. **Libretro** searches alternate box art by console and keeps the game details intact.
- Open **Discover → Visual novels** or **Settings → Import → VNDB** and connect with a [VNDB token](https://vndb.org/u/tokens) granted only `listread`. Browse covers, summaries, scores and reading times, search by title or filter by list. Play a match, link an existing game or choose its executable. Confirm each import to bring in reading time, your rating and Finished or Dropped status. Kestrel keeps the token in memory until disconnect or exit. It never writes to VNDB.

**Discover and plan**
- **Discover** ranks installed games on your device using favorites, ratings, status, playtime, session count and recency. Genre, tags and developer similarities explain the suggestions. Hidden, dropped and low-rated games are excluded.
- **Discover → New games** searches Steam by title. When automatic metadata is on, opening Discover looks up similar games for up to three Steam IDs. With it off, choose **Load suggestions** to opt in for this visit. Kestrel caches similarity lists for a day, ranks the results locally and filters out owned titles. Hide individual suggestions or restore them later.
- **Time to beat** in the game overview shows VNDB reading time when available. For other games, opt in to a title lookup for HowLongToBeat estimates on matching GOG pages. Results are cached for 30 days. Coverage depends on the store listing.

**Proton, managed**
- Downloads **GE-Proton**, **Proton-CachyOS** or **UMU-Proton** from inside the app, with checksum verification. Picks up Steam's Proton builds and AUR-installed ones too.
- **Wine & Proton** shows the exact archive, download size, speed and estimated time remaining. Pause and resume downloads, including after restarting Kestrel. Interrupted transfers retry automatically. Kestrel checks the size and SHA-512 checksum before unpacking.
- If an old version downloaded ARM64 on an x86-64 machine, install the matching x86-64 build in **Wine & Proton**. Incompatible builds are marked **Wrong CPU architecture** and skipped at launch. You can remove them from the installed list. If a game was pinned to one, select the new version in its launch options.
- Can auto-install each new GE-Proton release and make it the default. Games pinned to a version keep it.
- **A prefix per game** or **one shared prefix** for everything (Settings → Proton & prefixes). Any game can still have its own prefix folder. Proton installs DXVK, VKD3D-Proton and everything else the prefix needs. Kestrel won't start two games in the same prefix with different Proton versions.
- Uses **umu-launcher** when installed (Steam Runtime + protonfixes keyed by Steam app ID), and calls Proton directly otherwise.
- Prefix tools: winecfg, winetricks, regedit, "run an .exe in this prefix", open or delete the prefix.
- **Install from setup.exe**: runs a GOG/offline installer in a fresh prefix, then finds the installed game.

**System Wine too**
Your distro's Wine (`wine` / `wine-staging`) shows up as *System Wine* next to the Proton builds. Use it as the default or for single games. Plain Wine doesn't include DXVK, so on a game's first launch Kestrel runs `winetricks dxvk vkd3d` in its prefix (can be turned off).

**Per-game launch options** in collapsed categories. Each shows a one-line summary and a "Changed" mark when it differs from your defaults, and you can reset them all at once:
- **Gamescope**: on/off per game, and either your global gamescope settings or custom ones: output and render resolution, refresh rate, FPS limit, fullscreen/borderless/window, FSR/NIS/linear/nearest/pixel upscaling with sharpness, scaling mode, mouse lock, VRR and extra arguments.
- **Custom launch command**, Steam-style: `PROTON_LOG=1 obs-gamecapture %command% -dx11`. Set globally or per game.
- MangoHud, GameMode, Wayland driver, NVAPI/DLSS, FSR, HDR, NTSync, DXVK HUD, esync/fsync, environment variables, arguments, working folder, pre-launch/post-exit scripts, and the exact final command.

**Online-Fix.me co-op for Windows games**

1. Use a compatible game build with the matching co-op files already installed. Only load DLLs you trust. Kestrel does not download or verify these files.
2. Select the Windows executable in Kestrel. Open **Launch options → Compatibility → Online-Fix co-op**, choose **On**, then **Save changes**.
3. Start Steam if the game requires it. Launch the game and use its multiplayer menu. Players should use matching game and fix versions.

This option defaults to off. It tells Wine or Proton to prefer local Online-Fix, Steam overlay, Steam API, winmm and dinput8 DLLs with a builtin fallback. Existing explicit DLL rules take priority. Check the saved launch command for `WINEDLLOVERRIDES`. Select **Default** and save to remove the preset. It leaves files on disk untouched and does not apply to prefix tools, Steam client launches or native Linux games.

**Import** (Settings → Import, only when you click it)
- **Lutris**: games (installed or not), executables, arguments, environment variables, Wine prefixes (optional), cover art, last played and playtime. Games already in Kestrel are matched, not duplicated, and re-running only adds new hours. Emulator and other runners launch through Lutris.
- **Steam playtime** for every library game with a Steam app id, without double-counting time Kestrel already tracked.

**Automatic progress**
- A running game or a session recorded in the past 30 days counts as **Playing**. Unplayed games and games idle for 30 days move to **Backlog**.
- Uninstalling a played, unfinished game shows **Dropped**. You can also mark a game dropped from its menu. A new recorded session resumes tracking.
- Use **Mark complete** when you finish. **Completed** survives replays and uninstalling. **Undo completion** restores automatic tracking.
- **Recent** shows installed games with play history. Click a progress label to filter the library.

**Playtime you can trust**
Every child process gets a marker in its environment, and a session only ends when the last process carrying it exits. Wine's detached processes are counted, and launchers that exit early don't end the session. Steam games are followed by their `SteamAppId`. Under **Settings → Library**, choose a minimum of three minutes (default) or five. Shorter launches leave playtime, last played and session count unchanged. Existing history and imported playtime are preserved.

**Statistics**
Hours in the last 7/30/90/365 days with a comparison to the previous period, a 12-month activity heatmap, hours per day/week (with a table view), most played, genres, time of day, day of week, streaks, average and longest sessions, recent sessions. Choose **Weekly** for Monday-based weeks. The first and last bars include only the selected dates. Click a day, week, hour or weekday to inspect its sessions in a side panel. Step between periods, open a game, or press Escape to close the panel. Sessions crossing midnight contribute only the overlapping time. Streaks still require five minutes per day. Game pages include a clickable 16-week chart and session history.

**Saves**
- Finds save locations with the [Ludusavi](https://github.com/mtkennerly/ludusavi) manifest (24k+ games), resolved inside each game's Proton prefix.
- Versioned `.tar.gz` backups. Automatic after every session, skipped when nothing changed. Keeps the last N.
- One-click restore that takes a safety backup first. Custom save folders per game.
- Point the backups folder at Syncthing/Nextcloud to carry saves between machines.

**Controller & Big Picture**
- Mouse back and forward buttons and **Alt + Left/Right** move through history. The Big Picture carousel supports wheel input. Movement honors the system reduced-motion setting.
- Full controller navigation (via gilrs). D-pad and stick with repeat, A/B/X/Y, LB/RB to switch sections or tabs.
- Big Picture: fullscreen carousel with each game's art, details sheet, favorites, save backup and navigation sounds. Press **Start** or **F11**.
- The Guide button brings Kestrel to the front when no game is running. Input is ignored while you're playing.

**Tray and command line**
- Tray icon with recent games (click to play), Stop for running games, Big Picture, Show/Hide and Quit. The close button can keep Kestrel in the tray, it can start hidden, and it gets out of the way while you play. This uses the StatusNotifier protocol: KDE, XFCE, Cinnamon and others work out of the box; GNOME needs the AppIndicator extension. With no tray host, closing quits as usual.
- `kestrel-launcher --big-picture`, `kestrel-launcher --fullscreen`, `kestrel-launcher --tray`, `kestrel-launcher --launch "Hades"` (title or id). They also work on an already running Kestrel. `kestrel-launcher --help` lists them.

**Quality of life**
- Library filter, sort, genre and scroll position, each game's open tab, the stats range, the Settings category and your Big Picture position are remembered when you switch sections and across restarts. "Library opens on" can instead always start on All, Installed or Favorites.

Continue-playing shelf, favorites, status (backlog/playing/completed/dropped), 5-star rating, notes, hide games, right-click menus, live "Playing" timer, crash hint when a game closes immediately, colour-highlighted logs, "Add to app menu" (`.desktop` entries run `kestrel-launcher --launch <id>`), system check with Arch fix commands, accent colour and cover size.

| | |
|---|---|
| ![Game](docs/screenshots/game.png) | ![Stats](docs/screenshots/stats.png) |
| ![Launch options](docs/screenshots/launch-options.png) | ![Big Picture](docs/screenshots/big-picture.png) |

## Install on Arch Linux

The Arch packages use **`kestrel-launcher-bin`** (prebuilt) and **`kestrel-launcher-git`** (source). The AUR names `kestrel` and `kestrel-bin` belong to an unrelated encryption tool. Only install a prebuilt package if the [release](https://github.com/EvanSunde/kestrel/releases) includes a file named `kestrel-launcher-bin-…-x86_64.pkg.tar.zst`. Otherwise use the source instructions below.

```bash
sudo pacman -U ./kestrel-launcher-bin-*.pkg.tar.zst
```

Launch from the application menu or run `kestrel-launcher`.

**Upgrading from the old launcher** — Check `pacman -Qi kestrel-bin` or `pacman -Qi kestrel-git` first. Only remove an old package if its description and URL identify this game launcher. For an old local install, use the old checkout's `./scripts/install-arch.sh --uninstall`. Your settings, games, prefixes and backups stay in the same locations. Recreate any per-game menu shortcuts that point to the old executable.

### Build from source

```bash
git clone https://github.com/EvanSunde/kestrel.git kestrel && cd kestrel
./scripts/install-arch.sh
```

This installs the build dependencies with pacman, builds a release binary and installs it to `~/.local/bin/kestrel-launcher` with a menu entry and icon. Run it again to update. `--uninstall` removes the app and keeps your library data.

Recommended extras (the in-app **Proton → System check** tells you what's missing):

```bash
sudo pacman -S umu-launcher gamemode lib32-gamemode mangohud lib32-mangohud gamescope winetricks lib32-vulkan-icd-loader
```

`packaging/arch/PKGBUILD` builds the latest Git revision with `makepkg -si`.

## One-click install for others

Each push or merge to `main` runs tests, builds the x86-64 Arch package, AppImage, DEB and RPM, and publishes them together with `SHA256SUMS` on GitHub. The release workflow increments the patch version automatically, then pushes the version commit and tag together after the build passes. A newer push supersedes an older build that has yet to publish.

For a minor or major release, run `node scripts/release-version.mjs 0.6.0` with the desired version and commit the changes before merging. Optionally include release notes in `docs/releases/v0.6.0.md`. To retry an interrupted publication, run **Actions → Release → Run workflow** on `main`. An already published version at the same commit is skipped.


## Develop

```bash
npm install
npx tauri dev          # app with hot reload
npm run dev            # UI only, in a browser, with demo data (src/lib/mock.ts)
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Requirements: Rust (stable), Node 20+, `webkit2gtk-4.1`, `gtk3`, `librsvg`.

## Where things live

| Path | What |
|---|---|
| `~/.config/kestrel/settings.json` | Settings |
| `~/.local/share/kestrel/kestrel.db` | Library, sessions (SQLite) |
| `~/.local/share/kestrel/prefixes/` | One Wine prefix per game |
| `~/.local/share/kestrel/runners/` | Proton builds installed by Kestrel |
| `~/.local/share/kestrel/backups/` | Save backups (configurable) |
| `~/.local/share/kestrel/logs/<id>.log` | Last launch log per game |

## Code map

```
src-tauri/src/
  scanner.rs    folder → game detection heuristics, GOG info, prefixes
  metadata.rs   Steam store search/details/art, ProtonDB, SteamGridDB
  runners.rs    Proton discovery, GitHub releases, download/verify/extract
  launcher.rs   command building (umu/proton/native/steam), wrappers, tracking
  saves.rs      Ludusavi manifest index, path resolution, backup/restore
  stats.rs      session aggregation (heatmap, streaks, ranges)
  gamepad.rs    gilrs → UI navigation events
  library.rs    scan → add → enrich pipeline, folder watcher
  steam.rs      VDF parser, Steam libraries and installed apps
  system.rs     environment checks with Arch fixes
src/
  lib/views/    Library, GameDetail (+tabs), Stats, Runners, Settings, BigPicture
  lib/nav.ts    spatial navigation shared by keyboard and controller
```

## Roadmap ideas
- Import playtime from Steam, Heroic and Lutris
- Steam shortcut export (play Kestrel games from Steam Deck's Game Mode)
- Epic/GOG account integration via legendary/gogdl
- Cloud sync of the stats database
- Flatpak (needs careful sandbox holes for Proton and game folders)
