//! Keeps this computer from going to sleep by itself while something of the app's needs it on (a
//! pool's update at three in the morning). The screen still turns off and locks.

use std::process::{Child, Command, Stdio};

/// While it's kept, the computer stays awake; dropped, it may sleep again. (So it may too if the
/// app is killed: what holds it goes with the app.)
pub struct Awake {
    held: Option<Child>,
}

impl Awake {
    pub fn new(why: &str) -> Awake {
        let held = command(why).and_then(|mut c| c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| eprintln!("Couldn't keep the computer awake: {}", e)).ok());
        #[cfg(windows)]
        windows::hold(true);
        Awake { held }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // (cat ends once nothing can write to it any more, and what waits for it lets go: killing
        // systemd-inhibit itself would leave cat behind)
        if let Some(mut c) = self.held.take() {
            drop(c.stdin.take());
            if cfg!(target_os = "macos") {
                let _ = c.kill();
            }
            std::thread::spawn(move || c.wait());
        }
        #[cfg(windows)]
        windows::hold(false);
    }
}

/// What holds it, for as long as the app has it running: systemd's inhibitor on Linux, caffeinate
/// on macOS (Windows is asked directly).
fn command(why: &str) -> Option<Command> {
    if cfg!(target_os = "linux") {
        let mut c = Command::new("systemd-inhibit");
        c.args(["--what=sleep", "--mode=block", "--who=Simple VM Manager", &format!("--why={}", why), "cat"]);
        Some(c)
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("caffeinate");
        c.args(["-i", "-w", &std::process::id().to_string()]);
        Some(c)
    } else {
        None
    }
}

#[cfg(windows)]
mod windows {
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_CONTINUOUS: u32 = 0x8000_0000;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    /// (It holds for the thread that asks, the window's, till it asks otherwise or ends.)
    pub fn hold(on: bool) {
        // SAFETY: takes and returns plain numbers
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }
}
