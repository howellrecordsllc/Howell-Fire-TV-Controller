use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Read,
    net::Ipv4Addr,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub type Reply = Result<Value, String>;
type Answer = Result<String, String>;
const ADB_ERROR: &str =
    "Disconnected. Check the TV address, Wi-Fi and ADB permission, then reconnect.";
const WRONG: &str =
    "Identity mismatch. No input sent. Check the TV and its current IP before reconnecting.";
const NO_LINK: &str = "Disconnected. Verify this TV before using the remote.";
const SAVE_ERROR: &str = "Unable to save room settings in local app data.";
const NO_APP: &str =
    "No verified activity for that shortcut. Open it on the TV and link it under the gear.";
mod adb_server;
mod adb_setup;
pub(crate) mod browser;
const NO_ADB: &str =
    "ADB setup needed. Select an existing adb.exe or import Google's Windows Platform Tools ZIP.";

pub trait Transport {
    fn run(&mut self, args: &[&str]) -> Answer;
}
#[derive(Default)]
pub struct Adb {
    path: Option<PathBuf>,
    candidates: Vec<PathBuf>,
    server: Option<std::process::Child>,
    server_ok: bool,
    client_protocol: Option<u32>,
    #[cfg(windows)]
    job: Option<std::os::windows::io::OwnedHandle>,
    #[cfg(test)]
    test_port: Option<u16>,
}

fn find_adb() -> Option<PathBuf> {
    let mut paths: Vec<PathBuf> = vec![];
    for name in ["ANDROID_SDK_ROOT", "ANDROID_HOME"] {
        if let Some(dir) = env::var_os(name) {
            paths.push(PathBuf::from(dir).join("platform-tools"));
        }
    }
    if let Some(dir) = env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(dir).join("Android/Sdk/platform-tools"));
    }
    if let Some(dir) = env::var_os("PATH") {
        paths.extend(env::split_paths(&dir));
    }
    if let Some(dir) = env::var_os("USERPROFILE") {
        let root = PathBuf::from(dir);
        for sub in [
            "Projects/smart-tv/tools/platform-tools",
            "Projects/smart-tv/platform-tools",
            "Projects/smart-tv/tools",
            "Projects/smart-tv",
            "platform-tools",
            "scoop/apps/adb/current/platform-tools",
        ] {
            paths.push(root.join(sub))
        }
    }
    paths.push(PathBuf::from("C:/platform-tools"));
    paths
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join("adb.exe"))
        .find(|p| p.is_file())
}

impl Transport for Adb {
    fn run(&mut self, args: &[&str]) -> Answer {
        let result = self.run_once(args);
        if result.is_err() {
            self.server_ok = false;
        }
        result
    }
}
impl Adb {
    fn command(&self) -> Result<Command, String> {
        let mut cmd = Command::new(self.path.as_ref().ok_or(NO_ADB)?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.env_remove("ADB_SERVER_SOCKET")
            .env_remove("ANDROID_SERIAL")
            .env_remove("ANDROID_ADB_SERVER_ADDRESS")
            .env_remove("ANDROID_ADB_SERVER_PORT")
            .stdin(Stdio::null());
        Ok(cmd)
    }
    fn run_once(&mut self, args: &[&str]) -> Answer {
        if self.path.as_ref().is_none_or(|p| !p.is_file()) {
            self.stop_owned();
            self.client_protocol = None;
            self.path = find_adb();
        }
        let mut cmd = self.command()?;
        let version = args == ["version"];
        if !version {
            self.ensure_server(args.first() == Some(&"connect"))?;
        }
        let mut child = cmd.args(args)
            .stderr(Stdio::piped()).stdout(Stdio::piped()).spawn()
            .map_err(|err| format!("ADB setup needed. Windows could not start adb.exe ({err}). Keep the Platform Tools files together."))?;
        // Do not join a pipe reader forever if a descendant inherited the pipe.
        fn drain<R: Read + Send + 'static>(r: R) -> std::sync::mpsc::Receiver<Vec<u8>> {
            let (tx, rx) = std::sync::mpsc::channel();
            thread::spawn(move || {
                let mut v = Vec::new();
                let _ = r.take(3_000_000).read_to_end(&mut v);
                let _ = tx.send(v);
            });
            rx
        }
        let out = drain(child.stdout.take().unwrap());
        let err = drain(child.stderr.take().unwrap());
        let deadline = Instant::now()
            + Duration::from_secs(if args.first() == Some(&"connect") {
                15
            } else {
                10
            });
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(12)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(self.timeout_message(version));
                }
            }
        };
        let read = |rx: std::sync::mpsc::Receiver<Vec<u8>>| {
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .map_err(|_| self.timeout_message(version))
        };
        let stdout = read(out)?;
        let stderr = read(err)?;
        if adb_server::needs_approval(&stderr) || adb_server::needs_approval(&stdout) {
            return Err(adb_server::APPROVAL.into());
        }
        if !status.success() {
            if args == ["version"]
                || matches!(
                    status.code().map(|code| code as u32),
                    Some(0xc0000135 | 0xc000007b | 0xc0000142)
                )
            {
                return Err(format!("ADB setup needed. The ADB executable could not start correctly (Windows code {:08X}). Try the complete Windows Platform Tools ZIP.",status.code().unwrap_or(0) as u32));
            }
            return Err(ADB_ERROR.into());
        }
        Ok(stdout)
    }
}
fn endpoint(ip: &str) -> Answer {
    let addr = ip.parse::<Ipv4Addr>().map_err(|_| "Invalid TV address.")?;
    if !addr.is_private() || matches!(addr.octets()[3], 0 | 255) {
        return Err("Use a private, unicast home-network IPv4 address.".into());
    }
    Ok(format!("{addr}:5555"))
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 210
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
fn component(s: &str) -> Option<(&str, &str)> {
    let (pkg, act) = s.split_once('/')?;
    if !pkg.contains('.')
        || !token(pkg)
        || pkg.starts_with(['-', '.'])
        || act.len() > 260
        || act.is_empty()
        || act.starts_with('-')
        || !act
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._$".contains(&x))
    {
        return None;
    }
    Some((pkg, act))
}
fn parse_active(out: &str) -> Option<String> {
    for keyword in [
        "topResumedActivity",
        "mResumedActivity",
        "mCurrentFocus",
        "mFocusedApp",
        "ResumedActivity",
        "mFocusedActivity",
    ] {
        for line in out.lines().filter(|l| l.contains(keyword)) {
            for tok in line.split_whitespace() {
                let v = tok.trim_end_matches(['}', ',', ')']);
                if component(v).is_some() {
                    return Some(v.to_owned());
                }
            }
        }
    }
    None
}
#[derive(Clone, Debug)]
struct Device {
    model: String,
    id: String,
    source: usize,
}
const IDREAD: [&str; 3] = [
    "getprop ro.serialno",
    "getprop ro.boot.serialno",
    "settings get secure android_id",
];
const IDENTIFY:&str="getprop ro.product.model; getprop ro.serialno; getprop ro.boot.serialno; settings get secure android_id";
impl Device {
    fn read(text: &str) -> Result<Device, String> {
        let mut lines = text.lines().map(str::trim);
        let model = lines.next().unwrap_or("");
        if !model.starts_with("AFT") || !token(model) {
            return Err(
                "Could not verify an AFT-series Fire TV model at this IP. Controls remain locked."
                    .into(),
            );
        }
        for (idx, v) in lines.take(3).enumerate() {
            if v.len() >= 6
                && v.len() <= 90
                && token(v)
                && !matches!(
                    v.to_ascii_lowercase().as_str(),
                    "unknown"
                        | "unavailable"
                        | "0123456789abcdef"
                        | "9774d56d682e549c"
                        | "null"
                        | "permission"
                )
                && v.chars().any(|x| x != '0')
            {
                return Ok(Device {
                    model: model.into(),
                    id: v.into(),
                    source: idx,
                });
            }
        }
        Err("No stable TV identifier returned. Remote remains locked.".into())
    }
    fn fingerprint(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(format!("howell-firetv-v1|{}|{}", self.model, self.id).as_bytes())
        )
    }
    // The check and its action share a single shell on the explicitly selected device.
    // Both values have already passed the restricted character checks in Device::read.
    fn guarded(&self, body: &str) -> String {
        format!("if [ \"$(getprop ro.product.model)\" = '{}' ] && [ \"$({})\" = '{}' ]; then echo HR_VERIFIED; {}; else echo HR_MISMATCH; fi",self.model,IDREAD[self.source],self.id,body)
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Room {
    ip: String,
    hash: String,
    #[serde(default)]
    links: [String; 8],
}
#[derive(Default)]
struct Session {
    ip: String,
    device: Option<Device>,
    ticket: String,
    ready: bool,
    installed: BTreeSet<String>,
    apps: BTreeMap<String, String>,
    capture: String,
}
const DISCOVER:&str="pm list packages -e; echo HR_TV; cmd package query-activities --brief --components -a android.intent.action.MAIN -c android.intent.category.LEANBACK_LAUNCHER 2>/dev/null; echo HR_STD; cmd package query-activities --brief --components -a android.intent.action.MAIN -c android.intent.category.LAUNCHER 2>/dev/null; echo HR_HOME; cmd package query-activities --brief --components -a android.intent.action.MAIN -c android.intent.category.HOME 2>/dev/null; echo HR_DONE";
fn catalog(v: &str, s: &mut Session) {
    let mut mode = 0;
    for line in v.lines().map(str::trim) {
        match line {
            "HR_TV" | "HR_STD" => mode = 1,
            "HR_HOME" => mode = 2,
            "HR_DONE" => break,
            _ if mode == 0 => {
                if let Some(pkg) = line.strip_prefix("package:").filter(|p| token(p)) {
                    s.installed.insert(pkg.to_owned());
                }
            }
            _ => {
                if let Some((pkg, _)) = component(line) {
                    if s.installed.contains(pkg) && (mode == 1 || pkg == "com.amazon.tv.launcher") {
                        s.apps
                            .entry(pkg.to_string())
                            .or_insert_with(|| line.to_owned());
                    }
                }
            }
        }
    }
}
fn key_code(k: &str) -> Option<u8> {
    Some(match k {
        "up" => 19,
        "down" => 20,
        "left" => 21,
        "right" => 22,
        "select" => 23,
        "back" => 4,
        "browser-home" => 3,
        "menu" => 82,
        "power" => 26,
        "play" => 85,
        "rewind" => 89,
        "forward" => 90,
        "chup" => 166,
        "chdown" => 167,
        "guide" => 172,
        _ => return None,
    })
}
fn outputs_ok(result: &str) -> Result<(), String> {
    let lower = result.to_ascii_lowercase();
    if !result.lines().any(|line| line.trim() == "HR_SENT")
        || [
            "error:",
            "error type",
            "exception",
            "permission denial",
            "not found",
            "unknown command",
            "unable to resolve",
        ]
        .iter()
        .any(|w| lower.contains(w))
    {
        return Err(
            "The TV rejected this action. Check the app or relink its current screen in settings."
                .into(),
        );
    }
    Ok(())
}
pub struct Controller<T: Transport> {
    file: PathBuf,
    adb: T,
    rooms: [Room; 2],
    sessions: [Session; 2],
    generation: u64,
    blocked: bool,
}
impl<T: Transport> Controller<T> {
    pub fn new(file: PathBuf, adb: T) -> Self {
        let mut blocked = false;
        let data = match fs::read(&file) {
            Ok(buf) => serde_json::from_slice::<[Room; 2]>(&buf).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Default::default()),
            _ => None,
        };
        if data.is_none() {
            blocked = true
        }
        Self {
            file,
            adb,
            rooms: data.unwrap_or_default(),
            sessions: Default::default(),
            blocked,
            generation: 0,
        }
    }
    fn persist(&mut self, i: usize, r: Room) -> Result<(), String> {
        let mut updated = self.rooms.clone();
        updated[i] = r;
        let temp = self
            .file
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir_all(self.file.parent().ok_or(SAVE_ERROR)?).map_err(|_| SAVE_ERROR)?;
        fs::write(
            &temp,
            serde_json::to_vec_pretty(&updated).map_err(|_| SAVE_ERROR)?,
        )
        .map_err(|_| SAVE_ERROR)?;
        fs::rename(temp, &self.file).map_err(|_| SAVE_ERROR)?;
        self.rooms = updated;
        Ok(())
    }
    fn shell(&mut self, i: usize, body: &str) -> Answer {
        let s = &self.sessions[i];
        let serial = endpoint(&s.ip)?;
        let script = s.device.as_ref().ok_or(NO_LINK)?.guarded(body);
        let result = self.adb.run(&["-s", &serial, "shell", &script])?;
        if !result
            .lines()
            .next()
            .is_some_and(|v| v.trim() == "HR_VERIFIED")
        {
            return Err(WRONG.into());
        }
        Ok(result.lines().skip(1).collect::<Vec<_>>().join("\n"))
    }
    fn send(&mut self, i: usize, script: &str) -> Reply {
        let out = self.shell(
            i,
            &format!("{script} 2>&1 && echo HR_SENT || echo HR_FAILED"),
        )?;
        outputs_ok(&out)?;
        Ok(json!(true))
    }
    fn shortcut(&self, i: usize, n: usize) -> Option<String> {
        let s = &self.sessions[i];
        let link = &self.rooms[i].links[n];
        if let Some((p, _)) = component(link) {
            if s.installed.contains(p) {
                return Some(link.clone());
            }
        }
        if n == 1 {
            return s.apps.get("com.amazon.tv.launcher").cloned();
        }
        None
    }
    fn report(&self, i: usize) -> Value {
        let mut apps = self.sessions[i]
            .apps
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut tiles = Vec::new();
        for n in 2..8 {
            let pkg = self
                .shortcut(i, n)
                .and_then(|c| component(&c).map(|x| x.0.to_string()))
                .unwrap_or_default();
            if !pkg.is_empty() {
                apps.insert(pkg.clone());
            }
            tiles.push(pkg);
        }
        json!({"apps":apps,"tiles":tiles,"homes":[self.shortcut(i,0).is_some(),self.shortcut(i,1).is_some()]})
    }
    pub fn dispatch(&mut self, i: usize, ip: &str, op: &str, arg: &str) -> Reply {
        if i > 1 {
            return Err("Invalid room.".to_string());
        }
        // A deferred action must never launch ADB, invalidate a session, or trigger a retry.
        if op == "text"
            || (op == "key" && matches!(arg, "mute" | "plus" | "minus" | "mic" | "type"))
        {
            return Err("Coming soon".into());
        }
        let res = self.execute(i, ip, op, arg);
        if let Err(e) = &res {
            if e.starts_with("Disconnected")
                || e.starts_with("Identity")
                || e.starts_with("ADB setup needed")
            {
                self.sessions[i] = Session::default()
            }
        }
        res
    }
    fn execute(&mut self, i: usize, ip: &str, op: &str, arg: &str) -> Reply {
        if self.blocked {
            return Err("Room settings could not be read. Close the app and restore rooms.json in its local app data folder.".into());
        }
        let other = 1 - i;
        match op {
            "startup" => {
                return Ok(Value::Array(
                    self.rooms
                        .iter()
                        .map(|r| json!({"ip":r.ip,"bound":!r.hash.is_empty()}))
                        .collect(),
                ))
            }
            "end" | "forget" => {
                self.sessions[i] = Session::default();
                if op == "forget" {
                    self.persist(
                        i,
                        Room {
                            ip: self.rooms[i].ip.clone(),
                            ..Room::default()
                        },
                    )?
                }
                return Ok(json!(true));
            }
            "inspect" => {
                self.sessions[i] = Session::default();
                let serial = endpoint(ip)?;
                if self.sessions[other].ip == ip
                    || self.rooms[other].ip == ip && !self.rooms[other].hash.is_empty()
                {
                    return Err("This IP is already associated with the other room.".into());
                }
                let response = self.adb.run(&["connect", &serial])?;
                if !response.lines().any(|s| {
                    s.trim() == format!("connected to {serial}")
                        || s.trim() == format!("already connected to {serial}")
                }) {
                    return Err(ADB_ERROR.into());
                }
                let d = Device::read(&self.adb.run(&["-s", &serial, "shell", IDENTIFY])?)?;
                let hash = d.fingerprint();
                if hash == self.rooms[other].hash
                    || self.sessions[other]
                        .device
                        .as_ref()
                        .is_some_and(|d| d.fingerprint() == hash)
                {
                    return Err(
                        "Identity already assigned to the other room. Check both IPs.".into(),
                    );
                }
                let known = !self.rooms[i].hash.is_empty();
                if known && self.rooms[i].hash != hash {
                    return Err(WRONG.into());
                }
                self.generation += 1;
                let ticket = format!("{}-{}", i, self.generation);
                let kind = if d.source == 2 {
                    "Android ID"
                } else {
                    "Serial"
                };
                let reply =
                    json!({"model":d.model,"kind":kind,"id":d.id,"ticket":ticket,"known":known});
                self.sessions[i] = Session {
                    ip: ip.into(),
                    device: Some(d),
                    ticket,
                    ..Session::default()
                };
                return Ok(reply);
            }
            _ => {}
        }
        let s = &self.sessions[i];
        if s.ip != ip || s.device.is_none() || s.ip == self.sessions[other].ip {
            return Err(NO_LINK.into());
        }
        if op == "approve" {
            if s.ready || arg != s.ticket || arg.is_empty() {
                return Err(NO_LINK.into());
            }
            let hash = s.device.as_ref().unwrap().fingerprint();
            if hash == self.rooms[other].hash {
                return Err(WRONG.into());
            }
            let raw = self.shell(i, DISCOVER)?;
            catalog(&raw, &mut self.sessions[i]);
            let mut updated = self.rooms[i].clone();
            updated.hash = hash;
            updated.ip = ip.into();
            self.persist(i, updated)?;
            self.sessions[i].ready = true;
            return Ok(self.report(i));
        }
        if !s.ready
            || self.rooms[i].ip != ip
            || s.device.as_ref().unwrap().fingerprint() != self.rooms[i].hash
        {
            return Err(NO_LINK.into());
        }
        match op {
            "ping" => self.shell(i, "echo OK").map(|_| json!(true)),
            "digits" => {
                if arg.is_empty() || arg.len() > 4 || !arg.bytes().all(|c| c.is_ascii_digit()) {
                    return Err("Enter up to four digits.".into());
                }
                let digits = arg
                    .bytes()
                    .map(|n| (n - b'0' + 7).to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                self.send(i, &format!("input keyevent {digits} 66"))
            }
            "key" => {
                if arg == "settings" {
                    return self.send(i, "am start -a android.settings.SETTINGS");
                }
                let k = key_code(arg).ok_or("Unsupported key.")?;
                self.send(i, &format!("input keyevent {k}"))
            }
            "launch" | "home" => {
                let target = if op == "home" {
                    let n = match arg {
                        "0" => 0,
                        "1" => 1,
                        _ => return Err(NO_APP.into()),
                    };
                    self.shortcut(i, n)
                } else {
                    (2..8)
                        .filter_map(|n| self.shortcut(i, n))
                        .find(|c| component(c).is_some_and(|t| t.0 == arg))
                        .or_else(|| self.sessions[i].apps.get(arg).cloned())
                }
                .ok_or(NO_APP)?;
                let (pkg, _) = component(&target).ok_or(NO_APP)?;
                if !self.sessions[i].installed.contains(pkg) {
                    return Err(NO_APP.into());
                }
                self.send(i, &format!("am start -n '{target}'"))
            }
            "capture" => {
                self.sessions[i].capture.clear();
                let response=self.shell(i,"dumpsys activity activities 2>/dev/null | grep -E 'ResumedActivity|mFocusedActivity' ; dumpsys window windows 2>/dev/null | grep -E 'mCurrentFocus|mFocusedApp'")?;
                let found = parse_active(&response).ok_or(
                    "No foreground app found. Return to the intended screen and try again.",
                )?;
                let (pkg, _) = component(&found).ok_or(NO_APP)?;
                if !self.sessions[i].installed.contains(pkg) || pkg == "com.android.systemui" {
                    return Err("This screen could not be matched to an enabled TV package.".into());
                }
                self.sessions[i].capture = found.clone();
                Ok(json!({"component":found}))
            }
            "link" => {
                let n = arg
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n < 8)
                    .ok_or("Invalid shortcut.")?;
                let c = self.sessions[i].capture.clone();
                if component(&c).is_none() {
                    return Err(NO_APP.into());
                }
                if n < 2 && self.shortcut(i, 1 - n) == Some(c.clone()) {
                    return Err("Both home buttons would point to the same screen. Choose the other launcher.".into());
                }
                self.shell(i, "echo OK")?;
                let mut r = self.rooms[i].clone();
                r.links[n] = c;
                self.persist(i, r)?;
                self.sessions[i].capture.clear();
                Ok(self.report(i))
            }
            _ => Err("Unsupported remote action.".into()),
        }
    }
}
#[cfg(test)]
mod tests;
