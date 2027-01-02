//! Commands run on another machine over SSH, logging in with a password, through the system's own
//! `ssh`: a server's own disks are looked for that way (wholedisk.rs).

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The environment variables that make this app answer `ssh`'s password question (see main.rs).
pub const ASKPASS: &str = "SVM_ASKPASS";
pub const ASKPASS_SECRET: &str = "SVM_ASKPASS_SECRET";
/// What ssh's passphrase question (for a key) is answered with.
pub const ASKPASS_PASSPHRASE: &str = "SVM_ASKPASS_PASSPHRASE";

/// What this program answers to ssh's question `prompt`: the passphrase for the question about a
/// key's, else the password (each from the environment `login` made).
pub fn answer(prompt: &str) -> Option<String> {
    let var = if prompt.to_lowercase().contains("passphrase") { ASKPASS_PASSPHRASE } else { ASKPASS_SECRET };
    std::env::var(var).ok()
}

/// How long `run` waits for its command.
const RUN_LIMIT: Duration = Duration::from_secs(60);

/// What every ssh of this app is started with, whether it runs a command (`spawn`) or is a
/// terminal (terminal.rs): its options, and the environment that makes ssh ask this same program
/// for the password (SSH_ASKPASS), which prints it from its environment, so it never is on a
/// command line. The machine's key is taken the first time and checked after (in `known`, a file
/// of the app's own). Refused while View only is on.
///
/// With a `key` (its files made by sshkey.rs; `passphrase` is its passphrase, "" for none) ssh tries
/// that key first, and the password after it if there is one; without, only the password.
pub fn login(password: &str, passphrase: &str, key: Option<&crate::sshkey::TempKey>, known: &str) -> Result<(Vec<String>, Vec<(String, String)>), String> {
    crate::conn::may_change().map_err(|e| e.message())?;
    let exe = crate::update::this_program().map_err(|e| format!("Can't find this program to answer ssh: {}", e))?;
    let mut args: Vec<String> = ["-o", "StrictHostKeyChecking=accept-new", "-o", "ConnectTimeout=15", "-o", "ServerAliveInterval=30", "-o", "NumberOfPasswordPrompts=1"].iter().map(|a| a.to_string()).collect();
    match key {
        Some(k) => {
            args.extend(["-o", "PreferredAuthentications=publickey,password,keyboard-interactive"].iter().map(|a| a.to_string()));
            args.extend(k.ssh_args());
        }
        None => args.extend(["-o", "PubkeyAuthentication=no", "-o", "PreferredAuthentications=password,keyboard-interactive"].iter().map(|a| a.to_string())),
    }
    if let Some(k) = known_hosts(known) {
        args.push("-o".into());
        args.push(format!("UserKnownHostsFile={}", k.display()));
    }
    let mut env = vec![
        ("SSH_ASKPASS".to_string(), exe.display().to_string()),
        ("SSH_ASKPASS_REQUIRE".to_string(), "force".to_string()),
        (ASKPASS.to_string(), "1".to_string()),
        (ASKPASS_SECRET.to_string(), password.to_string()),
        (ASKPASS_PASSPHRASE.to_string(), passphrase.to_string()),
    ];
    if std::env::var_os("DISPLAY").is_none() {
        env.push(("DISPLAY".to_string(), ":0".to_string()));
    }
    Ok((args, env))
}

/// The app's own file of machines' keys called `known`, its folder made.
pub fn known_hosts(known: &str) -> Option<std::path::PathBuf> {
    let p = crate::app::config_dir()?.join(known);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    Some(p)
}

/// The file called `name` (`.exe` added on Windows) in a folder of the PATH, if there is one.
pub fn on_path(name: &str) -> Option<std::path::PathBuf> {
    let file = if cfg!(windows) && !name.ends_with(".exe") { format!("{}.exe", name) } else { name.to_string() };
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(&file)).find(|f| f.is_file()))
}

/// The text ssh says when it can't start: no ssh program, or what the system said.
pub fn not_started(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        NO_SSH.to_string()
    } else {
        format!("ssh couldn't start: {}", e)
    }
}

/// What's said where this computer has no ssh.
pub const NO_SSH: &str = "This computer has no ssh program (OpenSSH).";

/// Runs `remote` on `host` with the system's ssh, logging in with the password (see `login`).
pub fn spawn(host: &str, user: &str, password: &str, remote: &str, known: &str) -> Result<Child, String> {
    let (args, env) = login(password, "", None, known)?;
    let mut c = Command::new("ssh");
    c.arg("-T").args(args);
    // (after "--", an address starting with "-" can't be taken for one of ssh's options)
    c.arg("-l").arg(user).arg("--").arg(host).arg(remote);
    c.envs(env);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.spawn().map_err(|e| not_started(&e))
}

/// Why an ssh command gave nothing usable (`got`: what it gave), from what it said on stderr.
/// The process is ended.
pub fn why_failed(child: &mut Child, got: &str, known: &str) -> String {
    let _ = child.kill();
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let _ = child.wait();
    why(&err, got, known)
}

pub fn why(err: &str, got: &str, known: &str) -> String {
    let said = err.lines().filter(|l| !l.trim().is_empty() && !l.contains("Warning: Permanently added")).last().unwrap_or(got).trim();
    if err.contains("Host key verification failed") || err.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        format!("Its SSH key isn't the one seen before. If it was reinstalled, remove its line from {} in the app's settings folder.", known)
    } else if said.contains("Permission denied") {
        "Over SSH the login wasn't accepted: the password isn't right, the key isn't one it knows (or its passphrase isn't right), or root may not log in that way (PermitRootLogin).".into()
    } else if said.contains("Connection refused") {
        "SSH is turned off on it.".into()
    } else if said.contains("timed out") {
        "It doesn't answer over SSH.".into()
    } else if said.is_empty() {
        "SSH gave nothing back.".into()
    } else {
        format!("SSH said: {}", said)
    }
}

/// Runs a short command and gives what it printed. Ended early once `stop` says so, or after a
/// minute.
pub fn run(host: &str, user: &str, password: &str, remote: &str, known: &str, stop: &dyn Fn() -> bool) -> Result<String, String> {
    run_for(host, user, password, remote, known, stop, RUN_LIMIT)
}

/// Like `run`, for a command that takes as long as `limit`. What it prints is read as it comes
/// (a long one fills the pipe, and ssh would wait for it to be emptied).
pub fn run_for(host: &str, user: &str, password: &str, remote: &str, known: &str, stop: &dyn Fn() -> bool, limit: Duration) -> Result<String, String> {
    let mut child = spawn(host, user, password, remote, known)?;
    drop(child.stdin.take());
    let reader = child.stdout.take().map(|mut o| {
        std::thread::spawn(move || {
            let mut out = String::new();
            let mut buf = vec![];
            let _ = o.read_to_end(&mut buf);
            out.push_str(&String::from_utf8_lossy(&buf));
            out
        })
    });
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if stop() || began.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("It took too long over SSH.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("ssh: {}", e)),
        }
    };
    let out = reader.and_then(|t| t.join().ok()).unwrap_or_default();
    if status.success() {
        Ok(out)
    } else {
        Err(why_failed(&mut child, &out, known))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passphrase_question_gets_the_passphrase_and_any_other_the_password() {
        std::env::set_var(ASKPASS_SECRET, "the-password");
        std::env::set_var(ASKPASS_PASSPHRASE, "the-passphrase");
        assert_eq!(answer("Enter passphrase for key '/run/user/1000/xcpm-key-1-ab/id': ").as_deref(), Some("the-passphrase"));
        assert_eq!(answer("root@10.0.0.5's password: ").as_deref(), Some("the-password"));
        std::env::remove_var(ASKPASS_SECRET);
        std::env::remove_var(ASKPASS_PASSPHRASE);
        assert_eq!(answer("Enter passphrase for key"), None);
    }

    #[test]
    fn reasons() {
        let w = |err: &str| why(err, "", "servers_known_hosts");
        assert_eq!(w("ssh: connect to host 10.0.0.1 port 22: Connection refused\n"), "SSH is turned off on it.");
        assert_eq!(w("ssh: connect to host 10.0.0.1 port 22: Connection timed out\n"), "It doesn't answer over SSH.");
        assert!(w("Warning: Permanently added '10.0.0.1' (ED25519) to the list of known hosts.\nroot@10.0.0.1: Permission denied (publickey,password).\n").contains("password isn't right"));
        // (a changed key also ends in "Permission denied": the password was never sent)
        assert!(w("@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nroot@10.0.0.1: Permission denied (publickey).\n").contains("servers_known_hosts"));
        assert_eq!(w("Warning: Permanently added '10.0.0.1' (ED25519) to the list of known hosts.\n"), "SSH gave nothing back.");
    }

    /// A long install prints more than a pipe holds: it is read as it comes, and the end is
    /// known from yum's exit code, which a dropped connection (ssh exits 255) never gives.
    #[cfg(unix)]
    #[test]
    fn a_long_output_is_read_and_a_dropped_connection_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("svm-fake-ssh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("ssh");
        std::fs::write(&fake, "#!/bin/sh\ncase \"$*\" in *DROP*) head -c 70000 /dev/zero | tr '\\0' x; echo; echo 'Connection to 10.0.0.1 closed by remote host.' >&2; exit 255;; esac\nhead -c 300000 /dev/zero | tr '\\0' x; echo\necho SVM_EXIT=0\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default());
        std::env::set_var("PATH", path);
        let ok = run_for("10.0.0.1", "root", &crate::test_support::password(), "yum update", "known", &|| false, Duration::from_secs(20)).unwrap();
        assert!(ok.len() > 300_000 && crate::beta::exit_code(&ok) == Some(0));
        let lost = run_for("10.0.0.1", "root", &crate::test_support::password(), "DROP", "known", &|| false, Duration::from_secs(20)).unwrap_err();
        assert!(lost.contains("closed by remote host"), "{}", lost);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
