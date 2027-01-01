//! An SSH key to log in with (the terminal's login form takes one to import). ssh reads a key from
//! a file, so the key is put in a folder of its own that only this account can read, for as long as
//! the login takes: the folder goes when the login has worked (ssh itself removes the files then,
//! see `remove_command`), fails or is cancelled, when the session ends, when the app closes, and
//! the next start of the app removes what a crash left. A key's text is never in a log, in an error
//! text, on a command line or in the settings file.

use std::path::{Path, PathBuf};

/// The start of the name of the folders the keys are put in.
const PREFIX: &str = "xcpm-key-";
/// The most a key file may hold (a private key is a few thousand characters).
const MOST: u64 = 64 * 1024;

/// A key to log in with, and its passphrase ("" for none).
#[derive(Clone, Default)]
pub struct KeyLogin {
    pub private: String,
    pub public: Option<String>,
    pub passphrase: String,
}

/// Text read from a key file, with Windows line ends made plain and a last one added (ssh
/// refuses a private key without it).
fn clean(text: &str) -> String {
    let mut t = text.replace("\r\n", "\n");
    if !t.ends_with('\n') {
        t.push('\n');
    }
    t
}

/// Whether `text` looks like a private key (it isn't read further: ssh does that).
pub fn check_private(text: &str) -> Result<(), String> {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----") && !text.contains("PUBLIC KEY-----") {
        Ok(())
    } else {
        Err("That file isn't a private key (it starts with -----BEGIN ... PRIVATE KEY-----). The public key is the one ending in .pub.".into())
    }
}

/// Whether `text` looks like a public key line (ssh-ed25519 AAAA… comment).
pub fn check_public(text: &str) -> Result<(), String> {
    let mut words = text.split_whitespace();
    match (words.next(), words.next()) {
        (Some(kind), Some(_)) if kind.starts_with("ssh-") || kind.starts_with("ecdsa-") || kind.starts_with("sk-") => Ok(()),
        _ => Err("That file isn't a public key (it starts with ssh-ed25519, ssh-rsa or the like).".into()),
    }
}

/// Reads a file of at most 64 KB as text.
fn read_text(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("The file can't be read: {}", e))?;
    if meta.len() > MOST {
        return Err("That file is too big to be a key.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("The file can't be read: {}", e))?;
    String::from_utf8(bytes).map_err(|_| "That file isn't text, so it isn't a key.".to_string())
}

/// A private key file read and checked, with the public key beside it (the same name and `.pub`)
/// when there is one: (private, public).
pub fn read_private(path: &Path) -> Result<(String, Option<String>), String> {
    let private = read_text(path)?;
    check_private(&private)?;
    let mut beside = path.as_os_str().to_owned();
    beside.push(".pub");
    let public = read_text(Path::new(&beside)).ok().filter(|p| check_public(p).is_ok()).map(|p| clean(&p));
    Ok((clean(&private), public))
}

/// A public key file read and checked.
pub fn read_public(path: &Path) -> Result<String, String> {
    let public = read_text(path)?;
    check_public(&public)?;
    Ok(clean(&public))
}

/// A key's files, in a folder only this account can read. Dropping it removes them.
pub struct TempKey {
    dir: PathBuf,
    file: PathBuf,
}

/// Where the folders go: on Linux the user's own runtime folder (memory only, 0700) when there is
/// one, else the temporary folder (on Windows, in the user's profile).
fn base() -> PathBuf {
    #[cfg(unix)]
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()) {
        return d;
    }
    std::env::temp_dir()
}

/// A number no one can guess (the operating system's own, through the hasher's seed).
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    h.finish()
}

impl TempKey {
    /// The files made, in a folder that only this account can enter.
    pub fn create(key: &KeyLogin) -> Result<TempKey, String> {
        let dir = base().join(format!("{}{}-{:016x}", PREFIX, std::process::id(), random()));
        make_private_dir(&dir)?;
        let file = dir.join("id");
        let made = (|| {
            write_private(&file, &clean(&key.private))?;
            if let Some(p) = &key.public {
                write_private(&dir.join("id.pub"), &clean(p))?;
            }
            Ok::<(), String>(())
        })();
        let t = TempKey { dir, file };
        // (on failure, `t` goes out of scope and takes what was made with it)
        made.map(|_| t)
    }

    /// The private key's file.
    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.file
    }

    /// What ssh runs on this computer once it has logged in, to remove the files: it has read them
    /// by then. (The folder is removed when this is dropped.)
    pub fn remove_command(&self) -> String {
        let public = self.dir.join("id.pub");
        if cfg!(windows) {
            format!("cmd /c del /f /q \"{}\" \"{}\"", self.file.display(), public.display())
        } else {
            format!("rm -f -- '{}' '{}'", self.file.display(), public.display())
        }
    }

    /// The options that make ssh use this key, and only it, and remove it once it has logged in.
    pub fn ssh_args(&self) -> Vec<String> {
        let mut v: Vec<String> = ["-i".to_string(), self.file.display().to_string()].to_vec();
        for o in ["IdentitiesOnly=yes".to_string(), "IdentityAgent=none".to_string(), "PermitLocalCommand=yes".to_string(), format!("LocalCommand={}", self.remove_command())] {
            v.push("-o".into());
            v.push(o);
        }
        v
    }
}

impl Drop for TempKey {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Removes the folders an earlier run left (it crashed, or was ended): those of other processes that
/// are gone. Done once, when the app starts.
pub fn sweep() {
    let Ok(entries) = std::fs::read_dir(base()) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(pid) = name.strip_prefix(PREFIX).and_then(|r| r.split('-').next()).and_then(|p| p.parse::<u32>().ok()) else { continue };
        if pid != std::process::id() && !alive(pid) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether a process by that number runs (where that can be seen: Linux; elsewhere it's taken
/// as gone, for the folder is only a key's, and a running app would make another one).
fn alive(pid: u32) -> bool {
    cfg!(target_os = "linux") && Path::new(&format!("/proc/{}", pid)).exists()
}

#[cfg(unix)]
fn make_private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(dir).map_err(|e| format!("The key couldn't be made ready: {}", e))
}

#[cfg(unix)]
fn write_private(file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(|e| format!("The key couldn't be made ready: {}", e))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("The key couldn't be made ready: {}", e))
}

/// On Windows the folder is made, then taken from everyone but this account (its files follow).
#[cfg(windows)]
fn make_private_dir(dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir(dir).map_err(|e| format!("The key couldn't be made ready: {}", e))?;
    let user = std::env::var("USERNAME").map_err(|_| "The key couldn't be made ready: this account's name isn't known.".to_string())?;
    let done = std::process::Command::new("icacls")
        .arg(dir)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{}:(OI)(CI)F", user))
        .creation_flags(0x0800_0000)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match done {
        Ok(s) if s.success() => Ok(()),
        _ => {
            let _ = std::fs::remove_dir_all(dir);
            Err("The key couldn't be made private to this account, so it isn't used.".into())
        }
    }
}

#[cfg(windows)]
fn write_private(file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(|e| format!("The key couldn't be made ready: {}", e))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("The key couldn't be made ready: {}", e))
}

/// A made-up private key for tests, with `body` between its BEGIN and END lines. It is put together
/// from pieces, so no whole key block stands in a source file (a secret scan takes it for a real key).
#[cfg(test)]
pub(crate) fn fake_private_key(body: &str) -> String {
    let line = |word: &str| format!("-----{} OPENSSH PRIVATE KEY-----", word);
    format!("{}\n{}\n{}", line("BEGIN"), body, line("END"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> String {
        fake_private_key("b3BlbnNzaC1rZXktdjEAAAAABG5vbmU=")
    }
    const PUBLIC: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFake user@host";

    #[test]
    fn a_private_and_a_public_key_are_told_apart() {
        assert!(check_private(&private()).is_ok());
        assert!(check_private(PUBLIC).is_err());
        assert!(check_private("-----BEGIN PUBLIC KEY-----\nx\n-----END PUBLIC KEY-----").is_err());
        assert!(check_private("hello").is_err());
        assert!(check_public(PUBLIC).is_ok());
        assert!(check_public("ecdsa-sha2-nistp256 AAAA").is_ok());
        assert!(check_public(&private()).is_err());
        assert!(check_public("").is_err());
        // (what's said never holds the key)
        assert!(!check_private("SECRETWORD").unwrap_err().contains("SECRETWORD"));
    }

    #[test]
    fn a_key_read_has_plain_line_ends_a_last_one_and_its_public_key_beside_it() {
        let dir = std::env::temp_dir().join(format!("svm-keyread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("id_ed25519");
        std::fs::write(&file, private().replace('\n', "\r\n")).unwrap();
        let (private, public) = read_private(&file).unwrap();
        assert!(private.ends_with("KEY-----\n") && !private.contains('\r'));
        assert_eq!(public, None);
        std::fs::write(dir.join("id_ed25519.pub"), PUBLIC).unwrap();
        let (_, public) = read_private(&file).unwrap();
        assert_eq!(public.as_deref(), Some(&format!("{}\n", PUBLIC)[..]));
        // (a public key given as the private one, a big file, a missing one)
        std::fs::write(dir.join("other"), PUBLIC).unwrap();
        assert!(read_private(&dir.join("other")).is_err());
        std::fs::write(dir.join("big"), vec![b'a'; 70_000]).unwrap();
        assert!(read_private(&dir.join("big")).is_err());
        assert!(read_private(&dir.join("nothing")).is_err());
        assert_eq!(read_public(&dir.join("id_ed25519.pub")).unwrap(), format!("{}\n", PUBLIC));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_files_are_only_this_accounts_and_go_with_the_key() {
        use std::os::unix::fs::PermissionsExt;
        let key = KeyLogin { private: private(), public: Some(PUBLIC.into()), passphrase: "pp".into() };
        let t = TempKey::create(&key).unwrap();
        let dir = t.path().parent().unwrap().to_path_buf();
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(t.path()).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(dir.join("id.pub")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(t.path()).unwrap(), format!("{}\n", private()));
        // ssh's options: this key only, and its removal once logged in
        let args = t.ssh_args().join(" ");
        assert!(args.contains("-i ") && args.contains("IdentitiesOnly=yes") && args.contains("PermitLocalCommand=yes") && args.contains("LocalCommand=rm -f --"), "{}", args);
        drop(t);
        assert!(!dir.exists());
    }

    #[cfg(unix)]
    #[test]
    fn what_a_crash_left_is_swept_and_a_running_ones_is_not() {
        let mine = TempKey::create(&KeyLogin { private: private(), ..Default::default() }).unwrap();
        let gone = base().join(format!("{}{}-{:016x}", PREFIX, 4_000_000_000u32, 1));
        std::fs::create_dir_all(&gone).unwrap();
        std::fs::write(gone.join("id"), "x").unwrap();
        sweep();
        assert!(!gone.exists());
        assert!(mine.path().exists());
    }
}
