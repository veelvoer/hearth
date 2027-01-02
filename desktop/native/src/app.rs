//! The window: the Material 3 shell (the floating dock), and the screens in their own files.
use crate::api::{self, Api, Shared};
use crate::svg;
use crate::theme::{self, Sys, SharedSys, Tok};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Align2, Layout, Color32, Id, Rect, RichText, Rounding, Sense, Stroke};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)] pub enum Tab { Chats, Home, History, Settings }

pub struct App {
    pub api: Arc<Api>, pub st: Shared, pub dir: PathBuf,
    pub mods_rt: Vec<crate::script::ModRt>, pub mods_check: std::time::Instant, pub mods_tick_at: std::time::Instant, pub mods_errors: HashMap<String, String>, pub mods_failed: HashMap<String, u64>, pub mods_over: HashMap<String, String>, pub mod_page: Option<(String, String)>, pub mods_static: Value, pub mods_static_at: std::time::Instant, pub mods_prev_tab: String,
    pub dock: crate::glass::Dock, pub tab: Tab, pub t: Tok, pub sys: SharedSys, pub sys_ver: Arc<std::sync::atomic::AtomicU64>, pub seen_ver: u64, pub sys_dark: bool,
    pub sel: Option<String>, pub newc: bool, pub new_cwd: String, pub new_talk: bool, pub panel: bool,
    pub search: String, pub composer: String, pub mode: String, pub model: String, pub effort: String, pub project: String,
    /// Ultracode and "Agents do the work" of the open chat (a new chat starts without Ultracode, with agents).
    pub ultra: bool, pub delegate: bool,
    /// What you typed and attached in the chats you left: it is there again when you come back.
    pub drafts: HashMap<String, (String, Vec<(String, String)>)>, pub drafts_at: std::time::Instant, pub drafts_sig: u64,
    pub queue: HashMap<String, Vec<String>>, pub open_tools: HashSet<String>,
    pub hist_filter: usize, pub hist_search: String, pub set_page: String, pub set_search: String,
    pub pair_addr: String, pub pair_code: String, pub pairing: bool,
    pub nat_cache: std::cell::RefCell<(std::time::Instant, Value)>, pub mach_cache: std::cell::RefCell<(std::time::Instant, Vec<Value>)>, pub list_w_saved: Option<f32>, pub chat_w_saved: Option<f32>, pub panics: u8, pub following: bool, pub files: Vec<(String, String)>, pub composer_h: f32, pub rename_id: Option<String>, pub chat_filter: String, pub prefs_for: HashSet<String>, pub mods_sig: String, pub last_mods: std::time::Instant, pub app_t0: std::time::Instant, pub wp_hold: Option<std::time::Instant>, pub wp_ptr: usize, pub wp_drag: Option<(usize, f64)>, pub wp_sel: Option<i64>, pub form: HashMap<String, String>, pub prev_tab: usize, pub last_fetch: std::time::Instant, pub last_pct: HashMap<String, f64>, pub seen_asks: HashSet<String>, pub notified: HashMap<String, std::time::Instant>, pub busy_before: HashSet<String>, pub first_poll_done: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, api: Arc<Api>, dir: PathBuf) -> Self {
        api.seed_sessions();
        theme::fonts(&cc.egui_ctx); egui_extras::install_image_loaders(&cc.egui_ctx);
        let sys: SharedSys = Arc::new(Mutex::new(theme::read_sys(&dir)));
        let ver = Arc::new(std::sync::atomic::AtomicU64::new(1));
        { let (s, v, d, ctx) = (sys.clone(), ver.clone(), dir.clone(), cc.egui_ctx.clone()); std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(6));
            let n = theme::read_sys(&d);
            let changed = { let o = s.lock().unwrap_or_else(|e| e.into_inner()); o.settings != n.settings || o.accent != n.accent || o.dark != n.dark || o.oxide.as_ref().map(|x| (x.bg, x.accent, x.text, x.light)) != n.oxide.as_ref().map(|x| (x.bg, x.accent, x.text, x.light)) };
            if changed { *s.lock().unwrap_or_else(|e| e.into_inner()) = n; v.fetch_add(1, Ordering::Relaxed); ctx.request_repaint(); }
        }); }
        let sys_dark = cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true);
        let t = theme::tokens(&sys.lock().unwrap_or_else(|e| e.into_inner()), sys_dark, std::env::var("HEARTH_LOOK").ok().as_deref());
        theme::apply(&cc.egui_ctx, &t);
        let st = api.st.clone();
        if std::env::var("HEARTH_CRASHED").is_ok() { api.toast("Hearth closed unexpectedly last time. The details are in ~/.cache/hearth-native/crash.log"); }
        if crate::window::only().is_none() { let a = api.clone(); std::thread::spawn(move || { loop { a.check_update(); std::thread::sleep(std::time::Duration::from_secs(1800)); } }); }
        let first_drafts = read_drafts(&crate::window::drafts_file(&dir));
        App { api, st, dir, mods_rt: vec![], mods_check: std::time::Instant::now(), mods_tick_at: std::time::Instant::now(), mods_errors: HashMap::new(), mods_failed: HashMap::new(), mods_over: HashMap::new(), mod_page: None, mods_static: Value::Null, mods_static_at: std::time::Instant::now(), mods_prev_tab: String::new(), dock: crate::glass::Dock::new(crate::glass::Glass::new(cc.gl.as_deref())), tab: Tab::Chats, t, sys, sys_ver: ver, seen_ver: 1, sys_dark, sel: None, newc: false, new_cwd: String::new(), new_talk: false, panel: false, search: String::new(), composer: String::new(),
            mode: "auto".into(), model: String::new(), effort: String::new(), project: String::new(), ultra: false, delegate: true, drafts: first_drafts, drafts_at: std::time::Instant::now(), drafts_sig: 0, queue: HashMap::new(), open_tools: HashSet::new(), hist_filter: 0, hist_search: String::new(), set_page: "devices".into(), set_search: String::new(),
            pair_addr: String::new(), pair_code: String::new(), pairing: false, nat_cache: std::cell::RefCell::new((std::time::Instant::now() - std::time::Duration::from_secs(60), Value::Null)), mach_cache: std::cell::RefCell::new((std::time::Instant::now() - std::time::Duration::from_secs(60), vec![])), list_w_saved: None, chat_w_saved: None, panics: 0, following: false, files: vec![], composer_h: 150.0, rename_id: None, chat_filter: String::new(), prefs_for: HashSet::new(), mods_sig: String::new(), last_mods: std::time::Instant::now() - std::time::Duration::from_secs(60), app_t0: std::time::Instant::now(), wp_hold: None, wp_ptr: 0, wp_drag: None, wp_sel: None, form: HashMap::new(), prev_tab: 0, last_fetch: std::time::Instant::now() - std::time::Duration::from_secs(60), last_pct: HashMap::new(), seen_asks: HashSet::new(), notified: HashMap::new(), busy_before: HashSet::new(), first_poll_done: false }
    }
    /// What the enabled mods ask of the native app (the === native === sections, later mods win).
    pub fn nm_f(&self, k: &str) -> Option<f64> { self.native_mods()[k].as_f64() }
    pub fn nm_b(&self, k: &str) -> Option<bool> { self.native_mods()[k].as_bool() }
    pub fn nm_s(&self, k: &str) -> Option<String> { self.native_mods()[k].as_str().map(|x| x.to_lowercase()) }
    /// The width of the chat list: what a mod asks for (or what you dragged it to, when the mod makes it draggable).
    pub fn list_w(&self, total: f32) -> f32 {
        let w = if self.nm_b("chat-list-resizable") == Some(true) { self.list_w_saved.or(self.nm_f("chat-list-width").map(|x| x as f32)) } else { self.nm_f("chat-list-width").map(|x| x as f32) }.unwrap_or(340.0);
        if total < 900.0 { return (total * 0.36).clamp(220.0, w.max(220.0)); }   // half a screen: the chat gets the room
        w.clamp(240.0, 520.0).min(total * 0.45)
    }
    /// The width of the chat column.
    pub fn chat_col_w(&self) -> f32 {
        let w = if self.nm_b("chat-width-resizable") == Some(true) { self.chat_w_saved.or(self.nm_f("chat-width").map(|x| x as f32)) } else { self.nm_f("chat-width").map(|x| x as f32) }.unwrap_or(match self.setting("chatWide").as_str() { Some("wide") => 1100.0, Some("full") => 1600.0, _ => 820.0 });
        w.clamp(500.0, 1600.0)
    }
    pub fn dens(&self) -> f32 { match self.nm_s("density").as_deref() { Some("compact") => 0.84, Some("comfortable") => 1.16, _ => 1.0 } }
    pub fn native_mods(&self) -> Value {
        { let c = self.nat_cache.borrow(); if c.0.elapsed().as_millis() < 700 && !c.1.is_null() { return c.1.clone(); } }
        let mut out = serde_json::Map::new();
        for m in api::arr(&self.d("mods")["mods"]) { if api::b(&m, "enabled") { if let Some(o) = m["native"].as_object() { for (k, v) in o { out.insert(k.clone(), v.clone()); } } } }
        for rt in &self.mods_rt { for (k, v) in rt.host.borrow().overrides.iter() { out.insert(k.clone(), v.clone()); } }   // what mod scripts set
        let v = Value::Object(out); *self.nat_cache.borrow_mut() = (std::time::Instant::now(), v.clone()); v
    }
    pub fn make_tokens(&self, sd: bool) -> Tok {
        let nat = self.native_mods(); let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let (Some(a), Some(o)) = (nat["accent"].as_str(), sys.settings.as_object_mut()) { o.insert("palette".into(), json!("custom")); o.insert("customAccent".into(), json!(a)); }
        let look = std::env::var("HEARTH_LOOK").ok(); let mut t = theme::tokens(&sys, sd, look.as_deref());
        if let Some(c) = nat["background"].as_str().and_then(theme::hex) { t.surface = c; }
        if nat["animations"].as_bool() == Some(false) { t.motion = false; }
        // any colour of the theme, by name (a mod script's set_color)
        if let Some(o) = nat.as_object() { for (k, v) in o { if let (Some(n), Some(c)) = (k.strip_prefix("color-"), v.as_str().and_then(theme::hex)) { match n {
            "surface" | "background" => t.surface = c, "lowest" => t.lowest = c, "low" => t.low = c, "container" | "card" => t.container = c, "high" => t.high = c, "highest" => t.highest = c,
            "on-surface" | "text" => t.on_surface = c, "on-variant" | "muted" => t.on_variant = c, "outline" => t.outline = c, "outline-variant" => t.outline_variant = c,
            "primary" | "accent" => t.primary = c, "on-primary" => t.on_primary = c, "primary-container" => t.primary_container = c, "on-primary-container" => t.on_primary_container = c,
            "secondary-container" => t.secondary_container = c, "on-secondary-container" => t.on_secondary_container = c, "error" => t.error = c, "ok" => t.ok = c, _ => {} } } } }
        t
    }
    /// Where the text in the box belongs.
    fn draft_key(&self) -> String { if self.newc { "new".into() } else { self.sel.clone().unwrap_or_else(|| "new".into()) } }
    /// You go to another chat: the box keeps its text there, and shows what you had typed here.
    pub fn move_draft(&mut self, to: &str) {
        let from = self.draft_key(); if from == to { return; }
        let now = (std::mem::take(&mut self.composer), std::mem::take(&mut self.files));
        if now.0.trim().is_empty() && now.1.is_empty() { self.drafts.remove(&from); } else { self.drafts.insert(from, now); }
        if let Some((t, f)) = self.drafts.remove(to) { self.composer = t; self.files = f; }
    }
    /// Writes the drafts down now and then, so a crash or a restart does not take them.
    fn keep_drafts(&mut self, closing: bool) {
        if !closing && self.drafts_at.elapsed().as_millis() < 1500 { return; } self.drafts_at = std::time::Instant::now();
        let mut m: Vec<(String, String)> = self.drafts.iter().filter(|(_, v)| !v.0.trim().is_empty()).map(|(k, v)| (k.clone(), v.0.clone())).collect(); if !self.composer.trim().is_empty() { m.push((self.draft_key(), self.composer.clone())); } m.sort();
        use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); m.hash(&mut h); let sig = h.finish(); if sig == self.drafts_sig { return; } self.drafts_sig = sig;
        let v: serde_json::Map<String, Value> = m.into_iter().map(|(k, v)| (k, json!(v.chars().take(200_000).collect::<String>()))).collect(); let p = crate::window::drafts_file(&self.dir);
        let w = std::thread::spawn(move || { let _ = hearth_relay::util::write_atomic_private(&p, Value::Object(v).to_string().as_bytes()); }); if closing { let _ = w.join(); }
    }
    pub fn open(&mut self, id: &str) { self.move_draft(id); self.window_draft(id); self.form.remove("find"); self.mods_chat_opened(id); self.api.seed_from_cache(id); self.prefs_for.clear(); self.api.put(&format!("prefs_{id}"), Value::Null); self.form.remove(&format!("prefs_{id}")); self.sel = Some(id.to_string()); self.newc = false; *self.api.watch.lock().unwrap_or_else(|e| e.into_inner()) = id.to_string(); let a = self.api.clone(); let id = id.to_string(); std::thread::spawn(move || a.load_msgs(&id)); }
    pub fn is_busy(&self, id: &str) -> bool { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.sessions.iter().any(|s| s.id == id && s.busy) || st.run.as_ref().map(|r| (r.sid == id || (r.sid.is_empty() && id.is_empty())) && !r.done).unwrap_or(false) }
    pub fn setting(&self, k: &str) -> Value { self.sys.lock().unwrap_or_else(|e| e.into_inner()).settings.get(k).cloned().unwrap_or(Value::Null) }
    /// Writes one setting into the settings file the web-based app uses too.
    pub fn set_setting(&self, k: &str, v: Value) {
        let paths = [self.dir.join("state.json"), hearth_relay::util::home().join(".config/Hearth/state.json")];
        // a fresh computer has no settings file yet: it is made here, so the choice is kept (and every button does something)
        let target = paths.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| paths[0].clone());
        let mut j: Value = std::fs::read_to_string(&target).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"settings": {}, "machines": []}));
        if !j.get("settings").map(|x| x.is_object()).unwrap_or(false) { j["settings"] = json!({}); }
        if let Some(o) = j.get_mut("settings").and_then(|s| s.as_object_mut()) { o.insert(k.to_string(), v.clone()); }
        if let Some(d) = target.parent() { let _ = std::fs::create_dir_all(d); }
        let tmp = target.with_extension("json.native-tmp"); if std::fs::write(&tmp, j.to_string()).is_ok() { let _ = std::fs::rename(&tmp, &target); }
        { let mut s = self.sys.lock().unwrap_or_else(|e| e.into_inner()); if !s.settings.is_object() { s.settings = json!({}); } if let Some(o) = s.settings.as_object_mut() { o.insert(k.to_string(), v); } }
        self.sys_ver.fetch_add(1, Ordering::Relaxed);
    }
    /// A usage level was crossed (or a fresh session began): one notification, once.
    fn notify_usage(&mut self) {
        let (sess, week) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.session.clone(), st.week.clone()) };
        let th: Vec<f64> = self.setting("thresholds").as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_else(|| vec![75.0, 90.0]);
        let focused = self.api.focus.load(Ordering::Relaxed) && !self.flag("notifyFocused", false);
        for (name, l) in [("session", sess), ("week", week)] { if let Some(l) = l {
            if let Some(prev) = self.last_pct.insert(name.to_string(), l.pct) {
                if !focused { for v in &th { if prev < *v && l.pct >= *v { notify("Hearth", &format!("Your {name} usage reached {v}%.")); } }
                    if name == "session" && self.flag("notifyReset", false) && prev >= 50.0 && l.pct < 5.0 { notify("Hearth", "A fresh 5-hour session has begun."); } } } } }
    }
    fn notify_changes(&mut self) {
        self.notify_usage();
        let focused = self.api.focus.load(Ordering::Relaxed) && !self.flag("notifyFocused", false);
        let (n_perm, n_q, n_done) = (self.flag("notifyPerm", true), self.flag("notifyQuestion", true), self.flag("notifyDone", true));
        let focused_perm = focused || !n_perm; let focused_q = focused || !n_q; let focused_done = focused || !n_done;
        let (asks, titles, busy, loaded) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.asks.clone(), st.sessions.iter().map(|s| (s.id.clone(), s.title.clone())).collect::<HashMap<_, _>>(), st.sessions.iter().filter(|s| s.busy).map(|s| s.id.clone()).collect::<HashSet<_>>(), st.loaded) };
        for a in &asks { if self.seen_asks.insert(a.req.clone()) && !(if a.kind == "permission" { focused_perm } else { focused_q }) && loaded { notify(&format!("{}: {}", titles.get(&a.session).cloned().unwrap_or_else(|| "Claude".into()), if a.kind == "permission" { "needs your OK" } else { "has a question" }), &if a.kind == "permission" { crate::chats::wants(&a.tool, &a.detail, &a.desc) } else { a.text.clone() }); } }
        if loaded { for id in self.busy_before.difference(&busy) { if self.first_poll_done && !focused_done && self.notified.get(id).map(|t| t.elapsed().as_secs() > 20).unwrap_or(true) { self.notified.insert(id.clone(), std::time::Instant::now()); notify(&titles.get(id).cloned().unwrap_or_else(|| "Claude".into()), "Claude is done"); } } self.first_poll_done = true; self.busy_before = busy; }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) { if let Some(gl) = gl { self.dock.glass.free(gl); } }
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { self.t.surface.to_normalized_gamma_f32() }
    /// A panic in one frame must never close the window: it is written to the crash log and the app carries on.
    fn update(&mut self, ctx: &egui::Context, f: &mut eframe::Frame) {
        crate::beat(); ctx.request_repaint_after(std::time::Duration::from_secs(2));
        // HEARTH_PROF: how often the window is drawn, and who asks for it
        if std::env::var_os("HEARTH_PROF").is_some() { use std::sync::Mutex; static N: Mutex<Option<(std::time::Instant, u32, std::collections::BTreeMap<String, u32>)>> = Mutex::new(None);
            let mut g = N.lock().unwrap(); let e = g.get_or_insert_with(|| (std::time::Instant::now(), 0, Default::default())); e.1 += 1; for c in ctx.repaint_causes() { *e.2.entry(format!("{c:?}")).or_insert(0) += 1; }
            if e.0.elapsed().as_secs() >= 5 { eprintln!("{} frames in 5 s: {:?}", e.1, e.2); *g = None; } }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.update_body(ctx, f)));
        if r.is_err() {
            self.panics = self.panics.saturating_add(1);
            self.wp_drag = None; self.wp_hold = None; self.rename_id = None; self.form.remove("fs_open"); self.form.remove("icons");
            self.api.toast("Something went wrong on this screen. It is written in the crash log, and Hearth keeps going.");
            if self.panics >= 3 { self.panics = 0; self.tab = Tab::Chats; self.sel = None; self.newc = true; self.panel = false; }   // the same screen failing again and again: start from the chat screen
            ctx.request_repaint();
        } else if self.panics > 0 && self.app_t0.elapsed().as_millis() % 7 == 0 { self.panics = 0; }
    }
}

impl App {
    fn update_body(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let t_start = std::time::Instant::now();
        if self.list_w_saved.is_none() { self.list_w_saved = self.setting("chatListW").as_f64().map(|x| x as f32); }
        if self.chat_w_saved.is_none() { self.chat_w_saved = self.setting("chatW").as_f64().map(|x| x as f32); }
        if crate::window::only().is_none() && self.app_t0.elapsed().as_millis() < 900 && self.form.get("start_done").is_none() && !self.d("mods").is_null() { self.form.insert("start_done".into(), "1".into()); match self.nm_s("start-page").as_deref() { Some("home") => self.tab = Tab::Home, Some("history") => self.tab = Tab::History, Some("settings") => self.tab = Tab::Settings, _ => {} } }
        self.api.focus.store(ctx.input(|i| i.focused), Ordering::Relaxed);
        let ti = match self.tab { Tab::Chats => 0, Tab::Home => 1, Tab::History => 2, Tab::Settings => 3 };
        if ti != self.prev_tab { self.mod_page = None; self.prev_tab = ti; }
        { let rad = match self.nm_s("corners").as_deref() { Some("sharp") => 0.3, Some("round") => 1.25, _ => 1.0 }; ui::set_look(self.dens(), rad); }
        // the look: follows the settings file and the desktop's theme
        let sd = ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(self.sys_dark);
        let ver = self.sys_ver.load(Ordering::Relaxed);
        let nat = self.native_mods(); let nsig = nat.to_string();
        if ver != self.seen_ver || sd != self.sys_dark || nsig != self.mods_sig {
            self.seen_ver = ver; self.sys_dark = sd; self.mods_sig = nsig;
            let nt = self.make_tokens(sd); if nt != self.t { self.t = nt; theme::apply(ctx, &nt); }
            ctx.set_zoom_factor((nat["text-scale"].as_f64().unwrap_or(1.0) * self.setting("textScale").as_f64().unwrap_or(1.0)).clamp(0.7, 2.0) as f32);
        }
        let t = self.t;
        self.api.tab.store(match self.tab { Tab::Home => 1, Tab::History => 2, Tab::Settings => 3, Tab::Chats => 0 }, Ordering::Relaxed);
        if self.last_mods.elapsed().as_secs() >= 5 { self.last_mods = std::time::Instant::now(); let a = self.api.clone(); std::thread::spawn(move || a.load_mods()); }
        // files from the chooser or dropped on the window are attached to the message
        let picked = self.d("picked"); if let Some(l) = picked.as_array() { let l: Vec<String> = l.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(); self.api.put("picked", Value::Null); for f in l { self.add_file(&f); } }
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string())).collect()); if !dropped.is_empty() { self.tab = Tab::Chats; for f in dropped { self.add_file(&f); } }
        if self.app_t0.elapsed().as_secs() < 5 && self.composer.is_empty() && self.sel.is_none() { if let Some((t, _)) = self.drafts.remove("new") { self.composer = t; } }   // what you were writing when Hearth closed
        let one = crate::window::only();
        if let Some(id) = one { if !self.form.contains_key("win_open") { self.form.insert("win_open".into(), "1".into()); self.tab = Tab::Chats; self.open(id); if let Some((t, _)) = self.drafts.remove(id) { self.composer = t; } } }
        self.window_frame(ctx);
        if one.is_none() || !crate::window::main_is_open(&crate::state_dir()) { self.notify_changes(); } self.keep_drafts(ctx.input(|i| i.viewport().close_requested()));   // when the window closes: what stands there now, not what stood there a second ago
        if one.is_none() { self.mods_sync(ctx); self.mods_frame(ctx); }
        // test hook: HEARTH_UI=chats|home|home:plan|history|settings|settings:page|chat|new|new:branch|new:project|model|model:all|open:title|open:title:menu|open:title:panel|open:title:steps|needs|send:text
        // a list that stands N points down: chats:N|home:N|history:N|settings:page:N|nav:N (the list of settings pages)
        // how it looks, in front of any of these and with a + behind each (or alone): dark+ light+ | glass:on+ glass:solid+ (the dock without glass) glass:off+ (the side bar) |
        // lens:A-B-P+ the lens stands still P percent on its way from place A to B (0 Chats, 1 Home, 2 History, 3 Settings; lens:off+ lets go) | server:0+ 1+ 2+ (well, reconnecting, gone; server:auto+)
        // for example HEARTH_UI=light+lens:0-2-50+home:300, or glass:off+server:2+history. Nothing of this is stored.
        // tour:home,1500,history,1500,chat walks through the views, with pauses in ms (to film the moves)
        if let Some(rest) = std::env::var("HEARTH_UI").ok().and_then(|v| v.strip_prefix("tour:").map(|x| x.to_string())) { let (v, more) = rest.split_once(',').unwrap_or((&rest, "")); let more = more.to_string(); let v = v.to_string();
            match v.parse::<u64>() { Ok(ms) => { std::env::remove_var("HEARTH_UI"); let c = ctx.clone(); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(ms)); if !more.is_empty() { std::env::set_var("HEARTH_UI", format!("tour:{more}")); c.request_repaint(); } }); } Err(_) => { std::env::set_var("HEARTH_UI", &v); if !more.is_empty() { self.form.insert("tour_next".into(), more); } } } }
        if let Ok(v) = std::env::var("HEARTH_UI") { std::env::remove_var("HEARTH_UI"); let v = self.test_look(ctx, v);
            if let Some(x) = v.strip_prefix("attach:") { self.tab = Tab::Chats; self.newc = true; for f in x.split(',') { self.add_file(f); } self.composer = "Look at these".into(); }
            else if v == "browse" { self.tab = Tab::Chats; self.newc = true; self.form.insert("fs_open".into(), "1".into()); let r = hearth_relay::util::home().join("projects").to_string_lossy().to_string(); self.fs_load(&r); }
            else if v == "home:plan" { self.tab = Tab::Home; self.wp_sel = Some((chrono::Local::now().format("%w").to_string().parse::<i64>().unwrap_or(0) + 1) % 7); }
            else if let Some((x, y)) = v.split_once(':').and_then(|(a, b)| Some((a, b.parse::<f32>().ok()?))).filter(|x| matches!(x.0, "chats" | "home" | "history" | "nav")) { self.tab = match x { "chats" => Tab::Chats, "home" => Tab::Home, "history" => Tab::History, _ => Tab::Settings }; ui::scroll_to(ctx, x, y); }
            else if v == "new:branch" { self.newc = true; self.form.insert("wt_on".into(), "1".into()); }
            else if v == "new:project" { self.newc = true; self.form.insert("newproj_open".into(), "1".into()); }
            else if v == "needs" { self.form.insert("needs_only".into(), "1".into()); }
            else if v == "model" || v == "model:all" { self.newc = true; self.form.insert("model_open".into(), "1".into()); if v == "model:all" { self.form.insert("model_all".into(), "1".into()); } }
            else if let Some(x) = v.strip_prefix("open:") { let (x, extra) = x.split_once(':').unwrap_or((x, "")); let id = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.title.to_lowercase().contains(&x.to_lowercase())).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); match extra { "panel" => self.panel = true, "menu" => { self.form.insert("chatmenu_open".into(), "1".into()); } "model" => { self.form.insert("model_open".into(), "1".into()); } "steps" => { self.form.insert("steps_open".into(), "1".into()); } _ => {} } } else { std::env::set_var("HEARTH_UI", &v); } }
            else if v == "paste" { self.tab = Tab::Chats; self.newc = true; self.composer = (1..=24).map(|i| format!("line {i} of a long pasted text that goes on a bit")).collect::<Vec<_>>().join("\n"); }
            else if let Some(x) = v.strip_prefix("send:") { self.tab = Tab::Chats; self.newc = true; self.new_talk = true; self.composer = x.to_string(); self.submit("", false); }
            else if let Some(x) = v.strip_prefix("settings:") { self.tab = Tab::Settings; let (pg, extra) = x.split_once(':').unwrap_or((x, "")); self.set_page = pg.to_string(); if extra == "add" { self.form.insert("pair_open".into(), "1".into()); } else if let Ok(y) = extra.parse() { ui::scroll_to(ctx, "settings", y); } }
            else { match v.as_str() { "icons" => self.form.insert("icons".into(), "1".into()).map(|_| ()).unwrap_or(()), "chats" => { self.tab = Tab::Chats; self.sel = None; self.newc = false; } "home" => self.tab = Tab::Home, "history" => self.tab = Tab::History, "settings" => self.tab = Tab::Settings, "new" => { self.newc = true; }
                "chat" => { let id = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| !s.busy).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); } else { std::env::set_var("HEARTH_UI", "chat"); } } _ => {} } } }
        if std::env::var("HEARTH_UI").is_err() { if let Some(m) = self.form.remove("tour_next") { std::env::set_var("HEARTH_UI", format!("tour:{m}")); ctx.request_repaint(); } }
        // a new chat that got its id: follow it
        let follow = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); if (self.newc || self.sel.is_none()) && self.following { st.run.as_ref().filter(|r| !r.sid.is_empty()).map(|r| r.sid.clone()) } else { None } };
        if let Some(sid) = follow { self.following = false; let mine = (std::mem::take(&mut self.composer), std::mem::take(&mut self.files)); self.open(&sid); (self.composer, self.files) = mine; }   // what you typed meanwhile is for this chat
        else if self.following && self.st.lock().unwrap_or_else(|e| e.into_inner()).run.is_none() { self.following = false; }
        // the next queued message goes out when Claude is free
        if let Some(id) = self.sel.clone() { if !self.is_busy(&id) { if let Some(next) = self.queue.get_mut(&id).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) }) { let more = self.how_extra(self.is_talk(&id)); self.api.send(id.clone(), next, String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), more, "code", false, None, String::new(), String::new()); } } }
        { let b = self.d("steer_back"); if let (Some(i), Some(x)) = (b["id"].as_str(), b["text"].as_str()) { self.queue.entry(i.to_string()).or_default().push(x.to_string()); self.api.put("steer_back", Value::Null); } }   // it could not be told during the work: it waits its turn

        let places = one.is_none() || self.tab != Tab::Chats; let side = self.side_bar();   // a window of one chat has no list and no places
        if places && side { self.rail(ctx); }
        self.mod_panels(ctx);
        if places && !side { self.show_dock(ctx); } else { self.dock.none(); }   // before the page: what you choose is there in the same frame
        let ti = if ti == self.tab as usize { ti } else { self.mod_page = None; self.prev_tab = self.tab as usize; self.prev_tab };
        egui::CentralPanel::default().frame(egui::Frame::none().fill(t.surface)).show(ctx, |ui| {
            // another place: it fades in as one piece, once
            let age = if t.motion { ui::age(ctx, Id::new(("place", ti, self.mod_page.is_some()))) } else { 9.0 };
            ctx.data_mut(|d| d.insert_temp(Id::new("place_age"), age));
            ui::enter(ui, age, 8.0, |ui| {
                if self.mod_page.is_some() { self.mod_page_view(ui); return; }
                match self.tab { Tab::Chats => self.chats_page(ui), Tab::Home => self.home_page(ui), Tab::History => self.history_page(ui), Tab::Settings => self.settings_page(ui) }
            });
        });
        if self.form.contains_key("icons") { self.icon_sheet(ctx); }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {   // files over the window: say where they will go
            egui::Area::new(Id::new("dropveil")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).interactable(false).show(ctx, |ui| { let r = ctx.screen_rect(); let a = ctx.animate_bool_with_time(Id::new("dropv"), true, 0.15);
                ui.painter().rect_filled(r, Rounding::ZERO, t.primary.gamma_multiply(0.18 * a)); let c = r.shrink(18.0); ui.painter().rect_stroke(c, Rounding::same(28.0), egui::Stroke::new(2.0, t.primary.gamma_multiply(a)));
                svg::icon(ui.painter(), "paperclip", c.center() - vec2(0.0, 20.0), 36.0, t.on_surface.gamma_multiply(a)); ui.painter().text(c.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, "Drop to attach", ui::medium(18.0), t.on_surface.gamma_multiply(a)); });
        }
        self.shortcuts(ctx);
        if one.is_none() { self.update_popup(ctx); self.corner_cards(ctx); self.patch_notes(ctx); }
        self.rename_dialog(ctx);
        self.folder_browser(ctx);
        self.toast(ctx);
        if std::env::var("HEARTH_PROF").is_ok() { let ms = t_start.elapsed().as_secs_f32() * 1000.0; if ms > 5.0 { eprintln!("frame {:.1} ms", ms); } }
    }
}

// ───────────────────────── the places, always at the left ─────────────────────────
impl App {
    /// Ultracode uses a lot more, so it stays with the chat you chose it for: a new chat starts without it (an old server's "ultracode" effort becomes Extra high), and with agents doing the work.
    pub fn fresh_prefs(&mut self) { self.ultra = false; self.delegate = true; if self.effort == "ultracode" { self.effort = "xhigh".into(); } }
    pub fn start_new_chat(&mut self) { self.fresh_prefs(); self.tab = Tab::Chats; self.mod_page = None; self.move_draft("new"); self.newc = true; self.following = false; self.sel = None; self.form.remove("fresh_from"); self.form.remove("find"); self.api.ctx.memory_mut(|m| m.request_focus(Id::new("composer_in"))); *self.api.watch.lock().unwrap_or_else(|e| e.into_inner()) = String::new(); }

    /// The part of the test hook that says how things look: takes its words from the front, gives back the rest.
    fn test_look(&mut self, ctx: &egui::Context, v: String) -> String {
        use crate::glass::Force; let mut v = v.as_str();
        loop { let (one, rest) = v.split_once('+').unwrap_or((v, "")); let (k, x) = one.split_once(':').unwrap_or((one, ""));
            match (k, x) {
                ("dark" | "light", "") => { std::env::set_var("HEARTH_LOOK", k); self.sys_ver.fetch_add(1, Ordering::Relaxed); }
                ("glass", "on" | "solid" | "off") => self.dock.forced = Some(match x { "on" => Force::Glass, "solid" => Force::Solid, _ => Force::SideBar }),
                ("server", _) if !x.is_empty() => self.dock.server = x.parse().ok().map(|n: u8| n.min(2)),
                ("lens", _) if !x.is_empty() => { let n: Vec<usize> = x.split('-').filter_map(|p| p.parse().ok()).collect(); self.dock.frozen = match n[..] { [a, b, p] if a != b && a < 4 && b < 4 => Some((a, b, p.min(100) as f32 / 100.0)), _ => None }; }
                _ => return v.to_string(),
            }
            ctx.request_repaint(); v = rest;
        }
    }

    /// A narrow window shows the list or the chat, not both squeezed together. "Chats" (or the arrow in the chat) goes back to the list.
    pub fn one_pane(&self, ctx: &egui::Context) -> bool { ctx.screen_rect().width() < 740.0 }

    /// To one of the places. "Chats" while you are there, in a narrow window: back to the list.
    pub fn go_to(&mut self, ctx: &egui::Context, tab: Tab) { if tab == Tab::Chats && self.tab == Tab::Chats && self.one_pane(ctx) { self.sel = None; self.newc = false; } self.tab = tab; self.mod_page = None; }
    /// How the server is doing: 0 well, 1 it missed an answer or two ("reconnecting", not "offline"), 2 gone.
    fn server_state(&self) -> u8 { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); if !st.online { 2 } else if st.hub_linked { st.hub_state.min(2) } else { 0 } }
    /// The side bar instead of the glass dock: your choice in Settings, or a mod that puts the bar at the right.
    pub fn side_bar(&self) -> bool { match self.dock.forced { Some(f) => f == crate::glass::Force::SideBar, None => !self.flag("glassDock", true) || self.nm_s("dock-align").as_deref() == Some("right") } }
    /// The four places and New chat, on glass at the bottom left. In Chats it fits in the column of the list, and it is the same size everywhere.
    fn show_dock(&mut self, ctx: &egui::Context) {
        let t = self.t; let area = ctx.available_rect(); let one = self.one_pane(ctx); let list = self.list_w(area.width());
        let in_chat = self.newc || self.sel.is_some() || self.starting(); let chats = self.tab == Tab::Chats && self.mod_page.is_none();
        let v = crate::glass::View { area, column: if one { area.width() - 24.0 } else { list - 12.0 }, fade_to: if chats && !one { area.left() + list } else { area.right() },
            at: self.mod_page.is_none().then_some(self.tab as usize), asks: self.st.lock().unwrap_or_else(|e| e.into_inner()).asks.len(), server: self.server_state(), status: self.nm_b("dock-status") != Some(false),
            away: one && chats && in_chat, key: if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" } };
        match self.dock.show(ctx, &t, v) { Some(crate::glass::Pick::New) => self.start_new_chat(), Some(crate::glass::Pick::Place(i)) => self.go_to(ctx, [Tab::Chats, Tab::Home, Tab::History, Tab::Settings][i.min(3)]), None => {} }
    }

    /// New chat, the four places and how the server is doing. It stands in the same spot on every page, so your hand learns where things are.
    fn rail(&mut self, ctx: &egui::Context) {
        let t = self.t; const W: f32 = 88.0;
        let asks = self.st.lock().unwrap_or_else(|e| e.into_inner()).asks.len(); let state = self.dock.server.unwrap_or_else(|| self.server_state());
        let panel = if self.nm_s("dock-align").as_deref() == Some("right") { egui::SidePanel::right("rail") } else { egui::SidePanel::left("rail") };
        panel.exact_width(W).resizable(false).show_separator_line(false).frame(egui::Frame::none().fill(t.surface)).show(ctx, |ui| {
            let full = ui.max_rect(); let cx = full.center().x; let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
            // a new chat: the main action, in the accent
            let r = Rect::from_min_size(pos2(cx - 28.0, full.top() + 16.0), vec2(56.0, 56.0));
            let resp = ui.interact(r.expand2(vec2(8.0, 0.0)).with_max_y(r.bottom() + 20.0), Id::new("rail_new"), Sense::click());
            let (h, _, _) = ui::state(ui, &resp, false, "f"); let rr = ui::elastic_rect(ui, &resp, r, &t);
            ui.painter().rect_filled(rr, Rounding::same(18.0), ui::lerp(t.primary, t.on_primary, h * 0.12));
            svg::icon(ui.painter(), "plus", r.center(), 26.0, t.on_primary);
            ui.painter().text(pos2(cx, r.bottom() + 12.0), Align2::CENTER_CENTER, "New chat", ui::medium(12.0), t.on_surface);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{key}+N")).clicked() { self.start_new_chat(); }
            // the places: one marker glides to the chosen one
            let tabs = [(Tab::Chats, "sessions", "Chats"), (Tab::Home, "house", "Home"), (Tab::History, "history", "History"), (Tab::Settings, "settings", "Settings")];
            let top = r.bottom() + 40.0; let step = 64.0; let here = self.mod_page.is_none();
            let idx = tabs.iter().position(|x| x.0 == self.tab).unwrap_or(0);
            let y = ui::glide(ctx, Id::new("rail_marker"), idx as f32 * step, 22.0, t.motion);
            if here { ui.painter().rect_filled(Rect::from_min_size(pos2(cx - 30.0, top + y), vec2(60.0, 32.0)), Rounding::same(16.0), t.secondary_container); }
            for (i, (tab, icon, name)) in tabs.into_iter().enumerate() {
                let c = Rect::from_min_size(pos2(cx - 30.0, top + i as f32 * step), vec2(60.0, 32.0));
                let resp = ui.interact(Rect::from_min_size(pos2(full.left() + 4.0, c.top() - 4.0), vec2(W - 8.0, step - 4.0)), Id::new(("tab", i)), Sense::click());
                let on = here && i == idx; let (h, _, a) = ui::state(ui, &resp, on, "d");
                ui.painter().rect_filled(c, Rounding::same(16.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.08), h * (1.0 - a)));
                ui::ripple(ui, &resp, c, t.on_surface.gamma_multiply(0.12), &t);
                svg::icon(ui.painter(), icon, c.center(), 22.0, ui::lerp(t.on_variant, t.on_secondary_container, a));
                ui.painter().text(pos2(cx, c.bottom() + 11.0), Align2::CENTER_CENTER, name, ui::medium(12.0), ui::lerp(t.on_variant, t.on_surface, a));
                if tab == Tab::Chats && asks > 0 { let p = pos2(cx + 14.0, c.top() + 6.0); ui.painter().circle_filled(p, 8.0, theme::danger().0); ui.painter().text(p, Align2::CENTER_CENTER, asks.min(9).to_string(), ui::medium(10.5), theme::danger().1); }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{key}+{}", i + 1)).clicked() { self.go_to(ctx, tab); }
            }
            // how the server is doing
            if self.nm_b("dock-status") != Some(false) {
                let (word, c, tip) = match state { 0 => ("Online", t.ok, "The server answers"), 1 => ("Reconnecting", Color32::from_rgb(217, 164, 65), "The server missed an answer. Hearth tries again by itself."), _ => ("Offline", t.error, "The server does not answer. Hearth keeps trying by itself.") };
                let r = Rect::from_center_size(pos2(cx, full.bottom() - 30.0), vec2(W - 8.0, 36.0));
                ui.painter().circle_filled(pos2(cx, r.top() + 7.0), 4.0, c); ui.painter().text(pos2(cx, r.top() + 24.0), Align2::CENTER_CENTER, word, egui::FontId::proportional(12.0), t.on_variant);
                ui.interact(r, Id::new("rail_status"), Sense::hover()).on_hover_text(tip);
            }
        });
    }

    /// The bottom (`up`, less than 0) of something at the bottom of the window that starts at `left`: higher when it would lie on the dock.
    fn above_dock(&self, ctx: &egui::Context, left: f32, up: f32) -> f32 { match self.dock.over { Some(d) if left < d.right() + 12.0 => up.min(d.top() - 12.0 - ctx.screen_rect().bottom()), _ => up } }
    /// "A new version is ready": the notes, and Later / Update now.
    fn update_popup(&mut self, ctx: &egui::Context) {
        let t = self.t; let up = self.d("update"); let latest = api::s(&up, "latest");
        if latest.is_empty() || self.setting("updLater").as_str() == Some(&latest) || self.val("upd_closed") == latest { return; }
        let cur = env!("CARGO_PKG_VERSION"); let vn = |v: &str| { let mut p = v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) };
        if vn(&latest) <= vn(cur) { return; }
        egui::Area::new(Id::new("updpopup")).order(egui::Order::Foreground).anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, self.above_dock(ctx, ctx.screen_rect().right() - 410.0, -18.0))).show(ctx, |ui| {
            egui::Frame::none().fill(t.container).rounding(Rounding::same(24.0)).inner_margin(egui::Margin::same(20.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 6.0), blur: 24.0, spread: 0.0, color: Color32::from_black_alpha(90) }).show(ui, |ui| {
                ui.set_width(340.0);
                ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); svg::icon(ui.painter(), "cloud_download", r.center(), 22.0, t.primary); ui.label(RichText::new("A new version is ready").font(ui::medium(17.0)).color(t.on_surface)); });
                ui.label(ui::muted(&t, &format!("Hearth {latest} is available on GitHub."), 13.0)); ui.add_space(8.0);
                let body = api::s(&up, "body");
                if !body.is_empty() { egui::Frame::none().fill(t.lowest).rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, "What is new", 12.5).color(t.on_variant)); ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(150.0).id_source("updnotes").show(ui, |ui| { crate::md::render(ui, &body.chars().take(2000).collect::<String>(), &t); }); }); ui.add_space(8.0); }
                ui.label(ui::muted(&t, "This app downloads the new version and restarts.", 12.5)); ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button(ui, &t, "Update now", Kind::Filled, true).clicked() { if cfg!(any(target_os = "linux", windows)) { self.api.install_update(latest.clone()); } else { crate::settings::open_url(&api::s(&up, "url")); } }
                    if ui::button(ui, &t, "Later", Kind::Outlined, true).clicked() { self.set_setting("updLater", json!(latest.clone())); }
                });
            });
        });
    }
    /// A sheet of every icon with its name (to look at them: HEARTH_UI=icons).
    fn icon_sheet(&mut self, ctx: &egui::Context) {
        let t = self.t; let names = crate::svg::names();
        egui::Area::new(Id::new("iconsheet")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
            let r = ctx.screen_rect(); ui.painter().rect_filled(r, Rounding::ZERO, t.surface);
            let cols = ((r.width() / 110.0) as usize).max(1);
            for (i, n) in names.iter().enumerate() { let (x, y) = ((i % cols) as f32 * 110.0 + 55.0, (i / cols) as f32 * 84.0 + 40.0);
                crate::svg::icon(ui.painter(), n, pos2(x, y), 28.0, t.on_surface); ui.painter().text(pos2(x, y + 24.0), Align2::CENTER_CENTER, *n, egui::FontId::proportional(11.0), t.on_variant); }
        });
    }
    fn toast(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let toast = { let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner()); if st.toast.as_ref().map(|x| x.1.elapsed().as_secs_f32() > 4.0).unwrap_or(false) { st.toast = None; } st.toast.clone() };
        if let Some((text, at)) = toast {
            let el = at.elapsed().as_secs_f32(); let (p, out) = if t.motion { (ui::ease(el), ((el - 3.8) / 0.2).clamp(0.0, 1.0)) } else { (1.0, 0.0) }; let a = p * (1.0 - out);
            let rise = (1.0 - p) * 8.0; let up = if self.tab == Tab::Chats { -150.0 } else { -28.0 };   // above the message box
            // each text its own size: a short text after a long one (or the other way round) kept the old width and broke in the wrong place
            let wrap = (ctx.screen_rect().width() - 80.0).clamp(160.0, 560.0);   // not inside fonts(): that holds the lock screen_rect needs
            let g = ctx.fonts(|f| f.layout(text.clone(), egui::FontId::proportional(14.0), t.surface.gamma_multiply(a), wrap));
            let up = self.above_dock(ctx, ctx.screen_rect().center().x - g.size().x / 2.0 - 16.0, up);
            egui::Area::new(Id::new(("toast", &text))).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0.0, up + rise)).interactable(false).show(ctx, |ui| {
                egui::Frame::none().fill(t.on_surface.gamma_multiply(a)).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::symmetric(16.0, 11.0)).show(ui, |ui| { let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover()); ui.painter().galley(r.min, g.clone(), t.surface); });
            });
            if p < 1.0 || el > 3.75 { ctx.request_repaint(); } else { ctx.request_repaint_after(std::time::Duration::from_secs_f32((3.8 - el).max(0.01))); }   // every frame while it moves, none while it stands
        }
    }
}

fn read_drafts(f: &std::path::Path) -> HashMap<String, (String, Vec<(String, String)>)> { std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<HashMap<String, String>>(&t).ok()).unwrap_or_default().into_iter().map(|(k, v)| (k, (v, vec![]))).collect() }

/// A desktop notification, in its own process so it can never freeze the window.
pub fn notify(title: &str, body: &str) {
    let (t, b) = (title.chars().take(100).collect::<String>(), body.chars().take(240).collect::<String>());
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")] { let _ = std::process::Command::new("notify-send").args(["-a", "Hearth", "-t", "8000", &t, &b]).status(); }
        #[cfg(target_os = "macos")] { let _ = std::process::Command::new("osascript").args(["-e", &format!("display notification {:?} with title {:?}", b, t)]).status(); }
        #[cfg(windows)] { use std::os::windows::process::CommandExt; let esc = |s: &str| s.replace('\'', "''"); let ps = format!("[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime];$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);$n=$x.GetElementsByTagName('text');$n.Item(0).AppendChild($x.CreateTextNode('{}'))|Out-Null;$n.Item(1).AppendChild($x.CreateTextNode('{}'))|Out-Null;[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Hearth').Show([Windows.UI.Notifications.ToastNotification]::new($x))", esc(&t), esc(&b)); let _ = std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps]).creation_flags(0x0800_0000).status(); }
    });
}
pub fn _keep(_: &Stroke, _: &HashMap<String, Value>, _: Value, _: &api::Store) { let _ = json!(null); }
