use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
static COUNT: AtomicUsize = AtomicUsize::new(0);
pub(super) const BED: &str = "192.168.50.20";
pub(super) const DEN: &str = "192.168.50.21";
const FIXTURE:&str="package:com.amazon.firetv.youtube\npackage:com.amazon.tv.launcher\npackage:dev.example.howell\nHR_TV\n1 activities found:\n  com.amazon.firetv.youtube/.Launch\nbad.package/.No\nHR_STD\ncom.amazon.firetv.youtube/.Other\nHR_HOME\ncom.amazon.tv.launcher/.Home\nHR_DONE";
#[derive(Default)]
pub(super) struct Fake {
    pub(super) args: Vec<Vec<String>>,
    pub(super) swap: bool,
    pub(super) offline: bool,
    pub(super) model_changed: bool,
    alias: bool,
}
impl Transport for Fake {
    fn run(&mut self, args: &[&str]) -> Answer {
        self.args.push(args.iter().map(|v| v.to_string()).collect());
        if self.offline {
            return Err(ADB_ERROR.into());
        }
        if args[0] == "connect" {
            return Ok(format!("connected to {}\n", args[1]));
        }
        assert_eq!(args[0], "-s");
        assert_eq!(args[2], "shell");
        let is_bed = args[1] == "192.168.50.20:5555" || self.alias;
        let serial = if is_bed { "BEDROOM123" } else { "LOUNGE456" };
        if args[3] == IDENTIFY {
            return Ok(format!(
                "AFTSSS\r\n{}\r\n\r\nx\r\n",
                if self.model_changed {
                    "OTHER0000"
                } else {
                    serial
                }
            ));
        }
        assert!(args[3].contains("getprop ro.product.model"));
        assert!(args[3].contains("getprop ro.serialno"));
        if self.swap || !args[3].contains(serial) {
            return Ok("HR_MISMATCH\n".into());
        }
        if args[3].contains("pm list packages") {
            return Ok(format!("HR_VERIFIED\n{FIXTURE}"));
        }
        if args[3].contains("dumpsys") {
            return Ok("HR_VERIFIED\nmResumedActivity: ActivityRecord{abcd u0 dev.example.howell/.Welcome t14}\n".into());
        }
        Ok("HR_VERIFIED\nHR_SENT\n".to_string())
    }
}
pub(super) fn fresh() -> Controller<Fake> {
    let path = env::temp_dir()
        .join(format!(
            "howell-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        ))
        .join("rooms.json");
    Controller::new(path, Fake::default())
}
pub(super) fn pair(c: &mut Controller<Fake>, r: usize, ip: &str) -> Value {
    let s = c.dispatch(r, ip, "inspect", "").unwrap();
    c.dispatch(r, ip, "approve", s["ticket"].as_str().unwrap())
        .unwrap()
}
pub(super) fn clean(c: Controller<Fake>) {
    let _ = fs::remove_dir_all(c.file.parent().unwrap());
}
#[test]
fn bedroom_right_waits_for_approval_and_has_one_target() {
    let mut c = fresh();
    assert!(c.dispatch(0, BED, "key", "right").is_err());
    assert!(c.adb.args.is_empty());
    let j = c.dispatch(0, BED, "inspect", "").unwrap();
    assert_eq!(j["kind"], "Serial");
    assert_eq!(c.adb.args.len(), 2);
    assert!(c.dispatch(0, BED, "key", "right").is_err());
    pair(&mut c, 0, BED);
    pair(&mut c, 1, DEN);
    c.adb.args.clear();
    c.dispatch(0, BED, "key", "right").unwrap();
    assert_eq!(c.adb.args.len(), 1);
    assert_eq!(c.adb.args[0][1], "192.168.50.20:5555");
    assert_eq!(c.adb.args[0][3].matches("input keyevent 22").count(), 1);
    assert!(c.dispatch(0, DEN, "key", "right").is_err());
    assert_eq!(c.adb.args.len(), 1);
    c.dispatch(1, DEN, "key", "left").unwrap();
    assert_eq!(c.adb.args[1][1], "192.168.50.21:5555");
    clean(c)
}
#[test]
fn cannot_rebind_same_tv_or_use_stale_address() {
    let mut c = fresh();
    pair(&mut c, 0, BED);
    c.adb.alias = true;
    assert!(c.dispatch(1, DEN, "inspect", "").is_err());
    assert!(c.dispatch(1, BED, "inspect", "").is_err());
    c.adb.swap = true;
    assert_eq!(c.dispatch(0, BED, "key", "right").unwrap_err(), WRONG);
    let n = c.adb.args.len();
    assert!(c.dispatch(0, BED, "key", "right").is_err());
    assert_eq!(n, c.adb.args.len());
    c.adb.model_changed = true;
    assert_eq!(c.dispatch(0, BED, "inspect", "").unwrap_err(), WRONG);
    clean(c)
}
#[test]
fn actual_components_required_and_rechecked() {
    let mut c = fresh();
    let r = pair(&mut c, 0, BED);
    assert_eq!(r["homes"], json!([false, true]));
    assert!(c.dispatch(0, BED, "home", "0").is_err());
    assert!(c.dispatch(0, BED, "launch", "bad.package").is_err());
    c.dispatch(0, BED, "launch", "com.amazon.firetv.youtube")
        .unwrap();
    assert!(c.adb.args.last().unwrap()[3].contains("com.amazon.firetv.youtube/.Launch"));
    c.dispatch(0, BED, "capture", "").unwrap();
    c.dispatch(0, BED, "link", "0").unwrap();
    c.dispatch(0, BED, "home", "0").unwrap();
    assert!(c.adb.args.last().unwrap()[3].contains("dev.example.howell/.Welcome"));
    c.dispatch(0, BED, "home", "1").unwrap();
    assert!(c.adb.args.last().unwrap()[3].contains("com.amazon.tv.launcher/.Home"));
    assert!(!fs::read_to_string(&c.file).unwrap().contains("BEDROOM123"));
    let mut c = Controller::new(c.file, Fake::default());
    assert!(c.dispatch(0, BED, "home", "0").is_err());
    assert_eq!(pair(&mut c, 0, BED)["homes"], json!([true, true]));
    clean(c)
}
#[test]
fn input_and_media_allowlist() {
    let mut c = fresh();
    pair(&mut c, 0, BED);
    let events = [
        ("power", 26),
        ("right", 22),
        ("left", 21),
        ("up", 19),
        ("down", 20),
        ("select", 23),
        ("back", 4),
        ("menu", 82),
        ("play", 85),
        ("forward", 90),
        ("rewind", 89),
        ("chup", 166),
        ("chdown", 167),
        ("guide", 172),
    ];
    for (name, code) in events {
        c.dispatch(0, BED, "key", name).unwrap();
        assert!(c.adb.args.last().unwrap()[3].contains(&format!("input keyevent {code} ")));
    }
    c.dispatch(0, BED, "digits", "38").unwrap();
    assert!(c.adb.args.last().unwrap()[3].contains("input keyevent 10 15 66 "));
    let count = c.adb.args.len();
    for (op, arg) in [
        ("digits", "13a"),
        ("text", "abc' && exit"),
        ("text", "%s"),
        ("key", "not_a_key"),
        ("launch", "invalid;id"),
        ("any", "value"),
    ] {
        assert!(c.dispatch(0, BED, op, arg).is_err())
    }
    assert_eq!(count, c.adb.args.len());
    clean(c)
}
#[test]
fn addresses_and_identifiers_fail_closed() {
    for s in [
        "8.8.8.8",
        "localhost",
        "127.0.0.1",
        "10.0.1.255",
        "::1",
        "192.168.0.2:5555",
        "192.168.1.1\n",
        "172.32.1.1",
    ] {
        assert!(endpoint(s).is_err())
    }
    assert!(endpoint("172.16.3.3").is_ok());
    assert!(Device::read("android\nSERIAL999\n").is_err());
    assert!(Device::read("AFTSSS\nunknown\n\nnull").is_err());
    assert_eq!(Device::read("AFTSSS\n\n\nabcc1122").unwrap().source, 2);
    assert!(component("com.app/.Main;quit").is_none());
    assert!(component("com.app/.Main$Inner").is_some());
    assert!(outputs_ok("Error: invalid activity\nHR_SENT").is_err());
}
#[test]
fn mismatched_device_never_executes_action_inside_guard() {
    let d = Device::read("AFTSSS\nREAL123456").unwrap();
    for serial in ["REAL123456", "FAKE123456"] {
        let code=format!("getprop() {{ if [ \"$1\" = ro.product.model ]; then echo AFTSSS; else echo {}; fi; }}; {}",serial,d.guarded("echo APPLIED"));
        let out = Command::new("sh").args(["-c", &code]).output().unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().contains("APPLIED"),
            serial == "REAL123456"
        );
    }
}

#[test]
fn startup_has_no_sample_ips_and_preserves_a_paired_room() {
    let mut c = fresh();
    let initial = c.dispatch(0, "", "startup", "").unwrap();
    assert_eq!(
        initial,
        json!([{"ip":"","bound":false},{"ip":"","bound":false}])
    );
    assert!(c.adb.args.is_empty());
    pair(&mut c, 0, BED);
    let mut updated = Controller::new(c.file.clone(), Fake::default());
    let rooms = updated.dispatch(0, "", "startup", "").unwrap();
    assert_eq!(
        rooms,
        json!([{"ip":BED,"bound":true},{"ip":"","bound":false}])
    );
    assert!(updated.dispatch(0, BED, "key", "right").is_err());
    assert!(updated.adb.args.is_empty());
    clean(updated);
}

#[test]
fn deferred_actions_never_call_adb_or_drop_a_paired_session() {
    let mut c = fresh();
    pair(&mut c, 0, BED);
    pair(&mut c, 1, DEN);
    c.adb.args.clear();
    for _ in 0..25 {
        for disabled in ["plus", "minus", "mute", "type", "mic"] {
            assert_eq!(key_code(disabled), None);
            assert_eq!(
                c.dispatch(0, BED, "key", disabled).unwrap_err(),
                "Coming soon"
            );
        }
        assert_eq!(
            c.dispatch(1, DEN, "text", "ordinary query").unwrap_err(),
            "Coming soon"
        );
    }
    for raw in ["24", "25", "164", "volumeup", "volumedown"] {
        assert!(c.dispatch(0, BED, "key", raw).is_err());
    }
    assert!(c.adb.args.is_empty());
    c.dispatch(0, BED, "key", "right").unwrap();
    c.dispatch(1, DEN, "key", "play").unwrap();
    assert_eq!(c.adb.args.len(), 2);
    assert_eq!(c.adb.args[0][1], format!("{BED}:5555"));
    assert!(c.adb.args[0][3].contains("input keyevent 22 "));
    assert_eq!(c.adb.args[1][1], format!("{DEN}:5555"));
    assert!(c.adb.args[1][3].contains("input keyevent 85 "));
    clean(c);
}
