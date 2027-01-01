//! Open in: a VM's SSH session in another program (Termius, PuTTY, a terminal, …), from the
//! Terminal tab. The program is given the address, the port and the username, and never the
//! password: it asks for that itself. What's typed in goes to the program as separate arguments
//! (never through a shell), after being checked: an address or a username that starts with a dash
//! or holds a character that can't be in one is refused.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The port the terminal logs in on.
pub const PORT: u16 = 22;

/// How a program is started with a login.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// `program PREFIX… ssh ssh://user@host:port`: a terminal that runs what it's given.
    Args(&'static [&'static str]),
    /// `program PREFIX… "ssh ssh://user@host:port"`: one argument, the command as text (Tilix,
    /// MobaXterm: they read it themselves, so what it holds was checked).
    Text(&'static [&'static str]),
    /// `program -ssh -P port -l user host`: PuTTY and the programs made from it.
    Putty,
    /// `program ssh://user@host:port`: Termius takes the login as a link.
    Link,
    /// `ssh ssh://user@host:port` in a console window of its own (Windows).
    #[cfg_attr(not(windows), allow(dead_code))]
    Console,
}

/// A program that can be opened, and where to look for it.
struct Program {
    name: &'static str,
    way: Way,
    /// Names looked for in the folders of the PATH.
    names: &'static [&'static str],
    /// Other places: a folder variable of the environment (or "" for none) and the path in it.
    places: &'static [(&'static str, &'static str)],
}

const fn p(name: &'static str, way: Way, names: &'static [&'static str], places: &'static [(&'static str, &'static str)]) -> Program {
    Program { name, way, names, places }
}

#[cfg(not(windows))]
static PROGRAMS: &[Program] = &[
    p("Termius", Way::Link, &["termius-app", "termius"], &[("", "/opt/Termius/termius-app"), ("", "/snap/bin/termius-app")]),
    p("Termius (Flatpak)", Way::Link, &[], &[("", "/var/lib/flatpak/exports/bin/com.termius.Termius"), ("HOME", ".local/share/flatpak/exports/bin/com.termius.Termius")]),
    p("PuTTY", Way::Putty, &["putty"], &[]),
    p("Konsole", Way::Args(&["-e"]), &["konsole"], &[]),
    p("GNOME Terminal", Way::Args(&["--"]), &["gnome-terminal"], &[]),
    p("Ptyxis", Way::Args(&["--"]), &["ptyxis"], &[]),
    p("kitty", Way::Args(&[]), &["kitty"], &[]),
    p("Alacritty", Way::Args(&["-e"]), &["alacritty"], &[]),
    p("WezTerm", Way::Args(&["start", "--"]), &["wezterm"], &[]),
    p("Tilix", Way::Text(&["-e"]), &["tilix"], &[]),
    p("Xfce Terminal", Way::Args(&["-x"]), &["xfce4-terminal"], &[]),
    p("foot", Way::Args(&[]), &["foot"], &[]),
    p("xterm", Way::Args(&["-e"]), &["xterm"], &[]),
];

#[cfg(windows)]
static PROGRAMS: &[Program] = &[
    p("Termius", Way::Link, &["termius.exe"], &[("LOCALAPPDATA", r"Programs\Termius\Termius.exe")]),
    p("PuTTY", Way::Putty, &["putty.exe"], &[("ProgramFiles", r"PuTTY\putty.exe"), ("ProgramFiles(x86)", r"PuTTY\putty.exe")]),
    p("KiTTY", Way::Putty, &["kitty.exe"], &[("ProgramFiles", r"KiTTY\kitty.exe"), ("ProgramFiles(x86)", r"KiTTY\kitty.exe")]),
    p("MobaXterm", Way::Text(&["-newtab"]), &["MobaXterm.exe"], &[("ProgramFiles", r"Mobatek\MobaXterm\MobaXterm.exe"), ("ProgramFiles(x86)", r"Mobatek\MobaXterm\MobaXterm.exe")]),
    p("Tabby", Way::Args(&["run"]), &["tabby.exe"], &[("LOCALAPPDATA", r"Programs\Tabby\Tabby.exe")]),
    p("WezTerm", Way::Args(&["start", "--"]), &["wezterm.exe"], &[("ProgramFiles", r"WezTerm\wezterm.exe")]),
    p("Windows Terminal", Way::Args(&[]), &["wt.exe"], &[("LOCALAPPDATA", r"Microsoft\WindowsApps\wt.exe")]),
    p("Command Prompt window", Way::Console, &["ssh.exe"], &[]),
];

/// A program found on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: &'static str,
    exe: PathBuf,
    way: Way,
}

/// The programs to look for: what the list would hold on a computer that has them all.
pub fn names() -> Vec<&'static str> {
    PROGRAMS.iter().map(|p| p.name).collect()
}

/// The programs found on this computer (looked for again at most every few seconds).
pub fn found() -> Vec<Found> {
    static LAST: Mutex<Option<(Instant, Vec<Found>)>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return look() };
    if let Some((at, list)) = last.as_ref() {
        if at.elapsed() < Duration::from_secs(5) {
            return list.clone();
        }
    }
    let list = look();
    *last = Some((Instant::now(), list.clone()));
    list
}

fn look() -> Vec<Found> {
    PROGRAMS
        .iter()
        .filter_map(|p| {
            let exe = p
                .names
                .iter()
                .find_map(|n| crate::ssh::on_path(n))
                .or_else(|| p.places.iter().filter_map(|(var, rel)| place(var, rel)).find(|f| f.is_file()))?;
            Some(Found { name: p.name, exe, way: p.way })
        })
        .collect()
}

/// `rel` in the folder the environment variable `var` names (a path as it is when `var` is empty).
fn place(var: &str, rel: &str) -> Option<PathBuf> {
    if var.is_empty() {
        Some(PathBuf::from(rel))
    } else {
        std::env::var_os(var).map(|d| Path::new(&d).join(rel))
    }
}

/// Why `host` (the address typed in) can't be given to a program, if it can't.
pub fn check_host(host: &str) -> Result<(), String> {
    let ok = !host.is_empty()
        && host.len() <= 253
        && !host.starts_with(['-', '.'])
        && if host.contains(':') { host.parse::<std::net::Ipv6Addr>().is_ok() } else { host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') };
    if ok {
        Ok(())
    } else {
        Err("The address can hold only letters, digits, dots, dashes and underscores (or be an IPv6 address), and can't start with a dash.".into())
    }
}

/// Why `user` (the username typed in) can't be given to a program, if it can't.
pub fn check_user(user: &str) -> Result<(), String> {
    if !user.is_empty() && user.len() <= 64 && !user.starts_with('-') && user.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-') {
        Ok(())
    } else {
        Err("The username can hold only letters, digits, dots, dashes and underscores, and can't start with a dash.".into())
    }
}

/// `ssh://user@host:port`: a login as a link, which ssh itself takes in place of its address,
/// and Termius as a link to open. An IPv6 address goes in brackets.
fn destination(host: &str, port: u16, user: &str) -> String {
    if host.contains(':') {
        format!("ssh://{}@[{}]:{}", user, host, port)
    } else {
        format!("ssh://{}@{}:{}", user, host, port)
    }
}

/// The arguments that start `way` with a login, checked first.
fn arguments(way: Way, host: &str, port: u16, user: &str) -> Result<Vec<String>, String> {
    check_host(host)?;
    check_user(user)?;
    let to = destination(host, port, user);
    let with = |prefix: &[&str], last: Vec<String>| prefix.iter().map(|a| a.to_string()).chain(last).collect::<Vec<_>>();
    Ok(match way {
        Way::Args(prefix) => with(prefix, vec!["ssh".into(), to]),
        Way::Text(prefix) => with(prefix, vec![format!("ssh {}", to)]),
        Way::Putty => vec!["-ssh".into(), "-P".into(), port.to_string(), "-l".into(), user.into(), host.into()],
        Way::Link => vec![to],
        Way::Console => vec![to],
    })
}

/// Starts `program` with the login and leaves it running on its own. Its password question is its own.
pub fn open(program: &Found, host: &str, user: &str) -> Result<(), String> {
    let args = arguments(program.way, host, PORT, user)?;
    if program.way == Way::Link {
        return open_termius(program, args);
    }
    launch(program, args)
}

/// Starts the program with `args`, on its own: no input or output, none of an AppImage's variables,
/// and waited for where it ends, so it doesn't stay a zombie.
fn launch(program: &Found, args: Vec<String>) -> Result<(), String> {
    let mut c = Command::new(&program.exe);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // (an AppImage's own variables aren't for the programs it starts)
    for v in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        c.env_remove(v);
    }
    #[cfg(windows)]
    if program.way == Way::Console {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
    }
    let mut child = c.spawn().map_err(|e| format!("{} couldn't be started: {}", program.name, e))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// How far Termius has got.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Termius {
    /// Not running.
    Closed,
    /// Running, its window not up yet.
    Starting,
    /// Running, with its window.
    Ready,
}

/// How long Termius is waited for, at most, and how long it is given after it looks ready.
const TERMIUS_WAIT: Duration = Duration::from_secs(40);
const TERMIUS_SETTLE: Duration = Duration::from_secs(3);

/// Termius takes a login (its link) only from a copy that is already running: a copy started with
/// the link ignores it (its own code reads the link at a start only on macOS). So when it is closed
/// it is started alone, waited for, and then given the link; when it is open, the link goes at once.
fn open_termius(program: &Found, args: Vec<String>) -> Result<(), String> {
    static WAITING: AtomicBool = AtomicBool::new(false);
    // (where it can't be seen, or it is up: the link goes at once)
    let Some(state) = termius_state().filter(|s| *s != Termius::Ready) else { return launch(program, args) };
    if WAITING.swap(true, Ordering::SeqCst) {
        return Err("Termius is still starting. Wait a moment, then pick it again.".into());
    }
    if state == Termius::Closed {
        if let Err(e) = launch(program, Vec::new()) {
            WAITING.store(false, Ordering::SeqCst);
            return Err(e);
        }
    }
    // (waited for off the window's thread: the app goes on, and the login is sent once)
    let program = program.clone();
    std::thread::spawn(move || {
        let began = Instant::now();
        while began.elapsed() < TERMIUS_WAIT && termius_state() != Some(Termius::Ready) {
            std::thread::sleep(Duration::from_millis(250));
        }
        std::thread::sleep(TERMIUS_SETTLE);
        let _ = launch(&program, args);
        WAITING.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// How far Termius has got; None where that can't be seen (the link then goes at once).
#[cfg(target_os = "linux")]
fn termius_state() -> Option<Termius> {
    let lines: Vec<Vec<u8>> = std::fs::read_dir("/proc").ok()?.flatten().filter_map(|e| std::fs::read(e.path().join("cmdline")).ok()).collect();
    Some(termius_state_of(&lines))
}

/// How far Termius has got, from the command lines of the processes (as /proc gives them). Its main
/// process has its arguments apart (ending in NULs); its helpers (zygote, gpu, network, one per
/// window) have the whole line rewritten as one text with spaces, so both are read as words.
#[cfg(any(target_os = "linux", test))]
fn termius_state_of(cmdlines: &[Vec<u8>]) -> Termius {
    let (mut main, mut window) = (false, false);
    for raw in cmdlines {
        let text = String::from_utf8_lossy(raw).replace('\0', " ");
        let mut words = text.split_whitespace();
        if words.next().and_then(|w| Path::new(w).file_name()).map_or(true, |n| n != "termius-app") {
            continue;
        }
        // (a helper's line has --type=...; the one for a page is its window)
        match words.find(|w| w.starts_with("--type=")) {
            None => main = true,
            Some("--type=renderer") => window = true,
            Some(_) => {}
        }
    }
    if window {
        Termius::Ready
    } else if main {
        Termius::Starting
    } else {
        Termius::Closed
    }
}

/// On Windows: the processes called Termius.exe. Its main process, its helpers and a window make
/// four or more; fewer means it is still starting.
#[cfg(windows)]
fn termius_state() -> Option<Termius> {
    use std::os::windows::process::CommandExt;
    let out = Command::new("tasklist").args(["/NH", "/FI", "IMAGENAME eq Termius.exe"]).creation_flags(0x0800_0000).output().ok()?;
    let n = String::from_utf8_lossy(&out.stdout).matches("Termius.exe").count();
    Some(match n {
        0 => Termius::Closed,
        1..=3 => Termius::Starting,
        _ => Termius::Ready,
    })
}

#[cfg(not(any(target_os = "linux", windows)))]
fn termius_state() -> Option<Termius> {
    None
}

/// What the Open in button says while it can't be used, if it can't: the login isn't filled in,
/// View only is on, or there's no program.
pub fn why_not(host: &str, user: &str, any: bool) -> Option<String> {
    if crate::conn::view_only() {
        Some("View only is on, so the terminal is closed. You can turn it off in Settings.".into())
    } else if host.trim().is_empty() || user.trim().is_empty() {
        Some("Fill in the address and the username first.".into())
    } else if let Err(e) = check_host(host.trim()).and_then(|_| check_user(user.trim())) {
        Some(e)
    } else if !any {
        Some(format!("No other SSH program was found on this computer. Looked for: {}.", names().join(", ")))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(way: Way) -> Vec<String> {
        arguments(way, "10.0.0.5", 22, "root").unwrap()
    }

    #[test]
    fn each_way_gives_the_program_the_login_as_separate_arguments() {
        assert_eq!(args(Way::Args(&["-e"])), ["-e", "ssh", "ssh://root@10.0.0.5:22"]);
        assert_eq!(args(Way::Args(&[])), ["ssh", "ssh://root@10.0.0.5:22"]);
        assert_eq!(args(Way::Args(&["start", "--"])), ["start", "--", "ssh", "ssh://root@10.0.0.5:22"]);
        assert_eq!(args(Way::Text(&["-e"])), ["-e", "ssh ssh://root@10.0.0.5:22"]);
        assert_eq!(args(Way::Putty), ["-ssh", "-P", "22", "-l", "root", "10.0.0.5"]);
        assert_eq!(args(Way::Link), ["ssh://root@10.0.0.5:22"]);
        assert_eq!(args(Way::Console), ["ssh://root@10.0.0.5:22"]);
        // (an IPv6 address goes in brackets in a link)
        assert_eq!(arguments(Way::Link, "fe80::1", 22, "root").unwrap(), ["ssh://root@[fe80::1]:22"]);
        // (and no password is anywhere in them)
        assert!(PROGRAMS.iter().all(|p| !arguments(p.way, "h", 22, "u").unwrap().iter().any(|a| a.contains("pass") || a == "-pw")));
    }

    #[test]
    fn an_address_or_username_that_could_be_taken_for_an_option_or_a_command_is_refused() {
        for host in ["", "-oProxyCommand=x", "-p", ".x", "a b", "a;b", "a$(b)", "a`b`", "a|b", "a&b", "a\"b", "a'b", "a\\b", "a\nb", "a/b", "a@b", "a:b", "a%b", &"a".repeat(254)] {
            assert!(check_host(host).is_err(), "{:?}", host);
        }
        for host in ["10.0.0.5", "vm-1.example.org", "my_vm", "fe80::1", "2001:db8::2"] {
            assert!(check_host(host).is_ok(), "{:?}", host);
        }
        for user in ["", "-oProxyCommand=x", "a b", "a;b", "a@b", "a/b", "a\\b", "a:b", "a\"b", "a$b", "a\tb", "é", &"a".repeat(65)] {
            assert!(check_user(user).is_err(), "{:?}", user);
        }
        for user in ["root", "j.doe", "svc_backup", "a-b"] {
            assert!(check_user(user).is_ok(), "{:?}", user);
        }
        // (refused before any program is started)
        assert!(arguments(Way::Link, "-x", 22, "root").is_err());
        assert!(arguments(Way::Putty, "h", 22, "-l").is_err());
    }

    #[test]
    fn the_button_says_why_it_cant_be_used() {
        assert!(why_not("", "root", true).unwrap().contains("address and the username"));
        assert!(why_not("10.0.0.5", " ", true).unwrap().contains("address and the username"));
        assert!(why_not("-x", "root", true).unwrap().contains("can't start with a dash"));
        let none = why_not("10.0.0.5", "root", false).unwrap();
        assert!(none.contains("No other SSH program") && none.contains("Konsole") || cfg!(windows) && none.contains("Windows Terminal"), "{}", none);
        assert_eq!(why_not("10.0.0.5", "root", true), None);
    }

    /// ssh itself takes the link as its destination (this needs an ssh program to ask).
    #[cfg(unix)]
    #[test]
    fn the_system_ssh_reads_the_link_as_user_host_and_port() {
        let Some(ssh) = crate::ssh::on_path("ssh") else { return };
        let out = Command::new(ssh).args(["-G", &destination("10.0.0.5", 2222, "j.doe")]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(text.contains("\nuser j.doe\n") && text.contains("\nhostname 10.0.0.5\n") && text.contains("\nport 2222\n"), "{}", text);
    }

    /// The programs that are on this computer each start with a fake `ssh` in front of the real one
    /// (it writes what it was asked for into a file). Run by hand, in a container with a screen and the
    /// programs: SVM_OPENIN_OUT is a folder.
    #[cfg(unix)]
    #[test]
    #[ignore]
    fn the_programs_found_run_ssh_with_the_login() {
        use std::os::unix::fs::PermissionsExt;
        let out = PathBuf::from(std::env::var("SVM_OPENIN_OUT").unwrap());
        std::fs::create_dir_all(&out).unwrap();
        let fake = out.join("ssh");
        std::fs::write(&fake, format!("#!/bin/sh\necho \"$*\" > {}/$PPID.got\n", out.display())).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("PATH", format!("{}:{}", out.display(), std::env::var("PATH").unwrap_or_default()));
        let list = look();
        assert!(!list.is_empty(), "no program found");
        let mut bad = Vec::new();
        for f in list.iter().filter(|f| !matches!(f.way, Way::Link | Way::Putty)) {
            for old in std::fs::read_dir(&out).unwrap().flatten().filter(|e| e.path().extension().map_or(false, |x| x == "got")) {
                let _ = std::fs::remove_file(old.path());
            }
            open(f, "10.0.0.5", "j.doe").unwrap();
            let began = Instant::now();
            let got = loop {
                let hit = std::fs::read_dir(&out).unwrap().flatten().find(|e| e.path().extension().map_or(false, |x| x == "got"));
                if let Some(h) = hit {
                    break std::fs::read_to_string(h.path()).unwrap();
                }
                if began.elapsed() > Duration::from_secs(20) {
                    bad.push(format!("{} never ran ssh", f.name));
                    break String::new();
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            println!("{}: ssh {}", f.name, got.trim());
            if !got.is_empty() && got.trim() != "ssh://j.doe@10.0.0.5:22" {
                bad.push(format!("{}: {}", f.name, got));
            }
        }
        assert!(bad.is_empty(), "{:?}", bad);
    }

    /// A stand-in for Termius (a program called termius-app that takes a link only when it is running,
    /// and grows a window process five seconds after it starts) is started alone, then given the link
    /// once; and when it is up the link goes at once. Run by hand, in a container with a C compiler.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn termius_closed_is_started_alone_then_given_the_link_once() {
        let dir = PathBuf::from(std::env::var("SVM_OPENIN_OUT").unwrap()).join("fake");
        std::fs::create_dir_all(&dir).unwrap();
        let c = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
int main(int c, char **v) {
  FILE *f = fopen(getenv("FAKE_LOG"), "a");
  fprintf(f, "start");
  for (int i = 1; i < c; i++) fprintf(f, " %s", v[i]);
  fprintf(f, "\n");
  fclose(f);
  if (c > 1 && strncmp(v[1], "--type=", 7) == 0) { sleep(60); return 0; }
  if (c > 1) return 0;
  if (fork() == 0) { sleep(5); execl("/proc/self/exe", "termius-app", "--type=renderer", (char *)0); _exit(1); }
  sleep(60);
  return 0;
}
"#;
        std::fs::write(dir.join("fake.c"), c).unwrap();
        assert!(Command::new("cc").args(["-o"]).arg(dir.join("termius-app")).arg(dir.join("fake.c")).status().unwrap().success());
        let log = dir.join("log");
        let _ = std::fs::remove_file(&log);
        std::env::set_var("FAKE_LOG", &log);
        let found = Found { name: "Termius", exe: dir.join("termius-app"), way: Way::Link };
        let lines = || std::fs::read_to_string(&log).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>();
        assert_eq!(termius_state(), Some(Termius::Closed));
        let began = Instant::now();
        open(&found, "10.0.0.5", "j.doe").unwrap();
        assert!(began.elapsed() < Duration::from_secs(2), "open() waited");
        // (a second click while it waits is refused, not sent twice)
        assert!(open(&found, "10.0.0.5", "j.doe").is_err());
        while !lines().iter().any(|l| l.contains("ssh://")) {
            assert!(began.elapsed() < Duration::from_secs(30), "{:?}", lines());
            std::thread::sleep(Duration::from_millis(100));
        }
        let took = began.elapsed();
        println!("link sent after {:?}: {:?}", took, lines());
        assert!(took > Duration::from_secs(7), "sent before it was up: {:?}", took);
        assert_eq!(lines().iter().filter(|l| l.contains("ssh://")).count(), 1);
        assert_eq!(lines()[0], "start");
        // (up now: the link goes at once)
        assert_eq!(termius_state(), Some(Termius::Ready));
        std::thread::sleep(Duration::from_millis(500)); // (the waiting thread lets go of its flag)
        let again = Instant::now();
        open(&found, "10.0.0.5", "j.doe").unwrap();
        while lines().iter().filter(|l| l.contains("ssh://")).count() < 2 {
            assert!(again.elapsed() < Duration::from_secs(2), "{:?}", lines());
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(lines().iter().filter(|l| l == &"start").count(), 1, "started twice: {:?}", lines());
    }

    #[test]
    fn termius_is_told_apart_from_its_real_process_lines() {
        // (lines as /proc gave them for Termius 10.2.1 running on Fedora)
        let main = b"/opt/Termius/termius-app\0".to_vec();
        let zygote = b"/opt/Termius/termius-app --type=zygote --no-zygote-sandbox".to_vec();
        let gpu = b"/opt/Termius/termius-app --type=gpu-process --ozone-platform=wayland --crashpad-handler-pid=181206".to_vec();
        let net = b"/opt/Termius/termius-app --type=utility --utility-sub-type=network.mojom.NetworkService --lang=en-US".to_vec();
        let page = b"/opt/Termius/termius-app --type=renderer --crashpad-handler-pid=181206 --user-data-dir=/home/u/.config/Termius".to_vec();
        let other = b"/usr/bin/konsole\0-e\0ssh\0".to_vec();
        let crash = b"/opt/Termius/chrome_crashpad_handler --monitor-self-annotation=ptype=crashpad-handler --annotation=_productName=Termius".to_vec();
        assert_eq!(termius_state_of(&[other.clone(), crash.clone()]), Termius::Closed);
        assert_eq!(termius_state_of(&[]), Termius::Closed);
        assert_eq!(termius_state_of(&[main.clone(), zygote.clone(), other.clone()]), Termius::Starting);
        assert_eq!(termius_state_of(&[main.clone(), zygote.clone(), gpu.clone(), net.clone()]), Termius::Starting);
        assert_eq!(termius_state_of(&[main, zygote, crash, gpu, net, page.clone(), other]), Termius::Ready);
        // (the stand-in's lines: arguments apart)
        assert_eq!(termius_state_of(&[b"termius-app\0--type=renderer\0".to_vec(), b"termius-app\0".to_vec()]), Termius::Ready);
        assert_eq!(termius_state_of(&[page]), Termius::Ready);
    }
}
