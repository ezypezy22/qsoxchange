//! Handing files to another app: on Android, its share sheet (email, Drive, a browser to upload them from), through
//! the app's own SharePlugin (gen/android/.../SharePlugin.kt). A computer has folders for that instead.

use std::path::PathBuf;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Runtime};

#[cfg(target_os = "android")]
struct Share<R: Runtime>(tauri::plugin::PluginHandle<R>);

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("share")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                _app.manage(Share(_api.register_android_plugin("com.qsoxchange.app", "SharePlugin")?));
            }
            Ok(())
        })
        .build()
}

/// Offer `paths` to another app, with `title` as the subject (of an email, say).
pub fn share<R: Runtime>(app: &AppHandle<R>, paths: &[PathBuf], title: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        app.state::<Share<R>>()
            .0
            .run_mobile_plugin::<()>("share", serde_json::json!({ "paths": paths, "title": title }))
            .map_err(|e| format!("Couldn't share the files: {e}"))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, paths, title);
        Err("Sharing files is for a phone or tablet: here, use Log › Export.".into())
    }
}

/// A file name from a log's name: letters, digits and hyphens, the rest as underscores ("AU-1961, VKFF-0195
/// 2026-12-26" is "AU-1961_VKFF-0195_2026-12-26").
pub fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_').to_string();
    if out.is_empty() { "log".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::file_stem;

    #[test]
    fn a_log_name_makes_a_tidy_file_name() {
        assert_eq!(file_stem("AU-1961, VKFF-0195, AUS-2733 2026-12-26"), "AU-1961_VKFF-0195_AUS-2733_2026-12-26");
        assert_eq!(file_stem("VK2/HU-001 2026-12-26"), "VK2_HU-001_2026-12-26");
        assert_eq!(file_stem("  ??  "), "log");
    }
}
