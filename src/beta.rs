//! XCP-ng's beta (test) updates. Vates puts updates in two test repositories, "testing" and
//! "candidates", before they are released. Every server has them turned off, so its updater
//! plugin never sees them: they are read and installed by running `yum` on the server over SSH,
//! with those two repositories turned on for that one command (the server's own files stay as
//! they are). Only these two are used.

use crate::model::PackageUpdate;

/// The two test repositories, as `yum --enablerepo` names them.
pub const REPOS: &str = "xcp-ng-testing,xcp-ng-candidates";

/// What ends the output of a command run by `wrap`: the command's exit code.
const MARK: &str = "SVM_EXIT=";

/// Wraps what `yum` is to do so that its end is known: its output (errors too) and, last, its
/// exit code. A connection that drops half way leaves no such line, so it can't be taken for an
/// end.
fn wrap(commands: &str) -> String {
    format!("PATH=$PATH:/usr/sbin:/sbin; ({}) 2>&1; echo \"{}$?\"", commands, MARK)
}

/// Reads what the test repositories offer: the metadata is fetched anew first. Exit code 100 is
/// yum's "updates are available".
pub fn check_command() -> String {
    wrap(&format!("yum clean metadata --enablerepo={r} >/dev/null && yum check-update -q --enablerepo={r}", r = REPOS))
}

/// Installs everything the normal and the test repositories have (the post's own commands, with
/// -y so it doesn't wait for an answer).
pub fn install_command() -> String {
    wrap(&format!("yum clean metadata --enablerepo={r} && yum update -y --enablerepo={r}", r = REPOS))
}

/// Asks who the login is: only root can install.
pub fn who_command() -> String {
    wrap("id -u")
}

/// The exit code a wrapped command ended with; none when the output stops short of it.
pub fn exit_code(out: &str) -> Option<i32> {
    out.lines().rev().find_map(|l| l.trim().strip_prefix(MARK)).and_then(|c| c.trim().parse().ok())
}

/// What a wrapped command printed before its exit code.
pub fn output(out: &str) -> String {
    out.lines().filter(|l| !l.trim().starts_with(MARK)).collect::<Vec<_>>().join("\n")
}

/// The last line of what it said that isn't empty, for a message.
pub fn last_line(out: &str) -> String {
    output(out).lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string()
}

/// The packages `yum check-update` lists ("name.arch  version-release  repository" lines) that
/// come from a test repository, marked as beta. Lines after "Obsoleting Packages" are left out.
pub fn parse_check(out: &str) -> Vec<PackageUpdate> {
    let mut found: Vec<PackageUpdate> = vec![];
    for line in output(out).lines() {
        if line.starts_with("Obsoleting") {
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [nameach, version, repo] = parts.as_slice() else { continue };
        if !repo.contains("testing") && !repo.contains("candidates") {
            continue;
        }
        let name = nameach.rsplit_once('.').map_or(*nameach, |x| x.0);
        // "4.17.5-14.xcpng8.3", maybe with an epoch ("2:1.0-1")
        let version = version.rsplit_once(':').map_or(*version, |x| x.1);
        let (v, r) = version.rsplit_once('-').unwrap_or((version, ""));
        found.push(PackageUpdate { name: name.into(), version: v.into(), release: r.into(), summary: format!("From the {} repository", repo.trim_start_matches("xcp-ng-")), beta: true, ..Default::default() });
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// A server's list with the beta packages in it: a beta one replaces the same package of the
/// plugin's list (it is the newer) or is added.
pub fn merge(mut normal: Vec<PackageUpdate>, beta: Vec<PackageUpdate>) -> Vec<PackageUpdate> {
    for b in beta {
        match normal.iter_mut().find(|n| n.name == b.name) {
            Some(n) => {
                let (size, url, license) = (n.size, n.url.clone(), n.license.clone());
                *n = PackageUpdate { size, url, license, ..b };
            }
            None => normal.push(b),
        }
    }
    normal.sort_by(|a, b| a.name.cmp(&b.name));
    normal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commands_are_the_posts_with_only_the_two_test_repositories() {
        let i = install_command();
        assert!(i.contains("yum clean metadata --enablerepo=xcp-ng-testing,xcp-ng-candidates"));
        assert!(i.contains("yum update -y --enablerepo=xcp-ng-testing,xcp-ng-candidates"));
        for bad in ["linstor", "xcp-ng-ci", "incoming", "lab"] {
            assert!(!i.contains(bad) && !check_command().contains(bad), "{}", bad);
        }
        // (nothing is written to the server's repository files)
        assert!(!i.contains("yum-config-manager") && !i.contains("sed ") && !i.contains(">>"));
    }

    #[test]
    fn a_cut_off_output_has_no_exit_code() {
        assert_eq!(exit_code("Complete!\nSVM_EXIT=0\n"), Some(0));
        assert_eq!(exit_code("Complete!\nSVM_EXIT=100\n"), Some(100));
        assert_eq!(exit_code("Downloading packages:\nxen-hypervisor-4.17.5-14.x86_64.rpm\n"), None);
        assert_eq!(last_line("Error: Transaction check error:\nSVM_EXIT=1\n"), "Error: Transaction check error:");
    }

    #[test]
    fn only_packages_from_the_test_repositories_are_beta() {
        let out = "\nxapi-core.x86_64   24.19.2-2.3.xcpng8.3   xcp-ng-testing\nkernel.x86_64   4.19.19-8.0.47.xcpng8.3   xcp-ng-updates\nxen-hypervisor.x86_64   2:4.17.5-15.xcpng8.3   xcp-ng-candidates\nObsoleting Packages\nold.x86_64  1-1  xcp-ng-testing\nSVM_EXIT=100\n";
        let p = parse_check(out);
        assert_eq!(p.iter().map(|x| (x.name.as_str(), x.version.as_str(), x.release.as_str(), x.beta)).collect::<Vec<_>>(), vec![("xapi-core", "24.19.2", "2.3.xcpng8.3", true), ("xen-hypervisor", "4.17.5", "15.xcpng8.3", true)]);
    }

    #[test]
    fn a_beta_package_replaces_the_normal_one() {
        let n = |name: &str, v: &str| PackageUpdate { name: name.into(), version: v.into(), size: 5, ..Default::default() };
        let beta = vec![PackageUpdate { beta: true, ..n("xapi-core", "9") }, PackageUpdate { beta: true, ..n("new", "1") }];
        let m = merge(vec![n("kernel", "1"), n("xapi-core", "8")], beta);
        assert_eq!(m.iter().map(|x| (x.name.as_str(), x.version.as_str(), x.beta)).collect::<Vec<_>>(), vec![("kernel", "1", false), ("new", "1", true), ("xapi-core", "9", true)]);
        assert_eq!(m[2].size, 5);
    }
}
