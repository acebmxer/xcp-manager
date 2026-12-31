//! Updating a copy installed from a .rpm, .deb or Arch package: the system's package manager
//! installs the new package, as root, after the system's own password prompt (pkexec).
//!
//! Two steps, so that what was checked is what gets installed:
//! 1. This user's copy downloads and checks the package against the signed checksums, then starts
//!    `pkexec <this program> --install-update ...` and sends it everything through its input: the
//!    signed checksums, their signature and the package. Nothing is left in a folder for anyone to swap.
//! 2. As root (`root_entry`, the program's very first thing to look at), the same program checks it
//!    all again, on the bytes it was given, writes the package to a folder only root can change and
//!    gives that file to the package manager (named by its full path, no shell involved).

#![cfg_attr(not(unix), allow(dead_code))] // (the root step is for Linux: Windows and macOS only compile it)

use crate::update::{checksum_of, verify_sums};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The flag that makes the program do the root step instead of opening its window.
pub const FLAG: &str = "--install-update";
pub const PKEXEC: &str = "/usr/bin/pkexec";
const MOST_SUMS: u64 = 1 << 20;
const MOST_SIG: u64 = 16 * 1024;
const MOST_PACKAGE: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pkg {
    Rpm,
    Deb,
    Arch,
}

impl Pkg {
    /// The word it's called on the command line.
    fn word(self) -> &'static str {
        match self {
            Pkg::Rpm => "rpm",
            Pkg::Deb => "deb",
            Pkg::Arch => "arch",
        }
    }

    fn from_word(w: &str) -> Option<Pkg> {
        [Pkg::Rpm, Pkg::Deb, Pkg::Arch].into_iter().find(|p| p.word() == w)
    }

    /// What its files' names end in.
    fn extension(self) -> &'static str {
        match self {
            Pkg::Rpm => ".rpm",
            Pkg::Deb => ".deb",
            Pkg::Arch => ".pkg.tar.zst",
        }
    }

    /// The package manager that installs it, and what it's called in words.
    pub fn manager(self) -> (&'static str, &'static str) {
        match self {
            Pkg::Rpm => ("/usr/bin/dnf", "dnf"),
            Pkg::Deb => ("/usr/bin/apt-get", "apt"),
            Pkg::Arch => ("/usr/bin/pacman", "pacman"),
        }
    }

    /// The command for installing `file`; for a version lower than the installed one, with the
    /// package manager's own way of going back.
    fn command(self, file: &Path, down: bool) -> (PathBuf, Vec<OsString>) {
        let (bin, _) = self.manager();
        let f = file.as_os_str().to_owned();
        let args: Vec<OsString> = match self {
            Pkg::Rpm => vec![(if down { "downgrade" } else { "install" }).into(), "-y".into(), f],
            Pkg::Deb => vec!["install".into(), "-y".into(), "--allow-downgrades".into(), f],
            Pkg::Arch => vec!["-U".into(), "--noconfirm".into(), f],
        };
        (PathBuf::from(bin), args)
    }

    /// Which package manager owns the program at `exe`, if one does (asked with the program's path
    /// as an argument, never through a shell).
    pub fn owning(exe: &Path) -> Option<Pkg> {
        let asks: [(Pkg, &str, &[&str]); 3] = [(Pkg::Rpm, "/usr/bin/rpm", &["-qf"]), (Pkg::Deb, "/usr/bin/dpkg", &["-S"]), (Pkg::Arch, "/usr/bin/pacman", &["-Qo"])];
        asks.iter().find_map(|(kind, tool, args)| {
            if !Path::new(tool).exists() {
                return None;
            }
            let out = Command::new(tool).args(*args).arg(exe).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
            (out.status.success() && String::from_utf8_lossy(&out.stdout).contains("xcp-manager")).then_some(*kind)
        })
    }
}

/// What a file name may hold: the package's own (letters, digits and . _ + ~ -).
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 200 && !name.starts_with(['.', '-']) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '~' | '-'))
}

/// What the user's copy hands to the root step.
pub struct Package<'a> {
    pub kind: Pkg,
    pub tag: &'a str,
    pub asset: &'a str,
    /// A lower version than the installed one.
    pub down: bool,
    pub sums: &'a [u8],
    pub signature: &'a [u8],
    pub file: &'a [u8],
}

/// Why the package manager (or the prompt) didn't install it, in words.
fn said(code: Option<i32>, output: &str, kind: Pkg) -> String {
    match code {
        // pkexec: the password window was closed or cancelled / the password wasn't accepted
        Some(126) => "The password prompt was cancelled, so nothing was installed.".into(),
        Some(127) => "The password wasn't accepted, or this account may not install programs, so nothing was installed.".into(),
        _ => {
            let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            // the lines that say what failed, when the package manager marks them; else its last few
            let errors: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("E:") || l.to_ascii_lowercase().starts_with("error") || l.starts_with("Failed")).collect();
            let shown = if errors.is_empty() { &lines[lines.len().saturating_sub(4)..] } else { &errors[..errors.len().min(4)] };
            let mut tail = shown.join(" ");
            if tail.chars().count() > 300 {
                tail = format!("{}…", tail.chars().take(300).collect::<String>());
            }
            let (_, name) = kind.manager();
            if tail.is_empty() {
                format!("{} couldn't install it, so the installed version stays.", name)
            } else {
                format!("{} couldn't install it, so the installed version stays: {}", name, tail)
            }
        }
    }
}

/// Runs the root step through `pkexec` (a program that asks for the password and then runs `exe`
/// as root with these arguments), giving it the package on its input. Ok when it installed.
pub fn install_as_root(exe: &Path, p: &Package, pkexec: &Path) -> Result<(), String> {
    let mut child = Command::new(pkexec)
        .arg(exe)
        .args([FLAG, p.kind.word(), p.tag, p.asset, if p.down { "down" } else { "up" }])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("The password prompt couldn't be started ({}), so nothing was installed.", e))?;
    let mut input = child.stdin.take().ok_or("The password prompt couldn't be started, so nothing was installed.")?;
    let (sums, sig, file) = (p.sums.to_vec(), p.signature.to_vec(), p.file.to_vec());
    // (written on its own thread: it may stop reading, and its answer is still to be read)
    let writer = std::thread::spawn(move || {
        let mut all = vec![];
        for part in [&sums, &sig, &file] {
            all.extend((part.len() as u64).to_le_bytes());
        }
        input.write_all(&all)?;
        for part in [&sums, &sig, &file] {
            input.write_all(part)?;
        }
        input.flush()
    });
    let out = child.wait_with_output().map_err(|e| format!("The install couldn't be followed ({}).", e))?;
    let _ = writer.join();
    if out.status.success() {
        return Ok(());
    }
    let (err, out_text) = (String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    // 1 is the root step's own: it says in words what it refused or what the package manager said
    if out.status.code() == Some(1) && !err.trim().is_empty() {
        return Err(err.trim().to_string());
    }
    Err(said(out.status.code(), &format!("{}\n{}", err, out_text), p.kind))
}

fn take(input: &mut dyn Read, n: u64, most: u64, what: &str) -> Result<Vec<u8>, String> {
    if n > most {
        return Err(format!("The {} is too long.", what));
    }
    let mut v = vec![];
    input.take(n).read_to_end(&mut v).map_err(|e| format!("The {} couldn't be read ({}).", what, e))?;
    if v.len() as u64 != n {
        return Err(format!("The {} was cut short.", what));
    }
    Ok(v)
}

/// What the root step does with the checked package: runs `bin args` in `dir`. The answer is the
/// program's exit code and what it printed.
pub type Runner<'a> = &'a mut dyn FnMut(&Path, &[OsString]) -> std::io::Result<(Option<i32>, String)>;

/// The root step, on what was received: checks it all, writes the package where only root can
/// change it, and has the package manager install that file. `key` is the key the releases are signed with.
pub fn root_install(kind: Pkg, tag: &str, asset: &str, down: bool, sums: &[u8], signature: &[u8], file: &[u8], key: &str, base: &Path, run: Runner) -> Result<(), String> {
    verify_sums(sums, std::str::from_utf8(signature).map_err(|_| "The signature can't be read.")?, tag, key)?;
    if !plain_name(asset) || !asset.starts_with("xcp-manager") || !asset.ends_with(kind.extension()) {
        return Err("The package's name isn't one of this app's, so nothing was installed.".into());
    }
    let want = checksum_of(std::str::from_utf8(sums).map_err(|_| "The checksums can't be read.")?, asset).ok_or("The signed checksums don't list this package, so nothing was installed.")?;
    let got: String = Sha256::digest(file).iter().map(|b| format!("{:02x}", b)).collect();
    if got != want {
        return Err("The package isn't the file the signed checksums name, so nothing was installed.".into());
    }
    // a folder only root can change, that the package manager's own users (apt's sandbox) may read
    let dir = base.join(format!("xcp-manager-update-{}", std::process::id()));
    let made = (|| -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o755).create(&dir)
        }
        #[cfg(not(unix))]
        std::fs::create_dir(&dir)
    })();
    made.map_err(|e| format!("A folder to put the package in couldn't be made ({}), so nothing was installed.", e))?;
    let result = (|| -> Result<(), String> {
        let path = dir.join(asset);
        let mut f = {
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o644);
            o.open(&path).map_err(|e| format!("The package couldn't be written ({}), so nothing was installed.", e))?
        };
        f.write_all(file).and_then(|_| f.sync_all()).map_err(|e| format!("The package couldn't be written ({}), so nothing was installed.", e))?;
        drop(f);
        let (bin, args) = kind.command(&path, down);
        let (code, output) = run(&bin, &args).map_err(|e| format!("{} couldn't be started ({}).", kind.manager().1, e))?;
        if code == Some(0) {
            Ok(())
        } else {
            Err(said(code, &output, kind))
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The package manager, run for real.
fn run_real(bin: &Path, args: &[OsString]) -> std::io::Result<(Option<i32>, String)> {
    let out = Command::new(bin).args(args).env("DEBIAN_FRONTEND", "noninteractive").env("LC_ALL", "C").stdin(Stdio::null()).output()?;
    let mut text = String::from_utf8_lossy(&out.stderr).into_owned();
    text.push('\n');
    text.push_str(&String::from_utf8_lossy(&out.stdout));
    Ok((out.status.code(), text))
}

/// At the very start of the program: when it was started as the root step (`--install-update`),
/// does it and gives the exit code; otherwise None, and the program goes on as usual.
#[cfg(unix)]
pub fn root_entry(args: &[String], key: &str) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return None;
    }
    let fail = |e: &str| {
        eprintln!("{}", e);
        Some(1)
    };
    // SAFETY: geteuid has no arguments and can't fail.
    if unsafe { libc::geteuid() } != 0 {
        return fail("This is for the update to start, as root: it can't be used by hand.");
    }
    let (Some(kind), Some(tag), Some(asset), Some(way), 6) = (args.get(2).and_then(|w| Pkg::from_word(w)), args.get(3), args.get(4), args.get(5), args.len()) else {
        return fail("Not given what to install.");
    };
    let mut input = std::io::stdin().lock();
    let read = (|| -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String> {
        let mut head = [0u8; 24];
        input.read_exact(&mut head).map_err(|_| "Nothing was given to install.".to_string())?;
        let n = |i: usize| u64::from_le_bytes(head[i * 8..i * 8 + 8].try_into().unwrap());
        Ok((take(&mut input, n(0), MOST_SUMS, "list of checksums")?, take(&mut input, n(1), MOST_SIG, "signature")?, take(&mut input, n(2), MOST_PACKAGE, "package")?))
    })();
    let (sums, sig, file) = match read {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    match root_install(kind, tag, asset, way == "down", &sums, &sig, &file, key, Path::new("/run"), &mut run_real) {
        Ok(()) => Some(0),
        Err(e) => fail(&e),
    }
}

#[cfg(not(unix))]
pub fn root_entry(_args: &[String], _key: &str) -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::tests_support::*;

    /// The deb the signed checksums (SUMS_STABLE) list.
    const PKG_DEB: &[u8] = b"deb";

    fn base(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("xcpm-pkg-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// root_install with a pretend package manager: what it was run with, and what it found in the file.
    fn try_root(kind: Pkg, tag: &str, asset: &str, down: bool, sums: &str, sig: &str, file: &[u8], code: i32) -> (Result<(), String>, Vec<(String, Vec<String>, Vec<u8>)>, Vec<String>) {
        let b = base("root");
        let mut runs = vec![];
        let r = root_install(kind, tag, asset, down, sums.as_bytes(), sig.as_bytes(), file, TEST_KEY, &b, &mut |bin, args| {
            let last = PathBuf::from(args.last().unwrap());
            runs.push((bin.display().to_string(), args.iter().map(|a| a.to_string_lossy().into_owned()).collect(), std::fs::read(&last).unwrap()));
            Ok((Some(code), "line one\nE: it broke\n".to_string()))
        });
        let left: Vec<String> = std::fs::read_dir(&b).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let _ = std::fs::remove_dir_all(&b);
        (r, runs, left)
    }

    #[test]
    fn a_checked_package_is_given_to_the_package_manager() {
        let (sums, sig) = (SUMS_STABLE.to_string(), SIG_STABLE);
        let (r, runs, left) = try_root(Pkg::Deb, "v0.1.0", "xcp-manager_0.1.0_amd64.deb", false, &sums, sig, PKG_DEB, 0);
        assert_eq!(r, Ok(()));
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "/usr/bin/apt-get");
        assert_eq!(&runs[0].1[..3], ["install", "-y", "--allow-downgrades"]);
        // it's the full path of a file in a folder of its own that holds the checked bytes
        let file = Path::new(&runs[0].1[3]);
        assert_eq!(file.file_name().and_then(|n| n.to_str()), Some("xcp-manager_0.1.0_amd64.deb"));
        assert!(file.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str()).map_or(false, |n| n.starts_with("xcp-manager-update-")), "{:?}", file);
        assert_eq!(runs[0].2, PKG_DEB);
        // and the folder is gone after
        assert!(left.is_empty(), "{:?}", left);
    }

    #[test]
    fn the_commands_go_with_each_package_manager() {
        let f = Path::new("/run/x/xcp-manager-0.1.0-1.x86_64.rpm");
        let show = |k: Pkg, down: bool| {
            let (b, a) = k.command(f, down);
            format!("{} {}", b.display(), a.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "))
        };
        assert_eq!(show(Pkg::Rpm, false), "/usr/bin/dnf install -y /run/x/xcp-manager-0.1.0-1.x86_64.rpm");
        assert_eq!(show(Pkg::Rpm, true), "/usr/bin/dnf downgrade -y /run/x/xcp-manager-0.1.0-1.x86_64.rpm");
        assert_eq!(show(Pkg::Deb, true), "/usr/bin/apt-get install -y --allow-downgrades /run/x/xcp-manager-0.1.0-1.x86_64.rpm");
        assert_eq!(show(Pkg::Arch, false), "/usr/bin/pacman -U --noconfirm /run/x/xcp-manager-0.1.0-1.x86_64.rpm");
    }

    #[test]
    fn nothing_unchecked_is_installed() {
        let name = "xcp-manager_0.1.0_amd64.deb";
        let sums = SUMS_STABLE.to_string();
        // signed for another release
        let (r, runs, left) = try_root(Pkg::Deb, "v0.1.0-beta.5", name, false, &sums, SIG_STABLE, PKG_DEB, 0);
        assert!(r.unwrap_err().contains("signed as 'tag:v0.1.0'") && runs.is_empty() && left.is_empty());
        // a changed package
        let (r, runs, _) = try_root(Pkg::Deb, "v0.1.0", name, false, &sums, SIG_STABLE, b"another file", 0);
        assert!(r.unwrap_err().contains("isn't the file the signed checksums name") && runs.is_empty());
        // changed checksums, no signature, a signature of another key
        let (r, runs, _) = try_root(Pkg::Deb, "v0.1.0", name, false, &format!("{}x", sums), SIG_STABLE, PKG_DEB, 0);
        assert!(r.unwrap_err().contains("doesn't match") && runs.is_empty());
        let (r, runs, _) = try_root(Pkg::Deb, "v0.1.0", name, false, &sums, "", PKG_DEB, 0);
        assert!(r.is_err() && runs.is_empty());
        // a name that isn't the app's, leaves the folder, or is another kind of package
        for bad in ["../../evil.deb", "evil.deb", "xcp-manager/../x.deb", "xcp-manager_0.1.0_amd64.rpm", "-xcp-manager.deb", "xcp-manager x.deb"] {
            let (r, runs, _) = try_root(Pkg::Deb, "v0.1.0", bad, false, &sums, SIG_STABLE, PKG_DEB, 0);
            assert!(r.is_err() && runs.is_empty(), "{}", bad);
        }
        // a name the checksums don't list
        let (r, runs, _) = try_root(Pkg::Deb, "v0.1.0", "xcp-manager_9.9.9_amd64.deb", false, &sums, SIG_STABLE, PKG_DEB, 0);
        assert!(r.is_err() && runs.is_empty());
    }

    #[test]
    fn a_failed_install_says_why_and_leaves_no_folder() {
        let name = "xcp-manager_0.1.0_amd64.deb";
        let (r, runs, left) = try_root(Pkg::Deb, "v0.1.0", name, false, SUMS_STABLE, SIG_STABLE, PKG_DEB, 100);
        assert_eq!(runs.len(), 1);
        let e = r.unwrap_err();
        assert!(e.starts_with("apt couldn't install it, so the installed version stays: ") && e.contains("E: it broke"), "{}", e);
        assert!(left.is_empty());
    }

    #[test]
    fn the_prompts_answers_are_said_in_words() {
        assert!(said(Some(126), "", Pkg::Rpm).contains("cancelled"));
        assert!(said(Some(127), "", Pkg::Rpm).contains("wasn't accepted"));
        assert!(said(Some(1), "", Pkg::Arch).starts_with("pacman couldn't"));
        assert!(said(None, "x", Pkg::Rpm).contains("dnf"));
    }

    /// The user's side, with a pretend pkexec (a script that just runs what it's given): the package
    /// reaches the root step through its input, and the answers come back as words.
    #[test]
    #[cfg(unix)]
    fn the_root_step_is_started_with_the_package_on_its_input() {
        use std::os::unix::fs::PermissionsExt;
        let d = base("pk");
        let log = d.join("input.bin");
        // pretend root step: keeps its arguments and input
        let exe = d.join("app");
        std::fs::write(&exe, format!("#!/bin/sh\necho \"$@\" > {0}.args\ncat > {0}\nexit ${{FAKE_EXIT:-0}}\n", log.display())).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let pk = d.join("pkexec");
        std::fs::write(&pk, "#!/bin/sh\nexec \"$@\"\n").unwrap();
        std::fs::set_permissions(&pk, std::fs::Permissions::from_mode(0o755)).unwrap();
        let p = Package { kind: Pkg::Rpm, tag: "v0.1.0", asset: "xcp-manager-0.1.0-1.x86_64.rpm", down: true, sums: b"SUMS", signature: b"SIG!", file: &[7u8; 100_000] };
        assert_eq!(install_as_root(&exe, &p, &pk), Ok(()));
        let args = std::fs::read_to_string(format!("{}.args", log.display())).unwrap();
        assert_eq!(args.trim(), "--install-update rpm v0.1.0 xcp-manager-0.1.0-1.x86_64.rpm down");
        let got = std::fs::read(&log).unwrap();
        assert_eq!(&got[..24], [4u64.to_le_bytes(), 4u64.to_le_bytes(), 100_000u64.to_le_bytes()].concat().as_slice());
        assert_eq!(&got[24..32], b"SUMSSIG!");
        assert_eq!(got.len(), 24 + 8 + 100_000);
        // the prompt cancelled (pkexec's 126), not allowed (127), and a failure that says what
        for (code, word) in [(126, "cancelled"), (127, "wasn't accepted"), (1, "E: broke"), (2, "couldn't install")] {
            let script = d.join("pk2");
            std::fs::write(&script, format!("#!/bin/sh\ncat > /dev/null\necho 'E: broke' >&2\nexit {}\n", code)).unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            let e = install_as_root(&exe, &p, &script).unwrap_err();
            assert!(e.contains(word), "{}: {}", code, e);
        }
        // no pkexec at all
        assert!(install_as_root(&exe, &p, Path::new("/nonexistent/pkexec")).unwrap_err().contains("couldn't be started"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_root_step_is_only_started_by_the_flag() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(root_entry(&args(&["xcp-manager"]), TEST_KEY), None);
        assert_eq!(root_entry(&args(&["xcp-manager", "--screenshot", "x.png"]), TEST_KEY), None);
        // by hand, not as root: refused (these tests don't run as root)
        #[cfg(unix)]
        if unsafe { libc::geteuid() } != 0 {
            assert_eq!(root_entry(&args(&["xcp-manager", FLAG, "deb", "v1", "xcp-manager.deb", "up"]), TEST_KEY), Some(1));
        }
    }
}
