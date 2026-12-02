//! Settings → Help → Support: sign in with an emailed code, send a request, read the answers (the same desk as the web-based app).
use crate::api::{arr, b, n, s};
use crate::app::App;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Margin, RichText, Rounding, Sense, Ui};
use serde_json::{json, Value};

const CATS: [(&str, &str, &str, &str); 4] = [
    ("bug", "Bug", "Something does not work", "What happened? What did you expect? What did you do just before it went wrong?"),
    ("question", "Question", "I need help using Hearth", "What do you want to do? Where are you stuck?"),
    ("idea", "Idea", "I wish Hearth could…", "What would you like Hearth to do, and why would it help you?"),
    ("other", "Other", "Anything else", "Tell us what is on your mind."),
];
fn status(t: &Value) -> &'static str {
    let last = s(t, "last");
    if s(t, "status") == "fixed" || (s(t, "from") == "support" && last.starts_with("Good news: what you told us about")) { "fixed" }
    else if s(t, "status") == "listed" { "listed" } else if s(t, "status") == "answered" { "answered" } else { "open" }
}
fn label(st: &str) -> &'static str { match st { "listed" => "On the list", "answered" => "Answered", "fixed" => "Fixed", _ => "Open" } }
fn ago(ms: f64) -> String { if ms <= 0.0 { String::new() } else { crate::ui::ago_long(ms) } }

impl App {
    fn sp_set(&mut self, k: &str, v: &str) { self.form.insert(k.to_string(), v.to_string()); }
    fn sp_token(&self) -> String { self.setting("supportToken").as_str().unwrap_or("").to_string() }

    pub fn support_card(&mut self, ui: &mut Ui) {
        let t = self.t;
        // answers that arrived in the background
        let ver = self.d("sp_verify");
        if ver["token"].is_string() { self.set_setting("supportToken", ver["token"].clone()); self.set_setting("supportEmail", ver["email"].clone()); self.api.put("sp_verify", Value::Null); self.sp_set("sp_view", "home"); self.form.remove("sp_msg"); self.form.remove("sp_code"); }
        if ver["_error"].is_string() { let e = s(&ver, "_error"); self.sp_set("sp_msg", &e); self.api.put("sp_verify", Value::Null); }
        let st = self.d("sp_start");
        if st["_error"].is_string() { let e = s(&st, "_error"); self.sp_set("sp_msg", &e); self.api.put("sp_start", Value::Null); }
        else if st.is_object() { self.sp_set("sp_step", "code"); self.form.remove("sp_msg"); self.api.put("sp_start", Value::Null); }
        let sent = self.d("sp_sent");
        if sent["id"].is_string() || sent["id"].is_number() { self.sp_set("sp_view", "sent"); self.form.insert("sp_sent_id".into(), s(&sent, "id")); self.form.insert("sp_sent_mailed".into(), if sent["mailed"].as_bool() == Some(false) { "no".into() } else { "yes".into() }); self.api.put("sp_sent", Value::Null); self.form.remove("sp_busy"); }
        else if sent["_error"].is_string() { let e = s(&sent, "_error"); self.sp_set("sp_msg", &e); self.api.put("sp_sent", Value::Null); self.form.remove("sp_busy"); }
        let token = self.sp_token(); let email = self.setting("supportEmail").as_str().unwrap_or("").to_string();
        let mut view = if token.is_empty() { "login".to_string() } else { match self.val("sp_view").as_str() { "" | "login" => "home".to_string(), v => v.to_string() } };
        if token.is_empty() { view = "login".into(); }
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::row2(ui, 90.0, |ui| { ui::card_head(ui, &t, "support", "Support", "Found a bug, have a question or an idea? Write to us. We answer by email."); }, |ui| { if !token.is_empty() && ui::button(ui, &t, "Sign out", Kind::Text, true).clicked() { let (a, tk) = (self.api.clone(), token.clone()); std::thread::spawn(move || { let _ = a.support_call("POST", "/auth/logout", Some(json!({})), &tk); }); self.set_setting("supportToken", json!("")); self.set_setting("supportEmail", json!("")); self.sp_set("sp_view", "login"); } });
            let msg = self.val("sp_msg"); if !msg.is_empty() { ui.label(RichText::new(&msg).size(13.0).color(t.error)); ui.add_space(6.0); }
            match view.as_str() {
                "login" => self.sp_login(ui),
                "new" => self.sp_new(ui, &token),
                "sent" => { ui::card(ui, &t, t.secondary_container, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                        ui.label(RichText::new("✓ Request sent").font(ui::medium(15.0)).color(t.on_secondary_container)); ui.label(RichText::new(format!("Your number is {}.", self.val("sp_sent_id"))).size(13.5).color(t.on_secondary_container));
                        ui.label(RichText::new(format!("We just emailed you a confirmation to {email}. When we answer, the answer arrives in your email, and you can read it here too.{}", if self.val("sp_sent_mailed") == "no" { " (The confirmation email is delayed; it will follow.)" } else { "" })).size(12.5).color(t.on_secondary_container)); });
                    ui.add_space(8.0); if ui::button(ui, &t, "Done", Kind::Filled, true).clicked() { self.sp_set("sp_view", "home"); self.sp_set("sp_fetch", "0"); } }
                "thread" => self.sp_thread(ui, &token),
                _ => self.sp_home(ui, &token, &email),
            }
        });
        ui.add_space(10.0);
        ui.label(ui::muted(&t, "If it does not work: write an email yourself to hearth.support1@gmail.com. Say what you did and what you saw.", 12.0));
    }

    fn sp_login(&mut self, ui: &mut Ui) {
        let t = self.t; let step = if self.val("sp_step").is_empty() { "email".to_string() } else { self.val("sp_step") };
        ui.label(ui::muted(&t, "Something not working, or an idea? Write to us here. We answer by email.", 13.0)); ui.add_space(8.0);
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, if step == "email" { "First, tell us your email" } else { "Check your email" }, 14.0));
            ui.label(ui::muted(&t, &if step == "email" { "We send you a 6-digit code, so we know the answers reach you. It works with any real email address, for example Gmail. No password.".to_string() } else { format!("We sent a code to {}. It can take a minute. Look in spam if you do not see it.", self.val("sp_email")) }, 12.5)); });
        ui.add_space(8.0);
        let busy = !self.val("sp_busy").is_empty();
        if step == "email" {
            self.input(ui, "sp_email", "you@example.com", false);
            let ok = self.val("sp_email").contains('@') && !busy;
            if ui::button(ui, &t, if busy { "Sending…" } else { "Send me a code" }, Kind::Filled, ok).clicked() { self.form.remove("sp_msg"); let a = self.api.clone(); let em = self.val("sp_email").trim().to_string(); a.support("POST", "/auth/start", Some(json!({"email": em})), "", "sp_start"); }
        } else {
            self.input(ui, "sp_code", "6-digit code", false);
            ui.horizontal(|ui| {
                let ok = self.val("sp_code").trim().len() >= 6;
                if ui::button(ui, &t, "Sign in", Kind::Filled, ok).clicked() { self.form.remove("sp_msg"); let a = self.api.clone(); a.support("POST", "/auth/verify", Some(json!({"email": self.val("sp_email").trim(), "code": self.val("sp_code").trim()})), "", "sp_verify"); }
                if ui::button(ui, &t, "Use another email", Kind::Text, true).clicked() { self.sp_set("sp_step", "email"); }
            });
        }
    }

    fn sp_home(&mut self, ui: &mut Ui, token: &str, email: &str) {
        let t = self.t;
        let last = self.val("sp_fetch").parse::<f64>().unwrap_or(0.0); let now = ui.input(|i| i.time);
        if last == 0.0 || now - last > 20.0 { self.sp_set("sp_fetch", &now.to_string()); self.api.support("GET", "/tickets", None, token, "sp_tickets"); }
        ui::row2(ui, 140.0, |ui| { ui.label(ui::muted(&t, &format!("Signed in as {email}"), 12.5)); }, |ui| { if ui::button(ui, &t, "New request", Kind::Filled, true).clicked() { self.form.remove("sp_msg"); self.sp_set("sp_view", "new"); } });
        ui.add_space(8.0);
        let list = self.d("sp_tickets");
        if list["_error"].is_string() { let e = s(&list, "_error"); if e.contains("sign in again") { self.set_setting("supportToken", json!("")); self.sp_set("sp_msg", "You were signed out. Sign in again with a code by email."); } else { ui.label(RichText::new(e).size(13.0).color(t.error)); } return; }
        let Some(items) = list.as_array() else { ui.label(ui::muted(&t, "Loading…", 13.0)); return; };
        if items.is_empty() { ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, "No requests yet", 14.0)); ui.label(ui::muted(&t, "Press “New request” and tell us what is going on. We will answer by email, and you can read the answer here too.", 12.5)); }); return; }
        for tk in items {
            let st = status(tk); let id = s(tk, "id");
            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 66.0), Sense::click());
            let (h, _, _) = ui::state(ui, &resp, false, &id);
            ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(t.low, t.high, h));
            ui::fit_text(ui.painter(), egui::pos2(r.left() + 14.0, r.top() + 20.0), egui::Align2::LEFT_CENTER, &s(tk, "title"), ui::medium(14.0), t.on_surface, r.width() - 140.0);
            let who = if s(tk, "from") == "support" { "Hearth Support: " } else if b(tk, "theirs") { "They: " } else { "You: " };
            ui::fit_text(ui.painter(), egui::pos2(r.left() + 14.0, r.top() + 40.0), egui::Align2::LEFT_CENTER, &format!("{who}{}", s(tk, "last")), egui::FontId::proportional(12.0), t.on_variant, r.width() - 28.0);
            ui.painter().text(egui::pos2(r.left() + 14.0, r.top() + 56.0), egui::Align2::LEFT_CENTER, format!("{id} · {}", ago(n(tk, "updatedAt"))), egui::FontId::proportional(11.0), t.on_variant);
            let c = if st == "open" || st == "listed" { egui::Color32::from_rgb(217, 164, 65) } else { t.ok };
            ui.painter().circle_filled(egui::pos2(r.right() - 90.0, r.top() + 20.0), 3.5, c); ui.painter().text(egui::pos2(r.right() - 80.0, r.top() + 20.0), egui::Align2::LEFT_CENTER, label(st), ui::medium(12.0), t.on_surface);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.sp_set("sp_view", "thread"); self.sp_set("sp_open", &id); self.api.put("sp_thread", Value::Null); self.api.support("GET", &format!("/tickets/{id}"), None, token, "sp_thread"); self.sp_set("sp_tfetch", &ui.input(|i| i.time).to_string()); }
            ui.add_space(6.0);
        }
    }

    fn sp_new(&mut self, ui: &mut Ui, token: &str) {
        let t = self.t;
        if ui::button(ui, &t, "‹ Back", Kind::Text, true).clicked() { self.form.remove("sp_msg"); self.sp_set("sp_view", "home"); }
        ui.label(ui::muted(&t, "What is it about?", 12.5)); ui.add_space(4.0);
        let cat = if self.val("sp_cat").is_empty() { "bug".to_string() } else { self.val("sp_cat") };
        ui.horizontal_wrapped(|ui| { for (k, l, _, _) in CATS { if ui::chip(ui, &t, l, cat == k).clicked() { self.sp_set("sp_cat", k); } } });
        let c = CATS.iter().find(|x| x.0 == cat).unwrap_or(&CATS[0]); ui.label(ui::muted(&t, c.2, 12.5)); ui.add_space(6.0);
        self.input(ui, "sp_title", "A few words, e.g. “The app closes when I open it”", false);
        egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| { let txt = self.form.entry("sp_text".into()).or_default(); ui.add(egui::TextEdit::multiline(txt).hint_text(c.3).desired_rows(7).desired_width(f32::INFINITY).frame(false)); });
        ui.add_space(8.0);
        let info = self.val("sp_info") != "0"; ui.horizontal(|ui| { let mut v = info; if ui.checkbox(&mut v, "").changed() { self.sp_set("sp_info", if v { "1" } else { "0" }); } ui.label(ui::muted(&t, "Include app info (version and system, so we can find the problem faster)", 12.5)); });
        ui.label(ui::muted(&t, "We use your email only to answer you. Never put passwords or secret keys in your message.", 12.0)); ui.add_space(8.0);
        let busy = !self.val("sp_busy").is_empty(); let ok = !self.val("sp_title").trim().is_empty() && !self.val("sp_text").trim().is_empty() && !busy;
        if ui::button(ui, &t, if busy { "Sending…" } else { "Send request" }, Kind::Filled, ok).clicked() {
            self.form.remove("sp_msg"); self.sp_set("sp_busy", "1");
            let meta = if info { json!({"app": "Desktop", "version": env!("CARGO_PKG_VERSION"), "platform": std::env::consts::OS}) } else { json!({}) };
            let body = json!({"category": cat, "title": self.val("sp_title"), "text": self.val("sp_text"), "meta": meta, "files": []});
            self.api.support("POST", "/tickets", Some(body), token, "sp_sent");
            self.form.remove("sp_title"); self.form.remove("sp_text");
        }
    }

    fn sp_thread(&mut self, ui: &mut Ui, token: &str) {
        let t = self.t; let id = self.val("sp_open");
        if ui::button(ui, &t, "‹ All requests", Kind::Text, true).clicked() { self.sp_set("sp_view", "home"); self.sp_set("sp_fetch", "0"); return; }
        let now = ui.input(|i| i.time); if now - self.val("sp_tfetch").parse::<f64>().unwrap_or(0.0) > 15.0 { self.sp_set("sp_tfetch", &now.to_string()); self.api.support("GET", &format!("/tickets/{id}"), None, token, "sp_thread"); }
        let th = self.d("sp_thread");
        if th.is_null() { ui.label(ui::muted(&t, "Loading…", 13.0)); return; }
        if let Some(e) = th["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); return; }
        let theirs = b(&th, "theirs");
        ui::row2(ui, 90.0, |ui| { ui.label(ui::label_m(&t, &s(&th, "title"), 15.0)); }, |ui| { ui.label(ui::muted(&t, &s(&th, "id"), 12.0)); });
        if theirs { ui.label(ui::muted(&t, &format!("From {}. You see everything here and cannot change it. Answer by replying to the email.", s(&th, "email")), 12.0));
            ui.horizontal_wrapped(|ui| { for (act, l) in [("list", "Add to tasks"), ("claude", "Fix with Claude")] { if ui::button(ui, &t, l, Kind::Outlined, true).clicked() { let (a, th2) = (self.api.clone(), th.clone()); let text: String = arr(&th2["messages"]).iter().map(|m| format!("{}: {}", if s(m, "from") == "support" { "Support".to_string() } else { s(&th2, "email") }, s(m, "text"))).collect::<Vec<_>>().join("\n\n"); let actv = act.to_string();
                std::thread::spawn(move || { match a.hcall("POST", "/inbox/act", Some(json!({"id": s(&th2, "id"), "title": s(&th2, "title"), "category": s(&th2, "category"), "from": s(&th2, "email"), "text": text.chars().take(5000).collect::<String>(), "action": actv}))) { Ok(r) => a.toast(if s(&r, "text").is_empty() { "Done.".into() } else { s(&r, "text") }), Err(e) => a.toast(e) } }); } } }); }
        ui.add_space(8.0);
        for m in arr(&th["messages"]) { let sup = s(&m, "from") == "support";
            ui::card(ui, &t, if sup { t.secondary_container } else { t.low }, R_M, 12.0, |ui| { ui.set_width(ui.available_width());
                ui.label(ui::muted(&t, &format!("{} · {}", if sup { "Hearth Support".to_string() } else if theirs { s(&th, "email") } else { "You".to_string() }, ago(n(&m, "at"))), 11.5));
                ui.label(RichText::new(s(&m, "text")).size(13.5).color(if sup { t.on_secondary_container } else { t.on_surface })); });
            ui.add_space(6.0); }
        if !theirs {
            egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| { let txt = self.form.entry("sp_reply".into()).or_default(); ui.add(egui::TextEdit::multiline(txt).hint_text("Write a reply…").desired_rows(3).desired_width(f32::INFINITY).frame(false)); });
            ui.add_space(6.0);
            if ui::button(ui, &t, "Send", Kind::Filled, !self.val("sp_reply").trim().is_empty()).clicked() { let (a, tk, idc, text) = (self.api.clone(), token.to_string(), id.clone(), self.val("sp_reply")); self.form.remove("sp_reply");
                std::thread::spawn(move || { match a.support_call("POST", &format!("/tickets/{idc}/messages"), Some(json!({"text": text, "files": []})), &tk) { Ok(_) => {} Err(e) => a.toast(e) } a.support("GET", &format!("/tickets/{idc}"), None, &tk, "sp_thread"); }); }
        }
    }
}
