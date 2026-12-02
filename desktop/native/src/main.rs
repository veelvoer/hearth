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

fn main() -> eframe::Result {
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(|a| a == "mcp-ask").unwrap_or(false) { hearth_relay::mcpask::run(); return Ok(()); }   // Claude starts this program for its ask_user tool
    if argv.iter().any(|a| a == "--version") { println!("{}", env!("CARGO_PKG_VERSION")); return Ok(()); }
    let dir = std::env::var("HEARTH_DATA_DIR").ok().filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(data_dir); let _ = std::fs::create_dir_all(&dir);
    let port: u16 = std::env::var("CM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(47601);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    // the relay of this computer, inside the app (if one already runs here as a service, that one is used)
    let o = hearth_relay::relay::Opts { dir: dir.to_string_lossy().to_string(), port, host: "0.0.0.0".into(), name: Some(hearth_relay::util::hostname()), public_mode: false, projects_root: None, allow_bypass: true, allow_remote: false,
        self_update: false, relay_dir: String::new(), move_root: hearth_relay::util::home().join("projects").to_string_lossy().to_string(), seed_token: String::new(), voice: None };
    let token = match rt.block_on(hearth_relay::boot::embedded(o)) {
        Ok(r) => r.token.clone(),
        Err((_, why)) => {
            let find = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("token").and_then(|x| x.as_str()).map(|s| s.to_string()));
            match find(hearth_relay::util::home().join(".config/hearth-node/relay.json")).or_else(|| find(dir.join("relay.json"))).or_else(|| std::env::var("HEARTH_TOKEN").ok()) {
                Some(t) => t,
                None => { eprintln!("Hearth: the relay could not start ({why})"); std::process::exit(1); }
            }
        }
    };
    let opts = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_title("Hearth").with_inner_size([1180.0, 780.0]).with_min_inner_size([820.0, 540.0]).with_app_id("dev.voer.hearth"), ..Default::default() };
    let base = format!("http://127.0.0.1:{port}");
    let r = eframe::run_native("Hearth", opts, Box::new(move |cc| {
        let st: api::Shared = Default::default();
        let api = Arc::new(api::Api { base, token, st, ctx: cc.egui_ctx.clone(), focus: AtomicBool::new(true), watch: Mutex::new(String::new()), tab: std::sync::atomic::AtomicU8::new(0), dir: dir.clone(), range: std::sync::atomic::AtomicU32::new(30) });
        api.start_pollers();
        Ok(Box::new(app::App::new(cc, api, dir)))
    }));
    std::mem::forget(rt);
    r
}
