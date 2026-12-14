//! Environment checks with Arch-specific fix hints.
use std::path::Path;

use serde::Serialize;

use crate::paths::which;

#[derive(Serialize)]
pub struct Check { pub id: &'static str, pub label: &'static str, pub ok: bool, pub detail: String, pub fix: &'static str, pub required: bool }

fn glob_any(dir: &str, pred: impl Fn(&str) -> bool) -> Vec<String> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| pred(n)).collect()).unwrap_or_default()
}

pub fn checks() -> Vec<Check> {
    let mut out = Vec::new();
    let bin = |b: &str| which(b).map(|p| p.to_string_lossy().to_string());

    let icds: Vec<String> = ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"].iter().flat_map(|d| glob_any(d, |n| n.ends_with(".json"))).collect();
    out.push(Check { id: "vulkan", label: "Vulkan driver", ok: !icds.is_empty(), detail: if icds.is_empty() { "No Vulkan ICD found".into() } else { icds.join(", ") },
        fix: "AMD/Intel: sudo pacman -S vulkan-radeon lib32-vulkan-radeon (or vulkan-intel lib32-vulkan-intel). NVIDIA: sudo pacman -S nvidia-utils lib32-nvidia-utils", required: true });
    let lib32 = Path::new("/usr/lib32/libvulkan.so.1").exists();
    out.push(Check { id: "vulkan32", label: "32-bit Vulkan loader", ok: lib32, detail: if lib32 { "Installed".into() } else { "Missing — many older games are 32-bit".into() },
        fix: "Enable [multilib] in /etc/pacman.conf, then: sudo pacman -S lib32-vulkan-icd-loader", required: true });
    let umu = bin("umu-run");
    out.push(Check { id: "umu", label: "umu-launcher", ok: umu.is_some(), detail: umu.clone().unwrap_or("Not installed — Kestrel will call Proton directly".into()),
        fix: "sudo pacman -S umu-launcher  (runs Proton inside the Steam Runtime and applies protonfixes)", required: false });
    let wine = bin("wine");
    out.push(Check { id: "wine", label: "System Wine", ok: wine.is_some(), detail: wine.unwrap_or("Not installed. Optional: Proton is used by default".into()), fix: "sudo pacman -S wine wine-mono wine-gecko", required: false });
    let gm = bin("gamemoderun");
    out.push(Check { id: "gamemode", label: "GameMode", ok: gm.is_some(), detail: gm.unwrap_or("Not installed".into()), fix: "sudo pacman -S gamemode lib32-gamemode", required: false });
    let mh = bin("mangohud");
    out.push(Check { id: "mangohud", label: "MangoHud", ok: mh.is_some(), detail: mh.unwrap_or("Not installed".into()), fix: "sudo pacman -S mangohud lib32-mangohud", required: false });
    let gs = bin("gamescope");
    out.push(Check { id: "gamescope", label: "Gamescope", ok: gs.is_some(), detail: gs.unwrap_or("Not installed".into()), fix: "sudo pacman -S gamescope", required: false });
    let wt = bin("winetricks");
    out.push(Check { id: "winetricks", label: "Winetricks", ok: wt.is_some(), detail: wt.unwrap_or("Not installed".into()), fix: "sudo pacman -S winetricks", required: false });
    let st = crate::paths::steam_root();
    out.push(Check { id: "steam", label: "Steam", ok: st.is_some(), detail: st.map(|p| p.to_string_lossy().to_string()).unwrap_or("Not found — only needed for Steam games and Steam's Proton".into()), fix: "sudo pacman -S steam", required: false });
    let nt = Path::new("/dev/ntsync").exists();
    out.push(Check { id: "ntsync", label: "NTSync", ok: nt, detail: if nt { "/dev/ntsync available".into() } else { "Not available (kernel 6.14+ with the ntsync module)".into() }, fix: "echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf && sudo modprobe ntsync", required: false });
    let mmc: u64 = std::fs::read_to_string("/proc/sys/vm/max_map_count").ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    out.push(Check { id: "max_map_count", label: "vm.max_map_count", ok: mmc >= 1_048_576, detail: mmc.to_string(), fix: "echo 'vm.max_map_count = 1048576' | sudo tee /etc/sysctl.d/80-gamecompat.conf && sudo sysctl --system", required: false });
    let mut rl = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut rl); }
    out.push(Check { id: "nofile", label: "File limit (esync)", ok: rl.rlim_max >= 524_288, detail: format!("hard limit {}", rl.rlim_max), fix: "Arch's systemd default is fine; otherwise set DefaultLimitNOFILE=1048576 in /etc/systemd/system.conf", required: false });
    out
}
