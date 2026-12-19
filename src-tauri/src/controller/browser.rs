// The browser service is part of the controller process. It never accepts a
// network destination, ADB argument or shell fragment from an HTTP request.
use super::{catalog, endpoint, Controller, Reply, Transport, DISCOVER};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
mod http;
mod lan;
#[cfg(test)]
mod tests;

type Remote<T> = Arc<Mutex<Controller<T>>>;
const LIFE: Duration = Duration::from_secs(120);
const IDLE: Duration = Duration::from_secs(30 * 60);
const VALID: Duration = Duration::from_secs(5);
const BUSY: &str = "Controller busy. Try again.";
const STOPPED: &str = "Browser Remote is off.";
const OFFLINE: &str = "TV offline. Check the TV and reconnect.";
const DENIED: &str = "Pair this browser again on the PC.";
type Api = Result<Value, (u16, &'static str)>;
fn random() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("operating system randomness unavailable");
    bytes.iter().map(|n| format!("{n:02x}")).collect()
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    name: String,
    title: String,
}
fn labels(v: &Value) -> Result<[Label; 2], String> {
    let items: [Label; 2] =
        serde_json::from_value(v["labels"].clone()).map_err(|_| "Invalid room labels.")?;
    if items.iter().any(|l| {
        l.name.trim().is_empty()
            || l.title.trim().is_empty()
            || l.name.chars().count() > 20
            || l.title.chars().count() > 48
    }) {
        return Err("Check room labels under Themes.".into());
    }
    Ok(items)
}
struct Invite {
    secret: String,
    code: String,
    expires: Instant,
    tries: u8,
    qr: Vec<String>,
}
impl Invite {
    fn new(url: &str) -> Self {
        let secret = random();
        let code = format!(
            "{:08}",
            getrandom::u64().expect("system randomness") % 100_000_000
        );
        let q = qrcodegen::QrCode::encode_text(
            &format!("{url}/#pair={secret}"),
            qrcodegen::QrCodeEcc::Medium,
        )
        .expect("short IPv4 invitation");
        let qr = (0..q.size())
            .map(|y| {
                (0..q.size())
                    .map(|x| if q.get_module(x, y) { '1' } else { '0' })
                    .collect()
            })
            .collect();
        Self {
            secret,
            code,
            qr,
            expires: Instant::now() + LIFE,
            tries: 5,
        }
    }
}
struct Browser {
    id: String,
    ip: Ipv4Addr,
    kind: &'static str,
    last: Instant,
    passes: Vec<(String, Instant)>,
}
impl Browser {
    fn issue(&mut self) -> String {
        let token = random();
        self.passes.retain(|(_, t)| t.elapsed() < VALID);
        if self.passes.len() >= 4 {
            self.passes.remove(0);
        }
        self.passes.push((token.clone(), Instant::now()));
        token
    }
    fn consume(&mut self, pass: &str) -> bool {
        let ok = self
            .passes
            .iter()
            .any(|(n, t)| n == pass && t.elapsed() < VALID);
        if ok {
            self.passes.clear()
        }
        ok
    }
}
#[derive(Default)]
struct Binding {
    identity: String,
    ip: String,
    id: String,
}
struct Access {
    on: bool,
    url: String,
    labels: [Label; 2],
    bindings: [Binding; 2],
    invite: Option<Invite>,
    clients: BTreeMap<String, Browser>,
}
impl Access {
    fn prune(&mut self) {
        self.clients.retain(|_, v| v.last.elapsed() < IDLE);
        if self
            .invite
            .as_ref()
            .is_some_and(|v| Instant::now() >= v.expires)
        {
            self.invite = None
        }
    }
    fn admin(&mut self) -> Value {
        self.prune();
        let invite=self.invite.as_ref().map(|v|json!({"code":if v.tries>0{&v.code}else{""},"qr":v.qr,"seconds":v.expires.saturating_duration_since(Instant::now()).as_secs()+1,"tries":v.tries}));
        let clients = self
            .clients
            .values()
            .map(|b| json!({"id":b.id,"ip":b.ip.to_string(),"kind":b.kind}))
            .collect::<Vec<_>>();
        json!({"on":self.on,"url":self.url,"invite":invite,"clients":clients})
    }
    fn pair(&mut self, ip: Ipv4Addr, pair: Pair) -> Api {
        self.prune();
        if !self.on {
            return Err((403, DENIED));
        }
        if self.clients.len() >= 12 {
            return Err((429, "Remove a paired browser on the PC first."));
        }
        let v = self
            .invite
            .as_mut()
            .ok_or((410, "Code expired or used. Create a new code on the PC."))?;
        match pair {
            Pair::Code(code) => {
                if v.tries == 0 {
                    return Err((429, "Too many attempts. Create a new code on the PC."));
                }
                if code != v.code {
                    v.tries -= 1;
                    return Err(if v.tries == 0 {
                        (429, "Too many attempts. Create a new code on the PC.")
                    } else {
                        (403, "Incorrect code. Check the PC.")
                    });
                }
            }
            Pair::Token(secret) => {
                if secret != v.secret {
                    return Err((403, "Scan the current QR code on the PC."));
                }
            }
        }
        self.invite = None; // Both entry paths consume the same invitation while locked.
        let key = random();
        let kind = "Browser";
        self.clients.insert(
            key.clone(),
            Browser {
                id: random(),
                ip,
                kind,
                last: Instant::now(),
                passes: vec![],
            },
        );
        Ok(json!({"session":key}))
    }
    fn auth(&mut self, key: &str, ip: Ipv4Addr) -> Result<&mut Browser, (u16, &'static str)> {
        self.prune();
        if !self.on {
            return Err((401, DENIED));
        }
        let b = self
            .clients
            .get_mut(key)
            .filter(|b| b.ip == ip)
            .ok_or((401, DENIED))?;
        b.last = Instant::now();
        Ok(b)
    }
    fn sync<T: Transport>(&mut self, c: &Controller<T>) {
        for (r, b) in c.rooms.iter().zip(&mut self.bindings) {
            if b.ip != r.ip || b.identity != r.hash {
                *b = Binding {
                    ip: r.ip.clone(),
                    identity: r.hash.clone(),
                    id: random(),
                };
            }
        }
    }
    fn snapshot<T: Transport>(&mut self, c: &Controller<T>, key: &str, ip: Ipv4Addr) -> Api {
        let pass = self.auth(key, ip)?.issue();
        self.sync(c);
        let mut rooms = vec![];
        for (i, r) in c.rooms.iter().enumerate() {
            if r.hash.is_empty() || endpoint(&r.ip).is_err() || c.blocked {
                continue;
            }
            let info = if c.browser_ready(i) {
                c.report(i)
            } else {
                Value::Null
            };
            rooms.push(json!({"id":self.bindings[i].id,"name":self.labels[i].name,"title":self.labels[i].title,"info":info}))
        }
        Ok(json!({"rooms":rooms,"pass":pass}))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Pair {
    Code(String),
    Token(String),
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    Home,
    Howell,
    Menu,
    Rewind,
    Play,
    Forward,
    Launch,
    Connect,
    Check,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Press {
    room: String,
    pass: String,
    action: Action,
    app: Option<String>,
}
impl<T: Transport> Controller<T> {
    fn browser_ready(&self, i: usize) -> bool {
        let r = &self.rooms[i];
        let s = &self.sessions[i];
        !r.hash.is_empty()
            && s.ready
            && s.ip == r.ip
            && s.device.as_ref().is_some_and(|d| d.fingerprint() == r.hash)
    }
    fn browser_connect(&mut self, i: usize, ip: &str) -> Reply {
        if self.browser_ready(i) {
            return self.dispatch(i, ip, "ping", "");
        }
        // Recheck a *previously bound* device. Never approve a new device or
        // overwrite a pending desktop identity confirmation on the phone.
        if !self.sessions[i].ticket.is_empty() {
            return Err("Finish TV verification on the PC.".into());
        }
        let saved = std::mem::take(&mut self.sessions[i]);
        let result = (|| {
            let identity = self.dispatch(i, ip, "inspect", "")?;
            if identity["known"] != true {
                return Err(super::WRONG.into());
            }
            let raw = self.shell(i, DISCOVER)?;
            catalog(&raw, &mut self.sessions[i]);
            self.sessions[i].ready = true;
            Ok(json!(true))
        })();
        if result.is_err() {
            self.sessions[i] = saved
        }
        result
    }
    fn web_action(&mut self, i: usize, press: Press) -> Api {
        use Action::*;
        let r = &self.rooms[i];
        if r.hash.is_empty() || endpoint(&r.ip).is_err() || self.blocked {
            return Err((409, "Verify this TV on the PC."));
        }
        let ip = r.ip.clone();
        if !matches!(press.action, Launch) && press.app.is_some() {
            return Err((400, "Invalid action."));
        }
        if !matches!(press.action, Connect) && !self.browser_ready(i) {
            return Err((409, OFFLINE));
        }
        let res = match press.action {
            Connect => self.browser_connect(i, &ip),
            Check => self.dispatch(i, &ip, "ping", ""),
            Home if self.shortcut(i, 1).is_some() => self.dispatch(i, &ip, "home", "1"),
            Home => self.dispatch(i, &ip, "key", "browser-home"),
            Howell if self.shortcut(i, 0).is_some() => self.dispatch(i, &ip, "home", "0"),
            Howell => return Err((400, "Link Howell Home on the PC.")),
            Launch => {
                let app = press.app.ok_or((400, "Choose a listed app."))?;
                if !self.report(i)["apps"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == &app))
                {
                    return Err((400, "App unavailable in this room."));
                }
                self.dispatch(i, &ip, "launch", &app)
            }
            k => {
                let arg = match k {
                    Up => "up",
                    Down => "down",
                    Left => "left",
                    Right => "right",
                    Back => "back",
                    Select => "select",
                    Menu => "menu",
                    Play => "play",
                    Rewind => "rewind",
                    Forward => "forward",
                    _ => unreachable!(),
                };
                self.dispatch(i, &ip, "key", arg)
            }
        };
        res.map_err(|e| {
            if e.starts_with("Finish TV") {
                return (409, "Finish TV verification on the PC.");
            }
            if e.starts_with("Identity") {
                (409, "TV identity changed. Verify it on the PC.")
            } else if e.contains("USB debugging") {
                (409, "Approve this PC on the TV, then reconnect.")
            } else if e.starts_with("ADB setup")
                || e.contains("on this PC")
                || e.contains("local ADB")
            {
                (409, "Check ADB on the PC, then reconnect.")
            } else if e.starts_with("Disconnected") {
                (409, OFFLINE)
            } else {
                (422, "Action failed. Check the TV and controller.")
            }
        })
    }
}

struct Active {
    access: Arc<Mutex<Access>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Active {
    fn drop(&mut self) {
        {
            let mut a = self.access.lock().unwrap_or_else(|p| p.into_inner());
            a.on = false;
            a.invite = None;
            a.clients.clear();
        }
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
#[derive(Default)]
pub struct Host {
    active: Option<Active>,
}
impl Host {
    fn start<T: Transport + Send + 'static>(
        &mut self,
        c: Remote<T>,
        network: lan::Network,
        names: [Label; 2],
    ) -> Reply {
        if self.active.is_some() {
            return Err("Already enabled.".into());
        }
        let listener = TcpListener::bind((network.ip, 0))
            .map_err(|_| "Cannot listen on this adapter. Recheck Windows network settings.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Could not configure listener.")?;
        let url = format!(
            "http://{}",
            listener.local_addr().map_err(|_| "No local address.")?
        );
        let invite = Some(Invite::new(&url));
        let access = Arc::new(Mutex::new(Access {
            on: true,
            url,
            labels: names,
            bindings: Default::default(),
            invite,
            clients: Default::default(),
        }));
        let a = access.clone();
        let worker = thread::Builder::new()
            .name("browser-remote".into())
            .spawn(move || http::serve(listener, network, a, c))
            .map_err(|_| "Cannot start Browser Remote.")?;
        self.active = Some(Active {
            access: access.clone(),
            worker: Some(worker),
        });
        let view = access.lock().unwrap().admin();
        Ok(view)
    }
    pub fn admin<T: Transport + Send + 'static>(
        &mut self,
        c: Remote<T>,
        op: &str,
        data: Value,
    ) -> Reply {
        if op == "off" {
            self.active = None;
            return Ok(json!({"on":false}));
        }
        if let Some(active) = &self.active {
            let mut a = active.access.lock().map_err(|_| STOPPED)?;
            match op {
                "status" => {}
                "names" => a.labels = labels(&data)?,
                "new" => a.invite = Some(Invite::new(&a.url)),
                "revoke" => {
                    let id = data["id"].as_str().ok_or("Select a browser.")?;
                    a.clients.retain(|_, v| v.id != id);
                }
                _ => return Err("Invalid browser setting.".into()),
            }
            return Ok(a.admin());
        }
        if op == "names" {
            return Ok(json!({"on":false}));
        }
        let mut nets = lan::list();
        if let Ok(ctrl) = c.try_lock() {
            nets.sort_by_key(|n| {
                !ctrl
                    .rooms
                    .iter()
                    .any(|r| r.ip.parse().is_ok_and(|ip| n.allows(ip)))
            });
        }
        match op {
            "status" => Ok(
                json!({"on":false,"addresses":nets.iter().map(|n|n.ip.to_string()).collect::<Vec<_>>()}),
            ),
            "enable" => {
                let net = nets
                    .into_iter()
                    .find(|n| Some(n.ip.to_string().as_str()) == data["address"].as_str())
                    .ok_or("Select an active private IPv4 adapter.")?;
                self.start(c, net, labels(&data)?)
            }
            _ => Err(STOPPED.into()),
        }
    }
}
