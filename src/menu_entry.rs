//! The AppImage's own place in the app menu. A package puts the app there itself; an AppImage is
//! one file that nothing installs, so the app does it for this user when it starts: a menu entry
//! (xcp-manager.desktop) and its icon. Wayland desktops also take a window's icon from that entry,
//! by its name. Each start checks it: an AppImage that was moved, or a newer one, takes it over.
//! An entry the app didn't write is left as it is, and where a package is installed too, only the
//! package's stays.

use std::io;
use std::path::{Path, PathBuf};

/// The packages' entry has this name too, and it matches the window's app id (see main.rs).
const NAME: &str = "xcp-manager.desktop";
/// The packages' entry: ours is the same, but for the lines that say where the program is.
const TEMPLATE: &str = include_str!("../packaging/xcp-manager.desktop");
/// The line that says this app wrote the entry.
const OURS: &str = "X-xcp-manager-AppImage=true";
const ICON: &[u8] = include_bytes!("../packaging/xcp-manager.png");

/// Puts the AppImage this runs from in the user's app menu, or puts right the entry there. Does
/// nothing for a copy that isn't an AppImage.
pub fn keep() {
    let Some(appimage) = appimage() else { return };
    let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute());
    let Some(user) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|d| d.is_absolute()).or_else(|| home.map(|h| h.join(".local/share"))) else { return };
    let system: Vec<PathBuf> = match std::env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()) {
        Some(v) => std::env::split_paths(&v).collect(),
        None => vec!["/usr/local/share".into(), "/usr/share".into()],
    };
    match update(&appimage, &user, &system) {
        Ok(false) => {}
        // (KDE's list of the menu's entries, made again: it may not see a folder that's new)
        Ok(true) => {
            std::thread::spawn(|| std::process::Command::new("kbuildsycoca6").output());
        }
        Err(e) => eprintln!("The app menu entry couldn't be written: {}", e),
    }
}

/// The AppImage this program runs from. (A program started by another AppImage has that one's
/// APPIMAGE: only one that holds this program counts.)
fn appimage() -> Option<PathBuf> {
    let file = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file())?;
    let inside = PathBuf::from(std::env::var_os("APPDIR")?);
    std::env::current_exe().ok()?.starts_with(inside.canonicalize().ok()?).then_some(file)
}

/// The entry in `user`'s data folder made right for `appimage`; `system`: the folders packages put
/// theirs in. Whether anything changed.
fn update(appimage: &Path, user: &Path, system: &[PathBuf]) -> io::Result<bool> {
    let entry = user.join("applications").join(NAME);
    let icon = user.join("icons/hicolor/256x256/apps/xcp-manager.png");
    let there = std::fs::read_to_string(&entry).ok();
    let ours = there.as_ref().is_some_and(|t| t.lines().any(|l| l.trim() == OURS));
    // a package's entry: this one would be shown in its place
    if system.iter().any(|d| *d != user && d.join("applications").join(NAME).exists()) {
        if ours {
            std::fs::remove_file(&entry)?;
            let _ = std::fs::remove_file(&icon);
        }
        return Ok(ours);
    }
    // someone else's (install.sh's, or written by hand), or hidden in the desktop's menu editor
    let hidden = there.as_ref().is_some_and(|t| t.lines().any(|l| matches!(l.trim(), "NoDisplay=true" | "Hidden=true")));
    if entry.symlink_metadata().is_ok() && (!ours || hidden) {
        return Ok(false);
    }
    let Some(text) = entry_text(appimage, &icon) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{:?} can't be named in one", appimage)));
    };
    if there.as_deref() == Some(text.as_str()) && icon.is_file() {
        return Ok(false);
    }
    write(&icon, ICON)?;
    write(&entry, text.as_bytes())?;
    Ok(true)
}

/// Writes a file whole or not at all, its folder made first.
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("part");
    std::fs::write(&part, data)?;
    std::fs::rename(&part, path)
}

/// The packages' entry, for an AppImage: what it starts and its icon are said in full, and
/// TryExec hides it from the menu once the AppImage is deleted. None when a path can't be written
/// in one.
fn entry_text(appimage: &Path, icon: &Path) -> Option<String> {
    let mut out = String::new();
    for line in TEMPLATE.lines() {
        if line.starts_with("Exec=") {
            out.push_str(&format!("Exec={}\nTryExec={}\n", exec_value(appimage)?, value(appimage)?));
        } else if line.starts_with("Icon=") {
            out.push_str(&format!("Icon={}\n", value(icon)?));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(OURS);
    out.push('\n');
    Some(out)
}

/// A path as an entry's plain value.
fn value(path: &Path) -> Option<String> {
    let t = path.to_str()?;
    (!t.chars().any(char::is_control)).then(|| t.replace('\\', "\\\\"))
}

/// A path as the program in an Exec line: in quotes, what's special there escaped, then escaped
/// again as any value is; a % doubled.
fn exec_value(path: &Path) -> Option<String> {
    let t = path.to_str()?;
    if t.chars().any(char::is_control) {
        return None;
    }
    let mut out = String::from("\"");
    for c in t.chars() {
        match c {
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, with a user's data folder and a system's in it.
    fn folders(name: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("xcpm-menu-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        (d.join("user"), d.join("system"))
    }

    fn entry(data: &Path) -> PathBuf {
        data.join("applications").join(NAME)
    }

    fn put(data: &Path, text: &str) {
        std::fs::create_dir_all(data.join("applications")).unwrap();
        std::fs::write(entry(data), text).unwrap();
    }

    #[test]
    fn an_entry_follows_its_appimage() {
        let (user, system) = folders("follows");
        let dirs = [system.clone()];
        let run = |file: &str| update(Path::new(file), &user, &dirs).unwrap();
        assert!(run("/home/me/Apps/xcp-manager-0.1.0-x86_64.AppImage"));
        let text = std::fs::read_to_string(entry(&user)).unwrap();
        let icon = user.join("icons/hicolor/256x256/apps/xcp-manager.png");
        for line in ["Exec=\"/home/me/Apps/xcp-manager-0.1.0-x86_64.AppImage\"", "TryExec=/home/me/Apps/xcp-manager-0.1.0-x86_64.AppImage", &format!("Icon={}", icon.display()), "StartupWMClass=xcp-manager"] {
            assert!(text.lines().any(|l| l == line), "{} in {}", line, text);
        }
        assert_eq!(std::fs::read(&icon).unwrap(), ICON);
        // started again: nothing to do; moved, or a newer one: it starts that one
        assert!(!run("/home/me/Apps/xcp-manager-0.1.0-x86_64.AppImage"));
        assert!(run("/home/me/new/xcp-manager-0.2.0-x86_64.AppImage"));
        assert!(std::fs::read_to_string(entry(&user)).unwrap().contains("Exec=\"/home/me/new/xcp-manager-0.2.0-x86_64.AppImage\"\n"));
        let _ = std::fs::remove_dir_all(user.parent().unwrap());
    }

    #[test]
    fn a_package_s_entry_is_the_only_one() {
        let (user, system) = folders("package");
        let app = Path::new("/a/x.AppImage");
        assert!(update(app, &user, &[system.clone()]).unwrap());
        put(&system, TEMPLATE);
        assert!(update(app, &user, &[system.clone()]).unwrap());
        assert!(!entry(&user).exists() && !user.join("icons/hicolor/256x256/apps/xcp-manager.png").exists());
        assert!(!update(app, &user, &[system.clone()]).unwrap());
        let _ = std::fs::remove_dir_all(user.parent().unwrap());
    }

    #[test]
    fn someone_else_s_entry_and_a_hidden_one_stay() {
        let (user, system) = folders("others");
        let app = Path::new("/a/x.AppImage");
        for text in [TEMPLATE.to_string(), format!("{}{}\nNoDisplay=true\n", TEMPLATE, OURS)] {
            put(&user, &text);
            assert!(!update(app, &user, &[system.clone()]).unwrap());
            assert_eq!(std::fs::read_to_string(entry(&user)).unwrap(), text);
        }
        let _ = std::fs::remove_dir_all(user.parent().unwrap());
    }

    #[test]
    fn paths_in_an_entry() {
        assert_eq!(exec_value(Path::new("/a b/50% $x`\"\\.AppImage")).unwrap(), "\"/a b/50%% \\\\$x\\\\`\\\\\"\\\\\\\\.AppImage\"");
        assert_eq!(value(Path::new("/a b/c\\d")).unwrap(), "/a b/c\\\\d");
        assert!(exec_value(Path::new("/a\nb")).is_none());
    }
}
