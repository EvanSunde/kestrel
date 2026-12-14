//! Per-launch Wine load order for locally installed Online-Fix files.
const KEY: &str = "WINEDLLOVERRIDES";
const MODULES: &[&str] = &[
    "OnlineFix64", "OnlineFix32", "SteamOverlay64", "SteamOverlay",
    "steam_api64", "steam_api", "winmm", "dinput8",
];

pub fn apply(env: &mut Vec<(String, String)>) {
    if let Some((_, value)) = env.iter_mut().rev().find(|(key, _)| key == KEY) {
        *value = merged(value);
    } else {
        let inherited = std::env::var(KEY).unwrap_or_default();
        env.push((KEY.into(), merged(&inherited)));
    }
}

fn merged(existing: &str) -> String {
    // Keep explicit user choices, including grouped names and disabled modules.
    let mut result = existing.to_owned();
    for module in MODULES {
        let configured = existing.split(';').filter_map(|rule| rule.split_once('='))
            .flat_map(|(names, _)| names.split(','))
            .any(|name| {
                let name = name.trim().trim_start_matches('*').to_ascii_lowercase();
                name.strip_suffix(".dll").unwrap_or(&name).eq_ignore_ascii_case(module)
            });
        if !configured {
            if !result.is_empty() && !result.ends_with(';') {
                result.push(';');
            }
            result.push_str(module);
            result.push_str("=n,b");
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_has_native_preference_and_builtin_fallback() {
        let value = merged("");
        for name in ["OnlineFix64", "OnlineFix32", "steam_api64", "steam_api", "winmm"] {
            assert!(value.split(';').any(|rule| rule == format!("{name}=n,b")));
        }
        assert_eq!(merged(&value), value);
    }

    #[test]
    fn manual_rules_take_priority() {
        let custom = "foo=n;WINMM, dinput8.dll=b;*Steam_API64=;";
        let mut env = vec![("OTHER".into(), "keep".into()), (KEY.into(), custom.into())];
        apply(&mut env);
        assert_eq!(env.len(), 2);
        assert_eq!(env[0].1, "keep");
        let added = env[1].1.strip_prefix(custom).unwrap();
        assert!(!added.contains("winmm="));
        assert!(!added.contains("dinput8="));
        assert!(!added.contains("steam_api64="));
        assert!(added.contains("OnlineFix64=n,b"));
    }
}
