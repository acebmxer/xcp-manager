//! Commands run on another machine over SSH, logging in with a password, through the system's own
//! `ssh`: Proxmox's disks are read that way (convert/proxmox.rs), and a server's own disks looked
//! for (wholedisk.rs).

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The environment variables that make this app answer `ssh`'s password question (see main.rs).
pub const ASKPASS: &str = "SVM_ASKPASS";
pub const ASKPASS_SECRET: &str = "SVM_ASKPASS_SECRET";

/// How long `run` waits for its command.
const RUN_LIMIT: Duration = Duration::from_secs(60);

/// Runs `remote` on `host` with the system's ssh, logging in with the password: ssh asks this
/// same program for it (SSH_ASKPASS), which prints it from its environment. The machine's key is
/// taken the first time and checked after (in `known`, a file of the app's own).
pub fn spawn(host: &str, user: &str, password: &str, remote: &str, known: &str) -> Result<Child, String> {
    crate::conn::may_change().map_err(|e| e.message())?;
    let exe = crate::update::this_program().map_err(|e| format!("Can't find this program to answer ssh: {}", e))?;
    let known = crate::convert::proxmox::config_file(known).map(|p| {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        p.display().to_string()
    });
    let mut c = Command::new("ssh");
    c.args(["-T", "-o", "StrictHostKeyChecking=accept-new", "-o", "ConnectTimeout=15", "-o", "ServerAliveInterval=30", "-o", "NumberOfPasswordPrompts=1"]);
    c.args(["-o", "PubkeyAuthentication=no", "-o", "PreferredAuthentications=password,keyboard-interactive"]);
    if let Some(k) = known {
        c.arg("-o").arg(format!("UserKnownHostsFile={}", k));
    }
    // (after "--", an address starting with "-" can't be taken for one of ssh's options)
    c.arg("-l").arg(user).arg("--").arg(host).arg(remote);
    c.env("SSH_ASKPASS", exe).env("SSH_ASKPASS_REQUIRE", "force").env(ASKPASS, "1").env(ASKPASS_SECRET, password);
    if std::env::var_os("DISPLAY").is_none() {
        c.env("DISPLAY", ":0");
    }
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "This computer has no ssh program (OpenSSH).".to_string() } else { format!("ssh couldn't start: {}", e) })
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

fn why(err: &str, got: &str, known: &str) -> String {
    let said = err.lines().filter(|l| !l.trim().is_empty() && !l.contains("Warning: Permanently added")).last().unwrap_or(got).trim();
    if err.contains("Host key verification failed") || err.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        format!("Its SSH key isn't the one seen before. If it was reinstalled, remove its line from {} in the app's settings folder.", known)
    } else if said.contains("Permission denied") {
        "Over SSH the password isn't right, or root may not log in with a password (PermitRootLogin).".into()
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
    let mut child = spawn(host, user, password, remote, known)?;
    drop(child.stdin.take());
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if stop() || began.elapsed() > RUN_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("It took too long over SSH.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("ssh: {}", e)),
        }
    };
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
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
    fn reasons() {
        let w = |err: &str| why(err, "", "servers_known_hosts");
        assert_eq!(w("ssh: connect to host 10.0.0.1 port 22: Connection refused\n"), "SSH is turned off on it.");
        assert_eq!(w("ssh: connect to host 10.0.0.1 port 22: Connection timed out\n"), "It doesn't answer over SSH.");
        assert!(w("Warning: Permanently added '10.0.0.1' (ED25519) to the list of known hosts.\nroot@10.0.0.1: Permission denied (publickey,password).\n").contains("password isn't right"));
        // (a changed key also ends in "Permission denied": the password was never sent)
        assert!(w("@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nroot@10.0.0.1: Permission denied (publickey).\n").contains("servers_known_hosts"));
        assert_eq!(w("Warning: Permanently added '10.0.0.1' (ED25519) to the list of known hosts.\n"), "SSH gave nothing back.");
    }
}
