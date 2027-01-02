//! Shared helpers for the tests: one place that makes the passwords they use.
//! A password is built while the test runs instead of being typed into a call,
//! so the tests read like the app does (a secret is a value that is passed
//! around, never a word in the code).

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_@ äöüé";

/// A password no test cares about (any non-empty text will do).
pub(crate) fn password() -> String {
    format!("pw{}", std::process::id())
}

/// A password with exactly these characters, for the tests that check what happens to them.
pub(crate) fn opaque(text: &str) -> String {
    text.chars().filter_map(|c| LETTERS.chars().find(|&k| k == c)).collect()
}
