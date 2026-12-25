//! A chat in its own window. It is this same program, started again with HEARTH_WINDOW=<chat>: it uses the relay of the first window, shows no list
//! and leaves the things that must happen once (notifications, updates, mods) to the first window. When the first window closes, its relay goes with it;
//! a window that is left then starts one itself (it starts again in place), so its chat keeps working.
use crate::app::App;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static KIDS: Mutex<Option<HashMap<String, Child>>> = Mutex::new(None);
static LOST: Mutex<(bool, Option<Instant>)> = Mutex::new((false, None));   // was it online once, and since when it is not
static TAKEOVER: OnceLock<bool> = OnceLock::new();

/// The chat of this window, when it is a window of one chat.
pub fn only() -> Option<&'static str> {
    static O: OnceLock<Option<String>> = OnceLock::new();
    O.get_or_init(|| std::env::var("HEARTH_WINDOW").ok().filter(|s| good_id(s))).as_deref()
}
fn good_id(s: &str) -> bool { !s.is_empty() && s.len() < 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }
fn alive(pid: &str) -> bool {
    let Ok(p) = pid.trim().parse::<i32>() else { return false }; if p <= 0 { return false; }
    #[cfg(unix)] { unsafe { libc::kill(p, 0) == 0 } }
    #[cfg(not(unix))] { true }
}
/// Is the first window still there? (It keeps its number in this file, and removes it when it closes.)
pub fn main_is_open(state: &Path) -> bool {
    static C: Mutex<Option<(Instant, bool)>> = Mutex::new(None); let mut c = C.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, v)) = *c { if t.elapsed().as_secs() < 3 { return v; } }
    let v = std::fs::read_to_string(state.join("running")).map(|p| alive(&p)).unwrap_or(false); *c = Some((Instant::now(), v)); v
}
/// Remembers whose relay this window uses. Its own: noted for the others. One of another Hearth window: this one may take over when it is gone.
/// A relay that runs as a service comes back by itself, so nobody takes its place.
pub fn relay_from(dir: &Path, mine: bool) {
    let f = dir.join("relay-window");
    if mine { let _ = std::fs::write(&f, std::process::id().to_string()); }
    let _ = TAKEOVER.set(!mine && std::fs::read_to_string(&f).map(|p| alive(&p)).unwrap_or(false));
}
/// The relay in this program, if it runs one.
pub static RELAY: OnceLock<std::sync::Arc<hearth_relay::relay::Relay>> = OnceLock::new();
fn works(relay: &hearth_relay::relay::Relay) -> std::collections::HashSet<String> {
    let mut w = relay.running_ids();
    for (id, x) in relay.workflows.lock().unwrap_or_else(|e| e.into_inner()).iter() { if x["state"].as_str() == Some("running") { w.insert(id.clone()); } } w
}
/// Would Claude be cut off if this program stopped now?
pub fn at_work() -> bool { RELAY.get().map(|r| !works(r).is_empty()).unwrap_or(false) }
/// The same program again, in the same place (after an update: the new one). Only comes back when that failed, with why.
pub fn start_again() -> String {
    let Some(e) = exe() else { return "Hearth could not restart. Close it and open it again.".into() }; let mut c = Command::new(e); c.env_remove("HEARTH_UI").env_remove("HEARTH_CRASHED");
    crate::read::stop();
    if only().is_none() { let _ = std::fs::remove_file(crate::state_dir().join("running")); }
    #[cfg(unix)] { use std::os::unix::process::CommandExt; format!("Hearth could not restart: {}", c.exec()) }
    #[cfg(not(unix))] { match c.env("HEARTH_AFTER", "1").spawn() { Ok(_) => std::process::exit(0), Err(e) => format!("Hearth could not restart: {e}") } }
}
/// Hearth before 1.60 started the new version first and left half a second later: the new one waits for that, or it would use a relay that is about to go.
pub fn let_the_old_one_go(port: u16) {
    if cfg!(windows) { if let Ok(e) = std::env::current_exe() { let _ = std::fs::remove_file(e.with_extension("old")); } }   // what an update on Windows left behind
    if std::env::var_os("HEARTH_AFTER").is_some() {   // started by one that is leaving (Windows cannot restart in place): its port is free in a moment
        std::env::remove_var("HEARTH_AFTER"); let t = Instant::now();
        while t.elapsed().as_millis() < 3000 && std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), std::time::Duration::from_millis(200)).is_ok() { std::thread::sleep(std::time::Duration::from_millis(50)); }
    }
    #[cfg(target_os = "linux")] {
        if only().is_some() { return; }
        let p = unsafe { libc::getppid() }; let name = |p: i32| std::fs::read_to_string(format!("/proc/{p}/comm")).unwrap_or_default();
        if p <= 1 || name(p).is_empty() || name(p) != name(std::process::id() as i32) { return; }
        let t = Instant::now(); while unsafe { libc::getppid() } == p && t.elapsed().as_millis() < 3000 { std::thread::sleep(std::time::Duration::from_millis(50)); }
    }
}
/// Windows leaves the closed window on the screen, frozen, as long as this program lives: it is taken away here, and the messages Windows still
/// sends (you log off, for example) keep getting an answer.
#[cfg(windows)]
mod left_over {
    #[repr(C)] struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, x: i32, y: i32, private: u32 }
    #[link(name = "user32")] extern "system" {
        fn EnumThreadWindows(thread: u32, f: extern "system" fn(isize, isize) -> i32, l: isize) -> i32;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn PeekMessageW(m: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
    }
    #[link(name = "kernel32")] extern "system" { fn GetCurrentThreadId() -> u32; }
    extern "system" fn hide(hwnd: isize, _: isize) -> i32 { unsafe { ShowWindow(hwnd, 0); } 1 }
    pub fn take_away() { unsafe { EnumThreadWindows(GetCurrentThreadId(), hide, 0); } }
    pub fn answer() { unsafe { let mut m: Msg = std::mem::zeroed(); for _ in 0..200 { if PeekMessageW(&mut m, 0, 0, 0, 1) == 0 { break; } DispatchMessageW(&m); } } }
}

/// On Wayland a closed window only leaves the screen when the event loop goes round once more. This gives it that round: a window that is
/// given up before anything is drawn in it, so nothing is ever seen of it.
#[cfg(target_os = "linux")]
fn one_more_round() { let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_visible(false).with_inner_size([64.0, 64.0]), ..Default::default() }; let _ = eframe::run_native("Hearth", o, Box::new(|_| Err("done".into()))); }

/// The window is closed, but the relay in this program still has Claude at work (or other windows use it). It goes on without a window until that is done,
/// says so, and then leaves by itself. Opening Hearth in the meantime uses this relay, so you see the work going on.
pub fn finish_the_work(relay: &hearth_relay::relay::Relay, api: &std::sync::Arc<crate::api::Api>, dir: &Path) {
    let working = || works(relay);
    let me = std::process::id().to_string();
    let others = || many_of_mine() || std::fs::read_to_string(crate::state_dir().join("running")).map(|p| p.trim() != me && alive(&p)).unwrap_or(false);
    let title = |id: &str| api.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.id == id).map(|s| s.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "a chat".into());
    let set = |k: &str| crate::theme::read_sys(dir).settings[k].as_bool().unwrap_or(true);
    let mut before = working(); if before.is_empty() && !others() { return; }
    #[cfg(windows)] left_over::take_away();
    #[cfg(target_os = "linux")] if std::env::var_os("WAYLAND_DISPLAY").is_some() { one_more_round(); }
    if !before.is_empty() { let l: Vec<String> = before.iter().map(|i| title(i)).collect(); crate::app::notify("Claude keeps working", &format!("{}. Hearth closes by itself when it is done.", if l.len() < 3 { l.join(", ") } else { format!("{} chats", l.len()) })); }
    let mut asked: std::collections::HashSet<String> = api.st.lock().unwrap_or_else(|e| e.into_inner()).asks.iter().map(|a| a.req.clone()).collect(); let mut quiet = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        #[cfg(windows)] left_over::answer();
        let now = working(); let seen = others();   // another window tells you what happens; without one, this does
        if !seen {
            for id in before.difference(&now) { if set("notifyDone") { crate::app::notify(&title(id), "Claude is done"); } }
            api.load_asks(); let asks = api.st.lock().unwrap_or_else(|e| e.into_inner()).asks.clone();
            for a in asks { if asked.insert(a.req.clone()) && set(if a.kind == "permission" { "notifyPerm" } else { "notifyQuestion" }) { crate::app::notify(&format!("{}: {}", title(&a.session), if a.kind == "permission" { "needs your OK" } else { "has a question" }), "Open Hearth to answer."); } }
        }
        quiet = if now.is_empty() && !seen { quiet + 1 } else { 0 }; before = now;
        if quiet >= 4 { return; }
    }
}
fn exe() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?; let s = p.to_string_lossy().to_string();
    Some(s.strip_suffix(" (deleted)").map(PathBuf::from).unwrap_or(p))   // Linux says so after an update: the new one stands in the same place
}
pub fn drafts_file(dir: &Path) -> PathBuf { match only() { Some(id) => file_of(dir, id), None => dir.join("drafts.json") } }
fn file_of(dir: &Path, id: &str) -> PathBuf { dir.join(format!("drafts-{id}.json")) }
fn running(id: &str) -> bool {
    let mut k = KIDS.lock().unwrap_or_else(|e| e.into_inner()); let Some(m) = k.as_mut() else { return false };
    m.retain(|_, c| matches!(c.try_wait(), Ok(None))); m.contains_key(id)
}

/// Do several windows stand side by side? Then one in the background is looked at too.
pub fn many() -> bool { only().is_some() || many_of_mine() }
fn many_of_mine() -> bool { { let mut k = KIDS.lock().unwrap_or_else(|e| e.into_inner()); k.as_mut().map(|m| { m.retain(|_, c| matches!(c.try_wait(), Ok(None))); !m.is_empty() }).unwrap_or(false) } }

impl App {
    /// Opens this chat in a window of its own; what you were typing goes along.
    pub fn open_window(&mut self, id: &str) {
        if !good_id(id) { return; }
        if running(id) { self.api.toast("This chat has its own window already."); return; }
        let text = if self.sel.as_deref() == Some(id) && !self.newc { std::mem::take(&mut self.composer) } else { self.drafts.remove(id).map(|d| d.0).unwrap_or_default() };
        if !text.trim().is_empty() { let _ = hearth_relay::util::write_atomic_private(&file_of(&self.dir, id), serde_json::json!({ id: text }).to_string().as_bytes()); }
        let port = self.api.base.rsplit(':').next().unwrap_or("47601").to_string();
        let r = exe().ok_or_else(|| "the program was not found".to_string()).and_then(|e| {
            let mut c = Command::new(e); c.env("HEARTH_WINDOW", id).env("CM_PORT", port).env("HEARTH_DATA_DIR", &self.dir).env_remove("HEARTH_UI").env_remove("HEARTH_CRASHED").stdin(std::process::Stdio::null());
            c.spawn().map_err(|e| e.to_string())
        });
        match r {
            Ok(c) => { KIDS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(id.to_string(), c); }
            Err(e) => { self.composer = text; self.api.toast(format!("The window did not open: {e}")); }
        }
    }
    /// What you had typed in a window of this chat that is closed now.
    pub fn window_draft(&mut self, id: &str) {
        if only().is_some() || !good_id(id) || running(id) || !self.composer.trim().is_empty() { return; }
        let f = file_of(&self.dir, id); let Ok(t) = std::fs::read_to_string(&f) else { return }; let _ = std::fs::remove_file(&f);
        if let Some(x) = serde_json::from_str::<serde_json::Value>(&t).ok().and_then(|v| v[id].as_str().map(|s| s.to_string())) { self.composer = x; }
    }
    /// A small screen (or one with everything enlarged): the window starts no bigger than what is there, or the message box would be below the edge.
    fn fit_the_screen(&mut self, ctx: &egui::Context) {
        // asked in the first moment, a window manager sometimes forgets it: so a little later, and again when it did not help
        let tries: u32 = self.val("win_fit").parse().unwrap_or(0); if tries > 4 { return; }
        let due = 150 + tries as u128 * 450; let t = self.app_t0.elapsed().as_millis(); if t < due { ctx.request_repaint_after(std::time::Duration::from_millis((due - t) as u64)); return; }
        let (screen, inner, full) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect, i.viewport().maximized)); let (Some(m), Some(r)) = (screen, inner) else { return };
        if m.x < 100.0 || m.y < 100.0 { return; }
        self.form.insert("win_fit".into(), (tries + 1).to_string());
        let fits = full == Some(true) || fitting(r.size(), m).is_none(); if fits && tries > 0 { self.form.insert("win_fit".into(), "9".into()); return; }
        ctx.request_repaint_after(std::time::Duration::from_millis(450));
        if let (false, Some(s)) = (fits, fitting(r.size(), m)) {
            if only().is_none() { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true)); }
            else { ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(s)); ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(((m.x - s.x) / 2.0).max(0.0), 8.0))); }
        }
    }
    /// Every frame: the title says which chat this is, and a relay that went away with its window is replaced.
    pub fn window_frame(&mut self, ctx: &egui::Context) {
        self.fit_the_screen(ctx);
        if only().is_some() {
            let title = self.sel.as_ref().and_then(|id| self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| &s.id == id).map(|s| s.title.clone())).filter(|t| !t.is_empty()).unwrap_or_else(|| "Hearth".into());
            if self.form.get("win_title") != Some(&title) { ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone())); self.form.insert("win_title".into(), title); }
        }
        if TAKEOVER.get() != Some(&true) { return; }
        let on = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.online && st.fails == 0 }; let mut l = LOST.lock().unwrap_or_else(|e| e.into_inner());
        if on { *l = (true, None); return; }
        if !l.0 { return; }
        let since = *l.1.get_or_insert_with(Instant::now); ctx.request_repaint_after(std::time::Duration::from_millis(500));
        if since.elapsed().as_millis() < 2500 { return; }   // time to write down what you were typing, and for another window to take its place
        let port = self.api.base.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(47601);
        if std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), std::time::Duration::from_millis(300)).is_ok() { *l = (true, None); return; }
        *l = (false, None); drop(l);
        let why = start_again(); self.api.toast(why);
    }
}

/// The size a window gets when it does not fit on a screen of this size (with room for the title and a taskbar); None when it fits.
fn fitting(win: egui::Vec2, screen: egui::Vec2) -> Option<egui::Vec2> {
    let room = egui::vec2(screen.x - 16.0, screen.y - 96.0);
    (win.x > room.x || win.y > room.y).then(|| egui::vec2(win.x.min(room.x), win.y.min(room.y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_window_never_starts_bigger_than_the_screen() {
        let v = egui::vec2; assert_eq!(fitting(v(1180.0, 780.0), v(1920.0, 1080.0)), None);
        assert_eq!(fitting(v(1180.0, 780.0), v(1280.0, 720.0)), Some(v(1180.0, 624.0))); assert_eq!(fitting(v(820.0, 780.0), v(1024.0, 768.0)), Some(v(820.0, 672.0)));
    }
    #[test] fn only_a_chat_id_becomes_a_file_name() { assert!(good_id("1f3a-22_b")); assert!(!good_id("../x")); assert!(!good_id("")); assert!(!good_id("a b")); }
    #[cfg(unix)] #[test] fn knows_who_is_there() { assert!(alive(&std::process::id().to_string())); assert!(!alive("0")); assert!(!alive("x")); assert!(!alive("999999999")); }
}
