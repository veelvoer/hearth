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
    pub tab: Tab, pub t: Tok, pub sys: SharedSys, pub sys_ver: Arc<std::sync::atomic::AtomicU64>, pub seen_ver: u64, pub sys_dark: bool,
    pub sel: Option<String>, pub newc: bool, pub new_cwd: String, pub new_talk: bool, pub panel: bool,
    pub search: String, pub composer: String, pub mode: String, pub model: String, pub effort: String, pub project: String,
    pub queue: HashMap<String, Vec<String>>, pub open_tools: HashSet<String>,
    pub hist_filter: usize, pub hist_search: String, pub set_page: String, pub set_search: String,
    pub pair_addr: String, pub pair_code: String, pub pairing: bool,
    pub nat_cache: std::cell::RefCell<(std::time::Instant, Value)>, pub mach_cache: std::cell::RefCell<(std::time::Instant, Vec<Value>)>, pub list_w_saved: Option<f32>, pub chat_w_saved: Option<f32>, pub panics: u8, pub following: bool, pub files: Vec<(String, String)>, pub composer_h: f32, pub rename_id: Option<String>, pub chat_filter: String, pub prefs_for: HashSet<String>, pub mods_sig: String, pub last_mods: std::time::Instant, pub app_t0: std::time::Instant, pub wp_hold: Option<std::time::Instant>, pub wp_ptr: usize, pub wp_drag: Option<(usize, f64)>, pub wp_sel: Option<i64>, pub slide_t0: std::time::Instant, pub form: HashMap<String, String>, pub prev_tab: usize, pub slide: f32, pub msg_known: HashMap<String, usize>, pub msg_seen: HashMap<String, std::time::Instant>, pub page_t0: std::time::Instant, pub last_fetch: std::time::Instant, pub last_pct: HashMap<String, f64>, pub seen_asks: HashSet<String>, pub notified: HashMap<String, std::time::Instant>, pub busy_before: HashSet<String>, pub first_poll_done: bool,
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
        { let a = api.clone(); std::thread::spawn(move || { loop { a.check_update(); std::thread::sleep(std::time::Duration::from_secs(1800)); } }); }
        App { api, st, dir, mods_rt: vec![], mods_check: std::time::Instant::now(), mods_tick_at: std::time::Instant::now(), mods_errors: HashMap::new(), mods_failed: HashMap::new(), mods_over: HashMap::new(), mod_page: None, mods_static: Value::Null, mods_static_at: std::time::Instant::now(), mods_prev_tab: String::new(), tab: Tab::Chats, t, sys, sys_ver: ver, seen_ver: 1, sys_dark, sel: None, newc: false, new_cwd: String::new(), new_talk: false, panel: false, search: String::new(), composer: String::new(),
            mode: "auto".into(), model: String::new(), effort: String::new(), project: String::new(), queue: HashMap::new(), open_tools: HashSet::new(), hist_filter: 0, hist_search: String::new(), set_page: "devices".into(), set_search: String::new(),
            pair_addr: String::new(), pair_code: String::new(), pairing: false, nat_cache: std::cell::RefCell::new((std::time::Instant::now() - std::time::Duration::from_secs(60), Value::Null)), mach_cache: std::cell::RefCell::new((std::time::Instant::now() - std::time::Duration::from_secs(60), vec![])), list_w_saved: None, chat_w_saved: None, panics: 0, following: false, files: vec![], composer_h: 150.0, rename_id: None, chat_filter: String::new(), prefs_for: HashSet::new(), mods_sig: String::new(), last_mods: std::time::Instant::now() - std::time::Duration::from_secs(60), app_t0: std::time::Instant::now(), wp_hold: None, wp_ptr: 0, wp_drag: None, wp_sel: None, slide_t0: std::time::Instant::now(), form: HashMap::new(), prev_tab: 0, slide: 1.0, msg_known: HashMap::new(), msg_seen: HashMap::new(), page_t0: std::time::Instant::now(), last_fetch: std::time::Instant::now() - std::time::Duration::from_secs(60), last_pct: HashMap::new(), seen_asks: HashSet::new(), notified: HashMap::new(), busy_before: HashSet::new(), first_poll_done: false }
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
        let w = if self.nm_b("chat-width-resizable") == Some(true) { self.chat_w_saved.or(self.nm_f("chat-width").map(|x| x as f32)) } else { self.nm_f("chat-width").map(|x| x as f32) }.unwrap_or(820.0);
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
    pub fn open(&mut self, id: &str) { self.mods_chat_opened(id); self.api.seed_from_cache(id); self.prefs_for.clear(); self.api.put(&format!("prefs_{id}"), Value::Null); self.form.remove(&format!("prefs_{id}")); self.sel = Some(id.to_string()); self.newc = false; *self.api.watch.lock().unwrap_or_else(|e| e.into_inner()) = id.to_string(); let a = self.api.clone(); let id = id.to_string(); std::thread::spawn(move || a.load_msgs(&id)); }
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
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { self.t.surface.to_normalized_gamma_f32() }
    /// A panic in one frame must never close the window: it is written to the crash log and the app carries on.
    fn update(&mut self, ctx: &egui::Context, f: &mut eframe::Frame) {
        crate::beat(); ctx.request_repaint_after(std::time::Duration::from_secs(2));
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
        if self.app_t0.elapsed().as_millis() < 900 && self.form.get("start_done").is_none() && !self.d("mods").is_null() { self.form.insert("start_done".into(), "1".into()); match self.nm_s("start-page").as_deref() { Some("home") => self.tab = Tab::Home, Some("history") => self.tab = Tab::History, Some("settings") => self.tab = Tab::Settings, _ => {} } }
        self.api.focus.store(ctx.input(|i| i.focused), Ordering::Relaxed);
        // a new place: the page travels in on a spring and its cards arrive one after another
        let ti = match self.tab { Tab::Chats => 0, Tab::Home => 1, Tab::History => 2, Tab::Settings => 3 };
        if ti != self.prev_tab { self.mod_page = None; self.slide = if ti > self.prev_tab { 1.0 } else { -1.0 }; self.prev_tab = ti; self.page_t0 = std::time::Instant::now(); self.slide_t0 = self.page_t0; }
        let age = self.page_t0.elapsed().as_secs_f32() / std::env::var("HEARTH_SLOWMO").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        { let rad = match self.nm_s("corners").as_deref() { Some("sharp") => 0.3, Some("round") => 1.25, _ => 1.0 }; ui::set_look(self.dens(), rad); }
        ctx.data_mut(|d| { d.insert_temp(Id::new("page_age"), age); d.insert_temp(Id::new("card_i"), 0usize); d.insert_temp(Id::new("row_i"), 0usize); });
        // the look: follows the settings file and the desktop's theme
        let sd = ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(self.sys_dark);
        let ver = self.sys_ver.load(Ordering::Relaxed);
        let nat = self.native_mods(); let nsig = nat.to_string();
        if ver != self.seen_ver || sd != self.sys_dark || nsig != self.mods_sig {
            self.seen_ver = ver; self.sys_dark = sd; self.mods_sig = nsig;
            let nt = self.make_tokens(sd); if nt != self.t { self.t = nt; theme::apply(ctx, &nt); }
            ctx.set_zoom_factor(nat["text-scale"].as_f64().unwrap_or(1.0) as f32);
        }
        let t = self.t;
        self.api.tab.store(match self.tab { Tab::Home => 1, Tab::History => 2, Tab::Settings => 3, Tab::Chats => 0 }, Ordering::Relaxed);
        if self.last_mods.elapsed().as_secs() >= 5 { self.last_mods = std::time::Instant::now(); let a = self.api.clone(); std::thread::spawn(move || a.load_mods()); }
        // files from the chooser or dropped on the window are attached to the message
        let picked = self.d("picked"); if let Some(l) = picked.as_array() { let l: Vec<String> = l.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(); self.api.put("picked", Value::Null); for f in l { self.add_file(&f); } }
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string())).collect()); if !dropped.is_empty() { self.tab = Tab::Chats; for f in dropped { self.add_file(&f); } }
        self.notify_changes();
        self.mods_sync(ctx); self.mods_frame(ctx);
        // test hook: HEARTH_UI=home|home:plan|history|settings|chat|new|new:branch|new:project|model|model:all|open:title|open:title:menu|open:title:panel|open:title:steps|needs|send:text
        if let Ok(v) = std::env::var("HEARTH_UI") { std::env::remove_var("HEARTH_UI");
            if let Some(x) = v.strip_prefix("attach:") { self.tab = Tab::Chats; self.newc = true; for f in x.split(',') { self.add_file(f); } self.composer = "Look at these".into(); }
            else if v == "browse" { self.tab = Tab::Chats; self.newc = true; self.form.insert("fs_open".into(), "1".into()); let r = hearth_relay::util::home().join("projects").to_string_lossy().to_string(); self.fs_load(&r); }
            else if v == "home:plan" { self.tab = Tab::Home; self.wp_sel = Some((chrono::Local::now().format("%w").to_string().parse::<i64>().unwrap_or(0) + 1) % 7); }
            else if let Some(x) = v.strip_prefix("home:") { self.tab = Tab::Home; self.form.insert("test_scroll".into(), x.into()); }
            else if v == "new:branch" { self.newc = true; self.form.insert("wt_on".into(), "1".into()); }
            else if v == "new:project" { self.newc = true; self.form.insert("newproj_open".into(), "1".into()); }
            else if v == "needs" { self.form.insert("needs_only".into(), "1".into()); }
            else if v == "model" || v == "model:all" { self.newc = true; self.form.insert("model_open".into(), "1".into()); if v == "model:all" { self.form.insert("model_all".into(), "1".into()); } }
            else if let Some(x) = v.strip_prefix("open:") { let (x, extra) = x.split_once(':').unwrap_or((x, "")); let id = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.title.to_lowercase().contains(&x.to_lowercase())).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); match extra { "panel" => self.panel = true, "menu" => { self.form.insert("chatmenu_open".into(), "1".into()); } "model" => { self.form.insert("model_open".into(), "1".into()); } "steps" => { self.form.insert("steps_open".into(), "1".into()); } _ => {} } } else { std::env::set_var("HEARTH_UI", &v); } }
            else if v == "paste" { self.tab = Tab::Chats; self.newc = true; self.composer = (1..=24).map(|i| format!("line {i} of a long pasted text that goes on a bit")).collect::<Vec<_>>().join("\n"); }
            else if let Some(x) = v.strip_prefix("send:") { self.tab = Tab::Chats; self.newc = true; self.new_talk = true; self.composer = x.to_string(); self.submit("", false); }
            else if let Some(x) = v.strip_prefix("settings:") { self.tab = Tab::Settings; let (pg, extra) = x.split_once(':').unwrap_or((x, "")); self.set_page = pg.to_string(); if extra == "add" { self.form.insert("pair_open".into(), "1".into()); } else if !extra.is_empty() { self.form.insert("test_scroll".into(), extra.into()); } }
            else { match v.as_str() { "icons" => self.form.insert("icons".into(), "1".into()).map(|_| ()).unwrap_or(()), "home" => self.tab = Tab::Home, "history" => self.tab = Tab::History, "settings" => self.tab = Tab::Settings, "new" => { self.newc = true; }
                "chat" => { let id = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| !s.busy).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); } else { std::env::set_var("HEARTH_UI", "chat"); } } _ => {} } } }
        // a new chat that got its id: follow it
        let follow = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); if (self.newc || self.sel.is_none()) && self.following { st.run.as_ref().filter(|r| !r.sid.is_empty()).map(|r| r.sid.clone()) } else { None } };
        if let Some(sid) = follow { self.following = false; self.open(&sid); }
        // the next queued message goes out when Claude is free
        if let Some(id) = self.sel.clone() { if !self.is_busy(&id) { if let Some(next) = self.queue.get_mut(&id).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) }) { self.api.send(id.clone(), next, String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), "code", false, None); } } }

        self.mod_panels(ctx);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(t.surface)).show(ctx, |ui| {
            // the dock has its own strip under every page but Chats (there it stands at the foot of the list): a page ends above it
            let mut room = ui.max_rect(); if !self.dock_side() { room.max.y -= Self::DOCK_H; ui.painter().line_segment([pos2(ui.max_rect().left(), room.max.y), pos2(ui.max_rect().right(), room.max.y)], Stroke::new(1.0, t.outline_variant)); }
            ui.allocate_ui_at_rect(room, |ui| { ui.set_clip_rect(room.intersect(ui.clip_rect()));
            if self.mod_page.is_some() { self.mod_page_view(ui); return; }
            match self.tab { Tab::Chats => self.chats_page(ui), Tab::Home => self.home_page(ui), Tab::History => self.history_page(ui), Tab::Settings => self.settings_page(ui) }
            });
        });
        let slow = std::env::var("HEARTH_SLOWMO").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        let sage = self.slide_t0.elapsed().as_secs_f32() / slow;
        if t.motion && sage < 0.9 {
            let p = ui::spring_p(sage); let sc = 1.0 - (1.0 - p) * 0.02; let c = ctx.screen_rect().center();
            ctx.transform_layer_shapes(egui::LayerId::background(), egui::emath::TSTransform { scaling: sc, translation: vec2((1.0 - p) * 40.0 * self.slide, 0.0) + c.to_vec2() * (1.0 - sc) });
            ctx.request_repaint();
        }
        if self.form.contains_key("icons") { self.icon_sheet(ctx); }
        self.dock(ctx);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {   // files over the window: say where they will go
            egui::Area::new(Id::new("dropveil")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).interactable(false).show(ctx, |ui| { let r = ctx.screen_rect(); let a = ctx.animate_bool_with_time(Id::new("dropv"), true, 0.15);
                ui.painter().rect_filled(r, Rounding::ZERO, t.primary.gamma_multiply(0.18 * a)); let c = r.shrink(18.0); ui.painter().rect_stroke(c, Rounding::same(28.0), egui::Stroke::new(2.0, t.primary.gamma_multiply(a)));
                svg::icon(ui.painter(), "paperclip", c.center() - vec2(0.0, 20.0), 36.0, t.on_surface.gamma_multiply(a)); ui.painter().text(c.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, "Drop to attach", ui::medium(18.0), t.on_surface.gamma_multiply(a)); });
        }
        self.update_popup(ctx);
        self.shortcuts(ctx);
        self.corner_cards(ctx);
        self.patch_notes(ctx);
        self.rename_dialog(ctx);
        self.folder_browser(ctx);
        self.toast(ctx);
        if std::env::var("HEARTH_PROF").is_ok() { let ms = t_start.elapsed().as_secs_f32() * 1000.0; if ms > 5.0 { eprintln!("frame {:.1} ms", ms); } }
    }
}

// ───────────────────────── the floating dock ─────────────────────────
impl App {
    /// Is the dock at the foot of the chat list (Chats), or on its own strip at the bottom of the window (everywhere else)?
    pub fn dock_side(&self) -> bool { self.tab == Tab::Chats && self.mod_page.is_none() }
    /// The room the dock takes at the bottom: nothing of a page is ever drawn there.
    pub const DOCK_H: f32 = 92.0;
    /// A list that a mod made very narrow has no room for the button in the dock: it moves to the top of the list.
    pub fn dock_fab(&self, total: f32) -> bool { !self.dock_side() || self.list_w(total) >= 322.0 }
    pub fn start_new_chat(&mut self) { self.tab = Tab::Chats; self.mod_page = None; self.newc = true; self.following = false; self.sel = None; self.composer.clear(); self.files.clear(); *self.api.watch.lock().unwrap_or_else(|e| e.into_inner()) = String::new(); }

    fn dock(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let (online, asks, hub_state, hub_linked) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.online, st.asks.len(), st.hub_state, st.hub_linked) };
        // the pill says how the server is doing; a miss or two is "reconnecting", not "unreachable"
        let state = if !online { 2 } else if hub_linked { hub_state } else { 0 };
        let sr = ctx.screen_rect(); let lw = self.list_w(sr.width()); let side = self.dock_side(); let fab = self.dock_fab(sr.width());
        let room = lw - 12.0; let tw = if side { ((room - if fab { 74.0 } else { 0.0 } - 8.0) / 4.0).clamp(44.0, 62.0) } else { 74.0 };   // the width of one tab
        let bar_w = 4.0 * tw + 8.0;
        let align = self.nm_s("dock-align").unwrap_or_default(); let pill_off = self.nm_b("dock-status") == Some(false) || sr.width() < 560.0;
        let target = if side { sr.left() + 12.0 + room / 2.0 } else { match align.as_str() { "left" => sr.left() + 20.0 + 330.0, "right" => sr.right() - 20.0 - 330.0, _ => sr.center().x } };
        let (dx, _) = ui::spring(ctx, Id::new("dock_x"), target, 0.8, 300.0, t.motion);
        let pa = if pill_off { 0.0 } else if t.motion { ctx.animate_bool_with_time_and_easing(Id::new("dock_pill"), !side, 0.25, egui::emath::easing::cubic_out) } else if side { 0.0 } else { 1.0 };
        egui::Area::new(Id::new("dock")).order(egui::Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(dx, sr.bottom() - 12.0 + if t.motion { (1.0 - ui::spring_p(self.app_t0.elapsed().as_secs_f32() - 0.1)) * 90.0 } else { 0.0 })).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.horizontal_centered(|ui| {
                // the status of the server
                let label = match state { 0 => "Server online", 1 => "Reconnecting…", _ => "Server unreachable" };
                let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), t.on_variant);
                if pa > 0.01 {
                    let full_w = g.size().x + 44.0;
                    let (r, _) = ui.allocate_exact_size(vec2(full_w * pa, 40.0), Sense::hover());
                    let pt = ui.painter().with_clip_rect(r);
                    pt.circle_filled(pos2(r.left() + 18.0, r.center().y), 4.0, (match state { 0 => t.ok, 1 => egui::Color32::from_rgb(217, 164, 65), _ => t.error }).gamma_multiply(pa));
                    pt.galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, t.on_variant.gamma_multiply(pa));
                }
                // the places: one marker glides to the chosen place, flicks into a stretch on its way and can be dragged
                let (rect, _) = ui.allocate_exact_size(vec2(bar_w, 68.0), Sense::hover());
                ui.painter().rect_filled(rect, Rounding::same(24.0), t.high);
                let tabs = [(Tab::Chats, "sessions", "Chats"), (Tab::Home, "house", "Home"), (Tab::History, "history", "History"), (Tab::Settings, "settings", "Settings")];
                let idx = tabs.iter().position(|x| x.0 == self.tab).unwrap_or(0);
                let cx = |i: usize| 4.0 + tw / 2.0 + i as f32 * tw;   // relative to the dock, so the marker rides along while the dock itself glides
                let iy = rect.top() + 25.0; let mw = (tw - 8.0).min(56.0);
                let drag_on = ctx.data(|d| d.get_temp::<bool>(Id::new("dock_drag"))).unwrap_or(false);
                let m_id = Id::new("dock_marker"); let s_id = Id::new("dock_marker_s");
                let seen = ctx.data(|d| d.get_temp::<usize>(Id::new("dock_pill_tab"))).unwrap_or(idx);
                if seen != idx { ctx.data_mut(|d| d.insert_temp(Id::new("dock_pill_tab"), idx)); let cur = ctx.data(|d| d.get_temp::<(f32, f32)>(m_id)).map(|x| x.0).unwrap_or(cx(idx)); let dist = (cx(idx) - cur).abs(); if dist > 4.0 { ui::spring_kick(ctx, s_id, (dist / 25.0).min(5.0)); } }
                // the marker: x on a spring (damping .8, stiffness 380), its stretch on a faster one that was flicked
                let drag_x = ctx.data(|d| d.get_temp::<f32>(Id::new("dock_drag_x")));
                let (mx, _) = if drag_on { ui::spring_eps(ctx, m_id, drag_x.unwrap_or(cx(idx)), 1.0, 1600.0, t.motion, 0.05, 1.0) } else { ui::spring(ctx, m_id, cx(idx), 0.8, 380.0, t.motion) };
                let (sv, _) = ui::spring_eps(ctx, s_id, if drag_on { 1.14 } else { 1.0 }, 0.6, 800.0, t.motion, 0.002, 0.02);
                let sv = if t.motion { sv } else { 1.0 };
                ui.painter().rect_filled(Rect::from_center_size(pos2(rect.left() + mx, iy), vec2(mw * sv, 32.0 * (2.0 - sv))), Rounding::same(16.0 * (2.0 - sv).min(sv).max(0.6)), t.secondary_container);
                let mut dragging_now = false; let mut dropped: Option<usize> = None;
                for (i, (tab, icon, name)) in tabs.into_iter().enumerate() {
                    let r = Rect::from_min_size(rect.min + vec2(4.0 + i as f32 * tw, 2.0), vec2(tw, 64.0));
                    let resp = ui.interact(r, Id::new(("tab", i)), Sense::click_and_drag());
                    let (h, _, _) = ui::state(ui, &resp, self.tab == tab, "d");
                    let near = (1.0 - (rect.left() + mx - r.center().x).abs() / tw).clamp(0.0, 1.0);
                    let c = Rect::from_center_size(pos2(r.center().x, iy), vec2(mw, 32.0));
                    ui.painter().rect_filled(c, Rounding::same(16.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.08), h * (1.0 - near)));
                    ui::ripple(ui, &resp, c, t.on_surface.gamma_multiply(0.16), &t);
                    // every icon has its own little move when you pick its place
                    let click_t = ctx.data(|d| d.get_temp::<f64>(Id::new(("tabclick", i)))).unwrap_or(-9.0); let el = (ctx.input(|i| i.time) - click_t) as f32;
                    let (ang, sc) = if t.motion { tab_tap(icon, el) } else { (0.0, 1.0) }; if el < 0.8 { ctx.request_repaint(); }
                    svg::icon_ex(ui.painter(), icon, c.center(), 22.0 * sc * (1.0 + 0.06 * h), ui::lerp(t.on_variant, t.on_secondary_container, near), ang);
                    ui.painter().text(pos2(r.center().x, rect.top() + 53.0), Align2::CENTER_CENTER, name, ui::medium(if tw < 52.0 { 10.0 } else { 11.5 }), ui::lerp(t.on_variant, t.on_surface, near));
                    if tab == Tab::Chats && asks > 0 { let p = pos2(r.center().x + 15.0, iy - 10.0); ui.painter().circle_filled(p, 8.0, theme::danger().0); ui.painter().text(p, Align2::CENTER_CENTER, asks.min(9).to_string(), ui::medium(10.5), theme::danger().1); }
                    if resp.drag_started() { let cur = ctx.data(|d| d.get_temp::<(f32, f32)>(m_id)).map(|x| x.0).unwrap_or(cx(idx)); let px = ctx.input(|i| i.pointer.interact_pos().map(|p| p.x - rect.left())).unwrap_or(cur); ctx.data_mut(|d| { d.insert_temp(Id::new("dock_drag_off"), cur - px); }); }
                    if resp.dragged() { dragging_now = true; let off = ctx.data(|d| d.get_temp::<f32>(Id::new("dock_drag_off"))).unwrap_or(0.0); if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                        let (first, last) = (cx(0), cx(3)); let mut x = p.x - rect.left() + off;
                        if x < first { x = first - (first - x).sqrt() * 3.0; } else if x > last { x = last + (x - last).sqrt() * 3.0; }   // past the ends it gets heavy
                        ctx.data_mut(|d| d.insert_temp(Id::new("dock_drag_x"), x)); ctx.request_repaint(); } }
                    if resp.drag_stopped() { let x = ctx.data(|d| d.get_temp::<f32>(Id::new("dock_drag_x"))).unwrap_or(cx(idx)); dropped = Some((0..4).min_by(|a, b| (cx(*a) - x).abs().partial_cmp(&(cx(*b) - x).abs()).unwrap()).unwrap_or(idx)); }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.tab = tab; self.mod_page = None; let now = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(Id::new(("tabclick", i)), now)); }
                }
                ctx.data_mut(|d| d.insert_temp(Id::new("dock_drag"), dragging_now));
                if let Some(i) = dropped { let tabs2 = [Tab::Chats, Tab::Home, Tab::History, Tab::Settings]; if tabs2[i] != self.tab { self.tab = tabs2[i]; let now = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(Id::new(("tabclick", i)), now)); } }
                // a new chat: the main action, in the accent
                if fab {
                    let (r, resp) = ui.allocate_exact_size(vec2(66.0, 68.0), Sense::click());
                    let (h, _, _) = ui::state(ui, &resp, false, "f");
                    let rr = ui::elastic_rect(ui, &resp, r, &t);
                    ui.painter().rect_filled(rr, Rounding::same(24.0), ui::lerp(t.primary, t.on_primary, h * 0.12));
                    ui::glow(ui, &resp, rr, t.on_primary, &t); ui::ripple(ui, &resp, rr, t.on_primary.gamma_multiply(0.25), &t);
                    // the plus turns a quarter turn on a quick spring while you hover (and a touch more when pressed)
                    let (spin, _) = ui::spring_eps(ctx, Id::new("fab_spin"), if resp.hovered() { std::f32::consts::FRAC_PI_2 } else { 0.0 }, 0.62, 650.0, t.motion, 0.002, 0.02);
                    svg::icon_ex(ui.painter(), "plus", pos2(rr.center().x, rr.top() + 25.0), 26.0, t.on_primary, spin);
                    ui.painter().text(pos2(rr.center().x, rr.top() + 53.0), Align2::CENTER_CENTER, "New chat", ui::medium(11.5), t.on_primary);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.start_new_chat(); }
                }
            });
        });
    }

    /// "A new version is ready": the notes, and Later / Update now.
    fn update_popup(&mut self, ctx: &egui::Context) {
        let t = self.t; let up = self.d("update"); let latest = api::s(&up, "latest");
        if latest.is_empty() || self.setting("updLater").as_str() == Some(&latest) || self.val("upd_closed") == latest { return; }
        let cur = env!("CARGO_PKG_VERSION"); let vn = |v: &str| { let mut p = v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) };
        if vn(&latest) <= vn(cur) { return; }
        egui::Area::new(Id::new("updpopup")).order(egui::Order::Foreground).anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -104.0)).show(ctx, |ui| {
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
            let a = (1.0 - (at.elapsed().as_secs_f32() - 3.4).max(0.0) / 0.6).clamp(0.0, 1.0).min((at.elapsed().as_secs_f32() / 0.15).min(1.0));
            let rise = if t.motion { (1.0 - ui::spring_p(at.elapsed().as_secs_f32())) * 34.0 } else { 0.0 };
            egui::Area::new(Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -100.0 + rise)).interactable(false).show(ctx, |ui| {
                egui::Frame::none().fill(t.on_surface.gamma_multiply(a)).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::symmetric(16.0, 11.0)).show(ui, |ui| { ui.label(RichText::new(text).color(t.surface.gamma_multiply(a))); });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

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

/// The little move of a dock icon when its place is picked (rotation in radians, scale), `el` seconds after the click.
fn tab_tap(icon: &str, el: f32) -> (f32, f32) {
    let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4);
    // keyframes: (time as a share, value); each stretch eases out
    let sample = |dur: f32, keys: &[(f32, f32)]| -> f32 { let p = (el / dur).clamp(0.0, 1.0); if el >= dur { return keys[keys.len() - 1].1; } for w in keys.windows(2) { if p >= w[0].0 && p <= w[1].0 { let k = (p - w[0].0) / (w[1].0 - w[0].0).max(1e-4); return w[0].1 + (w[1].1 - w[0].1) * ease(k); } } keys[keys.len() - 1].1 };
    let d2r = std::f32::consts::PI / 180.0;
    match icon {
        "sessions" => (sample(0.46, &[(0.0, 0.0), (0.2, -12.0), (0.45, 10.0), (0.7, -5.0), (1.0, 0.0)]) * d2r, 1.0),
        "dashboard" | "house" => (0.0, sample(0.56, &[(0.0, 1.0), (0.18, 0.72), (0.48, 1.16), (0.72, 0.95), (1.0, 1.0)])),
        "history" => (if el >= 0.76 { 0.0 } else { sample(0.76, &[(0.0, 0.0), (0.7, -380.0), (0.86, -355.0), (1.0, -360.0)]) * d2r }, 1.0),
        _ => (if el >= 0.56 { 0.0 } else { sample(0.56, &[(0.0, 0.0), (0.6, 140.0), (0.82, 112.0), (1.0, 135.0)]) * d2r }, 1.0),   // the gear has eight teeth, so 135° looks like 0°: it never stays tilted
    }
}
