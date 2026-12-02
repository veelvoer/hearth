//! Settings → Phone mods: the mods of the Hearth phone app. They live on the server (the phone reads them there) and change the accent,
//! the colours, the text size, dark or light, the corners and the animations of the phone.
use crate::api::{arr, b, s};
use crate::app::App;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Color32, Margin, RichText, Rounding, Ui};
use serde_json::{json, Value};

/// (label, id, the lines of the phone section)
const PRESETS: [(&str, &str, &str); 7] = [
    ("Always dark", "phone-dark", "theme: dark"), ("Always light", "phone-light", "theme: light"), ("Bigger text", "phone-bigger-text", "text-scale: 1.15"),
    ("Round corners", "phone-round", "corners: round"), ("Sharp corners", "phone-sharp", "corners: sharp"), ("No animations", "phone-still", "animations: off"), ("Smaller text", "phone-small-text", "text-scale: 0.9"),
];
const ACCENTS: [(&str, &str); 5] = [("#C15F3C", "Clay"), ("#3A86E8", "Blue"), ("#2E9A4E", "Green"), ("#8E3FA8", "Purple"), ("#6B8299", "Slate")];

fn mod_text(id: &str, name: &str, lines: &str) -> String { format!("---\nid: {id}\nname: {name}\ndescription: Made in Hearth Native\nversion: 1\nauthor:\n---\n=== phone ===\n{lines}\n") }
fn summary(m: &Value) -> String { m["phone"].as_object().map(|o| o.iter().map(|(k, v)| format!("{k} {}", v.as_str().map(|x| x.to_string()).unwrap_or_else(|| if let Some(bv) = v.as_bool() { if bv { "on".into() } else { "off".into() } } else { v.to_string() }))).collect::<Vec<_>>().join(" · ")).unwrap_or_default() }

impl App {
    /// Adds a phone mod made from a few lines, switched on at once (an older one with the same id is replaced).
    fn phone_quick(&self, id: &str, name: &str, lines: &str) {
        let (a, id, text) = (self.api.clone(), id.to_string(), mod_text(id, name, lines));
        std::thread::spawn(move || {
            let _ = a.hcall("POST", "/mods", Some(json!({"id": id, "delete": true})));
            match a.hcall("POST", "/mods", Some(json!({"import": text}))) { Ok(_) => { let _ = a.hcall("POST", "/mods", Some(json!({"id": id, "enabled": true}))); a.toast("Added. The phone picks it up when you open it."); } Err(e) => a.toast(e) }
            a.hfetch("phonemods", "/mods?full=1", false);
        });
    }
    fn phone_post(&self, body: Value) { let a = self.api.clone(); std::thread::spawn(move || { if let Err(e) = a.hcall("POST", "/mods", Some(body)) { a.toast(e); } a.hfetch("phonemods", "/mods?full=1", false); }); }

    pub fn p_phone(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (mods, ai) = (self.d("phonemods"), self.d("phoneai"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "smartphone", "Phone mods", "Mods that change the Hearth phone app. They live on your server and the phone picks them up when you open it. A phone mod can change the accent colour, the page and card colours, the text colour and size, dark or light, the corners and the animations.");
            if self.failed(ui, &mods) { return; }
            ui.label(ui::muted(&t, "Quick changes: they are added switched on.", 12.5)); ui.add_space(6.0);
            // the accent colour
            ui.horizontal_wrapped(|ui| { ui.label(ui::label_m(&t, "Accent", 13.0).color(t.on_variant)); ui.add_space(4.0);
                for (hx, name) in ACCENTS { let c = crate::theme::hex(hx).unwrap_or(t.primary); let (r, resp) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12); ui.painter().circle_filled(r.center(), 13.0 + 2.5 * h, c);
                    if resp.on_hover_text(format!("{name} accent on the phone")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.phone_quick("phone-accent", &format!("{name} accent"), &format!("accent: {hx}")); } } });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| { for (label, id, lines) in PRESETS { if ui::chip(ui, &t, label, false).clicked() { self.phone_quick(id, label, lines); } } });
            ui.add_space(12.0);
            let list: Vec<Value> = arr(&mods["mods"]).into_iter().filter(|m| b(m, "hasPhone")).collect();
            if list.is_empty() { ui.label(ui::muted(&t, "No phone mods yet. Pick a quick change above, or tell the mod maker below what the phone should look like.", 13.0)); }
            for m in &list { let id = s(m, "id");
                ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                    ui::row2(ui, 62.0, |ui| { ui.label(ui::label_m(&t, &s(m, "name"), 14.0)); ui.label(ui::muted(&t, &summary(m), 12.5)); if !s(m, "description").is_empty() && s(m, "description") != "Made in Hearth Native" { ui.label(ui::muted(&t, &s(m, "description"), 12.0)); } },
                        |ui| { if ui::toggle(ui, &t, b(m, "enabled")) { self.phone_post(json!({"id": id.clone(), "enabled": !b(m, "enabled")})); } });
                    ui.add_space(4.0);
                    let ak = format!("ph_ask_{id}");
                    ui.horizontal_wrapped(|ui| {
                        if ui::button(ui, &t, "Edit", if self.form.contains_key(&ak) { Kind::Tonal } else { Kind::Outlined }, true).clicked() { if self.form.contains_key(&ak) { self.form.remove(&ak); } else { self.form.insert(ak.clone(), String::new()); } }
                        if ui::button(ui, &t, "Export", Kind::Outlined, true).clicked() { match self.api.hcall("GET", &format!("/mods/{id}"), None) { Ok(v) => self.export_phone(ui, &id, &s(&v, "text")), Err(e) => self.api.toast(e) } }
                        if ui::button(ui, &t, "Delete", Kind::Outlined, true).clicked() { self.form.insert(format!("ph_del_{id}"), "1".into()); }
                    });
                    if !self.val(&format!("ph_del_{id}")).is_empty() { ui.add_space(6.0); ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("Delete “{}”?", s(m, "name"))).size(12.5).color(t.on_surface));
                        if ui::button(ui, &t, "Delete", Kind::Filled, true).clicked() { self.phone_post(json!({"id": id.clone(), "delete": true})); self.form.remove(&format!("ph_del_{id}")); }
                        if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&format!("ph_del_{id}")); } }); }
                    if self.form.contains_key(&ak) { ui.add_space(8.0); let busy = b(&ai, "busy");
                        egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| { let txt = self.form.get_mut(&ak).unwrap(); ui.add(egui::TextEdit::multiline(txt).hint_text("What should change on the phone? e.g. “a warmer accent” or “make the corners rounder”").desired_rows(2).desired_width(f32::INFINITY).frame(false)); });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui::button(ui, &t, if busy { "Working…" } else { "Ask the AI" }, Kind::Filled, !busy && !self.val(&ak).trim().is_empty()).clicked() { let ask = format!("Change the mod “{}” ({}.hearthmod): {}", s(m, "name"), id, self.val(&ak).trim()); self.form.insert(ak.clone(), String::new()); self.api.phone_send(ask); }
                            if busy { ui::spinner(ui, &t, 16.0); ui.label(ui::muted(&t, &if s(&ai, "status").is_empty() { "Working…".to_string() } else { s(&ai, "status") }, 12.5)); } });
                    }
                });
                ui.add_space(8.0);
            }
            ui.add_space(8.0); ui.separator(); ui.add_space(8.0);
            // the mod maker for the phone
            let busy = b(&ai, "busy");
            ui::row2(ui, 170.0, |ui| { ui.label(ui::label_m(&t, "Phone mod maker (AI)", 14.0)); }, |ui| { if !s(&ai, "sid").is_empty() && !busy && ui::button(ui, &t, "New conversation", Kind::Text, true).clicked() { self.api.phone_reset(); } });
            ui.add_space(6.0);
            let log = arr(&ai["log"]);
            egui::ScrollArea::vertical().id_source("phlog").max_height(240.0).stick_to_bottom(true).auto_shrink([true, true]).show(ui, |ui| {
                if log.is_empty() { ui.label(ui::muted(&t, "Say what the phone should look like: “a green accent”, “dark with round corners”, “bigger text”. It writes a mod, and you can switch it off any time.", 12.5)); }
                for m in &log { let you = s(m, "role") == "user";
                    egui::Frame::none().fill(if you { t.primary_container } else { t.low }).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(s(m, "text")).size(13.0).color(if you { t.on_primary_container } else { t.on_surface })); }); ui.add_space(6.0); }
                if busy { ui.horizontal(|ui| { ui::spinner(ui, &t, 14.0); ui.label(ui::muted(&t, &if s(&ai, "status").is_empty() { "Working…".to_string() } else { s(&ai, "status") }, 12.5)); }); }
            });
            ui.add_space(6.0);
            egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { let txt = self.form.entry("ph_ask".into()).or_default(); ui.add(egui::TextEdit::multiline(txt).hint_text("What should the phone app do differently?").desired_rows(2).desired_width(f32::INFINITY).frame(false)); });
            ui.add_space(6.0);
            ui::row2(ui, 90.0, |ui| { ui.label(ui::muted(&t, "It uses your Claude like any chat, and its chats stay out of your chat list.", 12.0)); }, |ui| { if ui::button(ui, &t, "Send", Kind::Filled, !busy && !self.val("ph_ask").trim().is_empty()).clicked() { let tx = self.val("ph_ask").trim().to_string(); self.form.remove("ph_ask"); self.api.phone_send(tx); } });
        });
        let _ = Color32::WHITE;
    }

    fn export_phone(&self, ui: &Ui, id: &str, text: &str) {
        let dir = hearth_relay::util::home().join("Downloads"); let _ = std::fs::create_dir_all(&dir);
        let ok = std::fs::write(dir.join(format!("{id}.hearthmod")), text).is_ok(); ui.ctx().copy_text(text.to_string());
        self.api.toast(if ok { format!("{id}.hearthmod saved in Downloads, and its text copied: send either to a friend.") } else { "Copied the text to share.".to_string() });
    }
}
