//! Saved passwords. They live in the system's keychain (Secret Service on Linux, such as GNOME
//! Keyring, KWallet or KeePassXC; Credential Manager on Windows; Keychain on macOS), never in the
//! app's own files. Every call may wait on the keychain (it can ask to be unlocked), so the app
//! makes them from background threads.

const SERVICE: &str = "xcp-manager";

fn entry(host: &str, user: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("{}@{}", user, host))
}

/// Whether there's a keychain to keep passwords in.
pub fn available() -> bool {
    match entry("keychain-check", "xcp-manager").and_then(|e| e.get_password()) {
        Ok(_) | Err(keyring::Error::NoEntry) => true,
        Err(_) => false,
    }
}

pub fn load(host: &str, user: &str) -> Option<String> {
    entry(host, user).ok().and_then(|e| e.get_password().ok())
}

pub fn save(host: &str, user: &str, password: &str) -> Result<(), String> {
    entry(host, user).and_then(|e| e.set_password(password)).map_err(|e| e.to_string())
}

pub fn forget(host: &str, user: &str) {
    if let Ok(e) = entry(host, user) {
        let _ = e.delete_credential();
    }
}

/// The most characters one keychain entry takes here (Windows' Credential Manager holds about 1,280).
const CHUNK: usize = 800;

/// `text` in pieces of at most `size` characters.
fn pieces(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    chars.chunks(size).map(|c| c.iter().collect()).collect()
}

/// The name of piece `n` of a long text saved under `user`.
fn piece_user(user: &str, n: usize) -> String {
    format!("{}#{}", user, n)
}

/// Saves a text that may be long (an SSH key) in pieces, the number of them last: the text is
/// whole or not there.
pub fn save_long(host: &str, user: &str, text: &str) -> Result<(), String> {
    forget_long(host, user);
    let parts = pieces(text, CHUNK);
    for (n, p) in parts.iter().enumerate() {
        save(host, &piece_user(user, n), p)?;
    }
    save(host, user, &parts.len().to_string())
}

/// What `save_long` saved.
pub fn load_long(host: &str, user: &str) -> Option<String> {
    let n: usize = load(host, user)?.parse().ok()?;
    (0..n).map(|i| load(host, &piece_user(user, i))).collect::<Option<Vec<_>>>().map(|p| p.concat())
}

/// Removes what `save_long` saved (and what's left of a save that didn't finish).
pub fn forget_long(host: &str, user: &str) {
    let n: usize = load(host, user).and_then(|n| n.parse().ok()).unwrap_or(0);
    for i in 0..n {
        forget(host, &piece_user(user, i));
    }
    forget(host, user);
}

#[cfg(test)]
mod tests {
    /// Writes, reads and forgets a throwaway entry in this system's real keychain:
    /// cargo test -- --ignored keychain_round_trip
    #[test]
    #[ignore]
    fn keychain_round_trip() {
        assert!(super::available(), "no keychain on this system");
        let (host, user) = ("keychain-test.invalid", "test-user");
        let pw = crate::test_support::opaque("s3cret pässwörd");
        super::save(host, user, &pw).unwrap();
        assert_eq!(super::load(host, user).as_deref(), Some(pw.as_str()));
        super::forget(host, user);
        assert_eq!(super::load(host, user), None);
    }

    #[test]
    fn a_long_text_goes_in_pieces_that_make_it_again() {
        let text: String = "abcé".repeat(700);
        let parts = super::pieces(&text, super::CHUNK);
        assert!(parts.len() > 1 && parts.iter().all(|p| p.chars().count() <= super::CHUNK));
        assert_eq!(parts.concat(), text);
        assert!(super::pieces("", super::CHUNK).is_empty());
        assert_eq!(super::piece_user("root", 2), "root#2");
    }
}
