//! Updating a pool from its update channel (XenServer 8 and later): what's waiting, fetching the
//! latest from the channel, and installing them on every server, the coordinator first. A server
//! an update needs restarted is emptied first (its VMs moved to the others), restarted, and back
//! before the next. VMs that can't move (on its own storage…) are never shut down unless asked:
//! the update stops before that server instead, checked for every server before anything starts.
//! It starts when told to, or at a day and time chosen here (update_schedule.rs).

use crate::app::{FrameLine, dialog_body, dialog_button, dialog_buttons, dialog_window, Look};
use crate::conn::{Connection, Said, Trace};
use crate::newvm::{alert, transcript};
use crate::icons::paint_glyph;
use crate::model::*;
use crate::theme::Pal;
use crate::update_schedule::{Form, Scheduled};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, CornerRadius, Sense, Ui};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The heights of the boxes with the update's steps and with its calls.
const STEPS_HEIGHT: f32 = 170.0;
const SHELL_HEIGHT: f32 = 180.0;

/// How long a server may take to come back from a restart; and, once it's taken longer, how long
/// it's still waited for, to take VMs again and start its own (the servers after it are left).
const BACK_WITHIN: Duration = Duration::from_secs(40 * 60);
const GIVE_UP_AFTER: Duration = Duration::from_secs(12 * 3600);

/// How a step of an update went.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StepState {
    Doing,
    Done,
    Failed,
}

/// An update under way: its steps as they go (what, how it went, more about it), how it ended,
/// and every call made to the server with its answer (its log entry's), the steps among them.
pub struct UpdateRun {
    /// (and when each began)
    steps: Mutex<Vec<(String, StepState, String, Instant)>>,
    end: Mutex<Option<Result<String, String>>>,
    /// What's left to do by hand though it went on (VMs that didn't start again…).
    left: Mutex<Vec<String>>,
    /// Who is asked about VMs that can't move (none: the update refuses), and what was answered.
    asker: Mutex<Option<Asker>>,
    decided: Mutex<Decisions>,
    /// How high availability was set up when this run turned it off (to set it up the same again).
    ha_off: Mutex<Option<crate::conn::HaSettings>>,
    pub trace: Arc<Trace>,
}

impl UpdateRun {
    pub fn new(trace: Arc<Trace>) -> UpdateRun {
        UpdateRun { steps: Mutex::new(vec![]), end: Mutex::new(None), left: Mutex::new(vec![]), asker: Mutex::new(None), decided: Mutex::new(Decisions::new()), ha_off: Mutex::new(None), trace }
    }
    pub fn set_asker(&self, a: Asker) {
        *self.asker.lock().unwrap() = Some(a);
    }
    fn can_ask(&self) -> bool {
        self.asker.lock().unwrap().is_some()
    }
    /// Puts the VMs that haven't been answered for to the asker (the update waits for the answer).
    fn ask(&self, vms: &[StuckVm]) -> Result<(), String> {
        let new: Vec<StuckVm> = vms.iter().filter(|v| !self.decided.lock().unwrap().contains_key(&v.vm)).cloned().collect();
        if new.is_empty() {
            return Ok(());
        }
        let asker = self.asker.lock().unwrap().clone().ok_or("nobody to ask")?;
        match asker(new) {
            Some(d) => {
                self.decided.lock().unwrap().extend(d);
                Ok(())
            }
            None => Err("you cancelled the update".into()),
        }
    }
    fn choice(&self, vm: &str) -> Option<Choice> {
        self.decided.lock().unwrap().get(vm).copied()
    }
    pub(crate) fn leave(&self, text: impl Into<String>) {
        self.left.lock().unwrap().push(text.into());
    }
    pub fn left(&self) -> Vec<String> {
        self.left.lock().unwrap().clone()
    }
    pub(crate) fn begin(&self, text: impl Into<String>) -> usize {
        let text = text.into();
        self.trace.push(Said::Note, format!("# {}", text));
        let mut s = self.steps.lock().unwrap();
        s.push((text, StepState::Doing, String::new(), Instant::now()));
        s.len() - 1
    }
    pub(crate) fn rename(&self, i: usize, text: impl Into<String>) {
        if let Some(s) = self.steps.lock().unwrap().get_mut(i) {
            s.0 = text.into();
        }
    }
    pub(crate) fn end(&self, i: usize, state: StepState, more: impl Into<String>) {
        let more = more.into();
        if state == StepState::Failed {
            self.trace.push(Said::Error, more.clone());
        }
        if let Some(s) = self.steps.lock().unwrap().get_mut(i) {
            (s.1, s.2) = (state, more);
        }
    }
    pub fn steps(&self) -> Vec<(String, StepState, String, Instant)> {
        self.steps.lock().unwrap().clone()
    }
    pub fn finish(&self, result: Result<String, String>) {
        *self.end.lock().unwrap() = Some(result);
    }
    /// How it ended (None while it goes on).
    pub fn ended(&self) -> Option<Result<String, String>> {
        self.end.lock().unwrap().clone()
    }
}

/// What becomes of the running VMs that can't move off a server that restarts (their disks on its
/// own storage…): nothing (the update doesn't start), moved with their disks to another server
/// and back after, or shut down and started again after.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stuck {
    Keep,
    Carry,
    ShutDown,
}

/// A running VM of an XCP-ng server that can't move off it, for the question put to you: what it
/// is, where, why (in words), whether it can go with its disks to another server's storage, and
/// whether it can be shut down cleanly (its guest tools answer).
#[derive(Clone, Debug, PartialEq)]
pub struct StuckVm {
    pub vm: String,
    pub name: String,
    pub host: String,
    pub host_name: String,
    pub why: String,
    pub carryable: bool,
    pub clean: bool,
}

/// What is to become of a VM that can't move: shut down (started again after its server is back),
/// or moved with its disks to another server's storage (and back after).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    ShutDown,
    Carry,
}

pub type Decisions = std::collections::HashMap<String, Choice>;

/// Asks you about VMs that can't move: what to do with each; none when the update is cancelled.
pub type Asker = Arc<dyn Fn(Vec<StuckVm>) -> Option<Decisions> + Send + Sync>;

/// What a carried VM needs: the running VMs (memory, disks), the storage, each server's free
/// memory, and the servers' names.
#[derive(Clone, Default)]
pub struct MoveData {
    pub vms: Vec<PlanVm>,
    pub srs: Vec<PlanSr>,
    pub room: Vec<(String, i64)>,
    pub hosts: Vec<(String, String)>,
}

impl std::fmt::Debug for MoveData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MoveData({} VMs)", self.vms.len())
    }
}

impl MoveData {
    fn plan(&self) -> Plan {
        Plan {
            hash: String::new(),
            restart: false,
            stuck: Stuck::Keep,
            hosts: self.hosts.iter().map(|(r, n)| PlanHost { rref: r.clone(), name: n.clone(), updates: 0, restart: false, pending_restart: false }).collect(),
            vm_names: vec![],
            vms: self.vms.clone(),
            srs: self.srs.clone(),
            room: self.room.clone(),
        }
    }
}

/// A running VM, for carrying it off with its disks: its memory, and each disk's position, size and
/// storage.
#[derive(Clone)]
pub struct PlanVm {
    pub rref: String,
    pub mem: i64,
    pub disks: Vec<(String, i64, String)>,
}

/// Storage a carried VM's disks could go to: its room, the servers that see it, and whether it
/// can send or take a running VM's disk (live storage migration).
#[derive(Clone)]
pub struct PlanSr {
    pub rref: String,
    pub free: i64,
    pub seen_by: Vec<String>,
    pub live_out: bool,
    pub live_in: bool,
}

/// What an update does: the hash of the updates to install, whether servers restart when they
/// need to, what becomes of the VMs that can't move off them, each server (the coordinator
/// first), the VMs' names; and, for carrying VMs off, the running ones, the storage, and each
/// server's free memory.
pub struct Plan {
    pub hash: String,
    pub restart: bool,
    pub stuck: Stuck,
    pub hosts: Vec<PlanHost>,
    pub vm_names: Vec<(String, String)>,
    pub vms: Vec<PlanVm>,
    pub srs: Vec<PlanSr>,
    pub room: Vec<(String, i64)>,
}

impl Plan {
    fn vm_name<'a>(&'a self, r: &'a str) -> &'a str {
        self.vm_names.iter().find(|v| v.0 == r).map_or(r, |v| v.1.as_str())
    }
    /// `text` with the references in it named (its VMs' and servers').
    fn named(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (r, name) in &self.vm_names {
            out = out.replace(r.as_str(), name);
        }
        for h in &self.hosts {
            out = out.replace(h.rref.as_str(), &h.name);
        }
        out
    }
    fn host_name<'a>(&'a self, r: &'a str) -> &'a str {
        self.hosts.iter().find(|h| h.rref == r).map_or(r, |h| h.name.as_str())
    }

    /// Where a VM stuck on server `h` can go with its disks: the other server with the most memory
    /// free (beside what's been `used` there already), and storage it sees for each disk it doesn't
    /// see already (its own first, then the roomiest): the server, and each disk's position and new
    /// storage.
    fn place(&self, h: &str, vm: &PlanVm, used: &[(String, i64)]) -> Option<(String, Vec<(String, String)>)> {
        let used_of = |r: &str| used.iter().filter(|u| u.0 == r).map(|u| u.1).sum::<i64>();
        let mut hosts: Vec<(&String, i64)> = self.room.iter().filter(|(r, _)| r != h).map(|(r, free)| (r, free - used_of(r))).filter(|(_, free)| *free >= vm.mem).collect();
        hosts.sort_by_key(|(_, free)| -free);
        'hosts: for (t, _) in hosts {
            let mut moves: Vec<(String, String)> = vec![];
            let mut taken: Vec<(String, i64)> = used.to_vec();
            for (dev, size, sr) in &vm.disks {
                let sees = |x: &PlanSr| x.seen_by.iter().any(|s| s == t);
                if self.srs.iter().any(|x| x.rref == *sr && sees(x)) {
                    continue;
                }
                // (it goes live: its storage must send it, the new one take it)
                if self.srs.iter().any(|x| x.rref == *sr && !x.live_out) {
                    return None;
                }
                let room = |x: &PlanSr| x.free - taken.iter().filter(|u| u.0 == x.rref).map(|u| u.1).sum::<i64>();
                let best = self.srs.iter().filter(|x| sees(x) && x.live_in && room(x) >= *size).max_by_key(|x| (x.seen_by.len() == 1, room(x)));
                match best {
                    Some(x) => {
                        moves.push((dev.clone(), x.rref.clone()));
                        taken.push((x.rref.clone(), *size));
                    }
                    None => continue 'hosts,
                }
            }
            return Some((t.clone(), moves));
        }
        None
    }

    /// The servers it restarts.
    fn restarts(&self) -> impl Iterator<Item = &PlanHost> {
        self.hosts.iter().filter(move |h| self.restart && ((h.updates > 0 && h.restart) || h.pending_restart))
    }
    /// VMs that can't move off a server, in words: "Mail Relay on demo-host-02 (its disks are on
    /// this server's own storage)".
    fn stuck_words(&self, host: &str, stuck: &[(String, String)]) -> String {
        stuck.iter().map(|(vm, why)| format!("{} on {} ({})", self.vm_name(vm), host, why_stuck(why))).collect::<Vec<_>>().join(", ")
    }
}

/// A VM that can't move off its server only because its disks are on that server's own storage:
/// it can go with them.
fn carryable(why: &str) -> bool {
    matches!(why.split_whitespace().next().unwrap_or_default().to_uppercase().as_str(), "VM_REQUIRES_SR" | "VM_REQUIRES_VDI")
}

/// Why a VM can't move off its server (host.get_vms_which_prevent_evacuation's error code), in words.
pub(crate) fn why_stuck(reason: &str) -> String {
    let code = reason.split_whitespace().next().unwrap_or_default().to_uppercase();
    match code.as_str() {
        "VM_REQUIRES_SR" | "VM_REQUIRES_VDI" => "its disks are on this server's own storage".into(),
        "HOST_NOT_ENOUGH_FREE_MEMORY" | "HOST_NOT_ENOUGH_PCPUS" => "the other servers haven't room for it".into(),
        "NO_HOSTS_AVAILABLE" => "no other server can take it".into(),
        "VM_REQUIRES_NETWORK" => "its network isn't on the other servers".into(),
        "VM_LACKS_FEATURE" | "VM_LACKS_FEATURE_SUSPEND" | "VM_MISSING_PV_DRIVERS" | "VM_OLD_PV_DRIVERS" => "it hasn't the guest tools to move".into(),
        "VM_HAS_PCI_ATTACHED" | "VM_REQUIRES_GPU" | "VM_HAS_VGPU" | "VGPU_TYPE_NOT_SUPPORTED" | "VM_HAS_SRIOV_VIF" => "it uses a device of this server (PCI passthrough)".into(),
        "VM_AFFINITY_HOST" => "it is tied to this server (its affinity)".into(),
        "VM_MIGRATE_BLOCKED" | "OPERATION_BLOCKED" => "it is set not to be migrated (the do-not-migrate flag)".into(),
        "" => "the server didn't say why".into(),
        "NO_ROOM" => "no other server has the memory, and storage that takes running VMs' disks, for it".into(),
        c => c.to_lowercase().replace('_', " "),
    }
}

/// A server in an update: how many updates it lacks, whether they need it restarted, and whether
/// it must restart for ones installed before.
#[derive(Clone)]
pub struct PlanHost {
    pub rref: String,
    pub name: String,
    pub updates: usize,
    pub restart: bool,
    pub pending_restart: bool,
}

/// A readiness problem (an error code and its details) in words, servers named.
fn in_words(problem: &str, hosts: &[PlanHost]) -> String {
    let mut words: Vec<String> = problem.split([' ', ';', ',']).filter(|w| !w.is_empty()).map(String::from).collect();
    for w in words.iter_mut() {
        if let Some(h) = hosts.iter().find(|h| h.rref == *w) {
            *w = h.name.clone();
        }
    }
    let code = words.first().cloned().unwrap_or_default();
    let rest = words[1..].join(" ");
    match code.to_uppercase().as_str() {
        "HA_IS_ENABLED" => "High availability is on: turn it off while the pool updates".into(),
        "HOST_OFFLINE" => format!("{} is off: every server must be on", or(&rest, "A server")),
        "WLB_ENABLED" => "Workload balancing is on: turn it off while the pool updates".into(),
        _ => words.join(" "),
    }
}

/// Updates the pool as `plan` says, step by step into `run`; `restarting` is told of each server
/// about to restart (false), and back (true). In words, what was done, or why it stopped.
pub fn run(conn: &dyn Connection, plan: &Plan, r: &UpdateRun, restarting: &dyn Fn(&str, bool)) -> Result<String, String> {
    let i = r.begin("Checking the pool can be updated");
    match conn.update_readiness() {
        Ok(p) if p.is_empty() => r.end(i, StepState::Done, ""),
        Ok(p) => {
            let why = p.iter().map(|x| in_words(x, &plan.hosts)).collect::<Vec<_>>().join("; ");
            r.end(i, StepState::Failed, why.clone());
            return Err(why);
        }
        Err(e) => {
            r.end(i, StepState::Failed, e.message());
            return Err(e.message());
        }
    }
    // no VM is shut down: every server that restarts must be able to empty (those carried off with
    // their disks must have somewhere to go), checked before anything
    if plan.stuck != Stuck::ShutDown && plan.restarts().next().is_some() {
        let i = r.begin("Checking every VM can move while its server restarts");
        let mut cant: Vec<String> = vec![];
        for h in plan.restarts() {
            match conn.vms_blocking_evacuation(&h.rref) {
                Ok(stuck) if plan.stuck == Stuck::Carry => {
                    let left: Vec<(String, String)> = stuck
                        .into_iter()
                        .filter_map(|(vm, why)| match plan.vms.iter().find(|v| v.rref == vm) {
                            Some(v) if carryable(&why) && plan.place(&h.rref, v, &[]).is_some() => None,
                            _ if carryable(&why) => Some((vm, "NO_ROOM".to_string())),
                            _ => Some((vm, why)),
                        })
                        .collect();
                    if !left.is_empty() {
                        cant.push(plan.stuck_words(&h.name, &left));
                    }
                }
                Ok(stuck) if stuck.is_empty() => {}
                Ok(stuck) => cant.push(plan.stuck_words(&h.name, &stuck)),
                Err(e) => cant.push(format!("{} couldn't say ({})", h.name, e.message())),
            }
        }
        if !cant.is_empty() {
            r.end(i, StepState::Failed, format!("Can't move: {}", cant.join("; ")));
            return Err("nothing was changed, as no VM is to be shut down. Move the VMs above, or choose to shut them down for their server's restart".into());
        }
        r.end(i, StepState::Done, "");
    }
    // each server taking VMs before or not: as it is after. (Installing stops a server taking VMs,
    // as XCP-ng does it, and nothing starts it again; a restart may.)
    let took: std::collections::HashMap<String, bool> = plan.hosts.iter().map(|h| (h.rref.clone(), conn.host_enabled(&h.rref).unwrap_or(true))).collect();
    let (mut updated, mut restarted, mut later): (usize, usize, Vec<String>) = (0, 0, vec![]);
    let todo: Vec<&PlanHost> = plan.hosts.iter().filter(|h| h.updates > 0 || (h.pending_restart && plan.restart)).collect();
    for (n, h) in todo.iter().copied().enumerate() {
        // back from its restart later than it should
        let late = std::cell::Cell::new(false);
        let took = took.get(&h.rref).copied().unwrap_or(true);
        // it takes VMs again, as it did before (a step only when it doesn't now)
        let take_again = || {
            if !took || conn.host_enabled(&h.rref).unwrap_or(false) {
                return;
            }
            let i = r.begin(format!("{}: taking VMs again", h.name));
            match conn.enable_host(&h.rref) {
                Ok(()) => r.end(i, StepState::Done, ""),
                Err(e) if e.code == "HOST_DISABLED_UNTIL_REBOOT" => {
                    r.end(i, StepState::Failed, "XCP-ng lets it take VMs again only once it restarts");
                    r.leave(format!("restart {}: it takes VMs again after that", h.name));
                }
                Err(e) => {
                    r.end(i, StepState::Failed, plan.named(&e.message()));
                    r.leave(format!("let {} take VMs again (Take VMs again, on its page)", h.name));
                }
            }
        };
        let fail = |i: usize, e: String| -> Result<String, String> {
            let e = plan.named(&e);
            r.end(i, StepState::Failed, e.clone());
            Err(format!("{}: {}", h.name, e))
        };
        // its VMs leave first when it'll restart: those that can't, carried off with their disks
        // (when so chosen; back after), or shut down (started again after)
        let mut stopped: Vec<String> = vec![];
        let mut carried: Vec<(String, Vec<(String, String)>)> = vec![];
        let mut emptied = false;
        let carry = |carried: &mut Vec<(String, Vec<(String, String)>)>| -> Result<(), String> {
            let stuck = conn.vms_blocking_evacuation(&h.rref).unwrap_or_default();
            let mut used: Vec<(String, i64)> = vec![];
            for (vm, why) in stuck {
                let name = plan.vm_name(&vm).to_string();
                let i = r.begin(format!("{}: moving {} with its disks to another server", h.name, name));
                let Some(v) = plan.vms.iter().find(|v| v.rref == vm).filter(|_| carryable(&why)) else {
                    return fail(i, format!("stopped here, nothing shut down: {} can't move ({})", name, why_stuck(&why))).map(|_| ());
                };
                let Some((t, moves)) = plan.place(&h.rref, v, &used) else {
                    return fail(i, format!("stopped here, nothing shut down: no other server has the memory and storage for {}", name)).map(|_| ());
                };
                let size: i64 = moves.iter().filter_map(|(dev, _)| v.disks.iter().find(|d| d.0 == *dev)).map(|d| d.1).sum();
                r.rename(i, format!("{}: moving {} with its disks ({}) to {}", h.name, name, fmt_bytes(size), plan.host_name(&t)));
                let now = match conn.vm_disks(&vm) {
                    Ok((_, now)) => now,
                    Err(e) => return fail(i, e.message()).map(|_| ()),
                };
                let disks: Vec<(String, String)> = moves.iter().filter_map(|(dev, sr)| now.iter().find(|d| d.0 == *dev).map(|d| (d.1.clone(), sr.clone()))).collect();
                if let Err(e) = conn.move_vm(&MoveVm { vm: vm.clone(), host: t.clone(), disks, eject: None, running: true }) {
                    return fail(i, e.message()).map(|_| ());
                }
                r.end(i, StepState::Done, "Running all along; it comes back after the restart");
                used.push((t.clone(), v.mem));
                for (dev, sr) in &moves {
                    used.push((sr.clone(), v.disks.iter().find(|d| d.0 == *dev).map_or(0, |d| d.1)));
                }
                carried.push((vm.clone(), v.disks.iter().map(|(dev, _, sr)| (dev.clone(), sr.clone())).collect()));
            }
            Ok(())
        };
        let bring_back = |carried: &[(String, Vec<(String, String)>)]| {
            for (vm, home) in carried {
                let name = plan.vm_name(vm).to_string();
                let i = r.begin(format!("{}: bringing {} back with its disks", h.name, name));
                let back = conn.vm_disks(vm).and_then(|(running, now)| {
                    let disks = now.iter().filter_map(|(dev, vdi, sr)| home.iter().find(|d| d.0 == *dev && d.1 != *sr).map(|d| (vdi.clone(), d.1.clone()))).collect();
                    conn.move_vm(&MoveVm { vm: vm.clone(), host: h.rref.clone(), disks, eject: None, running })
                });
                match back {
                    Ok(()) => r.end(i, StepState::Done, ""),
                    Err(e) => {
                        r.end(i, StepState::Failed, plan.named(&e.message()));
                        r.leave(format!("move {} back to {} (Move, on its page)", name, h.name));
                    }
                }
            }
        };
        let empty = |stopped: &mut Vec<String>, carried: &mut Vec<(String, Vec<(String, String)>)>| -> Result<(), String> {
            if plan.stuck == Stuck::Carry {
                if let Err(e) = carry(carried) {
                    bring_back(carried);
                    return Err(e);
                }
            }
            let i = r.begin(format!("{}: emptying it for its restart", h.name));
            match conn.empty_host(&h.rref, plan.stuck == Stuck::ShutDown) {
                Ok((s, moved)) => {
                    // what happened to each of its VMs: shut down (only those that can't move) or moved
                    let mut said = vec![];
                    if !s.is_empty() {
                        let names: Vec<&str> = s.iter().map(|v| plan.vm_name(v)).collect();
                        said.push(format!("shut down, as they can't move (started again after the restart): {}", names.join(", ")));
                    }
                    said.push(match moved {
                        0 => "no other VM was running there".to_string(),
                        1 => "1 VM moved to another server, running all along".to_string(),
                        n => format!("{} VMs moved to the other servers, running all along", n),
                    });
                    let mut text = said.join("; ");
                    text[..1].make_ascii_uppercase();
                    r.end(i, StepState::Done, text);
                    *stopped = s;
                    Ok(())
                }
                // (what can't move now, in words: it may have changed since the first check)
                Err(e) if e.code == "VMS_CANT_MOVE" => {
                    let stuck = conn.vms_blocking_evacuation(&h.rref).unwrap_or_default();
                    let names = if stuck.is_empty() { e.details.iter().map(|v| plan.vm_name(v).to_string()).collect::<Vec<_>>().join(", ") } else { plan.stuck_words(&h.name, &stuck) };
                    bring_back(carried);
                    fail(i, format!("stopped here, nothing shut down: {} can't move", names)).map(|_| ())
                }
                Err(e) => {
                    bring_back(carried);
                    fail(i, e.message()).map(|_| ())
                }
            }
        };
        if plan.restart && (h.restart || (h.updates == 0 && h.pending_restart)) {
            empty(&mut stopped, &mut carried)?;
            emptied = true;
        }
        let mut pending: Vec<String> = vec![];
        if h.updates > 0 {
            let i = r.begin(format!("{}: installing {} update{}", h.name, h.updates, if h.updates == 1 { "" } else { "s" }));
            match conn.apply_updates(&h.rref, &plan.hash) {
                Ok(said) => r.end(i, StepState::Done, said.join("; ")),
                Err(e) => {
                    let out = fail(i, e.message());
                    take_again();
                    if emptied {
                        start_again(conn, r, plan, h, &stopped);
                        bring_back(&carried);
                    }
                    return out;
                }
            }
            updated += 1;
            // what it must do now, as it says (else as the updates said)
            pending = conn.pending_guidance(&h.rref).unwrap_or_else(|_| if h.restart { vec!["reboot_host".into()] } else { vec![] });
        } else if h.pending_restart {
            pending = vec!["reboot_host".into()];
        }
        let reboot = pending.iter().any(|g| g.starts_with("reboot_host"));
        if reboot && plan.restart {
            if !emptied {
                empty(&mut stopped, &mut carried)?;
            }
            restarting(&h.rref, false);
            let i = r.begin(format!("{}: restarting (back in a few minutes)", h.name));
            let since = Instant::now();
            let wait_on = || {
                if !late.replace(true) {
                    r.rename(i, format!("{}: restarting (not back after {} minutes: look at its screen; still waiting, to start its VMs once it is)", h.name, BACK_WITHIN.as_secs() / 60));
                }
                since.elapsed() < GIVE_UP_AFTER
            };
            if let Err(e) = conn.restart_host_and_wait(&h.rref, BACK_WITHIN, &wait_on) {
                if !stopped.is_empty() {
                    let names: Vec<&str> = stopped.iter().map(|v| plan.vm_name(v)).collect();
                    r.leave(format!("start {} on {} once it's back (shut down for the restart)", names.join(", "), h.name));
                }
                for (vm, _) in &carried {
                    r.leave(format!("move {} back to {} once it's back (Move, on its page)", plan.vm_name(vm), h.name));
                }
                return fail(i, e.message());
            }
            restarting(&h.rref, true);
            if late.get() {
                r.rename(i, format!("{}: restarting", h.name));
                r.end(i, StepState::Done, format!("Back after {} minutes, longer than it should take", since.elapsed().as_secs() / 60));
            } else {
                r.end(i, StepState::Done, "");
            }
            restarted += 1;
            // (one that didn't take VMs before, in maintenance, is left so)
            if took {
                let i = r.begin(format!("{}: taking VMs again", h.name));
                match conn.enable_host(&h.rref) {
                    Ok(()) => r.end(i, StepState::Done, ""),
                    Err(e) => {
                        r.end(i, StepState::Failed, plan.named(&e.message()));
                        r.leave(format!("let {} take VMs again (Take VMs again, on its page)", h.name));
                    }
                }
            }
        } else {
            if pending.iter().any(|g| g == "restart_toolstack") {
                let i = r.begin(format!("{}: restarting its toolstack", h.name));
                match conn.restart_toolstack(&h.rref) {
                    Ok(()) => r.end(i, StepState::Done, ""),
                    Err(e) => r.end(i, StepState::Failed, e.message()),
                }
            }
            take_again();
            if reboot {
                later.push(h.name.clone());
            }
        }
        start_again(conn, r, plan, h, &stopped);
        bring_back(&carried);
        // (it may be hours later, or something's wrong with the pool: the others aren't restarted
        // then without being asked)
        let rest: Vec<&str> = todo[n + 1..].iter().map(|h| h.name.as_str()).collect();
        if late.get() && !rest.is_empty() {
            r.leave(format!("update {} (Updates again: only the servers that still need it are updated)", rest.join(", ")));
            return Err(format!("{} is updated and back, but took more than {} minutes to restart, so it stopped before {}", h.name, BACK_WITHIN.as_secs() / 60, rest.join(", ")));
        }
    }
    let mut said = match (updated, restarted) {
        (0, 0) => "Nothing to install".to_string(),
        (0, r) => format!("{} server{} restarted", r, if r == 1 { "" } else { "s" }),
        (u, 0) => format!("Installed on {} server{}", u, if u == 1 { "" } else { "s" }),
        (u, r) => format!("Installed on {} server{}, {} restarted", u, if u == 1 { "" } else { "s" }, r),
    };
    if !later.is_empty() {
        said += &format!("; {} must still restart for them to take effect", later.join(", "));
    }
    Ok(said)
}

/// One XCP-ng server to update: its reference and name, how many updates it has waiting, and the
/// VMs' names (to say who can't move).
#[derive(Clone, Debug)]
pub struct HostPlan {
    pub rref: String,
    pub name: String,
    pub updates: usize,
    pub vm_names: Vec<(String, String)>,
    /// Install through SSH, from the beta (test) repositories too (see beta.rs).
    pub beta: bool,
    /// What carrying a VM that can't move needs.
    pub moves: Arc<MoveData>,
}

/// High availability may be turned off only when every server of the pool is up, enabled and live
/// (Vates: a server that is down keeps its HA disks attached). Which isn't, in words.
fn ha_health(conn: &dyn Connection) -> Result<(), String> {
    let hosts = conn.hosts_health().map_err(|e| e.message())?;
    let bad: Vec<String> = hosts.iter().filter(|h| !h.enabled || !h.live).map(|h| format!("{} ({})", h.name, if !h.live { "not live" } else { "not enabled" })).collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("{}: high availability can only be turned off, and on again, when every server is up, enabled and live", bad.join(", ")))
    }
}

/// Turns high availability off, once, before the first server is touched, keeping how it was set
/// up. Nothing when it is off (or already turned off by this run).
fn ha_off_now(conn: &dyn Connection, r: &UpdateRun) -> Result<(), String> {
    if r.ha_off.lock().unwrap().is_some() {
        return Ok(());
    }
    match conn.ha_enabled() {
        Ok(false) => return Ok(()),
        Ok(true) => {}
        Err(e) => return Err(e.message()),
    }
    let i = r.begin("Turning high availability off for the update (it is turned on again after)");
    let go = || -> Result<crate::conn::HaSettings, String> {
        ha_health(conn)?;
        let settings = conn.ha_settings().map_err(|e| format!("its settings couldn't be read: {}", e.message()))?;
        conn.disable_ha().map_err(|e| e.message())?;
        Ok(settings)
    };
    match go() {
        Ok(settings) => {
            r.end(i, StepState::Done, format!("It was set to tolerate {} server failure{}", settings.failures, if settings.failures == 1 { "" } else { "s" }));
            *r.ha_off.lock().unwrap() = Some(settings);
            Ok(())
        }
        Err(e) => {
            r.end(i, StepState::Failed, e.clone());
            Err(format!("high availability couldn't be turned off, nothing was changed: {}", e))
        }
    }
}

/// Turns high availability back on, as it was, once every server is up, enabled and live and the
/// heartbeat storage is attached again. When it can't, it stays off and this says so plainly (and
/// what is left to do): the note to add to the result. None when this run didn't turn it off.
fn ha_restore(conn: &dyn Connection, r: &UpdateRun) -> Option<String> {
    let settings = r.ha_off.lock().unwrap().take()?;
    let i = r.begin("Turning high availability back on");
    let by_hand = format!("turn it on again (Pool, High Availability: the same heartbeat storage, {} server failure{} to tolerate)", settings.failures, if settings.failures == 1 { "" } else { "s" });
    let stay_off = |why: String| -> Option<String> {
        r.end(i, StepState::Failed, why.clone());
        r.leave(format!("high availability is OFF: {}", by_hand));
        Some(format!("High availability is still OFF ({}): {}", why, by_hand))
    };
    if let Err(e) = ha_health(conn) {
        return stay_off(e);
    }
    // (the heartbeat storage may need a moment to attach again on the servers that restarted)
    let pause = |secs: u64| std::thread::sleep(if cfg!(test) { Duration::from_millis(1) } else { Duration::from_secs(secs) });
    let mut waited = 0;
    loop {
        match conn.heartbeat_attached(&settings.heartbeat_srs) {
            Ok(true) => break,
            _ if waited >= 30 => return stay_off("the heartbeat storage isn't attached on every server".into()),
            _ => {
                waited += 1;
                pause(10);
            }
        }
    }
    let mut last = String::new();
    for attempt in 0..4 {
        if attempt > 0 {
            pause(15);
        }
        match conn.enable_ha(&settings) {
            Ok(()) => {
                r.end(i, StepState::Done, "");
                return None;
            }
            Err(e) => last = e.message(),
        }
    }
    stay_off(format!("turning it on failed: {}", last))
}

/// Runs what uses SSH on a server (the beta updates) with SSH switched on where it's off (see
/// sshswitch.rs). When it can't be switched off again, that's said among what's left to do.
fn over_ssh<T>(conn: &dyn Connection, r: &UpdateRun, host: &str, name: &str, limit: Duration, work: impl FnOnce() -> T) -> T {
    let (out, left) = crate::sshswitch::with_ssh(conn, host, name, limit, work);
    if let Some(said) = left {
        r.leave(said);
    }
    out
}

/// What a server's Update will do, for the question before it starts: only the lines that apply.
pub fn confirm_host(name: &str, updates: usize, beta: bool, ha: bool) -> Vec<String> {
    let mut l = vec![];
    let with_beta = if beta { ", the beta ones included (over SSH, as root; SSH is switched on for it where it's off, and off again)" } else { "" };
    l.push(match updates {
        0 => "It has no updates waiting: it only restarts.".to_string(),
        1 => format!("1 update is installed{}.", with_beta),
        n => format!("{} updates are installed{}.", n, with_beta),
    });
    l.push(format!("{} goes into maintenance mode: its VMs move to the other servers, and come back to it afterwards.", name));
    l.push(format!("{} restarts, and is back in a few minutes.", name));
    if ha {
        l.push("High availability is turned off for the update and on again afterwards.".into());
    }
    l
}

/// What Update the pool will do: the servers in order, and the same lines for them all.
pub fn confirm_pool(plan: &XcpPoolPlan, ha: bool) -> Vec<String> {
    let mut l = vec![];
    let order: Vec<String> = plan.hosts.iter().enumerate().map(|(i, h)| format!("{}{}", h.name, if i == 0 { " (coordinator)" } else { "" })).collect();
    l.push(format!("Servers, one after the other in this order: {}.", order.join(", ")));
    let n: usize = plan.hosts.iter().map(|h| h.updates).sum();
    let beta = plan.hosts.iter().any(|h| h.beta);
    if n > 0 {
        l.push(format!("{} update{} installed in all{}.", n, if n == 1 { " is" } else { "s are" }, if beta { ", the beta ones included (over SSH, as root; SSH is switched on for it where it's off, and off again)" } else { "" }));
    }
    if plan.eject && !plan.isos.is_empty() {
        l.push(format!("The ISOs mounted in {} running VM{} are ejected first, and aren't mounted again.", plan.isos.len(), if plan.isos.len() == 1 { "" } else { "s" }));
    }
    l.push("Each goes into maintenance mode in its turn: its VMs move to the other servers, and come back to it afterwards.".into());
    l.push("Each restarts, and is back in a few minutes.".into());
    if ha {
        l.push("High availability is turned off for the update and on again afterwards.".into());
    }
    if !plan.skipped.is_empty() {
        l.push(format!("Not touched, nothing waiting: {}.", plan.skipped.join(", ")));
    }
    l
}

/// What a scheduled update of the pool will do: the day and time, what it needs, then what Update
/// the pool says (as the servers stand now: what's waiting is read again when it starts, and it
/// asks nothing more then).
pub fn confirm_scheduled(plan: &XcpPoolPlan, ha: bool, when: &str, awake: bool) -> Vec<String> {
    let mut l = vec![format!("It starts {}, and doesn't ask again then.", when)];
    l.push(format!("This app must be open and connected to the pool then{}. If it isn't, the update doesn't start and says why.", if awake { ", on this computer, which is kept awake till then" } else { ", on a computer that's awake" }));
    l.push("What's waiting is read again at that time: it updates what it finds then, or says there was nothing.".into());
    l.push("If a VM can't move off a server, it asks you before any server is touched, and waits for your answer.".into());
    l.extend(confirm_pool(plan, ha));
    l
}

/// The running VMs that can't move off a server, as the question to you puts them.
fn stuck_vms(conn: &dyn Connection, p: &HostPlan) -> Result<Vec<StuckVm>, crate::conn::ApiError> {
    let name = |vm: &str| p.vm_names.iter().find(|v| v.0 == vm).map_or(vm.to_string(), |v| v.1.clone());
    Ok(conn
        .vms_blocking_evacuation(&p.rref)?
        .into_iter()
        .map(|(vm, why)| StuckVm {
            name: name(&vm),
            host: p.rref.clone(),
            host_name: p.name.clone(),
            why: why_stuck(&why),
            carryable: carryable(&why) && p.moves.vms.iter().any(|v| v.rref == vm),
            clean: conn.can_shut_down_cleanly(&vm),
            vm,
        })
        .collect())
}

/// A VM that can't move, moved with its disks to another server's storage (running all along):
/// where it went and where its disks were. `used` is what earlier ones took there.
fn carry_vm(conn: &dyn Connection, p: &HostPlan, r: &UpdateRun, sv: &StuckVm, used: &mut Vec<(String, i64)>) -> Result<Vec<(String, String)>, String> {
    let i = r.begin(format!("{}: moving {} with its disks to another server", p.name, sv.name));
    let fail = |e: String| -> Result<Vec<(String, String)>, String> {
        r.end(i, StepState::Failed, e.clone());
        Err(format!("{}: {}", p.name, e))
    };
    let plan = p.moves.plan();
    let Some(v) = p.moves.vms.iter().find(|v| v.rref == sv.vm) else { return fail(format!("{} can't be moved with its disks: it isn't known to be running", sv.name)) };
    let Some((t, moves)) = plan.place(&p.rref, v, used) else { return fail(format!("no other server has the memory and storage for {}", sv.name)) };
    let size: i64 = moves.iter().filter_map(|(dev, _)| v.disks.iter().find(|d| d.0 == *dev)).map(|d| d.1).sum();
    r.rename(i, format!("{}: moving {} with its disks ({}) to {}", p.name, sv.name, fmt_bytes(size), plan.host_name(&t)));
    let now = match conn.vm_disks(&sv.vm) {
        Ok((_, now)) => now,
        Err(e) => return fail(e.message()),
    };
    let disks: Vec<(String, String)> = moves.iter().filter_map(|(dev, sr)| now.iter().find(|d| d.0 == *dev).map(|d| (d.1.clone(), sr.clone()))).collect();
    if let Err(e) = conn.move_vm(&MoveVm { vm: sv.vm.clone(), host: t.clone(), disks, eject: None, running: true }) {
        return fail(e.message());
    }
    r.end(i, StepState::Done, "Running all along; it comes back after the restart");
    used.push((t, v.mem));
    for (dev, sr) in &moves {
        used.push((sr.clone(), v.disks.iter().find(|d| d.0 == *dev).map_or(0, |d| d.1)));
    }
    Ok(v.disks.iter().map(|(dev, _, sr)| (dev.clone(), sr.clone())).collect())
}

/// Brings carried VMs back to their server with their disks where they were; what couldn't is
/// left to you.
fn bring_back(conn: &dyn Connection, p: &HostPlan, r: &UpdateRun, carried: &[(StuckVm, Vec<(String, String)>)]) {
    for (sv, home) in carried {
        let i = r.begin(format!("{}: bringing {} back with its disks", p.name, sv.name));
        let back = conn.vm_disks(&sv.vm).and_then(|(running, now)| {
            let disks = now.iter().filter_map(|(dev, vdi, sr)| home.iter().find(|d| d.0 == *dev && d.1 != *sr).map(|d| (vdi.clone(), d.1.clone()))).collect();
            conn.move_vm(&MoveVm { vm: sv.vm.clone(), host: p.rref.clone(), disks, eject: None, running })
        });
        match back {
            Ok(()) => r.end(i, StepState::Done, ""),
            Err(e) => {
                r.end(i, StepState::Failed, e.message());
                r.leave(format!("move {} back to {} with its disks (Move, on its page)", sv.name, p.name));
            }
        }
    }
}

/// Updates one XCP-ng server, step by step into `r`: it goes into maintenance mode (marked as
/// XenCenter marks it, its VMs moved to the other servers), its waiting updates are installed
/// through its updater plugin, it restarts (always), and once back it leaves maintenance mode (if
/// it's still in it) and its VMs come back. Nothing is shut down: a VM that can't move stops it
/// before it changes anything. `restarting` is told when it's about to restart (false) and back
/// (true). In words, what was done, or why it stopped.
pub fn run_host(conn: &dyn Connection, p: &HostPlan, r: &UpdateRun, restarting: &dyn Fn(&str, bool)) -> Result<String, String> {
    let result = run_host_inner(conn, p, r, restarting);
    add_ha_note(result, ha_restore(conn, r))
}

/// `result` with what became of high availability said after it.
fn add_ha_note(result: Result<String, String>, note: Option<String>) -> Result<String, String> {
    match (result, note) {
        (r, None) => r,
        (Ok(said), Some(n)) => Ok(format!("{}. {}", said, n)),
        (Err(e), Some(n)) => Err(format!("{}. {}", e, n)),
    }
}

/// `run_host` without turning high availability back on (a pool's run does it once, at the end).
fn run_host_inner(conn: &dyn Connection, p: &HostPlan, r: &UpdateRun, restarting: &dyn Fn(&str, bool)) -> Result<String, String> {
    let named = |text: &str| {
        let mut out = text.to_string();
        for (vm, name) in &p.vm_names {
            out = out.replace(vm.as_str(), name);
        }
        out.replace(p.rref.as_str(), &p.name)
    };
    let fail = |i: usize, e: String| -> Result<String, String> {
        let e = named(&e);
        r.end(i, StepState::Failed, e.clone());
        Err(format!("{}: {}", p.name, e))
    };
    // before anything changes: high availability would start VMs again behind its back, and a
    // server already in maintenance mode has VMs recorded that entering it again would lose
    let i = r.begin(format!("Checking {} can be updated", p.name));
    match conn.ha_enabled() {
        Ok(false) => {}
        // (it is turned off right before the first change, and on again at the end)
        Ok(true) => {
            if let Err(e) = ha_health(conn) {
                return fail(i, e);
            }
        }
        Err(e) => return fail(i, e.message()),
    }
    // beta updates go through SSH as root: known to work before anything changes
    if p.beta {
        if let Err(why) = over_ssh(conn, r, &p.rref, &p.name, Duration::from_secs(120), || conn.check_beta_access(&p.rref)) {
            return fail(i, format!("beta updates need SSH as root, and it doesn't work: {}", why));
        }
    }
    match conn.host_in_maintenance(&p.rref) {
        Ok(false) => r.end(i, StepState::Done, ""),
        Ok(true) => return fail(i, "it is already in maintenance mode: take it out first (Exit Maintenance Mode, on its page), so the VMs it moved come back".into()),
        Err(e) => return fail(i, e.message()),
    }
    // VMs that can't move: you are asked (the update waits), then each is shut down or carried off
    let mut shut: Vec<(String, bool)> = vec![];
    let mut carried: Vec<(StuckVm, Vec<(String, String)>)> = vec![];
    if r.can_ask() {
        let i = r.begin(format!("Checking {}'s VMs can move", p.name));
        let stuck = match stuck_vms(conn, p) {
            Ok(s) => s,
            Err(e) => return fail(i, e.message()),
        };
        if stuck.is_empty() {
            r.end(i, StepState::Done, "");
        } else {
            r.rename(i, format!("Waiting for your answer: {} can't move off {}", stuck.iter().map(|v| v.name.as_str()).collect::<Vec<_>>().join(", "), p.name));
            if let Err(e) = r.ask(&stuck) {
                return fail(i, format!("{}: nothing was changed, nothing shut down", e));
            }
            if let Err(e) = ha_off_now(conn, r) {
                return fail(i, e);
            }
            r.end(i, StepState::Done, stuck.iter().map(|v| format!("{}: {}", v.name, if r.choice(&v.vm) == Some(Choice::Carry) { "moved with its disks" } else { "shut down" })).collect::<Vec<_>>().join("; "));
            let mut used = vec![];
            for sv in &stuck {
                match r.choice(&sv.vm) {
                    Some(Choice::Carry) if sv.carryable => match carry_vm(conn, p, r, sv, &mut used) {
                        Ok(home) => carried.push((sv.clone(), home)),
                        Err(e) => {
                            bring_back(conn, p, r, &carried);
                            return Err(e);
                        }
                    },
                    Some(Choice::Carry) => {
                        bring_back(conn, p, r, &carried);
                        let i = r.begin(format!("{}: {}", p.name, sv.name));
                        return fail(i, format!("{} can't be moved with its disks ({}): nothing was shut down", sv.name, sv.why));
                    }
                    // (turned off only when it can't be shut down cleanly and you chose it so)
                    _ => shut.push((sv.vm.clone(), !sv.clean)),
                }
            }
        }
    }
    // (high availability goes off before the first change: no server is fenced while it updates)
    if let Err(e) = ha_off_now(conn, r) {
        let i = r.begin(format!("{}: high availability", p.name));
        return fail(i, e);
    }
    // maintenance mode, as the app's own does it (see Connection::enter_maintenance)
    let i = r.begin(format!("{}: entering maintenance mode (its VMs move to the other servers)", p.name));
    let entered = if shut.is_empty() { conn.enter_maintenance(&p.rref, false) } else { conn.enter_maintenance_with(&p.rref, &shut) };
    match entered {
        Ok((stopped, moved)) if stopped.iter().all(|v| shut.iter().any(|x| x.0 == *v)) => {
            let mut said = match moved {
                0 => "No VM was running there".to_string(),
                1 => "1 VM moved to another server, running all along".to_string(),
                n => format!("{} VMs moved to the other servers, running all along", n),
            };
            if !stopped.is_empty() {
                said += &format!("; shut down as you chose (started again after the restart): {}", stopped.iter().map(|v| named(v)).collect::<Vec<_>>().join(", "));
            }
            r.end(i, StepState::Done, said)
        }
        Ok(_) => {
            bring_back(conn, p, r, &carried);
            return fail(i, "a VM was shut down that wasn't asked for".into());
        }
        Err(e) if e.code == "VMS_CANT_MOVE" => {
            bring_back(conn, p, r, &carried);
            let stuck = conn.vms_blocking_evacuation(&p.rref).unwrap_or_default();
            let names = if stuck.is_empty() {
                e.details.iter().map(|v| named(v)).collect::<Vec<_>>().join(", ")
            } else {
                stuck.iter().map(|(vm, why)| format!("{} ({})", named(vm), why_stuck(why))).collect::<Vec<_>>().join(", ")
            };
            return fail(i, format!("nothing was changed, nothing shut down: {} can't move", names));
        }
        Err(e) => {
            bring_back(conn, p, r, &carried);
            return fail(i, e.message());
        }
    }
    // back out of maintenance mode, VMs back, after a failure that leaves the server as it was
    let undo = |why: &str| {
        let i = r.begin(format!("{}: leaving maintenance mode again (its VMs come back)", p.name));
        match conn.exit_maintenance(&p.rref, true) {
            Ok(failed) if failed.is_empty() => r.end(i, StepState::Done, ""),
            Ok(failed) => {
                r.end(i, StepState::Failed, named(&failed.join("; ")));
                r.leave(format!("move the VMs back to {} ({})", p.name, why));
            }
            Err(e) => {
                r.end(i, StepState::Failed, named(&e.message()));
                r.leave(format!("take {} out of maintenance mode (Exit Maintenance Mode, on its page): its VMs come back with that", p.name));
            }
        }
        bring_back(conn, p, r, &carried);
    };
    // the VMs carried off with their disks stay where they are when it stops half way
    let leave_carried = || {
        for (sv, _) in &carried {
            r.leave(format!("move {} back to {} with its disks (Move, on its page)", sv.name, p.name));
        }
    };
    // (a server with nothing waiting but a restart owed only restarts)
    if p.updates > 0 {
        let i = r.begin(format!("{}: installing {} update{}", p.name, p.updates, if p.updates == 1 { "" } else { "s" }));
        // (SSH is off again before the server restarts)
        let installed = if p.beta { over_ssh(conn, r, &p.rref, &p.name, Duration::from_secs(7200), || conn.install_host_beta(&p.rref)) } else { conn.install_host_packages(&p.rref) };
        match installed {
            Ok(said) => r.end(i, StepState::Done, said),
            // (the connection stopped: yum may still be installing, so nothing is touched now)
            Err(e) if e.code == "SSH_LOST" => {
                let out = fail(i, e.message());
                leave_carried();
                r.leave(format!("once yum is done on {} (look at it over SSH), restart it and take it out of maintenance mode (Exit Maintenance Mode, on its page): its VMs come back with that", p.name));
                return out;
            }
            Err(e) => {
                let out = fail(i, crate::conn::install_error(&e));
                undo("they were moved off for the update");
                return out;
            }
        }
    }
    // always restarted (the new kernel and libraries only run after it)
    restarting(&p.rref, false);
    let i = r.begin(format!("{}: restarting (back in a few minutes)", p.name));
    let late = std::cell::Cell::new(false);
    let since = Instant::now();
    let wait_on = || {
        if !late.replace(true) {
            r.rename(i, format!("{}: restarting (not back after {} minutes: look at its screen; still waiting)", p.name, BACK_WITHIN.as_secs() / 60));
        }
        since.elapsed() < GIVE_UP_AFTER
    };
    if let Err(e) = conn.restart_host_and_wait(&p.rref, BACK_WITHIN, &wait_on) {
        leave_carried();
        r.leave(format!("once {} is back, take it out of maintenance mode (Exit Maintenance Mode, on its page): its VMs come back with that", p.name));
        return fail(i, e.message());
    }
    restarting(&p.rref, true);
    if late.get() {
        r.rename(i, format!("{}: restarting", p.name));
        r.end(i, StepState::Done, format!("Back after {} minutes, longer than it should take", since.elapsed().as_secs() / 60));
    } else {
        r.end(i, StepState::Done, "");
    }
    // (a server just back may not answer for a moment)
    let mut still = conn.host_in_maintenance(&p.rref);
    for _ in 0..6 {
        if still.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_secs(10));
        still = conn.host_in_maintenance(&p.rref);
    }
    match still {
        Ok(true) => {
            let i = r.begin(format!("{}: leaving maintenance mode (its VMs come back)", p.name));
            match conn.exit_maintenance(&p.rref, true) {
                Ok(failed) if failed.is_empty() => r.end(i, StepState::Done, ""),
                Ok(failed) => {
                    r.end(i, StepState::Failed, named(&failed.join("; ")));
                    r.leave(format!("move the VMs that didn't come back to {} (Move, on their pages)", p.name));
                }
                Err(e) => {
                    r.end(i, StepState::Failed, named(&e.message()));
                    r.leave(format!("take {} out of maintenance mode (Exit Maintenance Mode, on its page): its VMs come back with that", p.name));
                    leave_carried();
                    return Err(format!("{} is updated and back, but is still in maintenance mode: {}", p.name, named(&e.message())));
                }
            }
        }
        Ok(false) => {
            let i = r.begin(format!("{}: maintenance mode", p.name));
            r.end(i, StepState::Done, "It was already out of it");
        }
        Err(e) => {
            let i = r.begin(format!("{}: leaving maintenance mode", p.name));
            r.end(i, StepState::Failed, named(&e.message()));
            r.leave(format!("take {} out of maintenance mode if it still is (Exit Maintenance Mode, on its page)", p.name));
            leave_carried();
            return Err(format!("{} is updated and back, but whether it is still in maintenance mode couldn't be read: {}", p.name, named(&e.message())));
        }
    }
    bring_back(conn, p, r, &carried);
    if p.updates == 0 {
        return Ok(format!("Restarted {} and brought it back", p.name));
    }
    Ok(format!("Installed {} update{} on {}, restarted it and brought it back", p.updates, if p.updates == 1 { "" } else { "s" }, p.name))
}

/// A running VM with an ISO in its DVD drive: it, its name and the ISO's.
#[derive(Clone, Debug, PartialEq)]
pub struct IsoVm {
    pub vm: String,
    pub name: String,
    pub iso: String,
}

/// A rolling update of an XCP-ng pool: the servers to update (the coordinator first), those left
/// out (nothing waiting, no restart owed), whether the ISOs in running VMs' drives are ejected
/// first, and which VMs have one.
#[derive(Clone, Debug)]
pub struct XcpPoolPlan {
    pub hosts: Vec<HostPlan>,
    pub skipped: Vec<String>,
    pub eject: bool,
    pub isos: Vec<IsoVm>,
}

/// Updates an XCP-ng pool one server at a time, the coordinator first, each as `run_host` does it.
/// Everything is checked before the first server is touched; it stops at the first failure and
/// leaves the servers after it alone, saying which are done and which aren't.
pub fn run_pool(conn: &dyn Connection, plan: &XcpPoolPlan, r: &UpdateRun, restarting: &dyn Fn(&str, bool)) -> Result<String, String> {
    let result = run_pool_inner(conn, plan, r, restarting);
    add_ha_note(result, ha_restore(conn, r))
}

fn run_pool_inner(conn: &dyn Connection, plan: &XcpPoolPlan, r: &UpdateRun, restarting: &dyn Fn(&str, bool)) -> Result<String, String> {
    let names = |hs: &[&HostPlan]| hs.iter().map(|h| h.name.clone()).collect::<Vec<_>>().join(", ");
    let named = |text: &str| {
        let mut out = text.to_string();
        if let Some(h) = plan.hosts.first() {
            for (vm, name) in &h.vm_names {
                out = out.replace(vm.as_str(), name);
            }
        }
        for h in &plan.hosts {
            out = out.replace(h.rref.as_str(), &h.name);
        }
        out
    };
    let i = r.begin("Checking the pool can be updated");
    match conn.ha_enabled() {
        Ok(false) => {}
        // (turned off before the first server is touched, on again at the end)
        Ok(true) => {
            if let Err(e) = ha_health(conn) {
                r.end(i, StepState::Failed, e.clone());
                return Err(format!("nothing was changed: {}", e));
            }
        }
        Err(e) => {
            r.end(i, StepState::Failed, e.message());
            return Err(format!("nothing was changed: {}", e.message()));
        }
    }
    // beta updates go through SSH as root: known to work on every server before the first changes
    for h in plan.hosts.iter().filter(|h| h.beta) {
        if let Err(why) = over_ssh(conn, r, &h.rref, &h.name, Duration::from_secs(120), || conn.check_beta_access(&h.rref)) {
            let why = format!("{}: beta updates need SSH as root, and it doesn't work: {}", h.name, why);
            r.end(i, StepState::Failed, why.clone());
            return Err(format!("nothing was changed: {}", why));
        }
    }
    let mut in_maintenance = vec![];
    for h in &plan.hosts {
        match conn.host_in_maintenance(&h.rref) {
            Ok(false) => {}
            Ok(true) => in_maintenance.push(h.name.clone()),
            Err(e) => {
                r.end(i, StepState::Failed, format!("{}: {}", h.name, e.message()));
                return Err(format!("nothing was changed: {} couldn't be asked ({})", h.name, e.message()));
            }
        }
    }
    if !in_maintenance.is_empty() {
        let why = format!("{} already in maintenance mode: take {} out first (Exit Maintenance Mode, on its page), so the VMs it moved come back", in_maintenance.join(", "), if in_maintenance.len() == 1 { "it" } else { "them" });
        r.end(i, StepState::Failed, why.clone());
        return Err(format!("nothing was changed: {}", why));
    }
    r.end(i, StepState::Done, "");
    // the ISOs, when asked: right before the first server is touched. One that stays stops it here.
    if plan.eject && !plan.isos.is_empty() {
        let i = r.begin(format!("Ejecting the ISO from {} running VM{}", plan.isos.len(), if plan.isos.len() == 1 { "" } else { "s" }));
        let vms: Vec<(String, String)> = plan.isos.iter().map(|x| (x.vm.clone(), x.name.clone())).collect();
        if let Some((name, why)) = crate::isolib::eject_isos(conn, &vms, false).1.into_iter().next() {
            let iso = plan.isos.iter().find(|x| x.name == name).map(|x| x.iso.clone()).unwrap_or_default();
            let why = format!("{}'s ISO ({}) couldn't be ejected: {}", name, iso, why);
            r.end(i, StepState::Failed, why.clone());
            return Err(format!("no server was touched: {}", why));
        }
        r.end(i, StepState::Done, plan.isos.iter().map(|x| format!("{}: {}", x.name, x.iso)).collect::<Vec<_>>().join("; "));
    }
    // every server's VMs can move, before the first is emptied
    let i = r.begin("Checking every VM can move while its server updates");
    let mut cant: Vec<String> = vec![];
    // (asked once for the whole pool, before the first server is touched; one that turns up later is asked then)
    let mut to_ask: Vec<StuckVm> = vec![];
    for h in &plan.hosts {
        if r.can_ask() {
            match stuck_vms(conn, h) {
                Ok(s) => to_ask.extend(s),
                Err(e) => cant.push(format!("{} couldn't say ({})", h.name, e.message())),
            }
            continue;
        }
        match conn.vms_blocking_evacuation(&h.rref) {
            Ok(stuck) => {
                for (vm, why) in stuck {
                    let name = named(&vm);
                    // (an ISO in its drive is a usual cause: say so, when it wasn't to be ejected)
                    let iso = plan.isos.iter().find(|x| x.vm == vm).filter(|_| !plan.eject).map(|x| format!("; it has the ISO {} mounted: tick Eject ISOs first, or eject it", x.iso)).unwrap_or_default();
                    cant.push(format!("{} on {} ({}{})", name, h.name, why_stuck(&why), iso));
                }
            }
            Err(e) => cant.push(format!("{} couldn't say ({})", h.name, e.message())),
        }
    }
    if !cant.is_empty() {
        r.end(i, StepState::Failed, format!("Can't move: {}", cant.join("; ")));
        return Err(format!("no server was touched, nothing shut down: {}", if plan.eject && !plan.isos.is_empty() { format!("{} (the ISOs were ejected)", cant.join("; ")) } else { cant.join("; ") }));
    }
    if !to_ask.is_empty() {
        r.rename(i, format!("Waiting for your answer: {} can't move off {}", to_ask.iter().map(|v| v.name.as_str()).collect::<Vec<_>>().join(", "), if to_ask.iter().all(|v| v.host == to_ask[0].host) { to_ask[0].host_name.as_str() } else { "their servers" }));
        if let Err(e) = r.ask(&to_ask) {
            let why = format!("{}: no server was touched, nothing shut down{}", e, if plan.eject && !plan.isos.is_empty() { " (the ISOs were ejected)" } else { "" });
            r.end(i, StepState::Failed, why.clone());
            return Err(why);
        }
    }
    r.end(i, StepState::Done, "");
    // high availability off, once, for the whole run
    if let Err(e) = ha_off_now(conn, r) {
        return Err(format!("no server was touched: {}", e));
    }
    // one at a time
    let mut done: Vec<&HostPlan> = vec![];
    for (n, h) in plan.hosts.iter().enumerate() {
        match run_host_inner(conn, h, r, restarting) {
            Ok(_) => done.push(h),
            Err(e) => {
                let left: Vec<&HostPlan> = plan.hosts[n + 1..].iter().collect();
                let state = format!("{}{}{}", if done.is_empty() { "No server is done".to_string() } else { format!("Done: {}", names(&done)) }, format!(". Stopped at: {}", h.name), if left.is_empty() { String::new() } else { format!(". Not touched: {}", names(&left)) });
                if !left.is_empty() {
                    r.leave(format!("update {} (Update, in the Updates window: only the servers that still have updates waiting are listed)", names(&left)));
                }
                return Err(format!("{}. {}", e, state));
            }
        }
    }
    let mut said = format!("Updated {}", names(&done.iter().copied().collect::<Vec<_>>()));
    if !plan.skipped.is_empty() {
        said += &format!("; {} had nothing waiting", plan.skipped.join(", "));
    }
    Ok(said)
}

/// Starts again the VMs shut down for a server's restart, on that server.
fn start_again(conn: &dyn Connection, r: &UpdateRun, plan: &Plan, h: &PlanHost, vms: &[String]) {
    if vms.is_empty() {
        return;
    }
    let i = r.begin(format!("{}: starting again the VM{} shut down for it", h.name, if vms.len() == 1 { "" } else { "s" }));
    let start = |vm: &str| -> Result<(), crate::conn::ApiError> {
        // (its server takes VMs by now: see enable_host)
        // (a server that's only just back may not take VMs for a moment)
        let mut tries = 0;
        loop {
            match conn.start_vm_on(vm, &h.rref) {
                Err(e) if e.code == "HOST_DISABLED" && tries < 6 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_secs(10));
                }
                r => return r,
            }
        }
    };
    let failed: Vec<(String, String)> = vms
        .iter()
        .filter_map(|vm| {
            start(vm).err().map(|e| {
                let why = match e.code.as_str() {
                    "HOST_DISABLED" | "HOST_STILL_BOOTING" => "its server isn't taking VMs yet".to_string(),
                    "HOST_NOT_ENOUGH_FREE_MEMORY" => "its server hasn't the memory free".to_string(),
                    _ => plan.named(&e.message()),
                };
                (plan.vm_name(vm).to_string(), why)
            })
        })
        .collect();
    if failed.is_empty() {
        r.end(i, StepState::Done, "");
    } else {
        let names: Vec<&str> = failed.iter().map(|f| f.0.as_str()).collect();
        r.end(i, StepState::Failed, failed.iter().map(|(n, why)| format!("{} didn't start: {}", n, why)).collect::<Vec<_>>().join("; "));
        r.leave(format!("start {} on {} (it was shut down for the restart)", names.join(", "), h.name));
    }
}

/// What the dialog shows of a pool, taken by the app each frame.
#[derive(Default)]
pub struct PoolView {
    /// The pools to choose from (when there's more than one), and the one shown.
    pub pools: Vec<(u32, String)>,
    pub name: String,
    pub channel: Option<String>,
    /// Its channel is an offline bundle (uploaded, not fetched), or it updates otherwise (XCP-ng).
    pub bundle: bool,
    pub xcp: bool,
    /// An XCP-ng pool's servers' packages with updates, as last read (by server reference), and
    /// for how long it's being read again.
    pub xcp_found: Option<Vec<HostPackages>>,
    /// The servers that are in maintenance mode (references).
    pub in_maintenance: Vec<String>,
    /// The running VMs with an ISO in their DVD drive.
    pub isos: Vec<IsoVm>,
    /// Beta updates are included (accepted in the warning): read and installed over SSH.
    pub beta: bool,
    /// High availability is on for the pool.
    pub ha: bool,
    pub xcp_reading: Option<Duration>,
    pub status: Option<(String, Standing)>,
    pub found: Option<Result<PoolUpdates, String>>,
    /// It has never fetched from its channel.
    pub never_checked: bool,
    /// Its list is being read: for how long.
    pub reading: Option<Duration>,
    /// Its VMs' names, and the running ones that can't move off their server (their disks on its
    /// own storage): their server's reference and name, and theirs.
    pub vm_names: Vec<(String, String)>,
    pub stuck: Vec<(String, String, String)>,
    /// For carrying VMs off with their disks: the running ones, the storage, each server's free
    /// memory.
    pub vms: Vec<PlanVm>,
    pub srs: Vec<PlanSr>,
    pub room: Vec<(String, i64)>,
    /// Its servers, the coordinator first: reference, name, whether it's on, whether it must
    /// restart for updates installed before.
    pub hosts: Vec<(String, String, bool, bool)>,
    /// Fetching from the channel now; and why the last fetch failed.
    pub checking: bool,
    pub check_error: Option<String>,
    pub run: Option<Arc<UpdateRun>>,
    /// Its update to come at a day and time of its own, or that didn't start then.
    pub schedule: Option<Scheduled>,
    /// Its time has come: what it's waiting for.
    pub waiting: Option<String>,
}

/// Why there's no plan for a pool whose servers have nothing waiting (and none to restart).
pub const NOTHING_WAITING: &str = "Nothing is waiting on any server.";

impl PoolView {
    /// What a rolling update of the whole pool would do, or why it can't be started now: every
    /// server must be on, read, and not in maintenance mode, and something must be waiting.
    pub fn xcp_pool_plan(&self, eject: bool) -> Result<XcpPoolPlan, String> {
        let found = self.xcp_found.as_ref().ok_or("The servers' updates haven't been read yet.")?;
        let (mut hosts, mut skipped) = (vec![], vec![]);
        for (r, name, up, pending) in &self.hosts {
            if !*up {
                return Err(format!("{} is off: every server must be on.", name));
            }
            let waiting = match found.iter().find(|h| h.host == *r).map(|h| &h.result) {
                Some(Ok(p)) => p.len(),
                _ => return Err(format!("{}'s updates couldn't be read: every server must be read first.", name)),
            };
            if self.in_maintenance.contains(r) {
                return Err(format!("{} is in maintenance mode: take it out first (Exit Maintenance Mode, on its page), so the VMs it moved come back.", name));
            }
            if waiting > 0 || *pending {
                hosts.push(HostPlan { rref: r.clone(), name: name.clone(), updates: waiting, vm_names: self.vm_names.clone(), beta: self.beta, moves: self.move_data() });
            } else {
                skipped.push(name.clone());
            }
        }
        if hosts.is_empty() {
            return Err(NOTHING_WAITING.into());
        }
        Ok(XcpPoolPlan { hosts, skipped, eject, isos: self.isos.clone() })
    }

    /// Why server `host` can't be updated yet, when the pool's coordinator (always the first of
    /// `hosts`) still has updates waiting or still has to restart for ones installed: it comes
    /// first, as a member running newer software than its coordinator loses its connection to the pool.
    /// None for the coordinator itself, and once it is read, on, with nothing waiting and no restart pending.
    pub fn master_first(&self, host: &str) -> Option<String> {
        let (master, name, up, pending_restart) = self.hosts.first()?;
        if master == host {
            return None;
        }
        // (never a guess: the other servers wait until the coordinator is known to be up to date)
        let read = match self.xcp_found.as_ref().and_then(|f| f.iter().find(|h| h.host == *master)) {
            None => return Some(format!("{}'s updates haven't been read yet: the other servers wait until the pool's coordinator is known to be up to date.", name)),
            Some(h) => &h.result,
        };
        if !*up {
            return Some(format!("{} is the pool's coordinator and is off: it must be on, and updated first, before this server.", name));
        }
        match read {
            Err(_) => Some(format!("{}'s updates couldn't be read: the other servers wait until the pool's coordinator is known to be up to date.", name)),
            Ok(p) if !p.is_empty() => Some(format!("{} is the pool's coordinator and has updates waiting: update it first, then this server.", name)),
            Ok(_) if *pending_restart => Some(format!("{} is the pool's coordinator and has to restart first, for updates already installed: restart it, then update this server.", name)),
            Ok(_) => None,
        }
    }

    /// Whether its update is to come at a time of its own (one that didn't start then isn't).
    pub fn to_come(&self) -> bool {
        self.schedule.as_ref().map_or(false, |x| x.missed.is_none())
    }

    /// What installing would do now (None when there's nothing to: no list, nothing lacking and
    /// no server to restart).
    /// The running VMs that can't move off a server that restarts ("Mail Relay (on demo-host-02)"),
    /// as the pool's data says (their disks on their server's own storage).
    /// What carrying a VM off with its disks needs (the running VMs, the storage, the room).
    pub fn move_data(&self) -> Arc<MoveData> {
        Arc::new(MoveData { vms: self.vms.clone(), srs: self.srs.clone(), room: self.room.clone(), hosts: self.hosts.iter().map(|h| (h.0.clone(), h.1.clone())).collect() })
    }

    pub fn stuck_now(&self) -> Vec<String> {
        let Some(Ok(found)) = &self.found else { return vec![] };
        let restarting = |h: &str| found.hosts.iter().any(|x| x.host == h && x.needs_restart()) || self.hosts.iter().any(|x| x.0 == h && x.3);
        self.stuck.iter().filter(|s| restarting(&s.0)).map(|s| format!("{} (on {})", s.2, s.1)).collect()
    }

    pub fn plan(&self, restart: bool, stuck: Stuck) -> Option<Plan> {
        let found = self.found.as_ref()?.as_ref().ok()?;
        let hosts: Vec<PlanHost> = self
            .hosts
            .iter()
            .map(|(r, name, _, pending)| {
                let lack = found.hosts.iter().find(|h| h.host == *r);
                PlanHost { rref: r.clone(), name: name.clone(), updates: lack.map_or(0, |h| h.updates.len()), restart: lack.map_or(false, |h| h.needs_restart()), pending_restart: *pending }
            })
            .collect();
        let something = hosts.iter().any(|h| h.updates > 0 || (h.pending_restart && restart));
        something.then(|| Plan { hash: found.hash.clone(), restart, stuck, hosts, vm_names: self.vm_names.clone(), vms: self.vms.clone(), srs: self.srs.clone(), room: self.room.clone() })
    }
}

pub enum PoolUpdateAction {
    None,
    Close,
    /// Show another pool's.
    Pick(u32),
    /// Fetch the latest from the channel.
    Check,
    /// Read its list again (after it failed).
    Reread,
    Install(Plan),
    /// Update one XCP-ng server (its reference): maintenance mode, install, restart, back.
    UpdateHost(String),
    /// Update every XCP-ng server one after the other, the coordinator first; whether the ISOs in
    /// running VMs' drives are ejected first.
    UpdatePool { eject: bool },
    /// Include (after the warning) or leave out the beta updates of an XCP-ng pool.
    Beta(bool),
    /// Install them at a time of its own (instead of the one it had): when, whether servers restart,
    /// what becomes of the VMs that can't move, whether this computer is kept awake.
    Schedule { at: i64, restart: bool, stuck: Stuck, awake: bool },
    /// The same for an XCP-ng pool's rolling update (asked about first, with the day and time):
    /// when, whether the computer is kept awake, whether ISOs are ejected first.
    ScheduleXcp { at: i64, awake: bool, eject: bool },
    /// Forget the one it had.
    Unschedule,
    /// Open its Rolling Pool Upgrade, to a new version.
    Upgrade,
}

/// The question put to you when VMs can't move off a server that updates: for each, shut down or
/// carried off with its disks; the update waits for the answer.
pub struct StuckDialog {
    pub sid: u32,
    vms: Vec<StuckVm>,
    choice: Vec<Choice>,
    answer: Option<std::sync::mpsc::Sender<Option<Decisions>>>,
}

impl StuckDialog {
    pub fn new(sid: u32, vms: Vec<StuckVm>, answer: std::sync::mpsc::Sender<Option<Decisions>>) -> StuckDialog {
        // (shutting down is the choice that is always there; carrying it is the one that keeps it running)
        let choice = vms.iter().map(|_| Choice::ShutDown).collect();
        StuckDialog { sid, vms, choice, answer: Some(answer) }
    }

    /// Answers the update: the choices, or none to cancel it.
    pub fn answer(&mut self, yes: bool) {
        if let Some(a) = self.answer.take() {
            let _ = a.send(yes.then(|| self.vms.iter().zip(&self.choice).map(|(v, c)| (v.vm.clone(), *c)).collect()));
        }
    }

    /// Some(true): go on with these choices; Some(false): cancel the update.
    pub fn ui(&mut self, ctx: &egui::Context, pal: &Pal) -> Option<bool> {
        let mut out = None;
        dialog_window(ctx, "Some VMs can't move").show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.add(egui::Label::new("These VMs can't move to another server while theirs updates. The update waits for you: choose what becomes of each, or cancel it (nothing is changed or shut down before you go on).").wrap());
            ui.add_space(8.0);
            for (v, c) in self.vms.iter().zip(self.choice.iter_mut()) {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(format!("{}  ·  on {}", v.name, v.host_name)).strong().color(pal.ink));
                ui.label(egui::RichText::new(format!("Can't move because {}.", v.why)).size(12.5).color(pal.ink_soft));
                let shut = if v.clean { "Shut it down (started again after its server is back)" } else { "Turn it off, like pulling the plug: it can't be shut down cleanly (no guest tools), and its server's update goes on once it is off (started again after)" };
                ui.radio_value(c, Choice::ShutDown, shut);
                if v.carryable {
                    ui.radio_value(c, Choice::Carry, "Move it with its disks to another server's storage, running (moved back after, slow: the disks are copied twice)");
                }
            }
            ui.add_space(12.0);
            dialog_buttons(ui, |ui| {
                if dialog_button(ui, pal, "download", "Go on with the update", Look::Primary, true) {
                    out = Some(true);
                }
                if dialog_button(ui, pal, "close", "Cancel the update", Look::Plain, true) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    out = Some(false);
                }
            });
        });
        out
    }
}

pub struct PoolUpdateDialog {
    pub sid: u32,
    /// Restart the servers that need it; shut down the VMs that can't move off them (else stop).
    restart: bool,
    stuck: Stuck,
    /// The day and time being chosen, in place of the lists.
    form: Option<Form>,
    /// Eject the ISOs in running VMs' DVD drives before a rolling update of an XCP-ng pool.
    eject: bool,
    /// The beta warning is up, waiting for an answer.
    beta_warning: bool,
    /// When the update's calls were last copied.
    copied: Option<Instant>,
}

impl PoolUpdateDialog {
    /// (With the pool's update to come, if any: its choices are the ones shown.)
    pub fn new(sid: u32, schedule: Option<&Scheduled>) -> PoolUpdateDialog {
        PoolUpdateDialog { sid, restart: schedule.map_or(true, |x| x.restart), stuck: schedule.map_or(Stuck::Keep, |x| x.stuck), form: None, copied: None, eject: schedule.and_then(|x| x.xcp).map_or(true, |c| c.eject), beta_warning: false }
    }

    /// With the day and time being chosen (a check's screenshot).
    pub fn scheduling(mut self) -> PoolUpdateDialog {
        self.form = Some(Form::new(None, now()));
        self
    }

    pub fn ui(&mut self, ctx: &egui::Context, pal: &Pal, v: &PoolView) -> PoolUpdateAction {
        if v.reading.is_some() {
            crate::shown::repaint_after(ctx, Duration::from_secs(1));
        }
        let mut action = PoolUpdateAction::None;
        let running = v.run.as_ref().map_or(false, |r| r.ended().is_none());
        dialog_window(ctx, &format!("Updates for {}", v.name)).id(egui::Id::new("pool-update-dialog")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let ready = v.run.is_none() && (v.channel.is_some() || v.xcp);
            dialog_body(ui, ctx, |ui| {
            // other pools
            if v.pools.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for (sid, name) in &v.pools {
                        if ui.selectable_label(*sid == self.sid, name).clicked() && *sid != self.sid {
                            action = PoolUpdateAction::Pick(*sid);
                        }
                    }
                });
                ui.separator();
            }
            // how it stands, its channel, and Check now
            ui.horizontal(|ui| {
                if let Some((text, st)) = &v.status {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.5, tone(pal, *st));
                    ui.label(egui::RichText::new(text).size(14.5).color(pal.ink));
                }
            });
            if v.xcp {
                let how = if v.beta { "installs its updates, the beta ones too, over SSH with yum" } else { "installs its updates with XCP-ng's own updater" };
                ui.label(egui::RichText::new(format!("This lists what each server has waiting. Update on a server puts it in maintenance mode (its VMs move to the other servers), {}, restarts it, then takes it out of maintenance mode and brings its VMs back. One server at a time.", how)).color(pal.ink_soft));
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if v.xcp_reading.is_some() {
                            ui.label(egui::RichText::new("Asking the servers…").size(12.5).color(pal.ink_soft));
                            ui.add(crate::shown::Spinner::new().size(13.0));
                        } else if dialog_button(ui, pal, "rescan", "Read again", Look::Plain, !running) {
                            action = PoolUpdateAction::Reread;
                        }
                    });
                });
            } else if v.channel.is_none() {
                ui.label(egui::RichText::new("This pool has no update channel. Set one up in XenCenter (Pool → Configure Updates) or with xe repository-introduce, then come back here.").color(pal.ink_soft));
            } else if self.form.is_none() {
                ui.horizontal(|ui| {
                    let channel = v.channel.clone().unwrap_or_default();
                    let how = if v.bundle { format!("Update channel: {} (an offline bundle, uploaded with XenCenter)", channel) } else { format!("Update channel: {}", channel) };
                    ui.label(egui::RichText::new(how).size(12.5).color(pal.ink_faint));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if v.checking {
                            ui.label(egui::RichText::new("Fetching the latest updates…").size(12.5).color(pal.ink_soft));
                            ui.add(crate::shown::Spinner::new().size(13.0));
                        } else if !v.bundle && dialog_button(ui, pal, "rescan", "Check now", Look::Plain, !running) {
                            action = PoolUpdateAction::Check;
                        }
                    });
                });
                if let Some(e) = &v.check_error {
                    alert(ui, pal, false, "Couldn't fetch from the channel.", e, None);
                }
            }
            // (nothing to choose a time for any more: installed meanwhile, or by hand)
            let nothing = if v.xcp { v.xcp_pool_plan(self.eject).err().as_deref() == Some(NOTHING_WAITING) } else { matches!(v.found, Some(Ok(_))) && v.plan(self.restart, self.stuck).is_none() };
            if !ready || nothing {
                self.form = None;
            }
            if let (Some(x), None, true) = (&v.schedule, &self.form, ready) {
                self.scheduled(ui, pal, v, x, &mut action);
            }
            ui.add_space(4.0);
            match (&v.run, &mut self.form) {
                (Some(run), _) => steps(ui, pal, run, &mut self.copied, "Updating"),
                (None, None) => self.lists(ui, pal, v, &mut action),
                (None, Some(f)) => {
                    head(ui, pal, "When to install them");
                    f.when_row(ui, pal, now());
                    f.computer(ui, pal);
                    ui.add_space(4.0);
                    if v.xcp {
                        let how = format!(
                            "Updates every server that has something waiting then, the coordinator first, as Update the pool does: each in maintenance mode, restarted, then back. Beta updates: {}. ISOs ejected first: {}. If a VM can't move, it asks you before touching any server, and the update waits for your answer.",
                            if v.beta { "included" } else { "not included" },
                            if self.eject { "yes" } else { "no" }
                        );
                        ui.label(egui::RichText::new(how).size(12.5).color(pal.ink_soft));
                    } else {
                        self.restarts(ui, pal, v);
                    }
                }
            }
            // (a new version isn't an update: the other way)
            if v.run.is_none() && !v.xcp && self.form.is_none() {
                ui.add_space(2.0);
                let link = ui.link(egui::RichText::new("A new major version of XCP-ng? Rolling Pool Upgrade  ›").size(12.5).color(pal.link));
                if link.on_hover_text("Reinstalls each server with the new version, one at a time, its VMs moved to the others meanwhile").clicked() {
                    action = PoolUpdateAction::Upgrade;
                }
            }
            });
            ui.add_space(6.0);
            let mut back = false;
            // (Esc shuts an open list of days or hours first)
            let listing = self.form.as_ref().map_or(false, |f| f.listing);
            dialog_buttons(ui, |ui| {
                let plan = v.plan(self.restart, self.stuck);
                let off: Vec<&str> = v.hosts.iter().filter(|h| !h.2).map(|h| h.1.as_str()).collect();
                let blocked = !v.xcp && self.restart && self.stuck == Stuck::Keep && !v.stuck_now().is_empty();
                if let Some(f) = &self.form {
                    // (a server that's off now may be on by then: checked again as it starts)
                    let can = f.ahead(now()) && !blocked && !(v.xcp && crate::conn::view_only());
                    let resp = ui.add_enabled_ui(can, |ui| dialog_button(ui, pal, "clock", "Schedule update", Look::Primary, can));
                    if resp.inner {
                        action = if v.xcp { PoolUpdateAction::ScheduleXcp { at: f.at(), awake: f.awake, eject: self.eject } } else { PoolUpdateAction::Schedule { at: f.at(), restart: self.restart, stuck: self.stuck, awake: f.awake } };
                    }
                    if blocked {
                        resp.response.on_disabled_hover_text("Some VMs can't move off their server: see above");
                    } else if !can {
                        resp.response.on_disabled_hover_text("That time has already passed");
                    }
                    if dialog_button(ui, pal, "back", "Back", Look::Plain, true) || (!listing && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                        back = true;
                    }
                    return;
                }
                // (one to come already: changed, or cancelled, where it's said)
                if ready && !v.xcp && !v.to_come() {
                    let n = plan.as_ref().map_or(0, |p| p.hosts.iter().map(|h| h.updates).max().unwrap_or(0));
                    let what = match (&plan, n) {
                        (None, _) => "Install".to_string(),
                        (Some(_), 0) => "Restart servers".to_string(),
                        (Some(_), n) => format!("Install {} update{}", n, if n == 1 { "" } else { "s" }),
                    };
                    let can = plan.is_some() && off.is_empty() && !v.checking && !blocked;
                    let resp = ui.add_enabled_ui(can, |ui| dialog_button(ui, pal, "download", &what, Look::Primary, can));
                    let some = plan.is_some();
                    if resp.inner {
                        if let Some(p) = plan {
                            action = PoolUpdateAction::Install(p);
                        }
                    }
                    if !off.is_empty() {
                        resp.response.on_disabled_hover_text(format!("{} {} off: every server must be on to update", off.join(", "), if off.len() == 1 { "is" } else { "are" }));
                    } else if blocked {
                        resp.response.on_disabled_hover_text("Some VMs can't move off their server: see above");
                    }
                    if some && dialog_button(ui, pal, "clock", "Schedule update…", Look::Plain, true) {
                        self.form = Some(Form::new(v.schedule.as_ref(), now()));
                    }
                }
                let close = if running { "Close (it carries on)" } else { "Close" };
                if dialog_button(ui, pal, "close", close, Look::Plain, true) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    action = PoolUpdateAction::Close;
                }
            });
            if back || matches!(action, PoolUpdateAction::Schedule { .. } | PoolUpdateAction::ScheduleXcp { .. }) {
                self.form = None;
            }
        });
        action
    }

    /// The pool's update to come: when, and changing or cancelling it. One whose time passed
    /// without it: why.
    fn scheduled(&mut self, ui: &mut Ui, pal: &Pal, v: &PoolView, x: &Scheduled, action: &mut PoolUpdateAction) {
        let when = crate::update_schedule::when(x.at, now());
        if let Some(why) = &x.missed {
            if alert(ui, pal, false, &format!("The update scheduled for {} didn't start.", when), &format!("{}. Nothing was changed.", sentence(why)), Some(("close", "Dismiss"))) {
                *action = PoolUpdateAction::Unschedule;
            }
            return;
        }
        egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(10.0, 7.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                paint_glyph(ui.painter(), r, "clock", pal.blue);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(egui::RichText::new(format!("Scheduled for {}", when)).color(pal.ink));
                    let xcp_how;
                    let how = match (x.xcp, x.restart, x.stuck) {
                        (Some(c), _, _) => {
                            xcp_how = format!("One server at a time. Beta updates: {}. ISOs ejected: {}.", if c.beta { "included" } else { "not included" }, if c.eject { "yes" } else { "no" });
                            xcp_how.as_str()
                        }
                        (None, false, _) => "Servers aren't restarted.",
                        (None, true, Stuck::Keep) => "Servers restart if they need it. If a VM can't move, nothing is updated.",
                        (None, true, Stuck::Carry) => "Servers restart if they need it. VMs that can't move go with their disks.",
                        (None, true, Stuck::ShutDown) => "Servers restart if they need it. VMs that can't move shut down meanwhile.",
                    };
                    let more = match &v.waiting {
                        Some(why) => format!("It hasn't started yet: {}.", why),
                        None => "Leave this app open on this computer: it starts the update.".into(),
                    };
                    for text in [how, more.as_str()] {
                        ui.label(egui::RichText::new(text).size(12.0).color(pal.ink_faint));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if ui.link(egui::RichText::new("Cancel it").size(13.0).color(pal.link)).clicked() {
                        *action = PoolUpdateAction::Unschedule;
                    }
                    if ui.link(egui::RichText::new("Change").size(13.0).color(pal.link)).clicked() {
                        (self.restart, self.stuck) = (x.restart, x.stuck);
                        if let Some(c) = x.xcp {
                            self.eject = c.eject;
                        }
                        self.form = Some(Form::new(Some(x), now()));
                    }
                });
            });
        });
    }

    /// The beta (test) updates of XCP-ng: a tick, off, that asks for a warning to be accepted.
    fn xcp_beta(&mut self, ui: &mut Ui, pal: &Pal, v: &PoolView, action: &mut PoolUpdateAction) {
        head(ui, pal, "Beta updates");
        egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(10.0, 8.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let view_only = crate::conn::view_only();
            let mut on = v.beta;
            let tip = if view_only { "View only is on (Settings): beta updates are read over SSH, which it doesn't allow." } else { "Also offers the packages XCP-ng is still testing, from its testing and candidates repositories. They are read and installed on each server over SSH, as root (switched on for that where it's off)." };
            let was = on;
            ui.add_enabled_ui(!view_only, |ui| ui.checkbox(&mut on, "Include beta updates")).inner.on_hover_text(tip).on_disabled_hover_text(tip);
            if on != was {
                if on {
                    self.beta_warning = true;
                } else {
                    *action = PoolUpdateAction::Beta(false);
                }
            }
            if self.beta_warning && !v.beta {
                alert(ui, pal, true, "Only for test systems and home labs", "Beta updates are not finished: never use them on a production system. They can break a server or the pool, and there is no easy way back to the released versions. They are installed through SSH, with the login's password, as root, on every server. Where SSH is turned off on a server, the app switches it on for that and off again afterwards.", None);
                ui.horizontal(|ui| {
                    if dialog_button(ui, pal, "download", "I understand: include beta updates", Look::Danger, true) {
                        self.beta_warning = false;
                        *action = PoolUpdateAction::Beta(true);
                    }
                    if dialog_button(ui, pal, "close", "Cancel", Look::Plain, true) {
                        self.beta_warning = false;
                    }
                });
            } else if v.beta {
                ui.label(egui::RichText::new("Beta updates are included, for the list and for every Update below. Test systems and home labs only. They are read and installed over SSH as root, by yum with the testing and candidates repositories turned on for that one command. SSH is switched on for it where it's off, and off again after.").size(12.5).color(pal.ink_soft));
            }
        });
        ui.add_space(4.0);
    }

    /// An XCP-ng pool's rolling update: the running VMs with an ISO mounted, whether to eject them
    /// first, and the button.
    fn xcp_pool(&mut self, ui: &mut Ui, pal: &Pal, v: &PoolView, action: &mut PoolUpdateAction) {
        if v.xcp_found.is_none() {
            return;
        }
        head(ui, pal, "Rolling pool update");
        egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(10.0, 8.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(egui::RichText::new("Updates every server that has something waiting, one at a time, the pool's coordinator first. Each goes through the steps of its own Update button. It stops at the first one that fails and leaves the rest alone. If high availability is on, it is turned off before the first server is touched and on again, as it was, once every server is back up, enabled and live.").size(12.5).color(pal.ink_soft));
            if !v.isos.is_empty() {
                ui.label(egui::RichText::new(format!("Running VMs with an ISO mounted ({}):", v.isos.len())).size(12.5).color(pal.ink));
                for x in v.isos.iter().take(8) {
                    ui.label(egui::RichText::new(format!("{}  ·  {}", x.name, x.iso)).size(12.5).color(pal.ink_soft));
                }
                if v.isos.len() > 8 {
                    ui.label(egui::RichText::new(format!("and {} more", v.isos.len() - 8)).size(12.5).color(pal.ink_faint));
                }
                ui.checkbox(&mut self.eject, "Eject these ISOs first").on_hover_text("An ISO in a VM's drive can stop it moving to another server, and so stop the update. This empties the drives right before the first server goes into maintenance mode. They aren't put back.");
            }
            let plan = v.xcp_pool_plan(self.eject);
            let view_only = crate::conn::view_only();
            let enabled = plan.is_ok() && !view_only && v.run.is_none();
            ui.horizontal(|ui| {
                if dialog_button(ui, pal, "download", "Update the pool", Look::Primary, enabled) {
                    *action = PoolUpdateAction::UpdatePool { eject: self.eject };
                }
                // (one to come already: changed, or cancelled, where it's said)
                if !v.to_come() && dialog_button(ui, pal, "clock", "Schedule update…", Look::Plain, enabled) {
                    self.form = Some(Form::new(None, now()));
                }
                let why = if view_only { Some("View only is on (Settings): turn it off to install updates.".to_string()) } else { plan.as_ref().err().cloned() };
                if let Some(why) = why {
                    ui.add(egui::Label::new(egui::RichText::new(why).size(12.5).color(pal.ink_soft)).wrap());
                }
            });
        });
        ui.add_space(4.0);
    }

    /// The updates waiting, then each server's, then whether to restart them.
    fn lists(&mut self, ui: &mut Ui, pal: &Pal, v: &PoolView, action: &mut PoolUpdateAction) {
        if v.xcp {
            self.xcp_beta(ui, pal, v, action);
            self.xcp_pool(ui, pal, v, action);
            xcp_lists(ui, pal, v, action);
            return;
        }
        if v.channel.is_none() {
            return;
        }
        if v.never_checked && v.found.is_none() {
            ui.label(egui::RichText::new("It hasn't fetched updates from its channel yet: Check now does.").color(pal.ink_soft));
            return;
        }
        let found = match &v.found {
            None => {
                let secs = v.reading.map_or(0, |t| t.as_secs());
                ui.horizontal(|ui| {
                    ui.add(crate::shown::Spinner::new().size(13.0));
                    let how_long = if secs >= 5 { format!("  ({}:{:02})", secs / 60, secs % 60) } else { String::new() };
                    ui.label(egui::RichText::new(format!("Reading its updates…{}", how_long)).color(pal.ink_soft));
                });
                if secs >= 5 {
                    ui.label(egui::RichText::new("The coordinator asks each server which updates it lacks before it answers: the first time after a fetch, that can take several minutes.").size(12.0).color(pal.ink_faint));
                }
                return;
            }
            Some(Err(e)) => {
                if alert(ui, pal, false, "Couldn't read its updates.", e, Some(("retry", "Read again"))) {
                    *action = PoolUpdateAction::Reread;
                }
                return;
            }
            Some(Ok(f)) => f,
        };
        let wanted = found.wanted();
        if wanted.is_empty() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                paint_glyph(ui.painter(), r, "check", pal.green);
                ui.label(egui::RichText::new("Every server has every update the channel had when last checked.").color(pal.ink_soft));
            });
        } else {
            head(ui, pal, &format!("{} update{}", wanted.len(), if wanted.len() == 1 { "" } else { "s" }));
            egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("updates").max_height(if v.schedule.is_some() { 150.0 } else { 200.0 }).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, u) in wanted.iter().enumerate() {
                        update_row(ui, pal, u, i + 1 == wanted.len());
                    }
                });
            });
        }
        ui.add_space(4.0);
        head(ui, pal, &format!("Servers ({})", v.hosts.len()));
        egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(6.0, 4.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("servers").max_height(132.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (r, name, up, pending) in &v.hosts {
                    let lack = found.hosts.iter().find(|h| h.host == *r);
                    let n = lack.map_or(0, |h| h.updates.len());
                    let (text, col) = match (up, n, lack.map_or(false, |h| h.needs_restart()), pending) {
                        (false, _, _, _) => ("Off: can't be updated now".to_string(), pal.red),
                        (true, 0, _, true) => ("Must restart for updates installed before".to_string(), pal.orange),
                        (true, 0, _, false) => ("Up to date".to_string(), pal.green),
                        (true, n, restart, _) => (format!("{} update{}{}", n, if n == 1 { "" } else { "s" }, if restart { " · must restart after" } else { "" }), pal.ink_soft),
                    };
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                    ui.painter().text(pos2(row.min.x + 6.0, row.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), pal.ink);
                    ui.painter().text(pos2(row.max.x - 8.0, row.center().y), Align2::RIGHT_CENTER, text, FontId::proportional(13.0), col);
                }
            });
        });
        ui.add_space(4.0);
        if !v.to_come() {
            self.restarts(ui, pal, v);
        }
    }

    /// Whether the servers that need it restart, and what becomes of the VMs that can't move off
    /// them then (nothing, when none needs it).
    fn restarts(&mut self, ui: &mut Ui, pal: &Pal, v: &PoolView) {
        let Some(Ok(found)) = &v.found else { return };
        let needs = found.hosts.iter().any(|h| h.needs_restart()) || v.hosts.iter().any(|h| h.3);
        if needs {
            crate::app::tick(ui, pal, &mut self.restart, "Restart the servers that need it, one at a time, the coordinator first");
            if self.restart {
                ui.indent("stuck", |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.add(egui::Label::new(egui::RichText::new("Before a server restarts, its VMs move to the other servers and keep running. For any that can't move (disks on that server's own storage, no room on the others…):").size(12.5).color(pal.ink_soft)).wrap());
                    ui.radio_value(&mut self.stuck, Stuck::Keep, "Keep them running: don't update if one can't move");
                    ui.radio_value(&mut self.stuck, Stuck::Carry, "Move them with their disks to another server, and back after (slow: disks copied twice)");
                    ui.radio_value(&mut self.stuck, Stuck::ShutDown, "Shut only those down while their server restarts, and start them again after");
                    // the ones the pool's data says can't (their disks on their server's own storage):
                    // said only when they stop the update
                    let stuck = v.stuck_now();
                    if !stuck.is_empty() && self.stuck == Stuck::Keep {
                        let one = stuck.len() == 1;
                        ui.add_space(4.0);
                        let title = format!("{} can't move: {} on {} server's own storage.", if one { "A VM" } else { "Some VMs" }, if one { "its disks are" } else { "their disks are" }, if one { "its" } else { "their" });
                        let text = format!("{}. The update won't start till {} on shared storage, or you choose to shut {} down.", stuck.join(", "), if one { "its disks are" } else { "theirs are" }, if one { "it" } else { "them" });
                        alert(ui, pal, false, &title, &text, None);
                    }
                });
            } else {
                ui.label(egui::RichText::new("The updates are installed but some only take effect once their server restarts: do it later from its page.").size(12.0).color(pal.ink_faint));
            }
        }
    }
}

/// A list's title: small, soft, in capitals.
/// An XCP-ng pool's servers, each with the packages it has updates for (the updater plugin's
/// answer), or why that couldn't be read. Look only.
fn xcp_lists(ui: &mut Ui, pal: &Pal, v: &PoolView, action: &mut PoolUpdateAction) {
    let Some(found) = &v.xcp_found else {
        let secs = v.xcp_reading.map_or(0, |t| t.as_secs());
        ui.horizontal(|ui| {
            ui.add(crate::shown::Spinner::new().size(13.0));
            let how_long = if secs >= 5 { format!("  ({}:{:02})", secs / 60, secs % 60) } else { String::new() };
            ui.label(egui::RichText::new(format!("Reading its updates…{}", how_long)).color(pal.ink_soft));
        });
        if secs >= 5 {
            ui.label(egui::RichText::new("Each server asks its repositories what's new: that can take a minute.").size(12.0).color(pal.ink_faint));
        }
        return;
    };
    head(ui, pal, &format!("Servers ({})", v.hosts.len()));
    egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(6.0, 4.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("xcp-updates").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (r, name, up, _) in &v.hosts {
                let got = found.iter().find(|h| h.host == *r).map(|h| &h.result);
                let (text, col) = match (up, got) {
                    (false, _) => ("Off: can't be read now".to_string(), pal.red),
                    (true, None) => ("Not read".to_string(), pal.ink_faint),
                    (true, Some(Err(_))) => ("Couldn't be read".to_string(), pal.orange),
                    (true, Some(Ok(p))) if p.is_empty() => ("Up to date".to_string(), pal.green),
                    (true, Some(Ok(p))) => (format!("{} update{} · {}", p.len(), if p.len() == 1 { "" } else { "s" }, fmt_bytes(p.iter().map(|x| x.size).sum())), pal.ink_soft),
                };
                let waiting = matches!((up, got), (true, Some(Ok(p))) if !p.is_empty());
                // (room at the right for the button)
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                ui.painter().text(pos2(row.min.x + 6.0, row.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), pal.ink);
                let right = if waiting { row.max.x - 96.0 } else { row.max.x - 8.0 };
                ui.painter().text(pos2(right, row.center().y), Align2::RIGHT_CENTER, text, FontId::proportional(13.0), col);
                if waiting {
                    let (why, ok): (String, bool) = if crate::conn::view_only() {
                        ("View only is on (Settings): turn it off to install updates.".into(), false)
                    } else if let Some(why) = v.master_first(r) {
                        (why, false)
                    } else if v.in_maintenance.contains(r) {
                        ("It is in maintenance mode: take it out first (Exit Maintenance Mode, on its page), so the VMs it moved come back.".into(), false)
                    } else {
                        ("Puts it in maintenance mode (its VMs move to the other servers), installs its updates, restarts it, then takes it out of maintenance mode and brings its VMs back. If high availability is on, it is turned off first and on again at the end (once every server is up, enabled and live).".into(), true)
                    };
                    let button = Rect::from_min_size(pos2(row.max.x - 88.0, row.center().y - 11.0), vec2(80.0, 22.0));
                    let resp = ui.add_enabled_ui(ok, |ui| ui.put(button, egui::Button::new(egui::RichText::new("Update").size(12.5)).corner_radius(CornerRadius::from(6.0)))).inner;
                    let resp = resp.on_hover_text(why.clone()).on_disabled_hover_text(why);
                    if ok && resp.clicked() {
                        *action = PoolUpdateAction::UpdateHost(r.clone());
                    }
                }
                if let Some(left) = found.iter().find(|h| h.host == *r).and_then(|h| h.warn.as_ref()) {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(left).size(12.5).color(pal.red));
                    });
                    ui.add_space(6.0);
                }
                match (up, got) {
                    (true, Some(Err(why))) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(why).size(12.5).color(pal.ink_soft));
                        });
                        ui.add_space(6.0);
                    }
                    (true, Some(Ok(list))) => {
                        for (i, p) in list.iter().enumerate() {
                            package_row(ui, pal, p, i + 1 == list.len());
                        }
                    }
                    _ => {}
                }
            }
        });
    });
}

/// A package: its name and the version it would be updated to, its size at the right; under
/// them its one-line description and when its change log's newest entry is from. That entry under
/// the mouse; a click opens its page.
fn package_row(ui: &mut Ui, pal: &Pal, p: &PackageUpdate, last: bool) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 42.0), if p.url.is_empty() { Sense::hover() } else { Sense::click() });
    let g = ui.painter();
    if resp.hovered() {
        g.rect_filled(r.shrink(2.0), CornerRadius::from(6.0), pal.hover);
    }
    let x = r.min.x + 22.0;
    if p.beta {
        g.text(pos2(r.max.x - 72.0, r.min.y + 14.0), Align2::RIGHT_CENTER, "BETA", FontId::proportional(11.5), pal.orange);
    }
    g.text(pos2(r.max.x - 10.0, r.min.y + 14.0), Align2::RIGHT_CENTER, if p.size > 0 { fmt_bytes(p.size) } else { String::new() }, FontId::proportional(12.5), pal.ink_faint);
    let room = r.max.x - 90.0 - x;
    let mut job = egui::text::LayoutJob::simple_singleline(format!("{}  {}", p.name, p.new_version()), FontId::proportional(13.5), pal.ink);
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = g.layout_job(job);
    g.galley(pos2(x, r.min.y + 14.0 - galley.size().y / 2.0), galley, pal.ink);
    let mut about = vec![];
    if !p.summary.is_empty() {
        about.push(p.summary.clone());
    }
    if let Some(t) = p.changed {
        about.push(format!("changed {}", fmt_date(t)));
    }
    let mut job = egui::text::LayoutJob::simple_singleline(about.join("  ·  "), FontId::proportional(12.0), pal.ink_faint);
    job.wrap = egui::text::TextWrapping { max_width: r.max.x - 10.0 - x, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = g.layout_job(job);
    g.galley(pos2(x, r.min.y + 31.0 - galley.size().y / 2.0), galley, pal.ink_faint);
    if !last {
        g.line_segment([pos2(x, r.max.y - 0.5), pos2(r.max.x - 10.0, r.max.y - 0.5)], egui::Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)));
    }
    let mut tip = if p.summary.is_empty() { p.name.clone() } else { format!("{}: {}", p.name, p.summary) };
    if p.beta {
        tip.push_str("\n\nBeta: from XCP-ng's testing or candidates repository, not released yet.");
    }
    if !p.changed_what.is_empty() {
        tip.push_str(&format!("\n\nIts newest change log entry{}:\n{}", if p.changed_by.is_empty() { String::new() } else { format!(" (by {})", p.changed_by) }, p.changed_what));
    }
    if !p.license.is_empty() {
        tip.push_str(&format!("\n\nLicense: {}", p.license));
    }
    let page = crate::update::web_page(&p.url);
    let resp = resp.on_hover_text(if page { format!("{}\n\nClick to open its page.", tip) } else { tip });
    if resp.clicked() && page {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&p.url));
    }
}

pub(crate) fn head(ui: &mut Ui, pal: &Pal, text: &str) {
    ui.label(egui::RichText::new(text.to_uppercase()).size(11.0).color(pal.ink_faint));
}

/// A dot's colour for how something stands.
pub fn tone(pal: &Pal, st: Standing) -> Color32 {
    match st {
        Standing::Good => pal.green,
        // (the network tiles' "out")
        Standing::Pending => pal.orange,
        Standing::Watch => pal.orange,
        Standing::Bad => pal.red,
        Standing::Unknown => pal.grey,
    }
}

/// An update: its kind in a tag, its summary; under it its id, when it came out and what it asks
/// of the server. Its description under the mouse; a click opens its page.
fn update_row(ui: &mut Ui, pal: &Pal, u: &UpdateInfo, last: bool) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 48.0), if u.url.is_empty() { Sense::hover() } else { Sense::click() });
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r.shrink(2.0), CornerRadius::from(6.0), pal.hover);
    }
    // (security in red, as the dot that says some are waiting)
    let tag = u.kind_words();
    let col = match tag.as_str() {
        "Security" => pal.red,
        "Bug fix" => pal.blue,
        "Improvement" | "New feature" => pal.green,
        _ => pal.grey,
    };
    let tag = tag.as_str();
    let tag_r = Rect::from_min_size(pos2(r.min.x + 10.0, r.min.y + 9.0), vec2(82.0, 18.0));
    p.rect_filled(tag_r, CornerRadius::from(9.0), col.gamma_multiply(if pal.dark { 0.25 } else { 0.16 }));
    p.text(tag_r.center(), Align2::CENTER_CENTER, tag, FontId::proportional(11.0), col);
    let x = tag_r.max.x + 12.0;
    let room = r.max.x - 10.0 - x;
    let mut job = egui::text::LayoutJob::simple_singleline(u.summary.clone(), FontId::proportional(13.5), pal.ink);
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = p.layout_job(job);
    p.galley(pos2(x, r.min.y + 18.0 - g.size().y / 2.0), g, pal.ink);
    let asks: Vec<&str> = u
        .guidance
        .iter()
        .filter_map(|g| match g.as_str() {
            "RebootHost" => Some("restarts the server"),
            "RestartToolstack" => Some("restarts the toolstack"),
            "EvacuateHost" => Some("moves its VMs"),
            "RestartDeviceModel" | "RestartVM" => Some("VMs restart"),
            _ => None,
        })
        .collect();
    let mut about = vec![u.id.clone()];
    if let Some(t) = u.issued {
        about.push(fmt_date(t));
    }
    if u.severity.eq_ignore_ascii_case("high") {
        about.push("high severity".into());
    }
    about.extend(asks.iter().map(|a| a.to_string()));
    p.text(pos2(x, r.min.y + 35.0), Align2::LEFT_CENTER, about.join("  ·  "), FontId::proportional(12.0), pal.ink_faint);
    if !last {
        p.line_segment([pos2(r.min.x + 10.0, r.max.y - 0.5), pos2(r.max.x - 10.0, r.max.y - 0.5)], egui::Stroke::new(1.0_f32, pal.border.gamma_multiply(0.6)));
    }
    let tip = if u.description.is_empty() { u.summary.clone() } else { format!("{}\n\n{}", u.summary, u.description) };
    let page = crate::update::web_page(&u.url);
    let resp = resp.on_hover_text(if !page { tip } else { format!("{}\n\nClick to open its page.", tip) });
    if resp.clicked() && page {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&u.url));
    }
}

/// An update's steps as they go (under `title`), every call to the server under them (as in a
/// terminal), and how it ended.
pub(crate) fn steps(ui: &mut Ui, pal: &Pal, run: &UpdateRun, copied: &mut Option<Instant>, title: &str) {
    head(ui, pal, title);
    egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(10.0)).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // (always this tall, scrolling to the latest: the dialog doesn't grow as the steps come)
        egui::ScrollArea::vertical().id_salt("steps").min_scrolled_height(STEPS_HEIGHT).max_height(STEPS_HEIGHT).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (text, state, more, began) in run.steps() {
                // a long step says how long it's been ("restarting… 2:15")
                let secs = began.elapsed().as_secs();
                let text = if state == StepState::Doing && secs >= 5 { format!("{}   {}:{:02}", text, secs / 60, secs % 60) } else { text };
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    match state {
                        StepState::Doing => {
                            ui.put(r, crate::shown::Spinner::new().size(13.0));
                        }
                        StepState::Done => paint_glyph(ui.painter(), r, "check", pal.green),
                        StepState::Failed => paint_glyph(ui.painter(), r, "error", pal.red),
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(egui::RichText::new(&text).color(pal.ink));
                        if !more.is_empty() {
                            ui.label(egui::RichText::new(&more).size(12.0).color(if state == StepState::Failed { pal.red } else { pal.ink_faint }));
                        }
                    });
                });
            }
        });
    });
    let ended = run.ended();
    ui.add_space(2.0);
    // (always this tall: the dialog doesn't grow as the calls come)
    transcript(ui, pal, &run.trace, copied, ended.is_none(), Some(SHELL_HEIGHT));
    match ended {
        None => {
            ui.label(egui::RichText::new("This goes on if the dialog is closed; Activities shows how it's going.").size(12.0).color(pal.ink_faint));
            crate::shown::repaint_after(ui.ctx(), Duration::from_millis(500));
        }
        Some(Ok(said)) => {
            let left = run.left();
            if left.is_empty() {
                ui.label(egui::RichText::new(format!("Done: {}.", said)).color(pal.green));
            } else {
                alert(ui, pal, false, &format!("{}, but some is left to do:", sentence(&said)), &format!("{}.", left.join("; ")), None);
            }
        }
        Some(Err(why)) => {
            let left = run.left();
            let text = if left.is_empty() { why } else { format!("{}.\n\nLeft to do: {}.", why, left.join("; ")) };
            alert(ui, pal, false, "Stopped:", &text, None);
        }
    }
}

/// A sentence's start: its first letter a capital.
fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Seconds since 1970, now.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|t| t.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_take_vms_after_as_before() {
        // (the demo stops a server taking VMs as it installs, as XCP-ng does)
        let conn = crate::conn::DemoConnection::new();
        let found = conn.pool_updates().unwrap();
        let d = conn.fetch(0).unwrap();
        let hosts: Vec<PlanHost> = d
            .hosts
            .iter()
            .map(|h| {
                let lack = found.hosts.iter().find(|x| x.host == h.rref);
                PlanHost { rref: h.rref.clone(), name: h.name.clone(), updates: lack.map_or(0, |x| x.updates.len()), restart: lack.map_or(false, |x| x.needs_restart()), pending_restart: false }
            })
            .collect();
        assert!(hosts.iter().any(|h| h.updates > 0));
        let took: Vec<bool> = hosts.iter().map(|h| conn.host_enabled(&h.rref).unwrap()).collect();
        // installed, no restart now
        let plan = Plan { hash: found.hash.clone(), restart: false, stuck: Stuck::Keep, hosts: hosts.clone(), vm_names: vec![], vms: vec![], srs: vec![], room: vec![] };
        let r = UpdateRun::new(Arc::new(Trace::default()));
        run(&conn, &plan, &r, &|_, _| {}).unwrap();
        let after: Vec<bool> = hosts.iter().map(|h| conn.host_enabled(&h.rref).unwrap()).collect();
        assert_eq!(after, took, "{:?}", r.left());
    }

    /// The demo's servers and VMs as the app would plan them, those that can't move shut down.
    fn demo_plan(conn: &crate::conn::DemoConnection) -> Plan {
        let found = conn.pool_updates().unwrap();
        let d = conn.fetch(0).unwrap();
        let hosts = d.hosts.iter().map(|h| PlanHost { rref: h.rref.clone(), name: h.name.clone(), updates: found.hosts.iter().find(|x| x.host == h.rref).map_or(0, |x| x.updates.len()).max(1), restart: true, pending_restart: false }).collect();
        Plan { hash: found.hash.clone(), restart: true, stuck: Stuck::ShutDown, hosts, vm_names: d.vms.iter().map(|v| (v.rref.clone(), v.name.clone())).collect(), vms: vec![], srs: vec![], room: vec![] }
    }

    #[test]
    fn a_late_server_gets_its_vms_back_and_the_next_waits() {
        // host-b (it holds Mail Relay on its own storage) takes too long: once back it's finished
        // with, and the server after it isn't touched
        let conn = crate::conn::DemoConnection::new();
        let mut plan = demo_plan(&conn);
        plan.hosts.sort_by_key(|h| h.rref != "host-b");
        assert!(plan.hosts.len() > 1);
        conn.late.lock().unwrap().push("host-b".into());
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run(&conn, &plan, &r, &|_, _| {}).unwrap_err();
        assert!(why.contains("stopped before"), "{}", why);
        let d = conn.fetch(0).unwrap();
        assert_eq!(d.vm("vm-mail").map(|v| (v.power, v.host.clone())), Some((PowerState::Running, Some("host-b".into()))));
        assert!(conn.host_enabled("host-b").unwrap());
        assert!(!r.steps().iter().any(|s| s.0.starts_with(&format!("{}:", plan.hosts[1].name))), "{:?}", r.steps().iter().map(|s| s.0.clone()).collect::<Vec<_>>());
        assert_eq!(r.left().len(), 1, "{:?}", r.left());
    }

    #[test]
    fn said_with_names() {
        let host = |r: &str, name: &str| PlanHost { rref: r.into(), name: name.into(), updates: 1, restart: true, pending_restart: false };
        let plan = Plan { hash: String::new(), restart: true, stuck: Stuck::Keep, hosts: vec![host("OpaqueRef:h1", "tico")], vm_names: vec![("OpaqueRef:v1".into(), "TrueNAS".into())], vms: vec![], srs: vec![], room: vec![] };
        assert_eq!(plan.named("The server said: HOST_DISABLED (OpaqueRef:h1) for OpaqueRef:v1"), "The server said: HOST_DISABLED (tico) for TrueNAS");
        assert_eq!(plan.stuck_words("tico", &[("OpaqueRef:v1".into(), "VM_REQUIRES_SR OpaqueRef:v1 OpaqueRef:sr".into())]), "TrueNAS on tico (its disks are on this server's own storage)");
        assert_eq!(in_words("HA_IS_ENABLED", &plan.hosts), "High availability is on: turn it off while the pool updates");
        assert_eq!(in_words("HOST_OFFLINE OpaqueRef:h1", &plan.hosts), "tico is off: every server must be on");
    }

    #[test]
    fn where_a_carried_vm_goes() {
        const GB: i64 = 1 << 30;
        let sr = |r: &str, free: i64, seen: &[&str]| PlanSr { rref: r.into(), free: free * GB, seen_by: seen.iter().map(|s| s.to_string()).collect(), live_out: true, live_in: r != "local-x" };
        let plan = Plan {
            hash: String::new(),
            restart: true,
            stuck: Stuck::Carry,
            hosts: vec![],
            vm_names: vec![],
            vms: vec![],
            srs: vec![sr("local-a", 500, &["a"]), sr("local-b", 30, &["b"]), sr("local-c", 300, &["c"]), sr("nfs", 900, &["a", "b", "c"])],
            room: vec![("a".into(), 8 * GB), ("b".into(), 64 * GB), ("c".into(), 32 * GB)],
        };
        let vm = PlanVm { rref: "v".into(), mem: 16 * GB, disks: vec![("0".into(), 100 * GB, "local-a".into()), ("1".into(), 50 * GB, "nfs".into())] };
        // the roomiest other server (b), its own storage too small for the disk: the shared one;
        // the disk already on shared storage stays
        assert_eq!(plan.place("a", &vm, &[]), Some(("b".to_string(), vec![("0".to_string(), "nfs".to_string())])));
        // b's memory taken already: c, its own storage
        assert_eq!(plan.place("a", &vm, &[("b".into(), 60 * GB)]), Some(("c".to_string(), vec![("0".to_string(), "local-c".to_string())])));
        // c's own storage can't take a running VM's disk: the shared one
        let mut no_mirror = Plan { srs: plan.srs.clone(), room: plan.room.clone(), vms: vec![], hosts: vec![], vm_names: vec![], hash: String::new(), restart: true, stuck: Stuck::Carry };
        no_mirror.srs.iter_mut().filter(|x| x.rref == "local-c").for_each(|x| x.live_in = false);
        assert_eq!(no_mirror.place("a", &vm, &[("b".into(), 60 * GB)]), Some(("c".to_string(), vec![("0".to_string(), "nfs".to_string())])));
        // nowhere with the memory
        assert_eq!(plan.place("a", &PlanVm { mem: 100 * GB, ..vm }, &[]), None);
    }

    fn host_plan(conn: &crate::conn::DemoConnection, host: &str) -> HostPlan {
        let d = conn.fetch(0).unwrap();
        let h = d.hosts.iter().find(|h| h.rref == host).unwrap();
        HostPlan { beta: false, moves: Default::default(), rref: h.rref.clone(), name: h.name.clone(), updates: 5, vm_names: d.vms.iter().map(|v| (v.rref.clone(), v.name.clone())).collect() }
    }

    fn step_names(r: &UpdateRun) -> Vec<String> {
        r.steps().iter().map(|s| s.0.clone()).collect()
    }

    /// One server's update, start to end: marked as in maintenance while its VMs are off it, its
    /// packages installed, restarted, then out of maintenance mode with its VMs back.
    #[test]
    fn one_server_updates_and_its_vms_come_back() {
        let conn = crate::conn::DemoConnection::new();
        let before = conn.fetch(0).unwrap();
        let on_a: Vec<String> = before.vms.iter().filter(|v| v.host.as_deref() == Some("host-a") && v.power == PowerState::Running).map(|v| v.rref.clone()).collect();
        assert!(!on_a.is_empty());
        assert!(!conn.host_packages("host-a").unwrap().is_empty());
        let plan = host_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let told = Mutex::new(vec![]);
        let said = run_host(&conn, &plan, &r, &|h, back| told.lock().unwrap().push((h.to_string(), back))).unwrap();
        assert!(said.starts_with("Installed 5 updates on "), "{}", said);
        // restarted, once: going and back
        assert_eq!(*told.lock().unwrap(), vec![("host-a".to_string(), false), ("host-a".to_string(), true)]);
        let steps = step_names(&r);
        let at = |what: &str| steps.iter().position(|s| s.contains(what)).unwrap_or_else(|| panic!("no step '{}' in {:?}", what, steps));
        assert!(at("entering maintenance mode") < at("installing 5 updates") && at("installing 5 updates") < at("restarting") && at("restarting") < at("leaving maintenance mode"), "{:?}", steps);
        assert!(r.steps().iter().all(|s| s.1 == StepState::Done), "{:?}", r.steps());
        assert!(r.left().is_empty(), "{:?}", r.left());
        // out of maintenance mode, taking VMs, its VMs back where they were, nothing left to install
        assert!(!conn.host_in_maintenance("host-a").unwrap());
        assert!(conn.host_enabled("host-a").unwrap());
        let after = conn.fetch(0).unwrap();
        for vm in &on_a {
            assert_eq!(after.vm(vm).and_then(|v| v.host.clone()), Some("host-a".to_string()), "{} isn't back", vm);
        }
        assert!(conn.host_packages("host-a").unwrap().is_empty());
        assert!(!conn.host_packages("host-b").unwrap().is_empty(), "the other server was touched");
    }

    /// A VM that can't move stops it before anything is changed: nothing shut down, not in maintenance mode.
    #[test]
    fn a_vm_that_cant_move_stops_it_before_anything_changes() {
        let conn = crate::conn::DemoConnection::new();
        let plan = host_plan(&conn, "host-b");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("nothing was changed, nothing shut down") && why.contains("Mail Relay") && why.contains("can't move"), "{}", why);
        assert!(!conn.host_in_maintenance("host-b").unwrap());
        assert!(conn.host_enabled("host-b").unwrap());
        assert!(!step_names(&r).iter().any(|s| s.contains("installing")));
        assert!(!conn.host_packages("host-b").unwrap().is_empty());
    }

    const GB: i64 = 1 << 30;
    type Calls = Arc<Mutex<Vec<Vec<StuckVm>>>>;

    /// An asker that answers every VM with `choice` (none: cancels), noting what it was asked.
    fn answering(choice: Option<Choice>) -> (Asker, Calls) {
        let calls: Calls = Default::default();
        let seen = calls.clone();
        (
            Arc::new(move |vms: Vec<StuckVm>| {
                let d = choice.map(|c| vms.iter().map(|v| (v.vm.clone(), c)).collect());
                seen.lock().unwrap().push(vms);
                d
            }),
            calls,
        )
    }

    /// What carrying Mail Relay off its server needs: it's on host-b's own storage; the shared
    /// storage is seen by both servers.
    fn mail_moves(conn: &crate::conn::DemoConnection) -> Arc<MoveData> {
        let d = conn.fetch(0).unwrap();
        let v = d.vm("vm-mail").unwrap();
        let disk = v.disks.iter().find(|k| k.kind == "Disk").unwrap();
        Arc::new(MoveData {
            vms: vec![PlanVm { rref: "vm-mail".into(), mem: 2 * GB, disks: vec![(disk.device.clone(), disk.size, disk.sr.clone())] }],
            srs: vec![
                PlanSr { rref: "sr-nfs".into(), free: 500 * GB, seen_by: vec!["host-a".into(), "host-b".into()], live_out: true, live_in: true },
                PlanSr { rref: disk.sr.clone(), free: 100 * GB, seen_by: vec!["host-b".into()], live_out: true, live_in: false },
            ],
            room: vec![("host-a".into(), 20 * GB), ("host-b".into(), 20 * GB)],
            hosts: vec![("host-a".into(), "demo-host-01".into()), ("host-b".into(), "demo-host-02".into())],
        })
    }

    fn asked_plan(conn: &crate::conn::DemoConnection, host: &str) -> HostPlan {
        HostPlan { moves: mail_moves(conn), ..host_plan(conn, host) }
    }

    fn vm_state(conn: &crate::conn::DemoConnection, vm: &str) -> (PowerState, Option<String>) {
        let d = conn.fetch(0).unwrap();
        let v = d.vm(vm).unwrap();
        (v.power.clone(), v.host.clone())
    }

    /// A VM that can't move is put to you, with where it is and why; shutting it down halts
    /// nothing else, and it starts again once its server is back.
    #[test]
    fn a_vm_that_cant_move_can_be_shut_down_and_starts_again() {
        let conn = crate::conn::DemoConnection::new();
        let (ask, calls) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| {}).unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        let v = &calls[0][0];
        assert_eq!((v.name.as_str(), v.host_name.as_str(), v.carryable, v.clean), ("Mail Relay", "demo-host-02", true, true));
        assert!(v.why.contains("own storage"), "{}", v.why);
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
        assert!(!conn.host_in_maintenance("host-b").unwrap());
        assert!(step_names(&r).iter().any(|s| s.contains("Waiting for your answer") && s.contains("Mail Relay")), "{:?}", step_names(&r));
    }

    /// Carried off with its disks: it runs elsewhere while its server updates, then goes back with
    /// its disks where they were.
    #[test]
    fn a_vm_that_cant_move_can_be_carried_with_its_disks_and_comes_back() {
        let conn = crate::conn::DemoConnection::new();
        let home = conn.fetch(0).unwrap().vm("vm-mail").unwrap().disks.iter().find(|k| k.kind == "Disk").unwrap().sr.clone();
        let (ask, _) = answering(Some(Choice::Carry));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let seen_away = Mutex::new(None);
        run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, back| {
            if !back {
                *seen_away.lock().unwrap() = Some(vm_state(&conn, "vm-mail"));
            }
        })
        .unwrap();
        assert_eq!(*seen_away.lock().unwrap(), Some((PowerState::Running, Some("host-a".to_string()))), "it ran on the other server meanwhile");
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
        assert_eq!(conn.fetch(0).unwrap().vm("vm-mail").unwrap().disks.iter().find(|k| k.kind == "Disk").unwrap().sr, home);
        let steps = step_names(&r);
        assert!(steps.iter().any(|s| s.contains("moving Mail Relay with its disks")) && steps.iter().any(|s| s.contains("bringing Mail Relay back")), "{:?}", steps);
        assert!(r.left().is_empty(), "{:?}", r.left());
    }

    /// Cancelling from the question changes nothing.
    #[test]
    fn cancelling_the_question_changes_nothing() {
        let conn = crate::conn::DemoConnection::new();
        let (ask, _) = answering(None);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let why = run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("you cancelled") && why.contains("nothing was changed"), "{}", why);
        assert!(!conn.host_in_maintenance("host-b").unwrap());
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
    }

    /// The other reasons are in the question too: the do-not-migrate flag, a passed-through PCI
    /// device; neither can go with its disks. One that can't be shut down cleanly says so, and
    /// is turned off only because it was chosen.
    #[test]
    fn other_reasons_are_asked_too() {
        let conn = crate::conn::DemoConnection::new();
        conn.stuck_extra.lock().unwrap().extend([("vm-web".to_string(), "VM_MIGRATE_BLOCKED".to_string()), ("vm-db".to_string(), "VM_HAS_PCI_ATTACHED".to_string())]);
        conn.no_clean.lock().unwrap().push("vm-db".into());
        let (ask, calls) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let before = conn.fetch(0).unwrap();
        run_host(&conn, &asked_plan(&conn, "host-a"), &r, &|_, _| {}).unwrap();
        let calls = calls.lock().unwrap();
        let by = |vm: &str| calls[0].iter().find(|v| v.vm == vm).unwrap().clone();
        assert!(by("vm-web").why.contains("do-not-migrate") && !by("vm-web").carryable && by("vm-web").clean);
        assert!(by("vm-db").why.contains("PCI passthrough") && !by("vm-db").carryable && !by("vm-db").clean);
        // (both are back, on their server)
        for vm in ["vm-web", "vm-db"] {
            assert!(before.vm(vm).is_some());
            assert_eq!(vm_state(&conn, vm), (PowerState::Running, Some("host-a".to_string())), "{}", vm);
        }
    }

    fn with_ha(conn: &crate::conn::DemoConnection) {
        *conn.ha_on.lock().unwrap() = true;
    }

    /// With high availability on, it goes off once before the first server is touched and on again,
    /// as it was, once every server is back: both in the steps.
    #[test]
    fn high_availability_goes_off_for_the_update_and_back_on_after() {
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let said = run_host(&conn, &host_plan(&conn, "host-a"), &r, &|_, _| {}).unwrap();
        assert!(!said.contains("OFF"), "{}", said);
        assert_eq!(*conn.ha_log.lock().unwrap(), vec!["off".to_string(), "on sr-nfs 1".to_string()]);
        assert!(*conn.ha_on.lock().unwrap());
        let steps = step_names(&r);
        let at = |what: &str| steps.iter().position(|s| s.contains(what)).unwrap_or_else(|| panic!("no step '{}' in {:?}", what, steps));
        assert!(at("Turning high availability off") < at("entering maintenance mode") && at("leaving maintenance mode") < at("Turning high availability back on"), "{:?}", steps);
        assert!(r.steps().iter().all(|s| s.1 == StepState::Done), "{:?}", r.steps());
        // the whole pool: off once, on once
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        conn.start_vm_on("vm-desk", "host-a").ok();
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| asked_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let (ask, _) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_pool(&conn, &plan, &r, &|_, _| {}).unwrap();
        assert_eq!(*conn.ha_log.lock().unwrap(), vec!["off".to_string(), "on sr-nfs 1".to_string()]);
    }

    /// A server that isn't enabled and live stops it before anything is changed, naming it.
    #[test]
    fn high_availability_is_not_touched_while_a_server_is_down() {
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        conn.enter_maintenance("host-b", true).unwrap();
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &host_plan(&conn, "host-a"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("demo-host-02") && why.contains("enabled and live"), "{}", why);
        assert!(conn.ha_log.lock().unwrap().is_empty() && *conn.ha_on.lock().unwrap());
        assert!(!conn.host_in_maintenance("host-a").unwrap());
    }

    /// Cancelling the question about VMs that can't move leaves high availability as it was.
    #[test]
    fn cancelling_leaves_high_availability_as_it_was() {
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        let (ask, _) = answering(None);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(conn.ha_log.lock().unwrap().is_empty() && *conn.ha_on.lock().unwrap());
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| asked_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let (ask, _) = answering(None);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_pool(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(conn.ha_log.lock().unwrap().is_empty() && *conn.ha_on.lock().unwrap());
    }

    /// A failure that puts everything back turns it on again; one that leaves a server out of
    /// action leaves it off and says so; so does turning it on failing.
    #[test]
    fn high_availability_stays_off_when_it_cant_be_turned_on() {
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        conn.fail_install.lock().unwrap().push("host-a".into());
        let r = UpdateRun::new(Arc::new(Trace::default()));
        run_host(&conn, &host_plan(&conn, "host-a"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert_eq!(*conn.ha_log.lock().unwrap(), vec!["off".to_string(), "on sr-nfs 1".to_string()], "everything was put back: on again");
        // (the other server is out of action when it ends)
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let said = run_host(&conn, &host_plan(&conn, "host-a"), &r, &|h, back| {
            if h == "host-a" && back {
                conn.enter_maintenance("host-b", true).unwrap();
            }
        })
        .unwrap();
        assert!(said.contains("High availability is still OFF") && said.contains("demo-host-02"), "{}", said);
        assert!(!*conn.ha_on.lock().unwrap());
        assert!(r.left().iter().any(|l| l.contains("high availability is OFF")), "{:?}", r.left());
        // (turning it on fails)
        let conn = crate::conn::DemoConnection::new();
        with_ha(&conn);
        *conn.fail_ha_enable.lock().unwrap() = true;
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let said = run_host(&conn, &host_plan(&conn, "host-a"), &r, &|_, _| {}).unwrap();
        assert!(said.contains("High availability is still OFF") && said.contains("turning it on failed"), "{}", said);
        assert!(r.left().iter().any(|l| l.contains("1 server failure")), "{:?}", r.left());
    }

    /// What the question before an update says: only the lines that apply.
    #[test]
    fn the_confirmation_says_what_will_happen() {
        let l = confirm_host("tico", 3, false, false);
        assert_eq!(l.len(), 3, "{:?}", l);
        assert!(l[0].starts_with("3 updates are installed.") && l[1].contains("maintenance mode") && l[2].contains("restarts"), "{:?}", l);
        let l = confirm_host("tico", 1, true, true);
        assert!(l[0].starts_with("1 update is installed, the beta ones included") && l.iter().any(|x| x.contains("High availability is turned off")), "{:?}", l);
        assert!(confirm_host("tico", 0, false, false)[0].contains("only restarts"));
        let conn = crate::conn::DemoConnection::new();
        let mut plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| host_plan(&conn, h)).collect(), skipped: vec!["pico".into()], eject: true, isos: vec![IsoVm { vm: "v".into(), name: "n".into(), iso: "i".into() }] };
        let l = confirm_pool(&plan, false);
        assert!(l[0].contains("demo-host-01 (coordinator), demo-host-02") && l[1].starts_with("10 updates are installed in all."), "{:?}", l);
        assert!(l.iter().any(|x| x.contains("ejected first, and aren't mounted again")) && l.iter().any(|x| x.contains("Not touched, nothing waiting: pico")));
        assert!(!l.iter().any(|x| x.contains("High availability")) && !l.iter().any(|x| x.contains("beta")));
        plan.eject = false;
        plan.hosts[0].beta = true;
        let l = confirm_pool(&plan, true);
        assert!(!l.iter().any(|x| x.contains("ejected")) && l.iter().any(|x| x.contains("the beta ones included")) && l.iter().any(|x| x.contains("High availability is turned off")), "{:?}", l);
    }

    #[test]
    fn the_scheduled_confirmation_has_the_time_and_what_it_needs() {
        let conn = crate::conn::DemoConnection::new();
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| host_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let l = confirm_scheduled(&plan, true, "Tomorrow, 30 Dec, 03:00", true);
        assert!(l[0].contains("Tomorrow, 30 Dec, 03:00") && l[0].contains("doesn't ask again"), "{:?}", l);
        assert!(l[1].contains("must be open") && l[1].contains("kept awake"), "{:?}", l);
        assert!(l.iter().any(|x| x.contains("read again")) && l.iter().any(|x| x.contains("asks you before any server is touched")), "{:?}", l);
        // then what Update the pool says
        assert!(l.iter().any(|x| x.contains("demo-host-01 (coordinator)")) && l.iter().any(|x| x.contains("High availability is turned off")), "{:?}", l);
        assert!(confirm_scheduled(&plan, false, "x", false)[1].contains("on a computer that's awake"));
    }

    /// A VM flagged not to migrate is only ever shut down, even when its disks are on its server's
    /// own storage too: it isn't offered the move, and asking for it anyway moves nothing.
    #[test]
    fn a_vm_flagged_not_to_migrate_is_never_moved() {
        let conn = crate::conn::DemoConnection::new();
        conn.stuck_extra.lock().unwrap().push(("vm-mail".into(), "VM_MIGRATE_BLOCKED".into()));
        let (ask, calls) = answering(Some(Choice::Carry));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let why = run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(!calls.lock().unwrap()[0][0].carryable && calls.lock().unwrap()[0][0].why.contains("do-not-migrate"));
        assert!(why.contains("can't be moved with its disks"), "{}", why);
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
        assert!(!step_names(&r).iter().any(|s| s.contains("moving Mail Relay")), "{:?}", step_names(&r));
        // (shutting it down works)
        let (ask, _) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| {}).unwrap();
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
    }

    /// A VM tied to its server (affinity) is asked about and only offered the shut down, even with
    /// its disks on that server's own storage; it starts again on its own server.
    #[test]
    fn a_vm_tied_to_its_server_is_only_shut_down() {
        let conn = crate::conn::DemoConnection::new();
        conn.stuck_extra.lock().unwrap().extend([("vm-mail".to_string(), "VM_AFFINITY_HOST".to_string()), ("vm-web".to_string(), "VM_AFFINITY_HOST".to_string())]);
        let (ask, calls) = answering(Some(Choice::Carry));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let why = run_host(&conn, &asked_plan(&conn, "host-b"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("can't be moved with its disks"), "{}", why);
        {
            let c = calls.lock().unwrap();
            assert!(c[0][0].why.contains("tied to this server") && !c[0][0].carryable);
        }
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
        // (on its own server, with only the shut down answered: halted, then started on it again)
        let (ask, calls) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_host(&conn, &asked_plan(&conn, "host-a"), &r, &|_, _| {}).unwrap();
        assert_eq!(calls.lock().unwrap()[0].iter().map(|v| v.vm.as_str()).collect::<Vec<_>>(), vec!["vm-web"]);
        assert_eq!(vm_state(&conn, "vm-web"), (PowerState::Running, Some("host-a".to_string())));
    }

    /// For the whole pool, one question up front, before any server is touched; cancelled, none is.
    #[test]
    fn a_pool_asks_once_up_front_and_cancelling_touches_no_server() {
        let conn = crate::conn::DemoConnection::new();
        conn.stuck_extra.lock().unwrap().push(("vm-web".into(), "VM_MIGRATE_BLOCKED".into()));
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| asked_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let (ask, calls) = answering(None);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        let why = run_pool(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("you cancelled") && why.contains("no server was touched"), "{}", why);
        assert_eq!(calls.lock().unwrap().len(), 1);
        assert_eq!(calls.lock().unwrap()[0].iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), vec!["Web Server", "Mail Relay"]);
        assert!(!conn.host_in_maintenance("host-a").unwrap() && !conn.host_in_maintenance("host-b").unwrap());
        assert!(!conn.host_packages("host-a").unwrap().is_empty());
        // answered: both go through, each VM as chosen
        let (ask, calls) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        run_pool(&conn, &plan, &r, &|_, _| {}).unwrap();
        assert_eq!(calls.lock().unwrap().len(), 1, "asked once, not again for each server");
        assert!(conn.host_packages("host-a").unwrap().is_empty() && conn.host_packages("host-b").unwrap().is_empty());
        assert_eq!(vm_state(&conn, "vm-mail"), (PowerState::Running, Some("host-b".to_string())));
    }

    /// One that turns up stuck only later in the run halts it there and asks then.
    #[test]
    fn a_vm_that_gets_stuck_later_is_asked_when_its_server_comes_up() {
        let conn = crate::conn::DemoConnection::new();
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| asked_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let (ask, calls) = answering(Some(Choice::ShutDown));
        let r = UpdateRun::new(Arc::new(Trace::default()));
        r.set_asker(ask);
        // (once the first server is done, the Test Desktop is started on the second, set not to move)
        run_pool(&conn, &plan, &r, &|h, back| {
            if h == "host-a" && back {
                conn.start_vm_on("vm-desk", "host-b").unwrap();
                conn.stuck_extra.lock().unwrap().push(("vm-desk".into(), "VM_MIGRATE_BLOCKED".into()));
            }
        })
        .unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 2, "asked at the start (Mail Relay), then again for the one that came up later");
        assert_eq!(calls[0].iter().map(|v| v.vm.as_str()).collect::<Vec<_>>(), vec!["vm-mail"]);
        assert_eq!(calls[1].iter().map(|v| v.vm.as_str()).collect::<Vec<_>>(), vec!["vm-desk"]);
        assert_eq!(vm_state(&conn, "vm-desk"), (PowerState::Running, Some("host-b".to_string())));
    }

    /// An install that fails puts the server back out of maintenance mode with its VMs.
    #[test]
    fn a_failed_install_puts_the_server_back() {
        let conn = crate::conn::DemoConnection::new();
        conn.fail_install.lock().unwrap().push("host-a".into());
        let before = conn.fetch(0).unwrap();
        let on_a: Vec<String> = before.vms.iter().filter(|v| v.host.as_deref() == Some("host-a") && v.power == PowerState::Running).map(|v| v.rref.clone()).collect();
        let plan = host_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("update plugin failed"), "{}", why);
        assert!(!conn.host_in_maintenance("host-a").unwrap() && conn.host_enabled("host-a").unwrap());
        let after = conn.fetch(0).unwrap();
        for vm in &on_a {
            assert_eq!(after.vm(vm).and_then(|v| v.host.clone()), Some("host-a".to_string()));
        }
        assert!(!conn.host_packages("host-a").unwrap().is_empty());
        assert!(r.steps().iter().any(|s| s.0.contains("leaving maintenance mode again") && s.1 == StepState::Done), "{:?}", step_names(&r));
    }

    fn beta_plan(conn: &crate::conn::DemoConnection, host: &str) -> HostPlan {
        HostPlan { beta: true, ..host_plan(conn, host) }
    }

    /// With beta on, the install goes through SSH (not the plugin) and everything around it is
    /// the same: maintenance mode, restart, back.
    #[test]
    fn a_beta_update_installs_over_ssh_and_the_rest_is_the_same() {
        let conn = crate::conn::DemoConnection::new();
        let plan = beta_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let told = Mutex::new(vec![]);
        let said = run_host(&conn, &plan, &r, &|h, back| told.lock().unwrap().push((h.to_string(), back))).unwrap();
        assert!(said.starts_with("Installed 5 updates on "), "{}", said);
        assert_eq!(*conn.beta_installed.lock().unwrap(), vec!["host-a".to_string()]);
        assert_eq!(told.lock().unwrap().len(), 2);
        assert!(!conn.host_in_maintenance("host-a").unwrap());
        assert!(r.steps().iter().all(|s| s.1 == StepState::Done), "{:?}", r.steps());
        // (without beta, the plugin does it)
        let conn = crate::conn::DemoConnection::new();
        run_host(&conn, &host_plan(&conn, "host-a"), &UpdateRun::new(Arc::new(Trace::default())), &|_, _| {}).unwrap();
        assert!(conn.beta_installed.lock().unwrap().is_empty());
    }

    /// SSH that doesn't work is said before the server goes into maintenance mode.
    #[test]
    fn a_beta_update_switches_ssh_on_where_its_off_and_off_again() {
        let conn = crate::conn::DemoConnection::new();
        conn.set_demo_ssh("host-a", Some(false));
        let plan = beta_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        run_host(&conn, &plan, &r, &|_, _| {}).unwrap();
        assert_eq!(*conn.beta_installed.lock().unwrap(), vec!["host-a".to_string()]);
        // (once to check it, once to install: off in between, and off before it restarts)
        let log = conn.ssh_log();
        assert_eq!(log.iter().map(|l| l.split(' ').nth(1).unwrap()).collect::<Vec<_>>(), ["on", "off", "on", "off"], "{:?}", log);
        assert_eq!(conn.ssh_enabled("host-a"), Some(false));
        assert!(r.left().is_empty(), "{:?}", r.left());
    }

    #[test]
    fn ssh_that_wont_switch_off_is_said_among_what_is_left() {
        let conn = crate::conn::DemoConnection::new();
        conn.set_demo_ssh("host-a", Some(false));
        conn.ssh_refuse("host-a", "off");
        let plan = beta_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        run_host(&conn, &plan, &r, &|_, _| {}).unwrap();
        assert!(r.left().iter().any(|l| l.starts_with("SSH is still switched on on demo-host-01")), "{:?}", r.left());
    }

    #[test]
    fn ssh_that_cant_be_switched_leaves_todays_message() {
        let conn = crate::conn::DemoConnection::new();
        conn.set_demo_ssh("host-a", None);
        conn.fail_ssh.lock().unwrap().push("host-a".into());
        let plan = beta_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &plan, &r, &|_, _| {}).unwrap_err();
        assert!(why.contains("beta updates need SSH as root"), "{}", why);
        assert!(conn.ssh_log().is_empty());
    }

    #[test]
    fn beta_without_working_ssh_stops_before_anything_changes() {
        let conn = crate::conn::DemoConnection::new();
        conn.fail_ssh.lock().unwrap().push("host-a".into());
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &beta_plan(&conn, "host-a"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("need SSH as root") && why.contains("SSH is turned off"), "{}", why);
        assert!(!conn.host_in_maintenance("host-a").unwrap() && conn.host_enabled("host-a").unwrap());
        assert!(!step_names(&r).iter().any(|s| s.contains("entering maintenance mode")), "{:?}", step_names(&r));
        assert!(conn.beta_installed.lock().unwrap().is_empty());
        // (the whole pool: no server is touched, the working one too)
        let conn = crate::conn::DemoConnection::new();
        conn.fail_ssh.lock().unwrap().push("host-b".into());
        let plan = XcpPoolPlan { hosts: ["host-a", "host-b"].iter().map(|h| beta_plan(&conn, h)).collect(), skipped: vec![], eject: false, isos: vec![] };
        let why = run_pool(&conn, &plan, &UpdateRun::new(Arc::new(Trace::default())), &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.starts_with("nothing was changed") && why.contains("demo-host-02"), "{}", why);
        assert!(!conn.host_in_maintenance("host-a").unwrap() && conn.beta_installed.lock().unwrap().is_empty());
    }

    /// A connection that drops during the install isn't taken for a finished one: nothing is
    /// restarted or put back (yum may still be running), and it says what's left to do.
    #[test]
    fn a_lost_connection_is_not_a_finished_install() {
        let conn = crate::conn::DemoConnection::new();
        conn.lose_ssh.lock().unwrap().push("host-a".into());
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &beta_plan(&conn, "host-a"), &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("may still be installing"), "{}", why);
        assert!(conn.host_in_maintenance("host-a").unwrap(), "left in maintenance mode");
        assert!(r.left().iter().any(|l| l.contains("once yum is done")), "{:?}", r.left());
        assert!(!step_names(&r).iter().any(|s| s.contains("leaving maintenance mode")), "{:?}", step_names(&r));
        // (a yum that ends with an error is a failure like any: the server is put back)
        let conn = crate::conn::DemoConnection::new();
        conn.fail_install.lock().unwrap().push("host-a".into());
        let why = run_host(&conn, &beta_plan(&conn, "host-a"), &UpdateRun::new(Arc::new(Trace::default())), &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("yum failed"), "{}", why);
        assert!(!conn.host_in_maintenance("host-a").unwrap());
    }

    /// The plan carries the tick to every server; the list's beta packages are marked.
    #[test]
    fn the_plan_follows_the_beta_tick() {
        let mut v = PoolView { xcp: true, hosts: vec![("host-a".into(), "tico".into(), true, false)], ..Default::default() };
        let pk = |beta: bool| PackageUpdate { name: "xapi-core".into(), beta, ..Default::default() };
        v.xcp_found = Some(vec![HostPackages { host: "host-a".into(), result: Ok(vec![pk(true)]), warn: None }]);
        assert!(v.xcp_pool_plan(false).unwrap().hosts.iter().all(|h| !h.beta));
        v.beta = true;
        assert!(v.xcp_pool_plan(false).unwrap().hosts.iter().all(|h| h.beta));
        use crate::conn::Connection;
        let conn = crate::conn::DemoConnection::new();
        assert!(conn.beta_packages("host-a").unwrap().iter().all(|p| p.beta));
    }

    /// A server already in maintenance mode isn't touched (entering it again would lose the VMs recorded).
    #[test]
    fn a_server_already_in_maintenance_is_left_alone() {
        let conn = crate::conn::DemoConnection::new();
        conn.enter_maintenance("host-a", false).unwrap();
        let plan = host_plan(&conn, "host-a");
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_host(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("already in maintenance mode"), "{}", why);
        assert!(conn.host_in_maintenance("host-a").unwrap());
        assert!(!conn.host_packages("host-a").unwrap().is_empty());
    }

    /// The coordinator comes first: while it has updates waiting, or must still restart for ones
    /// installed, no other server can be updated; once it's done they can.
    #[test]
    fn the_coordinator_is_updated_first() {
        let pk = |n: &str| PackageUpdate { name: n.into(), ..Default::default() };
        let found = |m: usize, b: usize| vec![HostPackages { host: "host-a".into(), result: Ok((0..m).map(|i| pk(&format!("p{}", i))).collect()), warn: None }, HostPackages { host: "host-b".into(), result: Ok((0..b).map(|i| pk(&format!("q{}", i))).collect()), warn: None }];
        let view = |found: Vec<HostPackages>, master_restart: bool| {
            let mut v = PoolView { hosts: vec![("host-a".into(), "tico".into(), true, master_restart), ("host-b".into(), "pico".into(), true, false)], xcp_found: Some(found), ..PoolView::default() };
            v.xcp = true;
            v
        };
        // the coordinator has updates: the other is held, the coordinator isn't
        let v = view(found(2, 3), false);
        assert!(v.master_first("host-b").unwrap().contains("tico is the pool's coordinator and has updates waiting"));
        assert_eq!(v.master_first("host-a"), None);
        // it has none but must restart for updates installed before
        let v = view(found(0, 3), true);
        assert!(v.master_first("host-b").unwrap().contains("has to restart first"));
        // it's done: the others can go
        assert_eq!(view(found(0, 3), false).master_first("host-b"), None);
        // never on a guess: not read yet, couldn't be read, or off: the others wait
        let mut v = view(found(2, 3), false);
        v.xcp_found = None;
        assert!(v.master_first("host-b").unwrap().contains("haven't been read yet"));
        let mut v = view(found(0, 3), false);
        v.xcp_found.as_mut().unwrap()[0].result = Err("It isn't answering.".into());
        assert!(v.master_first("host-b").unwrap().contains("couldn't be read"));
        let mut v = view(found(0, 3), false);
        v.hosts[0].2 = false;
        assert!(v.master_first("host-b").unwrap().contains("is off"));
        // (and the coordinator's own button is never held by this)
        assert_eq!(v.master_first("host-a"), None);
    }

    /// Mounts an ISO from the demo's library in a VM's DVD drive.
    fn mount(conn: &crate::conn::DemoConnection, vm: &str) {
        conn.edit_vm(vm, &VmChange::Dvd { vbd: format!("{}-vbd-3", vm), iso: Some("sr-iso-vdi-2".into()) }).unwrap();
    }

    fn pool_plan(conn: &crate::conn::DemoConnection, eject: bool, isos: &[&str]) -> XcpPoolPlan {
        let hosts = ["host-a", "host-b"].iter().map(|h| host_plan(conn, h)).collect();
        let d = conn.fetch(0).unwrap();
        let isos = isos.iter().map(|vm| IsoVm { vm: vm.to_string(), name: d.vm(vm).unwrap().name.clone(), iso: d.vm(vm).unwrap().disks.iter().find(|k| k.kind == "DVD drive").unwrap().name.clone() }).collect();
        XcpPoolPlan { hosts, skipped: vec![], eject, isos }
    }

    /// The whole pool: ISOs ejected first, the coordinator then the other server, each out of
    /// maintenance mode with its VMs back.
    #[test]
    fn a_rolling_update_goes_through_every_server_coordinator_first() {
        let conn = crate::conn::DemoConnection::new();
        // (Mail Relay's disks are on its server's own storage: moved to the shared storage)
        let vdi = conn.fetch(0).unwrap().vm("vm-mail").unwrap().disks.iter().find(|k| k.kind == "Disk").unwrap().vdi.clone();
        conn.move_vm(&MoveVm { vm: "vm-mail".into(), host: "host-b".into(), disks: vec![(vdi, "sr-nfs".into())], eject: None, running: true }).unwrap();
        mount(&conn, "vm-mail");
        let before = conn.fetch(0).unwrap();
        let running: Vec<(String, Option<String>)> = before.vms.iter().filter(|v| v.power == PowerState::Running).map(|v| (v.rref.clone(), v.host.clone())).collect();
        let plan = pool_plan(&conn, true, &["vm-mail"]);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let told = Mutex::new(vec![]);
        let said = run_pool(&conn, &plan, &r, &|h, back| told.lock().unwrap().push((h.to_string(), back))).unwrap();
        assert!(said.starts_with("Updated "), "{}", said);
        assert_eq!(*told.lock().unwrap(), vec![("host-a".to_string(), false), ("host-a".to_string(), true), ("host-b".to_string(), false), ("host-b".to_string(), true)]);
        let steps = step_names(&r);
        let at = |what: &str| steps.iter().position(|s| s.contains(what)).unwrap_or_else(|| panic!("no step '{}' in {:?}", what, steps));
        assert!(at("Ejecting the ISO") < at("Checking every VM can move") && at("Checking every VM can move") < at("entering maintenance mode"), "{:?}", steps);
        assert!(r.steps().iter().all(|s| s.1 == StepState::Done), "{:?}", r.steps());
        assert!(r.left().is_empty(), "{:?}", r.left());
        let after = conn.fetch(0).unwrap();
        assert!(after.vm("vm-mail").unwrap().disks.iter().filter(|k| k.kind == "DVD drive").all(|k| k.vdi.is_empty()), "the ISO is still in");
        for (vm, host) in &running {
            assert_eq!(after.vm(vm).map(|v| v.host.clone()), Some(host.clone()), "{} isn't where it was", vm);
        }
        for h in ["host-a", "host-b"] {
            assert!(!conn.host_in_maintenance(h).unwrap() && conn.host_enabled(h).unwrap() && conn.host_packages(h).unwrap().is_empty(), "{}", h);
        }
    }

    /// With the ISOs left in, a VM that can't move is named with its ISO, and nothing is touched.
    #[test]
    fn a_vm_with_an_iso_that_cant_move_says_so_and_nothing_is_touched() {
        let conn = crate::conn::DemoConnection::new();
        mount(&conn, "vm-mail");
        let plan = pool_plan(&conn, false, &["vm-mail"]);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_pool(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.starts_with("no server was touched, nothing shut down: Mail Relay on "), "{}", why);
        assert!(why.contains("it has the ISO") && why.contains("Eject ISOs first"), "{}", why);
        for h in ["host-a", "host-b"] {
            assert!(!conn.host_in_maintenance(h).unwrap(), "{}", h);
        }
        // (nothing ejected)
        assert!(!conn.fetch(0).unwrap().vm("vm-mail").unwrap().disks.iter().filter(|k| k.kind == "DVD drive").all(|k| k.vdi.is_empty()));
    }

    /// An ISO that can't be ejected stops it before any server is touched, naming the VM.
    #[test]
    fn an_iso_that_wont_eject_stops_it_before_any_server() {
        let conn = crate::conn::DemoConnection::new();
        mount(&conn, "vm-mail");
        conn.fail_eject.lock().unwrap().push("vm-mail".into());
        let plan = pool_plan(&conn, true, &["vm-mail"]);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_pool(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.starts_with("no server was touched: Mail Relay's ISO ("), "{}", why);
        assert!(!step_names(&r).iter().any(|s| s.contains("maintenance")));
        assert!(!conn.host_in_maintenance("host-a").unwrap() && !conn.host_in_maintenance("host-b").unwrap());
    }

    /// The first failure stops it: the servers after it aren't touched, and it says which are which.
    #[test]
    fn a_failure_stops_the_pool_and_leaves_the_rest_alone() {
        let conn = crate::conn::DemoConnection::new();
        conn.fail_install.lock().unwrap().push("host-a".into());
        // (nothing blocks: Mail Relay is made movable)
        let vdi = conn.fetch(0).unwrap().vm("vm-mail").unwrap().disks.iter().find(|k| k.kind == "Disk").unwrap().vdi.clone();
        conn.move_vm(&MoveVm { vm: "vm-mail".into(), host: "host-b".into(), disks: vec![(vdi, "sr-nfs".into())], eject: None, running: true }).unwrap();
        let plan = pool_plan(&conn, false, &[]);
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let why = run_pool(&conn, &plan, &r, &|_, _| panic!("it must not restart")).unwrap_err();
        assert!(why.contains("update plugin failed") && why.contains("No server is done") && why.contains("Stopped at: demo-host-01") && why.contains("Not touched: demo-host-02"), "{}", why);
        assert!(!conn.host_in_maintenance("host-b").unwrap() && !conn.host_packages("host-b").unwrap().is_empty());
        assert!(r.left().iter().any(|l| l.contains("demo-host-02")), "{:?}", r.left());
    }

    /// A server with nothing waiting but a restart owed only restarts (nothing is installed).
    #[test]
    fn a_server_owing_a_restart_only_restarts() {
        let conn = crate::conn::DemoConnection::new();
        let mut plan = host_plan(&conn, "host-a");
        plan.updates = 0;
        let r = UpdateRun::new(Arc::new(Trace::default()));
        let said = run_host(&conn, &plan, &r, &|_, _| {}).unwrap();
        assert!(said.starts_with("Restarted "), "{}", said);
        assert!(!step_names(&r).iter().any(|s| s.contains("installing")), "{:?}", step_names(&r));
        // (its packages are still waiting: none were installed)
        assert!(!conn.host_packages("host-a").unwrap().is_empty());
    }

    /// What a rolling update may start with: every server on and read, none in maintenance mode,
    /// something waiting; servers with nothing waiting are left out.
    #[test]
    fn the_pool_update_starts_only_when_every_server_is_known() {
        let pk = |n: &str| PackageUpdate { name: n.into(), ..Default::default() };
        let found = |a: usize, b: usize| vec![HostPackages { host: "host-a".into(), result: Ok((0..a).map(|i| pk(&format!("p{}", i))).collect()), warn: None }, HostPackages { host: "host-b".into(), result: Ok((0..b).map(|i| pk(&format!("q{}", i))).collect()), warn: None }];
        let view = |f: Option<Vec<HostPackages>>| PoolView { xcp: true, hosts: vec![("host-a".into(), "tico".into(), true, false), ("host-b".into(), "pico".into(), true, false)], xcp_found: f, ..PoolView::default() };
        // both waiting: both, coordinator first
        let p = view(Some(found(2, 3))).xcp_pool_plan(true).unwrap();
        assert_eq!((p.hosts.iter().map(|h| (h.name.as_str(), h.updates)).collect::<Vec<_>>(), p.skipped.len(), p.eject), (vec![("tico", 2), ("pico", 3)], 0, true));
        // one with nothing waiting is left out
        let p = view(Some(found(0, 3))).xcp_pool_plan(false).unwrap();
        assert_eq!((p.hosts.len(), p.skipped.clone()), (1, vec!["tico".to_string()]));
        // nothing waiting but a restart owed: it's in, with no updates
        let mut v = view(Some(found(0, 0)));
        v.hosts[1].3 = true;
        let p = v.xcp_pool_plan(false).unwrap();
        assert_eq!(p.hosts.iter().map(|h| (h.name.as_str(), h.updates)).collect::<Vec<_>>(), vec![("pico", 0)]);
        // nothing at all
        assert!(view(Some(found(0, 0))).xcp_pool_plan(false).unwrap_err().contains("Nothing is waiting"));
        // not read, one couldn't be read, one off, one in maintenance mode
        assert!(view(None).xcp_pool_plan(false).unwrap_err().contains("haven't been read"));
        let mut f = found(1, 1);
        f[1].result = Err("It isn't answering.".into());
        assert!(view(Some(f)).xcp_pool_plan(false).unwrap_err().contains("pico's updates couldn't be read"));
        let mut v = view(Some(found(1, 1)));
        v.hosts[1].2 = false;
        assert!(v.xcp_pool_plan(false).unwrap_err().contains("pico is off"));
        let mut v = view(Some(found(1, 1)));
        v.in_maintenance = vec!["host-b".into()];
        assert!(v.xcp_pool_plan(false).unwrap_err().contains("pico is in maintenance mode"));
    }
}
