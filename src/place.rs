//! Where the window sits on the screens: remembered beside its size, and put back when the app
//! opens again (also when it restarts itself after an update), so it comes up on the monitor it
//! was closed on.
//!
//! Two helpers do it all: [`read`] says where the window is now and [`set`] opens it there.
//! Windows and X11 hand over the position with the window; a Wayland desktop doesn't let an app
//! read or place its own window, so on KDE (KWin) a short script, loaded into KWin for a moment
//! over D-Bus, does it. Other Wayland desktops (GNOME, say) keep choosing the place themselves.

use eframe::egui;

/// The window's top-left corner (its title bar's, counted in), in logical pixels: the desktop's
/// own numbers, so a monitor to the left of the main one has a negative x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub x: i32,
    pub y: i32,
}

impl Place {
    /// As saved in the settings: `x,y`.
    pub(crate) fn text(self) -> String {
        format!("{},{}", self.x, self.y)
    }

    /// What [`Place::text`] wrote; nothing for anything else, or for a place no screen could hold.
    pub(crate) fn parse(text: &str) -> Option<Place> {
        let (x, y) = text.trim().split_once(',')?;
        let (x, y) = (x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?);
        (x.abs() <= 100_000 && y.abs() <= 100_000).then_some(Place { x, y })
    }
}

/// A screen's (or all screens') area: left, top, width, height.
pub(crate) type Area = (i32, i32, i32, i32);

/// Whether a window of this size at this place has its title bar on one of these screens (so it
/// can be seen and grabbed). With no list of screens to check against, it's taken to be.
pub(crate) fn on_a_screen(place: Place, size: [f32; 2], screens: &[Area]) -> bool {
    if screens.is_empty() {
        return true;
    }
    let (x, y) = (place.x + (size[0] / 2.0) as i32, place.y + TITLE_BAR);
    screens.iter().any(|&(l, t, w, h)| x >= l && x < l + w && y >= t && y < t + h)
}

/// How far below the window's top edge the point is that has to be on a screen.
const TITLE_BAR: i32 = 16;

/// Where the window is, if it can be told. `asking` lets a Wayland desktop be asked (KDE: a round
/// trip of up to a second), for the times the app is closing or restarting; without it only what
/// the window reports by itself is read, which costs nothing and is there on Windows and X11.
pub(crate) fn read(ctx: &egui::Context, asking: bool) -> Option<Place> {
    // (egui's points are the window's logical pixels divided by the zoom)
    let zoom = ctx.zoom_factor();
    let own = ctx.input(|i| i.viewport().outer_rect).map(|r| Place { x: (r.min.x * zoom).round() as i32, y: (r.min.y * zoom).round() as i32 });
    #[cfg(target_os = "linux")]
    if own.is_none() && asking && kwin::wanted(&Env::now()) {
        return kwin::ask();
    }
    let _ = asking;
    own
}

/// The window's opening, put where it was (when that is still on a screen): on Windows and X11 the
/// window opens there; on KDE's Wayland a script moves it as soon as it is on screen. A place
/// that's gone (its monitor unplugged) or none at all leaves it to the desktop.
pub(crate) fn set(viewport: egui::ViewportBuilder, saved: Option<Place>, size: [f32; 2]) -> egui::ViewportBuilder {
    let Some(place) = saved else { return viewport };
    #[cfg(target_os = "linux")]
    if kwin::wanted(&Env::now()) {
        // (the script checks the screens itself)
        kwin::put(place);
        return viewport;
    }
    #[cfg(target_os = "linux")]
    if Env::now().wayland {
        return viewport;
    }
    if !on_a_screen(place, size, &screens()) {
        return viewport;
    }
    viewport.with_position(egui::pos2(place.x as f32, place.y as f32))
}

/// The screens' whole area, where the system can tell. (Windows only; X11 desktops keep a window
/// that opens off the screens on one.)
fn screens() -> Vec<Area> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
        // SAFETY: plain system calls with no pointers
        let area = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
        if area.2 > 0 && area.3 > 0 {
            return vec![area];
        }
    }
    vec![]
}

/// What the session says about itself.
#[cfg(any(test, target_os = "linux"))]
#[derive(Clone, Debug, Default)]
struct Env {
    /// Wayland is what the window uses.
    wayland: bool,
    /// The desktop is KDE's.
    kde: bool,
}

#[cfg(any(test, target_os = "linux"))]
impl Env {
    #[cfg(target_os = "linux")]
    fn now() -> Env {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        Env::from(&var("WAYLAND_DISPLAY"), &var("XDG_CURRENT_DESKTOP"), &var("WINIT_UNIX_BACKEND"))
    }

    fn from(wayland_display: &str, desktop: &str, backend: &str) -> Env {
        Env { wayland: !wayland_display.is_empty() && backend != "x11", kde: desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE")) }
    }
}

#[cfg(target_os = "linux")]
mod kwin {
    use super::{Env, Place};
    use std::sync::{mpsc, Mutex};
    use std::time::Duration;

    /// KDE's compositor has to be the one to ask: a Wayland window on KDE.
    pub(super) fn wanted(env: &Env) -> bool {
        env.wayland && env.kde
    }

    /// Moves this app's window to `place`, if a screen is there, when it shows up (a worker does
    /// it, so the window opens meanwhile).
    pub(super) fn put(place: Place) {
        std::thread::spawn(move || {
            let _ = run(&put_script(std::process::id(), place, &bus_name()), Duration::from_secs(10));
        });
    }

    /// Asks KWin where this app's window is.
    pub(super) fn ask() -> Option<Place> {
        run(&ask_script(std::process::id(), &bus_name()), Duration::from_millis(1500))
    }

    fn bus_name() -> String {
        format!("org.xcpmanager.Place.p{}", std::process::id())
    }

    /// The script reports to this.
    struct Report(Mutex<mpsc::Sender<String>>);

    #[zbus::interface(name = "org.xcpmanager.Place")]
    impl Report {
        fn report(&self, place: String) {
            let _ = self.0.lock().map(|tx| tx.send(place));
        }
    }

    /// Loads `script` into KWin, runs it, waits up to `wait` for its report, and takes it out
    /// again: nothing stays in KWin, and the script's file is gone.
    fn run(script: &str, wait: Duration) -> Option<Place> {
        let (tx, rx) = mpsc::channel();
        let name = bus_name();
        let conn = zbus::blocking::connection::Builder::session().ok()?.name(name.as_str()).ok()?.serve_at("/", Report(Mutex::new(tx))).ok()?.build().ok()?;
        let dir = private_dir()?;
        let file = dir.join(format!("place-{}.js", std::process::id()));
        std::fs::write(&file, script).ok()?;
        let plugin = format!("xcp-manager-place-{}", std::process::id());
        let scripting = zbus::blocking::Proxy::new(&conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting").ok();
        let placed = scripting.as_ref().and_then(|s| {
            let id: i32 = s.call("loadScript", &(file.to_string_lossy().as_ref(), plugin.as_str())).ok()?;
            let one = zbus::blocking::Proxy::new(&conn, "org.kde.KWin", format!("/Scripting/Script{}", id), "org.kde.kwin.Script").ok()?;
            one.call_method("run", &()).ok()?;
            rx.recv_timeout(wait).ok()
        });
        if let Some(s) = &scripting {
            let _ = s.call_method("unloadScript", &(plugin.as_str(),));
        }
        let _ = std::fs::remove_file(&file);
        Place::parse(&placed?)
    }

    /// A folder only this user can open, for the script's file.
    fn private_dir() -> Option<std::path::PathBuf> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).filter(|p| p.is_dir())?;
        let dir = base.join("xcp-manager");
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).ok()?;
        Some(dir)
    }

    /// Moves the window of process `pid` to `place` once (when a screen holds its title bar), then
    /// says where it is.
    pub(super) fn put_script(pid: u32, place: Place, bus: &str) -> String {
        format!(
            r#"(function () {{
    var pid = {pid}, wantX = {x}, wantY = {y}, done = false;
    function onScreen(w) {{
        var cx = wantX + w.frameGeometry.width / 2, cy = wantY + {bar};
        return workspace.screens.some(function (s) {{
            var g = s.geometry;
            return cx >= g.x && cx < g.x + g.width && cy >= g.y && cy < g.y + g.height;
        }});
    }}
    function tell(w) {{
        var g = w.frameGeometry;
        callDBus("{bus}", "/", "org.xcpmanager.Place", "Report", Math.round(g.x) + "," + Math.round(g.y));
    }}
    function place(w) {{
        if (done || w.pid !== pid || !w.normalWindow) return;
        done = true;
        if (onScreen(w)) {{
            var g = w.frameGeometry;
            w.frameGeometry = {{ x: wantX, y: wantY, width: g.width, height: g.height }};
        }}
        tell(w);
    }}
    workspace.windowList().forEach(place);
    workspace.windowAdded.connect(place);
}})();
"#,
            x = place.x,
            y = place.y,
            bar = super::TITLE_BAR,
        )
    }

    /// Says where the window of process `pid` is.
    pub(super) fn ask_script(pid: u32, bus: &str) -> String {
        format!(
            r#"(function () {{
    workspace.windowList().forEach(function (w) {{
        if (w.pid !== {pid} || !w.normalWindow) return;
        var g = w.frameGeometry;
        callDBus("{bus}", "/", "org.xcpmanager.Place", "Report", Math.round(g.x) + "," + Math.round(g.y));
    }});
}})();
"#
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_scripts_name_the_window_and_the_place_asked_for() {
            let s = put_script(4242, Place { x: -1920, y: 30 }, "org.xcpmanager.Place.p4242");
            assert!(s.contains("pid = 4242") && s.contains("wantX = -1920") && s.contains("wantY = 30"));
            assert!(s.contains("\"org.xcpmanager.Place.p4242\""));
            let a = ask_script(4242, "org.xcpmanager.Place.p4242");
            assert!(a.contains("w.pid !== 4242"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_saved_and_read_back() {
        for p in [Place { x: 0, y: 0 }, Place { x: -1920, y: 24 }, Place { x: 2560, y: -30 }] {
            assert_eq!(Place::parse(&p.text()), Some(p));
        }
        assert_eq!(Place::parse(" 10 , 20 "), Some(Place { x: 10, y: 20 }));
    }

    #[test]
    fn nonsense_is_no_place() {
        for t in ["", "10", "a,b", "1,2,3", "1.5,2", "99999999,0", "0,-99999999"] {
            assert_eq!(Place::parse(t), None, "{t:?}");
        }
    }

    #[test]
    fn a_place_off_every_screen_is_not_used() {
        // two monitors side by side, the second one to the left of the main one
        let screens = [(-1920, 0, 1920, 1080), (0, 0, 2560, 1440)];
        let size = [1180.0, 740.0];
        assert!(on_a_screen(Place { x: -1900, y: 50 }, size, &screens));
        assert!(on_a_screen(Place { x: 100, y: 100 }, size, &screens));
        // the left monitor is unplugged: its place is off the screens
        assert!(!on_a_screen(Place { x: -1900, y: 50 }, size, &screens[1..]));
        // below the bottom edge, far to the right, negative above
        assert!(!on_a_screen(Place { x: 100, y: 5000 }, size, &screens));
        assert!(!on_a_screen(Place { x: 9000, y: 0 }, size, &screens));
        assert!(!on_a_screen(Place { x: 0, y: -400 }, size, &screens));
        // where no screens can be listed, the place is kept
        assert!(on_a_screen(Place { x: 9000, y: 0 }, size, &[]));
    }

    #[test]
    fn only_kdes_wayland_is_asked_through_kwin() {
        let e = Env::from("wayland-0", "KDE", "");
        assert!(e.wayland && e.kde);
        assert!(Env::from("wayland-0", "ubuntu:GNOME", "").kde == false);
        assert!(Env::from("", "KDE", "").wayland == false);
        // a copy forced onto X11 is an X11 window, whatever the session
        assert!(Env::from("wayland-0", "KDE", "x11").wayland == false);
        assert!(Env::from("wayland-0", "plasma:KDE", "").kde);
    }
}
