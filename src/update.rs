//! Updates: whether GitHub has a newer version than this copy, and putting it in this copy's place,
//! whichever way this copy was installed (`how`):
//! - an AppImage writes the new one beside itself and renames it over the old one (Linux lets a
//!   running program's file be replaced), so a failure leaves the old one as it was;
//! - the Windows .zip's files go in the program's folder (update_zip.rs);
//! - a .rpm, .deb or Arch package is installed by the system's package manager, after the system's
//!   own password prompt (update_pkg.rs);
//! - a copy built from the source is sent to the release page.
//! The window then starts the new one and closes.
//!
//! Nothing is installed that isn't signed. Each release's SHA256SUMS is signed (SHA256SUMS.minisig)
//! with the key below, in a trusted comment naming the release's tag; the file downloaded must
//! have the checksum SHA256SUMS lists for it. A package is checked again by the root step, on the
//! very bytes it installs.

use crate::conn::{web_agent, web_get, Counting, Transfer};
use crate::update_pkg::Pkg;
use sha2::{Digest, Sha256};
use std::cmp::Ordering as Cmp;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub const REPO: &str = "acebmxer/xcp-manager";
/// The program's name on disk.
const PROGRAM: &str = "xcp-manager";

/// A link that may be opened in the browser: a web page over HTTPS, nothing else (a link from a
/// server or from GitHub's answer could be a file:// or an app's own scheme, which the system
/// would hand to whatever program takes it).
pub fn web_page(url: &str) -> bool {
    url.len() > 8 && url.get(..8).map_or(false, |p| p.eq_ignore_ascii_case("https://")) && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// A version: "0.1.0" or "0.1.0-beta.4" (a tag's v is left off). A beta comes before the stable
/// version it leads to, and betas by their number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    /// The beta's number; None for a stable version.
    beta: Option<u64>,
}

impl Version {
    pub fn parse(s: &str) -> Version {
        let s = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut v: Vec<u64> = core.split('.').map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect();
        v.resize(3, 0);
        // (anything after the dash is a beta; its number is the last one in it)
        let beta = pre.map(|p| p.rsplit(|c: char| !c.is_ascii_digit()).find(|d| !d.is_empty()).and_then(|d| d.parse().ok()).unwrap_or(0));
        Version { core: [v[0], v[1], v[2]], beta }
    }

    /// This copy's: Cargo's version, with the beta's number the release workflow built in.
    pub fn this_copy() -> Version {
        let mut v = Version::parse(env!("CARGO_PKG_VERSION"));
        if let Some(n) = option_env!("XCPM_BETA_BUILD").filter(|n| !n.is_empty()) {
            v.beta = Some(n.parse().unwrap_or(0));
        }
        v
    }

    pub fn is_beta(&self) -> bool {
        self.beta.is_some()
    }

    /// In words: "0.1.0" or "0.1.0 beta 4".
    pub fn words(&self) -> String {
        let core = format!("{}.{}.{}", self.core[0], self.core[1], self.core[2]);
        match self.beta {
            Some(n) => format!("{} beta {}", core, n),
            None => core,
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Version) -> Option<Cmp> {
        Some(self.cmp(o))
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Version) -> Cmp {
        // (a stable version is after all the betas of it)
        self.core.cmp(&o.core).then(self.beta.unwrap_or(u64::MAX).cmp(&o.beta.unwrap_or(u64::MAX)))
    }
}

/// A version in words, from its tag or number ("v0.1.0-beta.4" is "0.1.0 beta 4").
pub fn words(version: &str) -> String {
    Version::parse(version).words()
}

/// A release on GitHub: its version ("0.1.0", "0.1.0-beta.4"), tag and page, and this copy's file
/// (link, size) with the signed checksums that vouch for it.
#[derive(Clone, Debug, Default)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub page: String,
    /// The file's name, in SHA256SUMS.
    pub asset: String,
    pub download: Option<(String, u64)>,
    /// SHA256SUMS' link, and its signature's: the file is installed only when they vouch for it.
    pub sums: Option<String>,
    pub signature: Option<String>,
}

impl Release {
    pub fn parsed(&self) -> Version {
        Version::parse(&self.version)
    }

    /// Whether the app can fetch and check it itself.
    pub fn installable(&self) -> bool {
        self.download.is_some() && self.sums.is_some() && self.signature.is_some()
    }
}

/// The key this app's releases are signed with (minisign's public half): an update is installed only
/// when its signature is good with it. The release workflow signs SHA256SUMS with the private half,
/// and reads this line to check that the two belong together.
pub const SIGNING_KEY: &str = "RWQZfXbBQ8hlJJXtkfqo/nBPFsywbtM1I4u0fAm5ieDfxGiw5a/BtvGz";

/// The key to check with: `SIGNING_KEY`; in a debug build made with XCPM_TEST_KEY set (to try
/// updates against a key of one's own), that one. A release build never takes another.
pub fn signing_key() -> &'static str {
    #[cfg(debug_assertions)]
    if let Some(k) = option_env!("XCPM_TEST_KEY") {
        return k;
    }
    SIGNING_KEY
}

/// Whether `sums` (SHA256SUMS) is signed by `key`, as the release `tag`'s: its trusted comment
/// names the tag, so another release's signed checksums can't be passed off as this one's.
pub fn verify_sums(sums: &[u8], signature: &str, tag: &str, key: &str) -> Result<(), String> {
    let not = |why: &str| format!("The download isn't signed as this app's releases are ({}), so it wasn't installed.", why);
    let key = minisign_verify::PublicKey::from_base64(key).map_err(|_| not("this copy has no key to check it with"))?;
    let sig = minisign_verify::Signature::decode(signature).map_err(|_| not("its signature can't be read"))?;
    key.verify(sums, &sig, false).map_err(|_| not("its signature doesn't match its checksums"))?;
    if sig.trusted_comment() != format!("tag:{}", tag) {
        return Err(not(&format!("it was signed as '{}', not for {}", public_label(sig.trusted_comment()), tag)));
    }
    Ok(())
}

/// The letters a release's signed comment is made of ("tag:v0.3.0-beta.1").
const LABEL_CHARS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-+:_ ";

/// A signed comment as it's shown in a message: the comment is public text (it names a release,
/// and the signature's key is the only secret), so nothing is held back, but each letter is taken
/// from `LABEL_CHARS` and not copied, so only the letters of such a label can ever be shown, and
/// no more than 60 of them.
fn public_label(comment: &str) -> String {
    comment.chars().filter_map(|c| LABEL_CHARS.chars().find(|&k| k == c)).take(60).collect()
}

/// The checksum SHA256SUMS lists for the file `name` ("<hash>  <name>" per line).
pub fn checksum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.split_once(' ')?;
        let file = file.trim_start_matches([' ', '*']);
        (file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
    })
}

/// What looking for an update found.
#[derive(Debug)]
pub enum Found {
    /// A version to offer (newer than this copy, or an older stable one for a beta that's to go back).
    Offer(Release),
    /// This copy is the one wanted.
    Current,
    /// This copy is a beta, betas are off, and no stable version is out: it stays as it is.
    NoStable,
}

/// Which release to offer a copy running `current`. With betas on: the highest version out (a
/// stable one counts above its betas), when it's newer. With betas off: the highest stable one, when
/// it's newer; and for a copy that is a beta, the highest stable one even when it's older (the
/// way back), or `NoStable` when none is out.
pub fn pick(releases: Vec<Release>, current: &Version, betas: bool) -> Found {
    let stable = |r: &Release| !r.parsed().is_beta();
    let best = releases.into_iter().filter(|r| betas || stable(r)).max_by(|a, b| a.parsed().cmp(&b.parsed()));
    match best {
        Some(r) if r.parsed() > *current => Found::Offer(r),
        Some(r) if !betas && current.is_beta() => Found::Offer(r),
        None if !betas && current.is_beta() => Found::NoStable,
        _ => Found::Current,
    }
}

/// The releases (the newest thirty, betas included), and what `pick` makes of them.
pub fn latest(betas: bool) -> Result<Found, String> {
    let url = format!("https://api.github.com/repos/{}/releases?per_page=30", REPO);
    let answer = web_agent()?.get(&url).set("Accept", "application/vnd.github+json").call();
    let text = match answer {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(404, _)) => return Err("GitHub has no release of this app yet.".into()),
        Err(ureq::Error::Status(403 | 429, _)) => return Err("GitHub is asking to wait (too many checks from this network); it'll work later.".into()),
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub answered with HTTP {}.", code)),
        Err(e) => {
            return Err(match e.kind() {
                ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed => "Couldn't reach GitHub: is this computer online?".into(),
                _ => e.to_string(),
            })
        }
    };
    Ok(pick(parse_releases(&text, how().ok().and_then(|h| h.suffix()).as_deref())?, &Version::this_copy(), betas))
}

/// How this copy was installed, so how it updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// An AppImage (its file).
    AppImage(PathBuf),
    /// The Windows .exe from the zip (its file).
    Windows(PathBuf),
    /// A package, and the program it installed (/usr/bin/xcp-manager).
    Package(Pkg, PathBuf),
}

impl How {
    /// What the release's file for this copy ends in.
    pub fn suffix(&self) -> Option<String> {
        let arch = std::env::consts::ARCH;
        match self {
            How::AppImage(_) => Some(format!("-{}.AppImage", arch)),
            How::Windows(_) => (arch == "x86_64").then(|| "-windows-x86_64.zip".to_string()),
            How::Package(Pkg::Rpm, _) => Some(format!(".{}.rpm", arch)),
            How::Package(Pkg::Deb, _) => match arch {
                "x86_64" => Some("_amd64.deb".into()),
                "aarch64" => Some("_arm64.deb".into()),
                _ => None,
            },
            How::Package(Pkg::Arch, _) => Some(format!("-{}.pkg.tar.zst", arch)),
        }
    }

    /// The kind of install, in words.
    pub fn words(&self) -> &'static str {
        match self {
            How::AppImage(_) => "AppImage",
            How::Windows(_) => "Windows",
            How::Package(Pkg::Rpm, _) => "Fedora package",
            How::Package(Pkg::Deb, _) => "Debian package",
            How::Package(Pkg::Arch, _) => "Arch package",
        }
    }

    /// The program to start once it's updated.
    pub fn program(&self) -> &Path {
        match self {
            How::AppImage(p) | How::Windows(p) | How::Package(_, p) => p,
        }
    }
}

/// Whether this user may create files in `dir`.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".{}.write-test", PROGRAM));
    let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// How this copy was installed and so can be updated, or why it can't update itself (in words, for
/// the window). Looked at once: the answer holds while the app runs.
pub fn how() -> Result<How, String> {
    static HOW: std::sync::OnceLock<Result<How, String>> = std::sync::OnceLock::new();
    HOW.get_or_init(find_how).clone()
}

fn find_how() -> Result<How, String> {
    let Some(how) = find_kind() else {
        return Err(if this_program().is_err() {
            "This copy can't tell where it is installed.".to_string()
        } else if !cfg!(windows) && !cfg!(target_os = "linux") {
            "This copy can't update itself on this system yet: get the new version from the release page.".to_string()
        } else {
            "This copy was built from the source (or isn't from a package): update it the way it was built.".to_string()
        });
    };
    match &how {
        How::Windows(exe) => {
            let folder = exe.parent().ok_or("This copy can't tell where it is installed.")?;
            if std::env::consts::ARCH != "x86_64" {
                return Err("There's no Windows version for this kind of computer to update to yet.".into());
            }
            if !writable(folder) {
                return Err(format!("This copy can't replace itself where it is: its folder ({}) isn't one you can write to. Run it from a folder you can, or update it by hand.", folder.display()));
            }
        }
        How::AppImage(file) => {
            let folder = file.parent().ok_or("This copy can't tell where it is installed.")?;
            if !writable(folder) {
                return Err("This copy can't replace itself where it is (its folder isn't one you can write to). Move it to one you can, or update it by hand.".into());
            }
        }
        How::Package(kind, _) => {
            let (bin, name) = kind.manager();
            let missing = [("/usr/bin/pkexec", "pkexec (the system's password prompt)"), (bin, name)].into_iter().find(|(p, _)| !Path::new(p).exists());
            if let Some((_, what)) = missing {
                return Err(format!("This copy was installed by a package, which is updated with {}, and this computer doesn't have it. Update it the way you installed it.", what));
            }
        }
    }
    Ok(how)
}

/// What kind of install this copy is, whether or not it can update itself (None: built from the
/// source, or not told apart). The one place that works it out; `how()` and the label use it.
fn find_kind() -> Option<How> {
    let exe = this_program().ok()?;
    if cfg!(windows) {
        return Some(How::Windows(exe));
    }
    if !cfg!(target_os = "linux") {
        return None;
    }
    if let Some(image) = appimage_path() {
        return Some(How::AppImage(image.canonicalize().ok()?));
    }
    if exe.starts_with("/usr/") {
        return Pkg::owning(&exe).map(|kind| How::Package(kind, exe));
    }
    None
}

/// This copy's version in words, with the kind of install after it where there is one ("0.1.0 beta 7,
/// AppImage"), for Settings and About.
pub fn this_copy_label() -> String {
    label(&Version::this_copy().words(), kind_words())
}

fn label(version: &str, kind: Option<&str>) -> String {
    match kind {
        Some(k) => format!("{}, {}", version, k),
        None => version.to_string(),
    }
}

/// The kind of install this copy is, in words for the window (AppImage, Fedora package, Debian
/// package, Arch package, Windows); None for a copy built from the source. Shown even where the
/// copy can't update itself.
pub fn kind_words() -> Option<&'static str> {
    static KIND: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *KIND.get_or_init(|| find_kind().map(|h| h.words()))
}

/// The AppImage this copy runs from (APPIMAGE, which the AppImage's runtime sets).
fn appimage_path() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file())
}

/// The releases from GitHub's list (its JSON; drafts left out), each with this copy's file (the
/// asset whose name ends in `suffix`) when there is one.
pub fn parse_releases(json: &str, suffix: Option<&str>) -> Result<Vec<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub's answer couldn't be read.".to_string())?;
    let list = v.as_array().ok_or("GitHub's answer couldn't be read.")?;
    Ok(list.iter().filter(|r| r["draft"].as_bool() != Some(true)).filter_map(|r| parse_one(r, suffix).ok()).collect())
}

/// One release from GitHub's answer (its JSON).
#[cfg(test)]
fn parse_release(json: &str, suffix: Option<&str>) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub's answer couldn't be read.".to_string())?;
    parse_one(&v, suffix)
}

fn parse_one(v: &serde_json::Value, suffix: Option<&str>) -> Result<Release, String> {
    let tag = v["tag_name"].as_str().ok_or("GitHub's answer has no version in it.")?;
    let assets = v["assets"].as_array();
    let link = |name: &str| {
        let a = assets?.iter().find(|a| a["name"].as_str() == Some(name))?;
        Some((a["browser_download_url"].as_str()?.to_string(), a["size"].as_u64().unwrap_or(0)))
    };
    let file = suffix.and_then(|s| assets?.iter().filter_map(|a| a["name"].as_str()).find(|n| n.ends_with(s)).map(String::from));
    let download = file.as_deref().and_then(link);
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    // (a release GitHub marks as a pre-release is a beta, whatever its tag)
    let beta = v["prerelease"].as_bool() == Some(true) && !Version::parse(&version).is_beta();
    Ok(Release {
        version: if beta { format!("{}-beta.0", version) } else { version },
        tag: tag.to_string(),
        page: v["html_url"].as_str().unwrap_or_default().to_string(),
        asset: file.unwrap_or_default(),
        download,
        sums: link("SHA256SUMS").map(|s| s.0),
        signature: link("SHA256SUMS.minisig").map(|s| s.0),
    })
}

/// Whether version `a` comes after `b`: "1.10.0" after "1.9.2", "1.9" the same as "1.9.0", a
/// stable version after its betas.
pub fn newer(a: &str, b: &str) -> bool {
    Version::parse(a) > Version::parse(b)
}

/// This program's file, to start another copy of it. When the file was replaced while this copy
/// runs (an update, a new build), Linux calls the old one "… (deleted)", which isn't there: the
/// new one in its place is given.
pub fn this_program() -> std::io::Result<PathBuf> {
    std::env::current_exe().map(still_there)
}

fn still_there(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|p| p.strip_suffix(" (deleted)")).map(PathBuf::from) {
        Some(new) if !exe.exists() && new.exists() => new,
        _ => exe,
    }
}

/// Where a release's file is, and the signed checksums that vouch for it.
pub struct Source<'a> {
    pub url: &'a str,
    pub size: u64,
    pub sums_url: &'a str,
    pub sig_url: &'a str,
    pub tag: &'a str,
    pub asset: &'a str,
}

/// Downloads the release's file (`t` counts it; `t.cancel` stops it), checks it against the signed
/// checksums, and puts it in this copy's place, the way `how` says. Nothing unsigned, and nothing
/// whose checksum isn't the signed one, is ever put there. Gives the program to start.
pub fn install(release: &Release, how: &How, t: &Arc<Transfer>) -> Result<PathBuf, String> {
    let (Some((url, size)), Some(sums_url), Some(sig_url)) = (release.download.clone(), release.sums.clone(), release.signature.clone()) else {
        return Err("This version has no file for this copy, or isn't signed yet.".into());
    };
    let src = Source { url: &url, size, sums_url: &sums_url, sig_url: &sig_url, tag: &release.tag, asset: &release.asset };
    install_from(&src, how, signing_key(), Path::new(crate::update_pkg::PKEXEC), release.parsed() < Version::this_copy(), t)
}

/// The file and the signed checksums that vouch for it (the checksums, their signature, the file).
type Checked = (String, String, Vec<u8>);

fn fetch_checked(src: &Source, key: &str, t: &Arc<Transfer>) -> Result<Checked, String> {
    t.total.store(src.size, Ordering::Relaxed);
    let text = |link: &str, what: &str, most: u64| -> Result<String, String> {
        let mut s = String::new();
        web_get(link)?.into_reader().take(most).read_to_string(&mut s).map_err(|e| format!("{} couldn't be downloaded ({}).", what, e))?;
        Ok(s)
    };
    let sums = text(src.sums_url, "The list of checksums", 1 << 20)?;
    let sig = text(src.sig_url, "Its signature", 16 * 1024)?;
    verify_sums(sums.as_bytes(), &sig, src.tag, key)?;
    let want = checksum_of(&sums, src.asset).ok_or("The signed checksums don't list this file, so it wasn't installed.")?;
    let body = web_get(src.url)?.into_reader();
    let mut file = vec![];
    let read = Counting { inner: Box::new(body), t: t.clone() }.take(1 << 30).read_to_end(&mut file);
    if t.cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    read.map_err(|e| format!("The download broke off ({}).", e))?;
    if src.size > 0 && file.len() as u64 != src.size {
        return Err(format!("The download broke off ({} of {} bytes).", file.len(), src.size));
    }
    let got: String = Sha256::digest(&file).iter().map(|b| format!("{:02x}", b)).collect();
    if got != want {
        return Err("The download isn't the file the signed checksums name, so it wasn't installed.".into());
    }
    Ok((sums, sig, file))
}

/// `install`, with the key to check with, the password prompt's program and whether this is a
/// version lower than the installed one given.
pub fn install_from(src: &Source, how: &How, key: &str, pkexec: &Path, down: bool, t: &Arc<Transfer>) -> Result<PathBuf, String> {
    let (sums, sig, file) = fetch_checked(src, key, t)?;
    t.sent.store(src.size.max(t.sent.load(Ordering::Relaxed)), Ordering::Relaxed);
    match how {
        How::AppImage(target) => write_program(&file, target)?,
        How::Windows(exe) => crate::update_zip::swap_files(&file, exe)?,
        How::Package(kind, exe) => {
            // (the prompt can't be cancelled from here: it has its own Cancel)
            t.installing.store(true, Ordering::Relaxed);
            let p = crate::update_pkg::Package { kind: *kind, tag: src.tag, asset: src.asset, down, sums: sums.as_bytes(), signature: sig.as_bytes(), file: &file };
            let r = crate::update_pkg::install_as_root(exe, &p, pkexec);
            t.installing.store(false, Ordering::Relaxed);
            r?
        }
    }
    t.finishing.store(true, Ordering::Relaxed);
    Ok(how.program().to_path_buf())
}

/// Puts a program in place of `target`: written beside it, checked to be a program, made runnable,
/// then renamed over it.
pub fn write_program(data: &[u8], target: &Path) -> Result<(), String> {
    let dir = target.parent().ok_or("There's no folder to put it in.")?;
    let tmp = dir.join(format!(".{}.new", target.file_name().and_then(|n| n.to_str()).unwrap_or(PROGRAM)));
    let fail = |what: &str, e: &dyn std::fmt::Display| format!("{} ({}).", what, e);
    // a program for this kind of computer, not a page or a broken file
    if cfg!(target_os = "linux") && !data.starts_with(b"\x7fELF") {
        return Err("The download isn't a program for this computer.".into());
    }
    let written = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()
    })();
    if let Err(err) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(fail("The new version couldn't be written", &err));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, target).map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        fail("The new version couldn't take the old one's place", &err)
    })
}

#[cfg(test)]
pub mod tests_support {
    /// A throwaway key, for these tests only; and the checksums of two releases' files it signed
    /// (tag:v0.1.0-beta.5 and tag:v0.1.0), each listing the AppImage and a .deb.
    pub const TEST_KEY: &str = "RWSv43UJEv0/YZru0v+3CUfLlZX/XKcIU+7Lt8A4aVf1MaAZns/J5qjk";
    pub const IMAGE_BETA: &[u8] = b"\x7fELF fake appimage beta5";
    pub const IMAGE_STABLE: &[u8] = b"\x7fELF fake appimage stable";
    pub const SUMS_BETA: &str = "896cafc1723e99c42df0d1ee2f47ca66e0e062af82a3b309e344e8bc5ed48c5b  xcp-manager-0.1.0-x86_64.AppImage
9cfa1468c93fc18652e34a000f0c6614b0fa18f6f4887477ad9b0d36ca6a7eaa  xcp-manager_0.1.0_amd64.deb
";
    pub const SIG_BETA: &str = "untrusted comment: signature from minisign secret key
RUSv43UJEv0/YRdyfQK6BTMtJZs6eERifsfSQNTn6v51xAMcYjJKn2Dw1lJ6pKQXt1vbF21pVHbfU5CEa3p2qn/cIMxh/8+c3AE=
trusted comment: tag:v0.1.0-beta.5
m45R/h+w9fPBcWc583tavEG8PBHbREt6ekuFgu2djjmAvJuS7RCmAOEHA8aMBQGM1Ce9rB7jeobsb3aBHE/LCw==
";
    pub const SUMS_STABLE: &str = "21473f1f32b47b1f0067242436c6b0591df75608c1765f9ee30fb2d61555d587  xcp-manager-0.1.0-x86_64.AppImage
9cfa1468c93fc18652e34a000f0c6614b0fa18f6f4887477ad9b0d36ca6a7eaa  xcp-manager_0.1.0_amd64.deb
";
    pub const SIG_STABLE: &str = "untrusted comment: signature from minisign secret key
RUSv43UJEv0/YSylVHB1Ds2d9VRD3iuVmOZa5GlBdK30Yg+8FThTw+SsZVt/9ynYOGVUpE5TT6tJISmvWYwxO2cdJ7DC8bd5Vgo=
trusted comment: tag:v0.1.0
o5v7IHbRlSc1p9i/6xVzW2WAWFjRg1YOgoNbKZVjhyudB4HAbJ48E1SpVDkxjAwQPvjANYixCzOzSyOhK4LbCg==
";
}

#[cfg(test)]
mod tests {
    use super::tests_support::*;
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    /// Replaced while it runs, it's still found: by the file now in its place.
    #[test]
    fn the_kind_of_install_is_named_after_the_version() {
        let p = PathBuf::from("/x");
        assert_eq!(How::AppImage(p.clone()).words(), "AppImage");
        assert_eq!(How::Windows(p.clone()).words(), "Windows");
        assert_eq!(How::Package(Pkg::Rpm, p.clone()).words(), "Fedora package");
        assert_eq!(How::Package(Pkg::Deb, p.clone()).words(), "Debian package");
        assert_eq!(How::Package(Pkg::Arch, p).words(), "Arch package");
        assert_eq!(label("0.1.0 beta 7", Some("AppImage")), "0.1.0 beta 7, AppImage");
        // a copy built from the source says only its version
        assert_eq!(label("0.1.0 beta 7", None), "0.1.0 beta 7");
    }

    #[test]
    fn a_replaced_program_is_still_found() {
        let me = std::env::current_exe().unwrap();
        let old = PathBuf::from(format!("{} (deleted)", me.display()));
        assert_eq!((still_there(old), still_there(me.clone())), (me.clone(), me));
        let gone = PathBuf::from("/nowhere/xcp-manager (deleted)");
        assert_eq!(still_there(gone.clone()), gone);
    }

    #[test]
    fn only_web_pages_open() {
        assert!(web_page("https://docs.xenserver.com/en-us/xenserver/8/update"));
        assert!(web_page("HTTPS://github.com/x/y/releases/tag/v1.33.0"));
        for u in ["", "https://", "http://example.com", "file:///etc/passwd", "smb://nas/share", "ms-msdt:/id x", "https://a.com/x y", "https://a.com/\"x", "javascript:alert(1)", "ééééééééé"] {
            assert!(!web_page(u), "{}", u);
        }
    }

    #[test]
    fn versions() {
        assert!(newer("1.9.0", "1.8.0"));
        assert!(newer("1.10.0", "1.9.2"));
        assert!(newer("v2.0", "1.99.99"));
        assert!(!newer("1.8.0", "1.8.0"));
        assert!(!newer("1.8", "1.8.0"));
        assert!(!newer("1.7.9", "1.8.0"));
        // betas: by number, before their stable version, after the stable one before
        assert!(newer("0.1.0-beta.4", "0.1.0-beta.3"));
        assert!(newer("0.1.0-beta.10", "0.1.0-beta.9"));
        assert!(newer("0.1.0", "0.1.0-beta.4"));
        assert!(!newer("0.1.0-beta.4", "0.1.0"));
        assert!(newer("0.2.0-beta.1", "0.1.0"));
        assert!(!newer("0.1.0-beta.4", "0.1.0-beta.4"));
        assert_eq!(words("v0.1.0-beta.4"), "0.1.0 beta 4");
        assert_eq!(words("0.1.0"), "0.1.0");
    }

    fn release(tag: &str) -> Release {
        Release { version: tag.trim_start_matches('v').into(), tag: tag.into(), ..Default::default() }
    }

    fn choose(tags: &[&str], current: &str, betas: bool) -> String {
        match pick(tags.iter().map(|t| release(t)).collect(), &Version::parse(current), betas) {
            Found::Offer(r) => format!("offer {}", r.tag),
            Found::Current => "current".into(),
            Found::NoStable => "no stable".into(),
        }
    }

    #[test]
    fn which_version_is_offered() {
        // a beta, betas on: the next beta
        assert_eq!(choose(&["v0.1.0-beta.5", "v0.1.0-beta.4", "v0.1.0-beta.3"], "0.1.0-beta.4", true), "offer v0.1.0-beta.5");
        assert_eq!(choose(&["v0.1.0-beta.4", "v0.1.0-beta.3"], "0.1.0-beta.4", true), "current");
        // a beta, betas on: the stable version, once it's out
        assert_eq!(choose(&["v0.1.0", "v0.1.0-beta.5"], "0.1.0-beta.4", true), "offer v0.1.0");
        // a beta, betas on, with a beta of the next version already out
        assert_eq!(choose(&["v0.2.0-beta.1", "v0.1.0"], "0.1.0-beta.4", true), "offer v0.2.0-beta.1");
        // a beta, betas off, no stable version yet: it stays
        assert_eq!(choose(&["v0.1.0-beta.5", "v0.1.0-beta.4"], "0.1.0-beta.4", false), "no stable");
        // a beta, betas off: back to the last stable version, newer or older
        assert_eq!(choose(&["v0.1.0", "v0.1.0-beta.5"], "0.1.0-beta.4", false), "offer v0.1.0");
        assert_eq!(choose(&["v0.1.0", "v0.2.0-beta.1"], "0.2.0-beta.1", false), "offer v0.1.0");
        // stable, betas off: only a newer stable version; never a beta
        assert_eq!(choose(&["v0.2.0-beta.1", "v0.1.0"], "0.1.0", false), "current");
        assert_eq!(choose(&["v0.2.0", "v0.2.0-beta.1", "v0.1.0"], "0.1.0", false), "offer v0.2.0");
        // stable, betas on: the next beta of a later version
        assert_eq!(choose(&["v0.2.0-beta.1", "v0.1.0"], "0.1.0", true), "offer v0.2.0-beta.1");
        // (and it's not taken back to an older one)
        assert_eq!(choose(&["v0.1.0", "v0.0.9"], "0.2.0", false), "current");
        assert_eq!(choose(&[], "0.1.0", true), "current");
    }

    #[test]
    fn releases_from_github() {
        let json = r#"[{"tag_name":"v0.1.0-beta.4","prerelease":true,"draft":false,"html_url":"https://github.com/x/y/releases/tag/v0.1.0-beta.4",
            "assets":[{"name":"other.zip","size":1,"browser_download_url":"https://e/other.zip"},
                      {"name":"xcp-manager-0.1.0-x86_64.AppImage","size":9540306,"browser_download_url":"https://e/a.AppImage"},
                      {"name":"SHA256SUMS","size":900,"browser_download_url":"https://e/SHA256SUMS"},
                      {"name":"SHA256SUMS.minisig","size":300,"browser_download_url":"https://e/SHA256SUMS.minisig"}]},
            {"tag_name":"v0.9.0","prerelease":false,"draft":true,"assets":[]},
            {"tag_name":"v0.0.5","prerelease":false,"draft":false,"assets":[]}]"#;
        let r = parse_releases(json, Some("-x86_64.AppImage")).unwrap();
        // (the draft is left out)
        assert_eq!(r.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v0.1.0-beta.4", "v0.0.5"]);
        assert_eq!(r[0].version, "0.1.0-beta.4");
        assert_eq!(r[0].download, Some(("https://e/a.AppImage".to_string(), 9540306)));
        assert_eq!((r[0].sums.as_deref(), r[0].signature.as_deref()), (Some("https://e/SHA256SUMS"), Some("https://e/SHA256SUMS.minisig")));
        assert!(r[0].installable() && !r[1].installable());
        // a copy that isn't an AppImage has nothing to download: the page is offered
        let r = parse_releases(json, None).unwrap();
        assert!(r[0].download.is_none() && !r[0].installable());
        // (another kind of computer's file isn't taken)
        assert!(parse_releases(json, Some("-aarch64.AppImage")).unwrap()[0].download.is_none());
        assert!(parse_release("{}", None).is_err());
        // GitHub's own mark of a pre-release counts, whatever the tag says
        let r = parse_release(r#"{"tag_name":"v0.3.0","prerelease":true,"assets":[]}"#, None).unwrap();
        assert!(r.parsed().is_beta());
    }

    const NAME: &str = "xcp-manager-0.1.0-x86_64.AppImage";

    #[test]
    fn only_signed_checksums_are_taken() {
        assert_eq!(verify_sums(SUMS_BETA.as_bytes(), SIG_BETA, "v0.1.0-beta.5", TEST_KEY), Ok(()));
        // changed after it was signed
        let e = verify_sums(format!("{}x", SUMS_BETA).as_bytes(), SIG_BETA, "v0.1.0-beta.5", TEST_KEY).unwrap_err();
        assert!(e.contains("doesn't match"), "{}", e);
        // signed, but for another release: an old release's files passed off as a new one's
        let e = verify_sums(SUMS_STABLE.as_bytes(), SIG_STABLE, "v0.1.0-beta.5", TEST_KEY).unwrap_err();
        assert!(e.contains("signed as 'tag:v0.1.0'"), "{}", e);
        assert!(verify_sums(SUMS_STABLE.as_bytes(), SIG_STABLE, "v0.1.0", TEST_KEY).is_ok());
        // another key's signature (anyone can make one), and no signature, and no key
        assert!(verify_sums(SUMS_BETA.as_bytes(), SIG_BETA, "v0.1.0-beta.5", "RWTbqdqi5sxmL8iylA+BcRPhBEvGUD4NhoHtHUikXlMhypuoDMvzfSVH").is_err());
        assert!(verify_sums(SUMS_BETA.as_bytes(), "not a signature", "v0.1.0-beta.5", TEST_KEY).is_err());
        assert!(verify_sums(SUMS_BETA.as_bytes(), SIG_BETA, "v0.1.0-beta.5", "").is_err());
        // the app's own key is a good one, and doesn't take the throwaway key's signature
        assert!(minisign_verify::PublicKey::from_base64(SIGNING_KEY).is_ok());
        assert!(verify_sums(SUMS_BETA.as_bytes(), SIG_BETA, "v0.1.0-beta.5", SIGNING_KEY).is_err());
    }

    #[test]
    fn checksums_are_found_by_name() {
        let h = checksum_of(SUMS_STABLE, NAME).unwrap();
        assert_eq!(h.len(), 64);
        assert!(checksum_of(SUMS_STABLE, "xcp-manager-0.1.0-aarch64.AppImage").is_none());
        assert!(checksum_of("not a list", NAME).is_none());
        assert_eq!(checksum_of(&format!("{}  *{}\n", h, NAME), NAME), Some(h));
    }

    /// A pretend release server on this computer: what each path answers (body, and how many bytes
    /// of it to send before hanging up). Ends when dropped.
    struct Server {
        port: u16,
        stop: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Server {
        fn start(files: Vec<(&'static str, Vec<u8>, Option<usize>)>) -> Server {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let s = stop.clone();
            std::thread::spawn(move || {
                while !s.load(Ordering::Relaxed) {
                    let Ok((mut c, _)) = listener.accept() else {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        continue;
                    };
                    c.set_nonblocking(false).unwrap();
                    let mut req = [0u8; 2048];
                    let n = c.read(&mut req).unwrap_or(0);
                    let path = String::from_utf8_lossy(&req[..n]).split_whitespace().nth(1).unwrap_or("/").to_string();
                    match files.iter().find(|f| f.0 == path) {
                        Some((_, body, cut)) => {
                            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                            let _ = c.write_all(&body[..cut.unwrap_or(body.len()).min(body.len())]);
                        }
                        None => {
                            let _ = write!(c, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        }
                    }
                }
            });
            Server { port, stop }
        }

        fn url(&self, path: &str) -> String {
            format!("http://127.0.0.1:{}{}", self.port, path)
        }
    }

    impl Drop for Server {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xcpm-update-{}-{}", name, std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Installs `image` over a file holding "old", as release `tag` whose checksums and signature
    /// the server has; what happened, and the file after.
    fn try_install(name: &str, server: &Server, tag: &str, size: u64) -> (Result<(), String>, Vec<u8>) {
        let dir = scratch(name);
        let target = dir.join("xcp-manager.AppImage");
        std::fs::write(&target, b"old").unwrap();
        let t = Arc::new(Transfer::default());
        let (url, sums, sig) = (server.url("/image"), server.url("/sums"), server.url("/sig"));
        let src = Source { url: &url, size, sums_url: &sums, sig_url: &sig, tag, asset: NAME };
        let how = How::AppImage(target.clone());
        let r = install_from(&src, &how, TEST_KEY, Path::new("/nonexistent"), false, &t).map(|p| assert_eq!(p, target));
        let after = std::fs::read(&target).unwrap();
        assert!(!dir.join(".xcp-manager.AppImage.new").exists(), "a half-written file was left");
        let _ = std::fs::remove_dir_all(&dir);
        (r, after)
    }

    fn release_server(sums: &str, sig: &str, image: &[u8], cut: Option<usize>) -> Server {
        Server::start(vec![("/sums", sums.as_bytes().to_vec(), None), ("/sig", sig.as_bytes().to_vec(), None), ("/image", image.to_vec(), cut)])
    }

    /// A real update of one AppImage by a newer one: stable to a beta, a beta to the stable
    /// release (the way back), and a beta to the next beta.
    #[test]
    fn an_update_takes_the_place_of_the_old_one() {
        let beta = release_server(SUMS_BETA, SIG_BETA, IMAGE_BETA, None);
        let (r, after) = try_install("beta", &beta, "v0.1.0-beta.5", IMAGE_BETA.len() as u64);
        assert_eq!(r, Ok(()));
        assert_eq!(after, IMAGE_BETA);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = scratch("mode");
            let target = dir.join("a.AppImage");
            write_program(IMAGE_BETA, &target).unwrap();
            assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o755);
            let _ = std::fs::remove_dir_all(&dir);
        }
        let stable = release_server(SUMS_STABLE, SIG_STABLE, IMAGE_STABLE, None);
        let (r, after) = try_install("stable", &stable, "v0.1.0", IMAGE_STABLE.len() as u64);
        assert_eq!((r, after.as_slice()), (Ok(()), IMAGE_STABLE));
    }

    #[test]
    fn a_bad_download_leaves_the_old_one() {
        // the stable release's signed files offered as the beta's
        let passed_off = release_server(SUMS_STABLE, SIG_STABLE, IMAGE_STABLE, None);
        let (r, after) = try_install("passed", &passed_off, "v0.1.0-beta.5", IMAGE_STABLE.len() as u64);
        assert!(r.unwrap_err().contains("signed as 'tag:v0.1.0'"));
        assert_eq!(after, b"old");
        // signed checksums, but another file than they name
        let other: &[u8] = b"\x7fELF something else entirely";
        let swapped = release_server(SUMS_BETA, SIG_BETA, other, None);
        let (r, after) = try_install("swapped", &swapped, "v0.1.0-beta.5", other.len() as u64);
        assert!(r.unwrap_err().contains("isn't the file the signed checksums name"));
        assert_eq!(after, b"old");
        // checksums changed after signing
        let tampered = release_server(&SUMS_BETA.replace('8', "9"), SIG_BETA, IMAGE_BETA, None);
        let (r, after) = try_install("tampered", &tampered, "v0.1.0-beta.5", IMAGE_BETA.len() as u64);
        assert!(r.unwrap_err().contains("doesn't match"));
        assert_eq!(after, b"old");
        // no signature at the link
        let unsigned = Server::start(vec![("/sums", SUMS_BETA.as_bytes().to_vec(), None), ("/image", IMAGE_BETA.to_vec(), None)]);
        let (r, after) = try_install("unsigned", &unsigned, "v0.1.0-beta.5", IMAGE_BETA.len() as u64);
        assert!(r.is_err());
        assert_eq!(after, b"old");
        // a download that stops part way
        let cut = release_server(SUMS_BETA, SIG_BETA, IMAGE_BETA, Some(10));
        let (r, after) = try_install("cut", &cut, "v0.1.0-beta.5", IMAGE_BETA.len() as u64);
        assert!(r.unwrap_err().contains("broke off"));
        assert_eq!(after, b"old");
        // a signed file that isn't a program
        let page = b"<html>not found</html>".to_vec();
        let sums = format!("{}  {}\n", crate::pins::fingerprint(&page), NAME);
        assert!(verify_sums(sums.as_bytes(), SIG_BETA, "v0.1.0-beta.5", TEST_KEY).is_err());
        let dir = scratch("page");
        let target = dir.join("a.AppImage");
        std::fs::write(&target, b"old").unwrap();
        if cfg!(target_os = "linux") {
            assert!(write_program(&page, &target).is_err());
            assert_eq!(std::fs::read(&target).unwrap(), b"old");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Run by the container tests, not by `cargo test`: a real update of the package installed on
    /// this computer (/usr/bin/xcp-manager), through a pretend password prompt (XCPM_E2E_PKEXEC) and
    /// the real package manager. Everything it needs comes from XCPM_E2E_* (see the container
    /// test script); the key is the one this build was made with (XCPM_TEST_KEY).
    #[test]
    #[ignore]
    #[cfg(unix)]
    fn real_package_update() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{} is not set", k));
        let kind = match var("XCPM_E2E_KIND").as_str() {
            "rpm" => Pkg::Rpm,
            "deb" => Pkg::Deb,
            _ => Pkg::Arch,
        };
        let dir = PathBuf::from(var("XCPM_E2E_DIR"));
        let (tag, asset, expect) = (var("XCPM_E2E_TAG"), var("XCPM_E2E_ASSET"), var("XCPM_E2E_EXPECT"));
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap_or_default();
        let image = read(&asset);
        let server = Server::start(vec![("/sums", read("SHA256SUMS"), None), ("/sig", read("SHA256SUMS.minisig"), None), ("/image", image.clone(), None)]);
        let (url, sums, sig) = (server.url("/image"), server.url("/sums"), server.url("/sig"));
        let src = Source { url: &url, size: image.len() as u64, sums_url: &sums, sig_url: &sig, tag: &tag, asset: &asset };
        let how = How::Package(kind, PathBuf::from("/usr/bin/xcp-manager"));
        let r = install_from(&src, &how, signing_key(), Path::new(&var("XCPM_E2E_PKEXEC")), var("XCPM_E2E_DOWN") == "1", &Arc::new(Transfer::default()));
        println!("RESULT: {:?}", r);
        match (expect.as_str(), r) {
            ("ok", Ok(p)) => assert_eq!(p, PathBuf::from("/usr/bin/xcp-manager")),
            ("ok", Err(e)) => panic!("expected it to install: {}", e),
            (_, Ok(_)) => panic!("expected an error with '{}'", expect),
            (want, Err(e)) => assert!(e.contains(want), "'{}' not in '{}'", want, e),
        }
    }

    /// Container tests: the program the package installed is found as the package's.
    #[test]
    #[ignore]
    #[cfg(unix)]
    fn real_package_owner() {
        let want = match std::env::var("XCPM_E2E_KIND").unwrap().as_str() {
            "rpm" => Pkg::Rpm,
            "deb" => Pkg::Deb,
            _ => Pkg::Arch,
        };
        assert_eq!(Pkg::owning(Path::new("/usr/bin/xcp-manager")), Some(want));
        assert_eq!(Pkg::owning(Path::new("/bin/sh")), None);
        assert_eq!(Pkg::owning(Path::new("/nonexistent/xcp-manager")), None);
    }

    /// Container test: run from inside a real AppImage (its runtime sets APPIMAGE), this copy finds
    /// itself, takes the next AppImage from a pretend release server and replaces its own file.
    #[test]
    #[ignore]
    #[cfg(target_os = "linux")]
    fn real_appimage_update() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{} is not set", k));
        let how = how().expect("this copy should know it is an AppImage");
        let me = PathBuf::from(var("APPIMAGE")).canonicalize().unwrap();
        assert_eq!(how, How::AppImage(me.clone()));
        assert!(how.suffix().unwrap().ends_with("-x86_64.AppImage"));
        let dir = PathBuf::from(var("XCPM_E2E_DIR"));
        let (tag, asset) = (var("XCPM_E2E_TAG"), var("XCPM_E2E_ASSET"));
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        let image = read(&asset);
        let server = Server::start(vec![("/sums", read("SHA256SUMS"), None), ("/sig", read("SHA256SUMS.minisig"), None), ("/image", image.clone(), None)]);
        let (url, sums, sig) = (server.url("/image"), server.url("/sums"), server.url("/sig"));
        let src = Source { url: &url, size: image.len() as u64, sums_url: &sums, sig_url: &sig, tag: &tag, asset: &asset };
        let went = install_from(&src, &how, signing_key(), Path::new("/nonexistent"), false, &Arc::new(Transfer::default()));
        println!("RESULT: {:?}", went);
        assert_eq!(went, Ok(me));
    }
}
