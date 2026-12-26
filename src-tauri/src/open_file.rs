//! Logs the system asks QSOXchange to open: a double-clicked `.qsox` file, or a
//! log dropped on the app's icon.
//!
//! macOS sends an "open these files" event, whether QSOXchange is starting or
//! already running. Windows and Linux start the app with the file as an
//! argument; when QSOXchange is already running, the single-instance plugin
//! hands the second launch's arguments to the running app instead.
//!
//! The path is held until the page asks for it, since a file opened at launch
//! arrives before the page is ready to listen.
//!
//! Android has neither: its handing over of a file isn't wired up yet.
#![cfg_attr(mobile, allow(dead_code))]

use crate::lock::LockExt;
use crate::commands::AppState;
use tauri::{AppHandle, Emitter, Manager};

/// Tells the page a log is waiting to be opened.
pub const EVENT: &str = "open-file";

/// The first argument that names a log file, if any.
pub fn log_path_in(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter().find(|a| {
        let a = a.to_ascii_lowercase();
        a.ends_with(".qsodb") || a.ends_with(".qsox") || a.ends_with(".ovkcl")
    })
}

/// Hold `path` for the page to open, tell it, and bring the window forward.
pub fn deliver(app: &AppHandle, path: String) {
    *app.state::<AppState>().pending_open.guard() = Some(path);
    let _ = app.emit(EVENT, ());
    focus(app);
}

pub fn focus(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(desktop)]
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_log_argument() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(log_path_in(args(&["--flag", "/logs/Field Day.qsox"])).as_deref(), Some("/logs/Field Day.qsox"));
        assert_eq!(log_path_in(args(&[r"C:\Logs\LOGBOOK.QSOX"])).as_deref(), Some(r"C:\Logs\LOGBOOK.QSOX"));
        assert_eq!(log_path_in(args(&["/logs/old.ovkcl"])).as_deref(), Some("/logs/old.ovkcl"));
        assert_eq!(log_path_in(args(&["/Users/me/Documents/QSOXchange/QSOXchange.qsodb"])).as_deref(), Some("/Users/me/Documents/QSOXchange/QSOXchange.qsodb"));
        assert_eq!(log_path_in(args(&["-psn_0_123", "notes.txt"])), None);
        assert_eq!(log_path_in(Vec::new()), None);
    }
}
