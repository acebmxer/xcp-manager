//! The terminal's saved logins. What is secret (the password, an imported key and its passphrase)
//! lives in the system's keychain, in one entry for an address and a username (secrets.rs). The
//! app's own file `terminal_logins`, in its settings folder, holds only which logins there are
//! (address, username, whether with a key), newest used first, to offer them: no secret is in it.

use serde_json::{json, Value};
use std::path::Path;

/// The file's name.
const FILE: &str = "terminal_logins";

/// A saved login, as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub address: String,
    pub user: String,
    /// Saved with a key.
    pub key: bool,
}

impl Saved {
    fn to_json(&self) -> Value {
        json!({"address": self.address, "user": self.user, "key": self.key})
    }

    fn from_json(v: &Value) -> Option<Saved> {
        Some(Saved { address: v.get("address")?.as_str()?.into(), user: v.get("user")?.as_str()?.into(), key: v.get("key").and_then(Value::as_bool).unwrap_or(false) })
    }
}

/// What the keychain keeps for a login: each part may be missing.
#[derive(Clone, Default)]
pub struct Secrets {
    pub password: String,
    pub private: String,
    pub public: Option<String>,
    pub passphrase: String,
}

impl Secrets {
    fn to_json(&self) -> String {
        json!({"password": self.password, "private": self.private, "public": self.public, "passphrase": self.passphrase}).to_string()
    }

    /// Reads what `to_json` wrote (a part that's missing is empty).
    fn from_json(text: &str) -> Option<Secrets> {
        let v: Value = serde_json::from_str(text).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        Some(Secrets { password: s("password"), private: s("private"), public: v.get("public").and_then(Value::as_str).map(String::from), passphrase: s("passphrase") })
    }
}

/// The keychain's name for the logins of `address`: apart from the servers' own logins.
fn keychain_host(address: &str) -> String {
    format!("ssh:{}", address)
}

/// Keeps `secrets` in the keychain for `user` at `address`, and the login in the list (first).
pub fn save(address: &str, user: &str, secrets: &Secrets) -> Result<(), String> {
    crate::secrets::save_long(&keychain_host(address), user, &secrets.to_json())?;
    if let Some(f) = list_file() {
        let _ = put(&f, Saved { address: address.into(), user: user.into(), key: !secrets.private.is_empty() });
    }
    Ok(())
}

/// What the keychain has for `user` at `address`.
pub fn load(address: &str, user: &str) -> Option<Secrets> {
    let json = crate::secrets::load_long(&keychain_host(address), user)?;
    Secrets::from_json(&json)
}

/// Removes the login from the keychain and the list.
pub fn forget(address: &str, user: &str) {
    crate::secrets::forget_long(&keychain_host(address), user);
    if let Some(f) = list_file() {
        let _ = remove(&f, address, user);
    }
}

/// Notes that the login was used now (it goes first), if it's saved.
pub fn used(address: &str, user: &str) {
    if let Some(f) = list_file() {
        let mut all = read(&f);
        if let Some(i) = all.iter().position(|s| s.address == address && s.user == user) {
            let s = all.remove(i);
            let _ = put(&f, s);
        }
    }
}

/// The saved logins at `address`, the last used first.
pub fn at(address: &str) -> Vec<Saved> {
    list_file().map(|f| read(&f)).unwrap_or_default().into_iter().filter(|s| s.address == address).collect()
}

fn list_file() -> Option<std::path::PathBuf> {
    crate::app::config_dir().map(|d| d.join(FILE))
}

fn read(file: &Path) -> Vec<Saved> {
    let Some(Value::Array(all)) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()) else { return vec![] };
    all.iter().filter_map(Saved::from_json).collect()
}

fn write(file: &Path, all: &[Saved]) -> Result<(), String> {
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let all: Vec<Value> = all.iter().map(Saved::to_json).collect();
    std::fs::write(file, serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// `login` first in the list (once only).
fn put(file: &Path, login: Saved) -> Result<(), String> {
    let mut all = read(file);
    all.retain(|s| !(s.address == login.address && s.user == login.user));
    all.insert(0, login);
    write(file, &all)
}

fn remove(file: &Path, address: &str, user: &str) -> Result<(), String> {
    let mut all = read(file);
    all.retain(|s| !(s.address == address && s.user == user));
    write(file, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(a: &str, u: &str, key: bool) -> Saved {
        Saved { address: a.into(), user: u.into(), key }
    }

    #[test]
    fn the_list_has_the_last_used_first_and_each_login_once() {
        let dir = std::env::temp_dir().join(format!("svm-logins-{}", std::process::id()));
        let f = dir.join("terminal_logins");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read(&f).is_empty());
        put(&f, saved("10.0.0.5", "root", false)).unwrap();
        put(&f, saved("10.0.0.5", "nick", true)).unwrap();
        put(&f, saved("10.0.0.6", "root", false)).unwrap();
        assert_eq!(read(&f).iter().map(|s| (s.address.as_str(), s.user.as_str())).collect::<Vec<_>>(), [("10.0.0.6", "root"), ("10.0.0.5", "nick"), ("10.0.0.5", "root")]);
        // (saved again: first, and not twice)
        put(&f, saved("10.0.0.5", "root", true)).unwrap();
        let all = read(&f);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], saved("10.0.0.5", "root", true));
        remove(&f, "10.0.0.5", "nick").unwrap();
        assert_eq!(read(&f).len(), 2);
        // (a damaged file is an empty list)
        std::fs::write(&f, "not json").unwrap();
        assert!(read(&f).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_list_holds_no_secret_and_the_secrets_come_back_whole() {
        let s = Secrets { password: crate::test_support::opaque("pw"), private: "KEYTEXT\nline2\n".into(), public: Some("ssh-ed25519 AAAA".into()), passphrase: crate::test_support::opaque("pp") };
        let back = Secrets::from_json(&s.to_json()).unwrap();
        assert_eq!((back.password.as_str(), back.private.as_str(), back.public.as_deref(), back.passphrase.as_str()), ("pw", "KEYTEXT\nline2\n", Some("ssh-ed25519 AAAA"), "pp"));
        // (an older or partial entry still reads)
        let partial = Secrets::from_json("{\"password\":\"x\"}").unwrap();
        assert_eq!(partial.password, "x");
        assert!(partial.private.is_empty());
        // (the list's text has the address, the user and a flag, nothing else)
        assert_eq!(saved("10.0.0.5", "root", true).to_json().to_string(), "{\"address\":\"10.0.0.5\",\"key\":true,\"user\":\"root\"}");
        assert_eq!(keychain_host("10.0.0.5"), "ssh:10.0.0.5");
    }

    /// In this system's real keychain (run by hand, in a session that has one unlocked):
    /// cargo test -- --ignored a_key_with_no_password
    /// A login with a key and no password, the key as long as a real one, comes back whole.
    #[test]
    #[ignore]
    fn a_key_with_no_password_is_saved_and_comes_back_whole() {
        let dir = std::env::temp_dir().join(format!("svm-logins-real-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let private = format!("{}\n", crate::sshkey::fake_private_key("b3BlbnNzaC1rZXktdjEAAAAABG5vbmU\n".repeat(60).trim_end()));
        let s = Secrets { password: String::new(), private: private.clone(), public: Some("ssh-ed25519 AAAA test\n".into()), passphrase: String::new() };
        save("10.9.9.9", "keytest", &s).unwrap();
        assert_eq!(at("10.9.9.9"), [Saved { address: "10.9.9.9".into(), user: "keytest".into(), key: true }]);
        let back = load("10.9.9.9", "keytest").expect("the keychain gave nothing back");
        assert_eq!(back.private, private);
        assert_eq!(back.public.as_deref(), Some("ssh-ed25519 AAAA test\n"));
        forget("10.9.9.9", "keytest");
        assert!(load("10.9.9.9", "keytest").is_none() && at("10.9.9.9").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
