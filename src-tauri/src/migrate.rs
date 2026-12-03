//! Bring an OpenVKCL user's settings across the first time QSOXchange runs.
//!
//! QSOXchange keeps its settings in its own folder, beside OpenVKCL's (both are
//! in the system's app-config folder, named after each app's identifier). When
//! QSOXchange's folder has no settings yet, copy OpenVKCL's: the settings, the
//! country file, MASTER.SCP, voice keyer recordings and any custom contests.
//! OpenVKCL's folder is left as it was.

use std::path::Path;

/// OpenVKCL's identifier, which names its settings folder.
const OPENVKCL_ID: &str = "nz.zl.openvkcl";
const FILES: &[&str] = &["settings.json", "cty.csv", "MASTER.SCP"];
const FOLDERS: &[&str] = &["voice", "contests"];

/// Copy OpenVKCL's settings into `config_dir` if QSOXchange has none yet.
/// Returns whether anything was copied.
pub fn from_openvkcl(config_dir: &Path) -> bool {
    let Some(old) = config_dir.parent().map(|p| p.join(OPENVKCL_ID)) else {
        return false;
    };
    if config_dir.join("settings.json").exists() || !old.join("settings.json").is_file() {
        return false;
    }
    if std::fs::create_dir_all(config_dir).is_err() {
        return false;
    }
    let mut copied = false;
    for f in FILES {
        if old.join(f).is_file() && std::fs::copy(old.join(f), config_dir.join(f)).is_ok() {
            copied = true;
        }
    }
    for d in FOLDERS {
        copied |= copy_dir(&old.join(d), &config_dir.join(d));
    }
    // New to QSOXchange, so the setup guide opens, filled in from OpenVKCL's settings
    // (which, saved before the guide existed, would otherwise count as set up).
    let settings = config_dir.join("settings.json");
    if let Ok(text) = std::fs::read_to_string(&settings)
        && let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&text)
        && let Some(map) = json.as_object_mut()
    {
        map.insert("welcome_done".into(), serde_json::Value::Bool(false));
        if let Ok(text) = serde_json::to_string_pretty(&json) {
            let _ = std::fs::write(&settings, text);
        }
    }
    copied
}

fn copy_dir(from: &Path, to: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(from) else {
        return false;
    };
    if std::fs::create_dir_all(to).is_err() {
        return false;
    }
    let mut copied = false;
    for entry in entries.flatten() {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        copied |= if path.is_dir() {
            copy_dir(&path, &dest)
        } else {
            std::fs::copy(&path, &dest).is_ok()
        };
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_once_and_leaves_openvkcl_alone() {
        let base = std::env::temp_dir().join(format!("qsoxchange-migrate-{}", std::process::id()));
        let old = base.join(OPENVKCL_ID);
        let new = base.join("com.qsoxchange.app");
        std::fs::create_dir_all(old.join("voice")).unwrap();
        std::fs::write(old.join("settings.json"), "{\"last_log\":\"/logs/a.ovkcl\"}").unwrap();
        std::fs::write(old.join("cty.csv"), "JA,Japan").unwrap();
        std::fs::write(old.join("voice").join("run-F1.wav"), "RIFF").unwrap();

        assert!(from_openvkcl(&new));
        // OpenVKCL's settings, marked for the setup guide: new to QSOXchange.
        let copied = crate::settings::Settings::load(&new.join("settings.json"));
        assert_eq!(copied.last_log.as_deref(), Some("/logs/a.ovkcl"));
        assert!(!copied.welcome_done);
        assert!(new.join("cty.csv").is_file());
        assert!(new.join("voice").join("run-F1.wav").is_file());
        assert!(!new.join("MASTER.SCP").exists());
        // OpenVKCL's own settings are still there.
        assert!(old.join("settings.json").is_file());

        // Once QSOXchange has settings, nothing is copied over them.
        std::fs::write(new.join("settings.json"), "{}").unwrap();
        assert!(!from_openvkcl(&new));
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "{}");
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn nothing_to_copy_without_openvkcl() {
        let base = std::env::temp_dir().join(format!("qsoxchange-migrate-none-{}", std::process::id()));
        assert!(!from_openvkcl(&base.join("com.qsoxchange.app")));
    }
}
