//! A conversion, as it runs: each VM in turn made on the pool, its disks copied into it through
//! this computer (read from their file, sent to /import_raw_vdi), started. A VM whose conversion
//! fails is taken off the pool again, so nothing half made is left there.

use super::*;
use crate::conn::{ApiError, Connection, Progress, Said, Transfer, CANCELLED};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct NetPlan {
    /// The network's name, as the VMs' cards have it.
    pub source: String,
    /// The pool's network it becomes.
    pub to: String,
}

/// A VM to convert: its name on the pool and its template.
#[derive(Clone, Debug)]
pub struct VmPlan {
    pub vm: SourceVm,
    pub name: String,
    pub template: String,
}

/// What the Convert dialog chose.
#[derive(Clone)]
pub struct Plan {
    /// The server the VMs start on (their home), when chosen; the server that takes their disks
    /// (whose own storage `sr` is), else the coordinator.
    pub host: Option<String>,
    pub address: Option<String>,
    pub sr: String,
    pub nets: Vec<NetPlan>,
    pub keep_macs: bool,
    pub start: bool,
    pub vms: Vec<VmPlan>,
    /// What references are called, for the details.
    pub names: std::collections::HashMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Todo,
    Now,
    Done,
    Failed,
}

/// How a VM's conversion goes, for the Conversions tab.
#[derive(Clone, Debug)]
pub struct JobState {
    /// Its steps, in words, and where each is.
    pub steps: Vec<(String, Mark)>,
    /// What it does now, in words ("Copying disk 1 of 2").
    pub doing: String,
    /// The disk being copied: bytes done of how many.
    pub sent: u64,
    pub total: u64,
    pub started: Option<Instant>,
    pub ended: Option<Instant>,
    /// How it ended: the VM made (and whether it started), or why not.
    pub outcome: Option<Result<String, String>>,
    /// Things worth saying though it worked.
    pub notes: Vec<String>,
}

/// One VM's conversion.
pub struct Job {
    pub id: u64,
    pub name: String,
    pub to: String,
    pub state: Mutex<JobState>,
    pub cancel: AtomicBool,
    /// The copy under way, to stop it.
    pub transfer: Mutex<Option<Arc<Transfer>>>,
    /// Its line under Activities (the app's log), and what it reports its calls to.
    pub log: usize,
    pub progress: Arc<Progress>,
    /// Recent (when, bytes done): its speed.
    pub samples: Mutex<VecDeque<(Instant, u64)>>,
}

impl Job {
    pub fn new(id: u64, plan: &Plan, vm: &VmPlan, to: &str, log: usize, progress: Arc<Progress>) -> Job {
        let mut steps = vec![];
        steps.push(("VM made".into(), Mark::Todo));
        let n = vm.vm.disks.len();
        for i in 0..n {
            steps.push((if n == 1 { "Disk".into() } else { format!("Disk {}", i + 1) }, Mark::Todo));
        }
        if plan.start {
            steps.push(("Start".into(), Mark::Todo));
        }
        Job {
            id,
            name: vm.name.clone(),
            to: to.into(),
            state: Mutex::new(JobState { steps, doing: "Waiting its turn".into(), sent: 0, total: 0, started: None, ended: None, outcome: None, notes: vec![] }),
            cancel: AtomicBool::new(false),
            transfer: Mutex::new(None),
            log,
            progress,
            samples: Mutex::new(VecDeque::new()),
        }
    }

    /// Its state now (the bytes sent read from the copy under way).
    pub fn snapshot(&self) -> JobState {
        let mut s = self.state.lock().unwrap().clone();
        if let Some(t) = self.transfer.lock().unwrap().as_ref() {
            s.sent = t.sent.load(Ordering::Relaxed);
            let total = t.total.load(Ordering::Relaxed);
            if total > 0 {
                s.total = total;
            }
        }
        s
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(t) = self.transfer.lock().unwrap().as_ref() {
            t.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn set(&self, f: impl FnOnce(&mut JobState)) {
        f(&mut self.state.lock().unwrap());
    }

    fn mark(&self, i: usize, m: Mark) {
        self.set(|s| {
            if let Some(st) = s.steps.get_mut(i) {
                st.1 = m;
            }
        });
    }

    /// Bytes a second, over the last few seconds.
    pub fn rate(&self) -> Option<f64> {
        let s = self.samples.lock().unwrap();
        let (a, b) = (s.front()?, s.back()?);
        let dt = b.0.duration_since(a.0).as_secs_f64();
        (dt >= 2.0 && b.1 > a.1).then(|| (b.1 - a.1) as f64 / dt)
    }

    /// Notes how far the copy is (the window does, as it draws).
    pub fn sample(&self) {
        let st = self.snapshot();
        if st.total == 0 || st.outcome.is_some() {
            return;
        }
        let mut s = self.samples.lock().unwrap();
        let now = Instant::now();
        if s.back().map_or(true, |b| now.duration_since(b.0) >= Duration::from_millis(500)) {
            s.push_back((now, st.sent));
        }
        while s.len() > 2 && now.duration_since(s.front().unwrap().0) > Duration::from_secs(8) {
            s.pop_front();
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

fn api(e: ApiError) -> String {
    if e.code == CANCELLED {
        "Stopped.".into()
    } else {
        e.message()
    }
}

/// How a converted VM's description begins, by the name it had (and how the page knows one that
/// was brought over already).
pub fn converted_from(name: &str) -> String {
    format!("Converted from '{}' on {}", name, FROM)
}

/// The date for a converted VM's description.
fn today() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    crate::model::fmt_date(now)
}

/// Runs the plan's jobs in order (`jobs` as made for its VMs); `done` is told as each ends.
pub fn run(conn: Arc<dyn Connection>, plan: Plan, jobs: Vec<Arc<Job>>, done: &dyn Fn(&Job)) {
    for (job, vp) in jobs.iter().zip(&plan.vms) {
        crate::conn::watch(&job.progress);
        job.set(|s| s.started = Some(Instant::now()));
        let r = if job.cancelled() { Err("Stopped before it began.".into()) } else { one(&*conn, &plan, job, vp) };
        job.set(|s| {
            s.ended = Some(Instant::now());
            s.doing = match &r {
                Ok(_) => "Done".into(),
                Err(_) if job.cancelled() => "Stopped".into(),
                Err(_) => "Failed".into(),
            };
            for st in s.steps.iter_mut().filter(|st| st.1 == Mark::Now) {
                st.1 = if r.is_ok() { Mark::Done } else { Mark::Failed };
            }
            s.outcome = Some(r);
        });
        done(job);
    }
}

/// One VM's conversion; the VM made on the pool.
fn one(conn: &dyn Connection, plan: &Plan, job: &Job, vp: &VmPlan) -> Result<String, String> {
    let vm = &vp.vm;
    let tr = job.progress.trace.clone();
    let mut step = 0usize;
    // 1. made on the pool
    job.mark(step, Mark::Now);
    job.set(|s| s.doing = "Making the VM on the pool".into());
    let target = Target {
        name: vp.name.clone(),
        description: format!("{} ({}), {}, by xcp-manager", converted_from(&vm.name), FROM, today()),
        template: vp.template.clone(),
        vcpus: vm.cpus.max(1),
        cores: if vm.cores > 0 && vm.cpus % vm.cores == 0 { vm.cores } else { 1 },
        memory: vm.memory.max(256 << 20) as i64,
        uefi: vm.uefi,
        secure_boot: vm.secure_boot,
        vtpm: vm.vtpm,
        host: plan.host.clone(),
        sr: plan.sr.clone(),
        disks: vm.disks.iter().enumerate().map(|(i, d)| (if vm.disks.len() == 1 { format!("{} disk", vp.name) } else { format!("{} disk {}", vp.name, i + 1) }, d.size.div_ceil(512) * 512)).collect(),
        nics: vm.nics.iter().filter_map(|n| plan.nets.iter().find(|x| x.source == n.network).map(|x| (x.to.clone(), if plan.keep_macs { n.mac.clone() } else { String::new() }))).collect(),
        names: plan.names.clone(),
    };
    let made = conn.convert_make(&target, &tr).map_err(|e| format!("The VM couldn't be made: {}", api(e)))?;
    job.mark(step, Mark::Done);
    step += 1;
    // 2. its disks; a failure takes the VM away again
    let copied = (|| -> Result<(), String> {
        for (i, (d, vdi)) in vm.disks.iter().zip(&made.vdis).enumerate() {
            if job.cancelled() {
                return Err("Stopped.".into());
            }
            job.mark(step + i, Mark::Now);
            let n = vm.disks.len();
            job.set(|s| {
                s.doing = if n == 1 { "Copying its disk".into() } else { format!("Copying disk {} of {}", i + 1, n) };
                s.sent = 0;
                s.total = d.size;
            });
            job.samples.lock().unwrap().clear();
            copy_disk(conn, plan, job, d, vdi)?;
            job.mark(step + i, Mark::Done);
        }
        Ok(())
    })();
    if let Err(e) = copied {
        tr.push(Said::Note, "Taking the half-made VM away again:");
        match conn.delete_vm(&made.vm, true) {
            Ok(_) => job.set(|s| s.notes.push("Nothing was left on the pool.".into())),
            Err(x) => job.set(|s| s.notes.push(format!("The half-made VM '{}' couldn't be deleted ({}): delete it yourself.", vp.name, api(x)))),
        }
        return Err(e);
    }
    step += vm.disks.len();
    job.set(|s| {
        s.total = 0;
        s.sent = 0;
    });
    // 3. started
    if plan.start {
        job.mark(step, Mark::Now);
        job.set(|s| s.doing = "Starting it".into());
        let started = match &plan.host {
            Some(h) => conn.start_vm_on(&made.vm, h),
            None => conn.start_traced(&made.vm, &format!("\"{}\"", vp.name), &tr),
        };
        match started {
            Ok(()) => job.mark(step, Mark::Done),
            Err(e) => {
                job.mark(step, Mark::Failed);
                job.set(|s| s.notes.push(format!("It's made, but didn't start: {}", api(e))));
            }
        }
    }
    if vm.family == Family::Windows {
        job.set(|s| s.notes.push("Windows may ask to be activated again: to it, this is new hardware.".into()));
    }
    Ok(made.vm)
}

/// Copies one disk into its VDI.
fn copy_disk(conn: &dyn Connection, plan: &Plan, job: &Job, d: &SourceDisk, vdi: &str) -> Result<(), String> {
    let tr = job.progress.trace.clone();
    let t = Arc::new(Transfer::default());
    if job.cancelled() {
        t.cancel.store(true, Ordering::Relaxed);
    }
    *job.transfer.lock().unwrap() = Some(t.clone());
    let mut img = files::open_at(&d.at)?;
    job.set(|s| s.doing = format!("{} (looking at what's written)", s.doing));
    let map = img.map().map_err(|e| format!("{}: {}", d.label, e))?;
    let stream = disk::VhdStream::new(img, &map);
    let len = stream.len();
    let written = stream.carried();
    job.set(|s| {
        s.doing = s.doing.trim_end_matches(" (looking at what's written)").to_string();
        s.total = len;
    });
    tr.push(Said::Note, format!("{}: {} of {} written, sent as a VHD of {}", d.label, crate::model::fmt_bytes(written as i64), crate::model::fmt_bytes(d.size as i64), crate::model::fmt_bytes(len as i64)));
    let r = conn.convert_write(vdi, plan.address.as_deref(), Box::new(stream), len, &t);
    job.set(|s| s.sent = t.sent.load(Ordering::Relaxed));
    *job.transfer.lock().unwrap() = None;
    r.map_err(|e| if e.code == CANCELLED { "Stopped.".to_string() } else { format!("{}: {}", d.label, e.message()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn::DemoConnection;

    #[test]
    fn a_file_becomes_a_vm() {
        let conn: Arc<dyn Connection> = Arc::new(DemoConnection::new());
        let vm = demo::vms().into_iter().find(|v| v.name == "nextcloud").unwrap();
        let before = conn.fetch(1000).unwrap();
        let template = before.templates.first().unwrap().rref.clone();
        let nets = vec![NetPlan { source: "VM Network".into(), to: before.networks[0].rref.clone() }];
        let plan = Plan {
            host: None,
            address: None,
            sr: before.default_sr.clone().unwrap(),
            nets,
            keep_macs: true,
            start: true,
            vms: vec![VmPlan { vm: vm.clone(), name: "cloud".into(), template }],
            names: Default::default(),
        };
        let job = Arc::new(Job::new(1, &plan, &plan.vms[0], "x", 0, Progress::new()));
        run(conn.clone(), plan, vec![job.clone()], &|_| {});
        let st = job.snapshot();
        let made = st.outcome.unwrap().unwrap();
        assert!(st.steps.iter().all(|s| s.1 == Mark::Done), "{:?}", st.steps);
        let after = conn.fetch(1000).unwrap();
        let v = after.vm(&made).unwrap();
        assert_eq!(v.name, "cloud");
        assert!(v.description.starts_with(&converted_from(&vm.name)), "{}", v.description);
    }
}
