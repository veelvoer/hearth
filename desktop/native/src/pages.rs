//! Home, History and Settings.
use crate::api::{self, Limit};
use crate::app::App;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Color32, Id, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Ui};
use serde_json::{json, Value};

fn now_ms() -> f64 { chrono::Utc::now().timestamp_millis() as f64 }
/// How far ahead (+) or under (-) the even pace a limit is, in percent points.
fn pace(l: &Limit, window_ms: f64) -> f64 { let left = (l.resets - now_ms()).max(0.0); let used_t = (1.0 - left / window_ms).clamp(0.0, 1.0) * 100.0; l.pct - used_t }
fn pace_word(d: f64) -> &'static str { if d > 5.0 { "Using it fast" } else if d < -5.0 { "Plenty left" } else { "Just about enough" } }

fn row(ui: &mut Ui, t: &crate::theme::Tok, k: &str, v: &str) { ui.add_space(4.0); ui.horizontal(|ui| { ui.label(ui::muted(t, k, 13.0)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(v).size(13.0).color(t.on_surface))); }); }
/// A rounded text field in the surface tones.
fn field(ui: &mut Ui, t: &crate::theme::Tok, text: &mut String, hint: &str) {
    egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(text).hint_text(hint).frame(false).desired_width(f32::INFINITY)); });
}

pub fn page<R>(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui) -> R) {
    let avail = ui.available_width(); let w = (avail - 32.0).min(if id == "settings" { 760.0 } else if id == "home" { 1100.0 } else { 980.0 });
    let mut sa = ScrollArea::vertical().id_source(id).auto_shrink([false, false]); if let Some(v) = ui.ctx().data(|d| d.get_temp::<f32>(Id::new("test_scroll"))) { if ui.ctx().input(|i| i.time) < 6.0 { sa = sa.vertical_scroll_offset(v); } }   // only set by the test views
    sa.show(ui, |ui| {
        ui.horizontal(|ui| { ui.add_space(if id == "settings" { 8.0 } else { (avail - w) / 2.0 }); ui.vertical(|ui| { ui.set_width(w); ui.add_space(20.0); f(ui); ui.add_space(28.0); }); });
    });
}

impl App {
    pub fn history_page(&mut self, ui: &mut Ui) {
        let t = self.t;
        let sessions = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.clone();
        page(ui, "history", |ui| {
            ui.label(RichText::new("History").font(ui::medium(36.0)).color(t.on_surface)); ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| { for (i, n) in ["All", "This week", "Costliest", "Pinned"].iter().enumerate() { if ui::chip(ui, &t, n, self.hist_filter == i).clicked() { self.hist_filter = i; } } });
            ui.add_space(4.0);
            let hid = Id::new("histsearch"); let hs = ui::focus_ring(ui, &t, hid, ui.memory(|m| m.has_focus(hid)));
            egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).stroke(hs).inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(&mut self.hist_search).id(hid).hint_text("Search").frame(false).desired_width(f32::INFINITY)); });
            ui.add_space(4.0); ui.label(ui::muted(&t, "Included in your plan. The amounts are what the API would cost.", 13.0));
            ui.add_space(8.0);
            let q = self.hist_search.to_lowercase(); let mut open = None;
            let mut any = false; let week = now_ms() - 7.0 * 86_400_000.0;
            let mut list: Vec<&api::Sess> = sessions.iter().filter(|s| match self.hist_filter { 1 => s.mtime >= week, 3 => s.pinned, _ => true } && (q.is_empty() || s.title.to_lowercase().contains(&q) || s.cwd.to_lowercase().contains(&q))).collect();
            if self.hist_filter == 2 { list.sort_by(|a, b| b.cost.total_cmp(&a.cost)); } else { list.sort_by(|a, b| b.mtime.total_cmp(&a.mtime)); }
            for s in list {
                any = true;
                let k = ui.ctx().data_mut(|d| { let n = d.get_temp::<usize>(egui::Id::new("row_i")).unwrap_or(0); d.insert_temp(egui::Id::new("row_i"), n + 1); n });
                let age = if t.motion { ui::page_age(ui.ctx()) } else { 9.0 };
                ui::enter(ui, 0.05 + k.min(12) as f32 * 0.03, age, 22.0, |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                let (h, _, _) = ui::state(ui, &resp, false, &s.id);
                ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h));
                ui::ripple(ui, &resp, r, t.on_surface.gamma_multiply(0.12), &t);
                let w = r.width() - 140.0;
                ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 18.0), egui::Align2::LEFT_CENTER, if s.title.is_empty() { "New chat" } else { &s.title }, ui::medium(14.0), t.on_surface, w);
                let what: Vec<String> = [if s.talk { "Talk".to_string() } else { crate::chats::folder_name(&s.cwd) }, if s.model.is_empty() { String::new() } else { crate::chats::pretty_model(&s.model) }, ui::ago_long(s.mtime)].into_iter().filter(|x| !x.is_empty()).collect();
                ui::fit_text(ui.painter(), pos2(r.left() + 14.0, r.top() + 39.0), egui::Align2::LEFT_CENTER, &what.join(" · "), egui::FontId::proportional(12.5), t.on_variant, w);
                ui.painter().text(pos2(r.right() - 14.0, r.top() + 18.0), egui::Align2::RIGHT_CENTER, crate::home::money(s.cost), ui::medium(13.5), t.on_surface);
                ui.painter().text(pos2(r.right() - 14.0, r.top() + 39.0), egui::Align2::RIGHT_CENTER, format!("{} tokens", ui::short(s.tokens)), egui::FontId::proportional(12.5), t.on_variant);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { open = Some(s.id.clone()); }
                });
            }
            if !any { ui.add_space(30.0); ui.vertical_centered(|ui| ui.label(ui::muted(&t, "Nothing here yet.", 13.0))); }
            if let Some(id) = open { self.tab = crate::app::Tab::Chats; self.open(&id); }
        });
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

