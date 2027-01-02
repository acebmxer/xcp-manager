//! A VM's SSH terminal (the Terminal button beside Console): the system's own `ssh` runs on a
//! pseudo-terminal, logging in with the password asked for here (ssh.rs: the same options, the
//! same way of answering the password question, a file of the app's own for the machines' keys),
//! and what it prints is drawn as a grid of cells, with colours, a scrollback and a selection that
//! copies. The password goes to ssh through its environment only: never on a command line, in a
//! file or in a log, and it isn't kept once ssh has it.
//!
//! The session goes on while another tab or VM is shown, and ends with Close Terminal, `exit`,
//! the VM going off or the app closing.

use crate::app::{dialog_button, dialog_button_response, text_field, FieldKind, tick, Look};
use crate::sshkey::{KeyLogin, TempKey};
use crate::sshswitch::{Hold, Note};
use crate::termlogins::{self, Saved, Secrets};
use crate::console::{follow_pointer, keep_keys};
use crate::theme::Pal;
use eframe::egui::{self, Align2, Color32, CornerRadius, Event, FontId, Key, Modifiers, Rect, Sense, Stroke, Ui};
use eframe::egui::{pos2, vec2};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The app's own file of the VMs' keys (ssh takes a machine's key the first time and checks it after).
const KNOWN: &str = "vms_known_hosts";
/// How many lines back the mouse wheel goes.
const SCROLLBACK: usize = 5000;
/// The text's size, and the least and most Ctrl and the mouse wheel make it.
const SIZE: f32 = 14.0;
const SIZE_LEAST: f32 = 8.0;
const SIZE_MOST: f32 = 32.0;

/// The username last typed in a login, kept until the app closes (nothing is written to disk).
static LAST_USER: Mutex<String> = Mutex::new(String::new());

/// The id of the terminal's screen: while it has keyboard focus, keys go to the session and the
/// window's own shortcuts are off (as the console's).
pub fn screen_id() -> egui::Id {
    egui::Id::unique("vm-terminal-screen")
}

pub fn has_focus(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused() == Some(screen_id()))
}

/// What to do about a terminal the window shows.
#[derive(Debug, PartialEq)]
pub enum Done {
    Stay,
    /// Close Terminal: the session is over and the terminal goes.
    Close,
}

/// Whether the computer has an ssh program: in a folder of the PATH.
pub fn has_ssh() -> bool {
    crate::ssh::on_path("ssh").is_some()
}

/// What's said where there's no ssh program, and how to get one.
pub fn no_ssh_help() -> &'static str {
    if cfg!(windows) {
        "This computer has no ssh program (OpenSSH). In Windows: Settings, System, Optional features, Add a feature, OpenSSH Client."
    } else if cfg!(target_os = "macos") {
        "This computer has no ssh program (OpenSSH). It comes with macOS: check that /usr/bin/ssh is there."
    } else {
        "This computer has no ssh program (OpenSSH). Install its client: the openssh-clients package (Fedora), openssh-client (Debian, Ubuntu) or openssh (Arch)."
    }
}

/// The size to draw `ch` at: `size` if it fits the room it has (`avail`, its cell or two), else
/// smaller, to fit. `advance` is how wide it is at `size`. The Powerline arrows and the like are
/// drawn as they are: they are made to fill a cell and to join the next one.
fn fitted_size(ch: char, advance: f32, avail: f32, size: f32) -> f32 {
    let powerline = ('\u{e0a0}'..='\u{e0d7}').contains(&ch);
    if powerline || advance <= avail * 1.02 {
        size
    } else {
        size * avail / advance
    }
}

/// `v` points rounded to whole screen pixels (at least one).
fn snap(ctx: &egui::Context, v: f32) -> f32 {
    snap_to(ctx.pixels_per_point(), v)
}

/// `v` points rounded to whole pixels, at `ppp` pixels to the point.
fn snap_to(ppp: f32, v: f32) -> f32 {
    (v * ppp).round().max(1.0) / ppp
}

fn nz(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n.max(1)).unwrap_or(NonZeroU16::MIN)
}

// ------------------------------------------------------------------------------- the session

/// ssh on a pseudo-terminal, and what it has printed.
struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    parser: Arc<Mutex<vt100::Parser>>,
    /// How many bytes have come: a change is new output.
    seen: Arc<AtomicU64>,
    /// The program ended (nothing more comes).
    eof: Arc<AtomicBool>,
    size: (u16, u16),
    /// How it ended, once it has.
    code: Option<u32>,
    /// The key's files, while they may be needed: gone once ssh ends (they go at the login too).
    key: Option<TempKey>,
}

impl Session {
    fn start(address: &str, user: &str, password: &str, key: Option<&KeyLogin>, ctx: &egui::Context, (rows, cols): (u16, u16)) -> Result<Session, String> {
        let temp = key.map(TempKey::create).transpose()?;
        let (args, env) = crate::ssh::login(password, key.map_or("", |k| k.passphrase.as_str()), temp.as_ref(), KNOWN)?;
        let pair = native_pty_system().openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| format!("A terminal couldn't be opened: {}", e))?;
        let mut cmd = CommandBuilder::new("ssh");
        cmd.args(args);
        // (the key is kept as plain text, to tell a first visit from the next ones; ssh's "Permanently
        // added" warning isn't shown: the strip above the terminal says it)
        cmd.args(["-o", "HashKnownHosts=no", "-o", "LogLevel=ERROR", "-l", user, "--", address]);
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(|e| match e.downcast_ref::<std::io::Error>() {
            Some(io) => crate::ssh::not_started(io),
            None => format!("ssh couldn't start: {}", e),
        })?;
        drop(pair.slave); // (so the end of ssh ends what's read)
        let mut reader = pair.master.try_clone_reader().map_err(|e| format!("A terminal couldn't be read: {}", e))?;
        let writer = pair.master.take_writer().map_err(|e| format!("A terminal couldn't be written to: {}", e))?;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(nz(rows), nz(cols), SCROLLBACK)));
        let (seen, eof) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
        {
            let (parser, seen, eof, ctx) = (parser.clone(), seen.clone(), eof.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if let Ok(mut p) = parser.lock() {
                                p.process(&buf[..n]);
                            }
                            seen.fetch_add(n as u64, Ordering::Relaxed);
                            ctx.request_repaint();
                        }
                    }
                }
                eof.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        Ok(Session { master: pair.master, writer, child, parser, seen, eof, size: (rows, cols), code: None, key: temp })
    }

    fn send(&mut self, bytes: &[u8]) {
        if self.writer.write_all(bytes).is_ok() {
            let _ = self.writer.flush();
        }
    }

    fn resize(&mut self, (rows, cols): (u16, u16)) {
        if (rows, cols) != self.size && rows > 0 && cols > 0 {
            self.size = (rows, cols);
            let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
            if let Ok(mut p) = self.parser.lock() {
                p.set_size(nz(rows), nz(cols));
            }
        }
    }

    /// How it ended, if it has: ssh's exit code.
    fn ended(&mut self) -> Option<u32> {
        if self.code.is_none() && self.eof.load(Ordering::Relaxed) {
            self.code = Some(match self.child.try_wait() {
                Ok(Some(s)) => s.exit_code(),
                _ => {
                    let _ = self.child.kill();
                    self.child.wait().map_or(255, |s| s.exit_code())
                }
            });
            // (the key's files go as soon as ssh is done with them)
            self.key = None;
        }
        self.code
    }

    /// Everything on the screen, as text.
    fn text(&self) -> String {
        self.parser.lock().map(|p| p.screen().contents()).unwrap_or_default()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill(); // (the app closing, or Close Terminal: ssh doesn't outlive it)
        let _ = self.child.wait();
    }
}

// ------------------------------------------------------------------------------- keys

/// What the keyboard sends for `key` with `m` held: None for a key that is text (its characters
/// come as text events), or that's the app's own. `app_cursor`: the program asked for the arrows
/// as SS3 sequences (vim and the like).
pub fn key_bytes(key: Key, m: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // the number after "1;" in a sequence with modifiers
    let param = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8;
    let csi = |final_byte: char| -> Vec<u8> {
        if param > 1 {
            format!("\x1b[1;{}{}", param, final_byte).into_bytes()
        } else if app_cursor {
            format!("\x1bO{}", final_byte).into_bytes()
        } else {
            format!("\x1b[{}", final_byte).into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if param > 1 {
            format!("\x1b[{};{}~", n, param).into_bytes()
        } else {
            format!("\x1b[{}~", n).into_bytes()
        }
    };
    let esc = |mut b: Vec<u8>| -> Vec<u8> {
        if m.alt {
            b.insert(0, 0x1b);
        }
        b
    };
    Some(match key {
        Key::Enter => esc(b"\r".to_vec()),
        Key::Tab if m.shift => b"\x1b[Z".to_vec(),
        Key::Tab => esc(b"\t".to_vec()),
        Key::Backspace => esc(vec![if m.ctrl { 0x08 } else { 0x7f }]),
        Key::Escape => vec![0x1b],
        Key::ArrowUp => csi('A'),
        Key::ArrowDown => csi('B'),
        Key::ArrowRight => csi('C'),
        Key::ArrowLeft => csi('D'),
        Key::Home => csi('H'),
        Key::End => csi('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F1 | Key::F2 | Key::F3 | Key::F4 => {
            let f = match key {
                Key::F1 => 'P',
                Key::F2 => 'Q',
                Key::F3 => 'R',
                _ => 'S',
            };
            if param > 1 {
                format!("\x1b[1;{}{}", param, f).into_bytes()
            } else {
                format!("\x1bO{}", f).into_bytes()
            }
        }
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        Key::Space if m.ctrl => vec![0],
        Key::OpenBracket if m.ctrl => vec![0x1b],
        Key::Backslash if m.ctrl => vec![0x1c],
        Key::CloseBracket if m.ctrl => vec![0x1d],
        // (Ctrl+C, Ctrl+V and Ctrl+X come as Copy, Paste and Cut events: see `TerminalView::keys`)
        k if m.ctrl => {
            let name = k.name();
            let c = name.chars().next().filter(|c| name.len() == 1 && c.is_ascii_alphabetic())?;
            esc(vec![c.to_ascii_uppercase() as u8 - b'A' + 1])
        }
        _ => return None,
    })
}

/// Whether Paste in the right-click menu is still waiting for the clipboard (it takes a moment).
fn paste_is_asked(asked: Option<Instant>) -> bool {
    asked.map_or(false, |t| t.elapsed() < Duration::from_secs(1))
}

/// The Alt and Ctrl bits of a mouse event's code (Shift is not told: it keeps the mouse for selecting).
fn mouse_mods(m: Modifiers) -> u8 {
    (if m.alt { 8 } else { 0 }) | (if m.ctrl { 16 } else { 0 })
}

/// What a mouse event is told to a program as, in the encoding it asked for. `button` is 0, 1, 2
/// (left, middle, right), 3 (none: motion with no button down) or 64, 65 (the wheel up, down);
/// `mods` from `mouse_mods`; `(row, col)` the cell, from 0. A release has no button number in the
/// older encodings (3), and ends with `m` in the SGR one. None where the encoding can't hold the cell.
fn mouse_bytes(button: u8, mods: u8, motion: bool, release: bool, (row, col): (u16, u16), enc: vt100::MouseProtocolEncoding) -> Option<Vec<u8>> {
    let sgr = enc == vt100::MouseProtocolEncoding::Sgr;
    let code = (if release && !sgr { 3 } else { button }) | mods | if motion { 32 } else { 0 };
    let (x, y) = (col as u32 + 1, row as u32 + 1);
    match enc {
        vt100::MouseProtocolEncoding::Sgr => Some(format!("\x1b[<{};{};{}{}", code, x, y, if release { 'm' } else { 'M' }).into_bytes()),
        vt100::MouseProtocolEncoding::Utf8 => {
            let mut v = b"\x1b[M".to_vec();
            for n in [32 + code as u32, 32 + x, 32 + y] {
                let mut b = [0u8; 4];
                v.extend(char::from_u32(n).filter(|_| n <= 2047)?.encode_utf8(&mut b).as_bytes());
            }
            Some(v)
        }
        vt100::MouseProtocolEncoding::Default => {
            if x > 223 || y > 223 {
                return None;
            }
            Some(vec![0x1b, b'[', b'M', 32 + code, (32 + x) as u8, (32 + y) as u8])
        }
    }
}

/// What pasting `text` sends: lines end with Enter, the control characters (and so Escape, with
/// which pasted text could send commands of its own to the terminal) are left out, and a program
/// that asked for it (`bracketed`) is told where the paste begins and ends.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text: String = text.replace("\r\n", "\n").replace('\n', "\r").chars().filter(|c| *c == '\r' || *c == '\t' || !c.is_control()).collect();
    if bracketed {
        format!("\x1b[200~{}\x1b[201~", text).into_bytes()
    } else {
        text.into_bytes()
    }
}

// ------------------------------------------------------------------------------- colours

/// Colour number `i` of the 256 (the first 16 are the terminal's own, made for a dark background).
fn palette(i: u8) -> Color32 {
    const DARK: [(u8, u8, u8); 16] = [
        (72, 76, 88),
        (240, 106, 106),
        (120, 200, 120),
        (230, 190, 90),
        (100, 150, 240),
        (200, 120, 220),
        (90, 200, 210),
        (210, 214, 222),
        (110, 116, 128),
        (255, 130, 130),
        (150, 225, 150),
        (245, 210, 120),
        (130, 175, 255),
        (225, 150, 240),
        (120, 225, 235),
        (245, 246, 250),
    ];
    match i {
        0..=15 => {
            let (r, g, b) = DARK[i as usize];
            Color32::from_rgb(r, g, b)
        }
        16..=231 => {
            let n = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            Color32::from_rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        _ => {
            let v = 8 + 10 * (i - 232);
            Color32::from_rgb(v, v, v)
        }
    }
}

/// A cell's colour: its own, or the terminal's text (`fg`) or background (`pal`: the dark theme's).
fn colour(pal: &Pal, c: vt100::Color, fg: bool, bold: bool) -> Color32 {
    match c {
        vt100::Color::Default => {
            if fg {
                pal.ink
            } else {
                pal.input
            }
        }
        // (bold text is bright)
        vt100::Color::Idx(i) => palette(if fg && bold && i < 8 { i + 8 } else { i }),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

// ------------------------------------------------------------------------------- selection

/// A selection, by cells (row, column) of the screen as shown.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sel {
    anchor: (u16, u16),
    head: (u16, u16),
}

impl Sel {
    /// Its start and end, the start first.
    fn ordered(&self) -> ((u16, u16), (u16, u16)) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    fn has(&self, row: u16, col: u16) -> bool {
        let (a, b) = self.ordered();
        (row, col) >= a && (row, col) <= b
    }
}

/// The columns of the word at `col` of `line`: letters, digits and the characters of paths, names
/// and addresses hold together. A space selects the run of spaces.
fn word_at(line: &[char], col: usize) -> (usize, usize) {
    let part = |c: char| c.is_alphanumeric() || "_-./:@~%+=,#".contains(c);
    let Some(&here) = line.get(col) else { return (col, col) };
    let same = |c: char| if part(here) { part(c) } else { c == here };
    let mut a = col;
    while a > 0 && same(line[a - 1]) {
        a -= 1;
    }
    let mut b = col;
    while b + 1 < line.len() && same(line[b + 1]) {
        b += 1;
    }
    (a, b)
}

/// Whether the file of known machines (`content`) has the machine `address`.
fn known_has(content: &str, address: &str) -> bool {
    content.lines().any(|l| l.split_whitespace().next().map_or(false, |hosts| hosts.split(',').any(|h| h == address)))
}

/// What an ended session says: ssh's own words for what went wrong (its exit code, 255, is for
/// that), or that it simply ended.
fn ended_text(code: u32, screen: &str) -> String {
    if code == 0 {
        "The session ended.".into()
    } else {
        format!("The connection ended. {}", crate::ssh::why(screen, "", KNOWN))
    }
}

/// The arrow at the right of a drop-down button, drawn (the font has no ▾).
fn chevron(ui: &Ui, pal: &Pal, resp: &egui::Response, enabled: bool) {
    let c = pos2(resp.rect.right() - 16.0, resp.rect.center().y);
    let ink = if enabled { pal.ink_soft } else { pal.ink_faint };
    ui.painter().add(egui::Shape::line(vec![pos2(c.x - 3.5, c.y - 1.5), pos2(c.x, c.y + 2.0), pos2(c.x + 3.5, c.y - 1.5)], Stroke::new(1.6_f32, ink)));
}

// ------------------------------------------------------------------------------- the view

pub struct TerminalView {
    name: String,
    address: String,
    addresses: Vec<String>,
    user: String,
    password: String,
    /// Why there's no session: a login that failed, or how the last one ended.
    problem: Option<String>,
    session: Option<Session>,
    /// The session ended, and why (its last screen stays).
    ended: Option<String>,
    /// The machine's key wasn't in the app's file at the start (it's taken at the first login).
    was_known: bool,
    key_taken: bool,
    /// The text's size.
    size: f32,
    /// How many lines back the screen is, and the part of a line the wheel has turned.
    scroll: usize,
    scroll_part: f32,
    sel: Option<Sel>,
    copied: Option<Instant>,
    seen: u64,
    /// Why the other program wasn't started.
    open_error: Option<String>,
    /// The mouse button a program was told is down (its code), and the cell the mouse was last told to be at.
    mouse_held: Option<u8>,
    mouse_at: Option<(u16, u16)>,
    /// When Paste in the right-click menu asked for the clipboard (it comes as a paste event a moment later).
    paste_asked: Option<Instant>,
    /// The key imported for this login (its passphrase is asked apart), the name of its file, and the passphrase.
    key: Option<KeyLogin>,
    key_name: String,
    passphrase: String,
    /// The tick "Save in the keychain", and with it the key's passphrase.
    save: bool,
    save_passphrase: bool,
    /// The saved logins at the address (last used first), whether there's a keychain (None: not asked yet).
    saved: Vec<Saved>,
    keychain: Option<bool>,
    /// The login form's first look is done (the saved login is filled in).
    started: bool,
    /// What the keychain, the key chooser and the save say, coming from threads.
    jobs: (Sender<Job>, Receiver<Job>),
    /// A problem with the keychain or a key file, for the form.
    form_problem: Option<String>,
    /// For a server's terminal: where SSH is switched on, and the login waiting for it.
    host: Option<HostLogin>,
    hold: Option<Hold>,
    pending: Option<Pending>,
    /// Open in on a server with SSH off: the program waiting for the answer to the question.
    open_ask: Option<crate::openin::Found>,
    /// Its SSH is being looked at or switched on for Open in.
    open_busy: bool,
}

/// How long a server's SSH may stay on for a terminal: its own timeout switches it off if the app is lost.
const HOST_LIMIT: Duration = Duration::from_secs(3600);

/// What a thread tells the login form.
enum Job {
    Available(bool),
    Loaded { address: String, user: String, secrets: Option<Secrets> },
    Stored(Result<(), String>, String),
    Key(Result<(String, Option<String>, String), String>),
    Public(Result<String, String>),
    /// A server's SSH was looked at for Open in: whether it's off (so the question is asked).
    OpenChecked(crate::openin::Found, Option<bool>),
    /// SSH was switched on for Open in, or why not: the program is started.
    OpenSwitched(crate::openin::Found, Note),
}

/// A server's terminal: SSH is kept on on it while the terminal is open (`sshswitch::Hold`).
#[derive(Clone)]
pub struct HostLogin {
    pub conn: Arc<dyn crate::conn::Connection>,
    pub host: String,
    pub name: String,
    /// Tells the Activities list what was done to its SSH.
    pub say: Arc<dyn Fn(Note) + Send + Sync>,
}

/// A login waiting for a server's SSH to come on.
struct Pending {
    address: String,
    user: String,
    password: String,
    key: Option<KeyLogin>,
}

impl TerminalView {
    pub fn new(name: &str, addresses: Vec<String>) -> TerminalView {
        let user = LAST_USER.lock().map(|u| u.clone()).unwrap_or_default();
        let address = addresses.first().cloned().unwrap_or_default();
        TerminalView {
            name: name.to_string(),
            address,
            addresses,
            user,
            password: String::new(),
            problem: None,
            session: None,
            ended: None,
            was_known: true,
            key_taken: false,
            size: SIZE,
            scroll: 0,
            scroll_part: 0.0,
            sel: None,
            copied: None,
            open_error: None,
            open_ask: None,
            open_busy: false,
            mouse_held: None,
            mouse_at: None,
            paste_asked: None,
            seen: 0,
            key: None,
            key_name: String::new(),
            passphrase: String::new(),
            save: false,
            save_passphrase: false,
            saved: vec![],
            keychain: None,
            started: false,
            jobs: channel(),
            form_problem: None,
            host: None,
            hold: None,
            pending: None,
        }
    }

    /// The terminal of a server (its SSH is kept on while it's open); its users are mostly root.
    pub fn for_host(mut self, host: HostLogin) -> TerminalView {
        self.host = Some(host);
        if self.user.is_empty() {
            self.user = "root".into();
        }
        self
    }

    /// Runs `work` in a thread (the keychain and the file chooser may wait) and hands what it gives to the form.
    fn job(&self, ctx: &egui::Context, work: impl FnOnce() -> Job + Send + 'static) {
        let (tx, ctx) = (self.jobs.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    /// Fills the form from the keychain's login for `user` at the address (it waits for Connect).
    fn load_saved(&self, ctx: &egui::Context, user: &str) {
        let (address, user) = (self.address.trim().to_string(), user.to_string());
        self.job(ctx, move || {
            let secrets = termlogins::load(&address, &user);
            Job::Loaded { address, user, secrets }
        });
    }

    /// What the threads have told: the keychain's state, a saved login, a key chosen.
    fn take_jobs(&mut self) {
        while let Ok(j) = self.jobs.1.try_recv() {
            match j {
                Job::Available(a) => self.keychain = Some(a),
                Job::Loaded { address, user, secrets } => {
                    // (the form may have moved on to another login while the keychain was asked)
                    if address == self.address.trim() && user == self.user.trim() {
                        match secrets {
                            Some(s) => {
                                self.password = s.password;
                                self.key = (!s.private.is_empty()).then(|| KeyLogin { private: s.private, public: s.public, passphrase: String::new() });
                                self.key_name = if self.key.is_some() { "the saved key".into() } else { String::new() };
                                self.save_passphrase = !s.passphrase.is_empty();
                                self.passphrase = s.passphrase;
                                self.save = true;
                            }
                            None => self.form_problem = Some("The keychain has nothing for that login, or it can't be read.".into()),
                        }
                    }
                }
                Job::Stored(r, address) => {
                    match r {
                        Ok(()) => self.saved = termlogins::at(&address),
                        Err(e) => self.form_problem = Some(format!("It couldn't be saved in the keychain: {}", e)),
                    }
                }
                Job::Key(Ok((private, public, name))) => {
                    self.key = Some(KeyLogin { private, public, passphrase: String::new() });
                    self.key_name = name;
                    self.form_problem = None;
                }
                Job::Key(Err(e)) => self.form_problem = Some(e),
                Job::Public(Ok(p)) => {
                    if let Some(k) = self.key.as_mut() {
                        k.public = Some(p);
                    }
                    self.form_problem = None;
                }
                Job::Public(Err(e)) => self.form_problem = Some(e),
                Job::OpenChecked(p, off) => {
                    self.open_busy = false;
                    if off == Some(true) {
                        self.open_ask = Some(p);
                    } else {
                        // (on, or not known: as for any other login, the program is started)
                        self.open_error = crate::openin::open(&p, self.address.trim(), self.user.trim()).err();
                    }
                }
                Job::OpenSwitched(p, note) => {
                    self.open_busy = false;
                    if let Some(h) = &self.host {
                        (h.say)(note.clone());
                    }
                    self.open_error = if note.failed { Some(format!("{} Nothing was opened.", note.text)) } else { crate::openin::open(&p, self.address.trim(), self.user.trim()).err() };
                }
            }
        }
    }

    /// SSH on the server was switched by hand while this terminal is open: it stays as it is when the terminal ends.
    pub fn ssh_by_hand(&self) {
        if let Some(h) = &self.hold {
            h.switched_by_hand();
        }
    }

    /// The addresses the VM's tools report now (a session already open keeps its own).
    pub fn set_addresses(&mut self, addresses: Vec<String>) {
        if self.session.is_none() && self.address.is_empty() {
            self.address = addresses.first().cloned().unwrap_or_default();
        }
        self.addresses = addresses;
    }

    /// The cell's size at the text's size, in whole screen pixels: cells of a fraction of a pixel
    /// would each be drawn with soft edges, and a thin line of the window's colour would show
    /// between the cells of a coloured background.
    fn cell(&self, ui: &Ui) -> (f32, f32) {
        let font = FontId::monospace(self.size);
        let (w, h) = ui.fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
        (snap(ui.ctx(), w), snap(ui.ctx(), h))
    }

    /// How many rows and columns fit in `area`.
    fn grid(&self, ui: &Ui, area: Rect) -> (u16, u16) {
        let (cw, ch) = self.cell(ui);
        (((area.height() / ch) as u16).max(2), ((area.width() / cw) as u16).max(10))
    }

    /// What's drawn: the login, or the session.
    pub fn ui(&mut self, ui: &mut Ui, pal: &Pal, allow_keyboard: bool) -> Done {
        self.take_jobs();
        if self.session.is_some() {
            self.session_ui(ui, pal, allow_keyboard)
        } else {
            self.login_ui(ui, pal);
            Done::Stay
        }
    }

    fn login_ui(&mut self, ui: &mut Ui, pal: &Pal) {
        let view_only = crate::conn::view_only();
        let mut go = false;
        if !self.started {
            // (the first look: whether there's a keychain, and the login saved last at this address)
            self.started = true;
            self.job(ui.ctx(), || Job::Available(crate::secrets::available()));
            self.saved = termlogins::at(self.address.trim());
            if let Some(first) = self.saved.first().cloned() {
                self.user = first.user.clone();
                self.load_saved(ui.ctx(), &first.user);
            }
        }
        if self.pending.is_some() {
            self.waiting_ui(ui, pal);
            return;
        }
        // (scrolls when the window is too low for the whole form: the buttons stay reachable)
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| ui.vertical_centered(|ui| {
            ui.add_space(50.0);
            ui.allocate_ui_with_layout(vec2(380.0, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new(format!("Log in to {}", self.name)).size(17.0).color(pal.ink));
                ui.add_space(4.0);
                let of = if self.host.is_some() { "the server" } else { "the VM" };
                ui.label(egui::RichText::new(format!("Over SSH, with a user of {} and its password or key.", of)).size(12.0).color(pal.ink_soft));
                ui.add_space(12.0);
                let hint = "Address";
                ui.label(egui::RichText::new(hint).size(12.0).color(pal.ink_soft));
                let a = text_field(ui, pal, &mut self.address, 380.0, FieldKind::Plain);
                if self.address.is_empty() {
                    ui.label(egui::RichText::new("No address is known for it: install its guest tools, or type its address.").size(12.0).color(pal.ink_faint));
                }
                if self.addresses.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("Its addresses:").size(12.0).color(pal.ink_soft));
                        for ad in self.addresses.clone() {
                            if ui.selectable_label(self.address == ad, ad.as_str()).clicked() {
                                self.address = ad;
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Username").size(12.0).color(pal.ink_soft));
                let (u, picked) = ui
                    .horizontal(|ui| {
                        let room = if self.saved.is_empty() { 380.0 } else { 270.0 };
                        let u = text_field(ui, pal, &mut self.user, room, FieldKind::Plain);
                        (u, if self.saved.is_empty() { None } else { self.saved_ui(ui, pal) })
                    })
                    .inner;
                if let Some(user) = picked {
                    self.user = user.clone();
                    self.password = String::new();
                    self.key = None;
                    self.key_name = String::new();
                    self.passphrase = String::new();
                    self.load_saved(ui.ctx(), &user);
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Password").size(12.0).color(pal.ink_soft));
                let p = text_field(ui, pal, &mut self.password, 380.0, FieldKind::Secret);
                ui.add_space(8.0);
                self.key_ui(ui, pal, view_only);
                let keychain = self.keychain != Some(false);
                ui.add_space(8.0);
                let mut save = self.save && keychain;
                let ticked = ui.add_enabled_ui(keychain, |ui| tick(ui, pal, &mut save, "Save in the keychain")).inner;
                if !keychain {
                    ticked.on_disabled_hover_text("There's no keychain to keep it in (on Linux, the Secret Service: GNOME Keyring or KWallet).");
                }
                self.save = save;
                if self.save && self.key.is_some() {
                    tick(ui, pal, &mut self.save_passphrase, "Save the key's passphrase too");
                }
                let hint = if self.save { "It is saved under this address and username, and filled in next time." } else { "It isn't saved unless you tick Save in the keychain." };
                ui.label(egui::RichText::new(hint).size(12.0).color(pal.ink_faint));
                if u.lost_focus() || p.lost_focus() || a.lost_focus() {
                    go = ui.input(|i| i.key_pressed(Key::Enter)) && self.can_connect();
                }
                ui.add_space(12.0);
                if view_only {
                    ui.label(egui::RichText::new("View only is on, so the terminal is closed. You can turn it off in Settings.").size(13.0).color(pal.ink_soft));
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    if dialog_button(ui, pal, "connect", "Connect", Look::Primary, self.can_connect() && !view_only) {
                        go = true;
                    }
                    self.open_in_ui(ui, pal);
                    if self.saved.iter().any(|s| s.user == self.user.trim()) && dialog_button(ui, pal, "trash", "Forget", Look::Plain, true) {
                        self.forget(ui.ctx());
                    }
                });
                // (what went wrong: on lines of their own under the buttons, wrapped to the form's width)
                for problem in [&self.problem, &self.form_problem, &self.open_error].into_iter().flatten() {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(egui::RichText::new(problem).size(13.0).color(pal.red)).wrap());
                }
            });
        }));
        if go && !view_only {
            self.connect(ui);
        }
    }

    /// The saved users at this address, last used first, as a list to pick from: the one picked.
    fn saved_ui(&mut self, ui: &mut Ui, pal: &Pal) -> Option<String> {
        let resp = dialog_button_response(ui, pal, "console", "Saved     ", Look::Plain, true);
        chevron(ui, pal, &resp, true);
        let resp = resp.on_hover_text("Logins saved in the keychain for this address, the last used first.");
        let popup = ui.make_persistent_id("saved-logins");
        if resp.clicked() {
            egui::Popup::toggle_id(ui.ctx(), popup);
        }
        let saved = self.saved.clone();
        crate::app::drop_down(popup, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            saved
                .iter()
                .find(|s| ui.selectable_label(s.user == self.user.trim(), if s.key { format!("{} (with a key)", s.user) } else { s.user.clone() }).clicked())
                .map(|s| s.user.clone())
        })
        .flatten()
    }

    /// The key: choose a private key file (its public key beside it is taken too), or a public one.
    fn key_ui(&mut self, ui: &mut Ui, pal: &Pal, view_only: bool) {
        ui.label(egui::RichText::new("SSH key (instead of a password, or with it)").size(12.0).color(pal.ink_soft));
        ui.horizontal_wrapped(|ui| {
            let label = if self.key.is_some() { "Replace private key…" } else { "Choose private key…" };
            if dialog_button(ui, pal, "key", label, Look::Plain, !view_only) {
                self.job(ui.ctx(), || {
                    let dialog = rfd::AsyncFileDialog::new().set_title("Choose your private SSH key");
                    let Some(file) = pollster::block_on(dialog.pick_file()) else { return Job::Key(Err(String::new())) };
                    let path = file.path().to_path_buf();
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    Job::Key(crate::sshkey::read_private(&path).map(|(private, public)| (private, public, name)))
                });
            }
            if self.key.is_some() {
                if dialog_button(ui, pal, "key", "Choose public key…", Look::Plain, !view_only) {
                    self.job(ui.ctx(), || {
                        let dialog = rfd::AsyncFileDialog::new().set_title("Choose the public key (.pub)");
                        let Some(file) = pollster::block_on(dialog.pick_file()) else { return Job::Public(Err(String::new())) };
                        Job::Public(crate::sshkey::read_public(file.path()))
                    });
                }
                if dialog_button(ui, pal, "trash", "Remove key", Look::Plain, true) {
                    self.key = None;
                    self.key_name = String::new();
                    self.passphrase = String::new();
                }
            }
        });
        if let Some(k) = &self.key {
            let with = if k.public.is_some() { "with its public key" } else { "without a public key" };
            ui.label(egui::RichText::new(format!("Key: {} ({}).", self.key_name, with)).size(12.0).color(pal.ink_faint));
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Key passphrase (leave empty if it has none)").size(12.0).color(pal.ink_soft));
            text_field(ui, pal, &mut self.passphrase, 380.0, FieldKind::Secret);
        }
        // (a cancelled chooser says nothing)
        if self.form_problem.as_deref() == Some("") {
            self.form_problem = None;
        }
    }

    /// Removes the saved login of this address and username, from the keychain and the list.
    fn forget(&mut self, ctx: &egui::Context) {
        let (address, user) = (self.address.trim().to_string(), self.user.trim().to_string());
        self.saved.retain(|s| s.user != user);
        self.save = false;
        self.save_passphrase = false;
        self.password = String::new();
        self.key = None;
        self.key_name = String::new();
        self.passphrase = String::new();
        self.job(ctx, move || {
            termlogins::forget(&address, &user);
            Job::Stored(Ok(()), address)
        });
    }

    /// What's shown while a server's SSH is being switched on for the login.
    fn waiting_ui(&mut self, ui: &mut Ui, pal: &Pal) {
        let mut cancel = false;
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(egui::RichText::new("Switching SSH on…").size(15.0).color(pal.ink_soft));
            ui.label(egui::RichText::new("It is switched off again when the terminal closes.").size(12.0).color(pal.ink_faint));
            ui.add_space(12.0);
            cancel = dialog_button(ui, pal, "close", "Cancel", Look::Plain, true);
        });
        if cancel {
            // (what the login had goes with it; SSH goes off again in its thread)
            self.pending = None;
            self.hold = None;
            return;
        }
        if self.hold.as_mut().map_or(true, |h| h.ready()) {
            let Some(p) = self.pending.take() else { return };
            self.launch(ui, p);
        }
    }

    /// The Open in button: a list of the other SSH programs found, to start the login in one of them.
    /// It has the address and the username; the other program asks for the password.
    fn open_in_ui(&mut self, ui: &mut Ui, pal: &Pal) {
        let programs = crate::openin::found();
        let why = crate::openin::why_not(self.address.trim(), self.user.trim(), !programs.is_empty());
        // (the label's room at the right is for the arrow: drawn, as the app's other drop-downs do, because the font has no ▾)
        let resp = dialog_button_response(ui, pal, "console", "Open in     ", Look::Plain, why.is_none());
        chevron(ui, pal, &resp, why.is_none());
        let resp = match &why {
            Some(w) => resp.on_disabled_hover_text(w.as_str()),
            None => resp.on_hover_text("Open this login in another program. That program asks for the password, and keeps its own list of known machines."),
        };
        let popup = ui.make_persistent_id("open-in");
        if resp.clicked() {
            egui::Popup::toggle_id(ui.ctx(), popup);
        }
        // (the list is wider than the button: the names are longer)
        let mut anchor = resp.clone();
        anchor.rect.max.x = anchor.rect.max.x.max(anchor.rect.min.x + 210.0);
        let picked = crate::app::drop_down(popup, &anchor, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            programs.iter().find(|p| ui.selectable_label(false, p.name).clicked()).cloned()
        })
        .flatten();
        if let Some(p) = picked {
            self.open_error = None;
            match self.host.clone() {
                // (a server's SSH may be off: the program is started once it's known to be on)
                Some(h) if !self.open_busy => {
                    self.open_busy = true;
                    self.job(ui.ctx(), move || Job::OpenChecked(p, h.conn.ssh_enabled(&h.host).map(|on| !on)));
                }
                Some(_) => {}
                None => self.open_error = crate::openin::open(&p, self.address.trim(), self.user.trim()).err(),
            }
        }
        self.open_ask_ui(ui, pal);
    }

    /// The question when Open in finds a server's SSH off: switched on for the hour, the program is started.
    fn open_ask_ui(&mut self, ui: &mut Ui, pal: &Pal) {
        let (Some(p), Some(h)) = (self.open_ask.clone(), self.host.clone()) else { return };
        let (mut yes, mut no) = (false, false);
        crate::app::dialog_window(ui.ctx(), "Switch SSH on?").show(ui.ctx(), |ui| {
            ui.set_max_width(440.0);
            ui.label(format!("SSH is off on this server. Switch it on? Switch it off again with Switch SSH Off in Actions when you're done, or it turns off by itself after {}.", crate::sshswitch::how_long(HOST_LIMIT)));
            ui.add_space(12.0);
            crate::app::dialog_buttons(ui, |ui| {
                if dialog_button(ui, pal, "close", "No", Look::Plain, true) {
                    no = true;
                }
                if dialog_button(ui, pal, "check", "Yes", Look::Primary, true) {
                    yes = true;
                }
            });
        });
        if yes || no {
            self.open_ask = None;
        }
        if yes {
            self.open_busy = true;
            self.job(ui.ctx(), move || Job::OpenSwitched(p, crate::sshswitch::switch_for_a_while(h.conn.as_ref(), &h.host, &h.name, HOST_LIMIT)));
        }
    }

    fn can_connect(&self) -> bool {
        !self.address.trim().is_empty() && !self.user.trim().is_empty() && (!self.password.is_empty() || self.key.is_some())
    }

    /// Takes the login the form has: saves it if ticked, and starts the session (on a server, once
    /// its SSH is on). What the form held is gone from here then.
    fn connect(&mut self, ui: &Ui) {
        let (address, user) = (self.address.trim().to_string(), self.user.trim().to_string());
        let key = self.key.clone().map(|mut k| {
            k.passphrase = self.passphrase.clone();
            k
        });
        let pending = Pending { address: address.clone(), user: user.clone(), password: std::mem::take(&mut self.password), key };
        self.key = None;
        self.key_name = String::new();
        self.passphrase = String::new();
        let keep_passphrase = self.save_passphrase;
        if self.save && self.keychain != Some(false) {
            let secrets = Secrets {
                password: pending.password.clone(),
                private: pending.key.as_ref().map_or(String::new(), |k| k.private.clone()),
                public: pending.key.as_ref().and_then(|k| k.public.clone()),
                passphrase: if keep_passphrase { pending.key.as_ref().map_or(String::new(), |k| k.passphrase.clone()) } else { String::new() },
            };
            self.job(ui.ctx(), move || Job::Stored(termlogins::save(&address, &user, &secrets), address));
        } else if self.saved.iter().any(|s| s.user == user) {
            self.job(ui.ctx(), move || {
                termlogins::used(&address, &user);
                Job::Stored(Ok(()), address)
            });
        }
        self.form_problem = None;
        match &self.host {
            Some(h) => {
                let (ctx, say) = (ui.ctx().clone(), h.say.clone());
                let wake = ctx.clone();
                self.hold = Some(Hold::start(h.conn.clone(), h.host.clone(), h.name.clone(), HOST_LIMIT, move || wake.request_repaint(), move |n| {
                    say(n);
                    ctx.request_repaint();
                }));
                self.pending = Some(pending);
            }
            None => self.launch(ui, pending),
        }
    }

    /// Starts the session with the login. The password is gone from here once ssh has it.
    fn launch(&mut self, ui: &Ui, login: Pending) {
        let area = ui.available_rect_before_wrap();
        let grid = self.grid(ui, Rect::from_min_size(area.min, vec2(area.width() - 16.0, (area.height() - 40.0).max(1.0))));
        self.was_known = crate::ssh::known_hosts(KNOWN).and_then(|f| std::fs::read_to_string(f).ok()).map_or(false, |c| known_has(&c, &login.address));
        match Session::start(&login.address, &login.user, &login.password, login.key.as_ref(), ui.ctx(), grid) {
            Ok(s) => {
                if let Ok(mut l) = LAST_USER.lock() {
                    *l = login.user.clone();
                }
                self.session = Some(s);
                self.problem = None;
                self.ended = None;
                self.key_taken = false;
                self.scroll = 0;
                self.sel = None;
                ui.memory_mut(|m| m.request_focus(screen_id()));
            }
            Err(e) => {
                // (SSH goes off again if this switched it on)
                self.hold = None;
                self.problem = Some(e);
            }
        }
    }

    fn session_ui(&mut self, ui: &mut Ui, pal: &Pal, allow_keyboard: bool) -> Done {
        let mut done = Done::Stay;
        // the strip: where it is logged in, a note, and Close Terminal (Reconnect, once it's over)
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            let who = format!("{}@{}", self.user.trim(), self.address.trim());
            ui.label(egui::RichText::new(who).size(13.0).color(pal.ink_soft));
            // (why it ended is long: it has a line of its own under the strip, so the buttons stay)
            if self.ended.is_none() && self.key_taken {
                ui.label(egui::RichText::new("First connection: its key was remembered.").size(13.0).color(pal.ink_faint));
            }
            if self.copied.map_or(false, |t| t.elapsed() < Duration::from_millis(1500)) {
                ui.label(egui::RichText::new("Copied").size(13.0).color(pal.green));
                ui.ctx().request_repaint_after(Duration::from_millis(1600));
            }
            if let Some(e) = &self.open_error {
                ui.label(egui::RichText::new(e).size(13.0).color(pal.red));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                if dialog_button(ui, pal, "close", "Close Terminal", Look::Plain, true) {
                    done = Done::Close;
                }
                if self.ended.is_some() && dialog_button(ui, pal, "connect", "Reconnect", Look::Primary, true) {
                    // (the login again, with the address and the user kept; the password is asked again)
                    self.problem = self.ended.take();
                    self.session = None;
                    // (a saved login is filled in again, as when the Terminal was opened)
                    let user = self.user.trim().to_string();
                    if self.saved.iter().any(|s| s.user == user) {
                        self.load_saved(ui.ctx(), &user);
                    }
                }
                self.open_in_ui(ui, pal);
            });
        });
        if self.session.is_none() || done == Done::Close {
            return done;
        }
        if let Some(why) = &self.ended {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.add(egui::Label::new(egui::RichText::new(why).size(13.0).color(pal.red)).wrap());
            });
            ui.add_space(4.0);
        }
        // the screen is dark in both themes (colours made for a light background aren't what programs
        // expect): its colours are the dark theme's, and the strip above it follows the theme
        let pal = &crate::theme::DARK;
        let area = ui.available_rect_before_wrap().shrink2(vec2(8.0, 0.0));
        let view_only = crate::conn::view_only();
        ui.allocate_rect(area, Sense::hover());
        // (the screen's own id: the shortcuts are off while it has the keys)
        let resp = ui.interact(area, screen_id(), Sense::click_and_drag());
        let focused = ui.memory(|m| m.has_focus(screen_id()));
        follow_pointer(ui, &resp, focused, allow_keyboard);
        if focused {
            keep_keys(ui, screen_id());
        }
        let (cw, ch) = self.cell(ui);
        let grid = self.grid(ui, area);
        // (the grid starts on a whole pixel too)
        let origin = pos2(snap(ui.ctx(), area.min.x), snap(ui.ctx(), area.min.y));
        let focused = ui.memory(|m| m.has_focus(screen_id()));
        let Some(session) = self.session.as_mut() else { return done };
        session.resize(grid);
        if self.ended.is_none() {
            if let Some(code) = session.ended() {
                self.ended = Some(ended_text(code, &session.text()));
                // (SSH on a server goes off again once its terminal is over)
                self.hold = None;
            }
        }
        let (mouse_mode, mouse_enc) = session.parser.lock().map(|p| (p.screen().mouse_protocol_mode(), p.screen().mouse_protocol_encoding())).unwrap_or_default();
        // a program that asked for the mouse gets it (clicks, drags, the wheel), unless Shift is held:
        // then it selects text as in any terminal; View only lets nothing through
        let mouse_on = mouse_mode != vt100::MouseProtocolMode::None && !view_only && self.ended.is_none() && allow_keyboard && !ui.input(|i| i.modifiers.shift);
        if !mouse_on {
            self.mouse_held = None;
            self.mouse_at = None;
        }
        let at = |p: egui::Pos2| -> (u16, u16) { (((p.y - origin.y) / ch).floor().clamp(0.0, grid.0 as f32 - 1.0) as u16, ((p.x - origin.x) / cw).floor().clamp(0.0, grid.1 as f32 - 1.0) as u16) };
        let mut mouse: Vec<u8> = vec![];
        // the wheel scrolls back (or goes to the program); with Ctrl it sets the text's size (over the screen only)
        if resp.hovered() {
            let (wheel, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if (zoom - 1.0).abs() > 0.001 {
                self.size = (self.size * zoom).clamp(SIZE_LEAST, SIZE_MOST);
            }
            self.scroll_part += wheel / ch;
            let whole = self.scroll_part.trunc();
            self.scroll_part -= whole;
            if whole != 0.0 && mouse_on {
                // (a turn up is button 4, down 5; a line at a time, as many as the wheel turned)
                let cell = resp.hover_pos().map(at).unwrap_or_default();
                let mods = ui.input(|i| mouse_mods(i.modifiers));
                for _ in 0..(whole.abs() as usize).min(8) {
                    mouse.extend(mouse_bytes(if whole > 0.0 { 64 } else { 65 }, mods, false, false, cell, mouse_enc).unwrap_or_default());
                }
            } else if whole != 0.0 {
                self.scroll = (self.scroll as i64 + whole as i64).clamp(0, SCROLLBACK as i64) as usize;
                self.sel = None;
            }
        }
        if mouse_on {
            self.sel = None;
            for e in ui.input(|i| i.events.clone()) {
                match e {
                    Event::PointerButton { pos, button, pressed: true, modifiers } if area.contains(pos) && resp.hovered() => {
                        let code = match button {
                            egui::PointerButton::Primary => 0,
                            egui::PointerButton::Middle => 1,
                            egui::PointerButton::Secondary => 2,
                            _ => continue,
                        };
                        let cell = at(pos);
                        (self.mouse_held, self.mouse_at) = (Some(code), Some(cell));
                        mouse.extend(mouse_bytes(code, mouse_mods(modifiers), false, false, cell, mouse_enc).unwrap_or_default());
                    }
                    Event::PointerButton { pos, pressed: false, modifiers, .. } => {
                        // (its end is told even when the pointer has left the screen; X10 mode has none)
                        if let Some(code) = self.mouse_held.take() {
                            if mouse_mode != vt100::MouseProtocolMode::Press {
                                mouse.extend(mouse_bytes(code, mouse_mods(modifiers), false, true, at(pos), mouse_enc).unwrap_or_default());
                            }
                        }
                    }
                    Event::PointerMoved(pos) => {
                        let tell = match mouse_mode {
                            vt100::MouseProtocolMode::AnyMotion => self.mouse_held.is_some() || area.contains(pos),
                            vt100::MouseProtocolMode::ButtonMotion => self.mouse_held.is_some(),
                            _ => false,
                        };
                        let cell = at(pos);
                        if tell && self.mouse_at != Some(cell) {
                            self.mouse_at = Some(cell);
                            // (no button down: code 3, "none")
                            mouse.extend(mouse_bytes(self.mouse_held.unwrap_or(3), mouse_mods(ui.input(|i| i.modifiers)), true, false, cell, mouse_enc).unwrap_or_default());
                        }
                    }
                    _ => {}
                }
            }
        }
        if !mouse.is_empty() {
            session.send(&mouse);
        }
        // a right-click opens Copy and Paste, unless a program has the mouse (Shift takes it back, as
        // it does for selecting); it doesn't touch the selection
        let (mut menu_copy, mut menu_paste) = (false, false);
        let has_sel = self.sel.is_some();
        let can_paste = !view_only && self.ended.is_none();
        if !mouse_on || resp.context_menu_opened() {
            resp.context_menu(|ui| {
                if ui.add_enabled(has_sel, egui::Button::new("Copy").shortcut_text("Ctrl+Shift+C")).on_disabled_hover_text("Select some text first").clicked() {
                    menu_copy = true;
                    crate::app::close_menu(ui);
                }
                let why = if view_only { "View only is on: the terminal takes no keys" } else { "The session has ended" };
                if ui.add_enabled(can_paste, egui::Button::new("Paste").shortcut_text("Ctrl+Shift+V")).on_disabled_hover_text(why).clicked() {
                    menu_paste = true;
                    crate::app::close_menu(ui);
                }
            });
        }
        if menu_paste {
            // (the clipboard comes back as the same paste event Ctrl+Shift+V gives, and goes the same way)
            self.paste_asked = Some(Instant::now());
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.memory_mut(|m| m.request_focus(screen_id()));
        }
        let paste_asked = paste_is_asked(self.paste_asked);
        if !paste_asked {
            self.paste_asked = None;
        }
        let live = self.ended.is_none() && focused && allow_keyboard && !view_only;
        let (mut copy_sel, mut scroll_by) = (menu_copy, 0i64);
        let mut sent: Vec<u8> = vec![];
        let app_cursor = session.parser.lock().map(|p| p.screen().application_cursor()).unwrap_or(false);
        let bracketed = session.parser.lock().map(|p| p.screen().bracketed_paste()).unwrap_or(false);
        if focused && allow_keyboard {
            let (events, mods) = ui.input(|i| (i.events.clone(), i.modifiers));
            for e in events {
                match e {
                    // Ctrl+Shift+C copies the selection; Ctrl+C stops the command
                    Event::Copy if mods.shift => copy_sel = true,
                    Event::Copy => sent.push(0x03),
                    Event::Cut => sent.push(0x18),
                    // Ctrl+Shift+V pastes this computer's clipboard; Ctrl+V is the terminal's own
                    Event::Paste(t) if mods.shift || paste_asked => {
                        sent.extend(paste_bytes(&t, bracketed));
                        self.paste_asked = None;
                    }
                    Event::Paste(_) => sent.push(0x16),
                    Event::Text(t) => {
                        if mods.alt && !mods.ctrl {
                            sent.push(0x1b);
                        }
                        sent.extend(t.as_bytes());
                    }
                    Event::Key { key: Key::PageUp, pressed: true, modifiers, .. } if modifiers.shift => scroll_by += grid.0 as i64 - 1,
                    Event::Key { key: Key::PageDown, pressed: true, modifiers, .. } if modifiers.shift => scroll_by -= grid.0 as i64 - 1,
                    Event::Key { key, pressed: true, modifiers, .. } => sent.extend(key_bytes(key, modifiers, app_cursor).unwrap_or_default()),
                    _ => {}
                }
            }
        }
        if scroll_by != 0 {
            self.scroll = (self.scroll as i64 + scroll_by).clamp(0, SCROLLBACK as i64) as usize;
            self.sel = None;
        }
        if !sent.is_empty() && live {
            // what's typed takes the screen back to the bottom
            self.scroll = 0;
            self.sel = None;
            session.send(&sent);
        }
        // the screen: what the scroll asks, and what it has
        let mut parser = match session.parser.lock() {
            Ok(p) => p,
            Err(_) => return done,
        };
        parser.screen_mut().set_scrollback(self.scroll);
        self.scroll = parser.screen().scrollback();
        let (rows, cols) = {
            let (r, c) = parser.screen().size();
            (r.get(), c.get())
        };
        // the mouse: a drag selects (copied when it ends), a double click a word, a triple click a line
        let mut copy_now = copy_sel;
        if let Some(p) = resp.interact_pointer_pos().filter(|_| !mouse_on) {
            if resp.drag_started() {
                let c = at(p);
                self.sel = Some(Sel { anchor: c, head: c });
            } else if resp.dragged() {
                if let Some(s) = self.sel.as_mut() {
                    s.head = at(p);
                }
            }
            if resp.drag_stopped() && self.sel.map_or(false, |s| s.anchor != s.head) {
                copy_now = true;
            }
            if resp.triple_clicked() {
                let (r, _) = at(p);
                self.sel = Some(Sel { anchor: (r, 0), head: (r, cols - 1) });
                copy_now = true;
            } else if resp.double_clicked() {
                let (r, c) = at(p);
                let line: Vec<char> = (0..cols).map(|x| parser.screen().cell(r, x).map_or(' ', |cell| cell.contents().chars().next().unwrap_or(' '))).collect();
                let (a, b) = word_at(&line, c as usize);
                self.sel = Some(Sel { anchor: (r, a as u16), head: (r, b as u16) });
                copy_now = true;
            } else if resp.clicked() {
                self.sel = None;
            }
        }
        if copy_now {
            if let Some(s) = self.sel {
                let ((r0, c0), (r1, c1)) = s.ordered();
                let text = parser.screen().contents_between(r0, c0, r1, c1.saturating_add(1));
                if !text.trim().is_empty() {
                    ui.ctx().copy_text(text);
                    self.copied = Some(Instant::now());
                }
            }
        }
        // draw
        let painter = ui.painter_at(area);
        painter.rect_filled(area, CornerRadius::ZERO, pal.input);
        let font = FontId::monospace(self.size);
        let screen = parser.screen();
        // the backgrounds of all the cells first, then the text over them: an icon wider than its cell
        // runs into the next one, whose background is drawn before it, not over it
        let mut texts = vec![];
        for r in 0..rows {
            let mut c = 0u16;
            while c < cols {
                let Some(cell) = screen.cell(r, c) else { break };
                if cell.is_wide_continuation() {
                    c += 1;
                    continue;
                }
                let width = if cell.is_wide() { 2.0 } else { 1.0 };
                let (mut fg, mut bg) = (colour(pal, cell.fgcolor(), true, cell.bold()), colour(pal, cell.bgcolor(), false, false));
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if cell.dim() {
                    fg = fg.gamma_multiply(0.6);
                }
                let selected = self.sel.map_or(false, |s| s.has(r, c));
                if selected {
                    (fg, bg) = (pal.on_accent, pal.accent);
                }
                let pos = pos2(origin.x + c as f32 * cw, origin.y + r as f32 * ch);
                let rect = Rect::from_min_size(pos, vec2(cw * width, ch));
                if bg != pal.input {
                    painter.rect_filled(rect, CornerRadius::ZERO, bg);
                }
                let boxed = cell.contents().chars().next().filter(|_| cell.contents().chars().count() == 1).and_then(|ch| crate::termbox::shapes(ch, rect, ui.ctx().pixels_per_point(), fg, bg));
                if let Some(shapes) = boxed {
                    // lines and blocks are drawn, not typed, so they join up at any size
                    painter.extend(shapes);
                    if cell.underline() {
                        texts.push((pos, rect, "", fg, self.size, true));
                    }
                } else if cell.has_contents() && cell.contents() != " " {
                    // a glyph wider than its cell: it may take the next cell when that is empty, and is
                    // made smaller to fit when it isn't
                    let next_empty = !cell.is_wide() && screen.cell(r, c + 1).map_or(false, |n| !n.has_contents() || n.contents() == " ");
                    let room = if cell.is_wide() || next_empty { 2.0 } else { 1.0 };
                    let size = match cell.contents().chars().next() {
                        Some(ch) if !ch.is_ascii() && cell.contents().chars().count() == 1 => fitted_size(ch, ui.fonts_mut(|f| f.glyph_width(&font, ch)), cw * room, self.size),
                        _ => self.size,
                    };
                    texts.push((pos, rect, cell.contents(), fg, size, cell.underline()));
                } else if cell.underline() {
                    texts.push((pos, rect, "", fg, self.size, true));
                }
                c += if cell.is_wide() { 2 } else { 1 };
            }
        }
        for (pos, rect, text, fg, size, underline) in texts {
            if !text.is_empty() {
                if size == self.size {
                    painter.text(pos, Align2::LEFT_TOP, text, font.clone(), fg);
                } else {
                    painter.text(pos + vec2(0.0, ch / 2.0), Align2::LEFT_CENTER, text, FontId::monospace(size), fg);
                }
            }
            if underline {
                painter.line_segment([rect.left_bottom() - vec2(0.0, 1.0), rect.right_bottom() - vec2(0.0, 1.0)], Stroke::new(1.0_f32, fg));
            }
        }
        if self.scroll == 0 && !screen.hide_cursor() && self.ended.is_none() {
            let (r, c) = screen.cursor_position();
            let rect = Rect::from_min_size(pos2(origin.x + c as f32 * cw, origin.y + r as f32 * ch), vec2(cw, ch));
            if focused {
                painter.rect_filled(rect, CornerRadius::ZERO, pal.accent.gamma_multiply(0.7));
            } else {
                painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, pal.accent), egui::StrokeKind::Inside);
            }
        }
        if self.scroll > 0 {
            painter.text(pos2(area.max.x - 6.0, area.min.y + 4.0), Align2::RIGHT_TOP, format!("{} lines back: type to return", self.scroll), FontId::proportional(12.0), pal.ink_faint);
        }
        if view_only {
            painter.text(pos2(area.max.x - 6.0, area.max.y - 6.0), Align2::RIGHT_BOTTOM, "View only is on: the terminal takes no keys", FontId::proportional(12.0), pal.ink_faint);
        }
        drop(parser);
        // the machine's key, if this login took it
        let seen = session.seen.load(Ordering::Relaxed);
        if !self.was_known && !self.key_taken && seen != self.seen {
            self.key_taken = crate::ssh::known_hosts(KNOWN).and_then(|f| std::fs::read_to_string(f).ok()).map_or(false, |c| known_has(&c, self.address.trim()));
        }
        self.seen = seen;
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Modifiers {
        Modifiers::NONE
    }

    #[test]
    fn keys_are_what_a_terminal_sends() {
        assert_eq!(key_bytes(Key::Enter, none(), false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(Key::Backspace, none(), false), Some(vec![0x7f]));
        assert_eq!(key_bytes(Key::Tab, Modifiers::SHIFT, false), Some(b"\x1b[Z".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, none(), false), Some(b"\x1b[A".to_vec()));
        // (vim and the like ask for the other form)
        assert_eq!(key_bytes(Key::ArrowUp, none(), true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(Key::ArrowRight, Modifiers::CTRL, false), Some(b"\x1b[1;5C".to_vec()));
        assert_eq!(key_bytes(Key::Delete, none(), false), Some(b"\x1b[3~".to_vec()));
        assert_eq!(key_bytes(Key::F1, none(), false), Some(b"\x1bOP".to_vec()));
        assert_eq!(key_bytes(Key::F4, none(), false), Some(b"\x1bOS".to_vec()));
        assert_eq!(key_bytes(Key::F5, none(), false), Some(b"\x1b[15~".to_vec()));
        assert_eq!(key_bytes(Key::F12, none(), false), Some(b"\x1b[24~".to_vec()));
    }

    #[test]
    fn control_keys_are_control_characters_and_letters_are_text() {
        assert_eq!(key_bytes(Key::D, Modifiers::CTRL, false), Some(vec![4]));
        assert_eq!(key_bytes(Key::Z, Modifiers::CTRL, false), Some(vec![26]));
        assert_eq!(key_bytes(Key::A, Modifiers::CTRL | Modifiers::ALT, false), Some(vec![0x1b, 1]));
        assert_eq!(key_bytes(Key::OpenBracket, Modifiers::CTRL, false), Some(vec![0x1b]));
        // (a letter alone comes as text: sending it here too would type it twice)
        assert_eq!(key_bytes(Key::A, none(), false), None);
        assert_eq!(key_bytes(Key::A, Modifiers::SHIFT, false), None);
        assert_eq!(key_bytes(Key::Num1, Modifiers::CTRL, false), None);
    }

    #[test]
    fn a_paste_is_one_piece_with_no_commands_hidden_in_it() {
        assert_eq!(paste_bytes("ls\nls -l\r\n", false), b"ls\rls -l\r".to_vec());
        assert_eq!(paste_bytes("ls", true), b"\x1b[200~ls\x1b[201~".to_vec());
        // (an Escape in pasted text could end the paste early and run what follows)
        assert_eq!(paste_bytes("a\x1b[201~rm -rf x", true), b"\x1b[200~a[201~rm -rf x\x1b[201~".to_vec());
        assert_eq!(paste_bytes("a\tb\x07", false), b"a\tb".to_vec());
    }

    #[test]
    fn colours_are_the_dark_themes_and_the_256() {
        let dark = crate::theme::DARK;
        assert_eq!(colour(&dark, vt100::Color::Default, true, false), dark.ink);
        assert_eq!(colour(&dark, vt100::Color::Default, false, false), dark.input);
        assert_eq!(colour(&dark, vt100::Color::Idx(1), true, true), palette(9));
        assert_eq!(colour(&dark, vt100::Color::Idx(1), false, true), palette(1));
        assert_eq!(palette(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(palette(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(palette(232), Color32::from_rgb(8, 8, 8));
        // (white, as a program asks for it, is light: on the dark screen, in either theme)
        assert!(palette(7).r() > 180 && palette(15).r() > 230);
        assert_eq!(colour(&dark, vt100::Color::Rgb(1, 2, 3), true, false), Color32::from_rgb(1, 2, 3));
    }

    #[test]
    fn a_double_click_takes_a_word_and_a_selection_is_ordered() {
        let line: Vec<char> = "cd /etc/ssh  ls".chars().collect();
        assert_eq!(word_at(&line, 1), (0, 1));
        assert_eq!(word_at(&line, 5), (3, 10));
        assert_eq!(word_at(&line, 11), (11, 12));
        assert_eq!(word_at(&line, 99), (99, 99));
        let s = Sel { anchor: (3, 4), head: (1, 2) };
        assert_eq!(s.ordered(), ((1, 2), (3, 4)));
        assert!(s.has(2, 0) && s.has(1, 2) && s.has(3, 4) && !s.has(1, 1) && !s.has(3, 5));
    }

    #[test]
    fn a_first_visit_is_told_from_the_next_ones() {
        let file = "10.0.0.5 ssh-ed25519 AAAA\n[10.0.0.6]:2222,10.0.0.7 ssh-rsa BBBB\n";
        assert!(known_has(file, "10.0.0.5"));
        assert!(known_has(file, "10.0.0.7"));
        assert!(!known_has(file, "10.0.0.50"));
        assert!(!known_has("", "10.0.0.5"));
    }

    #[test]
    fn an_ended_session_says_why() {
        assert_eq!(ended_text(0, "logout\nConnection to 10.0.0.5 closed.\n"), "The session ended.");
        assert!(ended_text(255, "ssh: connect to host 10.0.0.5 port 22: Connection refused\n").contains("SSH is turned off on it."));
        assert!(ended_text(255, "root@10.0.0.5: Permission denied (publickey,password).\n").contains("password isn't right"));
        assert!(ended_text(255, "Connection to 10.0.0.5 closed by remote host.\n").contains("closed by remote host"));
    }

    /// A real ssh on a real terminal, with a fake `ssh` that prints what it was given: the
    /// password is in its environment only, never in its arguments.
    #[cfg(unix)]
    #[test]
    fn the_password_reaches_ssh_through_its_environment_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("svm-fake-term-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("ssh");
        std::fs::write(&fake, "#!/bin/sh\necho \"ARGS:$*\"\necho \"ENV:$SVM_ASKPASS_SECRET\"\nexit 3\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default()));
        let secret = crate::test_support::opaque("s3cret-pw");
        let mut s = Session::start("10.0.0.5", "root", &secret, None, &egui::Context::default(), (24, 80)).unwrap();
        let began = Instant::now();
        while s.ended().is_none() && began.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(s.ended(), Some(3));
        let text = s.text();
        let args = text.lines().find(|l| l.starts_with("ARGS:")).unwrap_or("");
        assert!(args.contains("-l root -- 10.0.0.5") && args.contains("vms_known_hosts"), "{}", text);
        assert!(!args.contains(&secret), "{}", args);
        assert!(text.contains(&format!("ENV:{}", secret)), "{}", text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With a real ssh server (this test is run by hand, in a container that has one: SVM_TEST_SSH_USER
    /// and SVM_TEST_SSH_PASSWORD are a login on 127.0.0.1): a login through the pseudo-terminal, a
    /// command typed, its answer on the screen, and `exit` ending the session with 0. The app's own
    /// answer to ssh's password question is stood in for by a script that prints the same variable.
    #[cfg(unix)]
    #[test]
    #[ignore]
    fn a_real_login_runs_a_command_and_exits() {
        use std::os::unix::fs::PermissionsExt;
        let (user, password) = (std::env::var("SVM_TEST_SSH_USER").unwrap(), std::env::var("SVM_TEST_SSH_PASSWORD").unwrap());
        let dir = std::env::temp_dir().join(format!("svm-real-term-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = dir.join("ask.sh");
        std::fs::write(&ask, "#!/bin/sh\necho \"$SVM_ASKPASS_SECRET\"\n").unwrap();
        let wrap = dir.join("ssh");
        std::fs::write(&wrap, format!("#!/bin/sh\nSSH_ASKPASS={} exec /usr/bin/ssh \"$@\"\n", ask.display())).unwrap();
        for f in [&ask, &wrap] {
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default()));
        let mut s = Session::start("127.0.0.1", &user, &password, None, &egui::Context::default(), (24, 80)).unwrap();
        let wait = |s: &mut Session, what: &str| {
            let began = Instant::now();
            while !s.text().contains(what) && s.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(s.text().contains(what), "no {:?} on: {}", what, s.text());
        };
        wait(&mut s, "$");
        s.send(b"echo RESULT$((6*7))\r");
        wait(&mut s, "RESULT42");
        assert!(!s.text().contains(&password));
        s.send(b"exit\r");
        let began = Instant::now();
        while s.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(s.ended(), Some(0), "{}", s.text());
        // (a wrong password: ssh ends with 255, and the reason is said)
        let mut bad = Session::start("127.0.0.1", &user, &crate::test_support::opaque("not-the-password"), None, &egui::Context::default(), (24, 80)).unwrap();
        let began = Instant::now();
        while bad.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(bad.ended(), Some(255));
        assert!(ended_text(255, &bad.text()).contains("password isn't right"), "{}", bad.text());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With a real ssh server (run by hand, in a container that has one: SVM_TEST_SSH_USER is a login
    /// on 127.0.0.1 and SVM_TEST_SSH_KEY a private key file it accepts, SVM_TEST_SSH_PASSPHRASE its
    /// passphrase, if any): the login through the key works with no password, the key's files are gone
    /// once it has logged in (ssh runs the removal itself) while the session goes on, a key the server
    /// doesn't know is refused, and its files are gone when the login has failed.
    #[cfg(unix)]
    #[test]
    #[ignore]
    fn a_real_login_with_a_key_works_and_leaves_no_key_file() {
        let user = std::env::var("SVM_TEST_SSH_USER").unwrap();
        let (private, public) = crate::sshkey::read_private(std::path::Path::new(&std::env::var("SVM_TEST_SSH_KEY").unwrap())).unwrap();
        let passphrase = std::env::var("SVM_TEST_SSH_PASSPHRASE").unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("svm-real-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // (the askpass is this test's stand-in: it prints what the app's own would, by the prompt)
        let ask = dir.join("ask.sh");
        std::fs::write(&ask, "#!/bin/sh
case \"$1\" in *assphrase*) echo \"$SVM_ASKPASS_PASSPHRASE\";; *) echo \"$SVM_ASKPASS_SECRET\";; esac\n").unwrap();
        let wrap = dir.join("ssh");
        std::fs::write(&wrap, format!("#!/bin/sh\nSSH_ASKPASS={} exec /usr/bin/ssh \"$@\"\n", ask.display())).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            for f in [&ask, &wrap] {
                std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default()));
        let wait_for = |s: &mut Session, what: &str| {
            let began = Instant::now();
            while !s.text().contains(what) && s.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(s.text().contains(what), "no {:?} on: {}", what, s.text());
        };
        let key = KeyLogin { private: private.clone(), public: public.clone(), passphrase };
        let mut s = Session::start("127.0.0.1", &user, "", Some(&key), &egui::Context::default(), (24, 80)).unwrap();
        let file = s.key.as_ref().unwrap().path().to_path_buf();
        assert!(file.exists());
        wait_for(&mut s, "$");
        s.send(b"echo RESULT$((6*7))\r");
        wait_for(&mut s, "RESULT42");
        // (ssh has removed them itself: the session is still open)
        assert!(s.ended().is_none() && !file.exists(), "the key's file is still there after the login");
        s.send(b"exit\r");
        let began = Instant::now();
        while s.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(s.ended(), Some(0), "{}", s.text());
        assert!(!file.parent().unwrap().exists());
        // (a key the server doesn't know: refused, and the folder goes with the end of the login)
        let other = dir.join("other");
        let made = std::process::Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(&other).status().unwrap();
        assert!(made.success());
        let (wrong, _) = crate::sshkey::read_private(&other).unwrap();
        let mut bad = Session::start("127.0.0.1", &user, "", Some(&KeyLogin { private: wrong, ..KeyLogin::default() }), &egui::Context::default(), (24, 80)).unwrap();
        let folder = bad.key.as_ref().unwrap().path().parent().unwrap().to_path_buf();
        let began = Instant::now();
        while bad.ended().is_none() && began.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(bad.ended(), Some(255), "{}", bad.text());
        assert!(!folder.exists(), "the key's folder is still there after a failed login");
        assert!(ended_text(255, &bad.text()).contains("key isn't one it knows"), "{}", bad.text());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_icon_wider_than_its_cell_is_made_to_fit_the_room_it_has() {
        // (an icon is 14 wide at size 14: a cell of Hack is 8.4)
        let (cell, icon) = (8.4_f32, 14.0_f32);
        // the next cell empty: two cells, and it fits as it is
        assert_eq!(fitted_size('\u{f30a}', icon, 2.0 * cell, 14.0), 14.0);
        // the next cell not empty: one cell, and it is made smaller to fit
        let s = fitted_size('\u{f30a}', icon, cell, 14.0);
        assert!(s < 14.0 && (s * icon / 14.0 - cell).abs() < 0.01, "{}", s);
        // letters and the Powerline arrows are as they are
        assert_eq!(fitted_size('e', cell, cell, 14.0), 14.0);
        assert_eq!(fitted_size('\u{e0b0}', icon, cell, 14.0), 14.0);
        // something wider than two cells is made smaller even with room
        assert!(fitted_size('\u{f30a}', 30.0, 2.0 * cell, 14.0) < 14.0);
    }

    #[test]
    fn cells_are_whole_pixels_so_no_line_shows_between_coloured_ones() {
        // (at 1 and at 1.25 screen pixels to the point: the edges land on pixels both times)
        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            for w in [8.43_f32, 8.4, 7.0, 0.2] {
                let v = snap_to(ppp, w) * ppp;
                assert!((v - v.round()).abs() < 1e-4 && v >= 1.0, "{} at {}: {}", w, ppp, v);
            }
        }
    }

    #[test]
    fn with_no_ssh_program_the_help_says_how_to_get_one() {
        assert!(no_ssh_help().starts_with("This computer has no ssh program (OpenSSH)."));
        assert!(no_ssh_help().len() > crate::ssh::NO_SSH.len());
    }

    #[test]
    fn the_mouse_is_told_in_the_encoding_the_program_asked_for() {
        use vt100::MouseProtocolEncoding::{Default as Old, Sgr, Utf8};
        // SGR: a press, its release (the same button, ending in m), the wheel, motion, Ctrl
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 0), Sgr).unwrap(), b"\x1b[<0;1;1M");
        assert_eq!(mouse_bytes(0, 0, false, true, (4, 9), Sgr).unwrap(), b"\x1b[<0;10;5m");
        assert_eq!(mouse_bytes(2, 0, false, false, (2, 4), Sgr).unwrap(), b"\x1b[<2;5;3M");
        assert_eq!(mouse_bytes(64, 0, false, false, (2, 4), Sgr).unwrap(), b"\x1b[<64;5;3M");
        assert_eq!(mouse_bytes(65, 0, false, false, (2, 4), Sgr).unwrap(), b"\x1b[<65;5;3M");
        assert_eq!(mouse_bytes(0, 0, true, false, (1, 1), Sgr).unwrap(), b"\x1b[<32;2;2M");
        assert_eq!(mouse_bytes(3, 0, true, false, (1, 1), Sgr).unwrap(), b"\x1b[<35;2;2M");
        assert_eq!(mouse_bytes(0, mouse_mods(Modifiers { ctrl: true, alt: true, ..Modifiers::NONE }), false, false, (0, 0), Sgr).unwrap(), b"\x1b[<24;1;1M");
        // the old one: one byte each, 32 added; a release is button 3; it can't reach past 223
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 0), Old).unwrap(), vec![0x1b, b'[', b'M', 32, 33, 33]);
        assert_eq!(mouse_bytes(0, 0, false, true, (0, 0), Old).unwrap(), vec![0x1b, b'[', b'M', 35, 33, 33]);
        assert_eq!(mouse_bytes(64, 0, false, false, (9, 19), Old).unwrap(), vec![0x1b, b'[', b'M', 96, 52, 42]);
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 222), Old).unwrap()[4], 255);
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 223), Old), None);
        // UTF-8: the same, with the numbers as characters, so it reaches further
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 0), Utf8).unwrap(), vec![0x1b, b'[', b'M', 32, 33, 33]);
        assert_eq!(mouse_bytes(0, 0, false, false, (0, 300), Utf8).unwrap(), vec![0x1b, b'[', b'M', 32, 0xc5, 0x8d, 33]);
    }

    #[test]
    fn a_program_that_asks_for_the_mouse_is_seen_in_what_it_sent() {
        let mut p = vt100::Parser::new(nz(24), nz(80), 0);
        assert_eq!(p.screen().mouse_protocol_mode(), vt100::MouseProtocolMode::None);
        p.process(b"\x1b[?1002h\x1b[?1006h");
        assert_eq!(p.screen().mouse_protocol_mode(), vt100::MouseProtocolMode::ButtonMotion);
        assert_eq!(p.screen().mouse_protocol_encoding(), vt100::MouseProtocolEncoding::Sgr);
        p.process(b"\x1b[?1002l\x1b[?1006l");
        assert_eq!(p.screen().mouse_protocol_mode(), vt100::MouseProtocolMode::None);
    }

    #[test]
    fn a_paste_asked_from_the_menu_is_waited_for_a_moment_only() {
        assert!(!paste_is_asked(None));
        assert!(paste_is_asked(Some(Instant::now())));
        assert!(!paste_is_asked(Some(Instant::now() - Duration::from_secs(2))));
    }
}
