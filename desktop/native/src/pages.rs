//! Home, History and Settings.
use crate::api::{self, Limit};
use crate::app::App;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Color32, Id, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Ui};
use serde_json::{json, Value};

const INSET: f32 = 104.0;
fn now_ms() -> f64 { chrono::Utc::now().timestamp_millis() as f64 }
/// How far ahead (+) or under (-) the even pace a limit is, in percent points.
fn pace(l: &Limit, window_ms: f64) -> f64 { let left = (l.resets - now_ms()).max(0.0); let used_t = (1.0 - left / window_ms).clamp(0.0, 1.0) * 100.0; l.pct - used_t }
fn pace_word(d: f64) -> &'static str { if d > 5.0 { "Ahead of pace" } else if d < -5.0 { "Under pace" } else { "On pace" } }

fn row(ui: &mut Ui, t: &crate::theme::Tok, k: &str, v: &str) { ui.add_space(4.0); ui.horizontal(|ui| { ui.label(ui::muted(t, k, 13.0)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(v).size(13.0).color(t.on_surface))); }); }
/// A rounded text field in the surface tones.
fn field(ui: &mut Ui, t: &crate::theme::Tok, text: &mut String, hint: &str) {
    egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(text).hint_text(hint).frame(false).desired_width(f32::INFINITY)); });
}

fn page<R>(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui) -> R) {
    let avail = ui.available_width(); let w = (avail - 32.0).min(if id == "settings" { 760.0 } else { 980.0 });
    ScrollArea::vertical().id_source(id).auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| { ui.add_space(if id == "settings" { 8.0 } else { (avail - w) / 2.0 }); ui.vertical(|ui| { ui.set_width(w); ui.add_space(20.0); f(ui); ui.add_space(INSET + 16.0); }); });
    });
}

impl App {
    pub fn home_page(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (sess, week, plan, days, cost, sessions) = { let st = self.st.lock().unwrap(); (st.session.clone(), st.week.clone(), st.plan_name.clone(), st.days.clone(), st.total_cost, st.sessions.clone()) };
        let stats = self.st.lock().unwrap().data.get("stats").cloned().unwrap_or(Value::Null);
        page(ui, "home", |ui| {
            let h = chrono::Local::now().format("%H").to_string().parse::<u32>().unwrap_or(12);
            ui.label(RichText::new(if h < 12 { "Good morning" } else if h < 18 { "Good afternoon" } else { "Good evening" }).font(ui::medium(28.0)).color(t.on_surface));
            ui.label(ui::muted(&t, &if plan.is_empty() { "Your Claude usage".into() } else { format!("Your Claude usage · {plan}") }, 13.0));
            ui.add_space(14.0);
            ui.columns(2, |c| {
                for (i, (name, l, win)) in [("Session", &sess, 5.0 * 3600e3), ("Week", &week, 7.0 * 86400e3)].into_iter().enumerate() {
                    ui::card(&mut c[i], &t, t.container, R_L, 18.0, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(ui::label_m(&t, name, 14.0));
                        match l { Some(l) => {
                            ui.vertical_centered(|ui| ui::ring(ui, &t, Id::new(("ring", name)), l.pct, 170.0));
                            let d = pace(l, win);
                            ui.horizontal_wrapped(|ui| { ui::chip(ui, &t, pace_word(d), d.abs() <= 5.0); ui::chip(ui, &t, &format!("resets in {}", ui::dur(l.resets)), false); }); }
                          None => { ui.add_space(20.0); ui.label(ui::muted(&t, "No data yet. It shows after the first chat.", 13.0)); } }
                    });
                }
            });
            ui.add_space(12.0);
            let tiles = [("Chats", sessions.len().to_string()), ("Working now", sessions.iter().filter(|s| s.busy).count().to_string()), ("Tokens (30d)", ui::short(days.iter().map(|d| d.tokens).sum())), ("Cost (30d)", format!("€{:.2}", cost))];
            ui.columns(4, |c| for (i, (k, v)) in tiles.iter().enumerate() { ui::card(&mut c[i], &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::muted(&t, k, 12.0)); ui.label(RichText::new(v).font(ui::medium(22.0)).color(t.on_surface)); }); });
            ui.add_space(12.0);
            ui::card(ui, &t, t.container, R_L, 18.0, |ui| {
                ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, "Tokens per day", 14.0)); ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
                let max = days.iter().map(|d| d.tokens).fold(1.0, f64::max); let n = days.len().max(1) as f32; let bw = r.width() / n;
                for (i, d) in days.iter().enumerate() { let hh = (d.tokens / max) as f32 * r.height(); let x = r.left() + i as f32 * bw;
                    ui.painter().rect_filled(egui::Rect::from_min_max(pos2(x + 2.0, r.bottom() - hh.max(2.0)), pos2(x + bw - 2.0, r.bottom())), Rounding::same(4.0), t.primary); }
                if days.is_empty() { ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "No data yet", egui::FontId::proportional(13.0), t.on_variant); }
            });
            let recap = self.st.lock().unwrap().data.get("recap").cloned().unwrap_or(Value::Null);
            if recap.is_object() && !api::b(&recap, "empty") { ui.add_space(12.0); ui::card(ui, &t, t.primary_container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, "Your week", 14.0).color(t.on_primary_container)); ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| { for (k, v) in [("prompts", api::n(&recap, "prompts").to_string()), ("chats", api::n(&recap, "sessions").to_string()), ("tokens", ui::short(api::n(&recap, "tokens"))), ("day streak", api::n(&recap, "streak").to_string()), ("favorite", api::s(&recap, "favorite"))] {
                    ui.vertical(|ui| { ui.set_min_width(110.0); ui.label(RichText::new(v).font(ui::medium(20.0)).color(t.on_primary_container)); ui.label(RichText::new(k).size(12.0).color(t.on_primary_container.gamma_multiply(0.75))); }); } });
            }); }
            let plan_d = self.st.lock().unwrap().data.get("weekplan").cloned().unwrap_or(Value::Null);
            if let Some(segs) = plan_d["segs"].as_array().filter(|x| !x.is_empty()) { ui.add_space(12.0); ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, "Week plan", 14.0));
                ui.label(ui::muted(&t, &format!("{}% used · {}% left this week", api::n(&plan_d, "used"), api::n(&plan_d, "left")), 12.5)); ui.add_space(8.0);
                let (r0, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover()); let r = egui::Rect::from_min_size(r0.min, vec2(r0.width(), 18.0));
                let wdays = api::arr(&plan_d["days"]);
                let total: f64 = segs.iter().map(|g| api::n(g, "w")).sum::<f64>().max(0.001); let mut x = r.left();
                for (gi, g) in segs.iter().enumerate() { let w = (api::n(g, "w") / total) as f32 * r.width(); let seg = egui::Rect::from_min_size(pos2(x + 1.0, r.top()), vec2((w - 2.0).max(1.0), r.height()));
                    ui.painter().rect_filled(seg, Rounding::same(6.0), t.highest);
                    let f = api::n(g, "f").max(0.001); let u = (api::n(g, "used") / f).clamp(0.0, 1.0) as f32;
                    if u > 0.0 { ui.painter().rect_filled(egui::Rect::from_min_size(seg.min, vec2(seg.width() * u, seg.height())), Rounding::same(6.0), t.primary); }
                    if let Some(d) = wdays.get(gi) { ui.painter().text(pos2(x + w / 2.0, r.bottom() + 12.0), egui::Align2::CENTER_CENTER, api::s(d, "name"), egui::FontId::proportional(11.5), t.on_variant); }
                    x += w; }
            }); }
            for (title, key) in [("Models", "models"), ("Tools", "tools")] {
                let mut items: Vec<(String, f64)> = stats[key].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()).unwrap_or_default();
                items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap()); items.truncate(6);
                if items.is_empty() { continue; }
                ui.add_space(12.0); ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, title, 14.0)); ui.add_space(6.0);
                    let max = items[0].1.max(1.0);
                    for (k, v) in &items { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(130.0, 20.0), Sense::hover()); ui::fit_text(ui.painter(), pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, k, egui::FontId::proportional(12.5), t.on_variant, 124.0);
                        let w = (ui.available_width() - 70.0).max(20.0); let (b, _) = ui.allocate_exact_size(vec2(w, 10.0), Sense::hover());
                        ui.painter().rect_filled(b, Rounding::same(5.0), t.highest); ui.painter().rect_filled(egui::Rect::from_min_size(b.min, vec2(b.width() * (*v / max) as f32, b.height())), Rounding::same(5.0), t.primary);
                        ui.label(RichText::new(ui::short(*v)).size(12.0).color(t.on_surface)); }); } });
            }
            let projs: Vec<Value> = api::arr(&stats["projects"]).into_iter().take(6).collect();
            if !projs.is_empty() { ui.add_space(12.0); ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, "Projects", 14.0)); ui.add_space(6.0);
                let max = projs.iter().map(|p| api::n(p, "tokens")).fold(1.0, f64::max);
                for p in &projs { ui.horizontal(|ui| { let name = api::s(p, "cwd"); let name = name.rsplit('/').next().unwrap_or("").to_string();
                    let (r, _) = ui.allocate_exact_size(vec2(130.0, 20.0), Sense::hover()); ui::fit_text(ui.painter(), pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(12.5), t.on_variant, 124.0);
                    let w = (ui.available_width() - 70.0).max(20.0); let (b, _) = ui.allocate_exact_size(vec2(w, 10.0), Sense::hover());
                    ui.painter().rect_filled(b, Rounding::same(5.0), t.highest); ui.painter().rect_filled(egui::Rect::from_min_size(b.min, vec2(b.width() * (api::n(p, "tokens") / max) as f32, b.height())), Rounding::same(5.0), t.primary);
                    ui.label(RichText::new(ui::short(api::n(p, "tokens"))).size(12.0).color(t.on_surface)); }); } }); }
        });
    }

    pub fn history_page(&mut self, ui: &mut Ui) {
        let t = self.t;
        let sessions = self.st.lock().unwrap().sessions.clone();
        page(ui, "history", |ui| {
            ui.label(RichText::new("History").font(ui::medium(28.0)).color(t.on_surface)); ui.add_space(10.0);
            ui.horizontal(|ui| { for (i, n) in ["All", "Code", "Talk", "Pinned"].iter().enumerate() { if ui::chip(ui, &t, n, self.hist_filter == i).clicked() { self.hist_filter = i; } } });
            egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).inner_margin(Margin::symmetric(14.0, 6.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(&mut self.hist_search).hint_text("Search").frame(false).desired_width(f32::INFINITY)); });
            ui.add_space(8.0);
            let q = self.hist_search.to_lowercase(); let mut open = None;
            let mut any = false;
            for s in sessions.iter().filter(|s| match self.hist_filter { 1 => !s.talk, 2 => s.talk, 3 => s.pinned, _ => true } && (q.is_empty() || s.title.to_lowercase().contains(&q))) {
                any = true;
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                let (h, _, _) = ui::state(ui, &resp, false, &s.id);
                ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h));
                let w = r.width() - 100.0;
                ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 18.0), egui::Align2::LEFT_CENTER, if s.title.is_empty() { "New chat" } else { &s.title }, ui::medium(14.0), t.on_surface, w);
                ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 39.0), egui::Align2::LEFT_CENTER, &format!("{} · {} tokens", ui::ago(s.mtime), ui::short(s.tokens)), egui::FontId::proportional(12.0), t.on_variant, w);
                ui.painter().text(pos2(r.right() - 14.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("€{:.2}", s.cost), egui::FontId::proportional(12.5), t.on_variant);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { open = Some(s.id.clone()); }
            }
            if !any { ui.add_space(30.0); ui.vertical_centered(|ui| ui.label(ui::muted(&t, "Nothing here yet.", 13.0))); }
            if let Some(id) = open { self.tab = crate::app::Tab::Chats; self.open(&id); }
        });
    }

    fn switch(&self, ui: &mut Ui, title: &str, sub: &str, on: bool) -> bool {
        let t = self.t; let mut flip = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.set_width(ui.available_width() - 70.0); ui.label(ui::label_m(&t, title, 13.5)); ui.label(ui::muted(&t, sub, 12.0)); });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(52.0, 32.0), Sense::click());
                let a = ui.ctx().animate_bool_with_time(resp.id, on, if t.motion { 0.18 } else { 0.0 });
                ui.painter().rect_filled(r, Rounding::same(16.0), ui::lerp(t.highest, t.primary, a));
                ui.painter().circle_filled(pos2(r.left() + 16.0 + 20.0 * a, r.center().y), 8.0 + 4.0 * a, ui::lerp(t.outline, t.on_primary, a));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { flip = true; }
            });
        });
        flip
    }

    pub fn settings_page(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (safety, status, version, linked, online) = { let st = self.st.lock().unwrap(); (st.safety.clone(), st.data.get("status").cloned().unwrap_or(Value::Null), st.version.clone(), st.linked.clone(), st.online) };
        let full = ui.max_rect();
        let nav = egui::Rect::from_min_max(full.min + vec2(12.0, 12.0), pos2(full.min.x + 230.0, full.max.y - INSET));
        let body = egui::Rect::from_min_max(pos2(nav.max.x + 12.0, full.min.y), pos2(full.max.x, full.max.y));
        ui.allocate_ui_at_rect(nav, |ui| {
            ui.label(RichText::new("Settings").font(ui::medium(22.0)).color(t.on_surface)); ui.add_space(8.0);
            for p in ["Devices", "Sync", "Appearance", "Notifications", "Server", "Keys and permissions", "About"] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                let on = self.set_page == p; let (h, _, a) = ui::state(ui, &resp, on, p);
                ui.painter().rect_filled(r, Rounding::same(22.0), ui::lerp(ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h), t.secondary_container, a));
                ui.painter().text(pos2(r.left() + 18.0, r.center().y), egui::Align2::LEFT_CENTER, p, ui::medium(13.5), ui::lerp(t.on_surface, t.on_secondary_container, a));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.set_page = p.to_string(); }
            }
        });
        ui.allocate_ui_at_rect(body, |ui| page(ui, "settings", |ui| {
            ui.label(RichText::new(self.set_page.clone()).font(ui::medium(22.0)).color(t.on_surface)); ui.add_space(10.0);
            let (data_sync, comps, opts) = { let st = self.st.lock().unwrap(); (st.data.get("sync").cloned().unwrap_or(Value::Null), st.data.get("computers").cloned().unwrap_or(Value::Null), st.data.get("opts").cloned().unwrap_or(Value::Null)) };
            match self.set_page.as_str() {
                "Devices" => {
                    ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                        ui.label(ui::label_m(&t, "This computer", 14.0));
                        ui.label(ui::muted(&t, &format!("{} · Hearth {}", if online { "Server online" } else { "Server unreachable" }, if version.is_empty() { api::s(&status, "version") } else { version.clone() }), 12.5));
                        for c in api::arr(&comps) { ui.add_space(6.0); ui.horizontal(|ui| { ui::dot(ui, if api::b(&c, "online") { t.ok } else { t.outline }, 8.0); ui.label(RichText::new(api::s(&c, "name")).color(t.on_surface)); ui.label(ui::muted(&t, &api::s(&c, "kind"), 12.0)); }); }
                    });
                    ui.add_space(10.0);
                    ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                        ui.label(ui::label_m(&t, "Connect to a server", 14.0));
                        if !linked.is_empty() { ui.label(ui::muted(&t, &format!("Linked to {linked}"), 12.5)); }
                        ui.add_space(6.0);
                        field(ui, &t, &mut self.pair_addr, "Server address"); ui.add_space(6.0); field(ui, &t, &mut self.pair_code, "Pairing code");
                        ui.add_space(10.0);
                        if ui::button(ui, &t, "Connect", Kind::Filled, !self.pair_addr.trim().is_empty() && !self.pair_code.trim().is_empty() && !self.pairing).clicked() { self.pair(); }
                    });
                }
                "Sync" => { ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                    let on = api::b(&data_sync, "linked");
                    ui.label(ui::label_m(&t, if on { "Synced with your server" } else { "Not connected to a server" }, 14.0));
                    if on { let last = &data_sync["last"];
                        row(ui, &t, "Last sync", &if last["at"].is_number() { ui::ago(api::n(last, "at")) + " ago" } else { "never".into() });
                        row(ui, &t, "Chats on this computer", &api::n(&data_sync, "localChats").to_string());
                        row(ui, &t, "Waiting to send", &api::n(&data_sync, "waiting").to_string());
                        row(ui, &t, "Files", &api::n(&data_sync["files"]["last"], "files").to_string()); }
                    else { ui.label(ui::muted(&t, "Connect under Devices to keep chats on all your devices.", 13.0)); }
                }); }
                "Appearance" => {
                    ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                        ui.label(ui::label_m(&t, "Theme", 14.0)); ui.add_space(4.0);
                        ui.horizontal(|ui| { let cur = self.setting("theme").as_str().unwrap_or("system").to_string();
                            for (k, n) in [("system", "System"), ("dark", "Dark"), ("light", "Light")] { if ui::chip(ui, &t, n, cur == k).clicked() { self.set_setting("theme", json!(k)); } } });
                        ui.add_space(12.0); ui.label(ui::label_m(&t, "Colors", 14.0)); ui.add_space(4.0);
                        ui.horizontal(|ui| { let cur = self.setting("palette").as_str().unwrap_or("system").to_string();
                            for (k, n) in [("system", "From the desktop"), ("custom", "Own accent")] { if ui::chip(ui, &t, n, cur == k).clicked() { self.set_setting("palette", json!(k)); } } });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| { let cur = self.setting("customAccent").as_str().unwrap_or("").to_lowercase();
                            for hx in ["#2E9A4E", "#3B82F6", "#8B5CF6", "#EC4899", "#EF4444", "#F59E0B", "#14B8A6"] {
                                let c = crate::theme::hex(hx).unwrap_or(t.primary); let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                                ui.painter().circle_filled(r.center(), 14.0, c);
                                if cur == hx.to_lowercase() { ui.painter().circle_stroke(r.center(), 17.0, egui::Stroke::new(2.0, t.on_surface)); }
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.set_setting("customAccent", json!(hx)); self.set_setting("palette", json!("custom")); } } });
                        ui.add_space(12.0);
                        let mo = self.setting("motion").as_bool().unwrap_or(true);
                        if self.switch(ui, "Motion", "Animations and transitions", mo) { self.set_setting("motion", json!(!mo)); }
                    });
                }
                "Notifications" => { ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                    let on = self.setting("notify").as_bool().unwrap_or(true);
                    if self.switch(ui, "Desktop notifications", "When Claude is done or needs your OK and the window is in the background", on) { self.set_setting("notify", json!(!on)); }
                }); }
                "Server" => { ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                    row(ui, &t, "Version", &api::s(&status, "version")); row(ui, &t, "Build", &api::s(&status, "build")); row(ui, &t, "Chats working", &api::n(&status, "listeners").to_string());
                    ui.add_space(10.0);
                    let ac = api::b(&opts, "autoContinue");
                    if self.switch(ui, "Continue after a limit", "Claude carries on by itself when a usage limit resets", ac) { self.api.set_opts(json!({"autoContinue": !ac})); }
                }); }
                "Keys and permissions" => {
                    ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width());
                        let plans = api::b(&safety, "plans");
                        if self.switch(ui, "Plan with every task", "Claude lists the steps it will take", plans) { self.api.set_safety(json!({"plans": !plans})); }
                        ui.add_space(10.0);
                        let imp = api::b(&safety, "improve");
                        if self.switch(ui, "Improve my messages", "Offer a better wording before sending", imp) { self.api.set_safety(json!({"improve": !imp})); }
                        ui.add_space(10.0);
                        let k = &safety["apiKey"];
                        row(ui, &t, "Anthropic API key", &if api::b(k, "set") { format!("set, ends in {}", api::s(k, "ends")) } else { "not set".into() });
                    });
                }
                _ => { ui::card(ui, &t, t.container, R_L, 18.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, "Hearth Native", 15.0)); ui.label(ui::muted(&t, &format!("Version {}", env!("CARGO_PKG_VERSION")), 12.5)); }); }
            }
        }));
    }

    pub fn pair(&mut self) {
        self.pairing = true;
        let (addr, code, dir, api) = (self.pair_addr.trim().to_string(), self.pair_code.split_whitespace().collect::<String>(), self.dir.clone(), self.api.clone());
        std::thread::spawn(move || {
            let host = addr.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
            let base = if addr.starts_with("http://") { format!("http://{host}") } else { format!("https://{host}") };
            match ureq::post(&format!("{base}/pair")).timeout(std::time::Duration::from_secs(15)).send_json(json!({"code": code})) {
                Ok(resp) => { let j: Value = resp.into_json().unwrap_or(json!({})); let token = api::s(&j, "token");
                    if token.is_empty() { api.toast("The server did not give a key. Check the code."); }
                    else { let link = json!({"url": base, "name": api::s(&j, "name"), "token": token}); match std::fs::write(dir.join("link.json"), link.to_string()) { Ok(_) => api.toast("Connected. Your chats arrive in a few seconds."), Err(e) => api.toast(format!("Could not save the link: {e}")) } } }
                Err(ureq::Error::Status(403, _)) => api.toast("That code is wrong or ran out. Ask the server for a new one."),
                Err(_) => api.toast(format!("Could not reach {host}. Check the address and your internet.")),
            }
        });
        self.pairing = false;
    }
}

