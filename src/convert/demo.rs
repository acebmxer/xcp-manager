//! The demo's pretend disk files, so the page, the Convert dialog and a conversion can be tried
//! (and pictured) without any.

use super::*;
use std::time::Duration;

const GB: u64 = 1 << 30;

fn hd(label: &str, size: u64, used: u64) -> SourceDisk {
    SourceDisk { label: label.into(), size, used, at: DiskAt::Demo { size, used } }
}

fn nic(network: &str, mac: &str) -> SourceNic {
    SourceNic { network: network.into(), mac: mac.into() }
}

#[allow(clippy::too_many_arguments)]
fn vm(file: &str, name: &str, os: &str, cpus: i64, cores: i64, mem_gb: u64, uefi: bool, secure: bool, vtpm: bool, disks: Vec<SourceDisk>, nics: Vec<SourceNic>) -> SourceVm {
    SourceVm {
        id: format!("/demo/{}", file),
        name: name.into(),
        os: os.into(),
        family: family_of(os),
        cpus,
        cores,
        memory: mem_gb * GB,
        uefi,
        secure_boot: secure,
        vtpm,
        disks,
        nics,
        blocked: None,
        note: None,
    }
}

/// The VMs its files hold.
pub fn vms() -> Vec<SourceVm> {
    let mut backup = vm("backup-old.vmx", "backup-old", "windows9Server64Guest Microsoft Windows Server 2016 (64-bit)", 2, 1, 6, false, false, false, vec![hd("backup-old.vmdk", 900 * GB, 410 * GB)], vec![nic("VM Network", "00:50:56:9a:00:15")]);
    backup.blocked = Some("It's encrypted: decrypt it in VMware first.".into());
    vec![
        vm("dc01.ova", "dc01", "windows2019srvNext_64Guest Microsoft Windows Server 2022 (64-bit)", 4, 2, 8, true, true, false, vec![hd("dc01-disk1.vmdk", 60 * GB, 41 * GB), hd("dc01-disk2.vmdk", 100 * GB, 20 * GB)], vec![nic("VM Network", "00:50:56:9a:01:02")]),
        vm("nextcloud.ova", "nextcloud", "ubuntu64Guest Ubuntu Linux (64-bit)", 2, 1, 4, false, false, false, vec![hd("nextcloud-disk1.vmdk", 100 * GB, 34 * GB)], vec![nic("VM Network", "00:50:56:9a:01:13"), nic("IoT", "00:50:56:9a:02:13")]),
        vm("win11-lab.vmx", "win11-lab", "windows11_64Guest Microsoft Windows 11 (64-bit)", 4, 4, 8, true, true, true, vec![hd("win11-lab.vmdk", 128 * GB, 40 * GB)], vec![nic("VM Network", "00:50:56:9a:01:14")]),
        backup,
        vm("grafana.ova", "grafana", "rhel9_64Guest Rocky Linux (64-bit)", 2, 1, 2, true, false, false, vec![hd("grafana-disk1.vmdk", 40 * GB, 9 * GB)], vec![nic("VM Network", "00:50:56:9a:01:16")]),
    ]
}

/// A pretend disk: written in its first `used` bytes, read at about 400 MB/s.
struct DemoDisk {
    size: u64,
    used: u64,
}

pub fn disk(size: u64, used: u64) -> Box<dyn disk::Disk> {
    // (a test's holds one block, not to take long)
    Box::new(DemoDisk { size, used: if cfg!(test) { disk::BLOCK } else { used.max(disk::BLOCK) } })
}

impl disk::Disk for DemoDisk {
    fn size(&self) -> u64 {
        self.size
    }
    fn map(&mut self) -> std::io::Result<Vec<bool>> {
        let n = self.size.div_ceil(disk::BLOCK) as usize;
        let used = self.used.div_ceil(disk::BLOCK) as usize;
        Ok((0..n).map(|i| i < used).collect())
    }
    fn read(&mut self, _off: u64, buf: &mut [u8]) -> std::io::Result<()> {
        buf.fill(0);
        if !cfg!(test) {
            std::thread::sleep(Duration::from_micros(buf.len() as u64 / 400));
        }
        Ok(())
    }
    fn kind(&self) -> String {
        "demo".into()
    }
}
