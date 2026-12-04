//! Connecting this computer to a server (or another computer): the same list the web-based app keeps (state.json), the same pairing
//! links and 6-digit codes, and the link the always-on relay reads. A few things better: an address without a scheme is tried as
//! https first, then as plain http on the Hearth port, and a connection can be tested.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn agent(secs: u64) -> ureq::Agent { ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6)).timeout(Duration::from_secs(secs)).build() }
fn s(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
fn pdecode(t: &str) -> String {
    let b = t.as_bytes(); let mut out: Vec<u8> = Vec::new(); let mut i = 0;
    while i < b.len() { if b[i] == b'%' && i + 2 < b.len() + 0 && i + 2 <= b.len() - 1 { if let Ok(v) = u8::from_str_radix(&t[i + 1..i + 3], 16) { out.push(v); i += 3; continue; } } out.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; }
    String::from_utf8_lossy(&out).to_string()
}
fn is_ipv4(h: &str) -> bool { h.split('.').count() == 4 && h.split('.').all(|p| p.parse::<u8>().is_ok()) }
pub fn base_url(host: &str, port: u16, secure: bool) -> String { format!("{}://{}{}", if secure { "https" } else { "http" }, host, if (secure && port == 443) || (!secure && port == 80) { String::new() } else { format!(":{port}") }) }

/// What was typed (a link, an address, an address with a port) as (name, host, port, secure, has an explicit scheme or port, token).
struct Target { name: String, host: String, port: u16, secure: bool, explicit: bool, token: String }
fn parse(name_in: &str, host_in: &str, token_in: &str) -> Result<Target, String> {
    let (mut name, mut host, mut token) = (name_in.trim().to_string(), host_in.trim().to_string(), token_in.trim().to_string());
    if host.to_lowercase().starts_with("hearth://") {   // a pairing link
        let link = host.clone(); let mut url_new = String::new();
        if let Some((_, q)) = link.split_once('?') { for kv in q.split('&') { if let Some((k, v)) = kv.split_once('=') { let v = pdecode(v);
            match k { "token" | "code" | "key" if !v.is_empty() => token = v, "name" if name.is_empty() => name = v, "url" => url_new = v, _ => {} } } } host = url_new; } else { host.clear(); }
    }
    let (mut port, mut secure, mut explicit) = (0u16, false, false);
    let lower = host.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        secure = lower.starts_with("https://"); explicit = true;
        let rest = host[if secure { 8 } else { 7 }..].split('/').next().unwrap_or("").to_string();
        match rest.rsplit_once(':') { Some((h, p)) if p.parse::<u16>().is_ok() => { port = p.parse().unwrap_or(0); host = h.to_string(); } _ => host = rest.clone() }
        if port == 0 { port = if secure { 443 } else { 80 }; }
    } else if let Some((h, p)) = host.rsplit_once(':') { if let Ok(pn) = p.parse::<u16>() { host = h.to_string(); port = pn; explicit = true; } }
    host = host.trim_matches('/').to_string();
    if host.is_empty() || token.is_empty() { return Err("Type the server address and the 6-digit code.".into()); }
    Ok(Target { name, host, port, secure, explicit, token })
}

/// Connects. Returns the name of the server that was added.
pub fn add_machine(dir: &Path, name: &str, host: &str, token: &str) -> Result<String, String> { add_machine_in(dir, name, host, token, true) }
/// `service`: also tell the always-on relay of this computer (it reads ~/.config/hearth-node/link.json).
pub fn add_machine_in(dir: &Path, name: &str, host: &str, token: &str, service: bool) -> Result<String, String> {
    let t = parse(name, host, token)?;
    let mut name = t.name.clone(); let mut token = t.token.clone();
    let code: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    // where to look: what was typed, or (no scheme, no port) https first and then the Hearth port in plain http
    let mut tries: Vec<(u16, bool)> = if t.explicit { vec![(t.port, t.secure)] } else if is_ipv4(&t.host) || t.host == "localhost" || !t.host.contains('.') { vec![(47601, false), (443, true)] } else { vec![(443, true), (47601, false)] };
    let (mut port, mut secure) = tries[0];
    if code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()) {   // the short code from the server: trade it for the real key
        let mut last_err = format!("I could not reach {}. Check the address and your internet.", t.host); let mut done = false;
        for (p, sec) in tries.drain(..) {
            let url = format!("{}/pair", base_url(&t.host, p, sec));
            match agent(15).post(&url).set("Content-Type", "application/json").send_json(json!({"code": code})) {
                Ok(r) => { let j: Value = r.into_json().unwrap_or(json!({})); if s(&j, "token").is_empty() { last_err = if s(&j, "error").is_empty() { "The server did not accept the code.".into() } else { s(&j, "error") }; continue; }
                    token = s(&j, "token"); if name.is_empty() { name = s(&j, "name"); } port = p; secure = sec; done = true; break; }
                Err(ureq::Error::Status(403, _)) => { last_err = "That code is wrong or ran out. Ask the server for a new one (hearth-server code).".into(); done = false; port = p; secure = sec; break; }
                Err(ureq::Error::Status(c, r)) => { let j: Value = r.into_json().unwrap_or(json!({})); last_err = if s(&j, "error").is_empty() { format!("The server said {c}.") } else { s(&j, "error") }; }
                Err(e) => { let m = e.to_string(); last_err = if m.to_lowercase().contains("certificate") || m.to_lowercase().contains("tls") { format!("The secure connection to {} failed ({m}).", t.host) } else { format!("I could not reach {}. Check the address and your internet.", t.host) }; }
            }
        }
        if !done { return Err(last_err); }
    } else {
        // a full key: check that it works
        if let Err(e) = test_at(&t.host, port, secure, &token) { return Err(e); }
    }
    if name.is_empty() { name = t.host.clone(); }
    let m = json!({"id": rand_id(), "name": name, "host": t.host, "port": port, "token": token, "secure": secure, "server": true});
    edit_machines(dir, |l| { l.retain(|x| s(x, "host") != t.host || x.get("port").and_then(|p| p.as_u64()).unwrap_or(0) as u16 != port); l.push(m.clone()); })?;
    write_links(dir, service);
    Ok(name)
}

pub fn remove_machine(dir: &Path, id: &str) { remove_machine_in(dir, id, true) }
pub fn remove_machine_in(dir: &Path, id: &str, service: bool) { let _ = edit_machines(dir, |l| l.retain(|x| s(x, "id") != id)); write_links(dir, service); }

fn rand_id() -> String { let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1); format!("{:08x}", (n ^ (n >> 17)) as u32) }

fn edit_machines(dir: &Path, f: impl FnOnce(&mut Vec<Value>)) -> Result<(), String> {
    let p = dir.join("state.json"); let _ = std::fs::create_dir_all(dir);
    let mut j: Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({"settings": {}, "machines": []}));
    let mut l: Vec<Value> = j.get("machines").and_then(|m| m.as_array()).cloned().unwrap_or_default();
    f(&mut l); j["machines"] = Value::Array(l);
    let tmp = p.with_extension("json.native-tmp");
    std::fs::write(&tmp, j.to_string()).map_err(|e| format!("Could not save the connection: {e}"))?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)); }
    std::fs::rename(&tmp, &p).map_err(|e| format!("Could not save the connection: {e}"))
}

pub fn machines(dir: &Path) -> Vec<Value> { std::fs::read_to_string(dir.join("state.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|j| j.get("machines").and_then(|m| m.as_array()).cloned()).unwrap_or_default() }
/// The server of this computer: the first https one, or the first that was added with a pairing code.
pub fn server(dir: &Path) -> Option<Value> { machines(dir).into_iter().find(|m| (m.get("secure").and_then(|x| x.as_bool()).unwrap_or(false) || m.get("server").and_then(|x| x.as_bool()).unwrap_or(false)) && !s(m, "token").is_empty()) }

/// Tells the relay (the one inside this app and the always-on one) which server to link to.
fn write_links(dir: &Path, service: bool) {
    let text = server(dir).map(|m| { let port = m.get("port").and_then(|p| p.as_u64()).unwrap_or(443) as u16; let sec = m.get("secure").and_then(|x| x.as_bool()).unwrap_or(false);
        json!({"url": base_url(&s(&m, "host"), port, sec), "name": s(&m, "name"), "token": s(&m, "token")}).to_string() }).unwrap_or_default();
    let mut dirs: Vec<PathBuf> = vec![dir.to_path_buf()];
    let svc = hearth_relay::util::home().join(".config/hearth-node"); if service && svc.exists() { dirs.push(svc); }
    for d in dirs { let p = d.join("link.json"); let tmp = d.join("link.json.tmp");
        if std::fs::write(&tmp, &text).is_ok() { #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)); } let _ = std::fs::rename(&tmp, &p); } }
}

fn test_at(host: &str, port: u16, secure: bool, token: &str) -> Result<String, String> {
    let url = format!("{}/status", base_url(host, port, secure));
    match agent(10).get(&url).set("Authorization", &format!("Bearer {token}")).call() {
        Ok(r) => { let j: Value = r.into_json().unwrap_or(json!({})); Ok(s(&j, "version")) }
        Err(ureq::Error::Status(401 | 403, _)) => Err("The server does not accept this key. Pair again with a new code.".into()),
        Err(ureq::Error::Status(c, _)) => Err(format!("The server said {c}.")),
        Err(_) => Err(format!("I could not reach {host}. Check the address and your internet.")),
    }
}
/// A test of a saved connection: the version of the server and how long it took to answer.
pub fn test(m: &Value) -> Value {
    let (host, port, sec) = (s(m, "host"), m.get("port").and_then(|p| p.as_u64()).unwrap_or(443) as u16, m.get("secure").and_then(|x| x.as_bool()).unwrap_or(false));
    let t0 = Instant::now();
    match test_at(&host, port, sec, &s(m, "token")) { Ok(v) => json!({"ok": true, "text": format!("{}{} ms", if v.is_empty() { String::new() } else { format!("Hearth {v} · ") }, t0.elapsed().as_millis())}), Err(e) => json!({"ok": false, "text": e}) }
}

/// Hearth computers on this network (they answer a UDP broadcast): (name, host, port).
pub fn discover() -> Vec<(String, String, u16)> {
    let mut found: Vec<(String, String, u16)> = vec![];
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else { return found };
    let _ = sock.set_broadcast(true); let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = sock.send_to(b"CLAUDE_METER_DISCOVER", "255.255.255.255:47600");
    let end = Instant::now() + Duration::from_millis(1400); let mut buf = [0u8; 1024];
    while Instant::now() < end { if let Ok((n, from)) = sock.recv_from(&mut buf) { if let Ok(o) = serde_json::from_slice::<Value>(&buf[..n]) {
        let host = from.ip().to_string(); found.retain(|f| f.1 != host); let port = o.get("port").and_then(|p| p.as_u64()).filter(|p| *p > 0).unwrap_or(47601) as u16;
        found.push((if s(&o, "name").is_empty() { host.clone() } else { s(&o, "name") }, host, port)); } } }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    fn fake_server() -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || { for st in l.incoming() { let Ok(mut st) = st else { break }; let mut data: Vec<u8> = vec![]; let mut buf = [0u8; 2048]; loop { let n = st.read(&mut buf).unwrap_or(0); if n == 0 { break; } data.extend_from_slice(&buf[..n]); let txt = String::from_utf8_lossy(&data).to_string(); if let Some(i) = txt.find("\r\n\r\n") { let cl = txt.to_lowercase().split("content-length:").nth(1).and_then(|x| x.split("\r\n").next()).and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(0); if txt.len() >= i + 4 + cl { break; } } } let req = String::from_utf8_lossy(&data).to_string();
            let body = if req.starts_with("POST /pair") { if req.contains("123456") { r#"{"token":"secret-key","name":"Friend"}"#.to_string() } else { r#"{"error":"bad"}"#.to_string() } } else if req.contains("secret-key") { r#"{"version":"1.2.3"}"#.to_string() } else { r#"{"error":"no"}"#.to_string() };
            let code = if req.starts_with("POST /pair") && !req.contains("123456") { "403 Forbidden" } else if req.starts_with("GET /status") && !req.contains("secret-key") { "401 Unauthorized" } else { "200 OK" };
            let _ = st.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes()); } });
        port
    }
    /// Only ever touches its own folder under the temp dir: the real link of this computer is left alone (service = false).
    #[test]
    fn pairs_with_a_code_and_a_link() {
        let port = fake_server(); let dir = std::env::temp_dir().join(format!("hn-conn-test-{port}"));
        let e = add_machine_in(&dir, "", &format!("http://127.0.0.1:{port}"), "000000", false).unwrap_err(); assert!(e.contains("wrong"), "{e}");
        let name = add_machine_in(&dir, "", &format!("http://127.0.0.1:{port}/"), "123 456", false).unwrap(); assert_eq!(name, "Friend");
        let m = machines(&dir); assert_eq!(m.len(), 1); assert_eq!(s(&m[0], "token"), "secret-key");
        let link: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("link.json")).unwrap()).unwrap(); assert_eq!(s(&link, "token"), "secret-key"); assert!(s(&link, "url").starts_with("http://127.0.0.1:"));
        assert!(test(&m[0])["ok"].as_bool().unwrap());
        let lk = format!("hearth://pair?url=http%3A%2F%2F127.0.0.1%3A{port}&token=secret-key&name=Linked");
        assert_eq!(add_machine_in(&dir, "", &lk, "", false).unwrap(), "Linked");
        let _ = std::fs::remove_file(dir.join("state.json")); let _ = std::fs::remove_file(dir.join("link.json"));
    }
}
