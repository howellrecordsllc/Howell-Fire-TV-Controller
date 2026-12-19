use super::super::tests::{clean, fresh, pair, Fake, BED, DEN};
use super::*;
use std::{
    io::{BufRead, Read, Write},
    net::TcpStream,
};
fn setup() -> Remote<Fake> {
    let mut c = fresh();
    pair(&mut c, 0, BED);
    pair(&mut c, 1, DEN);
    c.dispatch(1, DEN, "end", "").unwrap();
    c.adb.args.clear();
    Arc::new(Mutex::new(c))
}
fn host(c: &Remote<Fake>) -> (Host, String, String) {
    let mut h = Host::default();
    let v=h.admin(c.clone(),"enable",json!({"address":"127.0.0.1","labels":[{"name":"Bed","title":"Studio"},{"name":"Den","title":"Cinema"}]})).unwrap();
    (
        h,
        v["url"].as_str().unwrap().into(),
        v["invite"]["code"].as_str().unwrap().into(),
    )
}
fn post(url: &str, path: &str, key: &str, data: Value) -> (u16, Value) {
    let addr = &url[7..];
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    let d = data.to_string();
    write!(s,"POST /{path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: {url}\r\nContent-Type: application/json\r\nAuthorization: Bearer {key}\r\nContent-Length: {}\r\n\r\n{d}",d.len()).unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).unwrap();
    (
        r[9..12].parse().unwrap(),
        serde_json::from_str(r.split_once("\r\n\r\n").unwrap().1).unwrap(),
    )
}
#[test]
fn auth_expiration_and_limits() {
    let c = setup();
    let (mut h, u, code) = host(&c);
    let a = h.active.as_ref().unwrap().access.clone();
    for path in ["state", "press", "catalog"] {
        assert_eq!(post(&u, path, "x", json!({})).0, 401)
    }
    for i in 1..=5 {
        assert_eq!(
            post(&u, "pair", "", json!({"code":"wrong"})).0,
            if i == 5 { 429 } else { 403 }
        )
    }
    assert_eq!(post(&u, "pair", "", json!({"code":code})).0, 429);
    let secret = a.lock().unwrap().invite.as_ref().unwrap().secret.clone();
    a.lock().unwrap().invite.as_mut().unwrap().expires = Instant::now();
    assert_eq!(post(&u, "pair", "", json!({"token":secret})).0, 410);
    let code = h.admin(c.clone(), "new", json!({})).unwrap()["invite"]["code"].clone();
    let session = post(&u, "pair", "", json!({"code":code})).1;
    let key = session["session"].as_str().unwrap();
    assert_eq!(post(&u, "pair", "", json!({"code":code})).0, 410);
    assert!(a
        .lock()
        .unwrap()
        .auth(key, Ipv4Addr::new(127, 0, 0, 2))
        .is_err());
    a.lock().unwrap().clients.get_mut(key).unwrap().last -= IDLE;
    assert_eq!(post(&u, "state", key, json!({})).0, 401);
    assert!(c.lock().unwrap().adb.args.is_empty());
    drop(h);
    assert!(TcpStream::connect(&u[7..]).is_err());
}
#[test]
fn deny_raw_inputs_stale_pass_busy_or_changed_target() {
    let c = setup();
    let (h, u, code) = host(&c);
    let k = post(&u, "pair", "", json!({"code":code})).1;
    let key = k["session"].as_str().unwrap();
    let state = || post(&u, "state", key, json!({})).1;
    let room = state()["rooms"][0]["id"].clone();
    let send = |d| post(&u, "press", key, d).0;
    let command = || json!({"action":"right","pass":state()["pass"],"room":room});
    for mut bad in [
        json!({"action":"shell"}),
        json!({"ip":DEN}),
        json!({"arg":"key"}),
        json!({"room":DEN}),
        json!({"action":"launch","app":"com.attacker"}),
        json!({"action":"launch","app":"com.amazon.firetv.youtube; id"}),
    ] {
        let mut cmd = command();
        cmd.as_object_mut()
            .unwrap()
            .append(bad.as_object_mut().unwrap());
        assert!(send(cmd) >= 400);
    }
    let cmd = command();
    {
        let _guard = c.lock().unwrap();
        assert_eq!(send(cmd.clone()), 503)
    }
    {
        let mut a = h.active.as_ref().unwrap().access.lock().unwrap();
        for (_, t) in &mut a.clients.get_mut(key).unwrap().passes {
            *t -= VALID
        }
    }
    assert_eq!(send(cmd), 412);
    assert!(c.lock().unwrap().adb.args.is_empty());
    let cmd = command();
    assert_eq!(send(cmd.clone()), 200);
    assert_eq!(send(cmd), 412);
    let cmd = command();
    c.lock().unwrap().rooms[0].ip = "192.168.50.99".into();
    assert_eq!(send(cmd), 409);
    let ctrl = c.lock().unwrap();
    assert_eq!(ctrl.adb.args.len(), 1);
    assert!(ctrl.adb.args[0][3].contains("keyevent 22"));
}
#[test]
fn adapter_is_subnet_scoped() {
    let n = lan::Network {
        ip: "192.168.50.4".parse().unwrap(),
        mask: 0xffffff00,
    };
    for ip in ["192.168.51.4", "8.8.8.8", "127.0.0.1", "10.1.1.1"] {
        assert!(!n.allows(ip.parse().unwrap()))
    }
    assert!(n.allows("192.168.50.5".parse().unwrap()))
}
// Test-only desktop bridge on stdin. The listener still runs the production HTTP handler.
#[test]
#[ignore]
fn fixture() {
    let c = setup();
    let mut h = Host::default();
    for line in std::io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let op = v["op"].as_str().unwrap();
        let out = match op {
            "log" => Ok(json!(c.lock().unwrap().adb.args)),
            "offline" => {
                c.lock().unwrap().adb.offline = v["value"] == true;
                Ok(json!(true))
            }
            "desktop" => {
                let d = &v["data"];
                c.lock().unwrap().dispatch(
                    d["room"].as_u64().unwrap() as usize,
                    d["ip"].as_str().unwrap(),
                    d["op"].as_str().unwrap(),
                    d["arg"].as_str().unwrap(),
                )
            }
            _ => h.admin(c.clone(), op, v["data"].clone()),
        };
        println!("BRJSON{}", serde_json::to_string(&out).unwrap());
        std::io::stdout().flush().unwrap();
    }
    drop(h);
    if let Ok(m) = Arc::try_unwrap(c) {
        clean(m.into_inner().unwrap())
    };
}
#[test]
fn mismatch_and_pending_approval_do_not_grant_access() {
    let c = setup();
    let (_h, u, pin) = host(&c);
    let k = post(&u, "pair", "", json!({"code":pin})).1;
    let key = k["session"].as_str().unwrap();
    let connect = || {
        let s = post(&u, "state", key, json!({})).1;
        post(
            &u,
            "press",
            key,
            json!({"room":s["rooms"][1]["id"],"pass":s["pass"],"action":"connect"}),
        )
        .0
    };
    c.lock().unwrap().adb.model_changed = true;
    assert_eq!(connect(), 409);
    c.lock().unwrap().adb.model_changed = false;
    let ticket = c.lock().unwrap().dispatch(1, DEN, "inspect", "").unwrap();
    assert_eq!(connect(), 409);
    let mut ctrl = c.lock().unwrap();
    assert!(ctrl
        .dispatch(1, DEN, "approve", ticket["ticket"].as_str().unwrap())
        .is_ok());
    assert!(ctrl
        .adb
        .args
        .iter()
        .all(|a| !a.join(" ").contains("input keyevent")));
}
#[test]
fn two_simultaneous_pairings_have_one_winner() {
    let c = setup();
    let (h, u, code) = host(&c);
    let secret = h
        .active
        .as_ref()
        .unwrap()
        .access
        .lock()
        .unwrap()
        .invite
        .as_ref()
        .unwrap()
        .secret
        .clone();
    let addr = u.clone();
    let t = thread::spawn(move || post(&addr, "pair", "", json!({"token":secret})).0);
    let mut results = [
        post(&u, "pair", "", json!({"code":code})).0,
        t.join().unwrap(),
    ];
    results.sort();
    assert_eq!(results, [200, 410]);
}
