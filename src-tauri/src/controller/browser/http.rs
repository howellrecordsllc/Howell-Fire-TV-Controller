use super::*;
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::atomic::{AtomicUsize, Ordering},
};
type Shared = Arc<Mutex<Access>>;
pub(super) fn serve<T: Transport + Send + 'static>(
    listener: TcpListener,
    net: lan::Network,
    a: Shared,
    c: Remote<T>,
) {
    let count = Arc::new(AtomicUsize::new(0));
    while a.lock().is_ok_and(|v| v.on) {
        let Ok((mut s, peer)) = listener.accept() else {
            thread::sleep(Duration::from_millis(12));
            continue;
        };
        let std::net::IpAddr::V4(ip) = peer.ip() else {
            continue;
        };
        if !net.allows(ip) || count.load(Ordering::Relaxed) >= 16 {
            continue;
        }
        let (a, c, n) = (a.clone(), c.clone(), count.clone());
        count.fetch_add(1, Ordering::Relaxed);
        if thread::Builder::new()
            .spawn(move || {
                if s.set_nonblocking(false).is_ok()
                    && s.set_write_timeout(Some(Duration::from_secs(3))).is_ok()
                {
                    if let Err((code, msg)) = handle(&mut s, ip, &a, &c) {
                        send(
                            &mut s,
                            code,
                            "application/json",
                            json!({"error":msg}).to_string().as_bytes(),
                        );
                    }
                }
                n.fetch_sub(1, Ordering::Relaxed);
            })
            .is_err()
        {
            count.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
fn send(s: &mut TcpStream, status: u16, mime: &str, data: &[u8]) {
    let headers=format!("HTTP/1.1 {status} {}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\r\n",if status==200{"OK"}else{"Error"},data.len());
    let _ = s
        .write_all(headers.as_bytes())
        .and_then(|_| s.write_all(data));
}
const BAD: (u16, &str) = (400, "Invalid request.");
const AUTH: (u16, &str) = (401, DENIED);
fn handle<T: Transport>(
    s: &mut TcpStream,
    ip: Ipv4Addr,
    a: &Shared,
    c: &Remote<T>,
) -> Result<(), (u16, &'static str)> {
    let start = Instant::now();
    let mut read = |buf: &mut [u8]| {
        let t = Duration::from_secs(3)
            .checked_sub(start.elapsed())
            .ok_or(BAD)?;
        s.set_read_timeout(Some(t)).map_err(|_| BAD)?;
        s.read(buf).ok().filter(|n| *n > 0).ok_or(BAD)
    };
    let mut buf = [0; 8192];
    let mut len = 0;
    while !buf[..len].windows(4).any(|w| w == b"\r\n\r\n") {
        len += read(&mut buf[len..])?;
    }
    let mut h = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut h);
    let httparse::Status::Complete(end) = req.parse(&buf[..len]).map_err(|_| BAD)? else {
        return Err(BAD);
    };
    let header = |name: &str| {
        let mut vals = req
            .headers
            .iter()
            .filter(|v| v.name.eq_ignore_ascii_case(name));
        let v = std::str::from_utf8(vals.next().map_or(&[][..], |v| v.value)).map_err(|_| BAD)?;
        if vals.next().is_some() {
            return Err(BAD);
        }
        Ok(v)
    };
    let url = a.lock().map_err(|_| AUTH)?.url.clone();
    if header("host")? != &url[7..] || !header("transfer-encoding")?.is_empty() {
        return Err(BAD);
    }
    let path = req.path.ok_or(BAD)?;
    macro_rules! asset {
        ($typ:expr,$filename:literal) => {
            send(
                s,
                200,
                $typ,
                include_bytes!(concat!("../../../../browser/", $filename)),
            )
        };
    }
    if req.method == Some("GET") {
        match path {
            "/" => asset!("text/html; charset=utf-8", "index.html"),
            "/remote.css" => asset!("text/css", "remote.css"),
            "/remote.js" => asset!("text/javascript", "remote.js"),
            "/mark.png" => asset!("image/png", "mark.png"),
            _ => return Err((404, "Unavailable.")),
        }
        return Ok(());
    }
    if req.method != Some("POST")
        || header("origin")? != url
        || header("content-type")? != "application/json"
    {
        return Err((403, "Use the local address on the PC."));
    }
    let size: usize = header("content-length")?.parse().map_err(|_| BAD)?;
    if size > 1024 || len - end > size {
        return Err(BAD);
    }
    let mut body = vec![0; size];
    let mut pos = len - end;
    body[..pos].copy_from_slice(&buf[end..len]);
    while pos < size {
        pos += read(&mut body[pos..])?
    }
    let lock = || a.lock().map_err(|_| AUTH);
    let result = if path == "/pair" {
        let mut access = lock()?;
        let agent = header("user-agent")?;
        let pair: Pair = serde_json::from_slice(&body).map_err(|_| BAD)?;
        let reply = access.pair(ip, pair)?;
        if let Some(b) = access.clients.get_mut(reply["session"].as_str().unwrap()) {
            b.kind = if agent.contains("iPhone") {
                "iPhone"
            } else if agent.contains("Android") {
                "Android"
            } else if agent.contains("iPad") {
                "iPad"
            } else {
                "Browser"
            };
        }
        reply
    } else {
        let key = header("authorization")?
            .strip_prefix("Bearer ")
            .ok_or(AUTH)?;
        lock()?.auth(key, ip)?;
        if path == "/leave" {
            lock()?.clients.remove(key);
            send(s, 200, "application/json", b"{}");
            return Ok(());
        }
        if path == "/catalog" {
            asset!("application/json", "catalog.json");
            return Ok(());
        }
        let mut ctrl = c.try_lock().map_err(|_| (503, BUSY))?;
        match path {
            "/state" => {}
            "/press" => {
                let press: Press = serde_json::from_slice(&body).map_err(|_| BAD)?;
                let i = {
                    let mut access = lock()?;
                    if !access.auth(key, ip)?.consume(&press.pass) {
                        return Err((412, "Press expired. Try again."));
                    }
                    access.sync(&ctrl);
                    access
                        .bindings
                        .iter()
                        .position(|b| !b.id.is_empty() && b.id == press.room)
                        .ok_or((409, "Room changed. Choose a room again."))?
                };
                ctrl.web_action(i, press)?;
            }
            _ => return Err(BAD),
        }
        lock()?.snapshot(&ctrl, key, ip)?
    };
    send(s, 200, "application/json", result.to_string().as_bytes());
    Ok(())
}
