//! The Windows update: the release's .zip is read here (no zip library: the few things it holds
//! are plain files in one folder) and its files put in the program's folder, the running .exe
//! included. Every file is written beside its place first; only when all are written are they
//! renamed in, the old ones kept under another name until the last is in, so a failure puts
//! everything back as it was.

use flate2::read::DeflateDecoder;
use std::io::Read;
use std::path::{Path, PathBuf};

/// What an old file is renamed to while its replacement goes in (a running .exe can be renamed,
/// not deleted: its old file is removed at the next start, by `clean_up`).
const OLD: &str = "xcpm-old";
const NEW: &str = "xcpm-new";
/// The most one file may be, and the zip as a whole, unpacked.
const MOST_FILE: u64 = 200 << 20;
const MOST_ALL: u64 = 400 << 20;

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as u64)
}

/// A name that is a plain file in the folder: no folders, no way out of it.
fn flat_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.starts_with('.') && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '\0') || c.is_control())
}

/// The files in a .zip (name, bytes), each checked against its CRC. Only the plain kind is read:
/// stored or deflated, one disk, no password, no folders.
pub fn read_zip(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = || "The downloaded zip file can't be read.".to_string();
    // the end record: the last 22 bytes, or before a comment of up to 64 KiB
    let from = zip.len().saturating_sub(22 + 65535);
    let eocd = (from..zip.len().saturating_sub(21)).rev().find(|&i| zip[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (entries, cd_size, cd_at) = (u16_at(zip, eocd + 10).ok_or_else(bad)?, u32_at(zip, eocd + 12).ok_or_else(bad)?, u32_at(zip, eocd + 16).ok_or_else(bad)?);
    if u16_at(zip, eocd + 4) != Some(0) || u16_at(zip, eocd + 6) != Some(0) || entries == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_at == 0xFFFF_FFFF {
        return Err("The downloaded zip file is of a kind this app doesn't read.".into());
    }
    if cd_at.checked_add(cd_size).map_or(true, |end| end > zip.len() as u64) {
        return Err(bad());
    }
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    let (mut at, mut total) = (cd_at as usize, 0u64);
    for _ in 0..entries {
        if zip.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err(bad());
        }
        let (flags, method, crc, csize, usize_) = (u16_at(zip, at + 8).ok_or_else(bad)?, u16_at(zip, at + 10).ok_or_else(bad)?, u32_at(zip, at + 16).ok_or_else(bad)?, u32_at(zip, at + 20).ok_or_else(bad)?, u32_at(zip, at + 24).ok_or_else(bad)?);
        let (n, m, k, local) = (u16_at(zip, at + 28).ok_or_else(bad)?, u16_at(zip, at + 30).ok_or_else(bad)?, u16_at(zip, at + 32).ok_or_else(bad)?, u32_at(zip, at + 42).ok_or_else(bad)?);
        let name = std::str::from_utf8(zip.get(at + 46..at + 46 + n).ok_or_else(bad)?).map_err(|_| bad())?.to_string();
        at += 46 + n + m + k;
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 || flags & 0x40 != 0 {
            return Err("The downloaded zip file is password-protected.".into());
        }
        if !flat_name(&name) {
            return Err(format!("The downloaded zip file holds '{}', which isn't a plain file, so nothing was installed.", name));
        }
        if out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            return Err(bad());
        }
        total += usize_;
        if usize_ > MOST_FILE || total > MOST_ALL {
            return Err("The downloaded zip file unpacks to more than it should.".into());
        }
        let l = local as usize;
        if zip.get(l..l + 4) != Some(b"PK\x03\x04") {
            return Err(bad());
        }
        let start = l + 30 + u16_at(zip, l + 26).ok_or_else(bad)? + u16_at(zip, l + 28).ok_or_else(bad)?;
        let packed = zip.get(start..start.checked_add(csize as usize).ok_or_else(bad)?).ok_or_else(bad)?;
        let mut data = Vec::with_capacity(usize_ as usize);
        match method {
            0 => data.extend_from_slice(packed),
            8 => {
                DeflateDecoder::new(packed).take(usize_ + 1).read_to_end(&mut data).map_err(|_| bad())?;
            }
            _ => return Err("The downloaded zip file is of a kind this app doesn't read.".into()),
        }
        let mut c = flate2::Crc::new();
        c.update(&data);
        if data.len() as u64 != usize_ || c.sum() as u64 != crc {
            return Err("The downloaded zip file is damaged, so nothing was installed.".into());
        }
        out.push((name, data));
    }
    Ok(out)
}

/// A file's name with `.ext` after the dot it starts with: ".xcp-manager.exe.xcpm-new".
fn beside(path: &Path, ext: &str) -> PathBuf {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    path.with_file_name(format!(".{}.{}", name, ext))
}

/// Puts the zip's files in `exe`'s folder, `exe`'s own (the zip's file of that name) too. All or
/// nothing: a failure at any point leaves every file as it was.
pub fn swap_files(zip: &[u8], exe: &Path) -> Result<(), String> {
    let dir = exe.parent().ok_or("There's no folder to put it in.")?;
    let exe_name = exe.file_name().and_then(|n| n.to_str()).ok_or("There's no folder to put it in.")?.to_string();
    let mut files = read_zip(zip)?;
    let at = files.iter().position(|(n, _)| n.eq_ignore_ascii_case(&exe_name)).ok_or_else(|| format!("The downloaded zip file doesn't hold {}.", exe_name))?;
    if !files[at].1.starts_with(b"MZ") {
        return Err("The download isn't a program for this computer.".into());
    }
    // the program last: if anything before it fails, it's still the old one that was running
    let program = files.remove(at);
    files.push((exe_name.clone(), program.1));
    let cannot = |what: &str, e: &dyn std::fmt::Display| format!("{} ({}). Nothing was changed.", what, e);
    let places: Vec<PathBuf> = files.iter().map(|(n, _)| dir.join(n)).collect();
    let mut written: Vec<PathBuf> = vec![];
    for ((_, data), place) in files.iter().zip(&places) {
        let tmp = beside(place, NEW);
        let r = (|| -> std::io::Result<()> {
            use std::io::Write;
            let _ = std::fs::remove_file(&tmp);
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
            written.push(tmp.clone());
            f.write_all(data)?;
            f.sync_all()
        })();
        if let Err(e) = r {
            written.iter().for_each(|p| drop(std::fs::remove_file(p)));
            return Err(cannot("The new version couldn't be written to the program's folder", &e));
        }
    }
    // (old, new) pairs done so far, to be undone on a failure
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = vec![];
    let undo = |done: &mut Vec<(PathBuf, Option<PathBuf>)>, rest: &[PathBuf]| {
        for (place, old) in done.drain(..).rev() {
            let _ = std::fs::remove_file(&place);
            if let Some(old) = old {
                let _ = std::fs::rename(&old, &place);
            }
        }
        rest.iter().for_each(|p| drop(std::fs::remove_file(p)));
    };
    for place in &places {
        let old = place.exists().then(|| beside(place, OLD));
        let step = (|| -> std::io::Result<()> {
            if let Some(old) = &old {
                // (one left by an earlier update that couldn't remove it yet)
                let _ = std::fs::remove_file(old);
                std::fs::rename(place, old)?;
            }
            done.push((place.clone(), old.clone()));
            std::fs::rename(beside(place, NEW), place)
        })();
        if let Err(e) = step {
            undo(&mut done, &written);
            return Err(cannot("The new version couldn't take the old one's place", &e));
        }
    }
    // all are in: the old ones go (the running program's can't yet; the next start does it)
    for (_, old) in done {
        if let Some(old) = old {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(())
}

/// At start: removes what an update left (the old .exe, which couldn't be deleted while it ran).
pub fn clean_up(dir: &Path) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let n = e.file_name();
        let n = n.to_string_lossy();
        if n.starts_with('.') && (n.ends_with(&format!(".{}", OLD)) || n.ends_with(&format!(".{}", NEW))) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// A zip of `files` (name, bytes, deflated or stored), written the way zip tools do.
    pub fn make_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out: Vec<u8> = vec![];
        let mut central: Vec<u8> = vec![];
        for (name, data, deflate) in files {
            let mut c = flate2::Crc::new();
            c.update(data);
            let packed = if *deflate {
                let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let method: u16 = if *deflate { 8 } else { 0 };
            let at = out.len() as u32;
            out.extend(b"PK\x03\x04");
            for v in [20u16, 0, method, 0, 0] {
                out.extend(v.to_le_bytes());
            }
            out.extend(c.sum().to_le_bytes());
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(&packed);
            central.extend(b"PK\x01\x02");
            for v in [20u16, 20, 0, method, 0, 0] {
                central.extend(v.to_le_bytes());
            }
            central.extend(c.sum().to_le_bytes());
            central.extend((packed.len() as u32).to_le_bytes());
            central.extend((data.len() as u32).to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            for v in [0u16, 0, 0, 0] {
                central.extend(v.to_le_bytes());
            }
            central.extend(0u32.to_le_bytes());
            central.extend(at.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let cd_at = out.len() as u32;
        out.extend(&central);
        out.extend(b"PK\x05\x06");
        for v in [0u16, 0, files.len() as u16, files.len() as u16] {
            out.extend(v.to_le_bytes());
        }
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(cd_at.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("xcpm-zip-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn release_zip() -> Vec<u8> {
        make_zip(&[("xcp-manager.exe", b"MZ new program", true), ("LICENSE", b"MIT new", true), ("README.md", b"readme new", false)])
    }

    #[test]
    fn a_zip_is_read_with_its_files() {
        let files = read_zip(&release_zip()).unwrap();
        assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["xcp-manager.exe", "LICENSE", "README.md"]);
        assert_eq!(files[0].1, b"MZ new program");
        assert_eq!(files[2].1, b"readme new");
        // a longer file, deflated
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        assert_eq!(read_zip(&make_zip(&[("big.bin", &big, true)])).unwrap()[0].1, big);
    }

    #[test]
    fn a_bad_zip_is_refused() {
        let good = release_zip();
        assert!(read_zip(b"").is_err() && read_zip(b"not a zip at all, just text").is_err());
        // cut off, and changed inside (the CRC)
        assert!(read_zip(&good[..good.len() - 30]).is_err());
        let mut changed = make_zip(&[("a.txt", b"hello world", false)]);
        changed[40] ^= 1;
        assert!(read_zip(&changed).unwrap_err().contains("damaged"));
        // names that would leave the folder, or aren't files
        for name in ["../evil.exe", "sub/evil.exe", "sub\\evil.exe", "C:evil.exe", "/etc/passwd", ".hidden", ".."] {
            let e = read_zip(&make_zip(&[(name, b"MZ", false)])).unwrap_err();
            assert!(e.contains("isn't a plain file"), "{}: {}", name, e);
        }
        // the same name twice
        assert!(read_zip(&make_zip(&[("a", b"1", false), ("A", b"2", false)])).is_err());
    }

    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let d = dir(name);
        std::fs::write(d.join("xcp-manager.exe"), b"MZ old program").unwrap();
        std::fs::write(d.join("LICENSE"), b"MIT old").unwrap();
        std::fs::write(d.join("keep.txt"), b"not in the zip").unwrap();
        (d.clone(), d.join("xcp-manager.exe"))
    }

    fn contents(d: &Path) -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = std::fs::read_dir(d).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect();
        v.sort();
        v
    }

    #[test]
    fn the_program_and_its_files_are_swapped() {
        let (d, exe) = setup("swap");
        swap_files(&release_zip(), &exe).unwrap();
        assert_eq!(
            contents(&d),
            vec![("LICENSE".into(), b"MIT new".to_vec()), ("README.md".into(), b"readme new".to_vec()), ("keep.txt".into(), b"not in the zip".to_vec()), ("xcp-manager.exe".into(), b"MZ new program".to_vec())]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_leftover_old_program_is_cleaned_up_at_start() {
        let (d, exe) = setup("clean");
        std::fs::write(d.join(".xcp-manager.exe.xcpm-old"), b"MZ old").unwrap();
        std::fs::write(d.join(".README.md.xcpm-new"), b"half").unwrap();
        clean_up(&d);
        assert_eq!(contents(&d).iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["LICENSE", "keep.txt", "xcp-manager.exe"]);
        // an update over a leftover works
        std::fs::write(d.join(".xcp-manager.exe.xcpm-old"), b"MZ older").unwrap();
        swap_files(&release_zip(), &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ new program");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_zip_that_isnt_a_program_changes_nothing() {
        let (d, exe) = setup("notprog");
        let before = contents(&d);
        for z in [make_zip(&[("xcp-manager.exe", b"<html>not found</html>", false)]), make_zip(&[("LICENSE", b"x", false)]), b"junk".to_vec()] {
            assert!(swap_files(&z, &exe).is_err());
            assert_eq!(contents(&d), before);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A failure part way (here: a folder where a file of the zip has to go) puts back what was swapped.
    #[test]
    #[cfg(unix)]
    fn a_failure_puts_everything_back() {
        let (d, exe) = setup("undo");
        // README.md can't be moved aside: its old name is taken by a folder with something in it
        std::fs::write(d.join("README.md"), b"readme old").unwrap();
        std::fs::create_dir(d.join(".README.md.xcpm-old")).unwrap();
        std::fs::write(d.join(".README.md.xcpm-old").join("x"), b"x").unwrap();
        let before = contents_names(&d);
        let e = swap_files(&release_zip(), &exe).unwrap_err();
        assert!(e.contains("couldn't take the old one's place"), "{}", e);
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ old program");
        assert_eq!(std::fs::read(d.join("LICENSE")).unwrap(), b"MIT old");
        assert_eq!(std::fs::read(d.join("README.md")).unwrap(), b"readme old");
        assert_eq!(contents_names(&d), before, "a file was left behind");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn contents_names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    /// A folder that can't be written to: said, and nothing changed.
    #[test]
    #[cfg(unix)]
    fn a_folder_that_cant_be_written_is_said() {
        use std::os::unix::fs::PermissionsExt;
        let (d, exe) = setup("ro");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let writable = std::fs::File::create(d.join("probe")).is_ok(); // (root writes anywhere)
        if !writable {
            let e = swap_files(&release_zip(), &exe).unwrap_err();
            assert!(e.contains("Nothing was changed"), "{}", e);
            assert_eq!(std::fs::read(&exe).unwrap(), b"MZ old program");
        }
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
