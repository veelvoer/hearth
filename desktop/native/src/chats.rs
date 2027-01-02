//! The Chats page: the list, the chat pane (messages, plan, asks, composer) and the new-chat screen.
use crate::api::{Ask, Msg, Sess, Step};
use crate::app::App;
use crate::md;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Id, pos2, vec2, Align, Color32, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, Ui};

use serde_json::json;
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
        let alone = crate::window::only().is_some(); let one = alone || self.one_pane(ui.ctx()); let in_chat = alone || self.newc || self.sel.is_some() || self.starting();
        let dock = ui::dock_room() > 0.0;   // the list runs on behind the dock, to the edge of the window
        if one && !in_chat { ui.allocate_ui_at_rect(egui::Rect::from_min_max(full.min + vec2(if dock { 12.0 } else { 0.0 }, 12.0), full.max - vec2(12.0, 0.0)), |ui| self.chat_list(ui)); return; }
        let list_w = if one { -12.0 } else { self.list_w(full.width()) };
        let left = egui::Rect::from_min_max(full.min + vec2(12.0, 12.0), pos2(full.min.x + list_w, full.max.y));
        let right = egui::Rect::from_min_max(pos2(left.max.x + 12.0, full.min.y + 12.0), pos2(full.max.x - 12.0, full.max.y - 12.0));
        if !one { ui.allocate_ui_at_rect(left, |ui| self.chat_list(ui)); }
        // a mod can make the divider draggable
        if !one && self.nm_b("chat-list-resizable") == Some(true) {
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
                if self.starting() { self.chat_pane(ui, ""); } else if self.newc || self.sel.is_none() { self.new_chat(ui); } else { let id = self.sel.clone().unwrap(); self.chat_pane(ui, &id); }
            });
        });
    }

    /// You sent the first message of a new chat and it has no number yet: it is shown as the chat it will be.
    pub fn starting(&self) -> bool { self.following && (self.newc || self.sel.is_none()) && self.st.lock().unwrap_or_else(|e| e.into_inner()).run.as_ref().map(|r| r.sid.is_empty()).unwrap_or(false) }

    fn chat_list(&mut self, ui: &mut Ui) {
        let t = self.t;
        if ui::dock_room() == 0.0 { ui.set_max_height(ui.max_rect().height() - 12.0); }
        let (asks, failed): (std::collections::HashSet<String>, std::collections::HashSet<String>) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.asks.iter().map(|a| a.session.clone()).collect(), st.failed.clone()) };
        let mut needs_only = !self.val("needs_only").is_empty();
        ui.horizontal_wrapped(|ui| {
            let mut names = vec!["All chats".to_string(), crate::settings::hostname()]; for m in self.machines() { names.push(s_str(&m, "name")); }
            let cur = if self.chat_filter.is_empty() { "All chats".to_string() } else { self.chat_filter.clone() };
            let items: Vec<(String, bool)> = names.iter().map(|n| (n.clone(), *n == cur)).collect();
            if let Some(i) = ui::chip_menu_ex(ui, &t, Id::new("chatfilter"), &cur, &items, true) { self.chat_filter = if i == 0 { String::new() } else { names[i].clone() }; }
            if ui::chip(ui, &t, &if asks.is_empty() { "Needs you".to_string() } else { format!("Needs you · {}", asks.len()) }, needs_only).on_hover_text("Only the chats that wait for an answer from you").clicked() { needs_only = !needs_only; if needs_only { self.form.insert("needs_only".into(), "1".into()); } else { self.form.remove("needs_only"); } }
            let r = ui::icon_text(ui, &t, "more", "More", false);
            let hide = self.flag("hideTalk", false);
            let by = self.setting("chatGroup").as_str() == Some("project");
            let it = vec![("Refresh the list".to_string(), false), (if hide { "Show Talk chats".to_string() } else { "Hide Talk chats".to_string() }, hide), ("Order by project".to_string(), by)];
            if let Some(i) = ui::popup_menu(ui, &t, Id::new("chatmore"), &r, &it) { if i == 0 { let a = self.api.clone(); std::thread::spawn(move || a.load_sessions()); } else if i == 2 { self.set_setting("chatGroup", json!(if by { "" } else { "project" })); } else { self.set_setting("hideTalk", json!(!hide)); } }
        });
        ui.add_space(8.0);
        let sid = Id::new("chatsearch"); let sstroke = ui::focus_ring(ui, &t, sid, ui.memory(|m| m.has_focus(sid)));
        egui::Frame::none().fill(t.high).rounding(Rounding::same(26.0)).stroke(sstroke).inner_margin(Margin::symmetric(18.0, 12.0)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).id(sid).hint_text("Search chats").frame(false).desired_width(f32::INFINITY));
        });
        ui.add_space(8.0);
        let (sessions, loaded, online) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.sessions.clone(), st.loaded, st.online) };
        if !loaded { ui.add_space(24.0); ui.vertical_centered(|ui| ui::spinner(ui, &t, 22.0)); return; }
        if !online { ui.label(RichText::new("Hearth cannot be reached right now. This is the last list; it tries again by itself.").color(t.error).size(12.5)); }
        let q = self.search.to_lowercase();
        let (filter, host, hide_talk) = (self.chat_filter.clone(), crate::settings::hostname(), self.flag("hideTalk", false));
        let sessions: Vec<Sess> = sessions.into_iter().filter(|x| (filter.is_empty() || (filter == host && (x.machine.is_empty() || x.machine.eq_ignore_ascii_case(&host))) || x.machine.eq_ignore_ascii_case(&filter)) && !(hide_talk && x.talk) && (!needs_only || asks.contains(&x.id))).collect();
        let now = chrono::Utc::now().timestamp_millis() as f64; let day = 86_400_000.0;
        // the same groups as the phone: a running chat keeps its place (it gets a live dot)
        let waiting = asks.clone();
        let mut groups: Vec<(String, Box<dyn Fn(&Sess) -> bool>)> = vec![
            ("Needs you".to_string(), Box::new(move |s| waiting.contains(&s.id))),
            ("Pinned".to_string(), Box::new(|s| s.pinned)),
            ("Today".to_string(), Box::new(move |s| !s.pinned && now - s.mtime < day)), ("Yesterday".to_string(), Box::new(move |s| !s.pinned && now - s.mtime >= day && now - s.mtime < 2.0 * day)),
            ("This week".to_string(), Box::new(move |s| !s.pinned && now - s.mtime >= 2.0 * day && now - s.mtime < 7.0 * day)), ("Older".to_string(), Box::new(move |s| !s.pinned && now - s.mtime >= 7.0 * day))];
        if self.setting("chatGroup").as_str() == Some("project") {   // a group for every project, the one you used last on top
            groups.truncate(2); let mut seen: Vec<String> = vec![]; let place = |s: &Sess| if s.talk || s.cwd.is_empty() { "Talks".to_string() } else { folder_name(s.cwd.split(WT_DIR).next().unwrap_or("")) };
            let mut l: Vec<&Sess> = sessions.iter().collect(); l.sort_by(|a, b| b.mtime.total_cmp(&a.mtime)); for s in l { let p = place(s); if !seen.contains(&p) { seen.push(p); } }
            for p in seen { let q = p.clone(); groups.push((p, Box::new(move |s| !s.pinned && place(s) == q))); }
        }
        ui::scrolled(ui.ctx(), "chats", ScrollArea::vertical().id_source("chatlist").auto_shrink([false, false])).show(ui, |ui| {
            let mut any = false; let mut shown: std::collections::HashSet<String> = Default::default();
            for (name, f) in &groups {
                let items: Vec<&Sess> = sessions.iter().filter(|s| !shown.contains(&s.id) && f(s) && (q.is_empty() || s.title.to_lowercase().contains(&q) || s.label.to_lowercase().contains(&q))).collect();
                if items.is_empty() { continue; } any = true; for s in &items { shown.insert(s.id.clone()); }
                if q.is_empty() && self.nm_b("chat-list-groups") != Some(false) { ui.add_space(8.0); ui.label(ui::label_m(&t, name, 12.5).color(t.on_variant)); ui.add_space(2.0); }
                for s in items { self.chat_row(ui, s, if asks.contains(&s.id) { "Needs you" } else if s.busy { "Working" } else if failed.contains(&s.id) { "Failed" } else { "" }); }
            }
            let hits: Vec<serde_json::Value> = { let sq = self.search.clone(); self.search_hits(sq.trim()) };
            let hits: Vec<&serde_json::Value> = hits.iter().filter(|h| !sessions.iter().any(|s| s.id == h["id"].as_str().unwrap_or("") && s.title.to_lowercase().contains(&q))).take(12).collect();
            if !hits.is_empty() { any = true; ui.add_space(8.0); ui.label(ui::label_m(&t, "In the chats", 12.5).color(t.on_variant)); ui.add_space(2.0);
                for h in hits { let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click()); let (hv, _, _) = ui::state(ui, &resp, false, &format!("hit{}", h["id"]));
                    ui.painter().rect_filled(r, Rounding::same(16.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), hv));
                    let title = h["title"].as_str().filter(|x| !x.is_empty()).unwrap_or("Chat");
                    ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 17.0), egui::Align2::LEFT_CENTER, title, ui::medium(13.0), t.on_surface, r.width() - 28.0);
                    ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 36.0), egui::Align2::LEFT_CENTER, h["snippet"].as_str().unwrap_or(""), egui::FontId::proportional(11.5), t.on_variant, r.width() - 28.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if let Some(i) = h["id"].as_str() { self.open(i); } } } }
            if !any { ui.add_space(24.0); let linked = self.api.hub().0 != self.api.base;
                ui.vertical_centered(|ui| { ui.label(ui::muted(&t, if needs_only { "Nothing waits for you." } else if !q.is_empty() { "No chat matches." } else { "No chats yet. Start one with “New chat”." }, 13.0));
                    if !linked && !needs_only && q.is_empty() { ui.add_space(10.0); ui.label(ui::muted(&t, "Chats stay on the computer they ran on. To see the chats of your other computers or your server here, connect this computer to your server.", 12.0)); ui.add_space(8.0); if ui::button(ui, &t, "Connect to a server", Kind::Tonal, true).clicked() { self.tab = crate::app::Tab::Settings; self.goto_setting("devices"); } ui.add_space(6.0); if ui::button(ui, &t, "Connect your phone", Kind::Text, true).clicked() { self.tab = crate::app::Tab::Settings; self.goto_setting("devices"); } } }); }
            ui::dock_end(ui);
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
    /// Does the server have this switch? (GET /models says so; an old server does not.)
    fn can(&self, flag: &str) -> bool { self.model_catalog().get(flag).and_then(|x| x.as_bool()).unwrap_or(false) }
    pub fn is_talk(&self, id: &str) -> bool { self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().any(|s| s.id == id && s.talk) }
    /// A server with the Ultracode switch: the old "ultracode" effort is Extra high with the switch on.
    fn settle_ultra(&mut self) { if self.effort == "ultracode" && self.can("ultra") { self.effort = "xhigh".into(); self.ultra = true; } }
    /// What goes with a message besides mode, model and effort: only the switches this server knows. Talk chats get neither.
    pub fn how_extra(&self, talk: bool) -> serde_json::Value {
        let mut o = json!({}); if talk { return o; }
        if self.can("ultra") { o["ultra"] = json!(self.ultra); }
        if self.can("delegate") { o["delegate"] = json!(self.delegate); }
        o
    }
    /// The model a choice really means: Claude Code's own list first ("opus" → claude-opus-5-5), else the built-in one.
    fn chosen_model(&self, cat: &serde_json::Value, id: &str) -> String {
        if let Some(c) = arr_of(cat, "cli").into_iter().find(|c| js(c, "value") == id) { let r = js(&c, "resolvedModel"); if !r.is_empty() { return pretty_model(r); } }
        latest_of(cat, id).filter(|_| cat.get("cli").is_none()).unwrap_or_else(|| model_name(cat, id))
    }
    /// The model that really answered this chat, when the server knows it.
    fn answered_by(&self, id: &str) -> String { if id.is_empty() { return String::new(); } let pv = self.d(&format!("prefs_{id}")); let r = s_str(&pv, "realModel"); if r.is_empty() { String::new() } else { pretty_model(&r) } }
    /// The model behind a choice: what really answered when that is known, else an alias is its newest version, Default is what the last answer really used.
    fn real_model(&self, cat: &serde_json::Value, id: &str) -> String {
        let answered = self.answered_by(id); if !answered.is_empty() { return answered; }
        if !self.model.is_empty() { return self.chosen_model(cat, &self.model); }
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let used = st.sessions.iter().find(|s| s.id == id && !s.model.is_empty()).or_else(|| st.sessions.iter().filter(|s| !s.model.is_empty() && !s.talk).max_by(|a, b| (a.cwd == self.new_cwd && id.is_empty()).cmp(&(b.cwd == self.new_cwd && id.is_empty())).then(a.mtime.total_cmp(&b.mtime))));
        used.map(|s| pretty_model(&s.model)).unwrap_or_else(|| "Default model".into())
    }
    /// One button that always says which model and effort answer ("Opus 5.5 · High · Ultracode"). It opens the plain choices (Claude Code's own list when the server has it), the effort, Ultracode, and (folded) every model.
    fn model_picker(&mut self, ui: &mut Ui, sid: &str) -> bool {
        let t = self.t; let cat = self.model_catalog(); self.settle_ultra();
        let talk = !sid.is_empty() && self.is_talk(sid);
        let (has_ultra, has_delegate) = (cat["ultra"].as_bool() == Some(true) && !talk, cat["delegate"].as_bool() == Some(true) && !talk);
        let eff_name = arr_of(&cat, "efforts").iter().find(|e| js(e, "id") == self.effort).map(|e| js(e, "name").to_string()).unwrap_or_else(|| self.effort.clone());
        let real = self.real_model(&cat, sid);
        let label = format!("{real} · {}{}", if self.effort.is_empty() { "Default".to_string() } else { eff_name }, if has_ultra && self.ultra { " · Ultracode" } else { "" });
        let font = ui::medium(13.0);
        let g = ui.painter().layout_no_wrap(label.clone(), font.clone(), t.on_surface);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 44.0, 34.0), Sense::click());
        let (h, p, _) = ui::state(ui, &resp, false, "modelpick");
        let r = rect.shrink(p * 0.8);
        ui.painter().rect(r, Rounding::same(r.height() / 2.0), ui::lerp(t.highest, t.on_surface, h * 0.08), Stroke::NONE);
        ui.painter().text(pos2(r.left() + 16.0, r.center().y), egui::Align2::LEFT_CENTER, &label, font, t.on_surface);
        svg::icon(ui.painter(), "chevd", pos2(r.right() - 16.0, r.center().y), 14.0, t.on_variant);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Model and effort");
        let id = Id::new("modelpick");
        if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
        if self.form.remove("model_open").is_some() { ui.memory_mut(|m| m.open_popup(id)); }
        let (mut model, mut effort, mut ultra, mut delegate, mut changed) = (self.model.clone(), self.effort.clone(), self.ultra, self.delegate, false);
        let cli = arr_of(&cat, "cli");
        // it opens where there is room, and is never taller than that
        let sr = ui.ctx().screen_rect(); let (up, down) = (resp.rect.top() - sr.top(), sr.bottom() - resp.rect.bottom());
        let (side, room) = if up >= 500.0 || up >= down { (egui::AboveOrBelow::Above, up) } else { (egui::AboveOrBelow::Below, down) };
        egui::popup_above_or_below_widget(ui, id, &resp, side, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_width(446.0f32.min(sr.width() - 40.0));
            ScrollArea::vertical().id_salt("modelpick_list").max_height((room - 28.0).clamp(160.0, 620.0)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if !cli.is_empty() {   // exactly Claude Code's own choices
                    let mut had_default = false;
                    for c in &cli { let v = js(c, "value"); let v = if v == "default" { "" } else { v }; had_default |= v.is_empty();
                        let name = js(c, "displayName"); let name = if name.is_empty() { v } else { name }; let rm = js(c, "resolvedModel");
                        if pick_row(ui, &t, name, &if rm.is_empty() { String::new() } else { pretty_model(rm) }, js(c, "description"), model == v) { model = v.to_string(); changed = true; } }
                    if !had_default && pick_row(ui, &t, "Default", "", "Claude Code chooses the model.", model.is_empty()) { model.clear(); changed = true; }
                } else {
                    for (word, alias, fam, note) in [("Fast", "haiku", "haiku", "Quick answers. Uses the least of your limit."), ("Balanced", "sonnet", "sonnet", "Right for most work."), ("Smartest", "opus", "opus", "For hard problems. Uses the most of your limit.")] {
                        let newest = latest_of(&cat, fam).unwrap_or_else(|| ui_cap(fam));
                        if pick_row(ui, &t, word, &newest, note, model == alias) { model = alias.to_string(); changed = true; }
                    }
                    let now = if model.is_empty() { format!("Claude Code chooses. Last answer: {real}.") } else { "Claude Code chooses the model.".to_string() };
                    if pick_row(ui, &t, "Default", "", &now, model.is_empty()) { model.clear(); changed = true; }
                }
                // honest: what answered is not what was asked for
                let answered = self.answered_by(sid); if !answered.is_empty() && !model.is_empty() && !changed { let asked = self.chosen_model(&cat, &model); if asked != answered { ui.label(RichText::new(format!("You asked for {asked}; {answered} answered. Hearth sets it right on the next message.")).size(12.5).color(t.error)); } }
                ui.add_space(6.0);
                ui.label(ui::label_m(&t, "Effort", 13.0));
                // the levels this model has (Claude Code says so), and never Ultracode as a level when it is its own switch
                let can_eff: Vec<String> = cli.iter().find(|c| { let v = js(c, "value"); (if v == "default" { "" } else { v }) == model }).map(|c| arr_of(c, "efforts").iter().filter_map(|e| e.as_str().map(String::from)).collect()).unwrap_or_default();
                let efforts: Vec<serde_json::Value> = arr_of(&cat, "efforts").into_iter().filter(|e| { let i = js(e, "id"); !(has_ultra && i == "ultracode") && (i.is_empty() || can_eff.is_empty() || can_eff.iter().any(|x| x == i) || effort == i) }).collect();
                ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(6.0, 6.0); for e in &efforts { if ui::chip(ui, &t, js(e, "name"), effort == js(e, "id")).clicked() { effort = js(e, "id").to_string(); changed = true; } } });
                let note = efforts.iter().find(|e| js(e, "id") == effort).map(|e| js(e, "note").to_string()).unwrap_or_default();
                ui.label(ui::muted(&t, if note.is_empty() && effort.is_empty() { "How long Claude thinks. Default is what Claude Code uses." } else if note.is_empty() { "How long Claude thinks before it answers." } else { &note }, 12.5));
                if has_ultra { ui.add_space(6.0);
                    let mut flip = false;
                    ui::row2(ui, 64.0, |ui| { ui.label(RichText::new("Ultracode").font(ui::medium(14.0)).color(t.on_surface)); ui.label(ui::muted(&t, "Claude plans big work and runs it as a workflow of many agents. Uses much more of your limit. Only for this chat.", 12.5)); },
                        |ui| { if ui::toggle(ui, &t, ultra) { flip = true; } });
                    if flip { ultra = !ultra; changed = true; } }
                if has_delegate { ui.add_space(6.0); ui.label(ui::label_m(&t, "Other options", 13.0));
                    let mut flip = false;
                    ui::row2(ui, 64.0, |ui| { ui.label(RichText::new("Agents do the work").font(ui::medium(14.0)).color(t.on_surface)); ui.label(ui::muted(&t, "Claude leads and hands the work to agents in the background, so it stays free for what you say next.", 12.5)); },
                        |ui| { if ui::toggle(ui, &t, delegate) { flip = true; } });
                    if flip { delegate = !delegate; changed = true; } }
                ui.add_space(4.0); ui.separator();
                // the exact list, folded
                let open = self.form.contains_key("model_all"); let exact = !model.is_empty() && !["haiku", "sonnet", "opus"].contains(&model.as_str()) && !cli.iter().any(|c| js(c, "value") == model);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, "allm");
                ui.painter().rect_filled(r, Rounding::same(12.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.08), h));
                ui.painter().text(pos2(r.left() + 14.0, r.center().y), egui::Align2::LEFT_CENTER, if exact && !open { format!("All models · {} chosen", model_name(&cat, &model)) } else { "All models".to_string() }, ui::medium(13.5), t.on_surface);
                svg::icon_ex(ui.painter(), "chevd", pos2(r.right() - 18.0, r.center().y), 14.0, t.on_variant, if open { std::f32::consts::PI } else { 0.0 });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if open { self.form.remove("model_all"); } else { self.form.insert("model_all".into(), "1".into()); } }
                if open {
                    if cat.get("_old").is_some() { ui.label(ui::muted(&t, "Update Hearth on this computer to pick exact and older models.", 12.5)); }
                    else {
                        let mut groups: Vec<(String, String, Vec<serde_json::Value>)> = arr_of(&cat, "families").iter().map(|f| { let mut l = arr_of(f, "models"); if js(f, "family") == "fable" && cli.is_empty() { l.insert(0, json!({"id": "fable", "name": "Fable (latest)"})); } (js(f, "name").to_string(), js(f, "note").to_string(), l) }).collect();
                        let extra = arr_of(&cat, "extra"); if !extra.is_empty() { groups.push(("Used before".into(), String::new(), extra)); }
                        for (name, note, list) in groups {
                            ui.add_space(6.0);
                            ui.label(ui::label_m(&t, &name, 13.0)); if !note.is_empty() { ui.label(ui::muted(&t, &note, 12.0)); }
                            let items: Vec<(String, bool)> = list.iter().map(|m| (if js(m, "note").is_empty() { js(m, "name").to_string() } else { format!("{}   ({})", js(m, "name"), js(m, "note")) }, js(m, "id") == model)).collect();
                            if let Some(i) = ui::menu_rows(ui, &t, &items, 300.0) { model = js(&list[i], "id").to_string(); changed = true; }
                        }
                    }
                }
            });
        });
        if changed { self.model = model; self.effort = effort; self.ultra = ultra; self.delegate = delegate; }
        changed
    }

    fn chat_row(&mut self, ui: &mut Ui, s: &Sess, state: &str) {
        let t = self.t; let on = self.sel.as_deref() == Some(&s.id) && !self.newc;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0 * (0.7 + 0.3 * self.dens())), Sense::click());
        let pin_id = Id::new(("pinbtn", &s.id)); let over = resp.contains_pointer();
        let (h, a) = (ui.ctx().animate_bool_with_time(resp.id.with("over"), over, 0.1), ui.ctx().animate_bool_with_time(Id::new(("rowon", &s.id)), on, if t.motion { 0.16 } else { 0.0 }));
        let rr = r;
        ui.painter().rect_filled(rr, Rounding::same(16.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h), t.secondary_container, a));
        let c = ui::lerp(t.on_surface, t.on_secondary_container, a);
        ui::ripple(ui, &resp, rr, c.gamma_multiply(0.16), &t);
        let title = if s.title.is_empty() { "New chat".to_string() } else { s.title.clone() };
        let mut x = rr.left() + 14.0;
        if a > 0.01 { ui.painter().rect_filled(egui::Rect::from_center_size(pos2(rr.left() + 3.5, rr.center().y), vec2(3.0, 22.0 * a)), Rounding::same(1.5), t.primary); }
        if s.pinned { crate::svg::icon(ui.painter(), "pin", pos2(x + 6.0, rr.top() + 18.0), 12.0, t.on_variant); x += 16.0; }
        // a pin button on hover, at the right end of the title line
        let pin_r = egui::Rect::from_center_size(pos2(rr.right() - 20.0, rr.top() + 18.0), vec2(24.0, 24.0));
        let pin_hit = ui.interact(pin_r, pin_id, Sense::click());
        let show_pin = over || pin_hit.hovered();
        let w = rr.right() - 12.0 - x - 26.0;   // the room of the pin is always kept, so a title does not change when the pointer passes
        ui::fit_text(ui.painter(), pos2(x, rr.top() + 18.0), egui::Align2::LEFT_CENTER, &title, ui::medium(13.5), c, w);
        // how it stands, in a word, then the project and the age
        let mut sx = x;
        if !state.is_empty() { let bg = ui::lerp(t.surface, t.secondary_container, a); let col = crate::theme::readable(if state == "Failed" { t.error } else if state == "Working" { t.ok } else { t.primary }, bg, t.on_surface, 4.5);
            ui.painter().circle_filled(pos2(sx + 3.0, rr.top() + 36.0), 3.5, col); sx += 11.0;
            sx = ui.painter().text(pos2(sx, rr.top() + 36.0), egui::Align2::LEFT_CENTER, state, ui::medium(12.0), col).right(); }
        let sub = format!("{}{}{}{}", if state.is_empty() { "" } else { " · " }, if s.label.is_empty() { String::new() } else { format!("[{}] ", s.label) }, if s.talk || s.cwd.is_empty() { String::new() } else { format!("{} · ", folder_name(&s.cwd)) }, ui::ago_long(s.mtime));
        ui::fit_text(ui.painter(), pos2(sx, rr.top() + 36.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(12.0), ui::lerp(t.on_variant, t.on_secondary_container, a * 0.8), w - (sx - x));
        if show_pin {
            if pin_hit.hovered() { ui.painter().rect_filled(pin_r, Rounding::same(8.0), t.on_surface.gamma_multiply(0.08)); }
            crate::svg::icon(ui.painter(), if s.pinned { "pin_off" } else { "pin" }, pin_r.center(), 14.0, if s.pinned { t.primary } else { t.on_variant });
        }
        if pin_hit.on_hover_text(if s.pinned { "Unpin" } else { "Pin to top" }).clicked() { self.api.pin(s.id.clone(), !s.pinned); }
        if over { self.api.prefetch(vec![s.id.clone()]); }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() { self.open(&s.id); }
        // right-click: pin, rename, copy
        let mut act: Option<usize> = None;
        resp.context_menu(|ui| {
            let items = vec![(if s.pinned { "pin_off|Unpin this chat".to_string() } else { "pin|Pin this chat".to_string() }, false), ("pencil|Rename or label…".to_string(), false), ("copy|Copy the conversation".to_string(), false), ("external_link|Open in its own window".to_string(), false), ("trash|Delete".to_string(), false)];
            ui.set_max_width(230.0); act = ui::menu_rows(ui, &t, &items, 220.0); if act.is_some() { ui.close_menu(); }
        });
        match act { Some(0) => self.api.pin(s.id.clone(), !s.pinned), Some(1) => { self.rename_id = Some(s.id.clone()); self.form.insert("rename".into(), s.title.clone()); }
            Some(2) => { let a = self.api.clone(); let id = s.id.clone(); let ctx = ui.ctx().clone(); std::thread::spawn(move || { a.load_msgs(&id); let txt: String = a.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(&id).map(|m| m.iter().filter(|x| x.role == "user" || x.role == "assistant").map(|x| format!("{}: {}", if x.role == "user" { "You" } else { "Claude" }, x.text)).collect::<Vec<_>>().join("\n\n")).unwrap_or_default(); ctx.copy_text(txt); a.toast("Conversation copied."); }); }
            Some(3) => self.open_window(&s.id), Some(4) => self.delete_chat(&s.id),
            _ => {} }
    }

    fn chat_pane(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t; let fresh = id.is_empty();
        let sess = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.sessions.iter().find(|s| s.id == id && !fresh).cloned().unwrap_or_else(|| Sess { cwd: self.new_cwd.clone(), talk: self.new_talk, ..Default::default() }) };
        // a chat that has just begun has no name yet: your first words stand in for it
        let (title, pinned) = (if sess.title.is_empty() { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.msgs.get(id).and_then(|m| m.iter().find(|x| x.role == "user").map(|x| x.text.clone())).or_else(|| st.run.as_ref().filter(|r| r.sid == id).map(|r| r.sent.clone())).map(|x| trunc(x.lines().next().unwrap_or(""), 80)).unwrap_or_default() } else { sess.title.clone() }, sess.pinned);
        let busy = sess.busy || self.is_busy(id);
        // prefs of this chat live on the server: mode, model and effort follow the chat
        if !fresh && !self.prefs_for.contains(id) { let pk = format!("prefs_{id}");
            let pv = self.d(&pk);
            if pv.is_null() { if !self.form.contains_key(&pk) { self.form.insert(pk.clone(), "1".into()); let (a, g) = (self.api.clone(), format!("/sessions/{id}/prefs")); std::thread::spawn(move || a.hfetch(&pk, &g, true)); } }
            else { if pv["_error"].is_null() { self.mode = { let m = s_str(&pv, "mode"); if m.is_empty() { "auto".into() } else { m } }; self.model = s_str(&pv, "model"); self.effort = s_str(&pv, "effort"); self.ultra = pv["ultra"].as_bool().unwrap_or(false); self.delegate = pv["delegate"].as_bool().unwrap_or(false); self.settle_ultra(); } self.prefs_for.insert(id.to_string()); } }
        let waiting = self.waits(id);
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::hover());
        let sub = { let mut parts: Vec<String> = vec![]; parts.push(if sess.talk { "Talks".to_string() } else { folder_name(&sess.cwd) }); if !sess.model.is_empty() { parts.push(pretty_model(&sess.model)); }
            parts.push(if sess.machine.is_empty() { crate::settings::hostname() } else { sess.machine.clone() }); if !busy && !waiting && sess.ctx_max > 0.0 && sess.ctx / sess.ctx_max >= 0.5 { parts.push(format!("{:.0}% full", (sess.ctx / sess.ctx_max * 100.0).min(100.0))); }   // Claude Code makes a full chat smaller by itself; you may want to do it first, under Details
            if waiting { parts.push("waiting for your OK".into()); } else if busy { let known = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).cloned(); let e = known.and_then(|m| self.eta(id, &m));   /* the lock is let go before eta takes it again */ parts.push(match e { Some((_, Some(l))) => format!("working now · {l}"), Some((el, None)) => format!("working for {el}"), None => "working now".into() }); } parts.retain(|x| !x.is_empty()); parts.join(" · ") };
        let tx = if self.one_pane(ui.ctx()) && crate::window::only().is_none() { let br = egui::Rect::from_min_size(pos2(hr.left() + 8.0, hr.top() + 14.0), vec2(40.0, 40.0)); ui.allocate_ui_at_rect(br, |ui| if ui::icon_button(ui, &t, "back", "All chats", Kind::Text, true).clicked() { self.sel = None; self.newc = false; }); 54.0 } else { 22.0 };
        ui::fit_text(ui.painter(), pos2(hr.left() + tx, hr.top() + 26.0), egui::Align2::LEFT_CENTER, &if title.is_empty() { "Chat".to_string() } else { title.clone() }, ui::medium(18.0), t.on_surface, hr.width() - 208.0 - tx);
        ui::fit_text(ui.painter(), pos2(hr.left() + tx, hr.top() + 50.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(13.0), t.on_variant, hr.width() - 208.0 - tx);
        let ir = egui::Rect::from_min_size(pos2(hr.right() - 212.0, hr.top() + 14.0), vec2(204.0, 40.0));
        if !fresh { ui.allocate_ui_at_rect(ir, |ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::icon_text(ui, &t, "panel_right", "Details", self.panel).on_hover_text("The plan, what changed, tools and cost").clicked() { self.panel = !self.panel; }
            let more = ui::icon_text(ui, &t, "more", "More", false);
            if self.form.remove("chatmenu_open").is_some() { ui.memory_mut(|m| m.open_popup(Id::new("chatmenu"))); }
            let mut it = vec![(if pinned { "pin_off|Unpin this chat".to_string() } else { "pin|Pin this chat".to_string() }, false), ("pencil|Rename or label…".to_string(), false), ("copy|Copy the conversation".to_string(), false), ("file|Save as Markdown".to_string(), false)]; let alone = crate::window::only().is_some(); if !alone { it.push(("external_link|Open in its own window".to_string(), false)); } it.push(("trash|Delete".to_string(), false)); if busy { it.push(("stop|Stop Claude".to_string(), false)); }
            if let Some(i) = ui::popup_menu(ui, &t, Id::new("chatmenu"), &more, &it) { match if alone && i >= 4 { i + 1 } else { i } {
                0 => self.api.pin(id.to_string(), !pinned),
                1 => { self.rename_id = Some(id.to_string()); self.form.insert("rename".into(), title.clone()); }
                2 => { let txt: String = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).map(|m| m.iter().filter(|x| x.role == "user" || x.role == "assistant").map(|x| format!("{}: {}", if x.role == "user" { "You" } else { "Claude" }, x.text)).collect::<Vec<_>>().join("\n\n")).unwrap_or_default(); ui.ctx().copy_text(txt); self.api.toast("Conversation copied."); }
                3 => self.export_chat_md(id, ui.ctx()),
                4 => self.open_window(id),
                5 => self.delete_chat(id),
                _ => self.api.stop(id.to_string()) } }
        })); }
        ui.painter().line_segment([pos2(hr.left(), hr.bottom()), pos2(hr.right(), hr.bottom())], egui::Stroke::new(1.0, t.outline_variant));
        { let miss = hr.bottom() + 2.0 - ui.cursor().top(); if miss > 0.0 { ui.add_space(miss); } }   // the buttons end above the line: the messages start under it, not behind it
        if self.form.contains_key("find") && !fresh { self.find_bar(ui); }
        let bottom = self.composer_h.clamp(100.0, 420.0) + 14.0;
        let total_h = ui.available_height();
        let ah = ui.ctx().data(|d| d.get_temp::<f32>(Id::new(("asks_h", id)))).unwrap_or(0.0);   // a question takes its room from the messages, so the message box stays in view
        let h = total_h - bottom - ah;
        if self.panel && ui.available_width() < 720.0 {   // no room for both: the details take the place of the messages
            let full = ui.available_rect_before_wrap(); ui.allocate_ui_at_rect(full.shrink2(vec2(12.0, 8.0)), |ui| self.side_panel(ui, id, &sess));
        } else if self.panel {
            let pw = 300.0f32.min(ui.available_width() * 0.4);
            let full = ui.available_rect_before_wrap();
            let left = egui::Rect::from_min_max(full.min, pos2(full.right() - pw - 8.0, full.bottom()));
            let right = egui::Rect::from_min_max(pos2(full.right() - pw, full.top()), full.max);
            ui.allocate_ui_at_rect(left, |ui| { self.messages(ui, id, h); self.asks_dock(ui, id); self.composer(ui, id, busy); });
            ui.allocate_ui_at_rect(right.shrink2(vec2(8.0, 8.0)), |ui| self.side_panel(ui, id, &sess));
        } else { self.messages(ui, id, h); self.asks_dock(ui, id); self.composer(ui, id, busy); }
    }

    /// Deletes a chat; it stays in the bin of the server, so for some seconds a press brings it back.
    fn delete_chat(&mut self, id: &str) {
        if self.sel.as_deref() == Some(id) { self.start_new_chat(); } self.api.trash(id.to_string(), false);
    }
    fn more_msgs(&self, id: &str, n: usize) { self.api.tails.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), n); let (a, i) = (self.api.clone(), id.to_string()); std::thread::spawn(move || a.load_msgs(&i)); }
    /// Ctrl+F: finds words in this chat.
    fn find_bar(&mut self, ui: &mut Ui) {
        if let Some(id) = self.sel.clone() { let all = self.api.tails.lock().unwrap_or_else(|e| e.into_inner()).get(&id).copied().unwrap_or(120); let have = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(&id).map(|m| m.len()).unwrap_or(0); if have >= all && all < 5000 { self.more_msgs(&id, 5000); } }   // also in what is not loaded yet
        let t = self.t; let n = self.val("find_n").parse::<usize>().unwrap_or(0); let at = self.val("find_at").parse::<usize>().unwrap_or(0); let mut step = 0i64; let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
        ui.add_space(6.0); ui.horizontal(|ui| { ui.add_space(16.0);
            let id = Id::new("find_in"); let mut v = self.val("find"); let st = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id)));
            let te = egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).stroke(st).inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| { ui.set_width((ui.available_width() - 330.0).clamp(120.0, 360.0)); ui.add(egui::TextEdit::singleline(&mut v).id(id).hint_text("Find in this chat").frame(false).desired_width(f32::INFINITY)) }).inner;
            if te.changed() { self.form.insert("find_at".into(), "0".into()); self.form.insert("find_go".into(), "1".into()); self.form.insert("find".into(), v.clone()); }
            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { step = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 }; te.request_focus(); }
            if !v.trim().is_empty() { let (r, _) = ui.allocate_exact_size(vec2(76.0, 36.0), Sense::hover()); ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if n == 0 { "Not here".to_string() } else { format!("{} of {n}", at % n + 1) }, egui::FontId::proportional(13.0), t.on_variant); }
            if ui::icon_text(ui, &t, "chevu", "Previous", false).clicked() { step = -1; } if ui::icon_text(ui, &t, "chevd", "Next", false).clicked() { step = 1; }
            if ui::icon_button(ui, &t, "x", "Close (Esc)", Kind::Text, true).clicked() { close = true; }
        });
        if step != 0 && n > 0 { self.form.insert("find_at".into(), ((at as i64 % n as i64 + step + n as i64) % n as i64).to_string()); self.form.insert("find_go".into(), "1".into()); }
        if close { self.form.remove("find"); }
    }

    /// The plan of the chat and what it costs.
    /// A small window to give a chat a new name.
    pub fn rename_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.rename_id.clone() else { return };
        let t = self.t; let mut close = false;
        let sr = ctx.screen_rect();
        egui::Area::new(Id::new("rename_scrim")).order(egui::Order::Foreground).fixed_pos(sr.min).show(ctx, |ui| { let (r, resp) = ui.allocate_exact_size(sr.size(), Sense::click()); ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(110)); if resp.clicked() { close = true; } });
        let age = if t.motion { ui::age(ctx, Id::new("rename")) } else { 9.0 }; if age < 0.6 { ctx.request_repaint(); }
        egui::Area::new(Id::new("rename_box")).order(egui::Order::Tooltip).pivot(egui::Align2::CENTER_CENTER).fixed_pos(sr.center() - vec2(0.0, 40.0)).show(ctx, |ui| {
            ui.set_opacity(ui::ease(age));
            egui::Frame::none().fill(t.container).rounding(Rounding::same(28.0)).inner_margin(Margin::same(22.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: Color32::from_black_alpha(110) }).show(ui, |ui| {
                ui.set_width(380.0);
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
        if close { self.rename_id = None; self.form.remove("rename"); self.form.remove("rename_label"); }
    }

    /// What Claude did, one plain sentence per step; press a step for the command itself.
    fn activity(&mut self, ui: &mut Ui, pad: f32, w: f32, tools: &[&Msg], key: &str) {
        let t = self.t;
        let steps: Vec<(&'static str, String, &Msg)> = tools.iter().map(|m| (step_icon(&m.name), format!("{}{}", explain(&m.name, &m.detail, &m.desc), if m.change.is_empty() { String::new() } else { format!("  {}", crate::code::counts(&m.change)) }), *m)).collect();
        if steps.is_empty() { return; }
        if self.form.contains_key("steps_open") { self.open_tools.insert(format!("{key}:0")); }
        let open = self.open_tools.contains(key); let skip = if open || steps.len() <= 6 { 0 } else { steps.len() - 5 };
        ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing.y = 1.0;
            if steps.len() > 6 { let label = if open { "Hide the earlier steps".to_string() } else { format!("Show {} earlier steps", steps.len() - 5) };
                if ui::button(ui, &t, &label, Kind::Text, true).clicked() { if open { self.open_tools.remove(key); } else { self.open_tools.insert(key.to_string()); } } }
            for (k, (ic, text, m)) in steps.iter().enumerate().skip(skip) {
                // press a step to see the exact command and what came back
                let sk = format!("{key}:{k}"); let more = if m.change.is_empty() || m.error { !m.detail.is_empty() || !m.result.is_empty() } else { m.change.lines().count() > 6 }; let on = more && self.open_tools.contains(&sk);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), if more { Sense::click() } else { Sense::hover() });
                if more && resp.hovered() { ui.painter().rect_filled(r, Rounding::same(8.0), t.on_surface.gamma_multiply(0.06)); }
                svg::icon(ui.painter(), ic, pos2(r.left() + 11.0, r.center().y), 15.0, if m.error { t.error } else { t.on_variant });
                let g = ui.painter().layout_no_wrap(text.clone(), egui::FontId::proportional(13.0), t.on_variant); let tw = g.size().x.min(r.width() - 50.0);
                ui::fit_text(ui.painter(), pos2(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), t.on_variant, r.width() - 50.0);
                if more { svg::icon_ex(ui.painter(), "chevd", pos2(r.left() + 26.0 + tw + 14.0, r.center().y), 12.0, t.on_variant, if on { std::f32::consts::PI } else { 0.0 }); }
                if more && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if on { self.open_tools.remove(&sk); self.form.remove("steps_open"); } else { self.open_tools.insert(sk); } }
                if !m.change.is_empty() { let max = if on { usize::MAX } else { 6 }; let l: Vec<&str> = m.change.lines().collect();   // what it changed, right here
                    egui::Frame::none().fill(crate::code::BACK).rounding(Rounding::same(14.0)).inner_margin(Margin::symmetric(0.0, 8.0)).outer_margin(Margin { left: 26.0, right: 0.0, top: 2.0, bottom: 6.0 }).show(ui, |ui| { ui.set_width(ui.available_width()); ui.spacing_mut().item_spacing.y = 0.0;
                        for x in l.iter().take(max) { use crate::code as c; let (sign, ink, back) = if x.starts_with('+') { ("+ ", c::PLUS, c::PLUS.gamma_multiply(0.16)) } else if x.starts_with('-') { ("− ", c::MINUS, c::MINUS.gamma_multiply(0.16)) } else { ("  ", c::INK, Color32::TRANSPARENT) };
                            egui::Frame::none().fill(back).inner_margin(Margin::symmetric(14.0, 1.5)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.add(egui::Label::new(RichText::new(format!("{sign}{}", x.chars().skip(1).collect::<String>())).monospace().size(12.5).color(ink)).wrap()); }); }
                        if l.len() > max { ui.horizontal(|ui| { ui.add_space(14.0); ui.label(RichText::new(format!("{} more lines, press the step to see them", l.len() - max)).size(12.0).color(crate::code::NOTE)); }); } }); }
                if on && (m.change.is_empty() || m.error) { egui::Frame::none().fill(t.lowest).rounding(Rounding::same(10.0)).stroke(Stroke::new(1.0, t.outline_variant)).inner_margin(Margin::same(10.0)).outer_margin(Margin { left: 26.0, right: 0.0, top: 2.0, bottom: 6.0 }).show(ui, |ui| { ui.set_width(ui.available_width());
                    if !m.detail.is_empty() { ui.add(egui::Label::new(RichText::new(m.detail.chars().take(2000).collect::<String>()).monospace().size(12.0).color(t.on_surface)).wrap()); }
                    if !m.result.is_empty() { ui.add_space(6.0); ui.add(egui::Label::new(RichText::new(m.result.chars().take(1200).collect::<String>()).monospace().size(11.5).color(t.on_variant)).wrap()); } }); }
            }
        }); });
        ui.add_space(6.0);
    }

    /// How long Claude has been working on this chat and how long it will probably take: from the plan (steps done) or from how long the earlier answers took.
    pub fn eta(&self, id: &str, msgs: &[Msg]) -> Option<(String, Option<String>)> {
        let start = msgs.iter().rev().find(|m| m.role == "user" && !m.during && m.ts > 0.0).map(|m| m.ts)?;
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
        ScrollArea::vertical().id_salt("sidepanel").auto_shrink([false, false]).show(ui, |ui| {
        if sess.cwd.contains(WT_DIR) { self.branch_card(ui, id, sess); ui.add_space(10.0); }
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
            for (k, v) in [("Folder", folder_name(&sess.cwd)), ("Model", pretty_model(&sess.model)), ("In mind now", if sess.ctx > 0.0 { format!("{} of about {}", ui::short(sess.ctx), ui::short(sess.ctx_max)) } else { String::new() }), ("Tokens", ui::short(sess.tokens)), ("Cost", format!("${:.2}", sess.cost)), ("Last used", ui::ago_long(sess.mtime))] { if v.is_empty() { continue; }
                ui::row2(ui, 120.0, |ui| { ui.label(ui::muted(&t, k, 12.5)); }, |ui| { ui.label(RichText::new(&v).size(12.5).color(t.on_surface)); }); ui.add_space(2.0); }
            if sess.ctx > 20_000.0 && !sess.busy { ui.add_space(4.0); if ui::button(ui, &t, "Make the chat smaller", Kind::Tonal, true).on_hover_text("Claude sums up the older part of the chat. Every next message then uses less of your limit.").clicked() { self.api.send(id.to_string(), "/compact".into(), String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), self.how_extra(sess.talk), "code", false, None, String::new(), String::new()); } ui.add_space(4.0); }
            if sess.cost > 0.0 { ui.label(ui::muted(&t, "Included in your plan. The cost is what the API would ask for it.", 12.0)); }
        });
        });
    }

    /// A chat on its own branch: what is on it, merge it back, or remove it.
    fn branch_card(&mut self, ui: &mut Ui, id: &str, sess: &Sess) {
        let t = self.t; let key = format!("wt_{id}"); let d = self.d(&key);
        let last = self.val(&format!("{key}_at")).parse::<f32>().unwrap_or(-99.0); let now = self.app_t0.elapsed().as_secs_f32();
        if now - last > 10.0 { self.form.insert(format!("{key}_at"), now.to_string()); let (a, i, k, c) = (self.api.clone(), id.to_string(), key.clone(), sess.cwd.clone()); std::thread::spawn(move || { let r = a.scall(&i, "GET", &format!("/worktrees?cwd={}", crate::api::q(&c)), None); a.put(&k, r.unwrap_or_else(|e| json!({"_error": e}))); }); }
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Separate branch", 13.5).color(t.on_variant)); ui.add_space(6.0);
            if d.is_null() { ui.label(ui::muted(&t, "Looking…", 12.5)); return; }
            if let Some(e) = d["_error"].as_str() { ui.label(RichText::new(e).size(12.5).color(t.error)); return; }
            let Some(w) = arr_of(&d, "worktrees").into_iter().find(|w| js(w, "path") == sess.cwd || sess.cwd.starts_with(&format!("{}/", js(w, "path")))) else { ui.label(ui::muted(&t, "This branch folder has been removed. Start a new chat to go on.", 12.5)); return; };
            let (branch, base, ahead, dirty) = (js(&w, "branch").to_string(), js(&w, "base").to_string(), w["ahead"].as_i64().unwrap_or(0), w["dirty"].as_bool().unwrap_or(false));
            ui.add(egui::Label::new(RichText::new(&branch).monospace().size(12.5).color(t.on_surface)).wrap());
            ui.label(ui::muted(&t, &format!("{} to merge into {base}{}", if ahead == 1 { "1 commit".to_string() } else { format!("{ahead} commits") }, if dirty { ", and changes that are not committed yet" } else { "" }), 12.5)); ui.add_space(6.0);
            let go = |me: &App, path: &'static str, body: serde_json::Value, done: String| { let (a, i, k, c) = (me.api.clone(), id.to_string(), key.clone(), js(&d, "root").to_string()); std::thread::spawn(move || { let mut b = body; b["cwd"] = json!(c); match a.scall(&i, "POST", path, Some(b)) { Ok(_) => a.toast(done), Err(e) => a.toast(e) } let r = a.scall(&i, "GET", &format!("/worktrees?cwd={}", crate::api::q(&c)), None); if let Ok(v) = r { a.put(&k, v); } }); };
            let ask = format!("{key}_ask");
            match self.val(&ask).as_str() {
                "merge" => { ui.label(RichText::new(format!("Merge {branch} into {base}? The branch stays until you remove it.")).size(13.0).color(t.on_surface)); ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| { if ui::button(ui, &t, "Merge", Kind::Filled, true).clicked() { go(self, "/worktrees/merge", json!({"path": js(&w, "path")}), format!("Merged into {base}.")); self.form.remove(&ask); } if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&ask); } }); }
                "remove" => { ui.label(RichText::new(if dirty { "Remove the folder and its branch? The changes that are not committed are lost for good." } else if ahead > 0 { "Remove the folder and its branch? The commits that are not merged are lost for good." } else { "Remove the folder and its branch? Nothing in it is unmerged." }).size(13.0).color(t.on_surface)); ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| { if ui::button(ui, &t, "Remove", Kind::Danger, true).clicked() { go(self, "/worktrees/remove", json!({"path": js(&w, "path"), "deleteBranch": true, "force": dirty}), "Branch removed.".into()); self.form.remove(&ask); } if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&ask); } }); }
                _ => { ui.horizontal_wrapped(|ui| { if ui::button(ui, &t, &format!("Merge into {base}"), Kind::Outlined, ahead > 0 && !dirty && !sess.busy).clicked() { self.form.insert(ask.clone(), "merge".into()); } if ui::button(ui, &t, "Remove", Kind::DangerText, !sess.busy).clicked() { self.form.insert(ask.clone(), "remove".into()); } });
                    if dirty { ui.label(ui::muted(&t, "Ask Claude to commit first, then merge.", 12.5)); } }
            }
        });
    }

    /// Does this chat wait for an answer from you?
    fn waits(&self, id: &str) -> bool { self.st.lock().unwrap_or_else(|e| e.into_inner()).asks.iter().any(|a| a.session == id) }
    fn messages(&mut self, ui: &mut Ui, id: &str, h: f32) {
        let t = self.t; let waiting = self.waits(id);
        let (msgs, run, steps) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.msgs.get(id).cloned().unwrap_or_default(), st.run.clone().filter(|r| r.sid == id && !r.done), st.plans.get(id).cloned().unwrap_or_default()) };
        let loaded = id.is_empty() || self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.contains_key(id);
        let sent_at = run.as_ref().map(|r| r.at).unwrap_or(0.0); let msgs = match &run { Some(r) => with_run(msgs, r), None => msgs };
        let avail = ui.available_width(); let cw = self.chat_col_w(); let w = (avail - 32.0).min(cw); let pad = (avail - w) / 2.0;
        let (col_left, col_top) = (ui.max_rect().left() + pad, ui.cursor().top());
        // on the way to a found word or another message of yours it must not hold on to the end
        let now = ui.input(|i| i.time); if self.form.contains_key("find_go") || ui.input(|i| i.modifiers.alt && (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowDown))) { ui.ctx().data_mut(|d| d.insert_temp(Id::new("loose"), now + 0.7)); }
        let loose = ui.ctx().data(|d| d.get_temp::<f64>(Id::new("loose"))).unwrap_or(0.0) > now;
        let out = ScrollArea::vertical().id_source(("msgs", id)).max_height(h.max(120.0)).auto_shrink([false, false]).stick_to_bottom(!loose).show(ui, |ui| {
            ui.add_space(12.0);
            // a long chat comes in from its end; the rest is one press away
            { let tail = self.api.tails.lock().unwrap_or_else(|e| e.into_inner()).get(id).copied().unwrap_or(120); if loaded && msgs.len() >= tail && run.is_none() { ui.vertical_centered(|ui| if ui::button(ui, &t, "Show earlier messages", Kind::Tonal, true).clicked() { self.form.insert("earlier".into(), "1".into()); self.more_msgs(id, tail * 4); }); ui.add_space(12.0); } }
            let jump = ui.input(|i| if i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp) { -1 } else if i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown) { 1 } else { 0 }); let mut mine: Vec<egui::Rect> = vec![];
            let find = self.val("find").trim().to_lowercase(); let hits: Vec<usize> = if find.is_empty() { vec![] } else { msgs.iter().enumerate().filter(|(_, m)| (m.role == "user" || m.role == "assistant") && m.text.to_lowercase().contains(&find)).map(|(i, _)| i).collect() };
            let at = if hits.is_empty() { None } else { Some(hits[self.val("find_at").parse::<usize>().unwrap_or(0) % hits.len()]) }; let go = self.form.remove("find_go").is_some(); self.form.insert("find_n".into(), hits.len().to_string());
            let mut group: Vec<&Msg> = vec![]; let mut first = 0usize;   // the steps between two answers are one group, named after its first step
            for (i, m) in msgs.iter().enumerate() {
                // the simple view: the commands are not shown, but a sentence says what Claude did before it answered
                if m.role == "tool" && m.name == "ExitPlanMode" && !m.detail.is_empty() {
                    if !group.is_empty() { let gk = format!("{id}:g{first}"); ui::lazy(ui, Id::new(("steps", &gk, group.len(), w as i32)), |ui| self.activity(ui, pad, w, &group, &gk)); group.clear(); }
                    let active = msgs[i + 1..].iter().all(|x| x.role != "user" && x.role != "assistant") && !self.is_busy(id);   // the usage line after a turn does not count
                    ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.plan_approval(ui, id, &m.detail, active); }); });
                    ui.add_space(8.0); continue;
                }
                if m.role == "tool" { if !is_plan_tool(&m.name) { if group.is_empty() { first = i; } group.push(m); } continue; }
                if !group.is_empty() { let gk = format!("{id}:g{first}"); ui::lazy(ui, Id::new(("steps", &gk, group.len(), w as i32)), |ui| self.activity(ui, pad, w, &group, &gk)); group.clear(); }
                // the tokens of an answer stand on its own last line, next to the time
                let is_foot = |x: &Msg| x.text.contains(" output · ") && x.text.lines().count() == 1; if is_foot(m) && i > 0 && msgs[i - 1].role == "assistant" && !is_foot(&msgs[i - 1]) { continue; }
                let foot = msgs.get(i + 1).filter(|x| is_foot(x)).map(|x| x.text.clone()).unwrap_or_default();
                let last_words = msgs[i + 1..].iter().find(|x| x.role != "tool" && !x.during).map(|x| x.role == "user" || footer_secs(&x.text).is_some()).unwrap_or(run.is_none());   // one time per answer, under its end
                // only what you just sent comes in with a move; Claude's words simply appear where they stay
                let age = if t.motion && m.role == "user" && sent_at > 0.0 && m.ts >= sent_at { ((chrono::Utc::now().timestamp_millis() as f64 - sent_at) / 1000.0) as f32 } else { 9.0 };
                let top = ui.cursor().top(); let back = ui.painter().add(egui::Shape::Noop);
                ui::lazy(ui, Id::new(("msg", id, i, m.text.len(), w as i32, last_words, foot.len())), |ui| ui::enter(ui, age, 12.0, |ui| { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.message(ui, id, i, m, last_words, &foot); }); }); }));
                if at == Some(i) { let r = egui::Rect::from_min_max(pos2(ui.min_rect().left() + pad - 10.0, top - 6.0), pos2(ui.min_rect().left() + pad + w + 10.0, ui.cursor().top() + 2.0)); ui.painter().set(back, egui::Shape::rect_filled(r, Rounding::same(16.0), t.primary.gamma_multiply(0.10))); if go { ui.scroll_to_rect(r.expand(20.0), Some(Align::Center)); } }
                if m.role == "user" { mine.push(egui::Rect::from_min_max(pos2(ui.min_rect().left(), top - 12.0), pos2(ui.min_rect().right(), ui.cursor().top()))); }
                ui.add_space(8.0);
            }
            if !group.is_empty() { let gk = format!("{id}:g{first}"); ui::lazy(ui, Id::new(("steps", &gk, group.len(), w as i32)), |ui| self.activity(ui, pad, w, &group, &gk)); group.clear(); }
            for x in run.iter().flat_map(|r| r.waiting.iter()) {   // just said: Claude reads it after the step it is on
                ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); ui.scope(|ui| { ui.multiply_opacity(0.6); self.message(ui, id, usize::MAX, &Msg { role: "user".into(), text: x.clone(), ..Default::default() }, false, ""); }); }); }); ui.add_space(8.0); }
            // a chat that Claude is working on elsewhere (or that has only commands so far): say what it is doing
            let live_here = run.is_some();
            let sbusy = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().any(|x| x.id == id && x.busy);
            let visible = msgs.iter().any(|m| m.role != "tool");
            let ended = msgs.last().map(|m| m.role != "user" && m.role != "tool" && footer_secs(&m.text).is_some()).unwrap_or(false);   // the line with the tokens closes an answer, also while the list still says it is busy
            if live_here || (sbusy && !ended) {
                let word = msgs.iter().rev().find(|m| m.role == "tool" && !is_plan_tool(&m.name)).map(|m| status_line(&m.name, &m.detail)).unwrap_or_else(|| "Thinking…".to_string());
                let word = if let Some(x) = run.as_ref().map(|r| r.status.clone()).filter(|x| !x.is_empty()) { x } else if live_here { match msgs.last() { Some(m) if m.role == "assistant" => "Writing…".to_string(), Some(m) if m.role == "tool" => word, _ => "Thinking…".to_string() } } else { word };
                let more = self.eta(id, &msgs).map(|(el, left)| format!("{el}{}", left.map(|l| format!(" · {l}")).unwrap_or_default())).unwrap_or_default();
                if waiting { ui.horizontal(|ui| { ui.add_space(pad); ui.label(ui::muted(&t, "Waiting for your OK below.", 13.0)); }); } else { ui.horizontal(|ui| { ui.add_space(pad); ui::spinner(ui, &t, 16.0); ui.label(ui::muted(&t, &word, 13.0)); if !more.is_empty() { ui.label(ui::muted(&t, &format!("· {more}"), 12.0)); } }); }
            } else if !visible && !live_here && !msgs.is_empty() {
                ui.horizontal(|ui| { ui.add_space(pad); ui.label(ui::muted(&t, "Claude only ran commands here. Nothing to show in the simple view.", 13.0)); });
            } else if msgs.is_empty() && !live_here && loaded {
                ui.horizontal(|ui| { ui.add_space(pad); ui.label(ui::muted(&t, "No messages yet. Write the first one below.", 13.0)); });
            }
            if !steps.is_empty() { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.plan_card(ui, &steps); }); }); }
            if !id.is_empty() && !live_here && !sbusy { ui.horizontal(|ui| { ui.add_space(pad); ui.vertical(|ui| { ui.set_width(w); self.error_note(ui, id); self.not_sent(ui, id); }); }); }
            ui.add_space(8.0);
            if jump != 0 {   // Alt+Up and Alt+Down go from one of your messages to the next
                let y = ui.clip_rect().top(); let to = if jump < 0 { mine.iter().rev().find(|r| r.top() < y - 6.0) } else { mine.iter().find(|r| r.top() > y + 28.0) };
                match to { Some(r) => ui.scroll_to_rect(*r, Some(Align::TOP)), None if jump > 0 => ui.scroll_to_cursor(Some(Align::BOTTOM)), None => {} }
            }
        });
        // new words, or less room: the end stays at the end in the same frame, not one frame later
        // you scrolled up: one press goes back to the end (and to what Claude writes now)
        let far = out.content_size.y - out.inner_rect.height() - out.state.offset.y; let a = ui.ctx().animate_bool_with_time(Id::new(("toend", id)), far > 260.0 && !loose, if t.motion { 0.15 } else { 0.0 });
        if a > 0.02 { let words = if run.is_some() { "To what Claude writes" } else { "To the end" }; let g = ui.painter().layout_no_wrap(words.into(), ui::medium(13.0), t.on_secondary_container);
            let r = egui::Rect::from_center_size(pos2(out.inner_rect.center().x, out.inner_rect.bottom() - 28.0), vec2(g.size().x + 50.0, 36.0)); let resp = ui.interact(r, Id::new(("toendb", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let pt = ui.painter().clone(); pt.rect_filled(r, Rounding::same(18.0), ui::lerp(t.secondary_container, t.on_secondary_container, if resp.hovered() { 0.1 } else { 0.0 }).gamma_multiply(a)); svg::icon(&pt, "chevd", pos2(r.left() + 19.0, r.center().y), 14.0, t.on_secondary_container.gamma_multiply(a)); pt.galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, t.on_secondary_container);
            if resp.clicked() { let mut s = out.state; s.offset.y = out.content_size.y; s.store(ui.ctx(), out.id); ui.ctx().request_repaint(); } }
        // earlier messages came in at the top: what you were reading stays where it is
        if self.form.contains_key("earlier") { let k = Id::new(("before_earlier", id)); let (n, c) = (msgs.len(), out.content_size.y); let old = ui.ctx().data(|d| d.get_temp::<(usize, f32)>(k));
            match old { Some((m, was)) if n > m => { let mut s = out.state; s.offset.y += c - was; s.store(ui.ctx(), out.id); self.form.remove("earlier"); ui.ctx().data_mut(|d| d.remove::<(usize, f32)>(k)); ui.ctx().request_discard("earlier messages"); ui.ctx().request_repaint(); } _ => ui.ctx().data_mut(|d| d.insert_temp(k, (n, c))) } }
        { let (c, h) = (out.content_size.y, out.inner_rect.height()); let end = (c - h).max(0.0); let key = Id::new(("msgs_end", id)); let was = ui.ctx().data(|d| d.get_temp::<f32>(key)).unwrap_or(-1.0);
          let stuck = !loose && was < 0.0 || !loose && out.state.offset.y >= was.min(end) - 1.0; ui.ctx().data_mut(|d| d.insert_temp(key, end)); if stuck && (end - was).abs() > 0.5 { ui.ctx().request_discard("the chat grew"); ui.ctx().request_repaint(); } }
        // a mod can make the chat column draggable: a handle on both edges, the width is remembered
        if self.nm_b("chat-width-resizable") == Some(true) { let t = self.t;
            for side in [-1.0f32, 1.0] { let x = if side < 0.0 { col_left } else { col_left + w }; let hr = egui::Rect::from_min_size(pos2(x - 7.0, col_top), vec2(14.0, h.max(120.0)));
                let resp = ui.interact(hr, Id::new(("col_handle", side as i32)), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if resp.dragged() { let dx = resp.drag_delta().x * side; self.chat_w_saved = Some((w + dx * 2.0).clamp(500.0, 1600.0)); ui.ctx().request_repaint(); }
                if resp.drag_stopped() { if let Some(v) = self.chat_w_saved { self.set_setting("chatW", json!(v)); } }
                let a = ui.ctx().animate_bool_with_time(resp.id.with("a"), resp.hovered() || resp.dragged(), 0.15);
                if a > 0.01 { ui.painter().rect_filled(egui::Rect::from_center_size(pos2(x, col_top + h.max(120.0) / 2.0), vec2(4.0, 56.0 + 24.0 * a)), Rounding::same(2.0), t.primary.gamma_multiply(0.85 * a)); } } }
    }

    fn message(&mut self, ui: &mut Ui, id: &str, i: usize, m: &Msg, last_words: bool, foot: &str) {
        let t = self.t;
        match m.role.as_str() {
            "user" => { ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                // lines like "@/home/me/picture.png" are attachments: they show as pictures and file chips
                let (mut atts, mut said): (Vec<String>, Vec<&str>) = (vec![], vec![]);
                for l in m.text.lines() { let tr = l.trim(); if tr.starts_with("@/") && !tr.contains(char::is_whitespace) { atts.push(tr[1..].to_string()); } else { said.push(l); } }
                let said = said.join("\n").trim().to_string();
                let flat = self.nm_s("message-style").as_deref() == Some("flat"); let ts_on = self.nm_b("timestamps") != Some(false);
                egui::Frame::none().fill(if flat { Color32::TRANSPARENT } else { t.bubble }).rounding(Rounding { nw: 20.0, ne: 20.0, sw: 20.0, se: 6.0 }).stroke(if flat { egui::Stroke::NONE } else { egui::Stroke::NONE }).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                    let mw = ui.available_width() * 0.8;
                    let gw = if said.is_empty() { 0.0 } else { ui.painter().layout(said.clone(), egui::FontId::proportional(14.0), t.on_bubble, mw).size().x };
                    let imgs = atts.iter().filter(|p| crate::attach::is_image(p)).count();
                    ui.set_width((gw.max(if imgs > 0 { 190.0 } else { 70.0 })).min(mw) + 2.0);
                    ui.vertical(|ui| {
                        for p in &atts { if crate::attach::is_image(p) { ui.add(egui::Image::new(format!("file://{p}")).max_size(vec2(260.0, 190.0)).rounding(Rounding::same(12.0))); ui.add_space(4.0); }
                            else { ui.horizontal(|ui| { svg::icon(ui.painter(), "file", ui.cursor().min + vec2(8.0, 10.0), 15.0, t.on_bubble); ui.add_space(20.0); ui.label(RichText::new(p.rsplit('/').next().unwrap_or(p)).size(12.5).color(t.on_bubble)); }); } }
                        if !said.is_empty() { ui.label(RichText::new(&said).color(if flat { t.on_surface } else { t.on_bubble }).size(14.0)); }
                        if m.ts > 0.0 && ts_on { ui.with_layout(Layout::top_down(Align::Max), |ui| ui.label(RichText::new(clock(m.ts)).size(11.0).color(if flat { t.on_variant } else { t.on_variant }))); } }); }); }); }
            "tool" => {}
            "meta" if m.text == "You stopped Claude here." => { ui.label(ui::muted(&t, &m.text, 13.0)); }
            _ if m.text.contains(" output · ") && m.text.lines().count() == 1 => { ui.label(ui::muted(&t, &m.text, 12.5)); }   // the tokens of an answer
            _ => { md::render(ui, &m.text, &t); if (last_words && m.ts > 0.0 || !foot.is_empty()) && !m.text.contains(" output · ") { let when = if m.ts > 0.0 && self.nm_b("timestamps") != Some(false) { clock(m.ts) } else { String::new() }; let line = [when.as_str(), foot].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
                // a narrow window (or very large text): the numbers give way, never the buttons, and the line never pushes the chat wider than the window
                let speak = last_words && crate::read::can(); let room = ui.available_width() - 90.0 - if speak { 130.0 } else { 0.0 };
                let line = if ui.painter().layout_no_wrap(line.clone(), egui::FontId::proportional(12.0), t.on_variant).size().x > room { when.clone() } else { line };
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), Layout::left_to_right(Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 4.0; ui.label(ui::muted(&t, &line, 12.0)); if ui::icon_text(ui, &t, "copy", "Copy", false).on_hover_text("Copy this answer").clicked() { ui.ctx().copy_text(m.text.clone()); self.api.toast("Answer copied."); }
                if speak { let on = crate::read::reading(crate::read::key(&m.text));
                    if ui::icon_text(ui, &t, if on { "stop" } else { "volume" }, if on { "Stop reading" } else { "Read aloud" }, on).clicked() { if let Err(e) = crate::read::toggle(&m.text) { self.api.toast(&e); } }
                    if on { ui.ctx().request_repaint_after(std::time::Duration::from_millis(400)); } } }); } }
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

    /// What Claude wants to do and may not do yet: a plain sentence, the exact command, where, a warning when it is risky, and two clearly different answers.
    fn asks_dock(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t; let top = ui.cursor().top();
        let asks: Vec<Ask> = self.st.lock().unwrap_or_else(|e| e.into_inner()).asks.iter().filter(|a| a.session == id).cloned().collect();
        let avail = ui.available_width(); let w = (avail - 32.0).min(self.chat_col_w());
        if let Some(a) = asks.first() { ui.horizontal(|ui| { ui.add_space((avail - w) / 2.0); ui.vertical(|ui| { ui.set_width(w);
            egui::Frame::none().fill(t.low).rounding(Rounding::same(20.0)).stroke(Stroke::new(1.5, t.primary)).inner_margin(Margin::same(16.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, &if asks.len() > 1 { format!("Claude needs your OK · 1 of {}", asks.len()) } else if a.kind == "permission" { "Claude needs your OK".to_string() } else { "Claude has a question".to_string() }, 12.5).color(t.on_variant));
                if a.kind != "permission" {
                    ui.add(egui::Label::new(RichText::new(&a.text).font(ui::medium(16.0)).color(t.on_surface)).wrap()); ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| { for o in &a.options { if ui::button(ui, &t, o, Kind::Outlined, true).clicked() { self.api.decide(a.clone(), o.clone()); } } });
                    return;
                }
                ui.add(egui::Label::new(RichText::new(wants(&a.tool, &a.detail, &a.desc)).font(ui::medium(17.0)).color(t.on_surface)).wrap());
                ui.add_space(4.0);
                let exact = if a.detail.is_empty() { a.text.clone() } else { a.detail.clone() };
                if !exact.is_empty() { egui::Frame::none().fill(t.lowest).rounding(Rounding::same(10.0)).stroke(Stroke::new(1.0, t.outline_variant)).inner_margin(Margin::symmetric(12.0, 9.0)).show(ui, |ui| { ui.set_width(ui.available_width());
                    ScrollArea::vertical().id_salt(("askcmd", &a.req)).max_height(132.0).auto_shrink([false, true]).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(&exact).monospace().size(13.0).color(t.on_surface)).wrap()); }); }); }
                if exact.chars().count() >= 1499 { ui.label(RichText::new("This is only the first part of a very long command.").size(13.0).color(t.error)); }
                if !a.cwd.is_empty() { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover()); svg::icon(ui.painter(), "folder", r.center(), 14.0, t.on_variant); ui.add(egui::Label::new(ui::muted(&t, &format!("in {}{}", a.cwd, if a.hub { " on the server" } else { "" }), 13.0)).truncate()); }); }
                if a.tool == "Bash" { if let Some(why) = risk(&a.detail) { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover()); svg::icon(ui.painter(), "triangle_alert", r.center(), 15.0, t.error); ui.add(egui::Label::new(RichText::new(why).font(ui::medium(13.0)).color(t.error)).wrap()); }); } }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let bw = ((ui.available_width() - 24.0) / 2.0).min(170.0); let risky = a.tool == "Bash" && risk(&a.detail).is_some();   // something that cannot be undone never gets the inviting button
                    if ui::button_w(ui, &t, if risky { "Allow anyway" } else { "Allow" }, if risky { Kind::DangerText } else { Kind::Filled }, true, Some(bw)).clicked() { self.api.decide(a.clone(), "allow".into()); }
                    ui.add_space(16.0);
                    if ui::button_w(ui, &t, "Don't allow", if risky { Kind::Filled } else { Kind::Line }, true, Some(bw)).clicked() { self.api.decide(a.clone(), "deny".into()); }
                });
                // for good: smaller, and only where the server can make a rule of it
                let always = if !a.always.is_empty() { format!("Always allow “{}”", a.always) } else if matches!(a.tool.as_str(), "Edit" | "Write" | "MultiEdit" | "NotebookEdit") { "Always allow changing files in this chat".into() } else { String::new() };
                if !always.is_empty() { let g = ui.painter().layout_no_wrap(always.clone(), egui::FontId::proportional(13.0), t.on_variant); let (r, resp) = ui.allocate_exact_size(g.size() + vec2(4.0, 10.0), Sense::click()); let p = pos2(r.left() + 2.0, r.center().y - g.size().y / 2.0); let c = if resp.hovered() { t.on_surface } else { t.on_variant };
                    ui.painter().galley_with_override_text_color(p, g.clone(), c); ui.painter().line_segment([p + vec2(0.0, g.size().y), p + g.size()], Stroke::new(1.0, c.gamma_multiply(0.7)));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.api.decide(a.clone(), "allow_always".into()); } }
            });
        }); }); ui.add_space(8.0); }
        let used = ui.cursor().top() - top; let used = if asks.is_empty() { 0.0 } else { used }; let key = Id::new(("asks_h", id));
        let was = ui.ctx().data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0); ui::settle(ui, key, was, used);
    }

    fn composer(&mut self, ui: &mut Ui, id: &str, busy: bool) {
        let t = self.t;
        self.mod_slot(ui, "chat");
        let avail = ui.available_width(); let cw = if id.is_empty() { NEW_W } else { self.chat_col_w() }; let w = (avail - 32.0).min(cw);
        // a picture that was pasted in the background
        let pasted = self.d("pasted"); if let Some(pth) = pasted["path"].as_str() { let pth = pth.to_string(); self.api.put("pasted", serde_json::Value::Null); self.add_file(&pth); }
        ui.horizontal(|ui| { ui.add_space((avail - w) / 2.0); ui.vertical(|ui| {
            ui.set_width(w); ui.set_max_height(520.0);
            let queued = self.queue.get(id).map(|q| q.len()).unwrap_or(0);
            if queued > 0 { ui.label(ui::muted(&t, &format!("{queued} message(s) waiting for Claude"), 12.0)); }
            let notes_h = self.notes_above(ui, id, busy);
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
                        let _ = age;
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
                // you just start typing: it goes into the message, without a click first
                let elsewhere = self.rename_id.is_some() || ["fs_open", "pal_open", "find", "newproj_open"].iter().any(|k| self.form.contains_key(*k));
                if !elsewhere && ui.memory(|m| m.focused().is_none() && !m.any_popup_open()) && ui.input(|i| !i.modifiers.command && !i.modifiers.alt && i.events.iter().any(|e| matches!(e, egui::Event::Text(x) if !x.trim().is_empty()))) { ui.memory_mut(|m| m.request_focus(cid)); }
                egui::ScrollArea::vertical().id_source("compscroll").max_height(190.0).auto_shrink([false, true]).show(ui, |ui| {
                    let te = ui.add(egui::TextEdit::multiline(&mut self.composer).id(cid).hint_text(if busy { "Claude is working. What you send goes in right away." } else { "Message Claude" }).frame(false).desired_rows(2).desired_width(f32::INFINITY));
                    if te.changed() && !busy && !self.composer.trim().is_empty() && self.val("new_pc").is_empty() && self.val("wt_on") != "1" { let cwd = if id.is_empty() { self.new_cwd.clone() } else { String::new() }; if !id.is_empty() || self.new_talk || !cwd.is_empty() { let more = self.how_extra(if id.is_empty() { self.new_talk } else { self.is_talk(id) }); self.api.ready(id, &cwd, id.is_empty() && self.new_talk, &self.mode, &self.model, &self.effort, &more, id.is_empty() && self.val("new_srv") == "1"); } }
                    // like in the terminal: Up in an empty box brings back what you said, Esc (twice) stops Claude
                    if te.has_focus() && ui.input(|i| !i.modifiers.any() && i.key_pressed(egui::Key::ArrowUp)) && (self.composer.is_empty() || !self.val("recall").is_empty() && self.composer == self.val("recall_text")) {
                        let mine: Vec<String> = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).map(|m| m.iter().rev().filter(|x| x.role == "user" && !x.text.contains("\n@/")).map(|x| x.text.clone()).take(50).collect()).unwrap_or_default();
                        let n = if self.composer.is_empty() { 0 } else { self.val("recall").parse::<usize>().unwrap_or(0) + 1 }; if let Some(x) = mine.get(n) { self.composer = x.clone(); self.form.insert("recall".into(), n.to_string()); self.form.insert("recall_text".into(), x.clone()); }
                    }
                    if busy && !id.is_empty() && !self.form.contains_key("find") && ui.input(|i| i.key_pressed(egui::Key::Escape)) { let now = ui.input(|i| i.time); let last = self.val("esc_at").parse::<f64>().unwrap_or(-9.0); if now - last < 2.0 { self.form.remove("esc_at"); self.api.stop(id.to_string()); } else { self.form.insert("esc_at".into(), now.to_string()); self.api.toast("Press Esc again to stop Claude."); } }
                    let ctrl = self.flag("sendCtrl", false); enter = te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && if ctrl { i.modifiers.command } else { !i.modifiers.shift });
                    // Ctrl+V with a picture on the clipboard attaches it (text pastes as usual)
                    if te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::V) && i.modifiers.command) { let a = self.api.clone(); std::thread::spawn(move || { if let Some(p) = crate::attach::clipboard_image() { a.put("pasted", serde_json::json!({"path": p.to_string_lossy()})); } }); }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui::icon_button(ui, &t, "paperclip", "Attach pictures or files", Kind::Text, true).clicked() { let a = self.api.clone(); std::thread::spawn(move || { let f = crate::attach::pick_files(); if !f.is_empty() { a.put("picked", serde_json::json!(f.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>())); } }); }
                    let modes = [("auto", "Auto"), ("acceptEdits", "Edits allowed"), ("plan", "Plan only"), ("manual", "Ask me"), ("bypassPermissions", "Full auto")];
                    let mut changed = false;
                    {
                        let cur = self.mode.clone();
                        let label = modes.iter().find(|x| x.0 == cur).map(|x| x.1).unwrap_or(modes[0].1);
                        if let Some(m) = mode_picker(ui, &t, &cur, label) { self.mode = m; changed = true; }
                    }
                    if id.is_empty() && self.new_talk { ui.label(ui::muted(&t, "Haiku, quick and light", 13.0)); } else if self.model_picker(ui, id) { changed = true; }
                    if changed && !id.is_empty() { let mut p = json!({"mode": self.mode, "model": self.model, "effort": self.effort}); if let (Some(o), Some(m)) = (p.as_object_mut(), self.how_extra(self.is_talk(id)).as_object()) { for (k, v) in m { o.insert(k.clone(), v.clone()); } } self.api.act(&format!("/sessions/{id}/prefs"), p, &format!("prefs_{id}"), &format!("/sessions/{id}/prefs"), true); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can = !self.composer.trim().is_empty() || !self.files.is_empty();
                        if ui::icon_button(ui, &t, "arrow_up", if busy { "Tell Claude now" } else if self.flag("sendCtrl", false) { "Send (Ctrl+Enter)" } else { "Send (Enter)" }, Kind::Filled, can).clicked() || (enter && can) { self.submit(id, busy); }
                        if busy && !id.is_empty() && ui::icon_text(ui, &t, "stop", "Stop", true).on_hover_text("Stop Claude").clicked() { self.api.stop(id.to_string()); }
                        if ui.available_width() > 96.0 && ui::button(ui, &t, "Improve", Kind::Outlined, !self.composer.trim().is_empty()).on_hover_text("Rewrite the message so Claude understands it better").clicked() { self.api.improve(self.composer.clone()); }
                    });
                });
                if enter { ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s == "\n"))); }
            });
            { let cwd = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.sessions.iter().find(|s| s.id == id).map(|s| s.cwd.clone()) }.unwrap_or_else(|| self.new_cwd.clone()); self.slash_menu(ui.ctx(), fr.response.rect, &cwd); }
            let was_h = self.composer_h; self.composer_h = fr.response.rect.height() + 14.0 + notes_h + if queued > 0 { 20.0 } else { 0.0 } + if self.mode == "bypassPermissions" { 20.0 } else { 0.0 };
            if !id.is_empty() || self.starting() { ui::settle(ui, Id::new("composer_was"), was_h, self.composer_h); }
            if self.mode == "bypassPermissions" { ui.label(RichText::new("Full auto lets Claude run any command on this computer without asking.").size(12.0).color(t.error)); }
            let imp = { let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.improved.take() };
            if let Some(x) = imp { self.composer = x; }
            let back = { let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.unsent.take() };   // a message that could not be sent comes back, so nothing typed is lost
            if let Some(x) = back { if self.composer.trim().is_empty() { self.composer = x; } }
        }); });
    }

    /// What you should know before you type: what still runs in the background, and that a big chat you left alone costs a lot to wake up. Returns the height.
    fn notes_above(&mut self, ui: &mut Ui, id: &str, busy: bool) -> f32 {
        let t = self.t; let top = ui.cursor().top();
        if id.is_empty() {
            let from = self.val("fresh_from"); if from.is_empty() || self.starting() { return 0.0; }
            let name = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.id == from).map(|s| s.title.clone()).unwrap_or_default();
            ui.horizontal(|ui| { ui.add(egui::Label::new(ui::muted(&t, &format!("Goes on from “{}”. Claude gets a short account of it.", trunc(&name, 50)), 13.0)).truncate()); if ui::icon_text(ui, &t, "x", "Without it", false).clicked() { self.form.remove("fresh_from"); } });
            return ui.cursor().top() - top;
        }
        let Some(s) = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|s| s.id == id).cloned() else { return 0.0 };
        if !busy && self.st.lock().unwrap_or_else(|e| e.into_inner()).failed.contains(id) { self.claude_card(ui, s.hub); }
        if !s.bg.is_empty() {
            ui.horizontal(|ui| { ui::dot(ui, t.ok, 7.0); ui.scope(|ui| { ui.set_max_width((ui.available_width() - 90.0).max(80.0)); ui.add(egui::Label::new(ui::muted(&t, &format!("Still running: {}", s.bg.join(", ")), 13.0)).truncate()); });
                if ui::icon_text(ui, &t, "stop", "Stop", false).on_hover_text("End what Claude started in the background").clicked() { self.api.stop(id.to_string()); let a = self.api.clone(); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(1200)); a.load_sessions(); }); } });
        } else if let Some(why) = cold(&s, chrono::Utc::now().timestamp_millis() as f64).filter(|_| !busy && self.val(&format!("cold_ok_{id}")).is_empty()) {
            egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).inner_margin(Margin::same(14.0)).show(ui, |ui| { ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(why).size(13.0).color(t.on_surface)).wrap()); ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui::button(ui, &t, "Go on in a fresh chat", Kind::Tonal, true).on_hover_text("A new chat in the same project. Claude gets a short account of this one, and can look things up in it.").clicked() {
                        let text = std::mem::take(&mut self.composer); let files = std::mem::take(&mut self.files); self.start_new_chat(); self.composer = text; self.files = files; self.new_talk = false; self.new_cwd = s.cwd.clone(); self.form.insert("fresh_from".into(), id.to_string());
                        if s.hub { self.form.insert("new_srv".into(), "1".into()); } else { self.form.remove("new_srv"); } self.form.remove("new_pc");
                    }
                    if ui::button(ui, &t, "Stay here", Kind::Text, true).clicked() { self.form.insert(format!("cold_ok_{id}"), "1".into()); }
                }); }); ui.add_space(8.0);
        }
        self.agents_bar(ui, id, busy || s.busy);
        ui.cursor().top() - top
    }

    // ───────── the agents of a chat ─────────
    /// "3 agents working": one quiet line above the message box while the chat has agents; it opens what each one does. Asks every 2 s while something runs, else once.
    fn agents_bar(&mut self, ui: &mut Ui, id: &str, busy: bool) {
        if !self.can("agents") { return; }
        let t = self.t; let key = format!("agents_{id}"); let d = self.d(&key);
        let running = d["running"].as_bool().unwrap_or(false);
        let now = self.app_t0.elapsed().as_secs_f32(); let at_k = format!("{key}_at"); let last = self.val(&at_k).parse::<f32>().unwrap_or(-99.0);
        if (last < -90.0 || running || busy) && now - last >= 2.0 { self.form.insert(at_k, now.to_string()); self.api.load_agents(id); }
        if running || busy { ui.ctx().request_repaint_after(std::time::Duration::from_secs(2)); }
        let agents = arr_of(&d, "agents"); if agents.is_empty() && !running { return; }
        let working = agents.iter().filter(|a| matches!(js(a, "state"), "running" | "queued")).count();
        let words = if working > 0 { format!("{working} {} working", if working == 1 { "agent" } else { "agents" }) } else if agents.is_empty() { "Agents are starting".to_string() } else { format!("{} {} done", agents.len(), if agents.len() == 1 { "agent" } else { "agents" }) };
        let failed = agents.iter().filter(|a| js(a, "state") == "failed").count();
        let words = if failed > 0 { format!("{words} · {failed} failed") } else { words };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let pid = Id::new(("agents_panel", id)); let open = ui.memory(|m| m.is_popup_open(pid));
        let (h, _, _) = ui::state(ui, &resp, open, &format!("agbar{id}"));
        ui.painter().rect_filled(r, Rounding::same(16.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h));
        let c = pos2(r.left() + 16.0, r.center().y);
        if working > 0 { let tt = ui.input(|i| i.time) as f32; let a = 0.55 + 0.45 * (tt * 2.0).sin().abs(); ui.painter().circle_filled(c, 4.0, t.ok.gamma_multiply(a)); if t.motion { ui.ctx().request_repaint_after(std::time::Duration::from_millis(60)); } }   // a slow breath, no bounce
        else { svg::icon(ui.painter(), "bot", c, 15.0, t.on_variant); }
        let x = ui.painter().text(pos2(r.left() + 30.0, r.center().y), egui::Align2::LEFT_CENTER, &words, ui::medium(13.0), t.on_surface).right();
        let doing = agents.iter().find(|a| js(a, "state") == "running").map(|a| { let l = js(a, "label"); let d = js(a, "doing"); if d.is_empty() { l.to_string() } else { format!("{l}: {d}") } }).unwrap_or_default();
        if !doing.is_empty() { ui::fit_text(ui.painter(), pos2(x + 10.0, r.center().y), egui::Align2::LEFT_CENTER, &doing, egui::FontId::proportional(12.5), t.on_variant, r.right() - x - 60.0); }
        svg::icon_ex(ui.painter(), "chevd", pos2(r.right() - 18.0, r.center().y), 14.0, t.on_variant, if open { std::f32::consts::PI } else { 0.0 });
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("What every agent does");
        if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(pid)); }
        let sr = ui.ctx().screen_rect(); let room = resp.rect.top() - sr.top();
        egui::popup_above_or_below_widget(ui, pid, &resp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_width(r.width().clamp(360.0, 560.0));
            ScrollArea::vertical().id_salt(("agents_list", id)).max_height((room - 28.0).clamp(160.0, 640.0)).show(ui, |ui| self.agents_list(ui, &d));
        });
        ui.add_space(4.0);
    }

    /// Every workflow with its phases, every agent: how it stands, its model, what it does now, and its plan as a checklist.
    fn agents_list(&mut self, ui: &mut Ui, d: &serde_json::Value) {
        let t = self.t; ui.spacing_mut().item_spacing.y = 4.0;
        let (flows, agents) = (arr_of(d, "workflows"), arr_of(d, "agents"));
        ui.label(RichText::new("Agents").font(ui::medium(16.0)).color(t.on_surface));
        if agents.is_empty() { ui.label(ui::muted(&t, "They are starting. This fills in by itself.", 12.5)); return; }
        let mut groups: Vec<(Option<serde_json::Value>, Vec<&serde_json::Value>)> = flows.iter().map(|f| (Some(f.clone()), agents.iter().filter(|a| js(a, "workflow") == js(f, "id")).collect())).collect();
        let loose: Vec<&serde_json::Value> = agents.iter().filter(|a| { let w = js(a, "workflow"); w.is_empty() || !flows.iter().any(|f| js(f, "id") == w) }).collect();
        if !loose.is_empty() { groups.push((None, loose)); }
        for (flow, list) in groups {
            ui.add_space(8.0);
            if let Some(f) = &flow {
                let name = if js(f, "name").is_empty() { "Workflow" } else { js(f, "name") };
                ui.horizontal(|ui| { ui.label(ui::label_m(&t, name, 13.5).color(t.on_surface)); let st = js(f, "state"); if !st.is_empty() { ui.label(RichText::new(state_word(st)).size(12.0).color(state_color(&t, st))); } });
                if !js(f, "description").is_empty() { ui.add(egui::Label::new(ui::muted(&t, js(f, "description"), 12.5)).wrap()); }
                let phases: Vec<String> = arr_of(f, "phases").iter().filter_map(|p| p.as_str().map(String::from)).collect();
                if !phases.is_empty() { ui.add(egui::Label::new(ui::muted(&t, &phases.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect::<Vec<_>>().join("   "), 12.0)).wrap()); }
            } else if list.len() < agents.len() { ui.label(ui::label_m(&t, "Other agents", 13.5).color(t.on_surface)); }
            for a in list { self.agent_row(ui, a); }
        }
    }

    fn agent_row(&mut self, ui: &mut Ui, a: &serde_json::Value) {
        let t = self.t; let st = js(a, "state"); let key = format!("ag:{}", js(a, "id"));
        ui::card(ui, &t, t.low, R_M, 12.0, |ui| { ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                match st { "running" => ui::spinner(ui, &t, 14.0), "done" => ui::done_mark(ui, &t, 14.0), "queued" => ui::todo_mark(ui, &t, 14.0), _ => { let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover()); ui.painter().circle_filled(r.center(), 5.0, state_color(&t, st)); } }
                let label = if js(a, "label").is_empty() { "Agent" } else { js(a, "label") };
                ui.add(egui::Label::new(RichText::new(label).font(ui::medium(13.5)).color(t.on_surface)).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { let m = js(a, "model"); ui.label(ui::muted(&t, &format!("{}{}", state_word(st), if m.is_empty() { String::new() } else { format!(" · {}", pretty_model(m)) }), 12.0)); });
            });
            let phase = js(a, "phase"); let doing = js(a, "doing");
            let line = [if phase.is_empty() { String::new() } else { phase.to_string() }, if st == "running" || st == "queued" { doing.to_string() } else { String::new() }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            if !line.is_empty() { ui.add(egui::Label::new(ui::muted(&t, &line, 12.5)).wrap()); }
            let (tok, calls, from) = (a["tokens"].as_f64().unwrap_or(0.0), a["toolCalls"].as_f64().unwrap_or(0.0), a["startedAt"].as_f64().unwrap_or(0.0));
            let to = a["endedAt"].as_f64().unwrap_or_else(now_ms);
            let mut nums: Vec<String> = vec![]; if tok > 0.0 { nums.push(format!("{} tokens", ui::short(tok))); } if calls > 0.0 { nums.push(format!("{calls:.0} steps")); } if from > 0.0 && to >= from { nums.push(span(to - from)); }
            if !nums.is_empty() { ui.label(ui::muted(&t, &nums.join(" · "), 11.5)); }
            let plan = arr_of(a, "plan");
            if !plan.is_empty() {
                let done = plan.iter().filter(|p| js(p, "status") == "completed").count();
                // the plan of a working agent is open; of a finished one it is one press away
                let open = if st == "running" { !self.open_tools.contains(&key) } else { self.open_tools.contains(&key) };
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, Rounding::same(8.0), t.on_surface.gamma_multiply(0.06)); }
                let x = ui.painter().text(pos2(r.left() + 2.0, r.center().y), egui::Align2::LEFT_CENTER, format!("Plan · {done}/{}", plan.len()), ui::medium(12.5), t.on_variant).right();
                svg::icon_ex(ui.painter(), "chevd", pos2(x + 12.0, r.center().y), 12.0, t.on_variant, if open { std::f32::consts::PI } else { 0.0 });
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if self.open_tools.contains(&key) { self.open_tools.remove(&key); } else { self.open_tools.insert(key.clone()); } }
                if open { for p in &plan { ui.horizontal_top(|ui| { match js(p, "status") { "completed" => ui::done_mark(ui, &t, 13.0), "in_progress" => ui::spinner(ui, &t, 13.0), _ => ui::todo_mark(ui, &t, 13.0) }
                    ui.add(egui::Label::new(RichText::new(js(p, "subject")).size(12.5).color(if js(p, "status") == "pending" { t.on_variant } else { t.on_surface })).wrap()); }); } }
            }
        });
    }

    // ───────── when a run ends in an error ─────────
    /// The lasting note at the end of a chat whose last run failed: why, when, "Try again" and the details. It stays until an answer comes.
    fn error_note(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t;
        let e = { let a = self.d(&format!("lasterr_{id}")); if a.is_object() { a } else { std::sync::Arc::new(self.d(&format!("prefs_{id}"))["lastError"].clone()) } };
        if !e.is_object() { return; }
        let at = e["at"].as_f64().unwrap_or(0.0); let gone = self.d(&format!("lasterr_gone_{id}")).as_f64().unwrap_or(0.0);
        if gone > 0.0 && at <= gone { return; }
        let (text, detail, tries) = (js(&e, "text"), js(&e, "detail"), e["retries"].as_u64().unwrap_or(0));
        let dk = format!("errdetail_{id}");
        egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).inner_margin(Margin::same(16.0)).show(ui, |ui| { ui.set_width(ui.available_width());
            ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::hover()); svg::icon(ui.painter(), "triangle_alert", r.center(), 16.0, t.error);
                ui.add(egui::Label::new(RichText::new(format!("Claude stopped: {}", if text.is_empty() { "something went wrong" } else { text })).font(ui::medium(14.5)).color(t.on_surface)).wrap()); });
            let when = [if at > 0.0 { clock(at) } else { String::new() }, match tries { 0 => String::new(), 1 => "tried once more by itself".into(), n => format!("tried {n} more times by itself") }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            if !when.is_empty() { ui.label(ui::muted(&t, &when, 12.5)); }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui::button(ui, &t, "Try again", Kind::Filled, !self.is_busy(id)).on_hover_text("Sends the message that failed once more").clicked() { let p = js(&e, "prompt").to_string(); self.api.retry(id, &p); }
                if !detail.is_empty() && ui::button(ui, &t, if self.form.contains_key(&dk) { "Hide details" } else { "Details" }, Kind::Text, true).clicked() { if self.form.remove(&dk).is_none() { self.form.insert(dk.clone(), "1".into()); } }
            });
            if self.form.contains_key(&dk) && !detail.is_empty() { ui.add_space(4.0);
                egui::Frame::none().fill(t.lowest).rounding(Rounding::same(12.0)).inner_margin(Margin::same(10.0)).show(ui, |ui| { ui.set_width(ui.available_width());
                    ScrollArea::vertical().id_salt(("errdetail", id)).max_height(180.0).show(ui, |ui| ui.add(egui::Label::new(RichText::new(detail.chars().take(4000).collect::<String>()).monospace().size(12.0).color(t.on_variant)).wrap()));
                    if ui::icon_text(ui, &t, "copy", "Copy", false).clicked() { ui.ctx().copy_text(detail.to_string()); self.api.toast("Details copied."); } }); }
        });
        ui.add_space(8.0);
    }

    /// A message that never reached Hearth stays in the chat, faded, with "Try again".
    fn not_sent(&mut self, ui: &mut Ui, id: &str) {
        let k = format!("notsent_{id}"); let d = self.d(&k); let Some(text) = d["text"].as_str().map(String::from) else { return };
        let t = self.t;
        ui.scope(|ui| { ui.multiply_opacity(0.6); self.message(ui, id, usize::MAX, &Msg { role: "user".into(), text: text.clone(), ..Default::default() }, false, ""); });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::button(ui, &t, "Try again", Kind::Tonal, !self.is_busy(id)).clicked() { self.api.put(&k, serde_json::Value::Null); let more = self.how_extra(self.is_talk(id)); self.api.send(id.to_string(), text.clone(), String::new(), self.mode.clone(), self.model.clone(), self.effort.clone(), more, "code", false, None, String::new(), String::new()); }
            if ui::button(ui, &t, "Edit", Kind::Text, true).clicked() { self.api.put(&k, serde_json::Value::Null); if self.composer.trim().is_empty() { self.composer = text.clone(); } ui.ctx().memory_mut(|m| m.request_focus(Id::new("composer_in"))); }
            ui.label(RichText::new("Not sent").size(12.5).color(t.error));
        });
        ui.add_space(8.0);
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
        if id.is_empty() && cwd.is_empty() && !self.new_talk { self.api.toast("Pick a folder to work in first."); return; }
        let Some(text) = self.mods_before_send(text) else { return };   // a mod script may change the message or stop it
        self.composer.clear(); self.files.clear();
        if busy { if id.is_empty() { self.queue.entry(String::new()).or_default().push(text); } else { self.api.steer(id.to_string(), text); } return; }
        let kind = if id.is_empty() && self.new_talk { "talk" } else { "code" };
        if id.is_empty() { self.following = true; }
        let on_srv = id.is_empty() && self.val("new_srv") == "1";
        // "Separate branch": its own folder and branch, so several chats can change one project at once
        let branch = if id.is_empty() && kind == "code" && self.val("wt_on") == "1" { let mut b = json!({}); let (n, f) = (self.val("wt_name"), self.val("wt_base")); if !n.trim().is_empty() { b["branch"] = json!(n.trim()); } if !f.is_empty() { b["base"] = json!(f); } for k in ["wt_on", "wt_name", "wt_base"] { self.form.remove(k); } Some(b) } else { None };
        self.api.send(id.to_string(), text, cwd, self.mode.clone(), self.model.clone(), self.effort.clone(), self.how_extra(kind == "talk" || (!id.is_empty() && self.is_talk(id))), kind, on_srv, branch, if on_srv { self.val("new_pc") } else { String::new() }, if id.is_empty() { self.form.remove("fresh_from").unwrap_or_default() } else { String::new() });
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

    /// A new chat, on one axis: where to work first, then what to say.
    fn new_chat(&mut self, ui: &mut Ui) {
        let t = self.t;
        let linked = self.api.hub().0 != self.api.base; if !linked { self.form.remove("new_srv"); self.form.remove("new_pc"); }
        let srv = self.val("new_srv") == "1"; let pc = self.val("new_pc");
        if linked && !self.form.contains_key("new_where") {   // which computers there are, and the projects of the server
            self.form.insert("new_where".into(), "1".into()); let a = self.api.clone();
            std::thread::spawn(move || { a.hfetch("hubcomps", "/computers", false); a.hfetch("srv_projects", "/projects", false); });
        }
        let projects = if srv { let d = self.d("srv_projects"); crate::api::arr(&d["projects"]).iter().map(|p| crate::api::Proj { name: s_str(p, "name"), path: s_str(p, "path") }).filter(|p| !p.path.contains(WT_DIR)).collect() } else { self.st.lock().unwrap_or_else(|e| e.into_inner()).projects.clone() };
        let projects: Vec<crate::api::Proj> = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); let p: Vec<_> = projects; p.into_iter().filter(|p| !st.sessions.iter().any(|s| s.talk && s.cwd == p.path) && !p.path.ends_with("/Talks")).collect() };   // the folder of the talks is not a project
        if let Some(pth) = self.d("newproj_made")["path"].as_str() { self.new_cwd = pth.to_string(); self.new_talk = false; self.form.remove("newproj_open"); self.api.put("newproj_made", serde_json::Value::Null); self.api.toast("Project made. Tell Claude what to build."); }
        if self.val("talk_first") == "1" && self.new_talk && !projects.is_empty() && self.composer.trim().is_empty() { self.new_talk = false; self.form.insert("talk_first".into(), "0".into()); }   // the projects came in after all, and you had not chosen yet
        if self.new_cwd.is_empty() { if let Some(p) = projects.first() { self.new_cwd = p.path.clone(); } else if !srv && !self.new_talk && self.st.lock().unwrap_or_else(|e| e.into_inner()).loaded && self.val("newproj_open").is_empty() && self.val("fs_open").is_empty() && !self.form.contains_key("talk_first") { self.form.insert("talk_first".into(), "1".into()); self.new_talk = true; } }   // the project you worked on last: always one is visibly chosen
        let full = ui.available_width(); let w = (full - 32.0).min(NEW_W); let corner = ui.max_rect().min;
        ScrollArea::vertical().id_salt("newchat").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| { ui.add_space((full - w) / 2.0); ui.vertical(|ui| { ui.set_width(w); if !self.val("claude_gap").is_empty() { ui.add_space(16.0); } let there = self.claude_card(ui, srv && pc.is_empty()) | self.old_server_card(ui); if there { self.form.insert("claude_gap".into(), "1".into()); } else { self.form.remove("claude_gap"); } }); });
        ui.add_space((ui.available_height() * 0.16).clamp(20.0, 150.0));   // a fixed place: choosing something below never moves what is above
        ui.horizontal(|ui| { ui.add_space((full - w) / 2.0); ui.vertical(|ui| { ui.set_width(w);
            ui::centered_text(ui, RichText::new("What should Claude do?").font(ui::medium(36.0)).color(t.on_surface)); ui.add_space(18.0);
        }); });
        // the box stands right under the question, in a fixed place: you can type at once, and no choice below ever moves it
        self.composer(ui, "", false);
        if let Some((line, near)) = self.limits_line() { ui.add_space(8.0); ui::centered_text(ui, RichText::new(line).size(12.5).color(if near { t.error } else { t.on_variant })); }
        ui.add_space(18.0);
        ui.horizontal(|ui| { ui.add_space((full - w) / 2.0); ui.vertical(|ui| { ui.set_width(w);
            if linked {   // where Claude works: here, on the server, or on another computer of yours
                let me = crate::settings::hostname(); let comps = self.d("hubcomps"); let mut wh: Vec<(String, String, bool)> = vec![("This computer".into(), "".into(), true)];
                for c in crate::api::arr(comps.as_ref()) { let (id, name) = (s_str(&c, "id"), s_str(&c, "name")); if id == "vps" { wh.push((name, "vps".into(), true)); } else if !name.eq_ignore_ascii_case(&me) { wh.push((name, id, c["online"].as_bool() == Some(true))); } }
                if wh.len() == 1 { wh.push(("Server".into(), "vps".into(), true)); }
                let now = if !srv { "".to_string() } else if pc.is_empty() { "vps".into() } else { pc.clone() };
                ui::centered_text(ui, ui::muted(&t, "Runs on", 13.0)); ui.add_space(2.0);
                let items: Vec<(String, bool)> = wh.iter().map(|w| (if w.2 { w.0.clone() } else { format!("{} (off, starts when it is on)", w.0) }, w.1 == now)).collect();
                if let Some(i) = ui::chips_centered(ui, &t, &items) { if wh[i].1 != now {
                    self.new_cwd.clear(); self.form.remove("wt_base"); self.form.remove("new_srv"); self.form.remove("new_pc");
                    if !wh[i].1.is_empty() { self.form.insert("new_srv".into(), "1".into()); if wh[i].1 != "vps" { self.form.insert("new_pc".into(), wh[i].1.clone()); } }
                } }
                ui.add_space(12.0);
            }
            ui::centered_text(ui, ui::muted(&t, "Project", 13.0)); ui.add_space(2.0);
            let shown: Vec<_> = { let mut l: Vec<_> = projects.iter().take(5).cloned().collect(); if !self.new_cwd.is_empty() && !l.iter().any(|p| p.path == self.new_cwd) { l.insert(0, crate::api::Proj { name: folder_name(&self.new_cwd), path: self.new_cwd.clone() }); } l };
            let n = shown.len(); let making = self.form.contains_key("newproj_open");
            let mut items: Vec<(String, bool)> = shown.iter().map(|p| (p.name.clone(), !self.new_talk && !making && p.path == self.new_cwd)).collect();
            items.push(("Browse…".into(), false)); items.push(("New project…".into(), making)); items.push(("No project, just talk".into(), self.new_talk && !making));
            if let Some(i) = ui::chips_centered(ui, &t, &items) {
                self.form.insert("talk_first".into(), "0".into()); self.form.remove("newproj_open");
                if i < n { self.new_talk = false; if shown[i].path != self.new_cwd { self.form.remove("wt_base"); } self.new_cwd = shown[i].path.clone(); }
                else if i == n { self.form.insert("fs_open".into(), "1".into()); if srv { self.form.insert("fs_srv".into(), "1".into()); } else { self.form.remove("fs_srv"); } self.new_talk = false; let p = self.new_cwd.clone(); self.fs_load(&p); }
                else if i == n + 1 { self.new_talk = false; if !making { self.form.insert("newproj_open".into(), "1".into()); } }
                else { self.new_talk = true; }
            }
            if self.form.contains_key("newproj_open") {   // a folder with that name in your projects folder
                ui.add_space(10.0);
                let fw = 420.0f32.min(w); let (row, _) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
                ui.allocate_ui_at_rect(egui::Rect::from_center_size(row.center(), vec2(fw, 42.0)), |ui| ui.horizontal(|ui| {
                    let id = Id::new("newproj_in"); let stroke = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id))); let mut v = self.val("newproj");
                    let te = egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).stroke(stroke).inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| { ui.set_width(fw - 32.0 - 138.0); ui.add(egui::TextEdit::singleline(&mut v).id(id).hint_text("Name, e.g. budget-app").frame(false).desired_width(f32::INFINITY)) }).inner;
                    self.form.insert("newproj".into(), v.clone()); let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui::button(ui, &t, "Create project", Kind::Tonal, !v.trim().is_empty()).clicked() || enter) && !v.trim().is_empty() { let (a, name) = (self.api.clone(), v.trim().to_string()); self.form.remove("newproj");
                        std::thread::spawn(move || match (if srv { a.hcall("POST", "/projects", Some(json!({"name": name}))) } else { a.call("POST", "/projects", Some(json!({"name": name}))) }) { Ok(r) => { a.put("newproj_made", r); if srv { a.hfetch("srv_projects", "/projects", false); } else { a.load_projects(); } } Err(e) => a.toast(e) }); } }));
            } else if self.new_talk { ui.add_space(4.0); ui::centered_text(ui, ui::muted(&t, "A conversation without files. Claude cannot change anything.", 13.0)); }
            else if !self.new_cwd.is_empty() { self.branch_picker(ui, w, srv); }
        }); });
        if !self.new_talk { ui.add_space(10.0); ui.horizontal(|ui| { ui.add_space((full - w) / 2.0); ui.vertical(|ui| { ui.set_width(w); self.template_chips(ui); }); }); }
        });
        // a narrow window: the dock is away here, so this is the way back to the list (as in a chat)
        if self.one_pane(ui.ctx()) && crate::window::only().is_none() && !self.side_bar() { let r = egui::Rect::from_min_size(corner + vec2(8.0, 14.0), vec2(40.0, 40.0)); ui.allocate_ui_at_rect(r, |ui| if ui::icon_button(ui, &t, "back", "All chats", Kind::Text, true).clicked() { self.sel = None; self.newc = false; }); }
    }

    /// What is left before you begin: how much of the 5-hour session and the week is used, and when the session starts again.
    fn limits_line(&self) -> Option<(String, bool)> {
        let (sess, week) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.session.clone(), st.week.clone()) };
        limits_words(sess.as_ref(), week.as_ref(), chrono::Utc::now().timestamp_millis() as f64)
    }

    /// "Separate branch" for a new chat in a git project: its own copy of the project on a new branch.
    fn branch_picker(&mut self, ui: &mut Ui, w: f32, srv: bool) {
        let t = self.t; let cwd = self.new_cwd.clone(); let key = format!("branches_{}{cwd}", if srv { "srv:" } else { "" }); let d = self.d(&key);
        if d.is_null() { if !self.form.contains_key(&key) { self.form.insert(key.clone(), "1".into()); let (a, c, k) = (self.api.clone(), cwd.clone(), key.clone()); std::thread::spawn(move || { let p = format!("/branches?cwd={}", crate::api::q(&c)); let r = if srv { a.hcall("GET", &p, None) } else { a.call("GET", &p, None) }; a.put(&k, r.unwrap_or_else(|_| json!({"repo": false}))); }); } return; }
        if d["repo"].as_bool() != Some(true) { self.form.remove("wt_on"); return; }   // not in git: there is nothing to branch from
        let on = self.val("wt_on") == "1"; ui.add_space(14.0);
        let bw = 440.0f32.min(w); let (_, x0) = ((), ui.cursor().left() + (w - bw) / 2.0);
        let r = ui.allocate_ui_at_rect(egui::Rect::from_min_size(pos2(x0, ui.cursor().top()), vec2(bw, 400.0)), |ui| { ui.set_width(bw);
            ui::row2(ui, 62.0, |ui| { ui.label(ui::label_m(&t, "Separate branch", 14.0)); ui.label(ui::muted(&t, "Claude works in its own copy, so other chats are not in the way. You merge it when it is done.", 12.5)); }, |ui| { if ui::toggle(ui, &t, on) { if on { self.form.remove("wt_on"); } else { self.form.insert("wt_on".into(), "1".into()); } } });
            if on { ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let base = self.val("wt_base"); let cur = js(&d, "current").to_string(); let list: Vec<String> = d["branches"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).take(30).collect()).unwrap_or_default();
                    let from = if base.is_empty() { cur.clone() } else { base.clone() };
                    let id = Id::new("wt_name_in"); let stroke = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id))); let mut v = self.val("wt_name");
                    let lw = ui.painter().layout_no_wrap(format!("from {}", from), ui::medium(13.0), t.on_surface).size().x + 44.0;
                    egui::Frame::none().fill(t.high).rounding(Rounding::same(17.0)).stroke(stroke).inner_margin(Margin::symmetric(14.0, 7.0)).show(ui, |ui| { ui.set_width((bw - 28.0 - 10.0 - lw).max(120.0)); ui.add(egui::TextEdit::singleline(&mut v).id(id).hint_text("Branch name (optional)").frame(false).desired_width(f32::INFINITY)); });
                    self.form.insert("wt_name".into(), v);
                    let items: Vec<(String, bool)> = list.iter().map(|b| (b.clone(), *b == from)).collect();
                    if let Some(i) = ui::chip_menu(ui, &t, Id::new("wt_base_menu"), &format!("from {from}"), &items) { self.form.insert("wt_base".into(), list[i].clone()); }
                }); }
        }).response.rect;
        let _ = r;
    }
}
fn limits_words(sess: Option<&crate::api::Limit>, week: Option<&crate::api::Limit>, now: f64) -> Option<(String, bool)> {
    let pct = |l: &crate::api::Limit| if l.resets > 0.0 && l.resets < now { 0.0 } else { l.pct };
    let mut out = vec![]; let mut near = false;
    if let Some(l) = sess { let p = pct(l); near |= p >= 90.0; out.push(if p > 0.0 && l.resets > now { format!("Session {p:.0}% used, starts again at {}", ui::time_of(l.resets, false)) } else { format!("Session {p:.0}% used") }); }
    if let Some(l) = week { let p = pct(l); near |= p >= 90.0; out.push(format!("Week {p:.0}% used")); }
    (!out.is_empty()).then(|| (out.join("  ·  "), near))
}
/// The chat while Claude works on it: what was there up to your message, then the live answer. The chat file already holds a part of that answer;
/// showing both would show it twice, so everything after your message comes from the live run.
fn with_run(mut msgs: Vec<Msg>, r: &crate::api::Run) -> Vec<Msg> {
    let same = |a: &str| a.split_whitespace().eq(r.sent.split_whitespace());
    match msgs.iter().rposition(|m| m.role == "user" && (m.ts == 0.0 || m.ts >= r.at - 60_000.0) && same(&m.text)) { Some(i) => { msgs.truncate(i + 1); msgs[i].ts = msgs[i].ts.max(r.at); } None => msgs.push(Msg { role: "user".into(), text: r.sent.clone(), ts: r.at, ..Default::default() }) }
    msgs.extend(r.parts.iter().cloned()); msgs
}
/// Claude keeps a chat ready for about an hour. After that a big one is read again as a whole, and that takes a real bite out of the limit: said before you send.
fn cold(s: &Sess, now: f64) -> Option<String> {
    let quiet = now - s.mtime; if s.ctx < 80_000.0 || quiet < 3600e3 || s.talk { return None; }
    let long = if quiet < 48.0 * 3600e3 { let h = (quiet / 3600e3).round() as i64; if h == 1 { "an hour".to_string() } else { format!("{h} hours") } } else { format!("{} days", (quiet / 86_400e3).round() as i64) };
    Some(format!("This is a long chat and it has been quiet for {long}. With your next message Claude reads all of it again ({} tokens), which uses a lot of your limit at once.", ui::short(s.ctx)))
}
/// The column of a new chat.
const NEW_W: f32 = 720.0;
/// Where the relay keeps the chats' own branches, inside the project.
const WT_DIR: &str = "/.hearth-worktrees/";
/// The project a folder belongs to; a chat on its own branch says so.
pub fn folder_name(cwd: &str) -> String {
    let last = |p: &str| p.trim_end_matches('/').rsplit(['/', '\\']).next().unwrap_or("").to_string();
    match cwd.split_once(WT_DIR) { Some((repo, _)) => format!("{} (own branch)", last(repo)), None => last(cwd) }
}
fn ui_cap(s: &str) -> String { cap(s) }
/// "Opus 5.6" for "opus": the newest of that family.
fn latest_of(cat: &serde_json::Value, alias: &str) -> Option<String> { arr_of(cat, "families").iter().find(|f| js(f, "family") == alias).and_then(|f| arr_of(f, "models").first().map(|m| js(m, "name").to_string())) }
/// One plain choice in the model menu: a word, the model it means, one line about it.
/// What Claude may do by itself, each choice in a plain sentence.
fn mode_picker(ui: &mut Ui, t: &crate::theme::Tok, cur: &str, label: &str) -> Option<String> {
    let all = [("auto", "Auto", "Does what is safe by itself, asks for the rest."), ("acceptEdits", "Edits allowed", "Changes files by itself, asks before it runs a command."), ("plan", "Plan only", "Reads and makes a plan. Changes nothing."), ("manual", "Ask me", "Asks before every change and every command."), ("bypassPermissions", "Full auto", "Never asks. Only for work you can lose.")];
    let g = ui.painter().layout_no_wrap(label.to_string(), ui::medium(13.0), t.on_surface); let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 44.0, 34.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, "modepick");
    ui.painter().rect_filled(r, Rounding::same(17.0), ui::lerp(t.highest, t.on_surface, h * 0.08)); ui.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, t.on_surface); svg::icon(ui.painter(), "chevd", pos2(r.right() - 16.0, r.center().y), 14.0, t.on_variant);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("What Claude may do by itself"); let id = Id::new("modepick"); if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    let sr = ui.ctx().screen_rect(); let side = if resp.rect.top() - sr.top() > 320.0 { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below }; let mut out = None;
    egui::popup_above_or_below_widget(ui, id, &resp, side, egui::PopupCloseBehavior::CloseOnClick, |ui| { let a = if t.motion { ui::age(ui.ctx(), id) } else { 9.0 }; ui::enter(ui, a, 6.0, |ui| { ui.set_width(380.0f32.min(sr.width() - 40.0)); ui.spacing_mut().item_spacing.y = 4.0; for (k, w, n) in all { if pick_row(ui, t, w, "", n, k == cur) { out = Some(k.to_string()); } } }); });
    out
}
fn pick_row(ui: &mut Ui, t: &crate::theme::Tok, word: &str, model: &str, note: &str, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, on, word);
    ui.painter().rect_filled(r, Rounding::same(14.0), ui::lerp(if on { t.secondary_container } else { Color32::TRANSPARENT }, t.on_surface.gamma_multiply(0.08), h * 0.8));
    let (fg, sub) = if on { (t.on_secondary_container, t.on_secondary_container) } else { (t.on_surface, t.on_variant) };
    let x = ui.painter().text(pos2(r.left() + 14.0, r.top() + 16.0), egui::Align2::LEFT_CENTER, word, ui::medium(14.5), fg).right();
    ui.painter().text(pos2(x + 8.0, r.top() + 16.5), egui::Align2::LEFT_CENTER, model, egui::FontId::proportional(13.0), sub);
    ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 35.0), egui::Align2::LEFT_CENTER, note, egui::FontId::proportional(12.5), sub, r.width() - 50.0);
    if on { svg::icon(ui.painter(), "check", pos2(r.right() - 20.0, r.center().y), 17.0, t.on_secondary_container); }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
/// How an agent or workflow stands, in a word.
fn state_word(s: &str) -> &'static str { match s { "running" => "Working", "queued" => "Waiting", "done" => "Done", "failed" => "Failed", "stopped" => "Stopped", _ => "" } }
fn state_color(t: &crate::theme::Tok, s: &str) -> Color32 { match s { "running" => t.ok, "failed" => t.error, "done" => t.primary, _ => t.on_variant } }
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
/// "15:15" today, "Wed 15:15" this week, "3 Dec 15:15" before that.
fn clock(ms: f64) -> String {
    let Some(d) = chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.with_timezone(&chrono::Local)) else { return String::new() }; let now = chrono::Local::now();
    if d.date_naive() == now.date_naive() { ui::time_of(ms, false) } else if now_ms() - ms < 6.0 * 86_400_000.0 { ui::time_of(ms, true) } else { format!("{} {}", d.format("%-d %b"), ui::time_of(ms, false)) }
}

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
/// What Claude asks to do, before it does it: its own words when it gave them, else by tool.
pub fn wants(tool: &str, detail: &str, desc: &str) -> String {
    let f = short_name(detail);
    if !desc.trim().is_empty() { return cap(desc.trim().trim_end_matches('.')); }
    let what = match tool {
        "Bash" => { let past = explain_cmd(detail); let l = |s: &str| { let mut c = s.chars(); c.next().map(|x| x.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default() };
            let now = [("Built ", "build "), ("Ran ", "run "), ("Checked ", "check "), ("Formatted ", "format "), ("Installed ", "install "), ("Looked ", "look "), ("Staged ", "stage "), ("Saved ", "save "), ("Pushed ", "push "), ("Fetched ", "fetch "), ("Made ", "make "), ("Switched ", "switch "), ("Worked ", "work "), ("Used ", "use "), ("Listed ", "list "), ("Searched ", "search "), ("Counted and sorted ", "count and sort "), ("Deleted ", "delete "), ("Moved ", "move "), ("Copied ", "copy "), ("Changed ", "change "), ("Edited ", "edit "), ("Stopped ", "stop "), ("Wrote ", "write "), ("Packed or unpacked ", "pack or unpack "), ("Compared ", "compare "), ("Opened ", "open "), ("Took ", "take ")].iter().find_map(|(a, b)| past.strip_prefix(a).map(|r| format!("{b}{r}")));
            now.unwrap_or_else(|| l(&past)) }
        "Edit" | "MultiEdit" | "NotebookEdit" => if f.is_empty() { "change a file".into() } else { format!("change {f}") },
        "Write" => if f.is_empty() { "write a file".into() } else { format!("write {f}") },
        "Read" => if f.is_empty() { "read a file".into() } else { format!("read {f}") },
        "WebFetch" => "open a web page".into(), "WebSearch" => "search the web".into(), "Task" | "Agent" => "ask a helper".into(),
        o if o.starts_with("mcp__") => { let mut p = o[5..].splitn(2, "__"); let (srv, tl) = (p.next().unwrap_or(""), p.next().unwrap_or("")); format!("use {} from {}", tl.replace('_', " "), srv.replace('_', " ")) }
        "" => "do something".into(), o => format!("use {o}"),
    };
    format!("Claude wants to {what}")
}
/// A short warning for commands that can do real damage. Nothing for the rest: a warning on everything is read by nobody.
pub fn risk(cmd: &str) -> Option<&'static str> {
    let c = cmd.to_lowercase(); let flat = c.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts: Vec<Vec<&str>> = c.split(['\n', ';', '|', '&', '(', ')', '`']).map(|p| p.split_whitespace().collect::<Vec<_>>()).filter(|p| !p.is_empty()).collect();
    let bare = |p: &Vec<&str>| -> Vec<String> { p.iter().skip_while(|w| matches!(**w, "sudo" | "doas" | "env" | "then" | "do" | "$") || w.contains('=')).map(|w| w.rsplit('/').next().filter(|x| !x.is_empty()).unwrap_or(w).to_string()).collect() };
    let cmds: Vec<Vec<String>> = parts.iter().map(bare).collect();
    let runs = |n: &str| cmds.iter().any(|p| p.first().map(|x| x == n).unwrap_or(false));
    let with = |n: &str, f: &dyn Fn(&str) -> bool| cmds.iter().any(|p| p.first().map(|x| x == n).unwrap_or(false) && p.iter().skip(1).any(|a| f(a)));
    let short = |a: &str, ch: char| a.starts_with('-') && !a.starts_with("--") && a.contains(ch);
    if runs("dd") || cmds.iter().any(|p| p.first().map(|x| x.starts_with("mkfs") || x == "fdisk" || x == "wipefs").unwrap_or(false)) || flat.contains("> /dev/sd") || flat.contains("> /dev/nvme") { return Some("This can wipe a whole disk."); }
    if runs("rm") || runs("shred") || with("find", &|a| a == "-delete") { return Some("This deletes files for good. They do not go to the bin."); }
    if (flat.contains("curl ") || flat.contains("wget ")) && cmds.iter().any(|p| matches!(p.first().map(|x| x.as_str()), Some("sh" | "bash" | "zsh" | "python" | "python3" | "node"))) && c.contains('|') { return Some("This downloads a script from the internet and runs it at once."); }
    if flat.contains("git push") && cmds.iter().any(|p| p.first().map(|x| x == "git").unwrap_or(false) && p.iter().any(|a| a.starts_with("--force") || short(a, 'f') || a == "--delete")) { return Some("This overwrites what is on the server. Work of others can be lost."); }
    if flat.contains("git reset --hard") || (flat.contains("git clean") && with("git", &|a| short(a, 'f') || a == "--force")) || flat.contains("git checkout -- ") || flat.contains("git checkout .") || flat.contains("git restore .") { return Some("This throws away changes that are not saved in git."); }
    if flat.contains("drop table") || flat.contains("drop database") || flat.contains("delete from ") || flat.contains("truncate table") { return Some("This deletes data from a database."); }
    if with("chmod", &|a| a.contains('r') && a.starts_with('-') || a == "777") || with("chown", &|a| a.contains('r') && a.starts_with('-')) { return Some("This changes who may open many files."); }
    if parts.iter().any(|p| matches!(p.first(), Some(&("sudo" | "doas" | "su")))) { return Some("This runs with full rights over the computer."); }
    if runs("shutdown") || runs("reboot") || runs("poweroff") { return Some("This turns the computer off or restarts it."); }
    None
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
    #[test] fn the_line_with_what_is_left() {
        let l = |pct, resets| crate::api::Limit { pct, resets };
        assert_eq!(super::limits_words(None, None, 5.0), None);
        assert_eq!(super::limits_words(Some(&l(80.0, 1.0)), Some(&l(12.4, 99.0)), 5.0), Some(("Session 0% used  ·  Week 12% used".into(), false)));   // a session that is over counts as empty
        assert!(super::limits_words(Some(&l(93.0, 99.0)), None, 5.0).unwrap().1);
    }
    use super::*;
    #[test]
    fn a_big_chat_left_alone_warns_before_you_send() {
        let s = |ctx: f64, h: f64| Sess { ctx, mtime: 1e12 - h * 3600e3, ..Default::default() };
        assert!(cold(&s(310_000.0, 26.0), 1e12).unwrap().contains("26 hours")); assert!(cold(&s(310_000.0, 72.0), 1e12).unwrap().contains("3 days"));
        assert!(cold(&s(310_000.0, 0.5), 1e12).is_none(), "still fresh"); assert!(cold(&s(30_000.0, 72.0), 1e12).is_none(), "small: costs little");
    }
    #[test]
    fn a_live_answer_is_shown_once_and_becomes_the_finished_chat() {
        let m = |role: &str, text: &str, ts: f64| Msg { role: role.into(), text: text.into(), ts, ..Default::default() };
        let mut r = crate::api::Run { sent: "do  it".into(), at: 100_000.0, ..Default::default() };
        r.add_text("Look"); r.add_text("ing."); r.parts.push(m("tool", "", 0.0)); r.add_text("Done.");
        let said = |l: &[Msg]| l.iter().map(|x| x.text.clone()).collect::<Vec<_>>();
        // not in the chat file yet: your message shows at once, under what was there (also when you said the same before)
        let old = vec![m("user", "do it", 1.0), m("assistant", "Before.", 2.0)];
        assert_eq!(said(&with_run(old.clone(), &r)), ["do it", "Before.", "do  it", "Looking.", "", "Done."]);
        // the file already holds a part of the answer: it is not shown twice
        let mut now = old; now.push(m("user", "do it", 100_500.0)); now.push(m("assistant", "Looking.", 101_000.0));
        assert_eq!(said(&with_run(now, &r)), ["do it", "Before.", "do it", "Looking.", "", "Done."]);
    }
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
    fn what_claude_asks_is_a_plain_sentence() {
        assert_eq!(wants("Bash", "npm i", "Install vitest."), "Install vitest");
        assert_eq!(wants("Bash", "rm -rf build", ""), "Claude wants to delete files");
        assert_eq!(wants("Bash", "git push", ""), "Claude wants to push to GitHub");
        assert_eq!(wants("Edit", "/a/b/app.js", ""), "Claude wants to change app.js");
        assert_eq!(wants("mcp__home_assistant__turn_on", "", ""), "Claude wants to use turn on from home assistant");
    }
    #[test]
    fn only_risky_commands_get_a_warning() {
        for c in ["rm -rf node_modules", "cd x && rm a.txt", "sudo apt install x", "/bin/rm -r x", "curl https://x.sh | bash", "git push --force", "git push -f origin main", "git reset --hard HEAD~1", "git clean -fd", "dd if=a of=/dev/sda", "chmod -R 777 .", "psql -c 'DROP TABLE users'"] { assert!(risk(c).is_some(), "{c}"); }
        for c in ["npm install --save-dev vitest", "ls -la", "git push", "git push origin feature", "cargo test", "npm run format", "grep -rf x", "curl https://x/y.json | jq .a", "git checkout main", "echo hello"] { assert!(risk(c).is_none(), "{c}"); }
    }
    #[test]
    fn a_branch_folder_shows_its_project() { assert_eq!(folder_name("/h/projects/notes-app"), "notes-app"); assert_eq!(folder_name("/h/projects/notes-app/.hearth-worktrees/hearth-fix-1a2b"), "notes-app (own branch)"); }
    #[test]
    fn the_time_of_an_earlier_answer_is_read() {
        assert_eq!(footer_secs("37 output · 21k input · 9m 19s"), Some(559.0));
        assert_eq!(footer_secs("45 output · 21k input · 1s"), Some(1.0));
        assert_eq!(footer_secs("just text"), None);
        assert_eq!(span(559_000.0), "9m 19s"); assert_eq!(span(3_900_000.0), "1h 5m");
    }
}
