//! Things the web-based app has that were missing here: the slash menu, search inside chats, drafts, shortcuts, "what changed" with undo,
//! a phone asking to connect, a project arriving, message templates and the "what is new" window.
use crate::api::{arr, b, n, s};
use crate::app::{App, Tab};
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, Id, Layout, Margin, RichText, Rounding, Sense, Ui};
use serde_json::{json, Value};

impl App {
    // ───────── keyboard ─────────
    /// Ctrl+K: the chat search. Ctrl+1 to 4: Chats, Home, History, Settings.
    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        // Ctrl and +, - or 0: the size of everything, kept for the next time (egui's own zoom forgets it)
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let step = ctx.input(|i| { if !i.modifiers.command { return None; } let k = |k| i.num_presses(k) as i64; let d = k(egui::Key::Plus) + k(egui::Key::Equals) - k(egui::Key::Minus); if d != 0 { Some(d) } else if i.key_pressed(egui::Key::Num0) { Some(0) } else { None } });
        if let Some(d) = step { let now = self.setting("textScale").as_f64().unwrap_or(1.0); let v = if d == 0 { 1.0 } else { ((now * 10.0).round() + d as f64).clamp(8.0, 16.0) / 10.0 }; if v != now { self.set_setting("textScale", serde_json::json!(v)); } self.api.toast(&format!("Text size {:.0}%", v * 100.0)); }
        let (k, n1, n2, n3, n4) = ctx.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::K), i.modifiers.command && i.key_pressed(egui::Key::Num1), i.modifiers.command && i.key_pressed(egui::Key::Num2), i.modifiers.command && i.key_pressed(egui::Key::Num3), i.modifiers.command && i.key_pressed(egui::Key::Num4)));
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) { let here = self.tab == Tab::Chats && self.sel.is_some() && !self.newc; if here && !self.form.contains_key("find") { self.form.insert("find".into(), String::new()); ctx.memory_mut(|m| m.request_focus(Id::new("find_in"))); } else { self.form.remove("find"); self.tab = Tab::Chats; ctx.memory_mut(|m| m.request_focus(Id::new("chatsearch"))); } }
        if crate::window::only().is_some() { return; }   // the places and the list are in the first window
        for (hit, to) in [(n1, Tab::Chats), (n2, Tab::Home), (n3, Tab::History), (n4, Tab::Settings)] { if hit { self.go_to(ctx, to); } }
        if k { let on = self.val("pal_open").is_empty(); if on { self.form.insert("pal_open".into(), "1".into()); self.form.remove("pal_q"); } else { self.form.remove("pal_open"); } }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) { let c = self.new_cwd.clone(); self.fresh_chat(&c); }
        self.palette(ctx);
    }

    /// The whole chat as Markdown, saved in Downloads.
    pub fn export_chat_md(&self, id: &str, ctx: &egui::Context) {
        let (st, title) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.msgs.get(id).cloned().unwrap_or_default(), st.sessions.iter().find(|s| s.id == id).map(|s| s.title.clone()).unwrap_or_default()) };
        let mut out = format!("# {}\n\n", if title.is_empty() { "Chat" } else { &title });
        for m in st.iter().filter(|x| x.role == "user" || x.role == "assistant") { out.push_str(&format!("**{}**\n\n{}\n\n---\n\n", if m.role == "user" { "You" } else { "Claude" }, m.text)); }
        let slug: String = title.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().split('-').filter(|x| !x.is_empty()).take(8).collect::<Vec<_>>().join("-");
        let name = format!("{}.md", if slug.is_empty() { "chat".to_string() } else { slug });
        let dir = hearth_relay::util::home().join("Downloads"); let _ = std::fs::create_dir_all(&dir);
        let ok = std::fs::write(dir.join(&name), &out).is_ok(); ctx.copy_text(out);
        self.api.toast(if ok { format!("{name} saved in Downloads, and its text copied.") } else { "Copied the chat as Markdown.".to_string() });
    }

    /// Ctrl+K: type to find an action or a chat, Enter does it, Esc closes.
    fn palette(&mut self, ctx: &egui::Context) {
        if self.val("pal_open").is_empty() { return; }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.form.remove("pal_open"); return; }
        let t = self.t; let mut q = self.val("pal_q"); let ql = q.to_lowercase();
        let mut items: Vec<(String, String)> = vec![("act:new".into(), "New chat".into()), ("act:chats".into(), "Go to Chats".into()), ("act:home".into(), "Go to Home".into()), ("act:history".into(), "Go to History".into()), ("act:settings".into(), "Go to Settings".into()), ("act:search".into(), "Search inside all chats".into()), ("act:panel".into(), "Show or hide the plan and details".into())];
        if let Some(id) = self.sel.clone() { items.push((format!("md:{id}"), "Save this chat as Markdown".into())); items.push((format!("copy:{id}"), "Copy this conversation".into())); }
        items.push(("act:keys".into(), "Show keyboard shortcuts".into()));
        { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); for s in st.sessions.iter().take(60) { items.push((format!("chat:{}", s.id), format!("Chat: {}", if s.title.is_empty() { "Untitled" } else { &s.title }))); } }
        let hits: Vec<(String, String)> = items.into_iter().filter(|x| ql.split_whitespace().all(|w| x.1.to_lowercase().contains(w))).take(9).collect();
        let sel = self.val("pal_i").parse::<usize>().unwrap_or(0).min(hits.len().saturating_sub(1));
        let (down, up, enter) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter)));
        let sel = if down { (sel + 1).min(hits.len().saturating_sub(1)) } else if up { sel.saturating_sub(1) } else { sel };
        self.form.insert("pal_i".into(), sel.to_string());
        let mut chosen: Option<String> = enter.then(|| hits.get(sel).map(|x| x.0.clone())).flatten();
        let scr = ctx.screen_rect();
        egui::Area::new(Id::new("palveil")).order(egui::Order::Foreground).fixed_pos(scr.min).show(ctx, |ui| { let (_, r) = ui.allocate_exact_size(scr.size(), Sense::click()); ui.painter().rect_filled(scr, Rounding::ZERO, Color32::from_black_alpha(90)); if r.clicked() { chosen = Some("close".into()); } });
        egui::Area::new(Id::new("palette")).order(egui::Order::Tooltip).anchor(Align2::CENTER_TOP, vec2(0.0, 90.0)).show(ctx, |ui| {
            egui::Frame::none().fill(t.container).rounding(Rounding::same(22.0)).inner_margin(Margin::same(12.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 30.0, spread: 0.0, color: Color32::from_black_alpha(90) }).show(ui, |ui| {
                ui.set_width(scr.width().min(560.0) - 24.0);
                let te = ui.add(egui::TextEdit::singleline(&mut q).id(Id::new("palin")).hint_text("Type a command or a chat name").desired_width(f32::INFINITY).frame(false).font(egui::FontId::proportional(16.0)));
                te.request_focus(); ui.add_space(6.0);
                if hits.is_empty() { ui.label(ui::muted(&t, "Nothing matches.", 13.0)); }
                for (i, (key, label)) in hits.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                    ui.painter().rect_filled(r, Rounding::same(12.0), if i == sel { t.secondary_container } else if resp.hovered() { t.on_surface.gamma_multiply(0.08) } else { Color32::TRANSPARENT });
                    ui::fit_text(ui.painter(), pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, label, ui::medium(13.5), t.on_surface, r.width() - 24.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { chosen = Some(key.clone()); }
                }
            });
        });
        if q != self.val("pal_q") { self.form.insert("pal_q".into(), q); self.form.insert("pal_i".into(), "0".into()); }
        let Some(c) = chosen else { return }; self.form.remove("pal_open");
        match c.split_once(':') {
            Some(("chat", id)) => { self.tab = Tab::Chats; self.open(id); }
            Some(("md", id)) => self.export_chat_md(id, ctx),
            Some(("copy", id)) => { let txt: String = self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.get(id).map(|m| m.iter().filter(|x| x.role == "user" || x.role == "assistant").map(|x| format!("{}: {}", if x.role == "user" { "You" } else { "Claude" }, x.text)).collect::<Vec<_>>().join("\n\n")).unwrap_or_default(); ctx.copy_text(txt); self.api.toast("Conversation copied.".to_string()); }
            Some(("act", "new")) => { let cw = self.new_cwd.clone(); self.fresh_chat(&cw); }
            Some(("act", "chats")) => self.tab = Tab::Chats, Some(("act", "home")) => self.tab = Tab::Home, Some(("act", "history")) => self.tab = Tab::History, Some(("act", "settings")) => self.tab = Tab::Settings,
            Some(("act", "search")) => { self.tab = Tab::Chats; ctx.memory_mut(|m| m.request_focus(Id::new("chatsearch"))); }
            Some(("act", "panel")) => self.panel = !self.panel,
            Some(("act", "keys")) => self.api.toast("Ctrl+K commands · Ctrl+F search chats · Ctrl+N new chat · Ctrl+1 to 4 switch tab · Enter send · Shift+Enter new line".to_string()),
            _ => {}
        }
    }

    // ───────── slash menu ─────────
    /// While you type "/…" at the start of a message: the commands (Claude's own, your skills and the ones of this project).
    pub fn slash_menu(&mut self, ctx: &egui::Context, anchor: egui::Rect, cwd: &str) {
        let text = self.composer.clone(); let Some(q) = text.strip_prefix('/') else { return }; if q.contains(char::is_whitespace) { return; }
        let key = format!("cmds_{cwd}");
        let list = self.d(&key);
        if list.is_null() && !self.form.contains_key(&key) { self.form.insert(key.clone(), "1".into()); let (a, c, k) = (self.api.clone(), cwd.to_string(), key.clone()); std::thread::spawn(move || { let r = a.call("GET", &format!("/commands?cwd={}", c.replace('%', "%25").replace(' ', "%20").replace('&', "%26")), None); a.put(&k, r.unwrap_or(json!([]))); }); }
        let mut items: Vec<(String, String)> = vec![("clear".into(), "Start a fresh chat in this project".into()), ("plan".into(), "Make a plan with every task, then start".into())];
        for c in arr(&list) { let nm = s(&c, "name"); if !nm.is_empty() && !items.iter().any(|x| x.0 == nm) { items.push((nm, s(&c, "desc"))); } }
        let ql = q.to_lowercase(); let hits: Vec<&(String, String)> = items.iter().filter(|x| x.0.to_lowercase().contains(&ql)).take(8).collect();
        if hits.is_empty() { return; }
        let t = self.t; let mut chosen: Option<String> = None;
        egui::Area::new(Id::new("slashmenu")).order(egui::Order::Foreground).pivot(Align2::LEFT_BOTTOM).fixed_pos(pos2(anchor.left(), anchor.top() - 8.0)).show(ctx, |ui| {
            egui::Frame::none().fill(t.container).rounding(Rounding::same(18.0)).inner_margin(Margin::same(8.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 6.0), blur: 20.0, spread: 0.0, color: Color32::from_black_alpha(90) }).show(ui, |ui| {
                ui.set_width(anchor.width().min(520.0) - 16.0);
                for (i, (name, desc)) in hits.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, i == 0, name);
                    ui.painter().rect_filled(r, Rounding::same(12.0), ui::lerp(if i == 0 { t.secondary_container } else { Color32::TRANSPARENT }, t.on_surface.gamma_multiply(0.08), h));
                    ui.painter().text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, format!("/{name}"), ui::medium(13.5), t.on_surface);
                    ui::fit_text(ui.painter(), pos2(r.left() + 130.0, r.center().y), Align2::LEFT_CENTER, desc, egui::FontId::proportional(12.0), t.on_variant, r.width() - 140.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { chosen = Some(name.clone()); }
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) { chosen = hits.first().map(|x| x.0.clone()); }
        if let Some(c) = chosen { if c == "clear" { self.composer.clear(); self.fresh_chat(cwd); } else { self.composer = format!("/{c} "); } ctx.memory_mut(|m| m.request_focus(Id::new("composer_in"))); }
    }
    /// /clear: a new chat in the same project (the old chat stays in the list).
    pub fn fresh_chat(&mut self, cwd: &str) { self.fresh_prefs(); self.form.remove("new_where"); self.form.remove("find"); self.tab = Tab::Chats; self.move_draft("new"); self.newc = true; self.following = false; self.sel = None; self.new_cwd = cwd.to_string(); self.new_talk = false; *self.api.watch.lock().unwrap_or_else(|e| e.into_inner()) = String::new(); }

    // ───────── search inside chats ─────────
    /// The chats whose words match (not only their titles), as rows under the list. Looks a moment after you stop typing.
    pub fn search_hits(&mut self, q: &str) -> Vec<Value> {
        if q.chars().count() < 2 { return vec![]; }
        if self.val("csq") != q { self.form.insert("csq".into(), q.to_string()); self.form.insert("csq_at".into(), self.app_t0.elapsed().as_secs_f32().to_string()); }
        let age = self.app_t0.elapsed().as_secs_f32() - self.val("csq_at").parse::<f32>().unwrap_or(0.0);
        if age > 0.4 && self.val("csq_done") != q { self.form.insert("csq_done".into(), q.to_string()); let (a, qq) = (self.api.clone(), q.to_string()); std::thread::spawn(move || { let r = a.call("GET", &format!("/search?q={}", qq.replace('%', "%25").replace(' ', "%20").replace('&', "%26").replace('#', "%23")), None); a.put("csearch", json!({"q": qq, "results": r.map(|v| v.get("results").cloned().unwrap_or(v)).unwrap_or(json!([]))})); }); }
        else if age <= 0.4 { self.api_ctx_wake(); }
        let d = self.d("csearch"); if s(&d, "q") == q { arr(&d["results"]) } else { vec![] }
    }
    fn api_ctx_wake(&self) { self.api.ctx.request_repaint_after(std::time::Duration::from_millis(150)); }

    // ───────── what changed, and undo ─────────
    pub fn changes_card(&mut self, ui: &mut Ui, id: &str, busy: bool) {
        let t = self.t; let key = format!("changes_{id}"); let ch = self.d(&key);
        let last = self.val(&format!("{key}_at")).parse::<f32>().unwrap_or(-99.0); let now = self.app_t0.elapsed().as_secs_f32();
        if now - last > 12.0 { self.form.insert(format!("{key}_at"), now.to_string()); let (a, i, k) = (self.api.clone(), id.to_string(), key.clone()); std::thread::spawn(move || { let r = a.call("GET", &format!("/sessions/{i}/changes"), None); a.put(&k, r.unwrap_or(json!({"git": false}))); }); }
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "What changed", 13.5).color(t.on_variant)); ui.add_space(6.0);
            if ch.is_null() { ui.label(ui::muted(&t, "Looking…", 12.5)); return; }
            if !b(&ch, "git") { ui.label(ui::muted(&t, "This project is not in git, so there is nothing to compare.", 12.5)); }
            else { let files = arr(&ch["files"]);
                if files.is_empty() { ui.label(ui::muted(&t, "Nothing has changed since the last save.", 12.5)); }
                for f in files.iter().take(14) { ui.horizontal(|ui| { let st = s(f, "status"); let c = match st.as_str() { "new" => t.ok, "deleted" => t.error, _ => t.primary }; ui::dot(ui, c, 7.0); ui::fit_text(ui.painter(), pos2(ui.cursor().left() + 2.0, ui.cursor().center().y), Align2::LEFT_CENTER, "", egui::FontId::proportional(1.0), c, 1.0); ui.label(RichText::new(s(f, "path")).size(12.0).color(t.on_surface)); ui.label(ui::muted(&t, &st, 11.0)); }); }
                if files.len() > 14 { ui.label(ui::muted(&t, &format!("and {} more", files.len() - 14), 11.5)); } }
            ui.add_space(8.0);
            let ak = format!("undo_ask_{id}");
            if self.form.contains_key(&ak) { ui.label(RichText::new("Put the project back the way it was before Claude's last run? A copy of how it is now is kept.").size(12.0).color(t.on_surface)); ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui::button(ui, &t, "Undo it", Kind::Filled, !busy).clicked() { let (a, i) = (self.api.clone(), id.to_string()); self.form.remove(&ak); std::thread::spawn(move || match a.call("POST", &format!("/sessions/{i}/undo"), Some(json!({}))) { Ok(_) => a.toast("Done. The project is back the way it was."), Err(e) => a.toast(e) }); }
                    if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&ak); } });
                if busy { ui.label(ui::muted(&t, "Stop Claude first.", 11.5)); } }
            else if ui::button(ui, &t, "Undo Claude's last run", Kind::Outlined, true).clicked() { self.form.insert(ak, "1".into()); }
        });
    }

    // ───────── cards in the corner ─────────
    /// Where they stand: above the dock; above the message box when a chat has the whole (narrow) window; next to the side bar.
    fn corner_at(&self, ctx: &egui::Context) -> egui::Vec2 {
        if let Some(d) = self.dock.over { vec2(d.left(), d.top() - 12.0 - ctx.screen_rect().bottom()) } else if self.side_bar() { vec2(106.0, -18.0) } else { vec2(12.0, -150.0) }
    }
    /// A phone asking to connect, a project made on the server, and the "what is new" window.
    pub fn corner_cards(&mut self, ctx: &egui::Context) {
        let t = self.t;
        let pr = self.d("pairreq"); let pend = arr(&pr);
        let sync = self.d("sync"); let proj: Vec<String> = arr(&sync["pending"]).iter().filter_map(|x| x.as_str().map(|v| v.to_string()).or_else(|| x.get("name").and_then(|n| n.as_str()).map(|v| v.to_string()))).collect();
        let show_proj = !proj.is_empty() && self.val("proj_later").is_empty();
        let gone = self.d("deleted"); let gone_id = if chrono::Utc::now().timestamp_millis() as f64 - n(&gone, "at") < 9000.0 { s(&gone, "id") } else { String::new() };
        if pend.is_empty() && !show_proj && gone_id.is_empty() { return; }
        egui::Area::new(Id::new("cornercards")).order(egui::Order::Foreground).anchor(Align2::LEFT_BOTTOM, self.corner_at(ctx)).show(ctx, |ui| {
            ui.set_width(340.0); ui.spacing_mut().item_spacing.y = 10.0;
            let card = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| { egui::Frame::none().fill(t.container).rounding(Rounding::same(24.0)).inner_margin(Margin::same(18.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 6.0), blur: 24.0, spread: 0.0, color: Color32::from_black_alpha(90) }).show(ui, |ui| { ui.set_width(304.0); f(ui); }); };
            if !gone_id.is_empty() { ui.ctx().request_repaint_after(std::time::Duration::from_secs(1)); let id = gone_id.clone(); card(ui, &mut |ui| { ui.horizontal(|ui| { ui.label(RichText::new("Chat deleted.").size(14.5).color(t.on_surface)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui::button(ui, &t, "Undo", Kind::Tonal, true).clicked() { self.api.put("deleted", Value::Null); self.api.trash(id.clone(), true); } }); }); }); }
            if let Some(r) = pend.first() { let id = s(r, "id");
                card(ui, &mut |ui| {
                    ui.horizontal(|ui| { let (rr, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); svg::icon(ui.painter(), "smartphone", rr.center(), 22.0, t.primary); ui.label(RichText::new(format!("{} wants to connect", s(r, "name"))).font(ui::medium(15.5)).color(t.on_surface)); });
                    ui.label(ui::muted(&t, &format!("A phone on your Wi-Fi ({}) is asking to use Hearth with this computer. Only accept if it is yours.", s(r, "ip")), 12.5)); ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::button(ui, &t, "Accept", Kind::Filled, true).clicked() { let (a, i) = (self.api.clone(), id.clone()); std::thread::spawn(move || { let _ = a.call("POST", "/pair/decision", Some(json!({"id": i, "accept": true}))); a.put("pairreq", json!([])); a.toast("Phone connected"); }); }
                        if ui::button(ui, &t, "Decline", Kind::Outlined, true).clicked() { let (a, i) = (self.api.clone(), id.clone()); std::thread::spawn(move || { let _ = a.call("POST", "/pair/decision", Some(json!({"id": i, "accept": false}))); a.put("pairreq", json!([])); }); }
                    });
                });
            }
            if show_proj { card(ui, &mut |ui| {
                ui.horizontal(|ui| { let (rr, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); svg::icon(ui.painter(), "folder", rr.center(), 22.0, t.primary); ui.label(RichText::new("A project was made on your server").font(ui::medium(15.5)).color(t.on_surface)); });
                ui.label(ui::muted(&t, &format!("{} {} waiting to be installed on this computer.", proj.iter().take(3).cloned().collect::<Vec<_>>().join(", "), if proj.len() == 1 { "is" } else { "are" }), 12.5)); ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::button(ui, &t, "Install", Kind::Filled, true).clicked() { let a = self.api.clone(); std::thread::spawn(move || { match a.call("POST", "/sync/projects/accept", Some(json!({"all": true}))) { Ok(_) => a.toast("Installing. It appears in your projects folder."), Err(e) => a.toast(e) } a.hfetch("sync", "/sync/status", true); }); }
                    if ui::button(ui, &t, "Later", Kind::Outlined, true).clicked() { self.form.insert("proj_later".into(), "1".into()); }
                }); }); }
        });
    }

    /// After an update: one window with what changed in every version since the last one you saw.
    pub fn patch_notes(&mut self, ctx: &egui::Context) {
        let cur = env!("CARGO_PKG_VERSION"); let seen = self.setting("seenVersion").as_str().unwrap_or("").to_string();
        let vn = |v: &str| { let mut p = v.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) };
        if seen.is_empty() { self.set_setting("seenVersion", json!(cur)); return; }
        if vn(&seen) >= vn(cur) { return; }
        let notes = self.d("relnotes");
        if notes.is_null() { if self.val("relnotes_asked").is_empty() { self.form.insert("relnotes_asked".into(), "1".into()); self.api.release_notes(); } return; }
        let list: Vec<Value> = arr(&notes).into_iter().filter(|r| { let v = vn(&s(r, "tag_name")); v > vn(&seen) && v <= vn(cur) }).collect();
        if list.is_empty() { self.set_setting("seenVersion", json!(cur)); return; }
        let t = self.t; let sr = ctx.screen_rect(); let mut close = false;
        egui::Area::new(Id::new("notes_scrim")).order(egui::Order::Foreground).fixed_pos(sr.min).show(ctx, |ui| { let (r, _) = ui.allocate_exact_size(sr.size(), Sense::click()); ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(120)); });
        egui::Area::new(Id::new("notes_box")).order(egui::Order::Tooltip).pivot(Align2::CENTER_CENTER).fixed_pos(sr.center()).show(ctx, |ui| {
            egui::Frame::none().fill(t.container).rounding(Rounding::same(28.0)).inner_margin(Margin::same(24.0)).shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: Color32::from_black_alpha(110) }).show(ui, |ui| {
                ui.set_width(540.0f32.min(sr.width() - 80.0));
                ui.label(RichText::new(format!("Hearth is now {cur}")).font(ui::medium(20.0)).color(t.on_surface)); ui.label(ui::muted(&t, "What changed since you last looked:", 13.0)); ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height((sr.height() - 240.0).clamp(160.0, 420.0)).auto_shrink([false, true]).show(ui, |ui| {
                    for r in &list { ui.label(ui::label_m(&t, &s(r, "tag_name"), 14.0).color(t.primary)); ui.add_space(2.0); crate::md::render(ui, &s(r, "body").chars().take(3000).collect::<String>(), &t); ui.add_space(12.0); } });
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui::button(ui, &t, "Got it", Kind::Filled, true).clicked() { close = true; } });
            });
        });
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.set_setting("seenVersion", json!(cur)); }
    }

    // ───────── message templates (chips on a new chat) ─────────
    pub fn template_chips(&mut self, ui: &mut Ui) {
        let t = self.t; let tpl = self.d("templates");
        if tpl.is_null() && self.val("tpl_asked").is_empty() { self.form.insert("tpl_asked".into(), "1".into()); let a = self.api.clone(); std::thread::spawn(move || a.hfetch("templates", "/templates", false)); }
        let list = arr(&tpl["templates"]);
        if list.is_empty() && self.composer.trim().is_empty() { return; }
        let save = !self.composer.trim().is_empty() && !self.new_talk; let open = !self.val("tpl_save").is_empty(); let k = list.len().min(8);
        let mut items: Vec<(String, bool)> = list.iter().take(8).map(|x| (s(x, "name"), false)).collect(); if save { items.push(("Save as template…".into(), open)); }
        if let Some(i) = ui::chips_centered(ui, &t, &items) { if i < k { self.composer = s(&list[i], "text"); } else if open { self.form.remove("tpl_save"); } else { self.form.insert("tpl_save".into(), "1".into()); } }
        if save && open { ui.add_space(8.0); let full = ui.available_width(); let (row, _) = ui.allocate_exact_size(vec2(full, 42.0), Sense::hover());
            ui.allocate_ui_at_rect(egui::Rect::from_center_size(row.center(), vec2(300.0f32.min(full), 42.0)), |ui| ui.horizontal(|ui| { let mut nm = self.val("tpl_name"); let id = Id::new("tpl_in"); let st = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id)));
                egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).stroke(st).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(&mut nm).id(id).hint_text("Name of the template").frame(false).desired_width(180.0)); }); self.form.insert("tpl_name".into(), nm.clone());
                if ui::button(ui, &t, "Save", Kind::Tonal, !nm.trim().is_empty()).clicked() { let (a, name, text) = (self.api.clone(), nm.trim().to_string(), self.composer.clone()); self.form.remove("tpl_save"); self.form.remove("tpl_name");
                    std::thread::spawn(move || { match a.hcall("POST", "/templates", Some(json!({"add": {"name": name, "text": text}}))) { Ok(v) => { a.put("templates", v); a.toast("Template saved."); } Err(e) => a.toast(e) } }); } })); }
        let _ = (n, R_L);
    }
}
