//! Hearth for the desktop: a native app. The relay runs inside it, the window is drawn on the GPU, there is no web page.
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]
mod api;
mod attach;
mod app;
mod code;
mod chats;
mod pages;
mod home;
mod settings;
mod settings2;
mod settings3;
mod settings4;
mod settings5;
mod settings6;
mod extras; mod finder; mod glass;
mod mcpui;
mod script;
mod modui;
mod connect;
mod md;
mod phone; mod read;
mod signin;
mod svg;
mod theme;
mod ui; mod window;

use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc, Mutex};

fn data_dir() -> PathBuf {
    if cfg!(windows) { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Hearth") }
    else if cfg!(target_os = "macos") { hearth_relay::util::home().join("Library/Application Support/Hearth") }
    else { std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| hearth_relay::util::home().join(".config")).join("Hearth") }
}

/// Where crashes are written (and the marker that says the app is running).
pub fn state_dir() -> PathBuf { let d = hearth_relay::util::home().join(".cache/hearth-native"); let _ = std::fs::create_dir_all(&d); d }
static BEAT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn now_s() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// Called once per frame: the watchdog below notices when frames stop.
pub fn beat() { BEAT.store(now_s(), std::sync::atomic::Ordering::Relaxed); }
/// A frozen window leaves no panic, so this writes what every thread is doing (busy or waiting) when frames stop for 5 s.
fn watchdog() {
    std::thread::spawn(|| {
        let mut logged = false;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let last = BEAT.load(std::sync::atomic::Ordering::Relaxed); if last == 0 { continue; }
            let stalled = now_s().saturating_sub(last);
            if stalled < 5 { logged = false; continue; }
            if logged || !cfg!(target_os = "linux") { continue; }
            logged = true;
            let mut out = format!("--- {} · Hearth {} · the window stopped drawing for {}s\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), stalled);
            if let Ok(rd) = std::fs::read_dir("/proc/self/task") { for e in rd.flatten() {
                let t = e.path(); let name = std::fs::read_to_string(t.join("comm")).unwrap_or_default(); let st = std::fs::read_to_string(t.join("stat")).unwrap_or_default();
                let f: Vec<&str> = st.rsplit(')').next().unwrap_or("").split_whitespace().collect();   // state, ..., utime at 11, stime at 12
                let wchan = std::fs::read_to_string(t.join("wchan")).unwrap_or_default();
                out.push_str(&format!("{} {} state={} cpu={}+{} wait={}\n", e.file_name().to_string_lossy(), name.trim(), f.first().unwrap_or(&"?"), f.get(11).unwrap_or(&"?"), f.get(12).unwrap_or(&"?"), wchan.trim()));
            } }
            out.push('\n');
            use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(state_dir().join("crash.log")) { let _ = f.write_all(out.as_bytes()); }
        }
    });
}
/// Leaves the marker behind only for real crashes: restarts and signals are not crashes.
pub fn clean_exit() -> ! { if window::only().is_none() { let _ = std::fs::remove_file(state_dir().join("running")); } std::process::exit(0) }
#[cfg(unix)]
extern "C" fn on_term(sig: libc::c_int, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
    // async-signal-safe: note which signal came and from which process (so a silent exit can be traced), then leave without the crash marker
    let from = if info.is_null() { 0 } else { unsafe { (*info).si_pid() } };
    let mut line = [0u8; 96]; let mut n = 0;
    let mut put = |b: &[u8]| { for &c in b { if n < 96 { line[n] = c; n += 1; } } };
    let num = |mut v: i64, out: &mut [u8; 20]| -> usize { let mut t = [0u8; 20]; let mut k = 0; if v == 0 { t[0] = b'0'; k = 1; } while v > 0 { t[k] = b'0' + (v % 10) as u8; v /= 10; k += 1; } for i in 0..k { out[i] = t[k - 1 - i]; } k };
    let mut d = [0u8; 20];
    put(b"exit on signal "); let k = num(sig as i64, &mut d); put(&d[..k]); put(b" from pid "); let k = num(from as i64, &mut d); put(&d[..k]); put(b"\n");
    // nothing here may allocate: the signal can come in the middle of a malloc, and a second one would wait for the first for ever
    // (the app then never closed and kept its port). The paths were made at start.
    if let Some((running, exits)) = EXITS.get() { unsafe {
        let fd = libc::open(exits.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_APPEND, 0o600); if fd >= 0 { libc::write(fd, line.as_ptr() as *const libc::c_void, n); libc::close(fd); }
        libc::unlink(running.as_ptr());
    } }
    unsafe { libc::_exit(0); }
}
#[cfg(unix)]
static EXITS: std::sync::OnceLock<(std::ffi::CString, std::ffi::CString)> = std::sync::OnceLock::new();
#[cfg(unix)]
static FATAL: std::sync::OnceLock<(std::ffi::CString, String)> = std::sync::OnceLock::new();
#[cfg(unix)]
extern "C" fn on_fatal(sig: libc::c_int) {
    // runs on the alternate stack (a stack overflow has no stack left); nothing here allocates: the path and the text were made at start
    let msg: &[u8] = match sig { libc::SIGSEGV => b"SIGSEGV (memory fault, or the stack overflowed)\n\n", libc::SIGBUS => b"SIGBUS\n\n", libc::SIGABRT => b"SIGABRT (abort)\n\n", libc::SIGILL => b"SIGILL\n\n", _ => b"fatal signal\n\n" };
    if let Some((path, head)) = FATAL.get() { unsafe {
        let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_APPEND, 0o644);
        if fd >= 0 { libc::write(fd, head.as_ptr() as *const _, head.len()); libc::write(fd, msg.as_ptr() as *const _, msg.len()); libc::close(fd); }
    } }
    unsafe { libc::signal(sig, libc::SIG_DFL); libc::raise(sig); }
}
fn install_crash_log() {
    #[cfg(unix)] unsafe {
        let c = |f: &str| std::ffi::CString::new(hearth_relay::util::home().join(".cache/hearth-native").join(f).as_os_str().as_encoded_bytes()).unwrap_or_default();
        let _ = EXITS.set((if window::only().is_some() { Default::default() } else { c("running") }, c("exits.log")));   // the marker belongs to the first window
        for s in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] { let mut a: libc::sigaction = std::mem::zeroed(); a.sa_sigaction = on_term as usize; a.sa_flags = libc::SA_SIGINFO; libc::sigaction(s, &a, std::ptr::null_mut()); }
        let _ = FATAL.set((std::ffi::CString::new(state_dir().join("crash.log").as_os_str().as_encoded_bytes()).unwrap_or_default(), format!("--- fatal signal · Hearth {}\n", env!("CARGO_PKG_VERSION"))));
        for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL] { let mut a: libc::sigaction = std::mem::zeroed(); a.sa_sigaction = on_fatal as usize; a.sa_flags = libc::SA_ONSTACK; libc::sigaction(s, &a, std::ptr::null_mut()); }
    }
    let run = state_dir().join("running");
    if window::only().is_none() { if let Ok(t) = std::fs::read_to_string(&run) { let pid = t.trim().to_string(); if !pid.is_empty() && !std::path::Path::new(&format!("/proc/{pid}")).exists() && cfg!(target_os = "linux") { std::env::set_var("HEARTH_CRASHED", "1"); } else if !pid.is_empty() && !cfg!(target_os = "linux") { std::env::set_var("HEARTH_CRASHED", "1"); } }
    let _ = std::fs::write(&run, std::process::id().to_string()); }
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let line = format!("--- {} · Hearth {}\n{}\n{}\n\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), info, bt);
        eprintln!("{line}");
        use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(state_dir().join("crash.log")) { let _ = f.write_all(line.as_bytes()); }
        // keep the log small
        if let Ok(md) = std::fs::metadata(state_dir().join("crash.log")) { if md.len() > 400_000 { let _ = std::fs::remove_file(state_dir().join("crash.log")); } }
    }));
}

/// The Hearth logo, for the window's corner and the taskbar.
fn window_icon() -> eframe::egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/logo.png")) {
        Ok(i) => { let i = i.resize(256, 256, image::imageops::FilterType::Lanczos3).to_rgba8(); let (w, h) = (i.width(), i.height()); eframe::egui::IconData { rgba: i.into_raw(), width: w, height: h } }
        Err(_) => Default::default(),
    }
}

/// Is there a Hearth on this port that answers (and takes this key)?
fn answers(port: u16, path: &str, token: &str) -> bool { ureq::get(&format!("http://127.0.0.1:{port}{path}")).set("Authorization", &format!("Bearer {token}")).timeout(std::time::Duration::from_secs(3)).call().map(|r| r.status() == 200).unwrap_or(false) }

fn health(port: u16) -> bool { ureq::get(&format!("http://127.0.0.1:{port}/health")).timeout(std::time::Duration::from_millis(1200)).call().map(|r| r.status() == 200).unwrap_or(false) }
fn main() -> eframe::Result {
    let argv: Vec<String> = std::env::args().collect();
    // Claude starts this program for its ask_user tool, every time a chat runs: it must not touch the crash marker or signal handlers of the real app
    if argv.get(1).map(|a| a == "mcp-ask").unwrap_or(false) { hearth_relay::mcpask::run(); return Ok(()); }
    install_crash_log();
    watchdog();
    if argv.iter().any(|a| a == "--version") { println!("{}", env!("CARGO_PKG_VERSION")); return Ok(()); }
    let dir = std::env::var("HEARTH_DATA_DIR").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(data_dir); let _ = std::fs::create_dir_all(&dir);
    let port: u16 = std::env::var("CM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47601);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("runtime");
    // the relay of this computer, inside the app (if one already runs here as a service, that one is used)
    let o = hearth_relay::relay::Opts { dir: dir.to_string_lossy().to_string(), port, host: "0.0.0.0".into(), name: Some(hearth_relay::util::hostname()), public_mode: false, projects_root: None, allow_bypass: true, allow_remote: false,
        self_update: false, relay_dir: String::new(), move_root: hearth_relay::util::home().join("projects").to_string_lossy().to_string(), seed_token: String::new(), voice: None };
    window::let_the_old_one_go(port);
    let mut port = port;
    // taken, but nobody answers there: another connection of this computer happens to use the port for a moment, or an old Hearth is just closing
    let mut first = rt.block_on(hearth_relay::boot::embedded(o.clone()));
    let mut alive = false; let t0 = std::time::Instant::now();   // at most a few seconds in all: a program that hangs on the port must not keep the window away
    while t0.elapsed().as_millis() < 3000 { if !matches!(first, Err((true, _))) { break; } alive = health(port); if alive { break; } std::thread::sleep(std::time::Duration::from_millis(250)); first = rt.block_on(hearth_relay::boot::embedded(o.clone())); }
    let mut mine: Option<Arc<hearth_relay::relay::Relay>> = None;
    let token = match first {
        Ok(r) => { let t = r.token.clone(); let _ = window::RELAY.set(r.clone()); mine = Some(r); t }
        Err((_, why)) => {
            let find = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("token").and_then(|x| x.as_str()).map(|s| s.to_string()));
            // every key this computer has is tried: the first one may be of another Hearth
            match [find(hearth_relay::util::home().join(".config/hearth-node/relay.json")), find(dir.join("relay.json")), std::env::var("HEARTH_TOKEN").ok()].into_iter().flatten().find(|t| alive && answers(port, "/status", t)) {
                Some(t) => t,
                None => {
                    // the port is used by another program (for example the web-based Hearth): start this computer's relay on the next free port
                    let mut got = None;
                    for p in 47611u16..47631 { let mut o2 = o.clone(); o2.port = p; if let Ok(r) = rt.block_on(hearth_relay::boot::embedded(o2)) { got = Some((p, r.token.clone())); let _ = window::RELAY.set(r.clone()); mine = Some(r); break; } }
                    match got { Some((p, t)) => { port = p; t } None => { eprintln!("Hearth: the relay could not start ({why})"); let _ = std::fs::remove_file(state_dir().join("running")); std::process::exit(1); } }
                }
            }
        }
    };
    window::relay_from(&dir, mine.is_some());
    let one = window::only().is_some();
    let opts = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_title("Hearth").with_inner_size(if one { [820.0, 780.0] } else { [1180.0, 780.0] }).with_min_inner_size([if one { 420.0 } else { 600.0 }, 480.0]).with_app_id("dev.voer.hearth").with_icon(window_icon()), ..Default::default() };
    let base = format!("http://127.0.0.1:{port}");
    let kept: Arc<Mutex<Option<Arc<api::Api>>>> = Default::default(); let kept2 = kept.clone(); let dir2 = dir.clone();
    let r = eframe::run_native("Hearth", opts, Box::new(move |cc| {
        let st: api::Shared = Default::default();
        let api = Arc::new(api::Api { base, token, st, ctx: cc.egui_ctx.clone(), focus: AtomicBool::new(true), watch: Mutex::new(String::new()), tab: std::sync::atomic::AtomicU8::new(0), dir: dir.clone(), range: std::sync::atomic::AtomicU32::new(30), tails: Mutex::new(Default::default()) });
        api.start_pollers(); *kept2.lock().unwrap_or_else(|e| e.into_inner()) = Some(api.clone());
        Ok(Box::new(app::App::new(cc, api, dir)))
    }));
    if window::only().is_none() { let _ = std::fs::remove_file(state_dir().join("running")); }   // a clean exit
    if let (Ok(()), Some(relay), Some(api)) = (&r, mine, kept.lock().unwrap_or_else(|e| e.into_inner()).take()) { window::finish_the_work(&relay, &api, &dir2); }
    std::mem::forget(rt);
    r
}
