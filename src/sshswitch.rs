//! A server's SSH, switched on for the moment some work needs it and off again after. XCP-ng 9 has
//! it off by default; its API (host.enable_ssh, host.disable_ssh, host.set_ssh_enabled_timeout)
//! switches it, for a login that may. Whole disks and beta updates use SSH, and both go through
//! `with_ssh`.

use crate::conn::Connection;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::time::Duration;

/// The longest the server's own timeout can be set to (2 days).
const MOST: i64 = 172_800;
/// More than the work is given, so the server's own timeout never ends it first.
const SLACK: i64 = 300;

/// Runs `work` (what uses SSH on server `host`, called `name`, taking up to `limit`) with SSH
/// switched on, if it's off and the app may switch it. It's switched off again however `work`
/// ends (an error, a stop, a lost connection, a panic), and the server's SSH timeout is put back.
/// While it's on, that timeout is `limit` and a little more, so a server the app lost goes back
/// to off by itself.
///
/// SSH already on: nothing is touched, and it stays on. A server that can't be switched (an older
/// version, a login that may not) gets `work` as it is, which tells what's wrong as before.
///
/// Along with `work`'s result, what to tell the user when SSH couldn't be switched off again.
pub fn with_ssh<T>(conn: &dyn Connection, host: &str, name: &str, limit: Duration, work: impl FnOnce() -> T) -> (T, Option<String>) {
    if conn.ssh_enabled(host) != Some(false) {
        return (work(), None);
    }
    let Ok(old) = conn.ssh_timeout(host) else { return (work(), None) };
    if conn.ssh_set(host, true, (limit.as_secs() as i64 + SLACK).min(MOST)).is_err() {
        return (work(), None);
    }
    let done = catch_unwind(AssertUnwindSafe(work));
    let left = conn.ssh_set(host, false, old).err().map(|e| {
        format!("SSH is still switched on on {}: switching it off failed ({}). Switch it off on its console: systemctl disable --now sshd", name, e.message())
    });
    match done {
        Ok(v) => (v, left),
        Err(p) => resume_unwind(p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn::DemoConnection;

    fn demo(ssh: Option<bool>) -> DemoConnection {
        let c = DemoConnection::new();
        c.set_demo_ssh("host-b", ssh);
        c
    }
    const LIMIT: Duration = Duration::from_secs(60);

    #[test]
    fn it_is_on_for_the_work_and_off_again() {
        let c = demo(Some(false));
        let (seen, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || c.ssh_enabled("host-b"));
        assert_eq!((seen, left), (Some(true), None));
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
        assert_eq!(c.ssh_log(), ["host-b on 360", "host-b off 0"]);
    }

    #[test]
    fn it_goes_off_when_the_work_fails_or_panics() {
        let c = demo(Some(false));
        let (r, _) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || Err::<(), _>("lost"));
        assert_eq!(r, Err("lost"));
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
        let p = catch_unwind(AssertUnwindSafe(|| with_ssh(&c, "host-b", "demo-host-02", LIMIT, || panic!("boom"))));
        assert!(p.is_err());
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
    }

    #[test]
    fn ssh_already_on_is_left_on_and_untouched() {
        let c = demo(Some(true));
        let (_, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || ());
        assert_eq!(left, None);
        assert_eq!(c.ssh_enabled("host-b"), Some(true));
        assert!(c.ssh_log().is_empty());
    }

    #[test]
    fn a_server_that_cant_be_switched_gets_the_work_as_it_is() {
        let c = demo(None);
        let (seen, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || 7);
        assert_eq!((seen, left), (7, None));
        assert!(c.ssh_log().is_empty());
    }

    #[test]
    fn a_refusal_to_switch_on_runs_the_work_as_it_is() {
        let c = demo(Some(false));
        c.ssh_refuse("host-b", "on");
        let (ran, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || true);
        assert_eq!((ran, left), (true, None));
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
    }

    #[test]
    fn a_failure_to_switch_off_is_told_with_the_servers_name() {
        let c = demo(Some(false));
        c.ssh_refuse("host-b", "off");
        let (_, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || ());
        let said = left.unwrap();
        assert!(said.starts_with("SSH is still switched on on demo-host-02"), "{}", said);
        assert_eq!(c.ssh_enabled("host-b"), Some(true));
    }

    #[test]
    fn looking_at_disks_works_with_ssh_switched_on_for_it_and_not_without() {
        let c = demo(Some(false));
        assert_eq!(c.look_at_disks("host-b", "Lone", &|| false), Err("SSH is turned off on it.".to_string()));
        let (r, left) = with_ssh(&c, "host-b", "demo-host-02", LIMIT, || c.look_at_disks("host-b", "Ltwo", &|| false));
        assert_eq!((r, left), (Ok(()), None));
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
    }

    #[test]
    fn the_timeout_never_passes_two_days() {
        let c = demo(Some(false));
        with_ssh(&c, "host-b", "demo-host-02", Duration::from_secs(10_000_000), || ());
        assert_eq!(c.ssh_log()[0], "host-b on 172800");
    }
}
