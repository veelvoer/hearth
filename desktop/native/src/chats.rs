//! The Chats page: the list, the chat pane (messages, plan, asks, composer) and the new-chat screen.
use crate::api::{Ask, Msg, Sess, Step};
use crate::app::App;
use crate::md;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Id, pos2, vec2, Align, Color32, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, Ui};

use serde_json::json;
const INSET: f32 = 104.0;
/// The models to pick from when the relay is too old to list them (GET /models): the same list as relay/models.js.
const BUILTIN_MODELS: &str = r#"{"aliases":[{"id":"","name":"Default","note":"What Claude Code uses"},{"id":"opus","name":"Opus (latest)"},{"id":"sonnet","name":"Sonnet (latest)"},{"id":"haiku","name":"Haiku (latest)"},{"id":"fable","name":"Fable (latest)"}],"families":[{"family":"fable","name":"Fable","note":"Most capable, slowest, most usage","models":[{"id":"claude-fable-5-2","name":"Fable 5.2"},{"id":"claude-fable-5-1","name":"Fable 5.1"},{"id":"claude-fable-5","name":"Fable 5"}]},{"family":"opus","name":"Opus","note":"Strong all-rounder for hard work","models":[{"id":"claude-opus-5-6","name":"Opus 5.6"},{"id":"claude-opus-5-5","name":"Opus 5.5"},{"id":"claude-opus-5","name":"Opus 5"},{"id":"claude-opus-4-8","name":"Opus 4.8"},{"id":"claude-opus-4-7","name":"Opus 4.7"},{"id":"claude-opus-4-6","name":"Opus 4.6"},{"id":"claude-opus-4-5","name":"Opus 4.5","note":"Retires Jan 2027"}]},{"family":"sonnet","name":"Sonnet","note":"Fast, good for everyday coding","models":[{"id":"claude-sonnet-5-6","name":"Sonnet 5.6"},{"id":"claude-sonnet-5-5","name":"Sonnet 5.5"},{"id":"claude-sonnet-5","name":"Sonnet 5"},{"id":"claude-sonnet-4-6","name":"Sonnet 4.6"}]},{"family":"haiku","name":"Haiku","note":"Fastest and lightest","models":[{"id":"claude-haiku-5-5","name":"Haiku 5.5"},{"id":"claude-haiku-4-5","name":"Haiku 4.5"}]}],"efforts":[{"id":"","name":"Default"},{"id":"low","name":"Low","note":"Quick answers, least usage"},{"id":"medium","name":"Medium"},{"id":"high","name":"High"},{"id":"xhigh","name":"Extra high","note":"Best for most coding"},{"id":"max","name":"Max","note":"Hardest problems, most usage"}],"extra":[]}"#;
fn js<'a>(v: &'a serde_json::Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }
fn arr_of(v: &serde_json::Value, k: &str) -> Vec<serde_json::Value> { v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default() }
/// "Opus 4.7" for an exact id, "Opus (latest)" for an alias.
fn model_name(cat: &serde_json::Value, id: &str) -> String {
    if id.is_empty() { return "Default model".into(); }
    let mut all = arr_of(cat, "aliases"); all.extend(arr_of(cat, "extra")); for f in arr_of(cat, "families") { all.extend(arr_of(&f, "models")); }
    all.iter().find(|m| js(m, "id") == id).map(|m| js(m, "name").to_string()).unwrap_or_else(|| id.trim_start_matches("claude-").to_string())
}
fn simple_hides(name: &str) -> bool { let _ = name; true }
fn is_plan_tool(name: &str) -> bool { matches!(name, "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" | "TodoWrite") }

impl App {
    pub fn chats_page(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let list_w = self.list_w(full.width());
        let left = egui::Rect::from_min_max(full.min + vec2(12.0, 12.0), pos2(full.min.x + list_w, full.max.y));
        let right = egui::Rect::from_min_max(pos2(left.max.x + 12.0, full.min.y + 12.0), pos2(full.max.x - 12.0, full.max.y - if list_w >= 236.0 { 14.0 } else { INSET }));
        ui.allocate_ui_at_rect(left, |ui| self.chat_list(ui));
        // a mod can make the divider draggable
        if self.nm_b("chat-list-resizable") == Some(true) {
            let t = self.t; let dr = egui::Rect::from_min_max(pos2(left.max.x - 2.0, full.min.y + 12.0), pos2(left.max.x + 14.0, right.max.y));
            let resp = ui.interact(dr, Id::new("list_divider"), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if resp.dragged() { if let Some(p) = resp.interact_pointer_pos() { self.list_w_saved = Some((p.x - full.min.x).clamp(240.0, 520.0)); } }
            if resp.drag_stopped() { if let Some(w) = self.list_w_saved { self.set_setting("chatListW", json!(w)); } }
            let a = ui.ctx().animate_bool_with_time(resp.id.with("a"), resp.hovered() || resp.dragged(), 0.15);
            if a > 0.01 { let c = dr.center(); ui.painter().rect_filled(egui::Rect::from_center_size(pos2(c.x - 1.0, c.y), vec2(4.0, 56.0 + 24.0 * a)), Rounding::same(2.0), t.primary.gamma_multiply(0.85 * a)); }
        }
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
        ui.horizontal(|ui| {
            let mut names = vec!["All chats".to_string(), crate::settings::hostname()]; for m in self.machines() { names.push(s_str(&m, "name")); }
            let cur = if self.chat_filter.is_empty() { "All chats".to_string() } else { self.chat_filter.clone() };
            let items: Vec<(String, bool)> = names.iter().map(|n| (n.clone(), *n == cur)).collect();
            if let Some(i) = ui::chip_menu_ex(ui, &t, Id::new("chatfilter"), &cur, &items, true) { self.chat_filter = if i == 0 { String::new() } else { names[i].clone() }; }
            let r = ui::icon_button(ui, &t, "more", "More", Kind::Text, true);
            let hide = self.flag("hideTalk", false);
            let it = vec![("Refresh the list".to_string(), false), (if hide { "Show Talk chats".to_string() } else { "Hide Talk chats".to_string() }, hide)];
            if let Some(i) = ui::popup_menu(ui, &t, Id::new("chatmore"), &r, &it) { if i == 0 { let a = self.api.clone(); std::thread::spawn(move || a.load_sessions()); } else { self.set_setting("hideTalk", json!(!hide)); } }
        });
        ui.add_space(8.0);
        let sid = Id::new("chatsearch"); let sstroke = ui::focus_ring(ui, &t, sid, ui.memory(|m| m.has_focus(sid)));
        egui::Frame::none().fill(t.high).rounding(Rounding::same(26.0)).stroke(sstroke).inner_margin(Margin::symmetric(18.0, 12.0)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).id(sid).hint_text("Search chats").frame(false).desired_width(f32::INFINITY));
        });
        ui.add_space(8.0);
        let (sessions, loaded, online) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.sessions.clone(), st.loaded, st.online) };
        if !loaded { ui.add_space(24.0); ui.vertical_centered(|ui| ui::spinner(ui, &t, 22.0)); return; }
        if !online { ui.label(RichText::new("The relay is not answering. Retrying…").color(t.error).size(12.0)); }
        let q = self.search.to_lowercase();
        let (filter, host, hide_talk) = (self.chat_filter.clone(), crate::settings::hostname(), self.flag("hideTalk", false));
        let sessions: Vec<Sess> = sessions.into_iter().filter(|x| (filter.is_empty() || (filter == host && (x.machine.is_empty() || x.machine.eq_ignore_ascii_case(&host))) || x.machine.eq_ignore_ascii_case(&filter)) && !(hide_talk && x.talk)).collect();
        let now = chrono::Utc::now().timestamp_millis() as f64; let day = 86_400_000.0;
        // the same groups as the phone: a running chat keeps its place (it gets a live dot)
        let groups: [(&str, Box<dyn Fn(&Sess) -> bool>); 5] = [
            ("Pinned", Box::new(|s| s.pinned)),
            ("Today", Box::new(move |s| !s.pinned && now - s.mtime < day)), ("Yesterday", Box::new(move |s| !s.pinned && now - s.mtime >= day && now - s.mtime < 2.0 * day)),
            ("This week", Box::new(move |s| !s.pinned && now - s.mtime >= 2.0 * day && now - s.mtime < 7.0 * day)), ("Older", Box::new(move |s| !s.pinned && now - s.mtime >= 7.0 * day))];
        ScrollArea::vertical().id_source("chatlist").auto_shrink([false, false]).show(ui, |ui| {
            let mut any = false; let mut shown: std::collections::HashSet<String> = Default::default();
            for (name, f) in &groups {
                let items: Vec<&Sess> = sessions.iter().filter(|s| !shown.contains(&s.id) && f(s) && (q.is_empty() || s.title.to_lowercase().contains(&q) || s.label.to_lowercase().contains(&q))).collect();
                if items.is_empty() { continue; } any = true; for s in &items { shown.insert(s.id.clone()); }
                if q.is_empty() && self.nm_b("chat-list-groups") != Some(false) { ui.add_space(8.0); ui.label(ui::label_m(&t, &name.to_uppercase(), 11.5).color(t.on_variant)); ui.add_space(2.0); }
                for s in items { let k = { let c = ui.ctx().clone(); c.data_mut(|d| { let n = d.get_temp::<usize>(Id::new("row_i")).unwrap_or(0); d.insert_temp(Id::new("row_i"), n + 1); n }) }; let age = if t.motion { ui::page_age(ui.ctx()) } else { 9.0 }; ui::enter(ui, 0.05 + k.min(12) as f32 * 0.03, age, 22.0, |ui| self.chat_row(ui, s)); }
            }
            let hits: Vec<serde_json::Value> = { let sq = self.search.clone(); self.search_hits(sq.trim()) };
            let hits: Vec<&serde_json::Value> = hits.iter().filter(|h| !sessions.iter().any(|s| s.id == h["id"].as_str().unwrap_or("") && s.title.to_lowercase().contains(&q))).take(12).collect();
            if !hits.is_empty() { any = true; ui.add_space(8.0); ui.label(ui::label_m(&t, "IN THE CHATS", 11.5).color(t.on_variant)); ui.add_space(2.0);
                for h in hits { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click()); let (hv, _, _) = ui::state(ui, &resp, false, &format!("hit{}", h["id"]));
                    ui.painter().rect_filled(r, Rounding::same(16.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), hv));
                    let title = h["title"].as_str().filter(|x| !x.is_empty()).unwrap_or("Chat");
                    ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 17.0), egui::Align2::LEFT_CENTER, title, ui::medium(13.0), t.on_surface, r.width() - 28.0);
                    ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 36.0), egui::Align2::LEFT_CENTER, h["snippet"].as_str().unwrap_or(""), egui::FontId::proportional(11.5), t.on_variant, r.width() - 28.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if let Some(i) = h["id"].as_str() { self.open(i); } } } }
            if !any { ui.add_space(24.0); let linked = self.api.hub().0 != self.api.base;
                ui.vertical_centered(|ui| { ui.label(ui::muted(&t, "No chats yet. Start one with +.", 13.0));
                    if !linked && q.is_empty() { ui.add_space(10.0); ui.label(ui::muted(&t, "Chats stay on the computer they ran on. To see the chats of your other computers or your server here, connect this computer to your server.", 12.0)); ui.add_space(8.0); if ui::button(ui, &t, "Connect to a server", Kind::Tonal, true).clicked() { self.tab = crate::app::Tab::Settings; } } }); }
        });
    }

    /// The model catalog of the relay (GET /models), or the built-in copy while it loads or when the relay is too old ("_old").
    fn model_catalog(&self) -> std::sync::Arc<serde_json::Value> {
        if let Some(c) = self.st.lock().unwrap_or_else(|e| e.into_inner()).data.get("models").cloned() { return c; }
        let b: serde_json::Value = serde_json::from_str(BUILTIN_MODELS).unwrap_or_default();
        self.api.put("models", b.clone());
        let a = self.api.clone();
        std::thread::spawn(move || { match a.call("GET", "/models", None) { Ok(v) if v.get("families").map(|f| f.is_array()).unwrap_or(false) => a.put("models", v), _ => { let mut o = serde_json::from_str::<serde_json::Value>(BUILTIN_MODELS).unwrap_or_default(); o["_old"] = json!(true); a.put("models", o); } } });
        std::sync::Arc::new(b)
    }
    /// One chip that shows the exact choice ("Opus 4.7 · Extra high") and opens every model, grouped per family, and the effort.
    fn model_picker(&mut self, ui: &mut Ui) -> bool {
        let t = self.t; let cat = self.model_catalog();
        let eff_name = arr_of(&cat, "efforts").iter().find(|e| js(e, "id") == self.effort).map(|e| js(e, "name").to_string()).unwrap_or_else(|| self.effort.clone());
        let label = if self.effort.is_empty() { model_name(&cat, &self.model) } else { format!("{} · {}", model_name(&cat, &self.model), eff_name) };
        let font = ui::medium(13.0);
        let g = ui.painter().layout_no_wrap(label.clone(), font.clone(), t.on_surface);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 44.0, 34.0), Sense::click());
        let (h, p, _) = ui::state(ui, &resp, false, "modelpick");
        let r = rect.shrink(p * 0.8);
        ui.painter().rect(r, Rounding::same(r.height() / 2.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.1), h), Stroke::new(1.0, t.outline));
        ui.painter().text(pos2(r.left() + 16.0, r.center().y), egui::Align2::LEFT_CENTER, &label, font, t.on_surface);
        svg::icon(ui.painter(), "chevd", pos2(r.right() - 16.0, r.center().y), 14.0, t.on_variant);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Model and effort");
        let id = Id::new("modelpick");
        if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
        let (mut model, mut effort, mut changed) = (self.model.clone(), self.effort.clone(), false);
        egui::popup_above_or_below_widget(ui, id, &resp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_width(340.0);
            ScrollArea::vertical().id_salt("modelpick_list").max_height(360.0).show(ui, |ui| {
                ui.label(ui::label_m(&t, "Latest of each", 12.0));
                ui.horizontal_wrapped(|ui| { for a in arr_of(&cat, "aliases") { if ui::chip(ui, &t, js(&a, "name"), model == js(&a, "id")).clicked() { model = js(&a, "id").to_string(); changed = true; } } });
                if cat.get("_old").is_some() { ui.label(ui::muted(&t, "Update Hearth on this computer to pick exact and older models.", 12.0)); }
                else {
                    let mut groups: Vec<(String, String, Vec<serde_json::Value>)> = arr_of(&cat, "families").iter().map(|f| (js(f, "name").to_string(), js(f, "note").to_string(), arr_of(f, "models"))).collect();
                    let extra = arr_of(&cat, "extra"); if !extra.is_empty() { groups.push(("Used before".into(), String::new(), extra)); }
                    for (name, note, list) in groups {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| { ui.label(ui::label_m(&t, &name, 12.5)); if !note.is_empty() { ui.label(ui::muted(&t, &format!("· {note}"), 12.0)); } });
                        let items: Vec<(String, bool)> = list.iter().map(|m| (if js(m, "note").is_empty() { js(m, "name").to_string() } else { format!("{}   ({})", js(m, "name"), js(m, "note")) }, js(m, "id") == model)).collect();
                        if let Some(i) = ui::menu_rows(ui, &t, &items, 320.0) { model = js(&list[i], "id").to_string(); changed = true; }
                    }
                }
            });
            ui.add_space(6.0); ui.separator();
            ui.label(ui::label_m(&t, "Effort", 12.0));
            let efforts = arr_of(&cat, "efforts");
            ui.horizontal_wrapped(|ui| { for e in &efforts { if ui::chip(ui, &t, js(e, "name"), effort == js(e, "id")).clicked() { effort = js(e, "id").to_string(); changed = true; } } });
            let note = efforts.iter().find(|e| js(e, "id") == effort).map(|e| js(e, "note").to_string()).unwrap_or_default();
            ui.label(ui::muted(&t, if note.is_empty() && effort.is_empty() { "What Claude Code uses" } else { &note }, 12.0));
        });
        if changed { self.model = model; self.effort = effort; }
        changed
    }

    fn chat_row(&mut self, ui: &mut Ui, s: &Sess) {
        let t = self.t; let on = self.sel.as_deref() == Some(&s.id) && !self.newc;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0 * (0.7 + 0.3 * self.dens())), Sense::click());
        let (h, p, a) = ui::state(ui, &resp, on, &s.id);
        let rr = r.shrink2(vec2(p, p));
        ui.painter().rect_filled(rr, Rounding::same(16.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h), t.secondary_container, a));
        let c = ui::lerp(t.on_surface, t.on_secondary_container, a);
        ui::ripple(ui, &resp, rr, c.gamma_multiply(0.16), &t);
        let title = if s.title.is_empty() { "New chat".to_string() } else { s.title.clone() };
        let mut x = rr.left() + 14.0 + 3.0 * h;
        if s.busy { ui.painter().circle_filled(pos2(x + 3.0, rr.top() + 17.0), 3.5, t.primary); x += 12.0; }
        if s.pinned { crate::svg::icon(ui.painter(), "pin", pos2(x + 6.0, rr.top() + 18.0), 12.0, t.on_variant); x += 16.0; }
        // a pin button on hover, at the right end of the title line
        let pin_r = egui::Rect::from_center_size(pos2(rr.right() - 20.0, rr.top() + 18.0), vec2(24.0, 24.0));
        let pin_hit = ui.interact(pin_r, Id::new(("pinbtn", &s.id)), Sense::click());
        let show_pin = resp.hovered() || pin_hit.hovered();
        let w = rr.right() - 12.0 - x - if show_pin { 26.0 } else { 0.0 };
        ui::fit_text(ui.painter(), pos2(x, rr.top() + 18.0), egui::Align2::LEFT_CENTER, &title, ui::medium(13.5), c, w);
        let sub = format!("{}{}{}", if s.label.is_empty() { String::new() } else { format!("[{}] ", s.label) }, ui::ago(s.mtime), if s.cwd.is_empty() { String::new() } else { format!(" · {}", s.cwd.rsplit('/').next().unwrap_or("")) });
        ui::fit_text(ui.painter(), pos2(x, rr.top() + 36.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(11.5), ui::lerp(t.on_variant, t.on_secondary_container, a * 0.8), w);
        if show_pin {
            if pin_hit.hovered() { ui.painter().rect_filled(pin_r, Rounding::same(8.0), t.on_surface.gamma_multiply(0.08)); }
            crate::svg::icon(ui.painter(), if s.pinned { "pin_off" } else { "pin" }, pin_r.center(), 14.0, if s.pinned { t.primary } else { t.on_variant });
        }
        if pin_hit.on_hover_text(if s.pinned { "Unpin" } else { "Pin to top" }).clicked() { self.api.pin(s.id.clone(), !s.pinned); }
        if resp.hovered() { self.api.prefetch(vec![s.id.clone()]); }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() { self.open(&s.id); }
        // right-click: pin, rename, copy
        let mut act: Option<usize> = None;
        resp.context_menu(|ui| {
            let items = vec![(if s.pinned { "pin_off|Unpin this chat".to_string() } else { "pin|Pin this chat".to_string() }, false), ("pencil|Rename or label…".to_string(), false), ("copy|Copy the conversation".to_string(), false)];
            ui.set_max_width(230.0); act = ui::menu_rows(ui, &t, &items, 220.0); if act.is_some() { ui.close_menu(); }
        });
        match act { Some(0) => self.api.pin(s.id.clone(), !s.pinned), Some(1) => { self.rename_id = Some(s.id.clone()); self.form.insert("rename".into(), s.title.clone()); }
            Some(2) => { let a = self.api.clone(); let id = s.id.clone(); let ctx = ui.ctx().clone(); std::thread::spawn(move || { a.load_msgs(&id); let txt: String = a.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(&id).map(|m| m.iter().filter(|x| x.role == "user" || x.role == "assistant").map(|x| format!("{}: {}", if x.role == "user" { "You" } else { "Claude" }, x.text)).collect::<Vec<_>>().join("\n\n")).unwrap_or_default(); ctx.copy_text(txt); a.toast("Conversation copied."); }); }
            _ => {} }
    }

    fn chat_pane(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t;
        let sess = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.sessions.iter().find(|s| s.id == id).cloned().unwrap_or_default() };
        let (title, pinned) = (sess.title.clone(), sess.pinned);
        let busy = sess.busy || self.is_busy(id);
        // prefs of this chat live on the server: mode, model and effort follow the chat
        if !self.prefs_for.contains(id) { let pk = format!("prefs_{id}");
            let pv = self.d(&pk);
            if pv.is_null() { if !self.form.contains_key(&pk) { self.form.insert(pk.clone(), "1".into()); let (a, g) = (self.api.clone(), format!("/sessions/{id}/prefs")); std::thread::spawn(move || a.hfetch(&pk, &g, true)); } }
            else { if pv["_error"].is_null() { self.mode = { let m = s_str(&pv, "mode"); if m.is_empty() { "auto".into() } else { m } }; self.model = s_str(&pv, "model"); self.effort = s_str(&pv, "effort"); } self.prefs_for.insert(id.to_string()); } }
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::hover());
        let sub = { let mut parts: Vec<String> = vec![]; parts.push(if sess.talk { "Talks".to_string() } else { sess.cwd.rsplit('/').next().unwrap_or("").to_string() }); if !sess.model.is_empty() { parts.push(pretty_model(&sess.model)); }
            parts.push(if sess.machine.is_empty() { crate::settings::hostname() } else { sess.machine.clone() }); if busy { let known = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).cloned(); let e = known.and_then(|m| self.eta(id, &m));   /* the lock is let go before eta takes it again */ parts.push(match e { Some((_, Some(l))) => format!("working now · {l}"), Some((el, None)) => format!("working for {el}"), None => "working now".into() }); } parts.retain(|x| !x.is_empty()); parts.join(" · ") };
        ui::fit_text(ui.painter(), pos2(hr.left() + 22.0, hr.top() + 26.0), egui::Align2::LEFT_CENTER, &if title.is_empty() { "Chat".to_string() } else { title.clone() }, ui::medium(18.0), t.on_surface, hr.width() - 150.0);
        ui::fit_text(ui.painter(), pos2(hr.left() + 22.0, hr.top() + 50.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(12.5), t.on_variant, hr.width() - 150.0);
        let ir = egui::Rect::from_min_size(pos2(hr.right() - 120.0, hr.top() + 14.0), vec2(112.0, 40.0));
        ui.allocate_ui_at_rect(ir, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::icon_button(ui, &t, "panel_right", "Plan and details", if self.panel { Kind::Tonal } else { Kind::Text }, true).clicked() { self.panel = !self.panel; }
            let more = ui::icon_button(ui, &t, "more", "More", Kind::Text, true);
            let mut it = vec![(if pinned { "pin_off|Unpin this chat".to_string() } else { "pin|Pin this chat".to_string() }, false), ("pencil|Rename or label…".to_string(), false), ("copy|Copy the conversation".to_string(), false), ("file|Save as Markdown".to_string(), false)]; if busy { it.push(("stop|Stop Claude".to_string(), false)); }
            if let Some(i) = ui::popup_menu(ui, &t, Id::new("chatmenu"), &more, &it) { match i {
                0 => self.api.pin(id.to_string(), !pinned),
                1 => { self.rename_id = Some(id.to_string()); self.form.insert("rename".into(), title.clone()); }
                2 => { let txt: String = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).map(|m| m.iter().filter(|x| x.role == "user" || x.role == "assistant").map(|x| format!("{}: {}", if x.role == "user" { "You" } else { "Claude" }, x.text)).collect::<Vec<_>>().join("\n\n")).unwrap_or_default(); ui.ctx().copy_text(txt); self.api.toast("Conversation copied."); }
                3 => self.export_chat_md(id, ui.ctx()),
                _ => self.api.stop(id.to_string()) } }
        }));
        ui.painter().line_segment([pos2(hr.left(), hr.bottom()), pos2(hr.right(), hr.bottom())], egui::Stroke::new(1.0, t.outline_variant));
        let bottom = self.composer_h.clamp(120.0, 330.0) + 14.0;
        let total_h = ui.available_height();
        let h = total_h - bottom;
        if self.panel {
            let pw = 300.0f32.min(ui.available_width() * 0.4);
            let full = ui.available_rect_before_wrap();
            let left = egui::Rect::from_min_max(full.min, pos2(full.right() - pw - 8.0, full.bottom()));
            let right = egui::Rect::from_min_max(pos2(full.right() - pw, full.top()), full.max);
            ui.allocate_ui_at_rect(left, |ui| { self.messages(ui, id, h); self.asks_dock(ui, id); self.composer(ui, id, busy); });
            ui.allocate_ui_at_rect(right.shrink2(vec2(8.0, 8.0)), |ui| self.side_panel(ui, id, &sess));
        } else { self.messages(ui, id, h); self.asks_dock(ui, id); self.composer(ui, id, busy); }
    }

    /// The plan of the chat and what it costs.
    /// A small window to give a chat a new name.
    pub fn rename_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.rename_id.clone() else { return };
        let t = self.t; let mut close = false;
        let sr = ctx.screen_rect();
        egui::Area::new(Id::new("rename_scrim")).order(egui::Order::Foreground).fixed_pos(sr.min).show(ctx, |ui| { let (r, resp) = ui.allocate_exact_size(sr.size(), Sense::click()); ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(110)); if resp.clicked() { close = true; } });
        let age = ctx.input(|i| i.time) - ctx.data(|d| d.get_temp::<f64>(Id::new("rename_t0"))).unwrap_or_else(|| { let n = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(Id::new("rename_t0"), n)); n });
        let sc = if t.motion { 0.92 + 0.08 * ui::spring_p(age as f32) } else { 1.0 }; if age < 0.9 { ctx.request_repaint(); }
        egui::Area::new(Id::new("rename_box")).order(egui::Order::Tooltip).pivot(egui::Align2::CENTER_CENTER).fixed_pos(sr.center() - vec2(0.0, 40.0)).show(ctx, |ui| {
            ui.set_opacity((age as f32 / 0.12).clamp(0.0, 1.0));
            egui::Frame::none().fill(t.container).rounding(Rounding::same(28.0)).inner_margin(Margin::same(22.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: Color32::from_black_alpha(110) }).show(ui, |ui| {
                ui.set_width(380.0 * sc);
                ui.label(RichText::new("Rename the chat").font(ui::medium(18.0)).color(t.on_surface)); ui.add_space(10.0);
                let fid = Id::new("rename_in"); let stroke = ui::focus_ring(ui, &t, fid, true);
                let mut v = self.val("rename");
                let resp = egui::Frame::none().fill(t.high).rounding(Rounding::same(14.0)).stroke(stroke).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut v).id(fid).frame(false).desired_width(f32::INFINITY))).inner;
                if !ctx.memory(|m| m.has_focus(fid)) && age < 0.5 { resp.request_focus(); }
                self.form.insert("rename".into(), v.clone());
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !self.form.contains_key("rename_label") { let cur = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.id == id).map(|s| s.label.clone()).unwrap_or_default(); self.form.insert("rename_label".into(), cur); }
                ui.add_space(12.0); ui.label(ui::muted(&t, "Label (optional, shown on the chat and searchable)", 12.0)); ui.add_space(4.0);
                let mut lb = self.val("rename_label");
                egui::Frame::none().fill(t.high).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut lb).id(Id::new("rename_lb")).frame(false).desired_width(f32::INFINITY).char_limit(24)));
                self.form.insert("rename_label".into(), lb.clone());
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button(ui, &t, "Save", Kind::Filled, !v.trim().is_empty()).clicked() || (enter && !v.trim().is_empty()) { let (a, idc, nm, lbl) = (self.api.clone(), id.clone(), v.trim().to_string(), lb.trim().to_string()); std::thread::spawn(move || { let _ = a.call("POST", "/chat-tags", Some(json!({"id": idc, "name": nm, "label": lbl}))); a.load_sessions(); }); close = true; }
                    if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { close = true; }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
        if close { self.rename_id = None; self.form.remove("rename"); self.form.remove("rename_label"); ctx.data_mut(|d| d.remove::<f64>(Id::new("rename_t0"))); }
    }

    /// What Claude did, one plain sentence per step (hover a step for the command itself).
    fn activity(&mut self, ui: &mut Ui, pad: f32, w: f32, tools: &[&Msg], key: &str) {
        let t = self.t;
        let steps: Vec<(&'static str, String, &Msg)> = tools.iter().map(|m| (step_icon(&m.name), explain(&m.name, &m.detail, &m.desc), *m)).collect();
        if steps.is_empty() { return; }
        let open = self.open_tools.contains(key); let shown = if open || steps.len() <= 6 { steps.len() } else { 5 };
        ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing.y = 1.0;
            for (ic, text, m) in steps.iter().take(shown) {
                let resp = ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::hover()); svg::icon(ui.painter(), ic, r.center(), 14.0, if m.error { t.error } else { t.on_variant }); ui.label(ui::muted(&t, text, 12.5)); }).response;
                if !m.detail.is_empty() || !m.result.is_empty() { resp.on_hover_ui(|ui| { ui.set_max_width(520.0);
                    if !m.detail.is_empty() { ui.label(RichText::new(m.detail.chars().take(400).collect::<String>()).monospace().size(11.5).color(t.on_surface)); }
                    if !m.result.is_empty() { ui.add_space(4.0); ui.label(RichText::new(m.result.chars().take(500).collect::<String>()).monospace().size(11.0).color(t.on_variant)); } }); }
            }
            if steps.len() > 6 { let label = if open { "Show fewer steps".to_string() } else { format!("Show all {} steps", steps.len()) };
                if ui::button(ui, &t, &label, Kind::Text, true).clicked() { if open { self.open_tools.remove(key); } else { self.open_tools.insert(key.to_string()); } } }
        }); });
        ui.add_space(6.0);
    }

    /// How long Claude has been working on this chat and how long it will probably take: from the plan (steps done) or from how long the earlier answers took.
    pub fn eta(&self, id: &str, msgs: &[Msg]) -> Option<(String, Option<String>)> {
        let start = msgs.iter().rev().find(|m| m.role == "user" && m.ts > 0.0).map(|m| m.ts)?;
        let elapsed = (chrono::Utc::now().timestamp_millis() as f64 - start).max(0.0);
        if elapsed > 8.0 * 3600e3 { return None; }
        let steps = self.st.lock().unwrap_or_else(|e| e.into_inner()).plans.get(id).cloned().unwrap_or_default();
        let total_est: Option<f64> = {
            let done = steps.iter().filter(|x| x.status == "completed").count() as f64; let doing = steps.iter().filter(|x| x.status == "in_progress").count() as f64;
            if !steps.is_empty() && done >= 1.0 { let f = ((done + 0.5 * doing) / steps.len() as f64).clamp(0.05, 0.98); Some(elapsed / f) }
            else { let mut d: Vec<f64> = msgs.iter().filter(|m| m.role == "assistant").filter_map(|m| footer_secs(&m.text)).filter(|x| *x >= 8.0).map(|x| x * 1000.0).collect(); d.truncate(40);
                if d.len() >= 2 { d.sort_by(|a, b| a.partial_cmp(b).unwrap()); Some(d[d.len() / 2]) } else { None } }
        };
        let left = total_est.map(|tot| { let rem = tot - elapsed; if rem < 0.0 { "taking longer than usual".to_string() } else if rem < 45_000.0 { "less than a minute left".to_string() } else { format!("about {} left", span(rem.max(60_000.0))) } });
        Some((span(elapsed), left))
    }

    fn side_panel(&mut self, ui: &mut Ui, id: &str, sess: &Sess) {
        let t = self.t;
        let steps = self.st.lock().unwrap_or_else(|e| e.into_inner()).plans.get(id).cloned().unwrap_or_default();
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Plan", 13.5).color(t.on_variant)); ui.add_space(6.0);
            if steps.is_empty() { ui.label(ui::muted(&t, "No plan in this chat yet.", 12.5)); }
            for st in &steps { ui.horizontal_top(|ui| { match st.status.as_str() { "completed" => ui::done_mark(ui, &t, 14.0), "in_progress" => ui::spinner(ui, &t, 14.0), _ => ui::todo_mark(ui, &t, 14.0) } ui.label(RichText::new(&st.text).size(12.5).color(if st.status == "pending" { t.on_variant } else { t.on_surface })); }); ui.add_space(4.0); }
        });
        ui.add_space(10.0);
        if !sess.cwd.is_empty() && !sess.talk { self.changes_card(ui, id, sess.busy); ui.add_space(10.0); }
        self.tools_card(ui, id); ui.add_space(10.0);
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Details", 13.5).color(t.on_variant)); ui.add_space(6.0);
            for (k, v) in [("Folder", sess.cwd.clone()), ("Model", pretty_model(&sess.model)), ("Tokens", ui::short(sess.tokens)), ("Cost", format!("${:.2}", sess.cost)), ("Last used", ui::ago_long(sess.mtime))] { if v.is_empty() { continue; }
                ui::row2(ui, 120.0, |ui| { ui.label(ui::muted(&t, k, 12.5)); }, |ui| { ui.label(RichText::new(&v).size(12.5).color(t.on_surface)); }); ui.add_space(2.0); }
        });
    }

    fn messages(&mut self, ui: &mut Ui, id: &str, h: f32) {
        let t = self.t;
        let (msgs, run, steps) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.msgs.get(id).cloned().unwrap_or_default(), st.run.clone().filter(|r| r.sid == id), st.plans.get(id).cloned().unwrap_or_default()) };
        let avail = ui.available_width(); let cw = self.chat_col_w(); let w = (avail - 32.0).min(cw); let pad = (avail - w) / 2.0;
        let (col_left, col_top) = (ui.max_rect().left() + pad, ui.cursor().top());
        ScrollArea::vertical().id_source(("msgs", id)).max_height(h.max(120.0)).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.add_space(12.0);
            let loaded = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.contains_key(id);
            if loaded && !self.msg_known.contains_key(id) { self.msg_known.insert(id.to_string(), msgs.len()); }
            let known = self.msg_known.get(id).copied().unwrap_or(usize::MAX);
            let mut group: Vec<&Msg> = vec![];
            for (i, m) in msgs.iter().enumerate() {
                // the simple view: the commands are not shown, but a sentence says what Claude did before it answered
                if m.role == "tool" && m.name == "ExitPlanMode" && !m.detail.is_empty() {
                    if !group.is_empty() { self.activity(ui, pad, w, &group, &format!("{id}:g{i}")); group.clear(); }
                    let active = msgs[i + 1..].iter().all(|x| x.role != "user" && x.role != "assistant") && !self.is_busy(id);   // the usage line after a turn does not count
                    ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.plan_approval(ui, id, &m.detail, active); }); });
                    ui.add_space(8.0); continue;
                }
                if m.role == "tool" { if !is_plan_tool(&m.name) { group.push(m); } continue; }
                if !group.is_empty() { self.activity(ui, pad, w, &group, &format!("{id}:g{i}")); group.clear(); }
                let key = format!("{id}:{i}");
                let age = if i >= known && t.motion { self.msg_seen.entry(key).or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() } else { 9.0 };
                ui::enter(ui, 0.0, age, 40.0, |ui| { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.message(ui, id, i, m); }); }); });
                ui.add_space(8.0);
            }
            if let Some(r) = &run { if !r.done { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w);
                if !r.text.is_empty() { md::render(ui, &r.text, &t); }
                let status = r.tools.iter().rev().find(|x| !is_plan_tool(&x.0)).map(|x| status_line(&x.0, &x.1)).unwrap_or_else(|| (if r.text.is_empty() { "Thinking…" } else { "Writing…" }).to_string());
                // the steps so far, in plain words, then what it is doing now and how long it will take
                let recent: Vec<&(String, String, String)> = r.tools.iter().filter(|x| !is_plan_tool(&x.0)).rev().skip(1).take(4).collect::<Vec<_>>().into_iter().rev().collect();
                for x in recent { ui.horizontal(|ui| { let (rr, _) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::hover()); svg::icon(ui.painter(), step_icon(&x.0), rr.center(), 14.0, t.on_variant); ui.label(ui::muted(&t, &explain(&x.0, &x.1, ""), 12.5)); }); }
                let more = self.eta(id, &msgs).map(|(el, left)| format!("{el}{}", left.map(|l| format!(" · {l}")).unwrap_or_default())).unwrap_or_default();
                ui.horizontal(|ui| { ui::spinner(ui, &t, 16.0); ui.label(ui::muted(&t, &status, 13.0)); if !more.is_empty() { ui.label(ui::muted(&t, &format!("· {more}"), 12.0)); } });
            }); }); } }
            if !group.is_empty() { self.activity(ui, pad, w, &group, &format!("{id}:gend")); group.clear(); }
            // a chat that Claude is working on elsewhere (or that has only commands so far): say what it is doing
            let live_here = run.as_ref().map(|r| !r.done).unwrap_or(false);
            let sbusy = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().any(|x| x.id == id && x.busy);
            let visible = msgs.iter().any(|m| m.role != "tool");
            if sbusy && !live_here {
                let word = msgs.iter().rev().find(|m| m.role == "tool" && !is_plan_tool(&m.name)).map(|m| status_line(&m.name, &m.detail)).unwrap_or_else(|| "Thinking…".to_string());
                let more = self.eta(id, &msgs).map(|(el, left)| format!("{el}{}", left.map(|l| format!(" · {l}")).unwrap_or_default())).unwrap_or_default();
                ui.horizontal(|ui| { ui.add_space(pad); ui::spinner(ui, &t, 16.0); ui.label(ui::muted(&t, &word, 13.0)); if !more.is_empty() { ui.label(ui::muted(&t, &format!("· {more}"), 12.0)); } });
            } else if !visible && !live_here && !msgs.is_empty() {
                ui.horizontal(|ui| { ui.add_space(pad); ui.label(ui::muted(&t, "Claude only ran commands here. Nothing to show in the simple view.", 13.0)); });
            } else if msgs.is_empty() && !live_here && self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.contains_key(id) {
                ui.horizontal(|ui| { ui.add_space(pad); ui.label(ui::muted(&t, "No messages yet. Write the first one below.", 13.0)); });
            }
            if !steps.is_empty() { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.plan_card(ui, &steps); }); }); }
            ui.add_space(8.0);
        });
        // a mod can make the chat column draggable: a handle on both edges, the width is remembered
        if self.nm_b("chat-width-resizable") == Some(true) { let t = self.t;
            for side in [-1.0f32, 1.0] { let x = if side < 0.0 { col_left } else { col_left + w }; let hr = egui::Rect::from_min_size(pos2(x - 7.0, col_top), vec2(14.0, h.max(120.0)));
                let resp = ui.interact(hr, Id::new(("col_handle", side as i32)), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if resp.dragged() { let dx = resp.drag_delta().x * side; self.chat_w_saved = Some((w + dx * 2.0).clamp(500.0, 1600.0)); ui.ctx().request_repaint(); }
                if resp.drag_stopped() { if let Some(v) = self.chat_w_saved { self.set_setting("chatW", json!(v)); } }
                let a = ui.ctx().animate_bool_with_time(resp.id.with("a"), resp.hovered() || resp.dragged(), 0.15);
                if a > 0.01 { ui.painter().rect_filled(egui::Rect::from_center_size(pos2(x, col_top + h.max(120.0) / 2.0), vec2(4.0, 56.0 + 24.0 * a)), Rounding::same(2.0), t.primary.gamma_multiply(0.85 * a)); } } }
    }

    fn message(&mut self, ui: &mut Ui, id: &str, i: usize, m: &Msg) {
        let t = self.t;
        match m.role.as_str() {
            "user" => { ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                // lines like "@/home/me/picture.png" are attachments: they show as pictures and file chips
                let (mut atts, mut said): (Vec<String>, Vec<&str>) = (vec![], vec![]);
                for l in m.text.lines() { let tr = l.trim(); if tr.starts_with("@/") && !tr.contains(char::is_whitespace) { atts.push(tr[1..].to_string()); } else { said.push(l); } }
                let said = said.join("\n").trim().to_string();
                let flat = self.nm_s("message-style").as_deref() == Some("flat"); let ts_on = self.nm_b("timestamps") != Some(false);
                egui::Frame::none().fill(if flat { Color32::TRANSPARENT } else { t.primary_container }).rounding(Rounding { nw: 20.0, ne: 20.0, sw: 20.0, se: 6.0 }).stroke(if flat { egui::Stroke::NONE } else { egui::Stroke::NONE }).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                    let mw = ui.available_width() * 0.8;
                    let gw = if said.is_empty() { 0.0 } else { ui.painter().layout(said.clone(), egui::FontId::proportional(14.0), t.on_primary_container, mw).size().x };
                    let imgs = atts.iter().filter(|p| crate::attach::is_image(p)).count();
                    ui.set_width((gw.max(if imgs > 0 { 190.0 } else { 70.0 })).min(mw) + 2.0);
                    ui.vertical(|ui| {
                        for p in &atts { if crate::attach::is_image(p) { ui.add(egui::Image::new(format!("file://{p}")).max_size(vec2(260.0, 190.0)).rounding(Rounding::same(12.0))); ui.add_space(4.0); }
                            else { ui.horizontal(|ui| { svg::icon(ui.painter(), "file", ui.cursor().min + vec2(8.0, 10.0), 15.0, t.on_primary_container); ui.add_space(20.0); ui.label(RichText::new(p.rsplit('/').next().unwrap_or(p)).size(12.5).color(t.on_primary_container)); }); } }
                        if !said.is_empty() { ui.label(RichText::new(&said).color(if flat { t.on_surface } else { t.on_primary_container }).size(14.0)); }
                        if m.ts > 0.0 && ts_on { ui.with_layout(Layout::top_down(Align::Max), |ui| ui.label(RichText::new(clock(m.ts)).size(11.0).color(if flat { t.on_variant } else { t.on_primary_container.gamma_multiply(0.7) }))); } }); }); }); }
            "tool" => {}
            _ => { md::render(ui, &m.text, &t); if m.ts > 0.0 && !m.text.contains(" output · ") && self.nm_b("timestamps") != Some(false) { ui.label(ui::muted(&t, &clock(m.ts), 11.5)); } }
        }
    }

    #[allow(dead_code)]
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

    /// Claude's plan before it builds: read it, then approve (it starts working) or ask for changes.
    fn plan_approval(&mut self, ui: &mut Ui, id: &str, plan: &str, active: bool) {
        let t = self.t;
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| {
            ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, if active { "PLAN READY FOR YOUR OK" } else { "PLAN" }, 11.5).color(t.primary));
            ui.add_space(6.0);
            // a short plan is shown whole; only a long one scrolls
            if plan.len() < 1400 && plan.lines().count() <= 14 { ui.add(egui::Label::new(RichText::new(plan).size(13.5).color(t.on_surface)).wrap()); }
            else { ScrollArea::vertical().id_source(format!("plan_{id}_{}", plan.len())).max_height(300.0).auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(plan).size(13.5).color(t.on_surface)).wrap()); }); }
            if active {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui::button(ui, &t, "Approve and build", Kind::Filled, true).clicked() { self.mode = "acceptEdits".into(); self.composer = "The plan is approved. Go ahead and build it.".into(); self.submit(id, false); }
                    if ui::button(ui, &t, "Change the plan", Kind::Tonal, true).clicked() { ui.ctx().memory_mut(|m| m.request_focus(Id::new("composer_in"))); self.api.toast("Tell Claude what to change, then send."); }
                });
            }
        });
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
        let asks: Vec<Ask> = self.st.lock().unwrap_or_else(|e| e.into_inner()).asks.iter().filter(|a| a.session == id).cloned().collect();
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
        self.mod_slot(ui, "chat");
        let avail = ui.available_width(); let cw = self.chat_col_w(); let w = (avail - 32.0).min(cw);
        // a picture that was pasted in the background
        let pasted = self.d("pasted"); if let Some(pth) = pasted["path"].as_str() { let pth = pth.to_string(); self.api.put("pasted", serde_json::Value::Null); self.add_file(&pth); }
        ui.horizontal(|ui| { ui.add_space((avail - w) / 2.0); ui.vertical(|ui| {
            ui.set_width(w); ui.set_max_height(520.0);
            let queued = self.queue.get(id).map(|q| q.len()).unwrap_or(0);
            if queued > 0 { ui.label(ui::muted(&t, &format!("{queued} message(s) waiting for Claude"), 12.0)); }
            let cid = Id::new("composer_in"); let cstroke = ui::focus_ring(ui, &t, cid, ui.memory(|m| m.has_focus(cid)));
            let fr = egui::Frame::none().fill(t.high).rounding(Rounding::same(R_L)).stroke(cstroke).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                ui.set_width(w - 24.0);
                // what is attached
                if !self.files.is_empty() {
                    let mut remove: Option<usize> = None;
                    ui.horizontal_wrapped(|ui| { for (i, (name, path)) in self.files.iter().enumerate() {
                        let img = crate::attach::is_image(path);
                        let size = if img { vec2(72.0, 72.0) } else { vec2(ui.painter().layout_no_wrap(name.clone(), egui::FontId::proportional(12.5), t.on_surface).size().x + 44.0, 34.0) };
                        let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
                        let age = ui.ctx().animate_bool_with_time(Id::new(("att_in", path)), true, if t.motion { 0.25 } else { 0.0 });
                        let r = egui::Rect::from_center_size(r.center(), r.size() * (0.8 + 0.2 * age));
                        if img { egui::Image::new(format!("file://{path}")).fit_to_exact_size(r.size()).rounding(Rounding::same(12.0)).paint_at(ui, r); }
                        else { ui.painter().rect_filled(r, Rounding::same(17.0), t.highest); svg::icon(ui.painter(), "file", pos2(r.left() + 18.0, r.center().y), 16.0, t.on_variant); ui::fit_text(ui.painter(), pos2(r.left() + 32.0, r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.5), t.on_surface, r.width() - 40.0); }
                        let xr = egui::Rect::from_center_size(pos2(r.right() - 8.0, r.top() + 8.0), vec2(20.0, 20.0));
                        let xresp = ui.interact(xr, Id::new(("att_x", i)), Sense::click());
                        if resp.hovered() || xresp.hovered() || !img { ui.painter().circle_filled(xr.center(), 9.0, t.lowest.gamma_multiply(0.9)); svg::icon(ui.painter(), "x", xr.center(), 11.0, t.on_surface); }
                        if xresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { remove = Some(i); } } });
                    if let Some(i) = remove { self.files.remove(i); }
                    ui.add_space(6.0);
                }
                // the message: it grows with what you write and scrolls past a few lines
                let mut enter = false;
                egui::ScrollArea::vertical().id_source("compscroll").max_height(190.0).auto_shrink([false, true]).show(ui, |ui| {
                    let te = ui.add(egui::TextEdit::multiline(&mut self.composer).id(cid).hint_text(if busy { "Claude is working — add a message to the queue" } else { "Message Claude" }).frame(false).desired_rows(2).desired_width(f32::INFINITY));
                    enter = te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                    // Ctrl+V with a picture on the clipboard attaches it (text pastes as usual)
                    if te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::V) && i.modifiers.command) { let a = self.api.clone(); std::thread::spawn(move || { if let Some(p) = crate::attach::clipboard_image() { a.put("pasted", serde_json::json!({"path": p.to_string_lossy()})); } }); }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui::icon_button(ui, &t, "paperclip", "Attach pictures or files", Kind::Text, true).clicked() { let a = self.api.clone(); std::thread::spawn(move || { let f = crate::attach::pick_files(); if !f.is_empty() { a.put("picked", serde_json::json!(f.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>())); } }); }
                    let modes = [("auto", "Auto"), ("acceptEdits", "Edits"), ("plan", "Plan only"), ("manual", "Ask me"), ("bypassPermissions", "Full auto")];
                    let mut changed = false;
                    {
                        let cur = self.mode.clone();
                        let label = modes.iter().find(|x| x.0 == cur).map(|x| x.1).unwrap_or(modes[0].1);
                        let items: Vec<(String, bool)> = modes.iter().map(|x| (x.1.to_string(), x.0 == cur)).collect();
                        if let Some(i) = ui::chip_menu(ui, &t, Id::new(("cc", "mode")), label, &items) { self.mode = modes[i].0.to_string(); changed = true; }
                    }
                    if self.model_picker(ui) { changed = true; }
                    if changed && !id.is_empty() { self.api.act(&format!("/sessions/{id}/prefs"), json!({"mode": self.mode, "model": self.model, "effort": self.effort}), &format!("prefs_{id}"), &format!("/sessions/{id}/prefs"), true); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can = !self.composer.trim().is_empty() || !self.files.is_empty();
                        if ui::icon_button(ui, &t, "arrow_up", if busy { "Queue this message" } else { "Send (Enter)" }, Kind::Filled, can).clicked() || (enter && can) { self.submit(id, busy); }
                        if busy && !id.is_empty() && ui::icon_button(ui, &t, "stop", "Stop Claude", Kind::Tonal, true).clicked() { self.api.stop(id.to_string()); }
                        if ui::button(ui, &t, "Improve", Kind::Outlined, !self.composer.trim().is_empty()).on_hover_text("Improve the message").clicked() { self.api.improve(self.composer.clone()); }
                    });
                });
                if enter { ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s == "\n"))); }
            });
            { let cwd = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.sessions.iter().find(|s| s.id == id).map(|s| s.cwd.clone()) }.unwrap_or_else(|| self.new_cwd.clone()); self.slash_menu(ui.ctx(), fr.response.rect, &cwd); }
            self.composer_h = fr.response.rect.height() + 14.0 + if queued > 0 { 20.0 } else { 0.0 } + if self.mode == "bypassPermissions" { 20.0 } else { 0.0 };
            if self.mode == "bypassPermissions" { ui.label(RichText::new("Full auto lets Claude run any command on this computer without asking.").size(12.0).color(t.error)); }
            let imp = { let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.improved.take() };
            if let Some(x) = imp { self.composer = x; }
            let back = { let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.unsent.take() };   // a message that could not be sent comes back, so nothing typed is lost
            if let Some(x) = back { if self.composer.trim().is_empty() { self.composer = x; } }
        }); });
    }

    /// Puts a file next to the message. Pictures show as small previews.
    pub fn add_file(&mut self, path: &str) {
        let p = std::path::Path::new(path);
        let Ok(meta) = std::fs::metadata(p) else { self.api.toast("That file could not be read."); return; };
        if meta.is_dir() { self.api.toast("Pick a file, not a folder."); return; }
        if meta.len() > 25_000_000 { self.api.toast("That file is over 25 MB."); return; }
        let up = crate::attach::usable_path(p).to_string_lossy().to_string();
        if self.files.iter().any(|f| f.1 == up) || self.files.len() >= 10 { return; }
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
        self.files.push((name, up));
    }

    pub fn submit(&mut self, id: &str, busy: bool) {
        if self.composer.trim().is_empty() && self.files.is_empty() { return; }
        let refs: String = self.files.iter().map(|f| format!("\n@{}", f.1)).collect();
        let text = format!("{}{}", self.composer.trim(), refs).trim().to_string();
        let cwd = if id.is_empty() { if self.new_cwd.is_empty() { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); if st.root.is_empty() { st.projects.first().map(|p| p.path.clone()).unwrap_or_default() } else { st.root.clone() } } else { self.new_cwd.clone() } } else { String::new() };
        if id.is_empty() && cwd.is_empty() { self.api.toast("Pick a folder to work in first."); return; }
        let Some(text) = self.mods_before_send(text) else { return };   // a mod script may change the message or stop it
        self.composer.clear(); self.files.clear();
        if busy { self.queue.entry(id.to_string()).or_default().push(text); return; }
        let kind = if id.is_empty() && self.new_talk { "talk" } else { "code" };
        if id.is_empty() { self.following = true; }
        let on_srv = id.is_empty() && self.val("new_srv") == "1";
        self.api.send(id.to_string(), text, cwd, self.mode.clone(), self.model.clone(), self.effort.clone(), kind, on_srv);
    }

    /// Reads a folder of this computer (the browser below shows it).
    pub fn fs_load(&self, path: &str) {
        let (a, p, hidden, srv) = (self.api.clone(), path.to_string(), self.val("fs_hidden") == "1", self.val("fs_srv") == "1");
        std::thread::spawn(move || { let q = format!("/fs?path={}{}", p.replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('&', "%26"), if hidden { "&hidden=1" } else { "" }); let r = if srv { a.hcall("GET", &q, None) } else { a.call("GET", &q, None) }; a.put("fs", match r { Ok(v) => v, Err(e) => json!({"_error": e}) }); });
    }
    /// A window to browse folders, make a new one and choose where to work.
    pub fn folder_browser(&mut self, ctx: &egui::Context) {
        if self.val("fs_open").is_empty() { return; }
        let t = self.t; let mut close = false; let sr = ctx.screen_rect();
        let fs = self.d("fs");
        egui::Area::new(Id::new("fs_scrim")).order(egui::Order::Foreground).fixed_pos(sr.min).show(ctx, |ui| { let (r, resp) = ui.allocate_exact_size(sr.size(), Sense::click()); ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(110)); if resp.clicked() { close = true; } });
        egui::Area::new(Id::new("fs_box")).order(egui::Order::Tooltip).pivot(egui::Align2::CENTER_CENTER).fixed_pos(sr.center()).show(ctx, |ui| {
            egui::Frame::none().fill(t.container).rounding(Rounding::same(28.0)).inner_margin(Margin::same(22.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: Color32::from_black_alpha(110) }).show(ui, |ui| {
                ui.set_width(520.0f32.min(sr.width() - 80.0));
                ui::row2(ui, 50.0, |ui| { ui.label(RichText::new("Pick a folder").font(ui::medium(18.0)).color(t.on_surface)); }, |ui| { if ui::icon_button(ui, &t, "x", "Close", Kind::Text, true).clicked() { close = true; } });
                if self.api.hub().0 != self.api.base { let srv = self.val("fs_srv") == "1"; ui.horizontal(|ui| {
                    if ui::chip(ui, &t, "This computer", !srv).clicked() && srv { self.form.remove("fs_srv"); self.api.put("fs", serde_json::Value::Null); self.fs_load(""); }
                    if ui::chip(ui, &t, "Server", srv).clicked() && !srv { self.form.insert("fs_srv".into(), "1".into()); self.api.put("fs", serde_json::Value::Null); self.fs_load(""); } }); ui.add_space(8.0); }
                if let Some(e) = fs["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); }
                let cur = s_str(&fs, "path");
                ui::fit_text(ui.painter(), pos2(ui.cursor().left() + 2.0, ui.cursor().top() + 10.0), egui::Align2::LEFT_CENTER, &cur, egui::FontId::monospace(12.0), t.on_variant, ui.available_width()); ui.add_space(22.0);
                let mut go: Option<String> = None;
                egui::ScrollArea::vertical().id_source("fslist").max_height(300.0).min_scrolled_height(220.0).auto_shrink([false, false]).show(ui, |ui| {
                    if let Some(par) = fs["parent"].as_str() { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, "up");
                        ui.painter().rect_filled(r, Rounding::same(12.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.07), h)); svg::icon(ui.painter(), "back", pos2(r.left() + 22.0, r.center().y), 18.0, t.on_variant); ui.painter().text(pos2(r.left() + 44.0, r.center().y), egui::Align2::LEFT_CENTER, "Up one folder", egui::FontId::proportional(13.5), t.on_variant);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { go = Some(par.to_string()); } }
                    let dirs = serde_json::Value::as_array(&fs["dirs"]).cloned().unwrap_or_default();
                    for d in &dirs { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, &s_str(d, "path"));
                        ui.painter().rect_filled(r, Rounding::same(12.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.07), h)); ui::ripple(ui, &resp, r, t.on_surface.gamma_multiply(0.12), &t);
                        svg::icon(ui.painter(), "folder", pos2(r.left() + 22.0, r.center().y), 18.0, t.primary); ui::fit_text(ui.painter(), pos2(r.left() + 44.0, r.center().y), egui::Align2::LEFT_CENTER, &s_str(d, "name"), egui::FontId::proportional(13.5), t.on_surface, r.width() - 110.0);
                        if d["git"].as_bool() == Some(true) { ui.painter().text(pos2(r.right() - 14.0, r.center().y), egui::Align2::RIGHT_CENTER, "git", egui::FontId::proportional(11.5), t.on_variant); }
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { go = Some(s_str(d, "path")); } }
                    if dirs.is_empty() && fs["_error"].is_null() && !fs.is_null() { ui.label(ui::muted(&t, "No folders in here.", 13.0)); }
                });
                if let Some(p) = go { self.fs_load(&p); }
                ui.add_space(10.0);
                // a new folder here
                let nid = Id::new("fs_new_in"); let stroke = ui::focus_ring(ui, &t, nid, ui.memory(|m| m.has_focus(nid))); let mut nv = self.val("fs_new");
                ui.horizontal(|ui| { egui::Frame::none().fill(t.high).rounding(Rounding::same(22.0)).stroke(stroke).inner_margin(Margin::symmetric(16.0, 8.0)).show(ui, |ui| { ui.set_width(300.0f32.min(ui.available_width() - 150.0).max(120.0)); ui.add(egui::TextEdit::singleline(&mut nv).id(nid).hint_text("New folder name").frame(false).desired_width(f32::INFINITY)); });
                    self.form.insert("fs_new".into(), nv.clone());
                    if ui::button(ui, &t, "Make folder", Kind::Tonal, !nv.trim().is_empty() && !cur.is_empty()).clicked() { let (a, path, name, srv) = (self.api.clone(), cur.clone(), nv.trim().to_string(), self.val("fs_srv") == "1"); self.form.remove("fs_new");
                        std::thread::spawn(move || match (if srv { a.hcall("POST", "/fs/mkdir", Some(json!({"path": path, "name": name}))) } else { a.call("POST", "/fs/mkdir", Some(json!({"path": path, "name": name}))) }) { Ok(r) => { let np = s_str(&r, "path"); let q = format!("/fs?path={}", np.replace('%', "%25").replace(' ', "%20")); if let Ok(v) = (if srv { a.hcall("GET", &q, None) } else { a.call("GET", &q, None) }) { a.put("fs", v); } } Err(e) => a.toast(e) }); } });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let hid = self.val("fs_hidden") == "1";
                    if ui::chip(ui, &t, "Show hidden folders", hid).clicked() { self.form.insert("fs_hidden".into(), if hid { "0".into() } else { "1".into() }); self.fs_load(&cur); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui::button(ui, &t, "Work in this folder", Kind::Filled, !cur.is_empty()).clicked() { self.new_cwd = cur.clone(); if self.val("fs_srv") == "1" { self.form.insert("new_srv".into(), "1".into()); } else { self.form.remove("new_srv"); } close = true; } });
                });
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
        if close { self.form.remove("fs_open"); }
    }

    fn new_chat(&mut self, ui: &mut Ui) {
        let t = self.t;
        let projects = self.st.lock().unwrap_or_else(|e| e.into_inner()).projects.clone();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.18);
            ui.label(RichText::new("What are we working on?").font(ui::medium(22.0)).color(t.on_surface));
            if !self.new_talk { ui.add_space(8.0); self.template_chips(ui); }
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| { ui.add_space((ui.available_width() - 360.0).max(0.0) / 2.0);
                if ui::chip(ui, &t, "Code", !self.new_talk).clicked() { self.new_talk = false; }
                if ui::chip(ui, &t, "Talk", self.new_talk).clicked() { self.new_talk = true; } });
            if !self.new_talk {
                ui.horizontal_wrapped(|ui| { ui.add_space((ui.available_width() - 520.0).max(0.0) / 2.0);
                    for p in projects.iter().take(5) { if ui::chip(ui, &t, &p.name, self.new_cwd == p.path && self.val("new_srv") != "1").clicked() { self.new_cwd = p.path.clone(); self.form.remove("new_srv"); } }
                    if ui::chip(ui, &t, "Browse…", false).clicked() { self.form.insert("fs_open".into(), "1".into()); if self.val("new_srv") == "1" { self.form.insert("fs_srv".into(), "1".into()); } else { self.form.remove("fs_srv"); } let p = self.new_cwd.clone(); self.fs_load(&p); } });
                // a chosen folder that is not one of the chips
                if !self.new_cwd.is_empty() && (self.val("new_srv") == "1" || !projects.iter().any(|p| p.path == self.new_cwd)) { ui.add_space(4.0); ui.label(ui::muted(&t, &format!("Working in {}{}", self.new_cwd, if self.val("new_srv") == "1" { " (on the server)" } else { "" }), 12.5)); }
                ui.add_space(8.0);
                // a new project: a folder with that name in your projects folder
                ui.horizontal(|ui| { ui.add_space((ui.available_width() - 440.0).max(0.0) / 2.0);
                    let id = Id::new("newproj_in"); let stroke = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id))); let mut v = self.val("newproj");
                    egui::Frame::none().fill(t.high).rounding(Rounding::same(22.0)).stroke(stroke).inner_margin(Margin::symmetric(16.0, 8.0)).show(ui, |ui| { ui.set_width(250.0); ui.add(egui::TextEdit::singleline(&mut v).id(id).hint_text("New project name, e.g. budget-app").frame(false).desired_width(f32::INFINITY)); });
                    self.form.insert("newproj".into(), v.clone());
                    if ui::button(ui, &t, "Create project", Kind::Tonal, !v.trim().is_empty()).clicked() { let (a, name) = (self.api.clone(), v.trim().to_string()); self.form.remove("newproj");
                        std::thread::spawn(move || match a.call("POST", "/projects", Some(json!({"name": name}))) { Ok(r) => { a.put("newproj_made", r); a.load_projects(); } Err(e) => a.toast(e) }); } });
                if let Some(pth) = self.d("newproj_made")["path"].as_str() { self.new_cwd = pth.to_string(); self.api.put("newproj_made", serde_json::Value::Null); self.api.toast("Project made. Tell Claude what to build."); }
            }
        });
        ui.add_space(16.0);
        self.composer(ui, "", false);
    }
}
fn now_ms() -> f64 { chrono::Utc::now().timestamp_millis() as f64 }
pub fn _k(_: Stroke) {}

fn s_str(v: &serde_json::Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
/// "claude-sonnet-5-5" becomes "Sonnet 5.5".
pub fn pretty_model(m: &str) -> String {
    let m = m.trim_start_matches("claude-"); let mut parts = m.split('-'); let name = parts.next().unwrap_or("");
    let nums: Vec<&str> = parts.filter(|p| p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit())).collect();
    let mut n = name.to_string(); if let Some(c) = n.get_mut(0..1) { c.make_ascii_uppercase(); }
    if nums.is_empty() { n } else { format!("{n} {}", nums.join(".")) }
}
fn clock(ms: f64) -> String { chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.with_timezone(&chrono::Local).format("%I:%M %p").to_string()).unwrap_or_default() }

/// The last part of a path or command, short.
fn short_name(d: &str) -> String { let d = d.trim(); let last = d.rsplit('/').next().unwrap_or(d); let t: String = last.chars().take(40).collect(); t }
/// What Claude is doing right now, in a few plain words ("Reading chats.rs…").
fn status_line(tool: &str, detail: &str) -> String {
    let f = short_name(detail);
    match tool {
        "Bash" => "Running a command…".into(), "Read" if !f.is_empty() => format!("Reading {f}…"), "Read" => "Reading files…".into(),
        "Edit" | "MultiEdit" | "NotebookEdit" if !f.is_empty() => format!("Editing {f}…"), "Write" if !f.is_empty() => format!("Writing {f}…"),
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => "Writing code…".into(),
        "Grep" | "Glob" => "Searching the project…".into(), "WebSearch" | "WebFetch" => "Looking something up online…".into(), "Task" => "Asking a helper…".into(), _ => "Working…".into(),
    }
}

fn step_icon(tool: &str) -> &'static str { match tool { "Read" => "file", "Edit" | "MultiEdit" | "NotebookEdit" | "Write" => "pencil", "Bash" => "terminal", "Grep" | "Glob" => "search", "WebSearch" | "WebFetch" => "globe", "Task" => "bot", _ => "tool" } }
fn cap(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }
fn trunc(s: &str, n: usize) -> String { let t: String = s.chars().take(n).collect(); if s.chars().count() > n { format!("{t}…") } else { t } }
/// One plain sentence for a step Claude took.
pub fn explain(name: &str, detail: &str, desc: &str) -> String {
    let f = short_name(detail);
    match name {
        "Read" => if f.is_empty() { "Read a file".into() } else { format!("Read {f}") },
        "Edit" | "MultiEdit" | "NotebookEdit" => if f.is_empty() { "Edited a file".into() } else { format!("Edited {f}") },
        "Write" => if f.is_empty() { "Wrote a file".into() } else { format!("Wrote {f}") },
        "Grep" => format!("Searched for “{}”", trunc(detail, 40)), "Glob" => format!("Looked for files like {}", trunc(detail, 40)),
        "WebFetch" => "Opened a web page".into(), "WebSearch" => "Searched the web".into(), "Task" => "Asked a helper".into(),
        "Bash" => if !desc.trim().is_empty() { cap(desc.trim().trim_end_matches('.')) } else { explain_cmd(detail) },
        other => format!("Used {other}"),
    }
}
/// What a shell command does, in words.
fn explain_cmd(cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split(|c| c == '\n').next().unwrap_or("").split("&&").map(|p| p.trim()).filter(|p| !p.is_empty() && !p.starts_with("cd ") && !p.starts_with("export ") && !p.starts_with("sleep ") && !p.starts_with("set ")).collect();
    let main = parts.first().copied().unwrap_or(cmd.trim()); let main = main.split('|').next().unwrap_or(main).trim();
    let tok: Vec<&str> = main.split_whitespace().collect(); let first = tok.first().copied().unwrap_or("").rsplit('/').next().unwrap_or("");
    let second = tok.get(1).copied().unwrap_or("");
    let file = || tok.iter().skip(1).find(|x| !x.starts_with('-')).map(|x| short_name(x)).unwrap_or_default();
    if main.contains("<<") && (first == "python" || first == "python3" || first == "node" || first == "bash" || first == "sh" || first == "cat" || first == "ruby") { return if first == "cat" { format!("Wrote {}", main.rsplit('>').next().map(|x| short_name(x.trim())).filter(|x| !x.is_empty()).unwrap_or_else(|| "a file".into())) } else { "Ran a script".into() }; }
    match first {
        "cargo" => match second { "build" => "Built the project", "test" => "Ran the tests", "check" => "Checked that the code compiles", "run" => "Ran the program", "fmt" => "Formatted the code", "clippy" => "Checked the code style", _ => "Ran cargo" }.into(),
        "npm" | "pnpm" | "yarn" | "npx" => match second { "install" | "i" | "add" => "Installed packages".to_string(), "test" => "Ran the tests".to_string(), "run" => format!("Ran the {} script", tok.get(2).copied().unwrap_or("")), "ci" => "Installed packages".to_string(), _ => "Ran a Node command".to_string() },
        "git" => match second { "status" => "Checked what changed", "diff" => "Looked at the changes", "add" => "Staged the changes", "commit" => "Saved the changes (commit)", "push" => "Pushed to GitHub", "pull" | "fetch" => "Fetched changes", "log" | "show" => "Looked at the history", "tag" => "Made a tag", "checkout" | "switch" => "Switched branch", "stash" => "Put changes aside", _ => "Ran git" }.into(),
        "gh" => match second { "run" => "Checked the build on GitHub", "release" => "Checked a release on GitHub", "pr" => "Worked with a pull request", _ => "Used GitHub" }.into(),
        "ls" | "tree" | "du" | "df" => "Listed files".into(), "pwd" | "whoami" | "date" | "uname" => "Checked the system".into(),
        "cat" | "head" | "tail" | "less" | "bat" => { let f = file(); if f.is_empty() { "Read a file".into() } else { format!("Read {f}") } }
        "grep" | "rg" | "ack" | "ag" => "Searched the code".into(), "find" | "fd" | "locate" => "Looked for files".into(), "wc" | "sort" | "uniq" => "Counted and sorted text".into(),
        "mkdir" => "Made a folder".into(), "rm" | "rmdir" | "trash" => "Deleted files".into(), "mv" => "Moved files".into(), "cp" => "Copied files".into(), "touch" => "Made an empty file".into(), "chmod" | "chown" => "Changed permissions".into(), "ln" => "Made a link".into(),
        "curl" | "wget" | "http" => "Fetched something from the web".into(), "ssh" | "scp" | "rsync" => "Worked on another computer".into(),
        "python" | "python3" | "node" | "ruby" | "perl" | "bash" | "sh" | "fish" => "Ran a script".into(), "sed" | "awk" => "Edited text with a command".into(),
        "pkill" | "kill" | "killall" => "Stopped a program".into(), "make" | "cmake" | "ninja" | "gradle" | "./gradlew" => "Built the project".into(), "docker" | "podman" => "Ran a container command".into(),
        "echo" | "printf" => "Wrote a note".into(), "sleep" | "wait" => "Waited".into(), "tar" | "unzip" | "zip" | "gzip" => "Packed or unpacked files".into(), "diff" | "cmp" => "Compared files".into(), "open" | "xdg-open" => "Opened something".into(),
        "grim" | "import" | "scrot" => "Took a screenshot".into(), "xdotool" | "ydotool" => "Used the mouse and keyboard".into(),
        "" => "Ran a command".into(),
        _ => format!("Ran {}", trunc(main, 50)),
    }
}
/// "1h 4m", "9m 19s", "40s".
fn span(ms: f64) -> String { let s = (ms / 1000.0).round() as i64; if s < 60 { format!("{s}s") } else if s < 600 { format!("{}m {}s", s / 60, s % 60) } else if s < 3600 { format!("{} min", s / 60) } else { format!("{}h {}m", s / 3600, (s % 3600) / 60) } }
/// The time at the end of "37 output · 21k input · 9m 19s".
fn footer_secs(text: &str) -> Option<f64> {
    if !text.contains(" output · ") { return None; }
    let last = text.rsplit(" · ").next()?; let mut total = 0.0; let mut any = false;
    for tok in last.split_whitespace() { let (num, unit) = tok.split_at(tok.len().saturating_sub(1)); if let Ok(v) = num.parse::<f64>() { match unit { "h" => { total += v * 3600.0; any = true } "m" => { total += v * 60.0; any = true } "s" => { total += v; any = true } _ => {} } } }
    if any { Some(total) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps_are_explained_in_plain_words() {
        assert_eq!(explain("Read", "/a/b/chats.rs", ""), "Read chats.rs");
        assert_eq!(explain("Edit", "/a/b/app.rs", ""), "Edited app.rs");
        assert_eq!(explain("Bash", "cd /x && cargo build --release 2>&1 | tail", ""), "Built the project");
        assert_eq!(explain("Bash", "cd /x && git commit -q -m hi", ""), "Saved the changes (commit)");
        assert_eq!(explain("Bash", "python3 - <<'E'\nprint(1)\nE", ""), "Ran a script");
        assert_eq!(explain("Bash", "ls -la", ""), "Listed files");
        assert_eq!(explain("Bash", "whatever-tool --flag", "Check the build."), "Check the build");
        assert_eq!(explain("Bash", "fancytool a b", ""), "Ran fancytool a b");
    }
    #[test]
    fn the_time_of_an_earlier_answer_is_read() {
        assert_eq!(footer_secs("37 output · 21k input · 9m 19s"), Some(559.0));
        assert_eq!(footer_secs("45 output · 21k input · 1s"), Some(1.0));
        assert_eq!(footer_secs("just text"), None);
        assert_eq!(span(559_000.0), "9m 19s"); assert_eq!(span(3_900_000.0), "1h 5m");
    }
}
