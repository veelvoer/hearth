//! The Chats page: the list, the chat pane (messages, plan, asks, composer) and the new-chat screen.
use crate::api::{Ask, Msg, Sess, Step};
use crate::app::App;
use crate::md;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Id, pos2, vec2, Align, Color32, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, Ui};

const INSET: f32 = 104.0;
fn simple_hides(name: &str) -> bool { let _ = name; true }
fn is_plan_tool(name: &str) -> bool { matches!(name, "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" | "TodoWrite") }

impl App {
    pub fn chats_page(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let list_w = 340.0f32.min(full.width() * 0.4);
        let left = egui::Rect::from_min_max(full.min + vec2(12.0, 12.0), pos2(full.min.x + list_w, full.max.y));
        let right = egui::Rect::from_min_max(pos2(left.max.x + 12.0, full.min.y + 12.0), pos2(full.max.x - 12.0, full.max.y - INSET));
        ui.allocate_ui_at_rect(left, |ui| self.chat_list(ui));
        ui.allocate_ui_at_rect(right, |ui| {
            let t = self.t;
            ui::card(ui, &t, t.container, R_L, 0.0, |ui| {
                ui.set_min_size(right.size()); ui.set_max_size(right.size());
                if self.newc || self.sel.is_none() { self.new_chat(ui); } else { let id = self.sel.clone().unwrap(); self.chat_pane(ui, &id); }
            });
        });
    }

    fn chat_list(&mut self, ui: &mut Ui) {
        let t = self.t;
        ui.set_max_height(ui.max_rect().height() - INSET);
        egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).inner_margin(Margin::symmetric(14.0, 6.0)).show(ui, |ui| {
            ui.horizontal(|ui| { let c = ui.cursor().min + vec2(8.0, 10.0); svg::icon(ui.painter(), "search", c, 16.0, t.on_variant); ui.add_space(24.0);
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search chats").frame(false).desired_width(f32::INFINITY)); });
        });
        ui.add_space(8.0);
        let (sessions, loaded, online) = { let st = self.st.lock().unwrap(); (st.sessions.clone(), st.loaded, st.online) };
        if !loaded { ui.add_space(24.0); ui.vertical_centered(|ui| ui::spinner(ui, &t, 22.0)); return; }
        if !online { ui.label(RichText::new("The relay is not answering. Retrying…").color(t.error).size(12.0)); }
        let q = self.search.to_lowercase();
        let now = chrono::Utc::now().timestamp_millis() as f64; let day = 86_400_000.0;
        let groups: [(&str, Box<dyn Fn(&Sess) -> bool>); 6] = [
            ("Working now", Box::new(|s| s.busy)), ("Pinned", Box::new(|s| !s.busy && s.pinned)),
            ("Today", Box::new(move |s| !s.busy && !s.pinned && now - s.mtime < day)), ("Yesterday", Box::new(move |s| !s.busy && !s.pinned && now - s.mtime >= day && now - s.mtime < 2.0 * day)),
            ("This week", Box::new(move |s| !s.busy && !s.pinned && now - s.mtime >= 2.0 * day && now - s.mtime < 7.0 * day)), ("Older", Box::new(move |s| !s.busy && !s.pinned && now - s.mtime >= 7.0 * day))];
        ScrollArea::vertical().id_source("chatlist").auto_shrink([false, false]).show(ui, |ui| {
            let mut any = false;
            for (name, f) in &groups {
                let items: Vec<&Sess> = sessions.iter().filter(|s| f(s) && (q.is_empty() || s.title.to_lowercase().contains(&q))).collect();
                if items.is_empty() { continue; } any = true;
                ui.add_space(8.0); ui.label(ui::label_m(&t, name, 12.0).color(t.on_variant)); ui.add_space(2.0);
                for s in items { let k = { let c = ui.ctx().clone(); c.data_mut(|d| { let n = d.get_temp::<usize>(Id::new("row_i")).unwrap_or(0); d.insert_temp(Id::new("row_i"), n + 1); n }) }; let age = if t.motion { ui::page_age(ui.ctx()) } else { 9.0 }; ui::enter(ui, 0.05 + k.min(12) as f32 * 0.03, age, 22.0, |ui| self.chat_row(ui, s)); }
            }
            if !any { ui.add_space(24.0); ui.vertical_centered(|ui| ui.label(ui::muted(&t, "No chats yet. Start one with +.", 13.0))); }
        });
    }

    fn chat_row(&mut self, ui: &mut Ui, s: &Sess) {
        let t = self.t; let on = self.sel.as_deref() == Some(&s.id) && !self.newc;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
        let (h, p, a) = ui::state(ui, &resp, on, &s.id);
        let rr = r.shrink2(vec2(p, p));
        ui.painter().rect_filled(rr, Rounding::same(16.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h), t.secondary_container, a));
        let c = ui::lerp(t.on_surface, t.on_secondary_container, a);
        let title = if s.title.is_empty() { "New chat".to_string() } else { s.title.clone() };
        let mut x = rr.left() + 14.0;
        if s.busy { ui.painter().circle_filled(pos2(x + 3.0, rr.top() + 17.0), 3.5, t.primary); x += 12.0; }
        let w = rr.right() - 12.0 - x;
        ui::fit_text(ui.painter(), pos2(x, rr.top() + 18.0), egui::Align2::LEFT_CENTER, &title, ui::medium(13.5), c, w);
        let sub = format!("{}{}", ui::ago(s.mtime), if s.cwd.is_empty() { String::new() } else { format!(" · {}", s.cwd.rsplit('/').next().unwrap_or("")) });
        ui::fit_text(ui.painter(), pos2(x, rr.top() + 36.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(11.5), ui::lerp(t.on_variant, t.on_secondary_container, a * 0.8), w);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.open(&s.id); }
    }

    fn chat_pane(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t;
        let (title, pinned, busy) = { let st = self.st.lock().unwrap(); let s = st.sessions.iter().find(|s| s.id == id).cloned().unwrap_or_default(); (s.title, s.pinned, s.busy) };
        let busy = busy || self.is_busy(id);
        let hw = ui.available_width(); ui.allocate_ui_with_layout(vec2(hw, 52.0), Layout::left_to_right(Align::Center), |ui| {
            ui.add_space(16.0);
            ui.label(ui::label_m(&t, &if title.is_empty() { "Chat".into() } else { title.replace('\n', " ") }, 16.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                if ui::icon_button(ui, &t, "panel", "Plan and details", if self.panel { Kind::Tonal } else { Kind::Text }, true).clicked() { self.panel = !self.panel; }
                if ui::icon_button(ui, &t, "pin", if pinned { "Unpin" } else { "Pin" }, if pinned { Kind::Tonal } else { Kind::Text }, true).clicked() { self.api.pin(id.to_string(), !pinned); }
                if busy && ui::icon_button(ui, &t, "stop", "Stop", Kind::Tonal, true).clicked() { self.api.stop(id.to_string()); }
            });
        });
        ui.separator();
        let bottom = 150.0;
        let h = ui.available_height() - bottom;
        self.messages(ui, id, h);
        self.asks_dock(ui, id);
        self.composer(ui, id, busy);
    }

    fn messages(&mut self, ui: &mut Ui, id: &str, h: f32) {
        let t = self.t;
        let (msgs, run, steps) = { let st = self.st.lock().unwrap(); (st.msgs.get(id).cloned().unwrap_or_default(), st.run.clone().filter(|r| r.sid == id), st.plans.get(id).cloned().unwrap_or_default()) };
        let avail = ui.available_width(); let w = (avail - 32.0).min(820.0); let pad = (avail - w) / 2.0;
        ScrollArea::vertical().id_source(("msgs", id)).max_height(h.max(120.0)).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.add_space(12.0);
            let loaded = self.st.lock().unwrap().msgs.contains_key(id);
            if loaded && !self.msg_known.contains_key(id) { self.msg_known.insert(id.to_string(), msgs.len()); }
            let known = self.msg_known.get(id).copied().unwrap_or(usize::MAX);
            for (i, m) in msgs.iter().enumerate() {
                let key = format!("{id}:{i}");
                let age = if i >= known && t.motion { self.msg_seen.entry(key).or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() } else { 9.0 };
                ui::enter(ui, 0.0, age, 40.0, |ui| { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.message(ui, id, i, m); }); }); });
                ui.add_space(8.0);
            }
            if let Some(r) = &run { if !r.done { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w);
                for (k, (n, d, res)) in r.tools.iter().enumerate() { if !is_plan_tool(n) { self.tool_row(ui, &format!("run{k}"), &Msg { name: n.clone(), detail: d.clone(), result: res.clone(), ..Default::default() }); } }
                if !r.text.is_empty() { md::render(ui, &r.text, &t); } else { ui::spinner(ui, &t, 16.0); }
            }); }); } }
            if !steps.is_empty() { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.plan_card(ui, &steps); }); }); }
            ui.add_space(8.0);
        });
    }

    fn message(&mut self, ui: &mut Ui, id: &str, i: usize, m: &Msg) {
        let t = self.t;
        match m.role.as_str() {
            "user" => { ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                egui::Frame::none().fill(t.primary_container).rounding(Rounding { nw: 20.0, ne: 20.0, sw: 20.0, se: 6.0 }).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() * 0.8);
                    ui.label(RichText::new(&m.text).color(t.on_primary_container).size(14.0)); }); }); }
            "tool" => { if !is_plan_tool(&m.name) && !self.flag("simpleView", false) { self.tool_row(ui, &format!("{id}{i}"), m); } }
            _ => md::render(ui, &m.text, &t),
        }
    }

    fn tool_row(&mut self, ui: &mut Ui, key: &str, m: &Msg) {
        let t = self.t; let open = self.open_tools.contains(key);
        let line = if m.detail.is_empty() { m.name.clone() } else { format!("{}  {}", m.name, m.detail.lines().next().unwrap_or("")) };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let (h, _, _) = ui::state(ui, &resp, open, key);
        ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(t.low, t.high, h));
        svg::icon(ui.painter(), "tool", pos2(r.left() + 18.0, r.center().y), 14.0, if m.error { t.error } else { t.on_variant });
        ui::fit_text(ui.painter(), pos2(r.left() + 34.0, r.center().y), egui::Align2::LEFT_CENTER, &line, egui::FontId::proportional(12.0), t.on_variant, r.width() - 46.0);
        if resp.clicked() { if open { self.open_tools.remove(key); } else { self.open_tools.insert(key.to_string()); } }
        if open && !m.result.is_empty() { egui::Frame::none().fill(t.lowest).rounding(Rounding::same(R_M)).inner_margin(Margin::same(10.0)).show(ui, |ui| { ui.label(RichText::new(m.result.chars().take(1500).collect::<String>()).monospace().size(11.5).color(t.on_variant)); }); }
    }

    fn plan_card(&mut self, ui: &mut Ui, steps: &[Step]) {
        let t = self.t;
        ui::card(ui, &t, t.low, R_M, 12.0, |ui| {
            ui.set_width(ui.available_width());
            let done = steps.iter().filter(|s| s.status == "completed").count();
            ui.label(ui::label_m(&t, &format!("Plan · {done}/{}", steps.len()), 13.0));
            ui.add_space(4.0);
            for s in steps { ui.horizontal(|ui| { match s.status.as_str() { "completed" => ui::done_mark(ui, &t, 14.0), "in_progress" => ui::spinner(ui, &t, 14.0), _ => ui::todo_mark(ui, &t, 14.0) }
                ui.label(RichText::new(&s.text).size(13.0).color(if s.status == "pending" { t.on_variant } else { t.on_surface })); }); }
        });
    }

    fn asks_dock(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t;
        let asks: Vec<Ask> = self.st.lock().unwrap().asks.iter().filter(|a| a.session == id).cloned().collect();
        for a in asks {
            ui::card(ui, &t, t.secondary_container, R_M, 12.0, |ui| {
                ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, if a.kind == "permission" { "Claude needs your OK" } else { "Claude asks" }, 13.0));
                ui.label(RichText::new(a.text.chars().take(400).collect::<String>()).size(12.5).color(t.on_variant));
                ui.horizontal_wrapped(|ui| {
                    if a.kind == "permission" {
                        if ui::button(ui, &t, "Allow", Kind::Filled, true).clicked() { self.api.decide(a.clone(), "allow".into()); }
                        if ui::button(ui, &t, "Deny", Kind::Tonal, true).clicked() { self.api.decide(a.clone(), "deny".into()); }
                    } else { for o in &a.options { if ui::button(ui, &t, o, Kind::Tonal, true).clicked() { self.api.decide(a.clone(), o.clone()); } } }
                });
            });
            ui.add_space(6.0);
        }
    }

    fn composer(&mut self, ui: &mut Ui, id: &str, busy: bool) {
        let t = self.t;
        let avail = ui.available_width(); let w = (avail - 32.0).min(820.0);
        ui.horizontal(|ui| { ui.add_space((avail - w) / 2.0); ui.vertical(|ui| {
            ui.set_width(w);
            let queued = self.queue.get(id).map(|q| q.len()).unwrap_or(0);
            if queued > 0 { ui.label(ui::muted(&t, &format!("{queued} message(s) waiting for Claude"), 12.0)); }
            egui::Frame::none().fill(t.high).rounding(Rounding::same(R_L)).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                let te = ui.add(egui::TextEdit::multiline(&mut self.composer).hint_text(if busy { "Claude is working — add a message to the queue" } else { "Message Claude" }).frame(false).desired_rows(2).desired_width(f32::INFINITY));
                let enter = te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                ui.horizontal(|ui| {
                    for (label, cur, opts) in [("mode", self.mode.clone(), vec!["auto", "plan", "manual", "acceptEdits"]), ("effort", self.effort.clone(), vec!["", "low", "medium", "high"])] {
                        let shown = if cur.is_empty() { format!("{label}: default") } else { format!("{label}: {cur}") };
                        egui::ComboBox::from_id_source(label).selected_text(shown).show_ui(ui, |ui| { for o in opts { let mut c = cur.clone(); if ui.selectable_value(&mut c, o.to_string(), if o.is_empty() { "default" } else { o }).clicked() { if label == "mode" { self.mode = c; } else { self.effort = c; } } } });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can = !self.composer.trim().is_empty();
                        if ui::icon_button(ui, &t, "send", "Send", Kind::Filled, can).clicked() || (enter && can) { self.submit(id, busy); }
                        if ui::icon_button(ui, &t, "bulb", "Improve the message", Kind::Text, can).clicked() { self.api.improve(self.composer.clone()); }
                    });
                });
                if enter { ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s == "\n"))); }
            });
            let imp = { let mut st = self.st.lock().unwrap(); st.improved.take() };
            if let Some(x) = imp { self.composer = x; }
        }); });
    }

    pub fn submit(&mut self, id: &str, busy: bool) {
        let text = self.composer.trim().to_string(); if text.is_empty() { return; }
        self.composer.clear();
        if busy { self.queue.entry(id.to_string()).or_default().push(text); return; }
        let cwd = if id.is_empty() { if self.new_cwd.is_empty() { self.st.lock().unwrap().root.clone() } else { self.new_cwd.clone() } } else { String::new() };
        let kind = if id.is_empty() && self.new_talk { "talk" } else { "code" };
        self.api.send(id.to_string(), text, cwd, self.mode.clone(), self.model.clone(), self.effort.clone(), kind);
    }

    fn new_chat(&mut self, ui: &mut Ui) {
        let t = self.t;
        let projects = self.st.lock().unwrap().projects.clone();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.18);
            ui.label(RichText::new("What are we working on?").font(ui::medium(22.0)).color(t.on_surface));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| { ui.add_space((ui.available_width() - 360.0).max(0.0) / 2.0);
                if ui::chip(ui, &t, "Code", !self.new_talk).clicked() { self.new_talk = false; }
                if ui::chip(ui, &t, "Talk", self.new_talk).clicked() { self.new_talk = true; } });
            if !self.new_talk { ui.horizontal_wrapped(|ui| { ui.add_space((ui.available_width() - 420.0).max(0.0) / 2.0);
                for p in projects.iter().take(6) { if ui::chip(ui, &t, &p.name, self.new_cwd == p.path).clicked() { self.new_cwd = p.path.clone(); } } }); }
        });
        ui.add_space(16.0);
        self.composer(ui, "", false);
    }
}
fn now_ms() -> f64 { chrono::Utc::now().timestamp_millis() as f64 }
pub fn _k(_: Stroke) {}
