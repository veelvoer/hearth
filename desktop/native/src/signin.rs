//! "Claude is not logged in": the card that helps, in a new chat and above the message box.
use crate::api::s;
use crate::app::App;
use crate::theme::R_L;
use crate::ui::{self, Kind};
use eframe::egui::{self, Id, Margin, RichText, Rounding, Ui};
use serde_json::{json, Value};

impl App {
    /// Asks now and then how Claude stands on this computer (or on the server): often while something is going on, else once in half a minute.
    fn claude_state(&mut self, srv: bool) -> std::sync::Arc<Value> {
        let key = if srv { "claude_srv" } else { "claude_here" }; let d = self.d(key); let now = self.app_t0.elapsed().as_secs_f32();
        let busy = !matches!(s(&d, "state").as_str(), "" | "done" | "failed"); let failed = self.sel.is_some() && !self.newc; let every = if busy { 1.5 } else if failed { 5.0 } else if !s(&d, "need").is_empty() { 6.0 } else { 30.0 };
        let last = self.val(&format!("{key}_at")).parse::<f32>().unwrap_or(-99.0);
        if now - last > every { self.form.insert(format!("{key}_at"), now.to_string()); let a = self.api.clone(); std::thread::spawn(move || a.hfetch(key, "/claude/login", !srv)); }
        d
    }
    fn claude_do(&self, srv: bool, path: &'static str, body: Value) {
        let (a, key) = (self.api.clone(), if srv { "claude_srv" } else { "claude_here" });
        std::thread::spawn(move || match if srv { a.hcall("POST", path, Some(body)) } else { a.call("POST", path, Some(body)) } {
            Ok(v) => { if srv && s(&v, "state") == "waiting" { crate::settings::open_url(&s(&v, "url")); } if s(&v, "state") == "done" && s(&v, "need").is_empty() { a.toast("Claude is ready."); } a.put(key, v); }
            Err(e) => a.toast(e) });
    }
    /// The server has an older Hearth than this app: some things then do not work, and nobody would know why.
    pub fn old_server_card(&mut self, ui: &mut Ui) -> bool {
        let h = self.d("hubver"); let v = s(&h, "version"); let mine = env!("CARGO_PKG_VERSION"); let today = chrono::Local::now().format("%F").to_string();
        if v.is_empty() || h["can"].as_bool() != Some(true) || crate::settings::vnum(&v) >= crate::settings::vnum(mine) || self.setting("oldServerLater").as_str() == Some(&today) { return false; }
        let t = self.t; let name = self.machines().into_iter().find(|m| m["secure"].as_bool() == Some(true)).map(|m| s(&m, "name")).unwrap_or_else(|| "Your server".into()); let asked = !self.val("hub_updating").is_empty();
        egui::Frame::none().fill(t.high).rounding(Rounding::same(R_L)).inner_margin(Margin::same(18.0)).show(ui, |ui| { ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("{name} has an older Hearth")).font(ui::medium(17.0)).color(t.on_surface)); ui.add_space(4.0);
            ui.add(egui::Label::new(ui::muted(&t, &if asked { "It is updating and starts again in a moment.".to_string() } else { format!("It runs {v}, this app is {mine}. New things only work there after an update. Your chats stay as they are.") }, 13.5)).wrap());
            if !asked { ui.add_space(10.0); ui.horizontal(|ui| { if ui::button(ui, &t, "Update the server", Kind::Filled, true).clicked() { self.form.insert("hub_updating".into(), "1".into()); self.api.update_server(); } if ui::button(ui, &t, "Later", Kind::Text, true).clicked() { self.set_setting("oldServerLater", json!(today.clone())); } }); }
        });
        ui.add_space(12.0); true
    }
    /// Shows nothing when Claude can work. Returns whether it stands there.
    pub fn claude_card(&mut self, ui: &mut Ui, srv: bool) -> bool {
        let d = self.claude_state(srv); let need = s(&d, "need"); if need.is_empty() { return false; }
        let t = self.t; let (state, err, url) = (s(&d, "state"), s(&d, "error"), s(&d, "url")); let place = if srv { format!("on {}", s(&d, "name")) } else { "on this computer".into() };
        egui::Frame::none().fill(t.secondary_container).rounding(Rounding::same(R_L)).inner_margin(Margin::same(18.0)).show(ui, |ui| { ui.set_width(ui.available_width());
            let ink = t.on_secondary_container; let line = |ui: &mut Ui, x: &str| { ui.add(egui::Label::new(RichText::new(x).size(13.5).color(ink)).wrap()); };
            if need == "install" {
                ui.label(RichText::new(format!("Claude Code is not {place} yet")).font(ui::medium(17.0)).color(ink)); ui.add_space(4.0);
                if state == "busy" { ui.horizontal(|ui| { ui::spinner(ui, &t, 18.0); line(ui, "Installing. This takes a minute or two."); }); return; }
                line(ui, "Hearth works with Claude Code, the program of Anthropic. It is free to install; you use it with your Claude plan."); if state == "failed" { ui.add_space(4.0); ui.label(RichText::new(&err).size(13.0).color(t.error)); }
                ui.add_space(10.0); if ui::button(ui, &t, if state == "failed" { "Try again" } else { "Install Claude Code" }, Kind::Filled, true).on_hover_text("Runs Anthropic's own installer").clicked() { self.claude_do(srv, "/claude/install", json!({})); }
                return;
            }
            ui.label(RichText::new(format!("Claude is not logged in {place}")).font(ui::medium(17.0)).color(ink)); ui.add_space(4.0);
            match state.as_str() {
                "waiting" | "checking" => {
                    line(ui, if srv { "Log in on the page that opened in your browser. Then copy the code it gives you and paste it here." } else { "Log in on the page that opened in your browser. Hearth goes on by itself. If the page gives you a code, paste it here." }); ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let id = Id::new("claude_code_in"); let mut v = self.val("claude_code"); let st = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id)));
                        egui::Frame::none().fill(t.high).rounding(Rounding::same(20.0)).stroke(st).inner_margin(Margin::symmetric(16.0, 10.0)).show(ui, |ui| { ui.set_width((ui.available_width() - 330.0).clamp(120.0, 340.0)); ui.add(egui::TextEdit::singleline(&mut v).id(id).hint_text("Code from the page").password(true).frame(false).desired_width(f32::INFINITY)); });
                        let can = !v.trim().is_empty() && state != "checking"; if ui::button(ui, &t, if state == "checking" { "Checking…" } else { "Log in" }, Kind::Filled, can).clicked() { self.claude_do(srv, "/claude/login", json!({"code": v.trim()})); v.clear(); }
                        self.form.insert("claude_code".into(), v);
                        if ui::button(ui, &t, "Open the page", Kind::Outlined, !url.is_empty()).clicked() { crate::settings::open_url(&url); }
                        if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.claude_do(srv, "/claude/login", json!({"cancel": true})); }
                    });
                }
                "starting" => { ui.horizontal(|ui| { ui::spinner(ui, &t, 18.0); line(ui, "Opening the page…"); }); }
                _ => {
                    line(ui, "Log in with your Claude account to start. You do this once."); if state == "failed" { ui.add_space(4.0); ui.label(RichText::new(&err).size(13.0).color(t.error)); }
                    ui.add_space(10.0); if ui::button(ui, &t, if state == "failed" { "Try again" } else { "Log in to Claude" }, Kind::Filled, true).clicked() { self.claude_do(srv, "/claude/login", json!({"here": !srv})); }
                }
            }
        });
        ui.add_space(12.0); true
    }
}
