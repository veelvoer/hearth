//! "Connect your phone": a code to scan. Through your server when there is one (then it works everywhere), else on this Wi-Fi.
use crate::api::{arr, n, s};
use crate::app::App;
use crate::theme::R_L;
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Color32, Margin, Rect, RichText, Rounding, Sense, Ui};
use serde_json::{json, Value};

fn enc(x: &str) -> String { x.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// What the phone reads: the address and a code that works once, never a key.
pub fn link(url: &str, code: &str, name: &str) -> String { format!("hearth://pair?url={}&code={}&name={}", enc(url), enc(code), enc(&name.chars().take(30).collect::<String>())) }

fn qr(ui: &mut Ui, text: &str, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover()); let pt = ui.painter();
    pt.rect_filled(r, Rounding::same(16.0), Color32::WHITE);   // always dark on white: every camera reads that
    let Ok(q) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return };
    let n = q.size(); let ppp = ui.ctx().pixels_per_point(); let m = (((size - 28.0) / n as f32) * ppp).floor().max(1.0) / ppp;   // whole pixels, so the edges are sharp
    let o = r.center() - vec2(m, m) * n as f32 / 2.0; let o = pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp);
    for y in 0..n { let mut x = 0; while x < n { if !q.get_module(x, y) { x += 1; continue; } let x0 = x; while x < n && q.get_module(x, y) { x += 1; } pt.rect_filled(Rect::from_min_max(o + vec2(x0 as f32 * m, y as f32 * m), o + vec2(x as f32 * m, (y + 1) as f32 * m)), Rounding::ZERO, Color32::BLACK); } }
}

impl App {
    pub fn phone_card(&mut self, ui: &mut Ui) {
        let t = self.t; let server = self.machines().into_iter().find(|m| m["secure"].as_bool() == Some(true)); let now = self.app_t0.elapsed().as_secs_f32();
        let every = if server.is_some() { 540.0 } else { 4.0 };   // a server's code lives ten minutes; the one of this computer changes when a phone has used it
        let (key, at) = ("phonepair", self.val("phonepair_at").parse::<f32>().unwrap_or(-999.0)); let d = self.d(key); let hub = server.is_some();
        if now - at > every { self.form.insert("phonepair_at".into(), now.to_string()); let a = self.api.clone(); std::thread::spawn(move || { let r = if hub { a.hcall("POST", "/pair/new", Some(json!({}))) } else { a.call("GET", "/pair/info", None) }; a.put(key, r.unwrap_or_else(|e| json!({"_error": e}))); }); }
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "smartphone", "Connect your phone", "The code holds the address and a number that works once. Your key is never in it.");
            if let Some(e) = d["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); ui.add_space(6.0); if ui::button(ui, &t, "Try again", Kind::Outlined, true).clicked() { self.form.remove("phonepair_at"); } return; }
            let code = s(&d, "code"); let adr: Vec<String> = arr(&d["addresses"]).iter().filter_map(|x| x.as_str().map(String::from)).collect(); let port = n(&d, "port") as u16;
            let (url, name) = match &server { Some(m) => { let p = n(m, "port") as u16; (format!("https://{}{}", s(m, "host"), if p == 443 || p == 0 { String::new() } else { format!(":{p}") }), s(m, "name")) } None => (adr.first().map(|a| format!("http://{a}:{port}")).unwrap_or_default(), crate::settings::hostname()) };
            let step = |ui: &mut Ui, i: u8, x: &str| { ui.horizontal_top(|ui| { let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); ui.painter().circle_filled(r.center(), 12.0, t.secondary_container); ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, i.to_string(), ui::medium(13.0), t.on_secondary_container); ui.add(egui::Label::new(RichText::new(x).size(14.0).color(t.on_surface)).wrap()); }); ui.add_space(4.0); };
            ui.horizontal_top(|ui| {
                if code.is_empty() || (url.is_empty() && !d.is_null()) { let (r, _) = ui.allocate_exact_size(vec2(196.0, 196.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(16.0), t.high); ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if d.is_null() { "One moment…" } else { "No network" }, egui::FontId::proportional(13.0), t.on_variant); }
                else { qr(ui, &link(&url, &code, &name), 196.0); }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    step(ui, 1, "Put the Hearth app on your phone (Android)."); step(ui, 2, "Open it and tap “Scan QR code”."); step(ui, 3, "Point it at this code and confirm.");
                    ui.add_space(4.0); ui.add(egui::Label::new(ui::muted(&t, &if hub { format!("The phone connects to {name}, so it works everywhere.") } else { "Your phone must be on the same Wi-Fi as this computer.".to_string() }, 13.0)).wrap()); ui.add_space(8.0);
                    if ui::button(ui, &t, "Get the phone app", Kind::Outlined, true).on_hover_text("Opens the page with the latest version").clicked() { crate::settings::open_url("https://github.com/veelvoer/hearth/releases/latest"); }
                });
            });
            if !code.is_empty() && !url.is_empty() { ui.add_space(10.0);
                egui::Frame::none().fill(t.low).rounding(Rounding::same(16.0)).inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| { ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(ui::muted(&t, "No camera? In the phone app choose “Other ways to connect” and type:", 13.0)).wrap());
                    ui.horizontal_wrapped(|ui| { ui.label(RichText::new(url.trim_start_matches("https://").trim_start_matches("http://")).monospace().size(15.0).color(t.on_surface)); ui.label(ui::muted(&t, "code", 13.0)); ui.label(RichText::new(if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.clone() }).monospace().size(15.0).color(t.on_surface)); });
                }); }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_link_is_read_by_the_phone() {
        assert_eq!(super::link("http://192.168.1.7:47601", "123456", "Warre's pc & more"), "hearth://pair?url=http%3A%2F%2F192.168.1.7%3A47601&code=123456&name=Warre%27s%20pc%20%26%20more");
        assert!(qrcodegen::QrCode::encode_text(&super::link("https://a-very-long-name.of-a-server.example.com:8443", "123456", &"é".repeat(40)), qrcodegen::QrCodeEcc::Medium).is_ok());
    }
}
