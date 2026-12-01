use crate::api::{self, Api, Ask, Msg, Sess, Shared, Step};
use crate::md;
use crate::theme::{self, Pal, ACCENTS};
use crate::ui::{self, Icon};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontId, Id, Key, Layout, Margin, Modifiers, RichText, Rounding, Sense, Stroke, Ui};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)] enum Tab { Chats, Home, Settings }
#[derive(Clone, Copy, PartialEq)] enum Look { Auto, Dark, Light }

pub struct App {
    api: Arc<Api>, st: Shared, dir: PathBuf,
    tab: Tab, look: Look, accent: usize, pal: Pal, themed: Option<Pal>, sys_dark: bool,
    sel: Option<String>, newc: bool, new_cwd: String, new_talk: bool,
    search: String, composer: String, mode: String, model: String, effort: String,
    queue: HashMap<String, Vec<String>>, open_tools: HashSet<String>, scroll_end: bool,
    pair_addr: String, pair_code: String, pairing: bool,
    seen_asks: HashSet<String>, busy_before: HashSet<String>, first_poll_done: bool,
}

fn one_line(ui: &Ui, pos: egui::Pos2, text: &str, w: f32, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping { max_width: w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos, g, color);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, api: Arc<Api>, dir: PathBuf) -> Self {
        theme::fonts(&cc.egui_ctx);
        let prefs: Value = std::fs::read_to_string(dir.join("native.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        let look = match api::s(&prefs, "look").as_str() { "dark" => Look::Dark, "light" => Look::Light, _ => Look::Auto };
        let accent = api::n(&prefs, "accent") as usize;
        let sys_dark = cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true);
        let pal = theme::pal(match look { Look::Dark => true, Look::Light => false, Look::Auto => sys_dark }, accent);
        let st = api.st.clone();
        App { api, st, dir, tab: Tab::Chats, look, accent, pal, themed: None, sys_dark, sel: None, newc: false, new_cwd: String::new(), new_talk: false, search: String::new(), composer: String::new(),
            mode: "auto".into(), model: String::new(), effort: String::new(), queue: HashMap::new(), open_tools: HashSet::new(), scroll_end: true, pair_addr: String::new(), pair_code: String::new(), pairing: false, seen_asks: HashSet::new(), busy_before: HashSet::new(), first_poll_done: false }
    }
    fn save_prefs(&self) { let t = json!({"look": match self.look { Look::Dark => "dark", Look::Light => "light", Look::Auto => "auto" }, "accent": self.accent}); let _ = std::fs::write(self.dir.join("native.json"), t.to_string()); }
    fn open(&mut self, id: &str) { self.sel = Some(id.to_string()); self.newc = false; self.scroll_end = true; *self.api.watch.lock().unwrap() = id.to_string(); let a = self.api.clone(); let id = id.to_string(); std::thread::spawn(move || a.load_msgs(&id)); }
    /// Desktop notifications while the window is in the background: Claude needs you, or a chat finished.
    fn notify_changes(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let (asks, busy, titles, loaded): (Vec<Ask>, HashSet<String>, HashMap<String, String>, bool) = { let st = self.st.lock().unwrap(); (st.asks.clone(), st.sessions.iter().filter(|s| s.busy).map(|s| s.id.clone()).collect(), st.sessions.iter().map(|s| (s.id.clone(), s.title.clone())).collect(), st.loaded) };
        for a in &asks { if self.seen_asks.insert(a.req.clone()) && !focused && loaded { notify(&format!("{}: {}", titles.get(&a.session).cloned().unwrap_or_else(|| "Claude".into()), if a.kind == "permission" { "needs your OK" } else { "has a question" }), &a.text); } }
        if loaded { for id in self.busy_before.difference(&busy) { if self.first_poll_done && !focused { notify(&titles.get(id).cloned().unwrap_or_else(|| "Claude".into()), "Claude is done"); } } self.first_poll_done = true; self.busy_before = busy; }
    }
    fn is_busy(&self, id: &str) -> bool { let st = self.st.lock().unwrap(); st.sessions.iter().any(|s| s.id == id && s.busy) || st.run.as_ref().map(|r| (r.sid == id || (r.sid.is_empty() && id.is_empty())) && !r.done).unwrap_or(false) }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.api.focus.store(ctx.input(|i| i.focused), std::sync::atomic::Ordering::Relaxed);
        // theme (follows the system when on Auto)
        if let Some(t) = ctx.input(|i| i.viewport().inner_rect).map(|_| ()) { let _ = t; }
        let want = theme::pal(match self.look { Look::Dark => true, Look::Light => false, Look::Auto => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(self.sys_dark) }, self.accent);
        if self.themed != Some(want) { self.pal = want; theme::apply(ctx, &want); self.themed = Some(want); }
        let p = self.pal;

        // test hook: HEARTH_UI=home|settings|chat|new opens that screen (to look at it without clicking)
        if let Ok(v) = std::env::var("HEARTH_UI") { std::env::remove_var("HEARTH_UI");
            if let Some(t) = v.strip_prefix("send:") { self.tab = Tab::Chats; self.newc = true; self.new_talk = true; self.composer = t.to_string(); self.submit("", false); return; }
            match v.as_str() { "home" => self.tab = Tab::Home, "newsend" => { self.newc = true; self.new_talk = true; self.composer = "say ok".into(); self.submit("", false); }, "settings" => self.tab = Tab::Settings, "new" => { self.newc = true; }
                "chat" => { let id = self.st.lock().unwrap().sessions.iter().find(|s| !s.busy).map(|s| s.id.clone()); if let Some(id) = id { self.open(&id); } else { std::env::set_var("HEARTH_UI", "chat"); } } _ => {} } }
        self.notify_changes(ctx);
        // a new chat that got its id: follow it
        { let st = self.st.lock().unwrap(); if self.newc { if let Some(r) = &st.run { if !r.sid.is_empty() { let sid = r.sid.clone(); drop(st); self.open(&sid); } } } }
        // the next queued message goes out when Claude is free
        if let Some(id) = self.sel.clone() { if !self.is_busy(&id) { if let Some(next) = self.queue.get_mut(&id).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) }) { self.api.send(id.clone(), next, String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), "code"); } } }

        // ───── navigation rail ─────
        egui::SidePanel::left("rail").exact_width(76.0).resizable(false).frame(egui::Frame::none().fill(if p.dark { Color32::from_rgb(22, 21, 20) } else { p.card2 }).inner_margin(Margin::symmetric(8.0, 14.0))).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                for (tab, kind, name) in [(Tab::Chats, Icon::Chat, "Chats"), (Tab::Home, Icon::Home, "Home"), (Tab::Settings, Icon::Gear, "Settings")] {
                    let (rect, resp) = ui.allocate_exact_size(vec2(60.0, 56.0), Sense::click());
                    let on = self.tab == tab;
                    let a = ctx.animate_bool_with_time(resp.id.with("on"), on, 0.18); let h = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
                    ui.painter().rect_filled(rect, Rounding::same(14.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, p.card, h), p.accent.gamma_multiply(0.2), a));
                    ui::icon(ui.painter(), pos2(rect.center().x, rect.top() + 22.0), 9.0, kind, ui::lerp(p.muted, p.accent, a));
                    ui.painter().text(pos2(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, name, FontId::proportional(11.0), ui::lerp(p.muted, p.ink, a));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.tab = tab; }
                }
                let asks = self.st.lock().unwrap().asks.len();
                if asks > 0 { ui.add_space(6.0); let (r, _) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(10.0), p.accent); ui.painter().text(r.center(), Align2::CENTER_CENTER, asks.to_string(), FontId::proportional(12.0), p.on_accent); }
            });
        });

        match self.tab {
            Tab::Chats => { self.chats_list(ctx); self.chat_main(ctx); }
            Tab::Home => { egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::same(24.0))).show(ctx, |ui| self.home(ui)); }
            Tab::Settings => { egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::same(24.0))).show(ctx, |ui| self.settings(ui)); }
        }

        // a small message at the bottom, fading by itself
        let toast = { let mut st = self.st.lock().unwrap(); if st.toast.as_ref().map(|t| t.1.elapsed().as_secs_f32() > 4.0).unwrap_or(false) { st.toast = None; } st.toast.clone() };
        if let Some((t, at)) = toast {
            let a = (1.0 - (at.elapsed().as_secs_f32() - 3.4).max(0.0) / 0.6).clamp(0.0, 1.0);
            egui::Area::new(Id::new("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).interactable(false).show(ctx, |ui| {
                egui::Frame::none().fill(p.card2.gamma_multiply(a)).rounding(Rounding::same(20.0)).inner_margin(Margin::symmetric(16.0, 10.0)).stroke(Stroke::new(1.0, p.line.gamma_multiply(a))).show(ui, |ui| { ui.label(RichText::new(t).color(p.ink.gamma_multiply(a))); });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

// ───────────────────────── chats ─────────────────────────
impl App {
    fn chats_list(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        egui::SidePanel::left("list").exact_width(330.0).resizable(false).frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::symmetric(12.0, 14.0)).stroke(Stroke::new(1.0, p.line))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - 44.0;
                egui::Frame::none().fill(p.card).rounding(Rounding::same(18.0)).inner_margin(Margin::symmetric(12.0, 4.0)).stroke(Stroke::new(1.0, p.line)).show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search chats").frame(false).desired_width(f32::INFINITY));
                });
                if ui::icon_button(ui, &p, Icon::Plus, "New chat", true, true).clicked() { self.newc = true; self.sel = None; self.composer.clear(); *self.api.watch.lock().unwrap() = String::new(); }
            });
            ui.add_space(4.0);
            let (sessions, loaded, online, err) = { let st = self.st.lock().unwrap(); (st.sessions.clone(), st.loaded, st.online, st.err.clone()) };
            if !online && loaded { ui.label(RichText::new("The relay is not answering. Retrying…").color(p.err).size(12.5)); }
            if !loaded { ui.add_space(20.0); ui.vertical_centered(|ui| { ui::spinner(ui, &p, 20.0); if !err.is_empty() { ui.label(RichText::new(&err).color(p.muted).size(12.0)); } }); return; }
            let q = self.search.to_lowercase();
            let now = chrono::Utc::now().timestamp_millis() as f64; let day = 86_400_000.0;
            let start_today = { let n = chrono::Local::now(); (n.timestamp_millis() - (n.timestamp() % 86400 * 0) as i64) as f64 }; let _ = start_today;
            let groups: Vec<(&str, Box<dyn Fn(&Sess) -> bool>)> = vec![
                ("Working now", Box::new(|s: &Sess| s.busy)), ("Pinned", Box::new(|s: &Sess| !s.busy && s.pinned)),
                ("Today", Box::new(move |s: &Sess| !s.busy && !s.pinned && now - s.mtime < day)), ("This week", Box::new(move |s: &Sess| !s.busy && !s.pinned && now - s.mtime >= day && now - s.mtime < 7.0 * day)),
                ("Earlier", Box::new(move |s: &Sess| !s.busy && !s.pinned && now - s.mtime >= 7.0 * day)),
            ];
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut any = false;
                for (name, f) in &groups {
                    let items: Vec<&Sess> = sessions.iter().filter(|s| f(s) && (q.is_empty() || s.title.to_lowercase().contains(&q) || s.cwd.to_lowercase().contains(&q))).take(60).collect();
                    if items.is_empty() { continue; }
                    any = true; ui.add_space(6.0); ui::label_caps(ui, &p, name);
                    for s in items { self.chat_row(ui, s); }
                }
                if !any { ui.add_space(30.0); ui.vertical_centered(|ui| ui.label(RichText::new(if q.is_empty() { "No chats yet. Start one with +" } else { "No chat matches" }).color(p.muted))); }
            });
        });
    }

    fn chat_row(&mut self, ui: &mut Ui, s: &Sess) {
        let p = self.pal;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
        let on = self.sel.as_deref() == Some(&s.id);
        let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12); let a = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.15);
        ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), Rounding::same(14.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, p.card, h), p.card2, a));
        let x = rect.left() + 14.0; let w = rect.width() - 28.0 - if s.pinned { 18.0 } else { 0.0 };
        if s.busy { let t = ui.input(|i| i.time) as f32; let pulse = 0.5 + 0.5 * (t * 4.0).sin(); ui.painter().circle_filled(pos2(x + 3.0, rect.top() + 21.0), 3.0 + pulse, p.accent); ui.ctx().request_repaint_after(std::time::Duration::from_millis(40)); }
        let off = if s.busy { 14.0 } else { 0.0 };
        one_line(ui, pos2(x + off, rect.top() + 10.0), &s.title, w - off, 14.5, p.ink);
        let folder = s.cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
        one_line(ui, pos2(x, rect.top() + 32.0), &format!("{}{}", if folder.is_empty() { String::new() } else { format!("{folder} · ") }, if s.busy { "working now".to_string() } else { ui::ago(s.mtime) }), w, 12.0, p.muted);
        if s.pinned { ui::icon(ui.painter(), pos2(rect.right() - 16.0, rect.top() + 21.0), 5.0, Icon::Pin, p.accent); }
        let clicked = resp.clicked();
        resp.context_menu(|ui| { if ui.button(if s.pinned { "Unpin" } else { "Pin to top" }).clicked() { self.api.pin(s.id.clone(), !s.pinned); ui.close_menu(); } });
        if clicked { self.open(&s.id); }
    }

    fn chat_main(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg)).show(ctx, |ui| {
            if self.newc { self.new_chat(ui); return; }
            let Some(id) = self.sel.clone() else {
                ui.centered_and_justified(|ui| { ui.label(RichText::new("Pick a chat, or start a new one with +").size(16.0).color(p.muted)); });
                return;
            };
            let sess = self.st.lock().unwrap().sessions.iter().find(|s| s.id == id).cloned().unwrap_or(Sess { id: id.clone(), title: "Chat".into(), ..Default::default() });
            let busy = self.is_busy(&id);
            // header
            egui::TopBottomPanel::top("chead").frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::symmetric(24.0, 12.0)).stroke(Stroke::new(1.0, p.line))).show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(RichText::new(&sess.title).size(18.0).strong().color(p.ink)).truncate());
                        let folder = sess.cwd.rsplit('/').next().unwrap_or("");
                        ui.label(RichText::new(format!("{}{}", folder, if busy { " · working now" } else { "" })).size(12.5).color(if busy { p.accent } else { p.muted }));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if busy && ui::icon_button(ui, &p, Icon::Stop, "Stop Claude", false, true).clicked() { self.api.stop(id.clone()); }
                        if ui::icon_button(ui, &p, Icon::Pin, if sess.pinned { "Unpin" } else { "Pin to top" }, sess.pinned, true).clicked() { self.api.pin(id.clone(), !sess.pinned); }
                    });
                });
            });
            // composer + docks at the bottom
            egui::TopBottomPanel::bottom("composer").frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::symmetric(24.0, 14.0))).show_inside(ui, |ui| {
                let w = ui.available_width().min(860.0); let pad = (ui.available_width() - w) / 2.0;
                ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w);
                    self.asks_dock(ui, &id); self.plan_card(ui, &id); self.composer(ui, &id, busy);
                }); });
            });
            // messages
            egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg)).show_inside(ui, |ui| self.messages(ui, &id));
        });
    }

    fn messages(&mut self, ui: &mut Ui, id: &str) {
        let p = self.pal;
        let (msgs, run) = { let st = self.st.lock().unwrap(); (st.msgs.get(id).cloned(), st.run.clone().filter(|r| r.sid == id)) };
        let sa = egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).id_salt(("msgs", id));
        sa.show(ui, |ui| {
            let avail = ui.available_width(); let w = (avail - 32.0).min(860.0); let pad = ((avail - w) / 2.0).max(16.0);
            ui.horizontal_top(|ui| { ui.add_space(pad - ui.spacing().item_spacing.x); ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(14.0);
                let Some(msgs) = msgs else { ui.add_space(40.0); ui.vertical_centered(|ui| ui::spinner(ui, &p, 22.0)); return; };
                // while a run is shown live, what came after your last message is drawn from the live run (not twice)
                let cut = if run.is_some() { msgs.iter().rposition(|m| m.role == "user").map(|i| i + 1).unwrap_or(msgs.len()) } else { msgs.len() };
                let mut i = 0;
                while i < cut {
                    let m = &msgs[i];
                    match m.role.as_str() {
                        "user" => { ui.with_layout(Layout::right_to_left(Align::TOP), |ui| { egui::Frame::none().fill(p.card2).rounding(Rounding::same(18.0)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| { ui.set_max_width(w * 0.78); ui.add(egui::Label::new(RichText::new(m.text.trim()).color(p.ink)).wrap_mode(egui::TextWrapMode::Wrap)); }); }); ui.add_space(10.0); }
                        "assistant" => { md::render(ui, &m.text, &p); ui.add_space(10.0); }
                        "tool" => {
                            if is_plan_tool(&m.name, &m.detail) { i += 1; continue; }
                            self.tool_row(ui, &format!("{id}-{i}"), m);
                        }
                        "meta" => { ui.label(RichText::new(&m.text).size(11.5).color(p.muted)); ui.add_space(10.0); }
                        _ => {}
                    }
                    i += 1;
                }
                if let Some(r) = run {
                    for (tid, name, det) in &r.tools { if is_plan_tool(name, det) { continue; } let m = Msg { role: "tool".into(), name: name.clone(), detail: det.clone(), ..Default::default() }; self.tool_row(ui, &format!("live-{tid}"), &m); }
                    if !r.text.is_empty() { md::render(ui, &r.text, &p); }
                    if !r.error.is_empty() {
                        ui.add_space(6.0);
                        egui::Frame::none().fill(p.err.gamma_multiply(0.15)).rounding(Rounding::same(12.0)).inner_margin(Margin::same(12.0)).show(ui, |ui| { ui.horizontal(|ui| { ui.label(RichText::new(&r.error).color(p.ink)); if ui::button(ui, &p, "Dismiss", false, true).clicked() { self.st.lock().unwrap().run = None; } }); });
                    } else if !r.done { ui.add_space(6.0); ui.horizontal(|ui| { ui::spinner(ui, &p, 16.0); ui.label(RichText::new("Claude is working…").color(p.muted)); }); }
                }
                ui.add_space(20.0);
            }); });
        });
    }

    fn tool_row(&mut self, ui: &mut Ui, key: &str, m: &Msg) {
        let p = self.pal;
        let open = self.open_tools.contains(key);
        let r = egui::Frame::none().fill(p.card).rounding(Rounding::same(12.0)).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin::symmetric(12.0, 7.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&m.name).strong().color(p.accent).size(13.0));
                ui.add(egui::Label::new(RichText::new(&m.detail).monospace().size(12.0).color(p.muted)).truncate());
                if m.error { ui.label(RichText::new("failed").size(12.0).color(p.err)); }
            });
            if open && !m.result.is_empty() { ui.add_space(4.0); egui::ScrollArea::vertical().max_height(220.0).id_salt(key).show(ui, |ui| ui.label(RichText::new(m.result.chars().take(4000).collect::<String>()).monospace().size(12.0).color(p.muted))); }
        });
        let resp = ui.interact(r.response.rect, Id::new(("tool", key)), Sense::click());
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if open { self.open_tools.remove(key); } else { self.open_tools.insert(key.to_string()); } }
        ui.add_space(6.0);
    }

    fn asks_dock(&mut self, ui: &mut Ui, id: &str) {
        let p = self.pal;
        let asks: Vec<Ask> = self.st.lock().unwrap().asks.iter().filter(|a| a.session == id).cloned().collect();
        for a in asks {
            egui::Frame::none().fill(p.card).rounding(Rounding::same(16.0)).stroke(Stroke::new(1.0, p.accent)).inner_margin(Margin::same(14.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(if a.kind == "permission" { "Claude needs your OK" } else { "Claude has a question" }).strong().color(p.accent).size(12.5));
                ui.add(egui::Label::new(RichText::new(if a.text.is_empty() { &a.title } else { &a.text }).color(p.ink)).wrap_mode(egui::TextWrapMode::Wrap));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if a.kind == "permission" {
                        if ui::button(ui, &p, "Allow", true, true).clicked() { self.api.decide(a.clone(), "allow".into()); }
                        if ui::button(ui, &p, "Deny", false, true).clicked() { self.api.decide(a.clone(), "deny".into()); }
                    } else { for o in a.options.iter().take(6) { if ui::button(ui, &p, o, false, true).clicked() { self.api.decide(a.clone(), o.clone()); } } }
                });
            });
            ui.add_space(8.0);
        }
    }

    fn plan_card(&mut self, ui: &mut Ui, id: &str) {
        let p = self.pal;
        let steps: Vec<Step> = self.st.lock().unwrap().plans.get(id).cloned().unwrap_or_default();
        if steps.is_empty() { return; }
        let done = steps.iter().filter(|s| s.status == "completed").count();
        let all = done == steps.len();
        let key = Id::new(("plan-open", id));
        let open = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(key, || !all));
        egui::Frame::none().fill(p.card).rounding(Rounding::same(16.0)).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = ui.horizontal(|ui| {
                ui.label(RichText::new("PLAN").size(11.5).strong().color(p.accent));
                ui.label(RichText::new(if all { format!("All {} steps done", steps.len()) } else { format!("{} of {} done", done, steps.len()) }).color(p.muted).size(13.0));
            });
            let r = ui.interact(head.response.rect, key.with("click"), Sense::click());
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { ui.ctx().data_mut(|d| d.insert_temp(key, !open)); }
            let frac = ui.ctx().animate_value_with_time(key.with("f"), done as f32 / steps.len() as f32, 0.3);
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
            ui.painter().rect_filled(bar, Rounding::same(2.0), p.card2);
            ui.painter().rect_filled(egui::Rect::from_min_size(bar.min, vec2(bar.width() * frac, 3.0)), Rounding::same(2.0), p.accent);
            if open { for s in &steps { ui.horizontal(|ui| {
                match s.status.as_str() { "completed" => ui::done_mark(ui, &p, 18.0), "in_progress" => ui::spinner(ui, &p, 18.0), _ => ui::todo_mark(ui, &p, 18.0) }
                ui.add(egui::Label::new(RichText::new(&s.text).color(if s.status == "completed" { p.muted } else { p.ink })).wrap_mode(egui::TextWrapMode::Wrap));
            }); } }
        });
        ui.add_space(8.0);
    }

    fn composer(&mut self, ui: &mut Ui, id: &str, busy: bool) {
        let p = self.pal;
        let cid = Id::new("composer-text");
        let focused = ui.memory(|m| m.has_focus(cid));
        let enter = focused && ui.input(|i| !i.modifiers.shift && i.key_pressed(Key::Enter));
        if enter { ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)); }
        // the improved prompt arrives into the box
        if let Some(t) = { let mut st = self.st.lock().unwrap(); st.improved.take() } { self.composer = t; }
        let improving = self.st.lock().unwrap().improving;
        let improve_on = self.st.lock().unwrap().safety.get("improve").and_then(|v| v.as_str()) == Some("button");
        let mut send = false;
        egui::Frame::none().fill(p.card).rounding(Rounding::same(22.0)).stroke(Stroke::new(1.0, if focused { p.accent.gamma_multiply(0.7) } else { p.line })).inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let rows = (self.composer.lines().count() + usize::from(self.composer.ends_with('\n'))).clamp(1, 8);
            let has = !self.composer.trim().is_empty();
            ui.horizontal_top(|ui| {
                let w = (ui.available_width() - 48.0).max(100.0);
                ui.add_sized([w, 22.0 * rows as f32 + 4.0], egui::TextEdit::multiline(&mut self.composer).id(cid).hint_text(if busy { "Claude is working. Type to queue a follow-up…" } else { "Message Claude" }).desired_rows(rows).frame(false));
                ui.vertical(|ui| {
                    if ui::icon_button(ui, &p, Icon::Send, if busy { "Queue this message" } else { "Send (Enter)" }, true, has).clicked() { send = true; }
                    if improve_on && ui::icon_button(ui, &p, Icon::Sparkle, if improving { "Improving…" } else { "Improve my prompt" }, false, has && !improving).clicked() { self.api.improve(self.composer.clone()); }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let combo = |ui: &mut Ui, salt: &str, cur: &mut String, opts: &[(&str, &str)]| {
                    let label = opts.iter().find(|o| o.0 == cur.as_str()).map(|o| o.1).unwrap_or(opts[0].1);
                    egui::ComboBox::from_id_salt(salt).selected_text(label).width(100.0).show_ui(ui, |ui| { for (v, l) in opts { ui.selectable_value(cur, v.to_string(), *l); } });
                };
                combo(ui, "mode", &mut self.mode, &[("auto", "Auto"), ("acceptEdits", "Edits"), ("plan", "Plan only"), ("manual", "Ask me"), ("bypassPermissions", "Full auto")]);
                combo(ui, "model", &mut self.model, &[("", "Model"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku"), ("fable", "Fable")]);
                combo(ui, "effort", &mut self.effort, &[("", "Effort"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra high"), ("max", "Max")]);
            });
        });
        if enter && !self.composer.trim().is_empty() { send = true; }
        if send { self.submit(id, busy); }
    }

    fn submit(&mut self, id: &str, busy: bool) {
        let text = self.composer.trim().to_string(); if text.is_empty() { return; }
        self.composer.clear(); self.scroll_end = true;
        if id.is_empty() {
            let cwd = if self.new_talk { String::new() } else { self.new_cwd.clone() };
            self.api.send(String::new(), text, cwd, self.mode.clone(), self.model.clone(), self.effort.clone(), if self.new_talk { "talk" } else { "code" });
        } else if busy { self.queue.entry(id.to_string()).or_default().push(text); }
        else { self.api.send(id.to_string(), text, String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), "code"); }
    }

    fn new_chat(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let projects = self.st.lock().unwrap().projects.clone();
        if self.new_cwd.is_empty() { if let Some(f) = projects.first() { self.new_cwd = f.path.clone(); } }
        egui::TopBottomPanel::bottom("newcomposer").frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::symmetric(24.0, 14.0))).show_inside(ui, |ui| {
            let w = ui.available_width().min(860.0); let pad = (ui.available_width() - w) / 2.0;
            ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.composer(ui, "", false); }); });
        });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg)).show_inside(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.22);
                ui.label(RichText::new("What do you want to build?").size(26.0).color(p.ink).strong());
                ui.add_space(6.0);
                ui.label(RichText::new(if self.new_talk { "Just a conversation: cheap and fast, it cannot change files." } else { "Claude works inside the folder you pick." }).color(p.muted));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let total = 420.0; ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    if ui::button(ui, &p, "Coding", !self.new_talk, true).clicked() { self.new_talk = false; }
                    if ui::button(ui, &p, "Talk", self.new_talk, true).clicked() { self.new_talk = true; }
                    if !self.new_talk {
                        let cur = projects.iter().find(|x| x.path == self.new_cwd).map(|x| x.name.clone()).unwrap_or_else(|| self.new_cwd.rsplit('/').next().unwrap_or("Pick a folder").to_string());
                        egui::ComboBox::from_id_salt("proj").selected_text(cur).width(220.0).show_ui(ui, |ui| { for pr in &projects { ui.selectable_value(&mut self.new_cwd, pr.path.clone(), &pr.name); } });
                    }
                });
            });
        });
    }
}

fn is_plan_tool(name: &str, detail: &str) -> bool { matches!(name, "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" | "TodoWrite") || (name == "ToolSearch" && (detail.contains("Task") || detail.contains("Todo"))) }

// ───────────────────────── home ─────────────────────────
impl App {
    fn home(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let (session, week, days, cost, plan, version) = { let st = self.st.lock().unwrap(); (st.session.clone(), st.week.clone(), st.days.clone(), st.total_cost, st.plan_name.clone(), st.version.clone()) };
        let _ = (plan, version);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width().min(980.0);
            ui.vertical(|ui| { ui.set_max_width(w);
                let hour = chrono::Local::now().format("%H").to_string().parse::<u32>().unwrap_or(12);
                ui.label(RichText::new(if hour < 5 { "Late night" } else if hour < 12 { "Good morning" } else if hour < 18 { "Good afternoon" } else { "Good evening" }).size(30.0).strong().color(p.ink));
                ui.label(RichText::new(chrono::Local::now().format("%A, %B %-d").to_string()).color(p.muted));
                ui.add_space(14.0);
                ui.columns(2, |cols| {
                    for (i, (name, lim)) in [("Session", &session), ("Week", &week)].into_iter().enumerate() {
                        ui::card(&mut cols[i], &p, |ui| {
                            ui.horizontal(|ui| {
                                ui::ring(ui, &p, Id::new(("ring", name)), lim.as_ref().map(|l| l.pct).unwrap_or(0.0), 130.0, lim.as_ref().map(|l| l.pct >= 90.0).unwrap_or(false));
                                ui.vertical(|ui| { ui.add_space(22.0); ui.label(RichText::new(name).size(19.0).strong().color(p.ink));
                                    match lim { Some(l) if l.resets > 0.0 => ui.label(RichText::new(format!("Resets in {}", ui::dur(l.resets))).color(p.muted)), Some(_) => ui.label(RichText::new("Fresh window").color(p.muted)), None => ui.label(RichText::new("No data yet").color(p.muted)) }; });
                            });
                        });
                    }
                });
                ui.add_space(14.0);
                ui::card(ui, &p, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| { ui::label_caps(ui, &p, "Tokens per day · last 14 days"); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format!("API value ${:.0}", cost)).color(p.muted))); });
                    ui.add_space(8.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
                    let max = days.iter().map(|d| d.tokens).fold(1.0, f64::max);
                    let n = days.len().max(1) as f32; let bw = rect.width() / n;
                    for (i, d) in days.iter().enumerate() {
                        let h = (d.tokens / max) as f32 * (rect.height() - 24.0);
                        let r = egui::Rect::from_min_max(pos2(rect.left() + i as f32 * bw + bw * 0.18, rect.bottom() - 18.0 - h), pos2(rect.left() + (i as f32 + 1.0) * bw - bw * 0.18, rect.bottom() - 18.0));
                        let hov = resp.hover_pos().map(|hp| hp.x >= r.left() - bw * 0.18 && hp.x <= r.right() + bw * 0.18).unwrap_or(false);
                        ui.painter().rect_filled(r, Rounding::same(4.0), if hov { p.accent } else { p.accent.gamma_multiply(0.6) });
                        if i % 2 == 0 || days.len() < 10 { ui.painter().text(pos2(r.center().x, rect.bottom() - 6.0), Align2::CENTER_CENTER, d.date.get(8..).unwrap_or(""), FontId::proportional(10.5), p.muted); }
                        if hov { ui.painter().text(pos2(r.center().x, r.top() - 8.0), Align2::CENTER_BOTTOM, format!("{} · ${:.2}", short(d.tokens), d.cost), FontId::proportional(12.0), p.ink); }
                    }
                });
            });
        });
    }
}
fn short(n: f64) -> String { if n >= 1e6 { format!("{:.1}M", n / 1e6) } else if n >= 1e3 { format!("{:.0}k", n / 1e3) } else { format!("{n:.0}") } }

// ───────────────────────── settings ─────────────────────────
impl App {
    fn settings(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let (safety, version, online) = { let st = self.st.lock().unwrap(); (st.safety.clone(), st.version.clone(), st.online) };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical(|ui| { ui.set_max_width(720.0);
                ui.label(RichText::new("Settings").size(30.0).strong().color(p.ink)); ui.add_space(10.0);
                ui::card(ui, &p, |ui| {
                    ui.set_width(ui.available_width()); ui::label_caps(ui, &p, "Look"); ui.add_space(6.0);
                    ui.horizontal(|ui| { for (l, k) in [("Auto", Look::Auto), ("Dark", Look::Dark), ("Light", Look::Light)] { if ui::button(ui, &p, l, self.look == k, true).clicked() { self.look = k; self.save_prefs(); } } });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| { for (i, (name, c)) in ACCENTS.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                        let on = ui.ctx().animate_bool_with_time(resp.id, self.accent == i, 0.15);
                        ui.painter().circle_filled(r.center(), 11.0 + 0.0 * on, Color32::from_rgb(c[0], c[1], c[2]));
                        if on > 0.01 { ui.painter().circle_stroke(r.center(), 13.5, Stroke::new(2.0 * on, p.ink)); }
                        if resp.on_hover_text(*name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.accent = i; self.save_prefs(); }
                    } });
                });
                ui.add_space(12.0);
                ui::card(ui, &p, |ui| {
                    ui.set_width(ui.available_width()); ui::label_caps(ui, &p, "Claude"); ui.add_space(6.0);
                    let plans = safety.get("plans").and_then(|v| v.as_bool()).unwrap_or(true);
                    if self.switch(ui, "A plan with every task", "Claude makes a checklist before it starts on a task. Off: start a message with /plan.", plans) { self.api.set_safety(json!({"plans": !plans})); }
                    ui.add_space(6.0);
                    ui.label(RichText::new("Improve my prompts").color(p.ink)); ui.label(RichText::new("Haiku rewrites a prompt with more structure so Claude understands it better.").size(12.5).color(p.muted));
                    let cur = safety.get("improve").and_then(|v| v.as_str()).unwrap_or("button").to_string();
                    ui.horizontal(|ui| { for (v, l) in [("off", "Off"), ("button", "Button"), ("auto", "Always")] { if ui::button(ui, &p, l, cur == v, true).clicked() { self.api.set_safety(json!({"improve": v})); } } });
                });
                ui.add_space(12.0);
                ui::card(ui, &p, |ui| {
                    ui.set_width(ui.available_width()); ui::label_caps(ui, &p, "Your server"); ui.add_space(6.0);
                    ui.label(RichText::new(if online { format!("This computer's Hearth relay is running{}.", if version.is_empty() { String::new() } else { format!(" (version {version})") }) } else { "The relay is not answering.".to_string() }).color(if online { p.ok } else { p.err }));
                    ui.label(RichText::new("To link a server (phone, other computers, always-on chats), type its address and the 6-digit code from `hearth-server code`.").size(12.5).color(p.muted));
                    ui.add(egui::TextEdit::singleline(&mut self.pair_addr).hint_text("vpswb.store").desired_width(f32::INFINITY));
                    ui.add(egui::TextEdit::singleline(&mut self.pair_code).hint_text("123456").desired_width(f32::INFINITY));
                    if ui::button(ui, &p, if self.pairing { "Connecting…" } else { "Connect" }, true, !self.pairing && !self.pair_addr.trim().is_empty() && self.pair_code.trim().len() >= 6).clicked() { self.pair(); }
                });
            });
        });
    }

    fn switch(&self, ui: &mut Ui, title: &str, sub: &str, on: bool) -> bool {
        let p = self.pal; let mut clicked = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.set_width(ui.available_width() - 60.0); ui.label(RichText::new(title).color(p.ink)); ui.label(RichText::new(sub).size(12.5).color(p.muted)); });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
                let a = ui.ctx().animate_bool_with_time(resp.id, on, 0.16);
                ui.painter().rect_filled(r, Rounding::same(13.0), ui::lerp(p.card2, p.accent, a));
                ui.painter().circle_filled(pos2(r.left() + 13.0 + a * 20.0, r.center().y), 9.5, if on { p.on_accent } else { p.muted });
                clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
            });
        });
        clicked
    }

    fn pair(&mut self) {
        self.pairing = true;
        let (addr, code, dir, api) = (self.pair_addr.trim().to_string(), self.pair_code.split_whitespace().collect::<String>(), self.dir.clone(), self.api.clone());
        // pairing runs in its own thread; its result comes back as a message
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false)); let _ = flag;
        std::thread::spawn(move || {
            let host = addr.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
            let base = if addr.starts_with("http://") { format!("http://{host}") } else { format!("https://{host}") };
            let r = ureq::post(&format!("{base}/pair")).timeout(std::time::Duration::from_secs(15)).send_json(json!({"code": code}));
            match r {
                Ok(resp) => { let j: Value = resp.into_json().unwrap_or(json!({})); let token = api::s(&j, "token");
                    if token.is_empty() { api.toast("The server did not give a key. Check the code."); }
                    else { let link = json!({"url": base, "name": api::s(&j, "name"), "token": token}); match std::fs::write(dir.join("link.json"), link.to_string()) { Ok(_) => api.toast("Connected. Your chats arrive in a few seconds."), Err(e) => api.toast(format!("Could not save the link: {e}")) } } }
                Err(ureq::Error::Status(403, _)) => api.toast("That code is wrong or ran out. Ask the server for a new one."),
                Err(_) => api.toast(format!("Could not reach {host}. Check the address and your internet.")),
            }
            api.st.lock().unwrap().improving = false;
        });
        self.pairing = false;
    }
}

/// A desktop notification, in its own process so it can never freeze the window.
fn notify(title: &str, body: &str) {
    let (t, b) = (title.chars().take(100).collect::<String>(), body.chars().take(240).collect::<String>());
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")] { let _ = std::process::Command::new("notify-send").args(["-a", "Hearth", "-t", "8000", &t, &b]).status(); }
        #[cfg(target_os = "macos")] { let _ = std::process::Command::new("osascript").args(["-e", &format!("display notification {:?} with title {:?}", b, t)]).status(); }
        #[cfg(windows)] { use std::os::windows::process::CommandExt; let ps = format!("[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime];$t=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(1);$x=$t.GetElementsByTagName('text');$x.Item(0).AppendChild($t.CreateTextNode('{}'))|Out-Null;$x.Item(1).AppendChild($t.CreateTextNode('{}'))|Out-Null;[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Hearth').Show([Windows.UI.Notifications.ToastNotification]::new($t))", t.replace('\'', ""), b.replace('\'', "")); let _ = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).creation_flags(0x0800_0000).status(); }
    });
}
