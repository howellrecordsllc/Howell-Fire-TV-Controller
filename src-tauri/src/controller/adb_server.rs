// Local ADB supervision. Only a child handle obtained from our own spawn
// carries ownership. A port number, PID or TV session is never proof of it.
use super::*;
use std::{
    io::{self, Write},
    net::{SocketAddr, TcpStream},
};
pub(super) const APPROVAL: &str =
    "Disconnected. On the TV, allow USB debugging for this PC (tick Always allow), then reconnect.";
const STUCK: &str = "Disconnected. The ADB server on this PC is not responding. Windows networking may be stuck: restart the PC (choose Restart, not Shut down), then reconnect.";
const START_FAILED: &str =
    "Disconnected. The local ADB server could not start. Check Set up ADB and reconnect.";
const CONNECT: Duration = Duration::from_secs(3);
const IO: Duration = Duration::from_millis(1500);
const START: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
enum State {
    Ready,
    Absent,
    Stuck,
}

pub(super) fn needs_approval(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("unauthorized") || lower.contains("failed to authenticate")
}

fn probe(addr: SocketAddr, deadline: Instant, version: Option<&mut u32>) -> State {
    let budget = |end: Instant| end.saturating_duration_since(Instant::now());
    let mut stream = match TcpStream::connect_timeout(&addr, CONNECT.min(budget(deadline))) {
        Ok(stream) => stream,
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => return State::Absent,
        Err(_) => return State::Stuck,
    };
    // One deadline across reads: a partial or trickled response cannot reset it.
    let end = deadline.min(Instant::now() + IO);
    let exchange = || -> io::Result<bool> {
        stream.set_write_timeout(Some(budget(end)))?;
        stream.write_all(b"000chost:version")?;
        let mut read = |mut buf: &mut [u8]| -> io::Result<()> {
            while !buf.is_empty() {
                stream.set_read_timeout(Some(budget(end)))?;
                let n = stream.read(buf)?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                buf = &mut buf[n..];
            }
            Ok(())
        };
        let mut status = [0; 4];
        read(&mut status)?;
        if &status != b"OKAY" {
            return Ok(false);
        }
        if let Some(protocol) = version {
            let mut body = [0; 8];
            read(&mut body)?;
            if &body[..4] != b"0004" {
                return Ok(false);
            }
            let Some(v) = std::str::from_utf8(&body[4..])
                .ok()
                .and_then(|s| u32::from_str_radix(s, 16).ok())
            else {
                return Ok(false);
            };
            *protocol = v;
        }
        Ok(true)
    };
    if exchange().unwrap_or(false) {
        State::Ready
    } else {
        State::Stuck
    }
}

// A private non-inheritable handle lets Windows clean up even if Drop never runs.
#[cfg(windows)]
fn tie_to_app(child: &std::process::Child) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: no shared name or inherited handle. OwnedHandle closes the new
    // handle exactly once. Child and limits stay alive across both API calls.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}
impl Adb {
    fn address(&self) -> SocketAddr {
        #[cfg(test)]
        if let Some(port) = self.test_port {
            return (Ipv4Addr::LOCALHOST, port).into();
        }
        (Ipv4Addr::LOCALHOST, 5037).into()
    }
    fn probe(&self) -> State {
        probe(self.address(), Instant::now() + CONNECT + IO, None)
    }
    pub(super) fn timeout_message(&self, version: bool) -> String {
        if version {
            return "ADB setup needed. Checking adb.exe timed out. Choose a working copy of Platform Tools.".into();
        }
        if self.probe() != State::Ready {
            STUCK.into()
        } else {
            "Disconnected. ADB timed out. Check the TV and reconnect. No command was retried."
                .into()
        }
    }
    pub(super) fn stop_owned(&mut self) {
        self.server_ok = false;
        if let Some(mut child) = self.server.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        #[cfg(windows)]
        {
            self.job = None;
        }
    }
    fn spawn_server(&mut self) -> Result<(), String> {
        let child = self.command()?.args(["nodaemon", "server"])
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn()
            .map_err(|e|format!("ADB setup needed. Could not start adb.exe ({e}). Check the Platform Tools folder."))?;
        self.server = Some(child);
        #[cfg(windows)]
        {
            match tie_to_app(self.server.as_ref().unwrap()) {
                Ok(job) => self.job = Some(job),
                Err(_) => {
                    self.stop_owned();
                    return Err("Disconnected. Windows could not manage the local ADB server. Start ADB separately and reconnect.".into());
                }
            }
        }
        Ok(())
    }
    fn child_alive(&mut self) -> bool {
        match self.server.as_mut().map(|child| child.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.stop_owned();
                false
            }
            None => false,
        }
    }
    // ADB clients may replace a server running a different protocol. Compare the
    // peer's version before allowing a client to talk to another program's ADB.
    fn check_shared(&mut self, protocol: u32) -> Result<(), String> {
        if self.client_protocol.is_none() {
            let output = self.run_once(&["version"])?;
            self.client_protocol = output.lines().find_map(|line| {
                line.trim()
                    .strip_prefix("Android Debug Bridge version 1.0.")?
                    .trim()
                    .parse()
                    .ok()
            });
        }
        if self.client_protocol != Some(protocol) {
            return Err("Disconnected. Another program is using a different ADB version. Choose its adb.exe under Set up ADB, then reconnect.".into());
        }
        Ok(())
    }
    pub(super) fn ensure_server(&mut self, connecting: bool) -> Result<(), String> {
        // A live owned server has a cheap process check on each keypress.
        // Shared servers have no child handle, so check before using one.
        let ours = self.child_alive();
        if ours && self.server_ok && !connecting {
            return Ok(());
        }
        self.server_ok = false;
        let mut protocol = 0;
        match probe(
            self.address(),
            Instant::now() + CONNECT + IO,
            (!ours).then_some(&mut protocol),
        ) {
            State::Ready => {
                if !ours {
                    self.check_shared(protocol)?
                }
                self.server_ok = true;
                return Ok(());
            }
            State::Stuck => return Err(STUCK.into()),
            State::Absent => {}
        }
        if ours {
            self.stop_owned()
        }
        self.spawn_server()?;
        let deadline = Instant::now() + START;
        // Give the process a short head start before the first Windows connect.
        while Instant::now() < deadline {
            thread::sleep(
                Duration::from_millis(80).min(deadline.saturating_duration_since(Instant::now())),
            );
            let alive = self.child_alive();
            if probe(self.address(), deadline, Some(&mut protocol)) == State::Ready {
                if !alive || !self.child_alive() {
                    self.check_shared(protocol)?;
                }
                if !connecting {
                    return Err("Disconnected. ADB restarted on this PC. Reconnect and verify the TV. No command was retried.".into());
                }
                // A different server can win the race for the port.
                self.server_ok = true;
                return Ok(());
            }
            if !alive {
                return Err(START_FAILED.into());
            }
        }
        self.stop_owned();
        Err(STUCK.into())
    }
}
impl Drop for Adb {
    fn drop(&mut self) {
        self.stop_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    fn listen() -> TcpListener {
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()
    }
    fn client(listener: &TcpListener) -> Adb {
        let mut a = Adb::default();
        a.test_port = Some(listener.local_addr().unwrap().port());
        a
    }
    fn reply(listener: TcpListener, msg: &'static [u8]) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut request = [0; 16];
            stream.read_exact(&mut request).unwrap();
            assert_eq!(&request, b"000chost:version");
            stream.write_all(msg).unwrap();
        })
    }
    #[test]
    fn ready_is_borrowed_and_survives_drop() {
        let listener = listen();
        let mut a = client(&listener);
        a.client_protocol = Some(41);
        let server = reply(listener.try_clone().unwrap(), b"OKAY00040029");
        a.ensure_server(true).unwrap();
        assert!(a.server.is_none() && a.server_ok);
        drop(a);
        server.join().unwrap();
        let b = client(&listener);
        let server = reply(listener, b"OKAY");
        assert!(b.timeout_message(false).contains("Check the TV"));
        server.join().unwrap();
    }
    #[test]
    fn refused_is_absent_and_timeout_is_local() {
        let l = listen();
        let a = client(&l);
        drop(l);
        assert_eq!(a.probe(), State::Absent);
        assert_eq!(a.timeout_message(false), STUCK);
    }
    #[test]
    fn mismatched_shared_server_is_left_alone() {
        let l = listen();
        let mut a = client(&l);
        a.client_protocol = Some(41);
        let responder = reply(l.try_clone().unwrap(), b"OKAY00040028");
        assert!(a
            .ensure_server(true)
            .unwrap_err()
            .contains("different ADB version"));
        responder.join().unwrap();
        assert!(a.server.is_none());
        let responder = reply(l, b"OKAY00040028");
        assert_eq!(a.probe(), State::Ready);
        responder.join().unwrap();
    }
    #[test]
    fn wrong_reply_does_not_launch_a_second_server() {
        let l = listen();
        let mut a = client(&l);
        let server = reply(l, b"FAIL");
        assert_eq!(a.ensure_server(true).unwrap_err(), STUCK);
        assert!(a.server.is_none() && !a.server_ok);
        server.join().unwrap();
    }
    #[test]
    fn silent_listener_is_bounded() {
        let l = listen();
        let a = client(&l);
        let time = Instant::now();
        // Keep the listening socket open without ever answering.
        assert_eq!(a.probe(), State::Stuck);
        assert!(time.elapsed() < Duration::from_secs(6));
    }
    #[test]
    fn approval_messages() {
        for s in [
            "error: device unauthorized.",
            "failed to authenticate to 10.0.0.3:5555",
            "FAILED TO AUTHENTICATE",
        ] {
            assert!(needs_approval(s))
        }
        assert!(!needs_approval("failed to connect"));
        assert!(!needs_approval("already connected"));
        assert!(APPROVAL.starts_with("Disconnected."));
        assert!(STUCK.starts_with("Disconnected."));
    }
    // Isolated fake executable, no installed ADB and no port 5037 access.
    #[cfg(unix)]
    #[test]
    fn owned_server_switch_exit_recovery_and_no_replay() {
        use std::os::unix::fs::PermissionsExt;
        let l = listen();
        let mut adb = client(&l);
        let port = adb.address().port();
        let dir = env::temp_dir().join(format!("howell-adb-life-{}-{port}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("adb.exe");
        let fake = r#"#!/usr/bin/env python3
import os,sys,socket
from pathlib import Path
p=Path(__file__).parent
args=sys.argv[1:]
assert not any(k in os.environ for k in ['ANDROID_SERIAL','ADB_SERVER_SOCKET','ANDROID_ADB_SERVER_ADDRESS','ANDROID_ADB_SERVER_PORT'])
with (p/'log').open('a') as log: print(' '.join(args),file=log)
if args==['version']:
    print('Android Debug Bridge version 1.0.41')
elif args==['nodaemon','server']:
    with socket.socket() as sock:
        sock.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
        sock.bind(('127.0.0.1',PORT_NUMBER))
        sock.listen()
        sock.settimeout(30)
        while True:
            with sock.accept()[0] as conn:
                if conn.recv(16,socket.MSG_WAITALL)==b'000chost:version':
                    conn.sendall(b'OKAY00040029')
elif args[0]=='connect':
    print('failed to authenticate to test',file=sys.stderr)
elif args[0]=='unauth':
    print('device unauthorized')
    sys.exit(1)
else:
    print('Sent')
"#;
        fs::write(&exe, fake.replace("PORT_NUMBER", &port.to_string())).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        adb.path = Some(exe.clone());
        adb.run(&["version"]).unwrap();
        assert!(!adb.server_ok && adb.server.is_none());
        drop(l);
        assert_eq!(adb.run(&["connect", "test"]).unwrap_err(), APPROVAL);
        assert!(!adb.server_ok);
        assert_eq!(adb.run(&["unauth"]).unwrap_err(), APPROVAL);
        assert!(!adb.server_ok);
        let first = adb.server.as_mut().unwrap();
        let id = first.id();
        first.kill().unwrap();
        first.wait().unwrap();
        let start = Instant::now();
        assert!(adb.run(&["right"]).unwrap_err().contains("ADB restarted"));
        assert_eq!(adb.run(&["connect", "test"]).unwrap_err(), APPROVAL);
        assert!(start.elapsed() < Duration::from_secs(15));
        assert_ne!(adb.server.as_ref().unwrap().id(), id);
        let mut c = Controller::new(dir.join("rooms.json"), adb);
        c.adb.candidates.push(exe);
        c.tools("adb_use", "0", 0).unwrap();
        assert!(c.adb.server.is_none());
        let mut check = Adb::default();
        check.test_port = Some(port);
        assert_eq!(check.probe(), State::Absent);
        c.adb.test_port = Some(port);
        assert_eq!(c.adb.run(&["connect", "test"]).unwrap_err(), APPROVAL);
        assert_eq!(check.probe(), State::Ready);
        drop(c);
        assert_eq!(check.probe(), State::Absent);
        let log = fs::read_to_string(dir.join("log")).unwrap();
        assert_eq!(log.lines().filter(|s| *s == "right").count(), 0);
        assert_eq!(log.lines().filter(|s| *s == "nodaemon server").count(), 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
