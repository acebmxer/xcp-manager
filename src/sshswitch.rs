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
    with_ssh_unless(conn, host, name, limit, &|| false, work)
}

/// `with_ssh`, but SSH is left as it is when `by_hand` says, once `work` is done: somebody switched it
/// on or off by hand meanwhile, and that stands.
fn with_ssh_unless<T>(conn: &dyn Connection, host: &str, name: &str, limit: Duration, by_hand: &dyn Fn() -> bool, work: impl FnOnce() -> T) -> (T, Option<String>) {
    if conn.ssh_enabled(host) != Some(false) {
        return (work(), None);
    }
    let Ok(old) = conn.ssh_timeout(host) else { return (work(), None) };
    if conn.ssh_set(host, true, (limit.as_secs() as i64 + SLACK).min(MOST)).is_err() {
        return (work(), None);
    }
    let done = catch_unwind(AssertUnwindSafe(work));
    if by_hand() {
        return match done {
            Ok(v) => (v, None),
            Err(p) => resume_unwind(p),
        };
    }
    let left = conn.ssh_set(host, false, old).err().map(|e| {
        format!("SSH is still switched on on {}: switching it off failed ({}). Switch it off on its console: systemctl disable --now sshd", name, e.message())
    });
    match done {
        Ok(v) => (v, left),
        Err(p) => resume_unwind(p),
    }
}

/// The timeouts servers had before `switch_for_a_while` set its limit, by server: put back when SSH is
/// switched off by hand, so the limit doesn't stay on the server for later.
static TIMEOUTS_BEFORE: std::sync::Mutex<Vec<(String, i64)>> = std::sync::Mutex::new(Vec::new());

fn remember_timeout(host: &str, timeout: i64) {
    if let Ok(mut l) = TIMEOUTS_BEFORE.lock() {
        if !l.iter().any(|(h, _)| h == host) {
            l.push((host.to_string(), timeout));
        }
    }
}

fn forget_timeout(host: &str) -> Option<i64> {
    let mut l = TIMEOUTS_BEFORE.lock().ok()?;
    let at = l.iter().position(|(h, _)| h == host)?;
    Some(l.remove(at).1)
}

/// Switches SSH on (staying on till it's switched off: no timeout) or off on server `host`, called
/// `name`, by hand, and says what happened for the Activities list.
pub fn switch_by_hand(conn: &dyn Connection, host: &str, name: &str, on: bool) -> Note {
    // (on with no limit: a limit from before is gone; off puts the timeout back as it was before a
    // limit was set, or leaves it as it is)
    let before = forget_timeout(host);
    switch(conn, host, name, on, if on { Ok(0) } else { before.map_or_else(|| conn.ssh_timeout(host), Ok) }, "")
}

/// Switches SSH on for `limit` (the server's own timeout then switches it off) for something that
/// is left to run by itself, such as another program, and says what happened. The timeout it had is
/// put back when SSH is switched off by hand.
pub fn switch_for_a_while(conn: &dyn Connection, host: &str, name: &str, limit: Duration) -> Note {
    let secs = (limit.as_secs() as i64).min(MOST);
    let old = conn.ssh_timeout(host);
    if let Ok(o) = &old {
        remember_timeout(host, *o);
    }
    let note = switch(conn, host, name, true, old.map(|_| secs), &format!(" (it switches off by itself after {})", how_long(limit)));
    if note.failed {
        forget_timeout(host);
    }
    note
}

/// "1 hour", "30 minutes".
pub fn how_long(d: Duration) -> String {
    let mins = d.as_secs() / 60;
    let (n, unit) = if mins >= 60 && mins % 60 == 0 { (mins / 60, "hour") } else { (mins.max(1), "minute") };
    format!("{} {}{}", n, unit, if n == 1 { "" } else { "s" })
}

fn switch(conn: &dyn Connection, host: &str, name: &str, on: bool, timeout: Result<i64, crate::conn::ApiError>, more: &str) -> Note {
    let word = if on { "on" } else { "off" };
    match timeout.and_then(|t| conn.ssh_set(host, on, t)) {
        Ok(()) => Note { text: format!("SSH was switched {} on {}{}", word, name, more), failed: false },
        Err(e) => Note { text: format!("SSH couldn't be switched {} on {}: {}", word, name, e.message()), failed: true },
    }
}

/// What a `Hold` says happened, for the Activities list.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    /// It didn't go as it should (SSH is still on).
    pub failed: bool,
}

/// A server's SSH kept on for as long as this is held (a terminal open on it), through `with_ssh`
/// in a thread of its own: SSH is switched on if it was off, and off again when the hold is dropped
/// (the terminal ended or closed, or its login cancelled). While it's on, the server's own timeout
/// (`limit` and a little more) switches it off should the app be lost.
pub struct Hold {
    ready: std::sync::mpsc::Receiver<()>,
    is_ready: bool,
    /// Dropping it lets the thread go on to switch SSH off.
    _release: std::sync::mpsc::Sender<()>,
    /// SSH was switched by hand while this was held: the thread leaves it as it is.
    by_hand: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Hold {
    /// Starts switching SSH on for `host` (called `name`) if it's off; `wake` is called when something
    /// is new (it's ready, or it's off again); `say` gets what happened, for the Activities list (it
    /// goes on being called after the hold is dropped: SSH is switched off then).
    pub fn start(conn: std::sync::Arc<dyn Connection>, host: String, name: String, limit: Duration, wake: impl Fn() + Send + 'static, say: impl Fn(Note) + Send + 'static) -> Hold {
        let (ready_tx, ready) = std::sync::mpsc::channel();
        let (release, release_rx) = std::sync::mpsc::channel::<()>();
        let say = move |text: String, failed: bool| say(Note { text, failed });
        let by_hand = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let hand = by_hand.clone();
        std::thread::spawn(move || {
            let was_off = conn.ssh_enabled(&host) == Some(false);
            let (_, left) = with_ssh_unless(conn.as_ref(), &host, &name, limit, &|| hand.load(std::sync::atomic::Ordering::Relaxed), || {
                if was_off && conn.ssh_enabled(&host) == Some(true) {
                    say(format!("SSH was switched on on {} for a terminal", name), false);
                }
                let _ = ready_tx.send(());
                wake();
                let _ = release_rx.recv();
            });
            match left {
                Some(why) => say(why, true),
                None if was_off && !hand.load(std::sync::atomic::Ordering::Relaxed) => say(format!("SSH was switched off again on {}", name), false),
                None => {}
            }
            wake();
        });
        Hold { ready, is_ready: false, _release: release, by_hand }
    }

    /// SSH was switched on or off by hand: it stays as it is when this is dropped.
    pub fn switched_by_hand(&self) {
        self.by_hand.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether SSH has been switched on (or there was nothing to switch): a login may start.
    pub fn ready(&mut self) -> bool {
        if !self.is_ready {
            self.is_ready = self.ready.try_recv().is_ok();
        }
        self.is_ready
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

    /// Collects what a hold says.
    #[derive(Clone, Default)]
    struct Notes(std::sync::Arc<std::sync::Mutex<Vec<Note>>>);
    impl Notes {
        fn saver(&self) -> impl Fn(Note) + Send + 'static {
            let mine = self.0.clone();
            move |n| mine.lock().unwrap().push(n)
        }
        fn take(&self) -> Vec<Note> {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }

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

    #[test]
    fn a_hold_keeps_ssh_on_till_it_is_let_go_and_says_what_it_did() {
        let c = std::sync::Arc::new(demo(Some(false)));
        let notes = Notes::default();
        let mut h = Hold::start(c.clone(), "host-b".into(), "demo-host-02".into(), LIMIT, || {}, notes.saver());
        let began = std::time::Instant::now();
        while !h.ready() {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(c.ssh_enabled("host-b"), Some(true));
        drop(h);
        while c.ssh_enabled("host-b") != Some(false) {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        let said: Vec<String> = notes.take().into_iter().map(|n| n.text).collect();
        assert_eq!(said, ["SSH was switched on on demo-host-02 for a terminal", "SSH was switched off again on demo-host-02"]);
        assert_eq!(c.ssh_log(), ["host-b on 360", "host-b off 0"]);
    }

    #[test]
    fn a_hold_on_a_server_with_ssh_already_on_touches_nothing_and_says_nothing() {
        let c = std::sync::Arc::new(demo(Some(true)));
        let notes = Notes::default();
        let mut h = Hold::start(c.clone(), "host-b".into(), "demo-host-02".into(), LIMIT, || {}, notes.saver());
        let began = std::time::Instant::now();
        while !h.ready() {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(h);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(c.ssh_enabled("host-b"), Some(true));
        assert!(c.ssh_log().is_empty());
    }

    #[test]
    fn a_hold_dropped_before_the_login_starts_switches_it_off_again() {
        let c = std::sync::Arc::new(demo(Some(false)));
        let notes = Notes::default();
        let h = Hold::start(c.clone(), "host-b".into(), "demo-host-02".into(), LIMIT, || {}, notes.saver());
        drop(h);
        let began = std::time::Instant::now();
        while c.ssh_log().len() < 2 {
            assert!(began.elapsed() < Duration::from_secs(5), "{:?}", c.ssh_log());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(c.ssh_enabled("host-b"), Some(false));
    }

    #[test]
    fn a_hold_tells_when_switching_off_failed() {
        let c = std::sync::Arc::new(demo(Some(false)));
        c.ssh_refuse("host-b", "off");
        let notes = Notes::default();
        let mut h = Hold::start(c.clone(), "host-b".into(), "demo-host-02".into(), LIMIT, || {}, notes.saver());
        let began = std::time::Instant::now();
        while !h.ready() {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(h);
        let mut said = vec![];
        while said.iter().all(|n: &Note| !n.failed) {
            assert!(began.elapsed() < Duration::from_secs(5), "{:?}", said);
            std::thread::sleep(Duration::from_millis(5));
            said.extend(notes.take());
        }
        assert!(said.last().unwrap().text.starts_with("SSH is still switched on on demo-host-02"));
    }

    #[test]
    fn by_hand_it_is_switched_on_for_good_and_off_and_each_says_so() {
        let c = demo(Some(false));
        let on = switch_by_hand(&c, "host-b", "demo-host-02", true);
        assert_eq!(on, Note { text: "SSH was switched on on demo-host-02".into(), failed: false });
        assert_eq!(c.ssh_enabled("host-b"), Some(true));
        let off = switch_by_hand(&c, "host-b", "demo-host-02", false);
        assert_eq!(off, Note { text: "SSH was switched off on demo-host-02".into(), failed: false });
        // (on: no timeout, so it stays on; off: the timeout as it was)
        assert_eq!(c.ssh_log(), ["host-b on 0", "host-b off 0"]);
        c.ssh_refuse("host-b", "on");
        let no = switch_by_hand(&c, "host-b", "demo-host-02", true);
        assert!(no.failed && no.text.starts_with("SSH couldn't be switched on on demo-host-02: "), "{}", no.text);
    }

    #[test]
    fn a_switch_by_hand_while_held_stands_when_the_hold_ends() {
        for by_hand_on in [false, true] {
            let c = std::sync::Arc::new(demo(Some(false)));
            let notes = Notes::default();
            let mut h = Hold::start(c.clone(), "host-b".into(), "demo-host-02".into(), LIMIT, || {}, notes.saver());
            let began = std::time::Instant::now();
            while !h.ready() {
                assert!(began.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(5));
            }
            // (the terminal's SSH is on; somebody switches it by hand, off or on)
            h.switched_by_hand();
            switch_by_hand(c.as_ref(), "host-b", "demo-host-02", by_hand_on);
            drop(h);
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(c.ssh_enabled("host-b"), Some(by_hand_on), "by hand {}", by_hand_on);
            // (the hold didn't switch it off again, and doesn't say it did)
            assert!(!notes.take().iter().any(|n| n.text.contains("switched off again")));
            assert_eq!(c.ssh_log().len(), 2, "{:?}", c.ssh_log());
        }
    }

    #[test]
    fn a_switch_for_a_while_has_its_limit_and_says_so_and_off_by_hand_puts_the_timeout_back() {
        let c = demo(None);
        *c.ssh_timeout_now.lock().unwrap() = 300;
        let on = switch_for_a_while(&c, "host-t1", "demo-host-02", Duration::from_secs(3600));
        assert_eq!(on, Note { text: "SSH was switched on on demo-host-02 (it switches off by itself after 1 hour)".into(), failed: false });
        assert_eq!(c.ssh_timeout("host-t1").unwrap(), 3600);
        // (a second one while the first still holds doesn't take the limit for the timeout it had)
        switch_for_a_while(&c, "host-t1", "demo-host-02", Duration::from_secs(3600));
        switch_by_hand(&c, "host-t1", "demo-host-02", false);
        assert_eq!(c.ssh_log(), ["host-t1 on 3600", "host-t1 on 3600", "host-t1 off 300"]);
        assert_eq!(c.ssh_timeout("host-t1").unwrap(), 300, "the timeout is put back, the limit doesn't stay on the server");
    }

    #[test]
    fn a_switch_on_by_hand_after_a_limited_one_has_no_limit_left_to_switch_it_off() {
        let c = demo(None);
        *c.ssh_timeout_now.lock().unwrap() = 300;
        switch_for_a_while(&c, "host-t2", "demo-host-02", Duration::from_secs(3600));
        switch_by_hand(&c, "host-t2", "demo-host-02", true);
        assert_eq!(c.ssh_timeout("host-t2").unwrap(), 0, "no timeout: it stays on");
        // (and off by hand later keeps what is there now, not the timeout from before the limit)
        switch_by_hand(&c, "host-t2", "demo-host-02", false);
        assert_eq!(c.ssh_log(), ["host-t2 on 3600", "host-t2 on 0", "host-t2 off 0"]);
    }

    #[test]
    fn a_limited_switch_that_fails_says_why_and_leaves_nothing_behind() {
        let c = demo(None);
        c.ssh_refuse("host-t3", "on");
        let no = switch_for_a_while(&c, "host-t3", "demo-host-02", Duration::from_secs(3600));
        assert!(no.failed && no.text.starts_with("SSH couldn't be switched on on demo-host-02: "), "{}", no.text);
        assert_eq!(forget_timeout("host-t3"), None);
    }

    #[test]
    fn how_long_is_said_in_words() {
        assert_eq!(how_long(Duration::from_secs(3600)), "1 hour");
        assert_eq!(how_long(Duration::from_secs(7200)), "2 hours");
        assert_eq!(how_long(Duration::from_secs(1800)), "30 minutes");
        assert_eq!(how_long(Duration::from_secs(60)), "1 minute");
    }
}
