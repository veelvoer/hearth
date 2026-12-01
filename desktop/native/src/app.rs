//! The window: the Material 3 shell (the floating dock), and the screens in their own files.
use crate::api::{self, Api, Shared};
use crate::svg;
use crate::theme::{self, Sys, SharedSys, Tok};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, RichText, Rounding, Sense, Stroke};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)] pub enum Tab { Chats, Home, History, Settings }

pub struct App {
    pub api: Arc<Api>, pub st: Shared, pub dir: PathBuf,
    pub tab: Tab, pub t: Tok, pub sys: SharedSys, pub sys_ver: Arc<std::sync::atomic::AtomicU64>, pub seen_ver: u64, pub sys_dark: bool,
    pub sel: Option<String>, pub newc: bool, pub new_cwd: String, pub new_talk: bool, pub panel: bool,
    pub search: String, pub composer: String, pub mode: String, pub model: String, pub effort: String, pub project: String,
    pub queue: HashMap<String, Vec<String>>, pub open_tools: HashSet<String>,
    pub hist_filter: usize, pub hist_search: String, pub set_page: String, pub set_search: String,
    pub pair_addr: String, pub pair_code: String, pub pairing: bool,
    pub form: HashMap<String, String>, pub prev_tab: usize, pub slide: f32, pub msg_known: HashMap<String, usize>, pub msg_seen: HashMap<String, std::time::Instant>, pub page_t0: std::time::Instant, pub last_fetch: std::time::Instant, pub last_pct: HashMap<String, f64>, pub seen_asks: HashSet<String>, pub notified: HashMap<String, std::time::Instant>, pub busy_before: HashSet<String>, pub first_poll_done: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, api: Arc<Api>, dir: PathBuf) -> Self {
        theme::fonts(&cc.egui_ctx);
        let sys: SharedSys = Arc::new(Mutex::new(theme::read_sys(&dir)));
        let ver = Arc::new(std::sync::atomic::AtomicU64::new(1));
        { let (s, v, d, ctx) = (sys.clone(), ver.clone(), dir.clone(), cc.egui_ctx.clone()); std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(6));
            let n = theme::read_sys(&d);
            let changed = { let o = s.lock().unwrap(); o.settings != n.settings || o.accent != n.accent || o.dark != n.dark || o.oxide.as_ref().map(|x| (x.bg, x.accent, x.text, x.light)) != n.oxide.as_ref().map(|x| (x.bg, x.accent, x.text, x.light)) };
            if changed { *s.lock().unwrap() = n; v.fetch_add(1, Ordering::Relaxed); ctx.request_repaint(); }
        }); }
        let sys_dark = cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true);
        let look = std::env::var("HEARTH_LOOK").ok(); let t = theme::tokens(&sys.lock().unwrap(), sys_dark, look.as_deref());
        theme::apply(&cc.egui_ctx, &t);
        let st = api.st.clone();
        App { api, st, dir, tab: Tab::Chats, t, sys, sys_ver: ver, seen_ver: 1, sys_dark, sel: None, newc: false, new_cwd: String::new(), new_talk: false, panel: false, search: String::new(), composer: String::new(),
            mode: "auto".into(), model: String::new(), effort: String::new(), project: String::new(), queue: HashMap::new(), open_tools: HashSet::new(), hist_filter: 0, hist_search: String::new(), set_page: "devices".into(), set_search: String::new(),
            pair_addr: String::new(), pair_code: String::new(), pairing: false, form: HashMap::new(), prev_tab: 0, slide: 1.0, msg_known: HashMap::new(), msg_seen: HashMap::new(), page_t0: std::time::Instant::now(), last_fetch: std::time::Instant::now() - std::time::Duration::from_secs(60), last_pct: HashMap::new(), seen_asks: HashSet::new(), notified: HashMap::new(), busy_before: HashSet::new(), first_poll_done: false }
    }
    pub fn open(&mut self, id: &str) { self.sel = Some(id.to_string()); self.newc = false; *self.api.watch.lock().unwrap() = id.to_string(); let a = self.api.clone(); let id = id.to_string(); std::thread::spawn(move || a.load_msgs(&id)); }
    pub fn is_busy(&self, id: &str) -> bool { let st = self.st.lock().unwrap(); st.sessions.iter().any(|s| s.id == id && s.busy) || st.run.as_ref().map(|r| (r.sid == id || (r.sid.is_empty() && id.is_empty())) && !r.done).unwrap_or(false) }
    pub fn setting(&self, k: &str) -> Value { self.sys.lock().unwrap().settings.get(k).cloned().unwrap_or(Value::Null) }
    /// Writes one setting into the settings file the web-based app uses too.
    pub fn set_setting(&self, k: &str, v: Value) {
        let paths = [self.dir.join("state.json"), hearth_relay::util::home().join(".config/Hearth/state.json")];
        for p in paths { if let Ok(t) = std::fs::read_to_string(&p) { if let Ok(mut j) = serde_json::from_str::<Value>(&t) {
            if let Some(o) = j.get_mut("settings").and_then(|s| s.as_object_mut()) { o.insert(k.to_string(), v.clone()); }
            let tmp = p.with_extension("json.native-tmp"); if std::fs::write(&tmp, j.to_string()).is_ok() { let _ = std::fs::rename(&tmp, &p); }
            break; } } }
        { let mut s = self.sys.lock().unwrap(); if let Some(o) = s.settings.as_object_mut() { o.insert(k.to_string(), v); } }
        self.sys_ver.fetch_add(1, Ordering::Relaxed);
    }
    /// A usage level was crossed (or a fresh session began): one notification, once.
    fn notify_usage(&mut self) {
        let (sess, week) = { let st = self.st.lock().unwrap(); (st.session.clone(), st.week.clone()) };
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
        let (asks, titles, busy, loaded) = { let st = self.st.lock().unwrap(); (st.asks.clone(), st.sessions.iter().map(|s| (s.id.clone(), s.title.clone())).collect::<HashMap<_, _>>(), st.sessions.iter().filter(|s| s.busy).map(|s| s.id.clone()).collect::<HashSet<_>>(), st.loaded) };
        for a in &asks { if self.seen_asks.insert(a.req.clone()) && !(if a.kind == "permission" { focused_perm } else { focused_q }) && loaded { notify(&format!("{}: {}", titles.get(&a.session).cloned().unwrap_or_else(|| "Claude".into()), if a.kind == "permission" { "needs your OK" } else { "has a question" }), &a.text); } }
        if loaded { for id in self.busy_before.difference(&busy) { if self.first_poll_done && !focused_done && self.notified.get(id).map(|t| t.elapsed().as_secs() > 20).unwrap_or(true) { self.notified.insert(id.clone(), std::time::Instant::now()); notify(&titles.get(id).cloned().unwrap_or_else(|| "Claude".into()), "Claude is done"); } } self.first_poll_done = true; self.busy_before = busy; }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { self.t.surface.to_normalized_gamma_f32() }
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.api.focus.store(ctx.input(|i| i.focused), Ordering::Relaxed);
        // a new place: the page travels in on a spring and its cards arrive one after another
        let ti = match self.tab { Tab::Chats => 0, Tab::Home => 1, Tab::History => 2, Tab::Settings => 3 };
        if ti != self.prev_tab { self.slide = if ti > self.prev_tab { 1.0 } else { -1.0 }; self.prev_tab = ti; self.page_t0 = std::time::Instant::now(); }
        let age = self.page_t0.elapsed().as_secs_f32() / std::env::var("HEARTH_SLOWMO").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        ctx.data_mut(|d| { d.insert_temp(Id::new("page_age"), age); d.insert_temp(Id::new("card_i"), 0usize); d.insert_temp(Id::new("row_i"), 0usize); });
        // the look: follows the settings file and the desktop's theme
        let sd = ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(self.sys_dark);
        let ver = self.sys_ver.load(Ordering::Relaxed);
        if ver != self.seen_ver || sd != self.sys_dark { self.seen_ver = ver; self.sys_dark = sd; let look = std::env::var("HEARTH_LOOK").ok(); let nt = theme::tokens(&self.sys.lock().unwrap(), sd, look.as_deref()); if nt != self.t { self.t = nt; theme::apply(ctx, &nt); } }
        let t = self.t;
        self.api.tab.store(match self.tab { Tab::Home => 1, Tab::History => 2, Tab::Settings => 3, Tab::Chats => 0 }, Ordering::Relaxed);
        self.notify_changes();
        // test hook: HEARTH_UI=home|history|settings|chat|new|send:text
        if let Ok(v) = std::env::var("HEARTH_UI") { std::env::remove_var("HEARTH_UI");
            if let Some(x) = v.strip_prefix("send:") { self.tab = Tab::Chats; self.newc = true; self.new_talk = true; self.composer = x.to_string(); self.submit("", false); }
            else if let Some(x) = v.strip_prefix("settings:") { self.tab = Tab::Settings; self.set_page = x.to_string(); }
            else { match v.as_str() { "home" => self.tab = Tab::Home, "history" => self.tab = Tab::History, "settings" => self.tab = Tab::Settings, "new" => { self.newc = true; }
                "chat" => { let id = self.st.lock().unwrap().sessions.iter().find(|s| !s.busy).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); } else { std::env::set_var("HEARTH_UI", "chat"); } } _ => {} } } }
        // a new chat that got its id: follow it
        let follow = { let st = self.st.lock().unwrap(); if self.newc { st.run.as_ref().filter(|r| !r.sid.is_empty()).map(|r| r.sid.clone()) } else { None } };
        if let Some(sid) = follow { self.open(&sid); }
        // the next queued message goes out when Claude is free
        if let Some(id) = self.sel.clone() { if !self.is_busy(&id) { if let Some(next) = self.queue.get_mut(&id).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) }) { self.api.send(id.clone(), next, String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), "code"); } } }

        egui::CentralPanel::default().frame(egui::Frame::none().fill(t.surface)).show(ctx, |ui| {
            match self.tab { Tab::Chats => self.chats_page(ui), Tab::Home => self.home_page(ui), Tab::History => self.history_page(ui), Tab::Settings => self.settings_page(ui) }
        });
        if t.motion && age < 0.9 {
            let p = ui::spring_p(age); let sc = 1.0 - (1.0 - p) * 0.02; let c = ctx.screen_rect().center();
            ctx.transform_layer_shapes(egui::LayerId::background(), egui::emath::TSTransform { scaling: sc, translation: vec2((1.0 - p) * 40.0 * self.slide, 0.0) + c.to_vec2() * (1.0 - sc) });
            ctx.request_repaint();
        }
        self.dock(ctx);
        self.toast(ctx);
    }
}

// ───────────────────────── the floating dock ─────────────────────────
impl App {
    fn dock(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let (online, asks) = { let st = self.st.lock().unwrap(); (st.online, st.asks.len()) };
        egui::Area::new(Id::new("dock")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.horizontal_centered(|ui| {
                // the status of the server
                let label = if online { "Server online" } else { "Server unreachable" };
                let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), t.on_variant);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 44.0, 40.0), Sense::hover());
                ui.painter().rect_filled(r, Rounding::same(20.0), t.high);
                ui.painter().circle_filled(pos2(r.left() + 18.0, r.center().y), 4.0, if online { t.ok } else { t.error });
                ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, t.on_variant);
                // the places
                let (rect, _) = ui.allocate_exact_size(vec2(4.0 * 60.0 + 12.0, 64.0), Sense::hover());
                ui.painter().rect_filled(rect, Rounding::same(32.0), t.high);
                let idx = [Tab::Chats, Tab::Home, Tab::History, Tab::Settings].iter().position(|x| *x == self.tab).unwrap_or(0);
                let (mx, mv) = ui::spring(ctx, Id::new("dock_marker"), rect.left() + 36.0 + idx as f32 * 60.0, 0.8, 380.0, t.motion);
                let stretch = (mv.abs() * 0.03).min(26.0);
                ui.painter().rect_filled(Rect::from_center_size(pos2(mx, rect.center().y), vec2(52.0 + stretch, 52.0 - stretch * 0.3)), Rounding::same(26.0), t.secondary_container);
                for (i, (tab, icon, tip)) in [(Tab::Chats, "sessions", "Chats"), (Tab::Home, "dashboard", "Home"), (Tab::History, "history", "History"), (Tab::Settings, "settings", "Settings")].into_iter().enumerate() {
                    let r = Rect::from_min_size(rect.min + vec2(6.0 + i as f32 * 60.0, 6.0), vec2(60.0, 52.0));
                    let resp = ui.interact(r, Id::new(("tab", i)), Sense::click());
                    let (h, p, _) = ui::state(ui, &resp, self.tab == tab, "d");
                    let near = (1.0 - (mx - r.center().x).abs() / 60.0).clamp(0.0, 1.0);
                    let c = Rect::from_center_size(r.center(), vec2(52.0 - p * 2.0, 52.0 - p * 2.0));
                    ui.painter().circle_filled(c.center(), c.width() / 2.0, ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.08), h * (1.0 - near)));
                    svg::icon(ui.painter(), icon, r.center() - vec2(0.0, near * 0.0), 26.0 - p * 2.0, ui::lerp(t.on_variant, t.on_secondary_container, near));
                    if tab == Tab::Chats && asks > 0 { ui.painter().circle_filled(pos2(r.center().x + 13.0, r.center().y - 13.0), 5.0, t.error); }
                    if resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.tab = tab; }
                }
                // a new chat
                let (r, resp) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::click());
                let (h, p, _) = ui::state(ui, &resp, false, "f");
                let rr = r.shrink(p * 2.0);
                ui.painter().rect_filled(rr.expand(3.0), Rounding::same(25.0), t.primary.gamma_multiply(0.10 + 0.06 * h));   // a soft glow
                ui.painter().rect_filled(rr, Rounding::same(22.0), ui::lerp(t.primary_container, t.on_primary_container.gamma_multiply(0.9), h * 0.1));
                svg::icon(ui.painter(), "plus", rr.center(), 28.0, t.on_primary_container);
                if resp.on_hover_text("New chat").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.tab = Tab::Chats; self.newc = true; self.sel = None; self.composer.clear(); *self.api.watch.lock().unwrap() = String::new(); }
            });
        });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let toast = { let mut st = self.st.lock().unwrap(); if st.toast.as_ref().map(|x| x.1.elapsed().as_secs_f32() > 4.0).unwrap_or(false) { st.toast = None; } st.toast.clone() };
        if let Some((text, at)) = toast {
            let a = (1.0 - (at.elapsed().as_secs_f32() - 3.4).max(0.0) / 0.6).clamp(0.0, 1.0);
            egui::Area::new(Id::new("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -100.0)).interactable(false).show(ctx, |ui| {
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
