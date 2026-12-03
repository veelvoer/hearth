//! Hearth for the desktop: a native app. The relay runs inside it, the window is drawn on the GPU, there is no web page.
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]
mod api;
mod attach;
mod app;
mod chats;
mod pages;
mod home;
mod settings;
mod settings2;
mod settings3;
mod settings4;
mod settings5;
mod settings6;
mod extras;
mod connect;
mod md;
mod svg;
mod theme;
mod ui;

use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc, Mutex};

fn data_dir() -> PathBuf {
    if cfg!(windows) { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Hearth") }
    else if cfg!(target_os = "macos") { hearth_relay::util::home().join("Library/Application Support/Hearth") }
    else { std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| hearth_relay::util::home().join(".config")).join("Hearth") }
}

/// Where crashes are written (and the marker that says the app is running).
fn state_dir() -> PathBuf { let d = hearth_relay::util::home().join(".cache/hearth-native"); let _ = std::fs::create_dir_all(&d); d }
/// Leaves the marker behind only for real crashes: restarts and signals are not crashes.
pub fn clean_exit() -> ! { let _ = std::fs::remove_file(state_dir().join("running")); std::process::exit(0) }
#[cfg(unix)]
extern "C" fn on_term(_: libc::c_int) {
    let mut p = [0u8; 512]; let h = hearth_relay::util::home().join(".cache/hearth-native/running"); let b = h.as_os_str().as_encoded_bytes();
    if b.len() < 500 { p[..b.len()].copy_from_slice(b); unsafe { libc::unlink(p.as_ptr() as *const libc::c_char); libc::_exit(0); } }
}
#[cfg(unix)]
extern "C" fn on_fatal(sig: libc::c_int) {
    // async-signal-safe: raw write of a short line, then die with the default action
    let msg = match sig { libc::SIGSEGV => "SIGSEGV (memory fault in native code)", libc::SIGBUS => "SIGBUS", libc::SIGABRT => "SIGABRT (abort in native code)", libc::SIGILL => "SIGILL", _ => "fatal signal" };
    let line = format!("--- fatal signal · Hearth {}\n{}\n\n", env!("CARGO_PKG_VERSION"), msg);
    let path = std::ffi::CString::new(hearth_relay::util::home().join(".cache/hearth-native/crash.log").as_os_str().as_encoded_bytes()).unwrap_or_default();
    unsafe { let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_APPEND, 0o644); if fd >= 0 { libc::write(fd, line.as_ptr() as *const _, line.len()); libc::close(fd); } libc::signal(sig, libc::SIG_DFL); libc::raise(sig); }
}
fn install_crash_log() {
    #[cfg(unix)] unsafe {
        for s in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] { libc::signal(s, on_term as usize); }
        for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL] { libc::signal(s, on_fatal as usize); }
    }
    let run = state_dir().join("running");
    if let Ok(t) = std::fs::read_to_string(&run) { let pid = t.trim().to_string(); if !pid.is_empty() && !std::path::Path::new(&format!("/proc/{pid}")).exists() && cfg!(target_os = "linux") { std::env::set_var("HEARTH_CRASHED", "1"); } else if !pid.is_empty() && !cfg!(target_os = "linux") { std::env::set_var("HEARTH_CRASHED", "1"); } }
    let _ = std::fs::write(&run, std::process::id().to_string());
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let line = format!("--- {} · Hearth {}\n{}\n{}\n\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"), info, bt);
        eprintln!("{line}");
        use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(state_dir().join("crash.log")) { let _ = f.write_all(line.as_bytes()); }
        // keep the log small
        if let Ok(md) = std::fs::metadata(state_dir().join("crash.log")) { if md.len() > 400_000 { let _ = std::fs::remove_file(state_dir().join("crash.log")); } }
    }));
}

fn main() -> eframe::Result {
    install_crash_log();
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(|a| a == "mcp-ask").unwrap_or(false) { hearth_relay::mcpask::run(); return Ok(()); }   // Claude starts this program for its ask_user tool
    if argv.iter().any(|a| a == "--version") { println!("{}", env!("CARGO_PKG_VERSION")); return Ok(()); }
    let dir = std::env::var("HEARTH_DATA_DIR").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(data_dir); let _ = std::fs::create_dir_all(&dir);
    let port: u16 = std::env::var("CM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47601);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    // the relay of this computer, inside the app (if one already runs here as a service, that one is used)
    let o = hearth_relay::relay::Opts { dir: dir.to_string_lossy().to_string(), port, host: "0.0.0.0".into(), name: Some(hearth_relay::util::hostname()), public_mode: false, projects_root: None, allow_bypass: true, allow_remote: false,
        self_update: false, relay_dir: String::new(), move_root: hearth_relay::util::home().join("projects").to_string_lossy().to_string(), seed_token: String::new(), voice: None };
    let mut port = port;
    let token = match rt.block_on(hearth_relay::boot::embedded(o.clone())) {
        Ok(r) => r.token.clone(),
        Err((_, why)) => {
            let find = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("token").and_then(|x| x.as_str()).map(|s| s.to_string()));
            match find(hearth_relay::util::home().join(".config/hearth-node/relay.json")).or_else(|| find(dir.join("relay.json"))).or_else(|| std::env::var("HEARTH_TOKEN").ok()) {
                Some(t) => t,
                None => {
                    // the port is used by another program (for example the web-based Hearth): start this computer's relay on the next free port
                    let mut got = None;
                    for p in 47611u16..47631 { let mut o2 = o.clone(); o2.port = p; if let Ok(r) = rt.block_on(hearth_relay::boot::embedded(o2)) { got = Some((p, r.token.clone())); break; } }
                    match got { Some((p, t)) => { port = p; t } None => { eprintln!("Hearth: the relay could not start ({why})"); let _ = std::fs::remove_file(state_dir().join("running")); std::process::exit(1); } }
                }
            }
        }
    };
    let opts = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_title("Hearth").with_inner_size([1180.0, 780.0]).with_min_inner_size([820.0, 540.0]).with_app_id("dev.voer.hearth"), ..Default::default() };
    let base = format!("http://127.0.0.1:{port}");
    let r = eframe::run_native("Hearth", opts, Box::new(move |cc| {
        let st: api::Shared = Default::default();
        let api = Arc::new(api::Api { base, token, st, ctx: cc.egui_ctx.clone(), focus: AtomicBool::new(true), watch: Mutex::new(String::new()), tab: std::sync::atomic::AtomicU8::new(0), dir: dir.clone(), range: std::sync::atomic::AtomicU32::new(30), tails: Mutex::new(Default::default()) });
        api.start_pollers();
        Ok(Box::new(app::App::new(cc, api, dir)))
    }));
    std::mem::forget(rt);
    let _ = std::fs::remove_file(state_dir().join("running"));   // a clean exit
    r
}
