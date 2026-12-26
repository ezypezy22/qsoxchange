//! Bringing the main window back when it's out of sight: minimised, hidden, or left on a screen that isn't there any
//! more (restored where it was on a second screen, or a Sidecar iPad, since unplugged). The main window has no frame of
//! its own (the page draws its title bar), and on macOS such a window can be hard to find again, so: the Dock icon brings
//! it back, the window popped out (the chat, say) has Show main window, and at start it's put back on a screen if it was
//! restored off every one.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

/// A rectangle on the desktop, in physical pixels: x, y, width, height.
pub type Rect = (i32, i32, u32, u32);

/// How much of the window's top edge (where its title bar is, to drag it by) must be on a screen to count as there.
const GRAB_W: i64 = 120;
const GRAB_H: i64 = 24;

/// Whether enough of the window's title bar is on one of the screens to see it and drag it.
pub fn on_screen(window: Rect, screens: &[Rect]) -> bool {
    let (x, y, w, _) = window;
    let (bar_l, bar_t, bar_r, bar_b) = (x as i64, y as i64, x as i64 + w as i64, y as i64 + GRAB_H);
    screens.iter().any(|&(sx, sy, sw, sh)| {
        let (l, t) = (bar_l.max(sx as i64), bar_t.max(sy as i64));
        let (r, b) = (bar_r.min(sx as i64 + sw as i64), bar_b.min(sy as i64 + sh as i64));
        r - l >= GRAB_W && b - t >= GRAB_H
    })
}

/// Where a window that's off every screen goes: near the top left of `screen`, and no bigger than it.
pub fn placed_on(window: Rect, screen: Rect) -> Rect {
    let (_, _, w, h) = window;
    let (sx, sy, sw, sh) = screen;
    let (w, h) = (w.min(sw.saturating_sub(40)).max(1), h.min(sh.saturating_sub(40)).max(1));
    (sx + 20, sy + 20, w, h)
}

/// Move `window` onto a screen if it's off every one; leave it where it is otherwise.
pub fn keep_on_screen<R: Runtime>(window: &WebviewWindow<R>) {
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else { return };
    let screens: Vec<Rect> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
        .collect();
    let here = (pos.x, pos.y, size.width, size.height);
    if screens.is_empty() || on_screen(here, &screens) {
        return;
    }
    let main = window
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
        .unwrap_or(screens[0]);
    let (x, y, w, h) = placed_on(here, main);
    if (w, h) != (size.width, size.height) {
        let _ = window.set_size(PhysicalSize::new(w, h));
    }
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Bring the main window back in front: out of the Dock, shown, on a screen, and focused.
pub fn bring_back<R: Runtime>(app: &AppHandle<R>) {
    if let Some(main) = app.get_webview_window("main") {
        #[cfg(desktop)]
        let _ = main.unminimize();
        let _ = main.show();
        keep_on_screen(&main);
        let _ = main.set_focus();
    }
}

/// From a window popped out (the chat, a panel, mission control): bring the main window back.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    bring_back(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Rect = (0, 0, 2880, 1800);
    const BESIDE: Rect = (2880, 0, 3840, 2160);

    #[test]
    fn a_window_on_a_screen_stays_where_it_is() {
        assert!(on_screen((100, 100, 1280, 820), &[LAPTOP]));
        // Mostly off to the right, but its title bar's left end still there to grab.
        assert!(on_screen((2600, 40, 1280, 820), &[LAPTOP]));
        // Across two screens.
        assert!(on_screen((2500, 100, 1280, 820), &[LAPTOP, BESIDE]));
    }

    #[test]
    fn a_window_left_on_a_screen_that_is_gone_is_off_screen() {
        // It was on the screen beside the laptop, now unplugged.
        assert!(!on_screen((3200, 100, 1280, 820), &[LAPTOP]));
        // Its title bar above the top of the screen, out of reach.
        assert!(!on_screen((100, -900, 1280, 820), &[LAPTOP]));
        // Only a sliver showing at the edge: not enough to grab.
        assert!(!on_screen((2850, 100, 1280, 820), &[LAPTOP]));
        assert!(on_screen((3200, 100, 1280, 820), &[LAPTOP, BESIDE]), "with it plugged in, it's there");
    }

    #[test]
    fn it_comes_back_near_the_top_left_and_no_bigger_than_the_screen() {
        assert_eq!(placed_on((3200, 100, 1280, 820), LAPTOP), (20, 20, 1280, 820));
        assert_eq!(placed_on((5000, 300, 3800, 2100), LAPTOP), (20, 20, 2840, 1760));
        assert_eq!(placed_on((-4000, 0, 1280, 820), (-1920, 0, 1920, 1080)), (-1900, 20, 1280, 820));
    }
}
