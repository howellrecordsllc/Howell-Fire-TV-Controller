// Local ADB discovery and setup. Candidate paths come from Windows or a
// native picker, never a command line or an executable path sent by the webview.
use super::*;
use std::io::Write;
use std::path::Path;

const OFFICIAL: &str = "https://developer.android.com/tools/releases/platform-tools";
const BAD_ZIP:&str="Choose Google's original Windows Platform Tools ZIP, including adb.exe and its two companion DLLs.";
const BAD_FILE:&str="Choose adb.exe from your trusted Platform Tools folder or Google's Windows Platform Tools ZIP.";
const CONFIG_ERROR: &str = "Could not save the ADB location in your local app data folder.";
const MAX_FILE: u64 = 64 * 1024 * 1024;

fn name_is(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case(name))
}

fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
}

fn allowed(p: &Path) -> bool {
    if !p.is_absolute() || (!name_is(p, "adb.exe") && !is_zip(p)) {
        return false;
    }
    #[cfg(windows)]
    if !matches!(p.components().next(), Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_)))
    {
        return false;
    }
    p.is_file()
}
fn add(paths: &mut Vec<PathBuf>, p: PathBuf) {
    if allowed(&p)
        && !paths
            .iter()
            .any(|v| v.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
        && paths.len() < 12
    {
        paths.push(p)
    }
}

// Do not follow junctions or symlinks. Stay within this project's folder.
fn in_project(root: &Path, paths: &mut Vec<PathBuf>) {
    let mut queue = std::collections::VecDeque::from([(root.to_owned(), 0usize)]);
    let mut count = 0usize;
    while let Some((dir, depth)) = queue.pop_front() {
        count += 1;
        if count > 450 || paths.len() >= 12 {
            break;
        }
        let Ok(meta) = fs::symlink_metadata(&dir) else {
            continue;
        };
        if !meta.is_dir() || meta.is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                continue;
            }
        }
        add(paths, dir.join("adb.exe"));
        if depth >= 6 {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            for item in entries.take(500).flatten() {
                let name = item.file_name().to_string_lossy().to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    ".git"
                        | "node_modules"
                        | ".gradle"
                        | "target"
                        | "build"
                        | "dist"
                        | "out"
                        | "venv"
                ) {
                    continue;
                }
                if queue.len() < 450
                    && item
                        .file_type()
                        .is_ok_and(|t| t.is_dir() && !t.is_symlink())
                {
                    queue.push_back((item.path(), depth + 1));
                }
            }
        }
    }
}

fn suggestions(saved: &Option<PathBuf>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = saved {
        add(&mut paths, p.clone())
    }
    if let Some(p) = find_adb() {
        add(&mut paths, p)
    }
    #[cfg(windows)]
    for p in win::running() {
        add(&mut paths, p)
    }
    if let Some(profile) = env::var_os("USERPROFILE") {
        let root = PathBuf::from(profile);
        in_project(&root.join("Projects/smart-tv"), &mut paths);
        for d in [
            "Android/Sdk/platform-tools",
            "Android/platform-tools",
            "AppData/Local/Programs/adb",
            "AppData/Local/Microsoft/WinGet/Links",
            ".android/platform-tools",
            "Downloads/platform-tools",
            "Downloads/platform-tools-latest-windows/platform-tools",
            "Desktop/platform-tools",
            "Documents/platform-tools",
            "Desktop/platform-tools-latest-windows/platform-tools",
            "scoop/apps/adb/current",
        ] {
            add(&mut paths, root.join(d).join("adb.exe"));
        }
        for sub in ["Downloads", "Desktop"] {
            let dir = root.join(sub);
            if let Ok(items) = fs::read_dir(&dir) {
                for entry in items.take(1200).flatten() {
                    let n = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if n.starts_with("platform-tools") && n.contains("windows") {
                        if n.ends_with(".zip") {
                            add(&mut paths, entry.path())
                        } else if entry.file_type().is_ok_and(|t| t.is_dir()) {
                            add(&mut paths, entry.path().join("platform-tools/adb.exe"))
                        }
                    }
                }
            }
        }
    }
    for dir in [
        "C:/adb",
        "C:/Android/platform-tools",
        "C:/Android/Sdk/platform-tools",
        "C:/Program Files (x86)/Minimal ADB and Fastboot",
        "C:/ProgramData/chocolatey/bin",
    ] {
        add(&mut paths, PathBuf::from(dir).join("adb.exe"))
    }
    paths
}

// Copy only the files used by ADB to a new application-specific directory.
// No archive-supplied path is used to construct a destination.
fn unpack(file: &Path, home: &Path) -> Result<PathBuf, String> {
    let source = fs::File::open(file).map_err(|_| BAD_ZIP)?;
    if source.metadata().map_err(|_| BAD_ZIP)?.len() > MAX_FILE {
        return Err(BAD_ZIP.into());
    }
    let mut zip = zip::ZipArchive::new(source).map_err(|_| BAD_ZIP)?;
    if zip.len() > 256 {
        return Err(BAD_ZIP.into());
    }
    let mut files = Vec::new();
    let mut total = 0;
    for (i, name) in [
        "adb.exe",
        "AdbWinApi.dll",
        "AdbWinUsbApi.dll",
        "libwinpthread-1.dll",
        "NOTICE.txt",
        "source.properties",
        "package.xml",
    ]
    .iter()
    .enumerate()
    {
        let key = format!("platform-tools/{name}");
        let Ok(mut item) = zip.by_name(&key) else {
            if i < 3 {
                return Err(BAD_ZIP.into());
            } else {
                continue;
            }
        };
        if !item.is_file() || item.size() == 0 || item.size() > MAX_FILE - total {
            return Err(BAD_ZIP.into());
        }
        let size = item.size();
        let mut data = Vec::new();
        (&mut item)
            .take(size + 1)
            .read_to_end(&mut data)
            .map_err(|_| BAD_ZIP)?;
        if data.len() as u64 != size || i < 4 && !data.starts_with(b"MZ") {
            return Err(BAD_ZIP.into());
        }
        total += size;
        files.push((*name, data))
    }
    let dest = home.join("platform-tools");
    fs::create_dir_all(&dest).map_err(|_| CONFIG_ERROR)?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| CONFIG_ERROR)?
        .as_nanos();
    let new = dest.join(format!("local-{timestamp}"));
    fs::create_dir(&new).map_err(|_| CONFIG_ERROR)?;
    for (name, buf) in files {
        let write = fs::File::create_new(new.join(name)).and_then(|mut f| f.write_all(&buf));
        if write.is_err() {
            let _ = fs::remove_dir_all(&new);
            return Err(CONFIG_ERROR.into());
        }
    }
    Ok(new.join("adb.exe"))
}
fn validated_version(out: &str) -> Answer {
    let first = out
        .lines()
        .find(|s| s.trim().starts_with("Android Debug Bridge version "))
        .ok_or(
            "This file did not return a valid Android Debug Bridge version. Select another copy.",
        )?;
    let line = out
        .lines()
        .find(|s| s.starts_with("Version "))
        .unwrap_or(first);
    Ok(line.trim().chars().take(96).collect())
}
fn saved(home: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(home.join("adb-location.json")).ok()?;
    let p: PathBuf = serde_json::from_str(&text).ok()?;
    (name_is(&p, "adb.exe") && allowed(&p)).then_some(p)
}
fn persist_path(home: &Path, p: &Path) -> Result<(), String> {
    fs::create_dir_all(home).map_err(|_| CONFIG_ERROR)?;
    let tmp = home.join(format!("adb-location-{}.tmp", std::process::id()));
    let data = serde_json::to_vec(p).map_err(|_| CONFIG_ERROR)?;
    fs::write(&tmp, data).map_err(|_| CONFIG_ERROR)?;
    fs::rename(tmp, home.join("adb-location.json")).map_err(|_| CONFIG_ERROR.into())
}

impl Adb {
    pub fn configured(home: &Path) -> Self {
        Self {
            path: saved(home).or_else(find_adb),
            ..Self::default()
        }
    }
}
impl Controller<Adb> {
    pub fn tools(&mut self, op: &str, arg: &str, owner: isize) -> Reply {
        let home = self.file.parent().ok_or(CONFIG_ERROR)?.to_owned();
        match op {
            "adb_list" => {
                self.adb.candidates = suggestions(&self.adb.path);
                Ok(json!({"candidates":self.adb.candidates,"chosen":self.adb.path}))
            }
            #[cfg(windows)]
            "adb_pick" => {
                let Some(p) = win::choose(owner)? else {
                    return Ok(Value::Null);
                };
                if !allowed(&p) {
                    return Err(BAD_FILE.into());
                }
                self.adb.candidates.push(p.clone());
                Ok(json!({"index":self.adb.candidates.len()-1,"path":p}))
            }
            #[cfg(windows)]
            "adb_page" => {
                win::page(owner)?;
                Ok(json!(true))
            }
            "adb_use" => {
                let idx = arg.parse::<usize>().map_err(|_| BAD_FILE)?;
                let item = self
                    .adb
                    .candidates
                    .get(idx)
                    .filter(|p| allowed(p))
                    .cloned()
                    .ok_or(BAD_FILE)?;
                let imported = is_zip(&item);
                let path = if imported {
                    unpack(&item, &home)?
                } else {
                    item
                };
                let mut next = Adb {
                    path: Some(path.clone()),
                    ..Adb::default()
                };
                let result = next
                    .run(&["version"])
                    .and_then(|out| validated_version(&out))
                    .and_then(|version| {
                        persist_path(&home, &path)?;
                        Ok(version)
                    });
                if result.is_err() && imported {
                    if let Some(parent) = path.parent() {
                        let _ = fs::remove_dir_all(parent);
                    }
                }
                let version = result?;
                self.adb = next;
                self.sessions = Default::default();
                Ok(json!({"version":version,"path":path}))
            }
            _ => Err("Unknown ADB setup action.".into()),
        }
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{Diagnostics::ToolHelp::*, Threading::*},
        UI::{Controls::Dialogs::*, Shell::ShellExecuteW},
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn path(buf: &[u16]) -> PathBuf {
        let n = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
        PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]))
    }
    pub fn page(owner: isize) -> Result<(), String> {
        let url = wide(OFFICIAL);
        let verb = wide("open");
        // Only the hardcoded official Google page can be opened.
        let ret = unsafe {
            ShellExecuteW(
                owner as _,
                verb.as_ptr(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if (ret as isize) <= 32 {
            return Err(format!("Open {OFFICIAL} in your browser."));
        }
        Ok(())
    }
    pub fn choose(owner: isize) -> Result<Option<PathBuf>, String> {
        let mut buf = vec![0u16; 32768];
        let filter=wide("ADB or Platform Tools ZIP\0adb.exe;*.zip\0ADB executable\0adb.exe\0Windows Platform Tools ZIP\0*.zip\0");
        let title = wide("Choose a trusted adb.exe or the Google Platform Tools ZIP");
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as _,
            hwndOwner: owner as _,
            lpstrFilter: filter.as_ptr(),
            nFilterIndex: 1,
            lpstrFile: buf.as_mut_ptr(),
            nMaxFile: buf.len() as _,
            lpstrTitle: title.as_ptr(),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        // The buffers and owning window stay alive for the full synchronous call.
        if unsafe { GetOpenFileNameW(&mut ofn) } != 0 {
            return Ok(Some(path(&buf)));
        }
        let code = unsafe { CommDlgExtendedError() };
        if code == 0 {
            Ok(None)
        } else {
            Err(format!("Windows could not open the file picker ({code})."))
        }
    }
    pub fn running() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        // Read the image path of matching adb.exe processes only. Close both handles.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return paths;
            }
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as _,
                ..Default::default()
            };
            let mut ok = Process32FirstW(snapshot, &mut e);
            while ok != 0 {
                if name_is(&path(&e.szExeFile), "adb.exe") {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !h.is_null() {
                        let mut buf = vec![0u16; 32768];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                            let p = path(&buf[..len as usize]);
                            if name_is(&p, "adb.exe") {
                                paths.push(p)
                            }
                        }
                        CloseHandle(h);
                    }
                }
                ok = Process32NextW(snapshot, &mut e)
            }
            CloseHandle(snapshot);
        }
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    fn root() -> PathBuf {
        let path = env::temp_dir().join(format!(
            "howell-adb-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }
    fn archive(base: &Path, complete: bool) -> PathBuf {
        let name = base.join("platform-tools-latest-windows.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&name).unwrap());
        for file in [
            "platform-tools/adb.exe",
            "platform-tools/AdbWinApi.dll",
            "platform-tools/AdbWinUsbApi.dll",
            "../outside.txt",
            "platform-tools/fastboot.exe",
        ] {
            if !complete && file.contains("AdbWinApi") {
                continue;
            }
            z.start_file(file, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"MZ synthetic placeholder").unwrap()
        }
        z.finish().unwrap();
        name
    }
    #[test]
    fn zip_import_writes_only_known_files() {
        let dir = root();
        let unpacked = unpack(&archive(&dir, true), &dir).unwrap();
        assert!(unpacked.is_file());
        let base = unpacked.parent().unwrap();
        assert!(base.join("AdbWinApi.dll").is_file());
        assert_eq!(fs::read_dir(base).unwrap().count(), 3);
        assert!(!dir.join("platform-tools/outside.txt").exists());
        assert!(unpack(&archive(&dir, false), &dir).is_err());
        fs::remove_dir_all(dir).unwrap()
    }
    #[test]
    fn nested_and_saved_paths_with_spaces() {
        let dir = root();
        let folder = dir.join("smart-tv/third party/android/platform-tools");
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("adb.exe");
        fs::write(&exe, "placeholder").unwrap();
        let mut paths = vec![];
        in_project(&dir, &mut paths);
        add(&mut paths, exe.clone());
        assert_eq!(paths, vec![exe.clone()]);
        persist_path(&dir, &exe).unwrap();
        assert_eq!(saved(&dir), Some(exe.clone()));
        fs::remove_file(&exe).unwrap();
        assert!(saved(&dir).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn version_check_rejects_invalid_output() {
        assert_eq!(
            validated_version("Android Debug Bridge version 1.0.41\r\nVersion 37.0.0\r\n").unwrap(),
            "Version 37.0.0"
        );
        assert!(validated_version("unknown executable").is_err());
    }
    #[cfg(unix)]
    #[test]
    fn local_test_does_not_send_connect_or_tv_commands() {
        use std::os::unix::fs::PermissionsExt;
        let dir = root();
        let exe = dir.join("adb.exe");
        fs::write(&exe,"#!/bin/sh\n[ \"$#\" -eq 1 ] && [ \"$1\" = version ] || exit 99\necho 'Android Debug Bridge version 1.0.41'\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        let mut c = Controller::new(dir.join("rooms.json"), Adb::default());
        c.adb.candidates.push(exe.clone());
        assert!(c.tools("adb_use", "/tmp/adb.exe", 0).is_err());
        assert!(c.tools("adb_use", "0", 0).is_ok());
        assert_eq!(Adb::configured(&dir).path, Some(exe));
        assert!(!dir.join("rooms.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
