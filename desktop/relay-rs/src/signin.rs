//! Logging in to Claude, and putting Claude Code on this computer, without a terminal. Claude Code does the work: it gives a page to open,
//! and takes the code from that page (or notices by itself when the page was opened on this same computer).
use crate::relay::*;
use crate::util::*;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
struct Flow { kind: &'static str, state: &'static str, url: String, error: String, pid: u32, n: u64 }
static FLOW: Mutex<Option<Flow>> = Mutex::new(None);
static INPUT: Mutex<Option<std::process::ChildStdin>> = Mutex::new(None);
static EXPIRED: AtomicBool = AtomicBool::new(false);
const PATIENCE: Duration = Duration::from_secs(15 * 60);

/// Claude refused the login of this computer, or took it.
pub fn note(ok: bool) { EXPIRED.store(!ok, Relaxed); }
/// What is missing before Claude can work here: "install", "login" or nothing.
pub fn need(r: &Relay) -> &'static str { if find_claude().is_none() { "install" } else if r.api_key().is_none() && (EXPIRED.load(Relaxed) || !crate::login::any()) { "login" } else { "" } }

fn flow(n: u64, f: impl FnOnce(&mut Flow)) { if let Some(x) = FLOW.lock().unwrap().as_mut().filter(|x| x.n == n) { f(x); } }
pub fn state(r: &Relay) -> Value {
    let f = FLOW.lock().unwrap().clone().unwrap_or_default();
    json!({"need": need(r), "name": r.name(), "kind": f.kind, "state": f.state, "url": f.url, "error": f.error})
}
/// Only a page of Anthropic is ever opened.
pub fn good_url(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or("").to_lowercase();
    !host.contains('@') && ["claude.ai", "claude.com", "anthropic.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}
/// The code from the page: one line, nothing strange in it.
pub fn good_code(c: &str) -> bool { (6..=2000).contains(&c.len()) && c.chars().all(|x| x.is_ascii_alphanumeric() || "#-_.~=+/%".contains(x)) }

fn stop_old() { let old = FLOW.lock().unwrap().take(); INPUT.lock().unwrap().take(); if let Some(f) = old { if f.pid > 0 && (f.state == "waiting" || f.state == "starting" || f.state == "busy") { crate::jobs::kill_tree(Some(f.pid), false); } } }
pub fn cancel() { stop_old(); }

/// Begins a login. `here`: the page may open on this computer itself.
pub fn login(r: &Arc<Relay>, here: bool) -> Result<(), String> {
    let claude = find_claude().ok_or("Claude Code is not on this computer yet.")?;
    let args = ["auth", "login"].map(String::from);
    let mut c = if cfg!(windows) && (claude.to_lowercase().ends_with(".cmd") || claude.to_lowercase().ends_with(".bat")) { let mut c = cmd("cmd"); c.arg("/C").arg(&claude); c } else if std::env::var("FLATPAK_ID").is_ok() { let mut c = cmd("flatpak-spawn"); c.args(["--host", "claude"]); c } else { cmd(&claude) };
    c.args(args); for (k, _) in std::env::vars() { if crate::login::leftover(&k) { c.env_remove(&k); } }
    c.env_remove("ANTHROPIC_API_KEY"); if !here { c.env("BROWSER", "true"); }   // you open the page on your own device
    run(r, "login", c)
}
/// Puts Claude Code on this computer with Anthropic's own installer.
pub fn install(r: &Arc<Relay>) -> Result<(), String> {
    if find_claude().is_some() { return Err("Claude Code is already here.".into()); }
    if std::env::var("FLATPAK_ID").is_ok() { return Err("Hearth cannot install it from inside Flatpak. Follow the steps on claude.com/claude-code.".into()); }
    let c = if cfg!(windows) { let mut c = cmd("powershell"); c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", "irm https://claude.ai/install.ps1 | iex"]); c }
        else { let mut c = cmd("bash"); c.args(["-c", "set -o pipefail; curl -fsSL https://claude.ai/install.sh | bash"]); c };
    run(r, "install", c)
}
fn run(r: &Arc<Relay>, kind: &'static str, mut c: std::process::Command) -> Result<(), String> {
    stop_old();
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); let n = N.fetch_add(1, Relaxed);
    c.current_dir(home()).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut p = c.spawn().map_err(|e| format!("That could not be started: {e}"))?;
    *INPUT.lock().unwrap() = p.stdin.take();
    *FLOW.lock().unwrap() = Some(Flow { kind, state: if kind == "login" { "starting" } else { "busy" }, pid: p.id(), n, ..Default::default() });
    let errs: Arc<Mutex<String>> = Default::default();
    if let Some(mut e) = p.stderr.take() { let errs = errs.clone(); std::thread::spawn(move || { let mut b = [0u8; 2048]; while let Ok(k) = e.read(&mut b) { if k == 0 { break; } let mut g = errs.lock().unwrap(); g.push_str(&String::from_utf8_lossy(&b[..k])); let l = g.len(); if l > 6000 { let cut = (l - 4000..l).find(|i| g.is_char_boundary(*i)).unwrap_or(l); g.drain(..cut); } } }); }
    if let Some(o) = p.stdout.take() { std::thread::spawn(move || { for l in std::io::BufReader::new(o).lines().map_while(|l| l.ok()) { if let Some(u) = l.split_whitespace().find(|w| good_url(w)) { if kind == "login" { flow(n, |f| { if f.url.is_empty() { f.url = u.to_string(); f.state = "waiting"; } }); } } } }); }
    let me = r.clone(); r.log(&format!("Claude: {kind} started"));
    std::thread::spawn(move || {
        let t0 = Instant::now();
        let ok = loop { match p.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) if t0.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(200)), _ => { crate::jobs::kill_tree(Some(p.id()), false); let _ = p.wait(); break false; } } };
        std::thread::sleep(Duration::from_millis(100));
        let why = { let e = errs.lock().unwrap(); let l = e.lines().map(str::trim).filter(|l| !l.is_empty()).next_back().unwrap_or("").to_string(); clip(&l, 240) };
        if ok && kind == "login" { crate::login::fresh(); note(true); }
        let late = t0.elapsed() >= PATIENCE;
        flow(n, |f| { f.pid = 0; f.url.clear(); f.state = if ok { "done" } else { "failed" }; f.error = if ok { String::new() } else if late { "It took too long. Try again.".into() } else if why.is_empty() { "It did not work. Try again.".into() } else { why }; });
        me.log(&format!("Claude: {kind} {}", if ok { "done" } else { "did not work" })); me.bump_chats();
    });
    Ok(())
}
/// The code you copied from the page. The answer comes in `state`.
pub fn code(c: &str) -> Result<(), String> {
    let c: String = c.split_whitespace().collect(); if !good_code(&c) { return Err("That is not the code. Copy the whole code from the page.".into()); }
    let mut g = INPUT.lock().unwrap(); let Some(i) = g.as_mut() else { return Err("Start again: this login is over.".into()) };
    i.write_all(format!("{c}\n").as_bytes()).and_then(|_| i.flush()).map_err(|_| "Start again: this login is over.".to_string())?;
    if let Some(f) = FLOW.lock().unwrap().as_mut() { f.state = "checking"; }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_pages_of_anthropic_and_real_codes() {
        for u in ["https://claude.ai/oauth/authorize?x=1", "https://platform.claude.com/x", "https://console.anthropic.com/a"] { assert!(super::good_url(u), "{u}"); }
        for u in ["http://claude.ai/x", "https://claude.ai.evil.com/x", "https://evilclaude.ai/", "https://claude.ai@evil.com/", "javascript:alert(1)", "https://"] { assert!(!super::good_url(u), "{u}"); }
        assert!(super::good_code("abc123#def-456")); for c in ["", "abc", "a b\nrm -rf", "$(id) xxxxx", "x;y;zzzz"] { assert!(!super::good_code(c), "{c}"); }
    }
}
