//! "Tools" in a chat's side panel: your own MCP servers (a second brain, ...). Pick which ones this chat may use, add one with its address and key,
//! try it, remove it. The relay keeps the keys; this window only ever sees "has a key".
use crate::api::{arr, b, s};
use crate::app::App;
use crate::theme::R_M;
use crate::ui::{self, Kind};
use eframe::egui::{RichText, Ui};
use serde_json::{json, Value};

/// The ids this chat uses: what was picked for it, or (nothing picked yet) the servers marked "every chat".
pub fn effective(servers: &Value, prefs: &Value) -> Vec<String> {
    match prefs.get("mcp").and_then(|x| x.as_array()) {
        Some(l) => l.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
        None => arr(servers).iter().filter(|x| b(x, "default")).map(|x| s(x, "id")).collect(),
    }
}

impl App {
    fn mcp_refresh(&self, id: &str) {
        let (a, i) = (self.api.clone(), id.to_string());
        std::thread::spawn(move || {
            match a.scall(&i, "GET", "/mcp-servers", None) { Ok(v) => a.put(&format!("mcp_{i}"), v), Err(e) => a.put(&format!("mcp_{i}"), json!({"_error": e})) }
            if let Ok(v) = a.scall(&i, "GET", &format!("/sessions/{i}/prefs"), None) { a.put(&format!("mcpp_{i}"), v); }
        });
    }
    /// Changes one thing about the servers, then loads the list again.
    fn mcp_send(&self, id: &str, body: Value) {
        let (a, i) = (self.api.clone(), id.to_string());
        std::thread::spawn(move || { match a.scall(&i, "POST", "/mcp-servers", Some(body)) { Ok(v) => a.put(&format!("mcp_{i}"), v), Err(e) => a.toast(e) } });
    }

    pub fn tools_card(&mut self, ui: &mut Ui, id: &str) {
        let t = self.t; let key = format!("mcp_{id}");
        let (data, prefs) = (self.d(&key), self.d(&format!("mcpp_{id}")));
        let last = self.val(&format!("{key}_at")).parse::<f32>().unwrap_or(-99.0); let now = self.app_t0.elapsed().as_secs_f32();
        if now - last > 20.0 { self.form.insert(format!("{key}_at"), now.to_string()); self.mcp_refresh(id); }
        let servers = data.get("servers").cloned().unwrap_or(Value::Null);
        let list = arr(&servers); let on = effective(&servers, &prefs);
        ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Tools (MCP servers)", 13.5).color(t.on_variant)); ui.add_space(6.0);
            if let Some(e) = data["_error"].as_str() {
                if e.to_lowercase().contains("not found") {   // the relay that runs this chat is older than the app and does not know about tools yet
                    let hub = self.api.is_hub(id);
                    ui.label(RichText::new(if hub { "The server that runs this chat is older than the app, so it does not know about tools yet." } else { "The background service of this computer is older than the app, so it does not know about tools yet." }).size(12.0).color(t.error)); ui.add_space(4.0);
                    if ui::button(ui, &t, if hub { "Update the server" } else { "Update the service" }, Kind::Filled, true).clicked() { if hub { self.api.update_server(); } else { self.api.update_local(); } }
                    ui.add_space(4.0); ui.label(ui::muted(&t, "It restarts in a moment. If Claude is working it waits until it is done; then open this card again.", 11.0));
                    return;
                }
                ui.label(RichText::new(e).size(12.0).color(t.error)); ui.add_space(4.0); }
            if data.is_null() { ui.label(ui::muted(&t, "Looking…", 12.5)); }
            else if list.is_empty() { ui.label(ui::muted(&t, "No servers yet. Add your second brain or any MCP server by its address.", 12.5)); }
            for x in &list {
                let (sid, name) = (s(x, "id"), s(x, "name")); let used = on.contains(&sid); let tested = self.d(&format!("mcpt_{sid}"));
                ui::row2(ui, 60.0, |ui| {
                    ui.label(RichText::new(&name).size(13.0).color(t.on_surface));
                    ui.label(ui::muted(&t, &s(x, "url"), 11.0));
                    if tested["ok"].as_bool() == Some(true) { let tools = arr(&tested["tools"]); ui.label(ui::muted(&t, &format!("Works: {} tool{}", tools.len(), if tools.len() == 1 { "" } else { "s" }), 11.5)); }
                    else if let Some(e) = tested["error"].as_str() { ui.label(RichText::new(e).size(11.5).color(t.error)); }
                }, |ui| {
                    if ui::toggle(ui, &t, used) {
                        let mut next = on.clone(); if used { next.retain(|i| *i != sid); } else { next.push(sid.clone()); }
                        self.api.put(&format!("mcpp_{id}"), json!({"mcp": next}));
                        let (a, i) = (self.api.clone(), id.to_string());
                        std::thread::spawn(move || { if let Err(e) = a.scall(&i, "POST", &format!("/sessions/{i}/prefs"), Some(json!({"mcp": next}))) { a.toast(e); } });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui::chip(ui, &t, "Every chat", b(x, "default")).clicked() { self.mcp_send(id, json!({"update": {"id": sid, "default": !b(x, "default")}})); }
                    if ui::chip(ui, &t, "No questions", b(x, "allow")).clicked() { self.mcp_send(id, json!({"update": {"id": sid, "allow": !b(x, "allow")}})); }
                    if ui::button(ui, &t, "Try", Kind::Text, true).clicked() { let (a, i, k) = (self.api.clone(), id.to_string(), format!("mcpt_{sid}")); a.put(&k, json!({"ok": null})); let sd = sid.clone();
                        std::thread::spawn(move || { match a.scall(&i, "POST", "/mcp-servers", Some(json!({"test": {"id": sd}}))) { Ok(v) => a.put(&k, v), Err(e) => a.put(&k, json!({"ok": false, "error": e})) } }); }
                    if ui::button(ui, &t, "Remove", Kind::Text, true).clicked() { self.mcp_send(id, json!({"remove": sid})); }
                });
                ui.add_space(6.0);
            }
            ui.label(ui::muted(&t, "A tool is used from the next message on. “No questions” lets Claude use its tools without asking you each time. Only add servers you trust: they see what Claude sends them.", 11.0));
            ui.add_space(8.0);
            if self.val("mcp_add").is_empty() { if ui::button(ui, &t, "Add a server", Kind::Outlined, true).clicked() { self.form.insert("mcp_add".into(), "1".into()); } return; }
            self.input(ui, "mcp_name", "Name, for example brain", false);
            self.input(ui, "mcp_url", "Address, for example https://brain.example.com/mcp", false);
            self.input(ui, "mcp_key", "Key (kept on the computer that runs the chat)", true);
            ui.horizontal_wrapped(|ui| {
                let (d, al) = (self.val("mcp_def") == "1", self.val("mcp_allow") == "1");
                if ui::chip(ui, &t, "Use in every chat", d).clicked() { self.form.insert("mcp_def".into(), if d { "0" } else { "1" }.into()); }
                if ui::chip(ui, &t, "No questions", al).clicked() { self.form.insert("mcp_allow".into(), if al { "0" } else { "1" }.into()); }
            });
            ui.add_space(6.0);
            let msg = self.d("mcp_add_test"); if let Some(e) = msg["error"].as_str() { ui.label(RichText::new(e).size(11.5).color(t.error)); } else if msg["ok"].as_bool() == Some(true) { ui.label(ui::muted(&t, &format!("Works: {} tools", arr(&msg["tools"]).len()), 11.5)); }
            let ready = !self.val("mcp_name").trim().is_empty() && !self.val("mcp_url").trim().is_empty();
            ui.horizontal(|ui| {
                if ui::button(ui, &t, "Save", Kind::Filled, ready).clicked() {
                    let body = json!({"add": {"name": self.val("mcp_name"), "url": self.val("mcp_url"), "token": self.val("mcp_key"), "default": self.val("mcp_def") == "1", "allow": self.val("mcp_allow") == "1"}});
                    let (a, i) = (self.api.clone(), id.to_string());
                    // a new server is switched on for this chat too
                    let (cur, name) = (on.clone(), crate::api::clean_server_name(&self.val("mcp_name")));
                    std::thread::spawn(move || match a.scall(&i, "POST", "/mcp-servers", Some(body)) {
                        Ok(v) => { if let Some(sid) = arr(&v["servers"]).iter().find(|x| s(x, "name") == name).map(|x| s(x, "id")) { let mut next = cur; if !next.contains(&sid) { next.push(sid); } a.put(&format!("mcpp_{i}"), json!({"mcp": next})); let _ = a.scall(&i, "POST", &format!("/sessions/{i}/prefs"), Some(json!({"mcp": next}))); } a.put(&format!("mcp_{i}"), v); a.put("mcp_saved", json!({"ok": true})); }
                        Err(e) => a.toast(e) });
                }
                if ui::button(ui, &t, "Try first", Kind::Tonal, ready).clicked() { let (a, i) = (self.api.clone(), id.to_string()); let (u, k) = (self.val("mcp_url"), self.val("mcp_key")); a.put("mcp_add_test", json!({"ok": null}));
                    std::thread::spawn(move || { match a.scall(&i, "POST", "/mcp-servers", Some(json!({"test": {"url": u, "token": k}}))) { Ok(v) => a.put("mcp_add_test", v), Err(e) => a.put("mcp_add_test", json!({"ok": false, "error": e})) } }); }
                if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("mcp_add"); }
            });
            // saved: the form closes and forgets the key
            if self.d("mcp_saved")["ok"].as_bool() == Some(true) { self.api.put("mcp_saved", Value::Null); for k in ["mcp_add", "mcp_name", "mcp_url", "mcp_key", "mcp_def", "mcp_allow"] { self.form.remove(k); } self.api.put("mcp_add_test", Value::Null); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_chat_uses_its_picks_or_the_every_chat_servers() {
        let servers = json!([{"id": "a", "default": true}, {"id": "b"}]);
        assert_eq!(effective(&servers, &Value::Null), vec!["a"]);
        assert_eq!(effective(&servers, &json!({"mcp": ["b"]})), vec!["b"]);
        assert!(effective(&servers, &json!({"mcp": []})).is_empty());
    }
}
